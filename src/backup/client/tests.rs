use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use hyper::body::{Body, Frame};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

use super::*;
use crate::backup::{FileNameDto, INVENTORY};

const KEY: &str = "secret";
const WAIT: Duration = Duration::from_secs(5);

struct Nothing;

impl Body for Nothing {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        Poll::Ready(None)
    }
}

/// A backup server that answers `/inventory` with `[]`, `/gone` with 404 and `/full` with 507, for the right key and
/// protocol version. Its address and the fingerprint of its certificate.
async fn stand_in() -> (String, String) {
    speaking(PROTOCOL_VERSION).await
}

/// The same, for a server that speaks another protocol version.
async fn speaking(version: u32) -> (String, String) {
    let made = rcgen::generate_simple_self_signed(["manax-backup".to_owned()]).unwrap();
    let certificate = CertificateDer::from(made.cert.der().to_vec());
    let private = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()));
    let fingerprint = fingerprint(&certificate);
    let config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certificate], private)
        .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                let Ok(stream) = acceptor.accept(stream).await else {
                    return;
                };
                let service = service_fn(move |request: Request<Incoming>| async move {
                    let headers = request.headers();
                    let status = if headers
                        .get(header::AUTHORIZATION)
                        .is_none_or(|value| value != "Bearer secret")
                    {
                        StatusCode::UNAUTHORIZED
                    } else if headers
                        .get(VERSION_HEADER)
                        .is_none_or(|value| *value != version.to_string())
                    {
                        StatusCode::UPGRADE_REQUIRED
                    } else {
                        match request.uri().path() {
                            "/inventory" => StatusCode::OK,
                            "/gone" => StatusCode::NOT_FOUND,
                            "/full" => StatusCode::INSUFFICIENT_STORAGE,
                            _ => StatusCode::BAD_REQUEST,
                        }
                    };
                    let text = format!(
                        "{}|{}",
                        request.uri(),
                        headers.get(header::HOST).unwrap().to_str().unwrap()
                    );
                    Ok::<_, Infallible>(Response::builder().status(status).body(text).unwrap())
                });
                let _ = http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await;
            });
        }
    });
    (address, fingerprint)
}

async fn get(connection: &mut Connection<Nothing>, target: &str) -> Result<hyper::Response<Incoming>, ClientError> {
    connection.send(Request::get(target), Nothing, WAIT).await
}

#[tokio::test]
async fn a_request_carries_the_host_and_reaches_the_server() {
    let (address, fingerprint) = stand_in().await;
    let mut connection = Connection::connect(&address, KEY, &fingerprint).await.unwrap();
    let answer = get(&mut connection, INVENTORY).await.unwrap();
    let text = read_all(answer.into_body(), 1024, WAIT).await.unwrap();
    assert_eq!(text, format!("{INVENTORY}|{address}"));
    // The same connection serves the next request.
    assert!(!connection.is_closed());
    get(&mut connection, INVENTORY).await.unwrap();
}

#[tokio::test]
async fn a_fingerprint_is_taken_with_colons_and_in_capitals() {
    let (address, fingerprint) = stand_in().await;
    let written: Vec<String> = fingerprint
        .as_bytes()
        .chunks(2)
        .map(|pair| std::str::from_utf8(pair).unwrap().to_uppercase())
        .collect();
    Connection::<Nothing>::connect(&address, KEY, &written.join(":"))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_wrong_fingerprint_is_told_from_an_unreachable_server() {
    let (address, fingerprint) = stand_in().await;
    let other = fingerprint.chars().rev().collect::<String>();
    let wrong = Connection::<Nothing>::connect(&address, KEY, &other).await;
    assert!(matches!(wrong, Err(ClientError::Fingerprint)), "{:?}", wrong.err());
    assert_eq!(wrong.err().unwrap().code(), BackupError::WrongFingerprint);

    let closed = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let nobody = closed.local_addr().unwrap().to_string();
    drop(closed);
    let unreachable = Connection::<Nothing>::connect(&nobody, KEY, &fingerprint).await;
    assert!(matches!(unreachable, Err(ClientError::Unreachable(_))));
}

#[tokio::test]
async fn another_invalid_certificate_is_not_a_wrong_fingerprint() {
    let error = io::Error::other(TlsError::InvalidCertificate(CertificateError::Expired));
    assert!(matches!(handshake_failure(error), ClientError::Unreachable(_)));
    let error = io::Error::other(TlsError::InvalidCertificate(
        CertificateError::ApplicationVerificationFailure,
    ));
    assert!(matches!(handshake_failure(error), ClientError::Fingerprint));
}

#[test]
fn chacha20_comes_first_without_aes_instructions() {
    let suites = |aes| -> Vec<CipherSuite> { provider(aes).cipher_suites.iter().map(|suite| suite.suite()).collect() };
    assert_eq!(suites(true)[0], CipherSuite::TLS13_AES_256_GCM_SHA384);
    assert_eq!(suites(false)[0], CipherSuite::TLS13_CHACHA20_POLY1305_SHA256);
    // Only the order changes.
    assert_eq!(suites(true).len(), suites(false).len());
}

#[tokio::test]
async fn a_wrong_key_is_refused() {
    let (address, fingerprint) = stand_in().await;
    let mut connection = Connection::connect(&address, "other", &fingerprint).await.unwrap();
    let error = get(&mut connection, INVENTORY).await.unwrap_err();
    assert!(matches!(error, ClientError::WrongKey));
    assert_eq!(error.code(), BackupError::WrongKey);
}

#[tokio::test]
async fn another_protocol_version_is_refused() {
    let (address, fingerprint) = speaking(PROTOCOL_VERSION + 1).await;
    let mut connection = Connection::connect(&address, KEY, &fingerprint).await.unwrap();
    let error = get(&mut connection, INVENTORY).await.unwrap_err();
    assert!(matches!(error, ClientError::WrongVersion));
    assert_eq!(error.code(), BackupError::WrongVersion);
}

#[tokio::test]
async fn refusals_are_told_apart() {
    let (address, fingerprint) = stand_in().await;
    let mut connection = Connection::connect(&address, KEY, &fingerprint).await.unwrap();
    let gone = get(&mut connection, "/gone").await.unwrap_err();
    assert!(matches!(gone, ClientError::NotHeld));
    let full = get(&mut connection, "/full").await.unwrap_err();
    assert!(matches!(full, ClientError::Refused(StatusCode::INSUFFICIENT_STORAGE)));
    assert_eq!(full.code(), BackupError::NoSpace);
    let other = get(&mut connection, "/else").await.unwrap_err();
    assert_eq!(other.code(), BackupError::Other);
}

#[tokio::test]
async fn an_answer_over_the_limit_is_an_error() {
    let (address, fingerprint) = stand_in().await;
    let mut connection = Connection::connect(&address, KEY, &fingerprint).await.unwrap();
    let answer = get(&mut connection, INVENTORY).await.unwrap();
    let error = read_all(answer.into_body(), 3, WAIT).await.unwrap_err();
    assert!(matches!(error, ClientError::Local(_)));
}

#[test]
fn a_query_is_percent_encoded_and_leaves_nulls_out() {
    let name = FileNameDto {
        save_point: None,
        path: "a b/é&=.cbz".into(),
    };
    assert_eq!(target("/files", &name).unwrap(), "/files?path=a%20b%2F%C3%A9%26%3D.cbz");
    let name = FileNameDto {
        save_point: Some(3),
        path: "x".into(),
    };
    assert_eq!(target("/files", &name).unwrap(), "/files?path=x&savePoint=3");
}

#[test]
fn a_query_that_is_not_a_struct_is_refused() {
    assert!(matches!(target("/files", &"text"), Err(ClientError::Local(_))));
}

#[test]
fn a_fingerprint_is_sha256_in_lowercase_hex() {
    // SHA-256 of nothing.
    assert_eq!(
        fingerprint(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert!(crate::backup::is_sha256(&fingerprint(b"x")));
}
