//! Postgres-backed store for multi-tenant backends (feature `postgres`).
//!
//! The `tenant_id` column is filled from the `tenant_id` tag, if present.

use std::str::FromStr;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sqlx::postgres::{PgPool, PgPoolOptions, PgRow};
use sqlx::{Postgres, QueryBuilder, Row};

use super::{UsageFilter, UsageStore};
use crate::{Cost, ModelId, Provider, Result, TokenomyError, Usage, UsageRecord};

const MIGRATION: &str = include_str!("../../migrations/postgres/0001_create_usage_table.sql");

#[derive(Debug, Clone)]
pub struct PostgresStore {
    pool: PgPool,
}

impl PostgresStore {
    /// Connect and run migrations.
    pub async fn connect(url: &str) -> Result<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(10)
            .connect(url)
            .await?;
        let store = Self { pool };
        store.migrate().await?;
        Ok(store)
    }

    pub fn from_pool(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn migrate(&self) -> Result<()> {
        sqlx::raw_sql(MIGRATION).execute(&self.pool).await?;
        Ok(())
    }
}

fn row_to_record(row: &PgRow) -> Result<UsageRecord> {
    let provider: String = row.try_get("provider")?;
    let cost: String = row.try_get("cost_text")?;
    let tags: serde_json::Value = row.try_get("tags")?;
    let ts: DateTime<Utc> = row.try_get("created_at")?;
    Ok(UsageRecord {
        model: ModelId::new(
            Provider::from_str(&provider)?,
            row.try_get::<String, _>("model")?,
        ),
        usage: Usage {
            input_tokens: row.try_get::<i64, _>("input_tokens")? as u64,
            output_tokens: row.try_get::<i64, _>("output_tokens")? as u64,
            cached_tokens: row.try_get::<i64, _>("cached_tokens")? as u64,
            reasoning_tokens: row.try_get::<i64, _>("reasoning_tokens")? as u64,
        },
        cost: Cost::usd(
            Decimal::from_str(&cost).map_err(|e| TokenomyError::Storage(e.to_string()))?,
        ),
        tags: serde_json::from_value(tags)?,
        timestamp: ts,
    })
}

#[async_trait]
impl UsageStore for PostgresStore {
    async fn record(&self, r: UsageRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO usage_records (tenant_id, provider, model, input_tokens, output_tokens, \
             cached_tokens, reasoning_tokens, cost, currency, tags, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8::numeric, $9, $10, $11)",
        )
        .bind(r.tags.get("tenant_id").cloned())
        .bind(r.model.provider.to_string())
        .bind(&r.model.name)
        .bind(r.usage.input_tokens as i64)
        .bind(r.usage.output_tokens as i64)
        .bind(r.usage.cached_tokens as i64)
        .bind(r.usage.reasoning_tokens as i64)
        .bind(r.cost.amount.to_string())
        .bind(r.cost.currency.to_string())
        .bind(serde_json::to_value(&r.tags)?)
        .bind(r.timestamp)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn query(&self, f: &UsageFilter) -> Result<Vec<UsageRecord>> {
        let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(
            "SELECT provider, model, input_tokens, output_tokens, cached_tokens, reasoning_tokens, \
             cost::text AS cost_text, tags, created_at FROM usage_records WHERE 1=1",
        );
        if let Some(p) = &f.provider {
            qb.push(" AND provider = ").push_bind(p.to_string());
        }
        if let Some(m) = &f.model {
            qb.push(" AND model = ").push_bind(m.clone());
        }
        if let Some(t) = f.since {
            qb.push(" AND created_at >= ").push_bind(t);
        }
        if let Some(t) = f.until {
            qb.push(" AND created_at < ").push_bind(t);
        }
        if let Some(tenant) = f.tags.get("tenant_id") {
            qb.push(" AND tenant_id = ").push_bind(tenant.clone());
        }
        if !f.tags.is_empty() {
            qb.push(" AND tags @> ")
                .push_bind(serde_json::to_value(&f.tags)?);
        }
        qb.push(" ORDER BY created_at");
        let rows = qb.build().fetch_all(&self.pool).await?;
        rows.iter().map(row_to_record).collect()
    }
}
