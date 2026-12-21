//! The receiving end of the push channel (see [`notification`]).

use std::pin::pin;
use std::time::Duration;

use futures_util::StreamExt;
use futures_util::future::{Either, select};
use reqwest::Url;
use reqwest::header::{AUTHORIZATION, HeaderValue};
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

use super::{CALL_TIMEOUT, ManaxApi};
use crate::ErrorCode;
use crate::notification::{self, Notification};

/// The first wait before connecting again; it doubles on each failure up to `MAX_RETRY_WAIT`.
const FIRST_RETRY_WAIT: Duration = Duration::from_secs(1);
const MAX_RETRY_WAIT: Duration = Duration::from_secs(30);

/// How one connection ended.
enum Ended {
    /// The session is over, or nobody receives the events any more: stop.
    Stop,
    /// The access token was rejected and renewed: connect again at once.
    Renewed,
    /// Dropped or refused for another reason: connect again after a wait.
    Dropped,
}

impl ManaxApi {
    /// Receives the push channel into `events` until the session ends or `events` is dropped. Every drop is followed by
    /// a new connection with the current access token (renewed first when rejected), waiting longer after each failed
    /// one; each connection starts with [`Notification::Connected`], on which the receiver resyncs.
    pub async fn receive_notifications(&self, events: mpsc::Sender<Notification>) {
        let mut session = self.refresh_token_changes();
        let mut wait = FIRST_RETRY_WAIT;
        loop {
            let ended = or_stopped(self.connect_once(&events, &mut wait), &mut session, &events).await;
            match ended {
                None | Some(Ended::Stop) => {
                    tracing::info!("push channel stopped");
                    return;
                }
                Some(Ended::Renewed) => {}
                Some(Ended::Dropped) => {
                    if or_stopped(tokio::time::sleep(wait), &mut session, &events)
                        .await
                        .is_none()
                    {
                        tracing::info!("push channel stopped");
                        return;
                    }
                    wait = (wait * 2).min(MAX_RETRY_WAIT);
                }
            }
        }
    }

    /// Connects once and forwards the events until the connection ends. `wait` goes back to its first value once
    /// connected.
    async fn connect_once(&self, events: &mpsc::Sender<Notification>, wait: &mut Duration) -> Ended {
        let Ok((token, generation)) = self.current_token() else {
            return Ended::Stop;
        };
        let Some(url) = channel_url(&self.base) else {
            tracing::warn!("push channel: no WebSocket address for the server");
            return Ended::Stop;
        };
        let mut request = match url.as_str().into_client_request() {
            Ok(request) => request,
            Err(error) => {
                tracing::warn!(%error, "push channel: invalid request");
                return Ended::Stop;
            }
        };
        let Ok(bearer) = HeaderValue::from_str(&format!("Bearer {token}")) else {
            return Ended::Stop;
        };
        request.headers_mut().insert(AUTHORIZATION, bearer);

        let mut socket = match tokio::time::timeout(CALL_TIMEOUT, tokio_tungstenite::connect_async(request)).await {
            Err(_) => {
                tracing::warn!("push channel: connection timed out");
                return Ended::Dropped;
            }
            Ok(Err(WsError::Http(response))) => {
                let status = response.status();
                let body = response
                    .body()
                    .as_deref()
                    .map(String::from_utf8_lossy)
                    .unwrap_or_default();
                let code = ErrorCode::parse_body(&body);
                if status.as_u16() != 401 {
                    tracing::warn!(%status, "push channel refused");
                    return Ended::Dropped;
                }
                if code != Some(ErrorCode::InvalidToken) {
                    tracing::warn!(%status, "push channel refused the session");
                    return Ended::Stop;
                }
                tracing::info!("push channel: access token rejected; refreshing");
                return match self.refresh_after(generation).await {
                    Ok(()) => Ended::Renewed,
                    Err(error) if error.is_authentication_lost() => Ended::Stop,
                    Err(_) => Ended::Dropped,
                };
            }
            Ok(Err(error)) => {
                // The text of a connection error may name the server: only its kind is logged.
                tracing::warn!(error = error_kind(&error), "push channel: could not connect");
                return Ended::Dropped;
            }
            Ok(Ok((socket, _))) => socket,
        };
        tracing::info!("push channel connected");
        *wait = FIRST_RETRY_WAIT;

        // Pings are answered by the socket while it reads.
        loop {
            let frame = match tokio::time::timeout(self.silence_limit, socket.next()).await {
                Ok(Some(frame)) => frame,
                Ok(None) => break,
                // The server pings: it is gone, or the network is, without a word (a computer that slept).
                Err(_) => {
                    tracing::warn!("push channel: silent for too long");
                    break;
                }
            };
            match frame {
                Ok(Message::Text(text)) => match serde_json::from_str::<Notification>(&text) {
                    Ok(event) => {
                        if events.send(event).await.is_err() {
                            return Ended::Stop;
                        }
                    }
                    Err(error) => tracing::warn!(%error, "push channel: unreadable event"),
                },
                Ok(Message::Close(_)) => break,
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(error = error_kind(&error), "push channel: connection failed");
                    break;
                }
            }
        }
        tracing::info!("push channel dropped");
        Ended::Dropped
    }
}

/// Runs `work` until it ends, or until the session is over or nobody receives the events any more (`None`).
async fn or_stopped<T>(
    work: impl Future<Output = T>,
    session: &mut watch::Receiver<Option<String>>,
    events: &mpsc::Sender<Notification>,
) -> Option<T> {
    let stopped = async {
        select(pin!(session.wait_for(Option::is_none)), pin!(events.closed())).await;
    };
    match select(pin!(work), pin!(stopped)).await {
        Either::Left((output, _)) => Some(output),
        Either::Right(_) => None,
    }
}

/// The address of the push channel: the server's, `http` as `ws` and `https` as `wss`.
fn channel_url(base: &Url) -> Option<Url> {
    let mut url = base.join(notification::PATH.trim_start_matches('/')).ok()?;
    let scheme = match url.scheme() {
        "http" => "ws",
        "https" => "wss",
        _ => return None,
    };
    url.set_scheme(scheme).ok()?;
    Some(url)
}

fn error_kind(error: &WsError) -> &'static str {
    match error {
        WsError::ConnectionClosed | WsError::AlreadyClosed => "closed",
        WsError::Io(_) => "io",
        WsError::Tls(_) => "tls",
        WsError::Capacity(_) => "capacity",
        WsError::Protocol(_) => "protocol",
        WsError::WriteBufferFull(_) => "write buffer full",
        WsError::Utf8(_) => "utf8",
        WsError::AttackAttempt => "attack attempt",
        WsError::Url(_) => "url",
        WsError::Http(_) => "http",
        WsError::HttpFormat(_) => "http format",
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use futures_util::SinkExt;
    use reqwest::Url;
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::mpsc;
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
    use tokio_tungstenite::tungstenite::http::StatusCode;

    use super::channel_url;
    use crate::api::{ManaxApi, Tokens};
    use crate::notification::{Notification, NotificationType};

    #[test]
    fn channel_url_follows_the_scheme_and_base_path() {
        let url = |base: &str| channel_url(&Url::parse(base).unwrap()).unwrap().to_string();
        assert_eq!(url("http://host:5000/"), "ws://host:5000/notificationHub");
        assert_eq!(url("https://host/manax/"), "wss://host/manax/notificationHub");
    }

    fn signed_in(address: &str, access: &str) -> Arc<ManaxApi> {
        let api = ManaxApi::new(address).unwrap();
        api.set_tokens(Some(Tokens {
            access: access.into(),
            refresh: "refresh".into(),
        }));
        Arc::new(api)
    }

    /// Accepts one WebSocket connection whose bearer token is checked: `None` when it is not `access`, after
    /// answering 401 with `code`.
    async fn accept(
        stream: TcpStream,
        access: &str,
        code: &str,
    ) -> Option<tokio_tungstenite::WebSocketStream<TcpStream>> {
        let expected = format!("Bearer {access}");
        let code = code.to_owned();
        let check = move |request: &Request, response: Response| -> Result<Response, ErrorResponse> {
            assert_eq!(request.uri().path(), "/notificationHub");
            let bearer = request
                .headers()
                .get("authorization")
                .and_then(|value| value.to_str().ok());
            if bearer == Some(expected.as_str()) {
                return Ok(response);
            }
            let mut refused = ErrorResponse::new(Some(code));
            *refused.status_mut() = StatusCode::UNAUTHORIZED;
            Err(refused)
        };
        tokio_tungstenite::accept_hdr_async(stream, check).await.ok()
    }

    /// Answers a plain HTTP `api/auth/refresh` with new tokens.
    async fn answer_refresh(mut stream: TcpStream, access: &str) {
        let mut request = Vec::new();
        let mut buffer = [0; 1024];
        while !String::from_utf8_lossy(&request).contains("\r\n\r\n") {
            let read = stream.read(&mut buffer).await.unwrap();
            request.extend_from_slice(&buffer[..read]);
        }
        assert!(String::from_utf8_lossy(&request).starts_with("POST /api/auth/refresh "));
        let body = json!({
            "accessToken": access, "refreshToken": "refresh2",
            "user": {"id": 2, "username": "u", "role": 3, "ageRatingId": 1, "creation": "2026-12-09T10:20:30Z",
                "lastLogin": null}
        })
        .to_string();
        let response = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).await.unwrap();
    }

    async fn send(socket: &mut tokio_tungstenite::WebSocketStream<TcpStream>, event: &Notification) {
        let text = serde_json::to_string(event).unwrap();
        socket.send(Message::Text(text.into())).await.unwrap();
    }

    async fn next(events: &mut mpsc::Receiver<Notification>) -> Notification {
        tokio::time::timeout(Duration::from_secs(10), events.recv())
            .await
            .expect("no event in time")
            .expect("the receiver stopped")
    }

    #[tokio::test]
    async fn renews_a_rejected_token_and_reconnects_after_a_drop() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = signed_in(&listener.local_addr().unwrap().to_string(), "old");
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            assert!(accept(stream, "new", "\"InvalidToken\"").await.is_none());
            let (stream, _) = listener.accept().await.unwrap();
            answer_refresh(stream, "new").await;

            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = accept(stream, "new", "").await.unwrap();
            send(&mut socket, &Notification::Connected).await;
            send(&mut socket, &Notification::SerieDeleted(7)).await;
            socket.close(None).await.unwrap();

            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = accept(stream, "new", "").await.unwrap();
            send(&mut socket, &Notification::Connected).await;
            socket
        });

        let (sender, mut events) = mpsc::channel(8);
        let receiver = tokio::spawn({
            let api = api.clone();
            async move { api.receive_notifications(sender).await }
        });
        assert_eq!(next(&mut events).await.kind(), NotificationType::Connected);
        assert!(matches!(next(&mut events).await, Notification::SerieDeleted(7)));
        assert_eq!(next(&mut events).await.kind(), NotificationType::Connected);
        let _socket = server.await.unwrap();

        api.sign_out();
        tokio::time::timeout(Duration::from_secs(5), receiver)
            .await
            .expect("the receiver goes on after sign-out")
            .unwrap();
    }

    #[tokio::test]
    async fn a_silent_connection_is_dropped_and_a_pinged_one_kept() {
        let limit = Duration::from_millis(400);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut api = ManaxApi::new(&listener.local_addr().unwrap().to_string()).unwrap();
        api.silence_limit = limit;
        api.set_tokens(Some(Tokens {
            access: "access".into(),
            refresh: "refresh".into(),
        }));
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut pinged = accept(stream, "access", "").await.unwrap();
            // Longer than the limit in all, with nothing but pings: still the same connection.
            for _ in 0..6 {
                tokio::time::sleep(limit / 4).await;
                pinged.send(Message::Ping(Default::default())).await.unwrap();
            }
            send(&mut pinged, &Notification::SerieDeleted(7)).await;
            // Now silent, and left open.
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = accept(stream, "access", "").await.unwrap();
            send(&mut socket, &Notification::Connected).await;
            (pinged, socket)
        });

        let (sender, mut events) = mpsc::channel(8);
        tokio::spawn(async move { api.receive_notifications(sender).await });
        assert!(matches!(next(&mut events).await, Notification::SerieDeleted(7)));
        assert_eq!(next(&mut events).await.kind(), NotificationType::Connected);
        server.await.unwrap();
    }

    #[tokio::test]
    async fn stops_when_the_session_is_refused() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let api = signed_in(&listener.local_addr().unwrap().to_string(), "old");
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            accept(stream, "new", "\"TokenRequired\"").await;
        });
        let (sender, mut events) = mpsc::channel(8);
        tokio::time::timeout(Duration::from_secs(5), api.receive_notifications(sender))
            .await
            .expect("the receiver goes on after a refused session");
        assert!(events.recv().await.is_none());
    }
}
