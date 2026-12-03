# tokenomy

Unified cost tracking, budgeting, and resilience for LLM API usage
(OpenAI, Anthropic, Gemini, Bedrock, and custom models).

[![crates.io](https://img.shields.io/crates/v/tokenomy.svg)](https://crates.io/crates/tokenomy)
[![docs.rs](https://docs.rs/tokenomy/badge.svg)](https://docs.rs/tokenomy)
[![license](https://img.shields.io/crates/l/tokenomy.svg)](#license)

## Installation

Add it with Cargo:

```sh
cargo add tokenomy
```

Or add it to `Cargo.toml` by hand:

```toml
[dependencies]
tokenomy = "0.1"
tokio = { version = "1", features = ["full"] }
```

To enable optional backends, pass features:

```sh
cargo add tokenomy --features sqlite
cargo add tokenomy --features full
```

## How it works

Each LLM call goes through `CostGuard`, which checks the circuit breaker and the budget before the call and records the usage afterwards:

```mermaid
flowchart LR
    App[Your app] --> Pre[preflight::estimate]
    Pre --> Guard[CostGuard::call]
    Guard --> CB{Circuit breaker<br/>open?}
    CB -- yes --> Reject[Error: circuit open]
    CB -- no --> BG{Budget<br/>allows?}
    BG -- "no (Hard)" --> Reject2[Error: budget exceeded]
    BG -- "yes / Soft warn" --> LLM[LLM provider call]
    LLM -- error --> Fail[breaker.on_failure]
    LLM -- "ok + Usage" --> Price[pricing::compute_cost]
    Price --> Store[(UsageStore<br/>memory / SQLite / Postgres)]
    Store --> Upd[Update budget + breaker]
    Upd --> Otel[OpenTelemetry metrics]
    Upd --> Out[Reply + UsageRecord]
```

Module layout:

```mermaid
graph TD
    lib[tokenomy] --> pricing
    lib --> tracker
    lib --> budget
    lib --> circuit_breaker
    lib --> retry
    lib --> preflight
    lib --> middleware
    lib --> otel
    pricing --> tables[OpenAI / Anthropic / Gemini / Bedrock / custom]
    tracker --> mem[InMemoryStore]
    tracker --> sqlite[SqliteStore]
    tracker --> pg[PostgresStore]
    middleware --> guard[CostGuard]
    middleware --> tower[tower Layer]
    guard --> tracker
    guard --> budget
    guard --> circuit_breaker
    preflight --> pricing
    retry --> budget
```

## Feature profiles

```toml
# Lightweight (personal agent, e.g. Nova)
tokenomy = { version = "0.1", default-features = false, features = ["memory"] }

# Full backend
tokenomy = { version = "0.1", features = ["full"] }
```

| Feature            | Enables                                  |
|--------------------|------------------------------------------|
| `memory` (default) | In-process `InMemoryStore`               |
| `sqlite`           | `SqliteStore` via `sqlx`                 |
| `postgres`         | `PostgresStore` via `sqlx`               |
| `tower-middleware` | `tower::Layer` for axum/hyper            |
| `otel`             | OpenTelemetry metrics export             |
| `full`             | All of the above                         |

## Quick start

```rust
use std::sync::Arc;
use tokenomy::*;

#[tokio::main]
async fn main() -> tokenomy::Result<()> {
let budget = Arc::new(BudgetEnforcer::new(
    BudgetPolicy::soft().limit(BudgetLimit::per_day(Decimal::new(500, 2))), // $5/day
));
let guard = CostGuard::new(Tracker::in_memory()).with_budget(budget);
let model = ModelId::new(Provider::OpenAI, "gpt-4o-mini");

let est = preflight::estimate(&model, "Hello!", 256)?;
let (reply, record) = guard
    .call(model, "me", Tags::new(), est.cost.amount, || async {
        // call your LLM client here; return the response and its Usage
        Ok::<_, String>(("hi".to_string(), Usage::new(5, 2)))
    })
    .await?;
println!("{reply} cost {}", record.cost);
Ok(()) }
```

## Modules

- `pricing` — built-in tables (OpenAI, Anthropic, Gemini, Bedrock) + custom registry; `rust_decimal`, never `f64`.
- `tracker` — `UsageStore` trait; in-memory, SQLite, Postgres backends; aggregation by provider/model/tag/day.
- `budget` — rolling per-minute/hour/day windows per scope; Soft (warn) or Hard (reject).
- `circuit_breaker` — Closed → Open → Half-Open on failures or runaway per-call cost.
- `retry` — exponential backoff that stops when remaining budget can't cover another attempt.
- `preflight` — estimate worst-case cost before sending.
- `middleware` — `CostGuard` async wrapper, and a `tower` layer.
- `otel` — OpenTelemetry counters for calls, tokens, cost.

> Built-in prices are a snapshot; verify them against provider pricing pages.

## License

Licensed under either of MIT or Apache-2.0, at your option.
