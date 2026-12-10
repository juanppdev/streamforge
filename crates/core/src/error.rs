use thiserror::Error;

#[derive(Debug, Error)]
pub enum StreamForgeError {
    #[error("Unsupported operating system: {0}")]
    UnsupportedOperatingSystem(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfiguration(String),

    #[error("Capture error: {0}")]
    Capture(String),

    #[error("Rendering error: {0}")]
    Rendering(String),

    #[error("Audio error: {0}")]
    Audio(String),

    #[error("Encoder error: {0}")]
    Encoder(String),

    #[error("Streaming error: {0}")]
    Streaming(String),

    #[error("Chat error: {0}")]
    Chat(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, StreamForgeError>;
