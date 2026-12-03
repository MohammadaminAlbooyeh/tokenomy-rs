//! Cost math against hand-computed values from published per-MTok prices.

use tokenomy::pricing::calculator::cost_for;
use tokenomy::{
    compute_cost, Decimal, ModelId, ModelPricing, PricingRegistry, Provider, TokenomyError, Usage,
};

fn usd(s: &str) -> Decimal {
    s.parse().unwrap()
}

#[test]
fn openai_gpt4o_mini() {
    // 10k in * $0.15/M + 2k out * $0.60/M = 0.0015 + 0.0012
    let c = compute_cost(
        &Usage::new(10_000, 2_000),
        &ModelId::new(Provider::OpenAI, "gpt-4o-mini"),
    )
    .unwrap();
    assert_eq!(c.amount, usd("0.0027"));
}

#[test]
fn anthropic_cache_read_discount() {
    // sonnet-4: 1k in*$3 + 100k cached*$0.30 + 500 out*$15 (per M)
    let u = Usage {
        input_tokens: 1_000,
        cached_tokens: 100_000,
        output_tokens: 500,
        reasoning_tokens: 0,
    };
    let c = compute_cost(
        &u,
        &ModelId::new(Provider::Anthropic, "claude-sonnet-4-20250514"),
    )
    .unwrap();
    assert_eq!(c.amount, usd("0.0405"));
}

#[test]
fn reasoning_tokens_default_to_output_rate() {
    // o3-mini: 1k reasoning * $4.40/M
    let u = Usage {
        reasoning_tokens: 1_000,
        ..Default::default()
    };
    let c = compute_cost(&u, &ModelId::new(Provider::OpenAI, "o3-mini")).unwrap();
    assert_eq!(c.amount, usd("0.0044"));
}

#[test]
fn reasoning_surcharge_is_applied() {
    let p = ModelPricing::new(usd("1"), usd("2")).with_reasoning(usd("8"));
    let u = Usage {
        reasoning_tokens: 1_000_000,
        ..Default::default()
    };
    assert_eq!(cost_for(&u, &p).amount, usd("8"));
}

#[test]
fn no_float_rounding_drift() {
    // A million tiny calls must sum exactly.
    let one = compute_cost(
        &Usage::new(1, 0),
        &ModelId::new(Provider::OpenAI, "gpt-4o-mini"),
    )
    .unwrap();
    let total: Decimal = (0..1_000_000).map(|_| one.amount).sum();
    assert_eq!(total, usd("0.15"));
}

#[test]
fn registry_overrides_builtin_and_handles_custom() {
    let gpt = ModelId::new(Provider::OpenAI, "gpt-4o");
    let local = ModelId::new(Provider::Custom("vllm".into()), "mistral-7b");
    let mut reg = PricingRegistry::new();
    reg.register(gpt.clone(), ModelPricing::new(usd("1"), usd("1")));
    reg.register(
        local.clone(),
        ModelPricing::new(Decimal::ZERO, Decimal::ZERO),
    );
    let u = Usage::new(1_000_000, 0);
    assert_eq!(
        tokenomy::pricing::compute_cost_with(&reg, &u, &gpt)
            .unwrap()
            .amount,
        usd("1")
    );
    assert_eq!(
        tokenomy::pricing::compute_cost_with(&reg, &u, &local)
            .unwrap()
            .amount,
        Decimal::ZERO
    );
}

#[test]
fn unknown_model_errors() {
    let err = compute_cost(
        &Usage::new(1, 1),
        &ModelId::new(Provider::OpenAI, "no-such-model"),
    )
    .unwrap_err();
    assert!(matches!(err, TokenomyError::PricingNotFound(_)));
}
