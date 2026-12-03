//! Throughput benchmark for `record()`.

use criterion::{criterion_group, criterion_main, Criterion};

fn bench_record(c: &mut Criterion) {
    c.bench_function("record", |b| b.iter(|| {
        // TODO
    }));
}

criterion_group!(benches, bench_record);
criterion_main!(benches);
