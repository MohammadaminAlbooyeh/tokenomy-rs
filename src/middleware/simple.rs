//! Plain async wrapper, no `tower` dependency (for Nova or any non-web code).

use std::future::Future;
use std::sync::Arc;

use rust_decimal::Decimal;

use crate::budget::BudgetEnforcer;
use crate::circuit_breaker::CircuitBreaker;
use crate::tracker::Tracker;
use crate::{ModelId, Result, Tags, TokenomyError, Usage, UsageRecord};

/// Bundles the guards applied around each call. Cheap to clone.
#[derive(Clone)]
pub struct CostGuard {
    pub tracker: Tracker,
    pub budget: Option<Arc<BudgetEnforcer>>,
    pub breaker: Option<Arc<CircuitBreaker>>,
    #[cfg(feature = "otel")]
    pub metrics: Option<Arc<crate::otel::Metrics>>,
}

impl CostGuard {
    pub fn new(tracker: Tracker) -> Self {
        Self {
            tracker,
            budget: None,
            breaker: None,
            #[cfg(feature = "otel")]
            metrics: None,
        }
    }

    pub fn with_budget(mut self, b: Arc<BudgetEnforcer>) -> Self {
        self.budget = Some(b);
        self
    }

    pub fn with_breaker(mut self, b: Arc<CircuitBreaker>) -> Self {
        self.breaker = Some(b);
        self
    }

    #[cfg(feature = "otel")]
    pub fn with_metrics(mut self, m: Arc<crate::otel::Metrics>) -> Self {
        self.metrics = Some(m);
        self
    }

    /// Check budget/breaker, run `call`, then record usage and update guards.
    ///
    /// `call` must return the response and the provider-reported [`Usage`].
    /// `estimated_cost` is used for the pre-call budget check (see [`crate::preflight`]).
    pub async fn call<T, E, F, Fut>(
        &self,
        model: ModelId,
        scope: &str,
        tags: Tags,
        estimated_cost: Decimal,
        call: F,
    ) -> Result<(T, UsageRecord)>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = std::result::Result<(T, Usage), E>>,
        E: std::fmt::Display,
    {
        if let Some(b) = &self.breaker {
            b.allow()?;
        }
        if let Some(b) = &self.budget {
            b.check(scope, estimated_cost)?;
        }

        let (value, usage) = match call().await {
            Ok(v) => v,
            Err(e) => {
                if let Some(b) = &self.breaker {
                    b.on_failure();
                }
                return Err(TokenomyError::Provider(e.to_string()));
            }
        };

        let record = self.tracker.record(model, usage, tags).await?;
        if let Some(b) = &self.budget {
            b.record(scope, record.cost.amount);
        }
        if let Some(b) = &self.breaker {
            b.on_success(Some(record.cost.amount));
        }
        #[cfg(feature = "otel")]
        if let Some(m) = &self.metrics {
            m.record(&record);
        }
        Ok((value, record))
    }
}
