//! Throughput of `Tracker::record()` with the in-memory store.

use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use tokenomy::{ModelId, Provider, Tags, Tracker, Usage};

fn bench_record(c: &mut Criterion) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let tracker = Tracker::new(tokenomy::InMemoryStore::with_capacity_limit(100_000));
    let model = ModelId::new(Provider::OpenAI, "gpt-4o-mini");

    let mut g = c.benchmark_group("record");
    g.throughput(Throughput::Elements(1));
    g.bench_function("in_memory", |b| {
        b.iter(|| {
            rt.block_on(tracker.record(model.clone(), Usage::new(1_000, 200), Tags::new()))
                .unwrap()
        })
    });
    g.bench_function("compute_cost_only", |b| {
        b.iter(|| tokenomy::compute_cost(&Usage::new(1_000, 200), &model).unwrap())
    });
    g.finish();
}

criterion_group!(benches, bench_record);
criterion_main!(benches);
