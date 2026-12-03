//! In-process store: zero dependencies, zero setup (used by Nova).

use async_trait::async_trait;
use tokio::sync::RwLock;

use super::{UsageFilter, UsageStore};
use crate::{Result, UsageRecord};

#[derive(Debug, Default)]
pub struct InMemoryStore {
    records: RwLock<Vec<UsageRecord>>,
    /// Keep at most this many records (oldest dropped). `None` = unbounded.
    capacity: Option<usize>,
}

impl InMemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bound memory use for long-running processes.
    pub fn with_capacity_limit(capacity: usize) -> Self {
        Self {
            records: RwLock::new(Vec::new()),
            capacity: Some(capacity),
        }
    }

    pub async fn len(&self) -> usize {
        self.records.read().await.len()
    }

    pub async fn is_empty(&self) -> bool {
        self.records.read().await.is_empty()
    }

    pub async fn clear(&self) {
        self.records.write().await.clear();
    }
}

#[async_trait]
impl UsageStore for InMemoryStore {
    async fn record(&self, record: UsageRecord) -> Result<()> {
        let mut recs = self.records.write().await;
        recs.push(record);
        if let Some(cap) = self.capacity {
            if recs.len() > cap {
                let excess = recs.len() - cap;
                recs.drain(..excess);
            }
        }
        Ok(())
    }

    async fn query(&self, filter: &UsageFilter) -> Result<Vec<UsageRecord>> {
        Ok(self
            .records
            .read()
            .await
            .iter()
            .filter(|r| filter.matches(r))
            .cloned()
            .collect())
    }
}
