//! Soft (warn, allow) and Hard (reject before the call) enforcement.
//!
//! Budgets are tracked per *scope* (e.g. a tenant id, or `"nova"`).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use rust_decimal::Decimal;

use super::window::{BudgetLimit, RollingWindow};
use crate::{Result, TokenomyError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EnforcementMode {
    /// Log a warning and let the call through.
    #[default]
    Soft,
    /// Reject the call before it is made.
    Hard,
}

#[derive(Debug, Clone, Default)]
pub struct BudgetPolicy {
    pub mode: EnforcementMode,
    pub limits: Vec<BudgetLimit>,
}

impl BudgetPolicy {
    pub fn soft() -> Self {
        Self {
            mode: EnforcementMode::Soft,
            limits: Vec::new(),
        }
    }
    pub fn hard() -> Self {
        Self {
            mode: EnforcementMode::Hard,
            limits: Vec::new(),
        }
    }
    pub fn limit(mut self, l: BudgetLimit) -> Self {
        self.limits.push(l);
        self
    }
}

/// Result of a pre-call budget check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BudgetDecision {
    Allowed,
    /// Over budget, but Soft mode let it through.
    Warned {
        reason: String,
    },
}

#[derive(Debug, Default)]
pub struct BudgetEnforcer {
    policy: BudgetPolicy,
    scopes: Mutex<HashMap<String, Vec<RollingWindow>>>,
}

impl BudgetEnforcer {
    pub fn new(policy: BudgetPolicy) -> Self {
        Self {
            policy,
            scopes: Mutex::new(HashMap::new()),
        }
    }

    pub fn policy(&self) -> &BudgetPolicy {
        &self.policy
    }

    fn with_windows<R>(&self, scope: &str, f: impl FnOnce(&mut Vec<RollingWindow>) -> R) -> R {
        let mut scopes = self.scopes.lock().unwrap_or_else(|e| e.into_inner());
        let windows = scopes.entry(scope.to_string()).or_insert_with(|| {
            self.policy
                .limits
                .iter()
                .copied()
                .map(RollingWindow::new)
                .collect()
        });
        f(windows)
    }

    /// Check whether a call estimated at `estimated` may proceed.
    /// Hard mode returns `Err(BudgetExceeded)`; Soft mode warns.
    pub fn check(&self, scope: &str, estimated: Decimal) -> Result<BudgetDecision> {
        let now = Instant::now();
        let violation = self.with_windows(scope, |ws| {
            ws.iter_mut().find_map(|w| {
                w.would_exceed_at(now, estimated).then(|| {
                    let l = w.limit();
                    format!(
                        "scope `{scope}`: {} spent + {} estimated > {} per {:?}",
                        w.spent_at(now).normalize(),
                        estimated.normalize(),
                        l.max.normalize(),
                        l.window
                    )
                })
            })
        });
        match (violation, self.policy.mode) {
            (None, _) => Ok(BudgetDecision::Allowed),
            (Some(reason), EnforcementMode::Hard) => Err(TokenomyError::BudgetExceeded(reason)),
            (Some(reason), EnforcementMode::Soft) => {
                tracing::warn!(%reason, "budget exceeded (soft)");
                Ok(BudgetDecision::Warned { reason })
            }
        }
    }

    /// Record actual spend after a call completes.
    pub fn record(&self, scope: &str, amount: Decimal) {
        let now = Instant::now();
        self.with_windows(scope, |ws| {
            ws.iter_mut().for_each(|w| w.add_at(now, amount))
        });
    }

    /// Smallest remaining amount across all windows; `None` if no limits.
    pub fn remaining(&self, scope: &str) -> Option<Decimal> {
        let now = Instant::now();
        self.with_windows(scope, |ws| ws.iter_mut().map(|w| w.remaining_at(now)).min())
    }
}
