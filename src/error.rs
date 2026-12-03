//! Unified error type.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum TokenomyError {
    #[error("no pricing found for model `{0}`")]
    PricingNotFound(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("budget exceeded: {0}")]
    BudgetExceeded(String),
    #[error("circuit breaker open for `{0}`")]
    CircuitOpen(String),
    #[error("provider call failed: {0}")]
    Provider(String),
    #[error("invalid input: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, TokenomyError>;

#[cfg(any(feature = "sqlite", feature = "postgres"))]
impl From<sqlx::Error> for TokenomyError {
    fn from(e: sqlx::Error) -> Self {
        TokenomyError::Storage(e.to_string())
    }
}

impl From<serde_json::Error> for TokenomyError {
    fn from(e: serde_json::Error) -> Self {
        TokenomyError::Storage(e.to_string())
    }
}
