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
}

pub type Result<T> = std::result::Result<T, TokenomyError>;
