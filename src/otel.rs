//! OpenTelemetry metrics export (feature `otel`).
//!
//! Uses the global meter provider; configure an exporter in your application.

use opentelemetry::metrics::{Counter, Meter};
use opentelemetry::KeyValue;
use rust_decimal::prelude::ToPrimitive;

use crate::UsageRecord;

pub struct Metrics {
    calls: Counter<u64>,
    tokens: Counter<u64>,
    cost: Counter<f64>,
}

impl Metrics {
    pub fn new(meter: &Meter) -> Self {
        Self {
            calls: meter
                .u64_counter("tokenomy.calls")
                .with_description("LLM calls")
                .build(),
            tokens: meter
                .u64_counter("tokenomy.tokens")
                .with_description("Tokens used")
                .build(),
            cost: meter
                .f64_counter("tokenomy.cost")
                .with_description("Spend (export only; exact values live in the store)")
                .with_unit("USD")
                .build(),
        }
    }

    pub fn global() -> Self {
        Self::new(&opentelemetry::global::meter("tokenomy"))
    }

    pub fn record(&self, r: &UsageRecord) {
        let mut attrs = vec![
            KeyValue::new("provider", r.model.provider.to_string()),
            KeyValue::new("model", r.model.name.clone()),
        ];
        if let Some(t) = r.tags.get("tenant_id") {
            attrs.push(KeyValue::new("tenant_id", t.clone()));
        }
        self.calls.add(1, &attrs);
        for (kind, n) in [
            ("input", r.usage.input_tokens),
            ("output", r.usage.output_tokens),
            ("cached", r.usage.cached_tokens),
            ("reasoning", r.usage.reasoning_tokens),
        ] {
            if n > 0 {
                let mut a = attrs.clone();
                a.push(KeyValue::new("kind", kind));
                self.tokens.add(n, &a);
            }
        }
        self.cost.add(r.cost.amount.to_f64().unwrap_or(0.0), &attrs);
    }
}
