//! `compute_cost(usage, model) -> Cost`.

use rust_decimal::Decimal;

use super::tables::custom::global_lookup;
use super::{ModelPricing, PricingRegistry};
use crate::{Cost, ModelId, Result, TokenomyError, Usage};

const MTOK: u64 = 1_000_000;

/// Compute a call's cost from the global registry (custom prices, then built-ins).
pub fn compute_cost(usage: &Usage, model: &ModelId) -> Result<Cost> {
    let pricing =
        global_lookup(model).ok_or_else(|| TokenomyError::PricingNotFound(model.to_string()))?;
    Ok(cost_for(usage, &pricing))
}

/// Compute a call's cost from an explicit registry.
pub fn compute_cost_with(
    registry: &PricingRegistry,
    usage: &Usage,
    model: &ModelId,
) -> Result<Cost> {
    let pricing = registry
        .get(model)
        .ok_or_else(|| TokenomyError::PricingNotFound(model.to_string()))?;
    Ok(cost_for(usage, &pricing))
}

/// Pure cost math: each token class at its own rate.
pub fn cost_for(usage: &Usage, p: &ModelPricing) -> Cost {
    let part = |tokens: u64, rate: Decimal| Decimal::from(tokens) * rate;
    let total = part(usage.input_tokens, p.input_per_mtok)
        + part(
            usage.cached_tokens,
            p.cached_input_per_mtok.unwrap_or(p.input_per_mtok),
        )
        + part(usage.output_tokens, p.output_per_mtok)
        + part(
            usage.reasoning_tokens,
            p.reasoning_per_mtok.unwrap_or(p.output_per_mtok),
        );
    Cost::usd(total / Decimal::from(MTOK))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Provider;

    #[test]
    fn gpt4o_cost() {
        let m = ModelId::new(Provider::OpenAI, "gpt-4o-2024-08-06");
        let c = compute_cost(&Usage::new(1_000_000, 1_000_000), &m).unwrap();
        assert_eq!(c.amount, Decimal::new(1250, 2));
    }

    #[test]
    fn longest_prefix_wins() {
        let m = ModelId::new(Provider::OpenAI, "gpt-4o-mini-2024-07-18");
        let c = compute_cost(&Usage::new(1_000_000, 0), &m).unwrap();
        assert_eq!(c.amount, Decimal::new(15, 2));
    }
}
