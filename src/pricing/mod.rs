//! Per-model pricing tables and cost calculation.

pub mod calculator;
pub mod tables;

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

pub use calculator::{compute_cost, compute_cost_with};
pub use tables::custom::{register_custom_pricing, PricingRegistry};

/// Prices in USD per one million tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPricing {
    pub input_per_mtok: Decimal,
    pub output_per_mtok: Decimal,
    /// Rate for cache-hit input tokens. `None` = same as input.
    pub cached_input_per_mtok: Option<Decimal>,
    /// Rate for reasoning tokens. `None` = same as output.
    pub reasoning_per_mtok: Option<Decimal>,
}

impl ModelPricing {
    pub fn new(input_per_mtok: Decimal, output_per_mtok: Decimal) -> Self {
        Self {
            input_per_mtok,
            output_per_mtok,
            cached_input_per_mtok: None,
            reasoning_per_mtok: None,
        }
    }

    pub fn with_cached(mut self, rate: Decimal) -> Self {
        self.cached_input_per_mtok = Some(rate);
        self
    }

    pub fn with_reasoning(mut self, rate: Decimal) -> Self {
        self.reasoning_per_mtok = Some(rate);
        self
    }
}
