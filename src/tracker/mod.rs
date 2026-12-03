//! Usage recording and querying via the swappable [`UsageStore`] trait.

#[cfg(feature = "memory")]
pub mod memory;
#[cfg(feature = "postgres")]
pub mod postgres;
#[cfg(feature = "sqlite")]
pub mod sqlite;

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::pricing::{compute_cost_with, PricingRegistry};
use crate::{compute_cost, Cost, ModelId, Provider, Result, Tags, Usage, UsageRecord};

/// Which records to select. Empty filter = everything.
#[derive(Debug, Clone, Default)]
pub struct UsageFilter {
    pub provider: Option<Provider>,
    pub model: Option<String>,
    pub since: Option<DateTime<Utc>>,
    pub until: Option<DateTime<Utc>>,
    /// All of these tags must match.
    pub tags: Tags,
}

impl UsageFilter {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn provider(mut self, p: Provider) -> Self {
        self.provider = Some(p);
        self
    }
    pub fn model(mut self, m: impl Into<String>) -> Self {
        self.model = Some(m.into());
        self
    }
    pub fn since(mut self, t: DateTime<Utc>) -> Self {
        self.since = Some(t);
        self
    }
    pub fn until(mut self, t: DateTime<Utc>) -> Self {
        self.until = Some(t);
        self
    }
    pub fn tag(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.tags.insert(k.into(), v.into());
        self
    }

    pub fn matches(&self, r: &UsageRecord) -> bool {
        self.provider
            .as_ref()
            .is_none_or(|p| *p == r.model.provider)
            && self.model.as_ref().is_none_or(|m| *m == r.model.name)
            && self.since.is_none_or(|t| r.timestamp >= t)
            && self.until.is_none_or(|t| r.timestamp < t)
            && self.tags.iter().all(|(k, v)| r.tags.get(k) == Some(v))
    }
}

/// How to group an aggregation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupBy {
    Provider,
    Model,
    /// Group by a tag's value; records without it go under `""`.
    Tag(String),
    /// Group by UTC day, `YYYY-MM-DD`.
    Day,
}

impl GroupBy {
    pub fn key(&self, r: &UsageRecord) -> String {
        match self {
            GroupBy::Provider => r.model.provider.to_string(),
            GroupBy::Model => r.model.to_string(),
            GroupBy::Tag(t) => r.tags.get(t).cloned().unwrap_or_default(),
            GroupBy::Day => r.timestamp.format("%Y-%m-%d").to_string(),
        }
    }
}

/// Totals for one group.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aggregate {
    pub calls: u64,
    pub usage: Usage,
    pub cost: Cost,
}

impl Aggregate {
    pub fn add(&mut self, r: &UsageRecord) {
        self.calls += 1;
        self.usage += r.usage;
        self.cost += r.cost;
    }
}

/// Sum records into groups. Used by default `aggregate_by` implementations.
pub fn aggregate(records: &[UsageRecord], by: &GroupBy) -> BTreeMap<String, Aggregate> {
    let mut out: BTreeMap<String, Aggregate> = BTreeMap::new();
    for r in records {
        out.entry(by.key(r)).or_default().add(r);
    }
    out
}

/// Storage backend for usage records.
#[async_trait]
pub trait UsageStore: Send + Sync {
    async fn record(&self, record: UsageRecord) -> Result<()>;

    async fn query(&self, filter: &UsageFilter) -> Result<Vec<UsageRecord>>;

    async fn aggregate_by(
        &self,
        filter: &UsageFilter,
        by: &GroupBy,
    ) -> Result<BTreeMap<String, Aggregate>> {
        Ok(aggregate(&self.query(filter).await?, by))
    }

    async fn total(&self, filter: &UsageFilter) -> Result<Aggregate> {
        let mut agg = Aggregate::default();
        for r in self.query(filter).await? {
            agg.add(&r);
        }
        Ok(agg)
    }
}

/// High-level handle: prices calls and writes them to a store.
#[derive(Clone)]
pub struct Tracker {
    store: Arc<dyn UsageStore>,
    pricing: Option<Arc<PricingRegistry>>,
}

impl Tracker {
    pub fn new(store: impl UsageStore + 'static) -> Self {
        Self {
            store: Arc::new(store),
            pricing: None,
        }
    }

    pub fn from_arc(store: Arc<dyn UsageStore>) -> Self {
        Self {
            store,
            pricing: None,
        }
    }

    /// Use an explicit pricing registry instead of the global one.
    pub fn with_pricing(mut self, registry: PricingRegistry) -> Self {
        self.pricing = Some(Arc::new(registry));
        self
    }

    #[cfg(feature = "memory")]
    pub fn in_memory() -> Self {
        Self::new(memory::InMemoryStore::new())
    }

    pub fn store(&self) -> &Arc<dyn UsageStore> {
        &self.store
    }

    pub fn cost_of(&self, model: &ModelId, usage: &Usage) -> Result<Cost> {
        match &self.pricing {
            Some(reg) => compute_cost_with(reg, usage, model),
            None => compute_cost(usage, model),
        }
    }

    /// Price and record a completed call; returns the stored record.
    pub async fn record(&self, model: ModelId, usage: Usage, tags: Tags) -> Result<UsageRecord> {
        let cost = self.cost_of(&model, &usage)?;
        let mut rec = UsageRecord::new(model, usage, cost);
        rec.tags = tags;
        self.store.record(rec.clone()).await?;
        tracing::debug!(model = %rec.model, cost = %rec.cost, "recorded LLM usage");
        Ok(rec)
    }

    pub async fn query(&self, filter: &UsageFilter) -> Result<Vec<UsageRecord>> {
        self.store.query(filter).await
    }

    pub async fn aggregate_by(
        &self,
        filter: &UsageFilter,
        by: &GroupBy,
    ) -> Result<BTreeMap<String, Aggregate>> {
        self.store.aggregate_by(filter, by).await
    }

    pub async fn total(&self, filter: &UsageFilter) -> Result<Aggregate> {
        self.store.total(filter).await
    }
}
