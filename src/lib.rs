//! # tokenomy
//!
//! Unified cost tracking, budgeting, and resilience for LLM API usage.
//!
//! ```no_run
//! use tokenomy::{ModelId, Provider, Tracker, Usage, Tags};
//! # async fn demo() -> tokenomy::Result<()> {
//! let tracker = Tracker::in_memory();
//! let model = ModelId::new(Provider::OpenAI, "gpt-4o-mini");
//! let rec = tracker.record(model, Usage::new(1_200, 300), Tags::new()).await?;
//! println!("cost: {}", rec.cost);
//! # Ok(()) }
//! ```

pub mod budget;
pub mod circuit_breaker;
pub mod error;
pub mod middleware;
pub mod preflight;
pub mod pricing;
pub mod retry;
pub mod tracker;
pub mod types;

#[cfg(feature = "otel")]
pub mod otel;

pub use budget::{BudgetDecision, BudgetEnforcer, BudgetLimit, BudgetPolicy, EnforcementMode};
pub use circuit_breaker::{CircuitBreaker, CircuitBreakerConfig, CircuitState};
pub use error::{Result, TokenomyError};
pub use middleware::CostGuard;
pub use pricing::{compute_cost, register_custom_pricing, ModelPricing, PricingRegistry};
pub use retry::{retry_with_budget, BudgetGuard, RetryError, RetryPolicy};
pub use tracker::{Aggregate, GroupBy, Tracker, UsageFilter, UsageStore};
pub use types::{Cost, Currency, ModelId, Provider, Tags, Usage, UsageRecord};

#[cfg(feature = "memory")]
pub use tracker::memory::InMemoryStore;
#[cfg(feature = "postgres")]
pub use tracker::postgres::PostgresStore;
#[cfg(feature = "sqlite")]
pub use tracker::sqlite::SqliteStore;

pub use rust_decimal::Decimal;
