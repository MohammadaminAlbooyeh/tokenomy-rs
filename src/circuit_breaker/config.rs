//! Circuit breaker configuration.

use std::time::Duration;

use rust_decimal::Decimal;

#[derive(Debug, Clone)]
pub struct CircuitBreakerConfig {
    /// Consecutive failures that open the circuit.
    pub failure_threshold: u32,
    /// How long the circuit stays open before a trial (half-open) call.
    pub open_duration: Duration,
    /// Successful trial calls needed in half-open to close again.
    pub half_open_successes: u32,
    /// A single call costing more than this trips the breaker (runaway cost guard).
    pub max_cost_per_call: Option<Decimal>,
}

impl Default for CircuitBreakerConfig {
    fn default() -> Self {
        Self {
            failure_threshold: 5,
            open_duration: Duration::from_secs(30),
            half_open_successes: 1,
            max_cost_per_call: None,
        }
    }
}
