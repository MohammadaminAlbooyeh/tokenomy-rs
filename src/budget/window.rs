//! Rolling time-window caps (per-minute, per-hour, per-day).
//!
//! Each spend is timestamped with a monotonic clock; entries older than the
//! window age out automatically on the next read or write.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use rust_decimal::Decimal;

/// A spending cap over a rolling window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetLimit {
    pub window: Duration,
    pub max: Decimal,
}

impl BudgetLimit {
    pub fn new(window: Duration, max: Decimal) -> Self {
        Self { window, max }
    }
    pub fn per_minute(max: Decimal) -> Self {
        Self::new(Duration::from_secs(60), max)
    }
    pub fn per_hour(max: Decimal) -> Self {
        Self::new(Duration::from_secs(3_600), max)
    }
    pub fn per_day(max: Decimal) -> Self {
        Self::new(Duration::from_secs(86_400), max)
    }
}

/// Spend tracked within one rolling window.
#[derive(Debug, Clone)]
pub struct RollingWindow {
    limit: BudgetLimit,
    entries: VecDeque<(Instant, Decimal)>,
    total: Decimal,
}

impl RollingWindow {
    pub fn new(limit: BudgetLimit) -> Self {
        Self {
            limit,
            entries: VecDeque::new(),
            total: Decimal::ZERO,
        }
    }

    pub fn limit(&self) -> BudgetLimit {
        self.limit
    }

    fn prune(&mut self, now: Instant) {
        while let Some(&(t, amt)) = self.entries.front() {
            if now.saturating_duration_since(t) >= self.limit.window {
                self.entries.pop_front();
                self.total -= amt;
            } else {
                break;
            }
        }
    }

    pub fn add_at(&mut self, now: Instant, amount: Decimal) {
        self.prune(now);
        self.entries.push_back((now, amount));
        self.total += amount;
    }

    pub fn add(&mut self, amount: Decimal) {
        self.add_at(Instant::now(), amount);
    }

    pub fn spent_at(&mut self, now: Instant) -> Decimal {
        self.prune(now);
        self.total
    }

    pub fn spent(&mut self) -> Decimal {
        self.spent_at(Instant::now())
    }

    pub fn remaining_at(&mut self, now: Instant) -> Decimal {
        (self.limit.max - self.spent_at(now)).max(Decimal::ZERO)
    }

    pub fn remaining(&mut self) -> Decimal {
        self.remaining_at(Instant::now())
    }

    /// Would adding `amount` exceed the cap?
    pub fn would_exceed_at(&mut self, now: Instant, amount: Decimal) -> bool {
        self.spent_at(now) + amount > self.limit.max
    }
}
