use thiserror::Error;

/// Why a link handed to the app does not name a number to call.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UriError {
    #[error("{0:?} is not a tel: or callto: link")]
    UnsupportedScheme(String),
    #[error("the link names no number")]
    NoNumber,
    #[error("the link is longer than {max} bytes")]
    TooLong { max: usize },
}
