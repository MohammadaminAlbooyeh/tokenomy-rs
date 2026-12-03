//! Estimate a request's cost *before* sending it.
//!
//! Uses a fast approximate tokenizer (~4 characters per token for English;
//! non-ASCII text counts more heavily). It is an estimate, deliberately
//! slightly pessimistic, not an exact count.

use crate::budget::{BudgetDecision, BudgetEnforcer};
use crate::{compute_cost, Cost, ModelId, Result, TokenomyError, Usage};

/// Approximate token count for `text`.
pub fn estimate_tokens(text: &str) -> u64 {
    let (mut ascii, mut other) = (0u64, 0u64);
    for c in text.chars() {
        if c.is_ascii() {
            ascii += 1;
        } else {
            other += 1;
        }
    }
    // ~4 ASCII chars/token; CJK and other scripts are often ~1 token/char.
    ascii.div_ceil(4) + other
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreflightEstimate {
    pub usage: Usage,
    /// Worst case: prompt + `max_output_tokens` fully used.
    pub cost: Cost,
}

/// Estimate cost for a prompt and an output cap.
pub fn estimate(
    model: &ModelId,
    prompt: &str,
    max_output_tokens: u64,
) -> Result<PreflightEstimate> {
    let usage = Usage::new(estimate_tokens(prompt), max_output_tokens);
    Ok(PreflightEstimate {
        usage,
        cost: compute_cost(&usage, model)?,
    })
}

/// Estimate and check the worst-case cost against a budget.
pub fn check(
    enforcer: &BudgetEnforcer,
    scope: &str,
    model: &ModelId,
    prompt: &str,
    max_output_tokens: u64,
) -> Result<(PreflightEstimate, BudgetDecision)> {
    let est = estimate(model, prompt, max_output_tokens)?;
    let decision = enforcer.check(scope, est.cost.amount)?;
    Ok((est, decision))
}

/// Reject a request whose estimated cost exceeds a hard per-request ceiling.
pub fn ensure_under(est: &PreflightEstimate, ceiling: rust_decimal::Decimal) -> Result<()> {
    if est.cost.amount > ceiling {
        return Err(TokenomyError::BudgetExceeded(format!(
            "estimated request cost {} exceeds per-request ceiling {}",
            est.cost.amount.normalize(),
            ceiling.normalize()
        )));
    }
    Ok(())
}
