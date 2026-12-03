//! Nova: single user, in-memory store, preflight + Soft budget. No DB, no tower.
//!
//! Run: cargo run --example nova_personal_agent

use std::sync::Arc;

use tokenomy::{
    preflight, BudgetEnforcer, BudgetLimit, BudgetPolicy, CostGuard, Decimal, ModelId, Provider,
    Tags, Tracker, Usage, UsageFilter,
};

/// Stand-in for a real LLM client call.
async fn fake_llm(prompt: &str) -> Result<(String, Usage), String> {
    let input = preflight::estimate_tokens(prompt);
    Ok((format!("echo: {prompt}"), Usage::new(input, 42)))
}

#[tokio::main]
async fn main() -> tokenomy::Result<()> {
    let budget = Arc::new(BudgetEnforcer::new(
        BudgetPolicy::soft().limit(BudgetLimit::per_day(Decimal::new(500, 2))), // $5/day
    ));
    let guard = CostGuard::new(Tracker::in_memory()).with_budget(budget.clone());
    let model = ModelId::new(Provider::Anthropic, "claude-3-5-haiku");

    for prompt in ["What's on my calendar?", "Summarize my unread email."] {
        let est = preflight::estimate(&model, prompt, 256)?;
        let (reply, rec) = guard
            .call(model.clone(), "nova", Tags::new(), est.cost.amount, || {
                fake_llm(prompt)
            })
            .await?;
        println!("{reply}  (estimated {} / actual {})", est.cost, rec.cost);
    }

    let total = guard.tracker.total(&UsageFilter::new()).await?;
    println!(
        "calls: {}, spent: {}, left today: {:?}",
        total.calls,
        total.cost,
        budget.remaining("nova")
    );
    Ok(())
}
