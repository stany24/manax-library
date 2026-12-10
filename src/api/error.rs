use reqwest::StatusCode;

use crate::ErrorCode;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("invalid server address")]
    InvalidAddress,
    #[error("not signed in")]
    NotSignedIn,
    /// The server refused with one of its error codes.
    #[error("{status}: {code}")]
    Refused { status: StatusCode, code: ErrorCode },
    /// A failure without an error code: a proxy page, an empty body.
    #[error("{status}")]
    Status { status: StatusCode, body: String },
    #[error("timeout")]
    Timeout,
    /// The server could not be reached. The text of the error names the server, so it is not kept.
    #[error("unreachable")]
    Unreachable,
    #[error("unexpected response: {0}")]
    Decode(String),
}

impl ApiError {
    pub fn code(&self) -> Option<ErrorCode> {
        match self {
            Self::Refused { code, .. } => Some(*code),
            _ => None,
        }
    }

    /// The HTTP status the server answered, for a failure that has one.
    pub fn status(&self) -> Option<StatusCode> {
        match self {
            Self::Refused { status, .. } | Self::Status { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// The session is over (its refresh token was refused): sign in again.
    pub fn is_authentication_lost(&self) -> bool {
        matches!(self, Self::NotSignedIn) || self.code() == Some(ErrorCode::InvalidToken)
    }

    /// The key naming the failure, like the C# client's `Optional.Error`: an `ErrorCode` name or a kind of failure.
    pub fn key(&self) -> String {
        match self {
            Self::InvalidAddress => "InvalidAddress".into(),
            Self::NotSignedIn => "NotSignedIn".into(),
            Self::Refused { code, .. } => code.name().into(),
            Self::Status { status, .. } => status.as_u16().to_string(),
            Self::Timeout => "Timeout".into(),
            Self::Unreachable => "Unreachable".into(),
            Self::Decode(_) => "Decode".into(),
        }
    }

    pub(crate) fn from_body(status: StatusCode, body: String) -> Self {
        match ErrorCode::parse_body(&body) {
            Some(code) => Self::Refused { status, code },
            None => Self::Status { status, body },
        }
    }
}

impl From<reqwest::Error> for ApiError {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else if error.is_decode() {
            Self::Decode(error.without_url().to_string())
        } else {
            Self::Unreachable
        }
    }
}
