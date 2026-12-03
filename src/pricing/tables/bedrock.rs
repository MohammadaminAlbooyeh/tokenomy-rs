//! Pricing table for AWS Bedrock on-demand models (USD per 1M tokens, 6 decimal places).
//! Region us-east-1. Models without prompt caching use the input rate as cached.

use super::Row;

pub(crate) const TABLE: &[Row] = &[
    (
        "anthropic.claude-3-5-sonnet",
        3_000_000,
        300_000,
        15_000_000,
    ),
    ("anthropic.claude-3-5-haiku", 800_000, 80_000, 4_000_000),
    ("anthropic.claude-3-haiku", 250_000, 250_000, 1_250_000),
    ("meta.llama3-70b-instruct", 2_650_000, 2_650_000, 3_500_000),
    ("meta.llama3-8b-instruct", 300_000, 300_000, 600_000),
    ("amazon.titan-text-express", 200_000, 200_000, 600_000),
    ("amazon.nova-pro", 800_000, 200_000, 3_200_000),
    ("amazon.nova-lite", 60_000, 15_000, 240_000),
];
