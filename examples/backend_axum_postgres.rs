//! Multi-tenant backend: Postgres store, Hard per-tenant budgets, circuit breaker,
//! OTel metrics, wired into an axum app.
//!
//! Run: DATABASE_URL=postgres://user:pass@localhost/tokenomy \
//!      cargo run --example backend_axum_postgres --features full
//! Try: curl -X POST localhost:3000/chat -H 'x-tenant-id: acme' -d 'hello'

use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use tokenomy::otel::Metrics;
use tokenomy::{
    preflight, BudgetEnforcer, BudgetLimit, BudgetPolicy, CircuitBreaker, CircuitBreakerConfig,
    CostGuard, Decimal, GroupBy, ModelId, PostgresStore, Provider, Tags, TokenomyError, Tracker,
    Usage, UsageFilter,
};

#[derive(Clone)]
struct AppState {
    guard: CostGuard,
    model: ModelId,
}

/// Stand-in for a real provider client.
async fn call_provider(prompt: String) -> Result<(String, Usage), String> {
    Ok((
        format!("reply to: {prompt}"),
        Usage::new(preflight::estimate_tokens(&prompt), 128),
    ))
}

async fn chat(
    State(st): State<AppState>,
    headers: HeaderMap,
    body: String,
) -> Result<String, (StatusCode, String)> {
    let tenant = headers
        .get("x-tenant-id")
        .and_then(|v| v.to_str().ok())
        .ok_or((StatusCode::BAD_REQUEST, "missing x-tenant-id".into()))?
        .to_string();
    let est = preflight::estimate(&st.model, &body, 512).map_err(internal)?;
    let mut tags = Tags::new();
    tags.insert("tenant_id".into(), tenant.clone());

    let (reply, _rec) = st
        .guard
        .call(st.model.clone(), &tenant, tags, est.cost.amount, || {
            call_provider(body)
        })
        .await
        .map_err(|e| match e {
            TokenomyError::BudgetExceeded(m) => (StatusCode::PAYMENT_REQUIRED, m),
            TokenomyError::CircuitOpen(m) => (StatusCode::SERVICE_UNAVAILABLE, m),
            other => internal(other),
        })?;
    Ok(reply)
}

async fn usage_report(
    State(st): State<AppState>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let by_tenant = st
        .guard
        .tracker
        .aggregate_by(&UsageFilter::new(), &GroupBy::Tag("tenant_id".into()))
        .await
        .map_err(internal)?;
    Ok(Json(serde_json::to_value(by_tenant).map_err(internal)?))
}

fn internal(e: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("DATABASE_URL")?;
    let store = PostgresStore::connect(&url).await?;

    let budget = BudgetEnforcer::new(
        BudgetPolicy::hard()
            .limit(BudgetLimit::per_minute(Decimal::new(50, 2))) // $0.50/min per tenant
            .limit(BudgetLimit::per_day(Decimal::new(2000, 2))), // $20/day per tenant
    );
    let breaker = CircuitBreaker::new(
        "openai",
        CircuitBreakerConfig {
            failure_threshold: 5,
            open_duration: Duration::from_secs(30),
            max_cost_per_call: Some(Decimal::new(200, 2)), // any single call > $2 trips it
            ..Default::default()
        },
    );
    let guard = CostGuard::new(Tracker::new(store))
        .with_budget(Arc::new(budget))
        .with_breaker(Arc::new(breaker))
        .with_metrics(Arc::new(Metrics::global()));

    let state = AppState {
        guard,
        model: ModelId::new(Provider::OpenAI, "gpt-4o-mini"),
    };
    let app = Router::new()
        .route("/chat", post(chat))
        .route("/usage", get(usage_report))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    println!("listening on http://0.0.0.0:3000");
    axum::serve(listener, app).await?;
    Ok(())
}
