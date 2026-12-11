use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not determine a per-user configuration directory")]
    NoConfigDirectory,
    #[error("i/o error at {path}: {source}")]
    Io {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to serialize configuration: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("{path} is {size} bytes, over the {limit}-byte limit")]
    TooLarge {
        path: std::path::PathBuf,
        size: u64,
        limit: u64,
    },
    #[error("{} file {path} is not usable: {reason}", .kind.noun())]
    Pack {
        kind: crate::pack::PackKind,
        path: std::path::PathBuf,
        reason: String,
    },
    #[error("failed to parse configuration: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("{path} could not be used ({reason}), and keeping a copy of it failed ({backup})")]
    NotBackedUp {
        path: std::path::PathBuf,
        reason: Box<ConfigError>,
        backup: Box<ConfigError>,
    },
    #[error("icon set at {path} is not usable: {reason}")]
    IconSet {
        path: std::path::PathBuf,
        reason: String,
    },
}

impl ConfigError {
    pub fn io(path: impl Into<std::path::PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}
