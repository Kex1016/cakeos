use std::io;
use std::path::PathBuf;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    /// A network failure or an unexpected HTTP status. Never contains a URL, since the
    /// Discord webhook URL is a credential.
    #[error("{0}")]
    Http(String),

    #[error("the update manifest is not valid: {0}")]
    Manifest(String),

    #[error("{0}")]
    Settings(#[from] cakeos_attic_settings::Error),

    #[error("{0}")]
    Apply(String),

    #[error("{0}")]
    Discord(String),

    #[error("another update is already running (pid {0})")]
    Busy(u32),
}

impl Error {
    pub fn io(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Error::Io {
            path: path.into(),
            source,
        }
    }
}
