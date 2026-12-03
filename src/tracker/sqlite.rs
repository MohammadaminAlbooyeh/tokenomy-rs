//! SQLite-backed store (feature `sqlite`).

use std::str::FromStr;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqliteRow};
use sqlx::{QueryBuilder, Row, Sqlite};

use super::{UsageFilter, UsageStore};
use crate::{Cost, ModelId, Provider, Result, TokenomyError, Usage, UsageRecord};

const MIGRATION: &str = include_str!("../../migrations/sqlite/0001_create_usage_table.sql");

#[derive(Debug, Clone)]
pub struct SqliteStore {
    pool: SqlitePool,
}

impl SqliteStore {
    /// Connect (creating the file if needed) and run migrations.
    /// `url` like `sqlite://usage.db` or `sqlite::memory:`.
    pub async fn connect(url: &str) -> Result<Self> {
        let opts = SqliteConnectOptions::from_str(url)?.create_if_missing(true);
        let pool = SqlitePool::connect_with(opts).await?;
        let store = Self { pool };
        store.migrate().await?;
        Ok(store)
    }

    pub fn from_pool(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn migrate(&self) -> Result<()> {
        sqlx::raw_sql(MIGRATION).execute(&self.pool).await?;
        Ok(())
    }
}

fn row_to_record(row: &SqliteRow) -> Result<UsageRecord> {
    let provider: String = row.try_get("provider")?;
    let cost: String = row.try_get("cost")?;
    let tags: String = row.try_get("tags")?;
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
        tags: serde_json::from_str(&tags)?,
        timestamp: ts,
    })
}

#[async_trait]
impl UsageStore for SqliteStore {
    async fn record(&self, r: UsageRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO usage_records (provider, model, input_tokens, output_tokens, cached_tokens, \
             reasoning_tokens, cost, currency, tags, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(r.model.provider.to_string())
        .bind(&r.model.name)
        .bind(r.usage.input_tokens as i64)
        .bind(r.usage.output_tokens as i64)
        .bind(r.usage.cached_tokens as i64)
        .bind(r.usage.reasoning_tokens as i64)
        .bind(r.cost.amount.to_string())
        .bind(r.cost.currency.to_string())
        .bind(serde_json::to_string(&r.tags)?)
        .bind(r.timestamp)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn query(&self, f: &UsageFilter) -> Result<Vec<UsageRecord>> {
        let mut qb: QueryBuilder<Sqlite> =
            QueryBuilder::new("SELECT * FROM usage_records WHERE 1=1");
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
        qb.push(" ORDER BY created_at");
        let rows = qb.build().fetch_all(&self.pool).await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in &rows {
            let rec = row_to_record(row)?;
            // Tag filtering happens in Rust to stay portable across SQLite builds.
            if f.matches(&rec) {
                out.push(rec);
            }
        }
        Ok(out)
    }
}
