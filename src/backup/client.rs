//! The sending side of the [`backup`](super) protocol, shared by the main server (pushing) and the backup program
//! (restoring): HTTP/1.1 over TLS, the certificate trusted by its SHA-256 fingerprint alone.
//!
//! [`Connection`] is one connection with the key, the version header and the host set on every request, and
//! [`ClientError`] tells apart a server that is not there, a wrong fingerprint, a wrong key, another protocol version
//! and any other refusal. The calls themselves (`inventory`, sending a file...) stay with each side, as do retries and
//! the choice of timeouts.

use std::fmt::Display;
use std::future::{Future, poll_fn};
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use hyper::body::{Body, Bytes, Incoming};
use hyper::client::conn::http1::{self, SendRequest};
use hyper::http::request::Builder;
use hyper::{Request, StatusCode, header};
use hyper_util::rt::TokioIo;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use tokio_rustls::rustls::crypto::{CryptoProvider, aws_lc_rs, verify_tls12_signature, verify_tls13_signature};
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use tokio_rustls::rustls::{
    CertificateError, CipherSuite, ClientConfig, DigitallySignedStruct, Error as TlsError, SignatureScheme,
};

use super::{PROTOCOL_VERSION, VERSION_HEADER};
use crate::dto::backup::BackupError;

/// To connect, TLS and HTTP handshake included.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("the backup server cannot be reached: {0}")]
    Unreachable(String),
    #[error("the certificate of the backup server does not have the expected fingerprint")]
    Fingerprint,
    #[error("the backup server refuses this key")]
    WrongKey,
    #[error("the backup server speaks another protocol version")]
    WrongVersion,
    #[error("the backup server does not hold what is asked")]
    NotHeld,
    #[error("the backup server answered {0}")]
    Refused(StatusCode),
    /// Something wrong on this side: a query that cannot be built, an unreadable answer.
    #[error("{0}")]
    Local(String),
}

impl ClientError {
    pub fn local(error: impl Display) -> Self {
        Self::Local(error.to_string())
    }

    fn unreachable(error: impl Display) -> Self {
        Self::Unreachable(error.to_string())
    }

    /// What the owner is told.
    pub fn code(&self) -> BackupError {
        match self {
            Self::Unreachable(_) => BackupError::Unreachable,
            Self::Fingerprint => BackupError::WrongFingerprint,
            Self::WrongKey => BackupError::WrongKey,
            Self::WrongVersion => BackupError::WrongVersion,
            Self::Refused(StatusCode::INSUFFICIENT_STORAGE) => BackupError::NoSpace,
            Self::NotHeld | Self::Refused(_) | Self::Local(_) => BackupError::Other,
        }
    }
}

/// The SHA-256 of a certificate as the protocol writes it: 64 lowercase hexadecimal digits.
pub fn fingerprint(certificate: &[u8]) -> String {
    hex(&Sha256::digest(certificate))
}

/// Lowercase hexadecimal, two digits a byte.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A fingerprint as an owner may have written it: with colons, in either case.
fn normalized(fingerprint: &str) -> String {
    fingerprint.replace(':', "").to_ascii_lowercase()
}

#[derive(Debug)]
struct Pinned {
    expected: String,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        certificate: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        if fingerprint(certificate) == self.expected {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(TlsError::InvalidCertificate(
                CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        let algorithms = &self.provider.signature_verification_algorithms;
        verify_tls12_signature(message, certificate, signature, algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        let algorithms = &self.provider.signature_verification_algorithms;
        verify_tls13_signature(message, certificate, signature, algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

/// Whether this processor has instructions for AES.
fn has_aes() -> bool {
    #[cfg(target_arch = "x86_64")]
    let has = std::arch::is_x86_feature_detected!("aes");
    #[cfg(target_arch = "aarch64")]
    let has = std::arch::is_aarch64_feature_detected!("aes");
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    let has = false;
    has
}

/// The ciphers, the preferred first: the backup server takes the first it knows. Without instructions for AES (a
/// Raspberry Pi 4), ChaCha20 is several times faster, and as safe.
fn provider(aes: bool) -> CryptoProvider {
    let mut provider = aws_lc_rs::default_provider();
    if !aes {
        provider.cipher_suites.sort_by_key(|suite| {
            !matches!(
                suite.suite(),
                CipherSuite::TLS13_CHACHA20_POLY1305_SHA256
                    | CipherSuite::TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256
                    | CipherSuite::TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256
            )
        });
    }
    provider
}

/// One connection to a backup server. `B` is the type of the request bodies.
pub struct Connection<B> {
    sender: SendRequest<B>,
    address: String,
    key: String,
}

impl<B> Connection<B>
where
    B: Body + Send + 'static,
    B::Data: Send,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    /// `address` is `host:port`; `fingerprint` is taken with or without colons, in either case.
    pub async fn connect(address: &str, key: &str, fingerprint: &str) -> Result<Self, ClientError> {
        let provider = Arc::new(provider(has_aes()));
        let verifier = Pinned {
            expected: normalized(fingerprint),
            provider: provider.clone(),
        };
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(ClientError::local)?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        // The fingerprint names the server, not this.
        let name = ServerName::try_from("manax-backup").map_err(ClientError::local)?;
        let connecting = async {
            let stream = TcpStream::connect(address).await.map_err(ClientError::unreachable)?;
            let stream = TlsConnector::from(Arc::new(config))
                .connect(name, stream)
                .await
                .map_err(handshake_failure)?;
            http1::handshake(TokioIo::new(stream))
                .await
                .map_err(ClientError::unreachable)
        };
        let (sender, connection) = within(CONNECT_TIMEOUT, connecting).await??;
        // Ends with the sender; its errors reach the requests.
        tokio::spawn(async move {
            if let Err(error) = connection.await {
                tracing::debug!(%error, "backup connection ended");
            }
        });
        Ok(Self {
            sender,
            address: address.to_owned(),
            key: key.to_owned(),
        })
    }

    /// Whether the server closed the connection: the next request needs a new one.
    pub fn is_closed(&self) -> bool {
        self.sender.is_closed()
    }

    /// Sends `request` with the host, the key and the protocol version added, and waits `wait` for the answer to
    /// start. A refusal is an error; its body is not read.
    pub async fn send(
        &mut self,
        request: Builder,
        body: B,
        wait: Duration,
    ) -> Result<hyper::Response<Incoming>, ClientError> {
        let request: Request<B> = request
            .header(header::HOST, &self.address)
            .header(header::AUTHORIZATION, format!("Bearer {}", self.key))
            .header(VERSION_HEADER, PROTOCOL_VERSION)
            .body(body)
            .map_err(ClientError::local)?;
        let answering = async {
            self.sender.ready().await?;
            self.sender.send_request(request).await
        };
        let response = within(wait, answering).await?.map_err(ClientError::unreachable)?;
        match response.status() {
            status if status.is_success() => Ok(response),
            StatusCode::UNAUTHORIZED => Err(ClientError::WrongKey),
            StatusCode::UPGRADE_REQUIRED => Err(ClientError::WrongVersion),
            StatusCode::NOT_FOUND => Err(ClientError::NotHeld),
            status => Err(ClientError::Refused(status)),
        }
    }
}

/// The next piece of an answer, waiting at most `idle` for it; none at its end.
pub async fn next_chunk(body: &mut Incoming, idle: Duration) -> Result<Option<Bytes>, ClientError> {
    loop {
        let Some(frame) = within(idle, poll_fn(|context| Pin::new(&mut *body).poll_frame(context))).await? else {
            return Ok(None);
        };
        if let Ok(data) = frame.map_err(ClientError::unreachable)?.into_data() {
            return Ok(Some(data));
        }
    }
}

/// The whole of an answer, at most `limit` bytes, a piece at most `idle` after the one before.
pub async fn read_all(mut body: Incoming, limit: usize, idle: Duration) -> Result<Bytes, ClientError> {
    let mut all = Vec::new();
    while let Some(chunk) = next_chunk(&mut body, idle).await? {
        if all.len() + chunk.len() > limit {
            return Err(ClientError::local("the answer is larger than expected"));
        }
        all.extend_from_slice(&chunk);
    }
    Ok(all.into())
}

/// `route` with the fields of `query` as its query string, nulls left out. A query is a flat struct.
pub fn target(route: &str, query: &impl Serialize) -> Result<String, ClientError> {
    let Value::Object(fields) = serde_json::to_value(query).map_err(ClientError::local)? else {
        return Err(ClientError::local("a query must be a struct"));
    };
    let pairs: Vec<String> = fields
        .into_iter()
        .filter(|(_, value)| !value.is_null())
        .map(|(name, value)| {
            let value = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
            format!("{name}={}", encode(&value))
        })
        .collect();
    Ok(format!("{route}?{}", pairs.join("&")))
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

async fn within<T>(time: Duration, work: impl Future<Output = T>) -> Result<T, ClientError> {
    tokio::time::timeout(time, work)
        .await
        .map_err(|_| ClientError::unreachable("no answer in time"))
}

/// A refused certificate tells the fingerprint from a server that is not there: only the pinning verifier's own
/// failure counts, any other certificate error is a server that cannot be trusted or reached.
fn handshake_failure(error: io::Error) -> ClientError {
    let tls = error.get_ref().and_then(|source| source.downcast_ref::<TlsError>());
    match tls {
        Some(TlsError::InvalidCertificate(CertificateError::ApplicationVerificationFailure)) => {
            ClientError::Fingerprint
        }
        _ => ClientError::unreachable(error),
    }
}

#[cfg(test)]
mod tests;
