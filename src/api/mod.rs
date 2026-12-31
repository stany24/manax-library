mod auth;
mod backup;
mod batch;
mod cache;
mod categories;
mod chapters;
mod error;
mod history;
mod issues;
mod libraries;
mod notifications;
mod persons;
mod ratings;
mod reads;
#[cfg(test)]
mod request_tests;
mod save_points;
mod series;
mod settings;
mod sources;
mod tags;
mod users;
mod volumes;

use crate::ErrorCode;
use crate::dto::chapter::NewChapterDto;
use crate::dto::permission::Permission;
use crate::logging::LogName;
use crate::notification::SILENCE_LIMIT;
use bytes::Bytes;
use chrono::{DateTime, Utc};
use reqwest::header::HeaderValue;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::sync::watch;

use reqwest::header::{ETAG, IF_NONE_MATCH, RETRY_AFTER};
use reqwest::multipart::{Form, Part};
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode, Url};

pub use cache::{CachedResponse, FileCache, NoCache, ResponseCache};
pub use error::ApiError;

use crate::dto::user::{TokenRefreshRequestDto, UserDto, UserLoginDto, UserLoginResultDto};

const CALL_TIMEOUT: Duration = Duration::from_secs(5);
/// For a batch over many series: the server waits for busy folders and removes files.
const BATCH_TIMEOUT: Duration = Duration::from_secs(60);
/// For the calls that walk the files of a save point.
const MEASURE_TIMEOUT: Duration = Duration::from_secs(300);
/// Pages and posters are larger, and the server reads them out of an archive.
const IMAGE_TIMEOUT: Duration = Duration::from_secs(30);
/// A whole chapter: hundreds of MB on a slow link.
const ARCHIVE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// The most ids `lookup` endpoints take at once.
const LOOKUP_BATCH: usize = 1000;
/// Rate-limited calls wait for the server's Retry-After this many times, when it is short.
const RATE_LIMIT_RETRIES: u32 = 3;
const MAX_RATE_LIMIT_WAIT: Duration = Duration::from_secs(10);
/// An image is sent whole, then checked before the server answers.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(60);
/// A server busy with the folder of a serie is asked again this many times, after about `BUSY_DELAY`.
const BUSY_RETRIES: u32 = 20;
const BUSY_DELAY: Duration = Duration::from_secs(3);

#[derive(Clone)]
struct Tokens {
    access: String,
    refresh: String,
}

#[derive(Default)]
struct Session {
    tokens: Option<Tokens>,
    /// Moves each time the tokens are replaced, so concurrent rejections refresh only once.
    generation: u64,
}

/// The typed client of the Manax API. Cheap to share behind an `Arc`; every call may run concurrently.
pub struct ManaxApi {
    http: Client,
    base: Url,
    session: RwLock<Session>,
    refreshing: tokio::sync::Mutex<()>,
    /// The refresh token of the session, `None` once it is over. Sent under the session lock, so in the same order.
    refresh_token: watch::Sender<Option<String>>,
    /// Posters and banners, revalidated by ETag. Cleared on sign-out.
    cache: Arc<dyn ResponseCache>,
    /// `BUSY_DELAY`, shorter in tests.
    busy_delay: Duration,
    /// `notification::SILENCE_LIMIT`, shorter in tests.
    silence_limit: Duration,
}

/// The dates of an upload's form, those that are given.
fn date_fields(
    creation: Option<DateTime<Utc>>,
    last_modification: Option<DateTime<Utc>>,
) -> impl Iterator<Item = (&'static str, String)> {
    let dates = [("Creation", creation), ("LastModification", last_modification)];
    dates
        .into_iter()
        .filter_map(|(name, date)| Some((name, date?.to_rfc3339())))
}

impl ManaxApi {
    /// Without a cache: every image is downloaded each time.
    pub fn new(address: &str) -> Result<Self, ApiError> {
        Self::with_cache(address, Arc::new(NoCache))
    }

    /// Keeps posters and banners in `cache`, cleared when the user signs out.
    pub fn with_cache(address: &str, cache: Arc<dyn ResponseCache>) -> Result<Self, ApiError> {
        let address = address.trim();
        let address = if address.contains("://") {
            address.to_owned()
        } else {
            format!("http://{address}")
        };
        let mut base = Url::parse(&address).map_err(|_| ApiError::InvalidAddress)?;
        if !matches!(base.scheme(), "http" | "https") || base.host().is_none() {
            return Err(ApiError::InvalidAddress);
        }
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        let http = Client::builder()
            .pool_idle_timeout(Duration::from_secs(90))
            .build()
            .map_err(ApiError::from)?;
        Ok(Self {
            http,
            base,
            session: RwLock::default(),
            refreshing: tokio::sync::Mutex::new(()),
            refresh_token: watch::Sender::new(None),
            cache,
            busy_delay: BUSY_DELAY,
            silence_limit: SILENCE_LIMIT,
        })
    }

    /// The server's `host[:port]`, the port left out when it is the scheme's default.
    pub fn authority(&self) -> String {
        let host = self.base.host_str().unwrap_or_default();
        match self.base.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        }
    }

    pub fn is_signed_in(&self) -> bool {
        self.session.read().unwrap().tokens.is_some()
    }

    /// Forgets the tokens and clears the cache without telling the server: the session stays open there.
    pub fn sign_out(&self) {
        self.set_tokens(None);
        self.cache.clear();
    }

    /// The refresh token of the current session, for a client remembering it to `resume` later.
    pub fn refresh_token(&self) -> Option<String> {
        self.session
            .read()
            .unwrap()
            .tokens
            .as_ref()
            .map(|tokens| tokens.refresh.clone())
    }

    /// Follows the refresh token: the server replaces it on every refresh, so a client remembering it saves each new
    /// one. `None` once the session is over (signed out, or refused by the server).
    pub fn refresh_token_changes(&self) -> watch::Receiver<Option<String>> {
        self.refresh_token.subscribe()
    }

    /// Posts `body` without a token and installs the tokens answered.
    async fn sign_in(&self, path: &str, body: &impl Serialize) -> Result<UserDto, ApiError> {
        let url = self.url(path)?;
        let result: UserLoginResultDto = async {
            let response = self
                .http
                .post(url.clone())
                .json(body)
                .timeout(CALL_TIMEOUT)
                .send()
                .await?;
            read_json(checked(response).await?).await
        }
        .await
        .inspect_err(|error| log_failure(&Method::POST, &url, error))?;
        Ok(self.install(result))
    }

    async fn sign_out_at(&self, path: &str) -> Result<(), ApiError> {
        let url = self.url(path)?;
        let result = self
            .send(&Method::POST, &url, |http| http.post(url.clone()).timeout(CALL_TIMEOUT))
            .await;
        self.set_tokens(None);
        self.cache.clear();
        result.map(drop)
    }

    fn install(&self, result: UserLoginResultDto) -> UserDto {
        self.set_tokens(Some(Tokens {
            access: result.access_token,
            refresh: result.refresh_token,
        }));
        result.user
    }

    async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        let url = self.url(path)?;
        let response = self
            .send(&Method::GET, &url, |http| http.get(url.clone()).timeout(CALL_TIMEOUT))
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::GET, &url, error))
    }

    /// Posts the body, returning the server's JSON answer.
    async fn post_json<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &(impl Serialize + ?Sized),
    ) -> Result<T, ApiError> {
        let url = self.url(path)?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(body).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    async fn post_unit(&self, path: &str, body: Option<&(impl Serialize + ?Sized)>) -> Result<(), ApiError> {
        let url = self.url(path)?;
        self.send(&Method::POST, &url, |http| {
            let request = http.post(url.clone()).timeout(CALL_TIMEOUT);
            match body {
                Some(body) => request.json(body),
                None => request,
            }
        })
        .await?;
        Ok(())
    }

    async fn put_unit(&self, path: &str, body: &(impl Serialize + ?Sized)) -> Result<(), ApiError> {
        let url = self.url(path)?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(body).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Puts the image as the `file` of a form. With `only_when_absent`, the server refuses to replace one.
    async fn put_image(
        &self,
        path: &str,
        image: &[u8],
        file_name: &str,
        only_when_absent: bool,
    ) -> Result<(), ApiError> {
        let url = self.url(path)?;
        self.send_form(&Method::PUT, &url, |http| {
            let part = Part::bytes(image.to_vec()).file_name(file_name.to_owned());
            let request = http
                .put(url.clone())
                .multipart(Form::new().part("file", part))
                .timeout(UPLOAD_TIMEOUT);
            match only_when_absent {
                true => request.header(IF_NONE_MATCH, "*"),
                false => request,
            }
        })
        .await
    }

    async fn post_chapter(&self, path: &str, chapter: &NewChapterDto, archive: Bytes) -> Result<(), ApiError> {
        let mut fields = vec![
            ("SerieId", chapter.serie_id.to_string()),
            ("Number", chapter.number.to_string()),
        ];
        if let Some(title) = &chapter.title {
            fields.push(("Title", title.clone()));
        }
        fields.extend(date_fields(chapter.creation, chapter.last_modification));
        self.post_archive(path, &fields, archive).await
    }

    /// No timeout: a chapter takes as long as the link needs.
    async fn post_archive(
        &self,
        path: &str,
        fields: &[(&'static str, String)],
        archive: Bytes,
    ) -> Result<(), ApiError> {
        let url = self.url(path)?;
        self.send_form(&Method::POST, &url, |http| {
            let form = fields
                .iter()
                .fold(Form::new(), |form, (name, value)| form.text(*name, value.clone()));
            // Shared between the attempts, not copied.
            let part = Part::stream(archive.clone()).file_name("chapter.cbz");
            http.post(url.clone()).multipart(form.part("file", part))
        })
        .await
    }

    /// Sends a form, again while the server is busy. A form is consumed by its request: built again for each.
    ///
    /// The server refuses an access token before it reads the form, then closes the connection: the client may lose it
    /// while still sending, the refusal unread. So a lost connection has the token tried by a small call, which renews
    /// it if it was refused, and the form is sent once more if it was renewed.
    async fn send_form(
        &self,
        method: &Method,
        url: &Url,
        request: impl Fn(&Client) -> RequestBuilder,
    ) -> Result<(), ApiError> {
        let mut retries = 0;
        let mut token_tried = false;
        loop {
            let (_, generation) = self.current_token()?;
            match self.send_authorized(&request).await {
                Err(ApiError::Unreachable) if !token_tried => {
                    token_tried = true;
                    let tried = self.my_permissions().await;
                    if let Err(error) = tried
                        && error.is_authentication_lost()
                    {
                        return Err(error);
                    }
                    if self.current_token()?.1 == generation {
                        log_failure(method, url, &ApiError::Unreachable);
                        return Err(ApiError::Unreachable);
                    }
                }
                Err(error) if error.status() == Some(StatusCode::SERVICE_UNAVAILABLE) && retries < BUSY_RETRIES => {
                    retries += 1;
                    tokio::time::sleep(jittered(self.busy_delay)).await;
                }
                result => {
                    return result.map(drop).inspect_err(|error| log_failure(method, url, error));
                }
            }
        }
    }

    async fn delete_unit(&self, path: &str) -> Result<(), ApiError> {
        let url = self.url(path)?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    async fn get_bytes(&self, path: &str) -> Result<Vec<u8>, ApiError> {
        self.get_bytes_within(path, IMAGE_TIMEOUT).await
    }

    async fn get_bytes_within(&self, path: &str, timeout: Duration) -> Result<Vec<u8>, ApiError> {
        let url = self.url(path)?;
        let response = self
            .send(&Method::GET, &url, |http| http.get(url.clone()).timeout(timeout))
            .await?;
        let bytes = response
            .bytes()
            .await
            .map_err(ApiError::from)
            .inspect_err(|error| log_failure(&Method::GET, &url, error))?;
        Ok(bytes.to_vec())
    }

    /// An image through the cache, `None` when the server refuses with `missing`. The cached copy is sent back only
    /// after the server's `304` to its ETag; a `404` drops it.
    async fn get_image(&self, path: &str, missing: ErrorCode) -> Result<Option<Vec<u8>>, ApiError> {
        match self.get_cached_bytes(path).await {
            Err(ApiError::Refused { code, .. }) if code == missing => Ok(None),
            result => result.map(Some),
        }
    }

    async fn get_cached_bytes(&self, path: &str) -> Result<Vec<u8>, ApiError> {
        let url = self.url(path)?;
        let cached = self.cache.get(&url);
        let etag = cached
            .as_ref()
            .and_then(|cached| HeaderValue::from_str(&cached.etag).ok());
        let result = self
            .send_authorized(|http| {
                let request = http.get(url.clone()).timeout(IMAGE_TIMEOUT);
                match &etag {
                    Some(etag) => request.header(IF_NONE_MATCH, etag.clone()),
                    None => request,
                }
            })
            .await;
        let response = match result {
            Ok(response) => response,
            Err(error) if error.status() == Some(StatusCode::NOT_MODIFIED) && etag.is_some() => {
                return Ok(cached.map(|cached| cached.content).unwrap_or_default());
            }
            Err(error) => {
                if error.status() == Some(StatusCode::NOT_FOUND) {
                    self.cache.remove(&url);
                }
                log_failure(&Method::GET, &url, &error);
                return Err(error);
            }
        };
        let etag = response
            .headers()
            .get(ETAG)
            .and_then(|etag| etag.to_str().ok())
            .map(str::to_owned);
        let content = response
            .bytes()
            .await
            .map_err(ApiError::from)
            .inspect_err(|error| log_failure(&Method::GET, &url, error))?
            .to_vec();
        if let Some(etag) = etag
            && !content.is_empty()
        {
            let entry = CachedResponse { etag, content };
            self.cache.set(&url, &entry);
            return Ok(entry.content);
        }
        Ok(content)
    }

    async fn lookup<T: DeserializeOwned>(&self, path: &str, ids: &[i64]) -> Result<Vec<T>, ApiError> {
        let url = self.url(path)?;
        let mut all = Vec::with_capacity(ids.len());
        for batch in ids.chunks(LOOKUP_BATCH) {
            let response = self
                .send(&Method::POST, &url, |http| {
                    http.post(url.clone()).json(batch).timeout(CALL_TIMEOUT)
                })
                .await?;
            let batch = read_json::<Vec<T>>(response)
                .await
                .inspect_err(|error| log_failure(&Method::POST, &url, error))?;
            all.extend(batch);
        }
        Ok(all)
    }

    /// Sends with the access token, logging a failure by `method` and the path of `url`. A rejected token is
    /// refreshed once and the request sent again; a short rate limit is waited out.
    async fn send(
        &self,
        method: &Method,
        url: &Url,
        request: impl Fn(&Client) -> RequestBuilder,
    ) -> Result<Response, ApiError> {
        self.send_authorized(request)
            .await
            .inspect_err(|error| log_failure(method, url, error))
    }

    async fn send_authorized(&self, request: impl Fn(&Client) -> RequestBuilder) -> Result<Response, ApiError> {
        let mut rate_limited = 0;
        loop {
            let (token, generation) = self.current_token()?;
            let mut response = request(&self.http).bearer_auth(token).send().await?;

            if response.status() == StatusCode::UNAUTHORIZED {
                let body = response.text().await.unwrap_or_default();
                if ErrorCode::parse_body(&body) != Some(ErrorCode::InvalidToken) {
                    return Err(ApiError::from_body(StatusCode::UNAUTHORIZED, body));
                }
                tracing::info!("access token rejected; refreshing");
                self.refresh_after(generation).await?;
                let (token, _) = self.current_token()?;
                response = request(&self.http).bearer_auth(token).send().await?;
            }

            if response.status() == StatusCode::TOO_MANY_REQUESTS
                && rate_limited < RATE_LIMIT_RETRIES
                && let Some(wait) = retry_after(&response).filter(|wait| *wait <= MAX_RATE_LIMIT_WAIT)
            {
                rate_limited += 1;
                tokio::time::sleep(wait).await;
                continue;
            }
            return checked(response).await;
        }
    }

    /// Renews the tokens rejected at `generation`, unless they were replaced since. Fails when the session is over.
    async fn refresh_after(&self, generation: u64) -> Result<(), ApiError> {
        let _refreshing = self.refreshing.lock().await;
        let refresh = {
            let session = self.session.read().unwrap();
            match &session.tokens {
                Some(_) if session.generation != generation => return Ok(()),
                Some(tokens) => tokens.refresh.clone(),
                None => return Err(ApiError::NotSignedIn),
            }
        };

        let url = self.url("api/auth/refresh")?;
        let result: Result<UserLoginResultDto, ApiError> = async {
            let response = self
                .http
                .post(url.clone())
                .json(&TokenRefreshRequestDto { refresh_token: refresh })
                .timeout(CALL_TIMEOUT)
                .send()
                .await?;
            read_json(checked(response).await?).await
        }
        .await;
        match result {
            Ok(result) => {
                // Signed out or in again meanwhile: the session refreshed is no longer this one's.
                let mut session = self.session.write().unwrap();
                if session.generation == generation {
                    self.replace_tokens(
                        &mut session,
                        Some(Tokens {
                            access: result.access_token,
                            refresh: result.refresh_token,
                        }),
                    );
                }
                Ok(())
            }
            Err(error) => {
                log_failure(&Method::POST, &url, &error);
                if error.is_authentication_lost() {
                    let mut session = self.session.write().unwrap();
                    if session.generation == generation {
                        self.replace_tokens(&mut session, None);
                    }
                }
                Err(error)
            }
        }
    }

    fn current_token(&self) -> Result<(String, u64), ApiError> {
        let session = self.session.read().unwrap();
        let tokens = session.tokens.as_ref().ok_or(ApiError::NotSignedIn)?;
        Ok((tokens.access.clone(), session.generation))
    }

    fn set_tokens(&self, tokens: Option<Tokens>) {
        self.replace_tokens(&mut self.session.write().unwrap(), tokens);
    }

    fn replace_tokens(&self, session: &mut Session, tokens: Option<Tokens>) {
        let refresh = tokens.as_ref().map(|tokens| tokens.refresh.clone());
        session.tokens = tokens;
        session.generation += 1;
        self.refresh_token.send_if_modified(|current| {
            let changed = *current != refresh;
            *current = refresh;
            changed
        });
    }

    fn url(&self, path: &str) -> Result<Url, ApiError> {
        self.base.join(path).map_err(|_| ApiError::InvalidAddress)
    }
}

/// `path` with the pairs encoded as its query.
fn with_query(path: &str, pairs: &[(&str, &str)]) -> Result<String, ApiError> {
    let mut url = Url::parse("http://query.invalid").map_err(|_| ApiError::InvalidAddress)?;
    url.query_pairs_mut().extend_pairs(pairs);
    Ok(format!("{path}?{}", url.query().unwrap_or_default()))
}

/// `path`, which has a query already, with `maxAgeRating` added when there is a maximum.
fn with_max_age_rating(path: String, max_age_rating: Option<i32>) -> String {
    match max_age_rating {
        Some(value) => format!("{path}&maxAgeRating={value}"),
        None => path,
    }
}

/// The server address is left out: the log files are attached to bug reports. The query may name a folder, so it is a
/// `LogName`.
fn log_failure(method: &Method, url: &Url, error: &ApiError) {
    let request = match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().to_owned(),
    };
    tracing::warn!(%method, path = %LogName::request(request), %error, "call failed");
}

/// The permissions among the codes, the others (retired, or newer than this library) left out.
fn known(codes: Vec<i32>) -> Vec<Permission> {
    codes.into_iter().filter_map(Permission::from_code).collect()
}

fn credentials(username: &str, password: &str) -> UserLoginDto {
    UserLoginDto {
        username: username.to_owned(),
        password: password.to_owned(),
    }
}

async fn checked(response: Response) -> Result<Response, ApiError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.text().await.unwrap_or_default();
    Err(ApiError::from_body(status, body))
}

async fn read_json<T: DeserializeOwned>(response: Response) -> Result<T, ApiError> {
    let body = response.bytes().await?;
    serde_json::from_slice(&body).map_err(|error| ApiError::Decode(error.to_string()))
}

/// ±25%, so that clients turned away together do not come back together.
fn jittered(delay: Duration) -> Duration {
    // The keys of a `RandomState` differ from one to the next: enough randomness here.
    let random = RandomState::new().hash_one(0u8) % 501;
    delay.mul_f64(0.75 + random as f64 / 1000.0)
}

fn retry_after(response: &Response) -> Option<Duration> {
    let seconds: u64 = response
        .headers()
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Duration::from_secs(seconds))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::sync::mpsc;

    use super::{ApiError, CachedResponse, FileCache, ManaxApi, ResponseCache, Tokens};
    use crate::ErrorCode;

    fn tokens(refresh: &str) -> Option<Tokens> {
        Some(Tokens {
            access: "access".into(),
            refresh: refresh.into(),
        })
    }

    #[test]
    fn refresh_token_changes_follow_the_session() {
        let api = ManaxApi::new("localhost").unwrap();
        let mut changes = api.refresh_token_changes();
        assert_eq!(*changes.borrow_and_update(), None);

        api.set_tokens(tokens("first"));
        assert!(changes.has_changed().unwrap());
        assert_eq!(changes.borrow_and_update().as_deref(), Some("first"));

        api.set_tokens(tokens("first"));
        assert!(!changes.has_changed().unwrap(), "the same token is no change");

        api.set_tokens(tokens("second"));
        assert_eq!(changes.borrow_and_update().as_deref(), Some("second"));

        api.sign_out();
        assert_eq!(*changes.borrow_and_update(), None);
    }

    /// Answers each connection with the next of `responses`, sending the `If-None-Match` of each request on.
    async fn image_server(responses: Vec<&'static str>) -> (String, mpsc::UnboundedReceiver<Option<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (sender, receiver) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            for response in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 1024];
                while !request.ends_with(b"\r\n\r\n") {
                    let read = stream.read(&mut buffer).await.unwrap();
                    request.extend_from_slice(&buffer[..read]);
                }
                let request = String::from_utf8(request).unwrap();
                let if_none_match = request.lines().find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("if-none-match")
                        .then(|| value.trim().to_owned())
                });
                sender.send(if_none_match).unwrap();
                stream.write_all(response.as_bytes()).await.unwrap();
                stream.shutdown().await.unwrap();
            }
        });
        (address, receiver)
    }

    #[tokio::test]
    async fn images_are_cached_and_revalidated_by_etag() {
        let ok = "HTTP/1.1 200 OK\r\nETag: \"v1\"\r\nContent-Length: 6\r\nConnection: close\r\n\r\nposter";
        let not_modified = "HTTP/1.1 304 Not Modified\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n";
        let not_found = "HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\nConnection: close\r\n\r\n13";
        let (address, mut requests) = image_server(vec![ok, not_modified, not_found, ok]).await;
        let folder = tempfile::tempdir().unwrap();
        let cache = Arc::new(FileCache::new(folder.path()));
        let api = ManaxApi::with_cache(&address, cache.clone()).unwrap();
        api.set_tokens(tokens("refresh"));
        let url = api.url("api/series/1/poster").unwrap();

        // 200 stores.
        assert_eq!(api.serie_poster(1).await.unwrap().as_deref(), Some(&b"poster"[..]));
        assert_eq!(requests.recv().await.unwrap(), None);
        let stored = CachedResponse {
            etag: "\"v1\"".into(),
            content: b"poster".to_vec(),
        };
        assert_eq!(cache.get(&url), Some(stored.clone()));

        // 304 serves the cached bytes.
        cache.set(
            &url,
            &CachedResponse {
                etag: "\"v1\"".into(),
                content: b"cached".to_vec(),
            },
        );
        assert_eq!(api.serie_poster(1).await.unwrap().as_deref(), Some(&b"cached"[..]));
        assert_eq!(requests.recv().await.unwrap().as_deref(), Some("\"v1\""));

        // 404 drops.
        assert_eq!(api.serie_poster(1).await.unwrap(), None, "SerieHasNoPoster");
        assert_eq!(requests.recv().await.unwrap().as_deref(), Some("\"v1\""));
        assert_eq!(cache.get(&url), None);

        // Signing out clears.
        api.serie_poster(1).await.unwrap();
        assert!(cache.get(&url).is_some());
        api.sign_out();
        assert_eq!(cache.get(&url), None);
    }

    /// Answers each connection with the next of `responses` once its whole request is read, sending the request on.
    async fn upload_server(responses: Vec<&'static str>) -> (String, mpsc::UnboundedReceiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (sender, receiver) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            for response in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 1024];
                // The closing boundary of the form ends the request.
                while !request.ends_with(b"--\r\n") {
                    let read = stream.read(&mut buffer).await.unwrap();
                    assert!(read > 0, "request cut short");
                    request.extend_from_slice(&buffer[..read]);
                }
                sender.send(String::from_utf8(request).unwrap()).unwrap();
                stream.write_all(response.as_bytes()).await.unwrap();
                stream.shutdown().await.unwrap();
            }
        });
        (address, receiver)
    }

    #[tokio::test]
    async fn uploads_are_retried_while_the_server_is_busy() {
        let busy = "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 2\r\nConnection: close\r\n\r\n21";
        let ok = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let refused = "HTTP/1.1 412 Precondition Failed\r\nContent-Length: 2\r\nConnection: close\r\n\r\n17";
        let (address, mut requests) = upload_server(vec![busy, ok, refused]).await;
        let mut api = ManaxApi::new(&address).unwrap();
        api.busy_delay = Duration::from_millis(1);
        api.set_tokens(tokens("refresh"));

        api.replace_serie_poster(1, b"image", "poster.png").await.unwrap();
        for _ in 0..2 {
            let request = requests.recv().await.unwrap();
            assert!(request.starts_with("PUT /api/series/1/poster "), "{request}");
            assert!(request.contains("name=\"file\"; filename=\"poster.png\""), "{request}");
            assert!(request.contains("\r\n\r\nimage\r\n"), "{request}");
            assert!(!request.contains("if-none-match"), "{request}");
        }

        let error = api.upload_serie_poster(1, b"image", "poster.png").await.unwrap_err();
        assert!(matches!(
            error,
            ApiError::Refused {
                code: ErrorCode::PosterAlreadyExists,
                ..
            }
        ));
        assert!(requests.recv().await.unwrap().contains("if-none-match: *"));
    }

    #[tokio::test]
    async fn chapters_are_sent_with_their_fields_again_while_the_server_is_busy() {
        let busy = "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 3\r\nConnection: close\r\n\r\n161";
        let accepted = "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let (address, mut requests) = upload_server(vec![busy, accepted]).await;
        let mut api = ManaxApi::new(&address).unwrap();
        api.busy_delay = Duration::from_millis(1);
        api.set_tokens(tokens("refresh"));

        let chapter = crate::dto::chapter::NewChapterDto {
            number: 4,
            serie_id: 7,
            ..Default::default()
        };
        api.upload_chapter(&chapter, &b"archive"[..]).await.unwrap();
        for _ in 0..2 {
            let request = requests.recv().await.unwrap();
            assert!(request.starts_with("POST /api/chapters "), "{request}");
            assert!(request.contains("name=\"SerieId\"\r\n\r\n7\r\n"), "{request}");
            assert!(request.contains("name=\"Number\"\r\n\r\n4\r\n"), "{request}");
            assert!(!request.contains("Title"), "{request}");
            assert!(request.contains("\r\n\r\narchive\r\n"), "{request}");
            assert!(request.contains("content-length: "), "{request}");
        }
    }

    /// Answers each connection with the next of `responses` once the head of its request is read, or closes it unanswered
    /// when there is none, sending the first line of the request on.
    async fn closing_server(responses: Vec<Option<String>>) -> (ManaxApi, mpsc::UnboundedReceiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = ManaxApi::new(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        api.set_tokens(tokens("refresh"));
        let (sender, receiver) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            for response in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 1024];
                while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                    let read = stream.read(&mut buffer).await.unwrap();
                    assert!(read > 0, "request cut short");
                    request.extend_from_slice(&buffer[..read]);
                }
                let request = String::from_utf8_lossy(&request);
                sender.send(request.lines().next().unwrap().to_owned()).unwrap();
                if let Some(response) = response {
                    stream.write_all(response.as_bytes()).await.unwrap();
                    stream.shutdown().await.unwrap();
                    // The rest of the request, for the answer not to be lost with it.
                    while stream.read(&mut buffer).await.is_ok_and(|read| read > 0) {}
                }
            }
        });
        (api, receiver)
    }

    fn answer(status: &str, body: &str) -> Option<String> {
        let length = body.len();
        Some(format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        ))
    }

    const SENT: &str = "POST /api/chapters HTTP/1.1";
    const TRIED: &str = "GET /api/me/permissions HTTP/1.1";
    const RENEWED: &str = "POST /api/auth/refresh HTTP/1.1";

    #[tokio::test]
    async fn an_upload_cut_by_the_refusal_of_its_token_is_sent_again() {
        let renewed = r#"{"accessToken":"new","refreshToken":"next","user":{"id":1,"username":"a","role":1,"ageRatingId":1,"creation":"2026-12-31T00:00:00Z"}}"#;
        let (api, mut requests) = closing_server(vec![
            None,
            answer("401 Unauthorized", "122"),
            answer("200 OK", renewed),
            answer("200 OK", "[]"),
            answer("202 Accepted", ""),
        ])
        .await;
        let chapter = crate::dto::chapter::NewChapterDto::default();
        api.upload_chapter(&chapter, &b"archive"[..]).await.unwrap();
        for expected in [SENT, TRIED, RENEWED, TRIED, SENT] {
            assert_eq!(requests.recv().await.unwrap(), expected);
        }
    }

    #[tokio::test]
    async fn an_upload_cut_with_a_token_still_good_is_not_sent_again() {
        let (api, mut requests) = closing_server(vec![None, answer("200 OK", "[]")]).await;
        let chapter = crate::dto::chapter::NewChapterDto::default();
        let error = api.upload_chapter(&chapter, &b"archive"[..]).await.unwrap_err();
        assert!(matches!(error, ApiError::Unreachable), "{error:?}");
        for expected in [SENT, TRIED] {
            assert_eq!(requests.recv().await.unwrap(), expected);
        }
        assert!(requests.recv().await.is_none());
    }
}

#[cfg(test)]
mod authority_tests {
    use super::ManaxApi;

    #[test]
    fn authority_names_the_port_only_when_not_the_default() {
        let authority = |address| ManaxApi::new(address).unwrap().authority();
        assert_eq!(authority("http://localhost:5246"), "localhost:5246");
        assert_eq!(authority("https://manga.example:443/base"), "manga.example");
    }
}
