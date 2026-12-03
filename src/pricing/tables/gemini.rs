//! Pricing table for Google Gemini models (USD per 1M tokens, 6 decimal places).
//! Uses the <=128k/<=200k-context tier where pricing is tiered.

use super::Row;

pub(crate) const TABLE: &[Row] = &[
    ("gemini-2.5-pro", 1_250_000, 310_000, 10_000_000),
    ("gemini-2.5-flash", 300_000, 75_000, 2_500_000),
    ("gemini-2.0-flash", 100_000, 25_000, 400_000),
    ("gemini-1.5-pro", 1_250_000, 312_500, 5_000_000),
    ("gemini-1.5-flash", 75_000, 18_750, 300_000),
];
