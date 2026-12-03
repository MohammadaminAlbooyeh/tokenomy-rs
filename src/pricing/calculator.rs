//! `compute_cost(usage, model) -> Cost`.

use crate::{Cost, ModelId, Result, TokenomyError, Usage};

/// Compute the cost of a call. TODO: implement with cached/reasoning token handling.
pub fn compute_cost(_usage: &Usage, model: &ModelId) -> Result<Cost> {
    Err(TokenomyError::PricingNotFound(model.name.clone()))
}
