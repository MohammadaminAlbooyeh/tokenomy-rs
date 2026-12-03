//! Static pricing tables, one module per provider.
//!
//! Prices are USD per 1M tokens, stored as integers with 6 decimal places
//! (`2_500_000` = $2.50). Verify against provider pricing pages before
//! relying on them for billing; providers change prices.

pub mod anthropic;
pub mod bedrock;
pub mod custom;
pub mod gemini;
pub mod openai;

use rust_decimal::Decimal;

use super::ModelPricing;
use crate::types::Provider;

/// `(model name or prefix, input, cached input, output)`, micro-dollars per MTok.
pub(crate) type Row = (&'static str, i64, i64, i64);

fn d(v: i64) -> Decimal {
    Decimal::new(v, 6)
}

/// Find a row by exact name, else by longest matching prefix
/// (so `gpt-4o-2024-08-06` resolves to `gpt-4o`, and `gpt-4o-mini-x` to `gpt-4o-mini`).
pub(crate) fn lookup_in(table: &[Row], model: &str) -> Option<ModelPricing> {
    let row = table.iter().find(|r| r.0 == model).or_else(|| {
        table
            .iter()
            .filter(|r| model.starts_with(r.0))
            .max_by_key(|r| r.0.len())
    })?;
    Some(ModelPricing::new(d(row.1), d(row.3)).with_cached(d(row.2)))
}

/// Built-in pricing for a provider/model, if known.
pub fn builtin(provider: &Provider, model: &str) -> Option<ModelPricing> {
    match provider {
        Provider::OpenAI => lookup_in(openai::TABLE, model),
        Provider::Anthropic => lookup_in(anthropic::TABLE, model),
        Provider::Gemini => lookup_in(gemini::TABLE, model),
        Provider::Bedrock => lookup_in(bedrock::TABLE, model),
        Provider::Custom(_) => None,
    }
}
