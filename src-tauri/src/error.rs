use serde::Serialize;
use serde::ser::SerializeStruct;

/// Every failure the backend can report. `kind` is stable and drives the UI;
/// the message is written for the operator.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Validation(String),
    /// A safety gate refused the action.
    #[error("{0}")]
    Blocked(String),
    #[error("{0} was not found")]
    NotFound(&'static str),
    #[error("Decepticon is not reachable: {0}")]
    Unreachable(String),
    #[error("Decepticon refused the request: {0}")]
    Tool(String),
    #[error("Decepticon sent an unexpected response: {0}")]
    Contract(String),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("database migration failed: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("could not encode data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("could not build the report: {0}")]
    Report(String),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Validation(_) => "validation",
            Self::Blocked(_) => "blocked",
            Self::NotFound(_) => "not_found",
            Self::Unreachable(_) => "unreachable",
            Self::Tool(_) => "tool",
            Self::Contract(_) => "contract",
            Self::Database(_) | Self::Migration(_) => "database",
            Self::Io(_) => "io",
            Self::Json(_) | Self::Report(_) => "internal",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("kind", self.kind())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}
