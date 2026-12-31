/// Result type alias using the SDK's Error type.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors returned by the Kumbukumbu RAG SDK.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The server was not reached, or the connection broke.
    #[error("HTTP error: {0}")]
    Http(#[source] reqwest::Error),

    /// The request took longer than the client's timeout.
    #[error("request timed out")]
    Timeout,

    /// Invalid client configuration.
    #[error("configuration error: {0}")]
    Config(String),

    /// Failed to parse response body.
    #[error("parse error: {0}")]
    Parse(String),

    /// Resource not found (HTTP 404).
    #[error("not found: {0}")]
    NotFound(String),

    /// Server returned an error (HTTP 4xx/5xx).
    #[error("server error (HTTP {status}): {message}")]
    ServerError { status: u16, message: String },
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            Error::Timeout
        } else {
            Error::Http(error)
        }
    }
}

impl Error {
    /// Returns `true` if the error is transient and the request can be retried.
    pub fn is_transient(&self) -> bool {
        match self {
            Error::Http(e) => e.is_connect(),
            Error::Timeout => true,
            Error::ServerError { status, .. } => {
                matches!(status, 429 | 502 | 503 | 504)
            }
            _ => false,
        }
    }
}
