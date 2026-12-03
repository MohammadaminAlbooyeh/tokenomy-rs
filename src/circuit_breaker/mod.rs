//! Closed -> Open -> Half-Open circuit breaker.

pub mod config;

use std::sync::Mutex;
use std::time::Instant;

use rust_decimal::Decimal;

pub use config::CircuitBreakerConfig;

use crate::{Result, TokenomyError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitState {
    Closed,
    Open,
    HalfOpen,
}

#[derive(Debug)]
struct Inner {
    state: CircuitState,
    failures: u32,
    half_open_successes: u32,
    half_open_in_flight: bool,
    opened_at: Option<Instant>,
}

#[derive(Debug)]
pub struct CircuitBreaker {
    name: String,
    config: CircuitBreakerConfig,
    inner: Mutex<Inner>,
}

impl CircuitBreaker {
    pub fn new(name: impl Into<String>, config: CircuitBreakerConfig) -> Self {
        Self {
            name: name.into(),
            config,
            inner: Mutex::new(Inner {
                state: CircuitState::Closed,
                failures: 0,
                half_open_successes: 0,
                half_open_in_flight: false,
                opened_at: None,
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn refresh(&self, g: &mut Inner) {
        if g.state == CircuitState::Open
            && g.opened_at
                .is_some_and(|t| t.elapsed() >= self.config.open_duration)
        {
            g.state = CircuitState::HalfOpen;
            g.half_open_successes = 0;
            g.half_open_in_flight = false;
        }
    }

    pub fn state(&self) -> CircuitState {
        let mut g = self.lock();
        self.refresh(&mut g);
        g.state
    }

    /// Call before a request. Errors with `CircuitOpen` if calls are blocked.
    /// In half-open, only one trial call is allowed at a time.
    pub fn allow(&self) -> Result<()> {
        let mut g = self.lock();
        self.refresh(&mut g);
        match g.state {
            CircuitState::Closed => Ok(()),
            CircuitState::HalfOpen if !g.half_open_in_flight => {
                g.half_open_in_flight = true;
                Ok(())
            }
            _ => Err(TokenomyError::CircuitOpen(self.name.clone())),
        }
    }

    fn trip(&self, g: &mut Inner) {
        g.state = CircuitState::Open;
        g.opened_at = Some(Instant::now());
        g.half_open_in_flight = false;
        tracing::warn!(breaker = %self.name, "circuit opened");
    }

    /// Report a successful call and its cost (if known).
    pub fn on_success(&self, cost: Option<Decimal>) {
        let mut g = self.lock();
        if let (Some(c), Some(max)) = (cost, self.config.max_cost_per_call) {
            if c > max {
                self.trip(&mut g);
                return;
            }
        }
        match g.state {
            CircuitState::HalfOpen => {
                g.half_open_in_flight = false;
                g.half_open_successes += 1;
                if g.half_open_successes >= self.config.half_open_successes {
                    g.state = CircuitState::Closed;
                    g.failures = 0;
                    g.opened_at = None;
                }
            }
            _ => g.failures = 0,
        }
    }

    /// Report a failed call.
    pub fn on_failure(&self) {
        let mut g = self.lock();
        match g.state {
            CircuitState::HalfOpen => self.trip(&mut g),
            CircuitState::Closed => {
                g.failures += 1;
                if g.failures >= self.config.failure_threshold {
                    self.trip(&mut g);
                }
            }
            CircuitState::Open => {}
        }
    }

    pub fn reset(&self) {
        let mut g = self.lock();
        g.state = CircuitState::Closed;
        g.failures = 0;
        g.opened_at = None;
        g.half_open_in_flight = false;
    }
}
