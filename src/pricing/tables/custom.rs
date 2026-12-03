//! Caller-registered pricing for self-hosted or unlisted models.
//! Registered prices override built-in tables.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use crate::pricing::ModelPricing;
use crate::types::ModelId;

/// A pricing lookup: custom overrides first, then built-in tables.
#[derive(Debug, Default, Clone)]
pub struct PricingRegistry {
    custom: HashMap<ModelId, ModelPricing>,
}

impl PricingRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, model: ModelId, pricing: ModelPricing) -> &mut Self {
        self.custom.insert(model, pricing);
        self
    }

    pub fn get(&self, model: &ModelId) -> Option<ModelPricing> {
        self.custom
            .get(model)
            .copied()
            .or_else(|| super::builtin(&model.provider, &model.name))
    }
}

fn global() -> &'static RwLock<PricingRegistry> {
    static GLOBAL: OnceLock<RwLock<PricingRegistry>> = OnceLock::new();
    GLOBAL.get_or_init(|| RwLock::new(PricingRegistry::new()))
}

/// Register pricing in the process-wide registry used by [`crate::compute_cost`].
pub fn register_custom_pricing(model: ModelId, pricing: ModelPricing) {
    global()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .register(model, pricing);
}

pub(crate) fn global_lookup(model: &ModelId) -> Option<ModelPricing> {
    global()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(model)
}
