use crownos_ipc::{Error, RemoteError};
use thiserror::Error;

/// Why a request to crownlink came to nothing, in words for a toast.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LinkError {
    #[error("CrownLink is not running")]
    Unavailable,
    #[error("The phone did not answer in time")]
    TimedOut,
    #[error("The phone stopped sharing this")]
    Withdrawn,
    #[error("This version of CrownLink cannot do that yet")]
    Unsupported,
    #[error("{0}")]
    Refused(String),
    #[error("The folder {0} cannot be named to CrownLink")]
    UnnamedFolder(String),
    #[error("The connection to CrownLink broke: {0}")]
    Broken(String),
}

impl From<Error> for LinkError {
    fn from(error: Error) -> Self {
        match error {
            Error::Remote(RemoteError {
                code: RemoteError::UNKNOWN_METHOD,
                ..
            }) => Self::Unsupported,
            Error::Remote(remote) => Self::Refused(remote.message),
            Error::ServiceUnavailable { .. } | Error::Disconnected => Self::Unavailable,
            Error::Timeout => Self::TimedOut,
            other => Self::Broken(other.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_errors_read_as_the_daemon_wrote_them() {
        let refused = LinkError::from(Error::Remote(RemoteError::handler("Find My is not shared")));
        assert_eq!(refused.to_string(), "Find My is not shared");
        let unknown = LinkError::from(Error::Remote(RemoteError::unknown_method(7)));
        assert_eq!(unknown, LinkError::Unsupported);
        assert_eq!(LinkError::from(Error::Disconnected), LinkError::Unavailable);
    }
}
