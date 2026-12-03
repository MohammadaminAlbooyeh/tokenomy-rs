# tokenomy

Unified cost tracking, budgeting, and resilience for LLM API usage
(OpenAI, Anthropic, Gemini, Bedrock, and custom models).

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

## License

Licensed under either of MIT or Apache-2.0, at your option.
