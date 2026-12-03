//! Record calls across providers and print a cost report grouped by provider and model.
//!
//! Run: cargo run --example multi_provider_cost_report

use tokenomy::{
    register_custom_pricing, Decimal, GroupBy, ModelId, ModelPricing, Provider, Tags, Tracker,
    Usage, UsageFilter,
};

#[tokio::main]
async fn main() -> tokenomy::Result<()> {
    // A self-hosted model with custom pricing.
    let local = ModelId::new(Provider::Custom("ollama".into()), "llama3:8b");
    register_custom_pricing(
        local.clone(),
        ModelPricing::new(Decimal::new(5, 2), Decimal::new(5, 2)),
    );

    let tracker = Tracker::in_memory();
    let calls = [
        (
            ModelId::new(Provider::OpenAI, "gpt-4o"),
            Usage::new(12_000, 1_500),
        ),
        (
            ModelId::new(Provider::OpenAI, "gpt-4o-mini"),
            Usage::new(50_000, 8_000),
        ),
        (
            ModelId::new(Provider::Anthropic, "claude-sonnet-4"),
            Usage {
                input_tokens: 9_000,
                cached_tokens: 40_000,
                output_tokens: 2_000,
                reasoning_tokens: 0,
            },
        ),
        (
            ModelId::new(Provider::Gemini, "gemini-2.0-flash"),
            Usage::new(100_000, 10_000),
        ),
        (
            ModelId::new(Provider::Bedrock, "amazon.nova-lite-v1:0"),
            Usage::new(30_000, 3_000),
        ),
        (local, Usage::new(200_000, 20_000)),
    ];
    for (model, usage) in calls {
        tracker.record(model, usage, Tags::new()).await?;
    }

    for (title, by) in [
        ("By provider", GroupBy::Provider),
        ("By model", GroupBy::Model),
    ] {
        println!("\n{title}");
        println!(
            "{:<40} {:>6} {:>12} {:>14}",
            "group", "calls", "tokens", "cost (USD)"
        );
        for (key, agg) in tracker.aggregate_by(&UsageFilter::new(), &by).await? {
            println!(
                "{:<40} {:>6} {:>12} {:>14}",
                key,
                agg.calls,
                agg.usage.total_tokens(),
                agg.cost.amount.round_dp(6)
            );
        }
    }
    let total = tracker.total(&UsageFilter::new()).await?;
    println!("\nTOTAL: {}", total.cost);
    Ok(())
}
