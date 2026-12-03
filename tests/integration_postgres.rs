//! Postgres store against a real database (no mocks).
//!
//! Set `DATABASE_URL` to a disposable database, e.g. one started with:
//!   docker run --rm -e POSTGRES_PASSWORD=pw -p 5432:5432 postgres:16
//!   DATABASE_URL=postgres://postgres:pw@localhost/postgres cargo test --features postgres
//! The test is skipped when `DATABASE_URL` is unset.

use tokenomy::{GroupBy, ModelId, PostgresStore, Provider, Tags, Tracker, Usage, UsageFilter};

#[tokio::test]
async fn record_query_aggregate() {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("DATABASE_URL not set; skipping");
        return;
    };
    let store = PostgresStore::connect(&url).await.expect("connect");
    let tracker = Tracker::new(store);

    // Unique tenant so reruns don't interfere.
    let tenant = format!("test-{}", chrono::Utc::now().timestamp_nanos_opt().unwrap());
    let mut tags = Tags::new();
    tags.insert("tenant_id".into(), tenant.clone());

    let model = ModelId::new(Provider::OpenAI, "gpt-4o-mini");
    tracker
        .record(model.clone(), Usage::new(10_000, 2_000), tags.clone())
        .await
        .unwrap();
    tracker
        .record(model, Usage::new(10_000, 2_000), tags)
        .await
        .unwrap();

    let f = UsageFilter::new().tag("tenant_id", tenant.clone());
    let recs = tracker.query(&f).await.unwrap();
    assert_eq!(recs.len(), 2);
    assert_eq!(recs[0].cost.amount, "0.0027".parse().unwrap());

    let agg = tracker
        .aggregate_by(&f, &GroupBy::Tag("tenant_id".into()))
        .await
        .unwrap();
    assert_eq!(agg[&tenant].calls, 2);
    assert_eq!(agg[&tenant].cost.amount, "0.0054".parse().unwrap());
}
