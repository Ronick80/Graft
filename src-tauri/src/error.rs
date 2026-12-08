use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum GraftError {
    #[error("Git error (exit {code:?}): {message}")]
    Git { code: Option<i32>, message: String },

    #[error("Not a valid Git repository: {0}")]
    InvalidRepo(String),

    #[error("Repository session not found: {0}")]
    SessionNotFound(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Operation cancelled")]
    Cancelled,

    #[error("{0}")]
    Other(String),
}

#[derive(Debug, Serialize)]
pub struct SerializedError {
    pub kind: &'static str,
    pub message: String,
    pub code: Option<i32>,
}

impl Serialize for GraftError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let (kind, code) = match self {
            GraftError::Git { code, .. } => ("git", *code),
            GraftError::InvalidRepo(_) => ("invalid_repo", None),
            GraftError::SessionNotFound(_) => ("session_not_found", None),
            GraftError::Io(_) => ("io", None),
            GraftError::Serde(_) => ("serde", None),
            GraftError::Cancelled => ("cancelled", None),
            GraftError::Other(_) => ("other", None),
        };
        SerializedError {
            kind,
            message: self.to_string(),
            code,
        }
        .serialize(serializer)
    }
}

pub type GraftResult<T> = Result<T, GraftError>;
