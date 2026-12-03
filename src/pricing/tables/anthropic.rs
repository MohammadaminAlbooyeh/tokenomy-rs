//! Pricing table for Anthropic models (USD per 1M tokens, 6 decimal places).
//! Cached = cache-read rate.

use super::Row;

pub(crate) const TABLE: &[Row] = &[
    ("claude-opus-4", 15_000_000, 1_500_000, 75_000_000),
    ("claude-sonnet-4", 3_000_000, 300_000, 15_000_000),
    ("claude-3-7-sonnet", 3_000_000, 300_000, 15_000_000),
    ("claude-3-5-sonnet", 3_000_000, 300_000, 15_000_000),
    ("claude-3-5-haiku", 800_000, 80_000, 4_000_000),
    ("claude-3-opus", 15_000_000, 1_500_000, 75_000_000),
    ("claude-3-haiku", 250_000, 30_000, 1_250_000),
];
