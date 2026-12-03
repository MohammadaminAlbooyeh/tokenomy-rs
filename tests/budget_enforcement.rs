//! Window aging and Soft/Hard behavior.

use std::time::{Duration, Instant};

use tokenomy::budget::RollingWindow;
use tokenomy::{
    BudgetDecision, BudgetEnforcer, BudgetLimit, BudgetPolicy, CircuitBreaker,
    CircuitBreakerConfig, CircuitState, Decimal, TokenomyError,
};

fn d(s: &str) -> Decimal {
    s.parse().unwrap()
}

#[test]
fn window_entries_age_out() {
    let mut w = RollingWindow::new(BudgetLimit::new(Duration::from_secs(60), d("1")));
    let t0 = Instant::now();
    w.add_at(t0, d("0.6"));
    w.add_at(t0 + Duration::from_secs(30), d("0.3"));
    assert_eq!(w.spent_at(t0 + Duration::from_secs(45)), d("0.9"));
    assert_eq!(w.spent_at(t0 + Duration::from_secs(61)), d("0.3"));
    assert_eq!(w.spent_at(t0 + Duration::from_secs(91)), d("0"));
}

#[test]
fn hard_mode_rejects_before_call() {
    let e = BudgetEnforcer::new(BudgetPolicy::hard().limit(BudgetLimit::per_hour(d("1"))));
    assert_eq!(e.check("t1", d("0.5")).unwrap(), BudgetDecision::Allowed);
    e.record("t1", d("0.8"));
    assert!(matches!(
        e.check("t1", d("0.5")),
        Err(TokenomyError::BudgetExceeded(_))
    ));
    // Other tenants are unaffected.
    assert_eq!(e.check("t2", d("0.5")).unwrap(), BudgetDecision::Allowed);
}

#[test]
fn soft_mode_warns_but_allows() {
    let e = BudgetEnforcer::new(BudgetPolicy::soft().limit(BudgetLimit::per_day(d("1"))));
    e.record("nova", d("0.9"));
    assert!(matches!(
        e.check("nova", d("0.5")).unwrap(),
        BudgetDecision::Warned { .. }
    ));
}

#[test]
fn remaining_is_tightest_window() {
    let e = BudgetEnforcer::new(
        BudgetPolicy::hard()
            .limit(BudgetLimit::per_minute(d("1")))
            .limit(BudgetLimit::per_day(d("10"))),
    );
    e.record("s", d("0.25"));
    assert_eq!(e.remaining("s"), Some(d("0.75")));
    assert_eq!(
        BudgetEnforcer::new(BudgetPolicy::hard()).remaining("s"),
        None
    );
}

#[test]
fn breaker_opens_and_recovers() {
    let b = CircuitBreaker::new(
        "p",
        CircuitBreakerConfig {
            failure_threshold: 2,
            open_duration: Duration::from_millis(20),
            ..Default::default()
        },
    );
    b.on_failure();
    b.on_failure();
    assert_eq!(b.state(), CircuitState::Open);
    assert!(b.allow().is_err());
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(b.state(), CircuitState::HalfOpen);
    b.allow().unwrap();
    assert!(b.allow().is_err(), "only one trial call in half-open");
    b.on_success(None);
    assert_eq!(b.state(), CircuitState::Closed);
}

#[test]
fn breaker_trips_on_runaway_cost() {
    let b = CircuitBreaker::new(
        "p",
        CircuitBreakerConfig {
            max_cost_per_call: Some(d("1")),
            ..Default::default()
        },
    );
    b.on_success(Some(d("5")));
    assert_eq!(b.state(), CircuitState::Open);
}

#[tokio::test]
async fn retry_stops_when_budget_runs_out() {
    use tokenomy::{retry_with_budget, BudgetGuard, RetryError, RetryPolicy};
    let e = BudgetEnforcer::new(BudgetPolicy::hard().limit(BudgetLimit::per_hour(d("1"))));
    e.record("s", d("0.9"));
    let policy = RetryPolicy {
        max_attempts: 5,
        base_delay: Duration::from_millis(1),
        ..Default::default()
    };
    let mut attempts = 0;
    let res: Result<(), RetryError<&str>> = retry_with_budget(
        &policy,
        Some(BudgetGuard {
            enforcer: &e,
            scope: "s",
            estimated_cost: d("0.5"),
        }),
        |_| {
            attempts += 1;
            async { Err("boom") }
        },
    )
    .await;
    assert!(matches!(res, Err(RetryError::BudgetExhausted { .. })));
    assert_eq!(attempts, 1);
}
