//! Cost-aware retry: before each retry, checks remaining budget, not just backoff.

use std::future::Future;
use std::time::Duration;

use rust_decimal::Decimal;

use crate::budget::BudgetEnforcer;

#[derive(Debug, Clone)]
pub struct RetryPolicy {
    /// Total attempts including the first.
    pub max_attempts: u32,
    pub base_delay: Duration,
    pub max_delay: Duration,
    pub multiplier: u32,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            base_delay: Duration::from_millis(200),
            max_delay: Duration::from_secs(10),
            multiplier: 2,
        }
    }
}

impl RetryPolicy {
    /// Delay before attempt `n` (1-based retries: n=1 is the first retry).
    pub fn delay_for(&self, retry: u32) -> Duration {
        let factor = self.multiplier.saturating_pow(retry.saturating_sub(1));
        self.base_delay.saturating_mul(factor).min(self.max_delay)
    }
}

/// Why a retried operation ultimately failed.
#[derive(Debug, thiserror::Error)]
pub enum RetryError<E> {
    #[error("operation failed after {attempts} attempt(s): {last}")]
    Exhausted { attempts: u32, last: E },
    #[error("stopped retrying: remaining budget {remaining} < estimated cost {estimated} (last error: {last})")]
    BudgetExhausted {
        remaining: Decimal,
        estimated: Decimal,
        last: E,
    },
}

/// Budget context for a cost-aware retry.
pub struct BudgetGuard<'a> {
    pub enforcer: &'a BudgetEnforcer,
    pub scope: &'a str,
    /// Estimated cost of one attempt (e.g. from [`crate::preflight`]).
    pub estimated_cost: Decimal,
}

/// Run `op` with exponential backoff. If a budget is given, a retry only happens
/// when the remaining budget covers another attempt.
pub async fn retry_with_budget<T, E, F, Fut>(
    policy: &RetryPolicy,
    budget: Option<BudgetGuard<'_>>,
    mut op: F,
) -> Result<T, RetryError<E>>
where
    F: FnMut(u32) -> Fut,
    Fut: Future<Output = Result<T, E>>,
    E: std::fmt::Display,
{
    let mut attempt = 1;
    loop {
        let err = match op(attempt).await {
            Ok(v) => return Ok(v),
            Err(e) => e,
        };
        if attempt >= policy.max_attempts.max(1) {
            return Err(RetryError::Exhausted {
                attempts: attempt,
                last: err,
            });
        }
        if let Some(b) = &budget {
            if let Some(remaining) = b.enforcer.remaining(b.scope) {
                if remaining < b.estimated_cost {
                    return Err(RetryError::BudgetExhausted {
                        remaining,
                        estimated: b.estimated_cost,
                        last: err,
                    });
                }
            }
        }
        let delay = policy.delay_for(attempt);
        tracing::debug!(attempt, ?delay, error = %err, "retrying LLM call");
        tokio::time::sleep(delay).await;
        attempt += 1;
    }
}
