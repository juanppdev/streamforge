use thiserror::Error;

#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("Unable to determine application directories")]
    DirectoryUnavailable,

    #[error("File system error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Unsupported configuration version: {0}")]
    UnsupportedVersion(u32),

    #[error("Configuration exceeds the maximum allowed size")]
    FileTooLarge,

    #[error("Credential storage error: {0}")]
    Credential(String),

    #[error("Credential storage is unavailable on this platform")]
    UnsupportedPlatform,
}

pub type Result<T> = std::result::Result<T, SettingsError>;
