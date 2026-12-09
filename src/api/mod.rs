mod error;

use std::sync::RwLock;
use std::time::Duration;

use reqwest::header::RETRY_AFTER;
use reqwest::{Client, RequestBuilder, Response, StatusCode, Url};
use serde::de::DeserializeOwned;

pub use error::ApiError;

use crate::ErrorCode;
use crate::dto::chapter::{ChapterDto, PageSizeDto};
use crate::dto::permission::Permission;
use crate::dto::serie::SerieDto;
use crate::dto::setting::SettingsDataDto;
use crate::dto::user::{TokenRefreshRequestDto, UserDto, UserLoginDto, UserLoginResultDto};

const CALL_TIMEOUT: Duration = Duration::from_secs(5);
/// Pages and posters are larger, and the server reads them out of an archive.
const IMAGE_TIMEOUT: Duration = Duration::from_secs(30);
/// The most ids `lookup` endpoints take at once.
const LOOKUP_BATCH: usize = 1000;
/// Rate-limited calls wait for the server's Retry-After this many times, when it is short.
const RATE_LIMIT_RETRIES: u32 = 3;
const MAX_RATE_LIMIT_WAIT: Duration = Duration::from_secs(10);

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
}

impl ManaxApi {
    pub fn new(address: &str) -> Result<Self, ApiError> {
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
        })
    }

    pub fn is_signed_in(&self) -> bool {
        self.session.read().unwrap().tokens.is_some()
    }

    pub fn sign_out(&self) {
        self.set_tokens(None);
    }

    pub async fn login(&self, username: &str, password: &str) -> Result<UserDto, ApiError> {
        let body = UserLoginDto {
            username: username.to_owned(),
            password: password.to_owned(),
        };
        let response = self
            .http
            .post(self.url("api/auth/login")?)
            .json(&body)
            .timeout(CALL_TIMEOUT)
            .send()
            .await?;
        let result: UserLoginResultDto = read_json(checked(response).await?).await?;
        self.set_tokens(Some(Tokens {
            access: result.access_token,
            refresh: result.refresh_token,
        }));
        Ok(result.user)
    }

    /// The permissions of the signed-in user.
    pub async fn my_permissions(&self) -> Result<Vec<Permission>, ApiError> {
        self.get_json("api/me/permissions").await
    }

    pub async fn serie_ids(&self) -> Result<Vec<i64>, ApiError> {
        self.get_json("api/series").await
    }

    pub async fn serie(&self, id: i64) -> Result<SerieDto, ApiError> {
        self.get_json(&format!("api/series/{id}")).await
    }

    /// The series of these ids that exist and are visible; unknown ids are left out.
    pub async fn series(&self, ids: &[i64]) -> Result<Vec<SerieDto>, ApiError> {
        self.lookup("api/series/lookup", ids).await
    }

    /// None when the serie has no poster.
    pub async fn serie_poster(&self, id: i64) -> Result<Option<Vec<u8>>, ApiError> {
        match self.get_bytes(&format!("api/series/{id}/poster")).await {
            Err(ApiError::Refused {
                code: ErrorCode::SerieHasNoPoster,
                ..
            }) => Ok(None),
            result => result.map(Some),
        }
    }

    /// The ids of the chapters of a serie, by number.
    pub async fn serie_chapter_ids(&self, serie_id: i64) -> Result<Vec<i64>, ApiError> {
        self.get_json(&format!("api/series/{serie_id}/chapters")).await
    }

    pub async fn chapters(&self, ids: &[i64]) -> Result<Vec<ChapterDto>, ApiError> {
        self.lookup("api/chapters/lookup", ids).await
    }

    /// The size of every page, in page order, so a reader can lay a chapter out before any image arrives.
    pub async fn chapter_page_sizes(&self, chapter_id: i64) -> Result<Vec<PageSizeDto>, ApiError> {
        self.get_json(&format!("api/chapters/{chapter_id}/page-sizes")).await
    }

    /// The encoded image of a page, numbered from 0.
    pub async fn chapter_page(&self, chapter_id: i64, number: u32) -> Result<Vec<u8>, ApiError> {
        self.get_bytes(&format!("api/chapters/{chapter_id}/pages/{number}"))
            .await
    }

    pub async fn server_settings(&self) -> Result<SettingsDataDto, ApiError> {
        self.get_json("api/settings").await
    }

    /// Refused with `InvalidSettings` when they break a rule of `SettingsDataDto::validate`.
    pub async fn set_server_settings(&self, settings: &SettingsDataDto) -> Result<(), ApiError> {
        let url = self.url("api/settings")?;
        self.send(|http| http.put(url.clone()).json(settings).timeout(CALL_TIMEOUT))
            .await?;
        Ok(())
    }

    async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        let url = self.url(path)?;
        read_json(self.send(|http| http.get(url.clone()).timeout(CALL_TIMEOUT)).await?).await
    }

    async fn get_bytes(&self, path: &str) -> Result<Vec<u8>, ApiError> {
        let url = self.url(path)?;
        let response = self.send(|http| http.get(url.clone()).timeout(IMAGE_TIMEOUT)).await?;
        Ok(response.bytes().await?.to_vec())
    }

    async fn lookup<T: DeserializeOwned>(&self, path: &str, ids: &[i64]) -> Result<Vec<T>, ApiError> {
        let url = self.url(path)?;
        let mut all = Vec::with_capacity(ids.len());
        for batch in ids.chunks(LOOKUP_BATCH) {
            let response = self
                .send(|http| http.post(url.clone()).json(batch).timeout(CALL_TIMEOUT))
                .await?;
            all.extend(read_json::<Vec<T>>(response).await?);
        }
        Ok(all)
    }

    /// Sends with the access token. A rejected token is refreshed once and the request sent again; a short rate
    /// limit is waited out.
    async fn send(&self, request: impl Fn(&Client) -> RequestBuilder) -> Result<Response, ApiError> {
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

        let response = self
            .http
            .post(self.url("api/auth/refresh")?)
            .json(&TokenRefreshRequestDto { refresh_token: refresh })
            .timeout(CALL_TIMEOUT)
            .send()
            .await?;
        match checked(response).await {
            Ok(response) => {
                let result: UserLoginResultDto = read_json(response).await?;
                self.set_tokens(Some(Tokens {
                    access: result.access_token,
                    refresh: result.refresh_token,
                }));
                Ok(())
            }
            Err(error) => {
                tracing::warn!(error = %error.key(), "access token refresh failed");
                if error.is_authentication_lost() {
                    let mut session = self.session.write().unwrap();
                    if session.generation == generation {
                        session.tokens = None;
                        session.generation += 1;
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
        let mut session = self.session.write().unwrap();
        session.tokens = tokens;
        session.generation += 1;
    }

    fn url(&self, path: &str) -> Result<Url, ApiError> {
        self.base.join(path).map_err(|_| ApiError::InvalidAddress)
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
