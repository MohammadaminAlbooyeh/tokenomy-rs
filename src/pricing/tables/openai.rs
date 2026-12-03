//! Pricing table for OpenAI models (USD per 1M tokens, 6 decimal places).

use super::Row;

pub(crate) const TABLE: &[Row] = &[
    // (model, input, cached input, output)
    ("gpt-4o", 2_500_000, 1_250_000, 10_000_000),
    ("gpt-4o-mini", 150_000, 75_000, 600_000),
    ("gpt-4.1", 2_000_000, 500_000, 8_000_000),
    ("gpt-4.1-mini", 400_000, 100_000, 1_600_000),
    ("gpt-4.1-nano", 100_000, 25_000, 400_000),
    ("o1", 15_000_000, 7_500_000, 60_000_000),
    ("o3-mini", 1_100_000, 550_000, 4_400_000),
    ("o4-mini", 1_100_000, 275_000, 4_400_000),
];
