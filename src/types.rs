//! Core domain types.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::error::TokenomyError;

/// An LLM API provider.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Provider {
    OpenAI,
    Anthropic,
    Gemini,
    Bedrock,
    Custom(String),
}

impl fmt::Display for Provider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Provider::OpenAI => f.write_str("openai"),
            Provider::Anthropic => f.write_str("anthropic"),
            Provider::Gemini => f.write_str("gemini"),
            Provider::Bedrock => f.write_str("bedrock"),
            Provider::Custom(name) => write!(f, "custom:{name}"),
        }
    }
}

impl FromStr for Provider {
    type Err = TokenomyError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "openai" => Provider::OpenAI,
            "anthropic" => Provider::Anthropic,
            "gemini" => Provider::Gemini,
            "bedrock" => Provider::Bedrock,
            other => match other.strip_prefix("custom:") {
                Some(name) => Provider::Custom(name.to_string()),
                None => return Err(TokenomyError::Invalid(format!("unknown provider `{s}`"))),
            },
        })
    }
}

/// A model identifier, scoped to its provider.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ModelId {
    pub provider: Provider,
    pub name: String,
}

impl ModelId {
    pub fn new(provider: Provider, name: impl Into<String>) -> Self {
        Self {
            provider,
            name: name.into(),
        }
    }
}

impl fmt::Display for ModelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.provider, self.name)
    }
}

/// Token counts for a single call.
///
/// Conventions (so each token is billed exactly once):
/// - `input_tokens`: uncached prompt tokens, billed at the input rate.
/// - `cached_tokens`: prompt tokens served from cache, billed at the cached rate.
/// - `output_tokens`: visible completion tokens, billed at the output rate.
/// - `reasoning_tokens`: hidden reasoning tokens, billed at the reasoning rate
///   (the output rate unless the model's pricing says otherwise).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: u64,
    pub reasoning_tokens: u64,
}

impl Usage {
    pub fn new(input_tokens: u64, output_tokens: u64) -> Self {
        Self {
            input_tokens,
            output_tokens,
            ..Default::default()
        }
    }

    pub fn total_tokens(&self) -> u64 {
        self.input_tokens + self.output_tokens + self.cached_tokens + self.reasoning_tokens
    }
}

impl std::ops::Add for Usage {
    type Output = Usage;
    fn add(self, o: Usage) -> Usage {
        Usage {
            input_tokens: self.input_tokens + o.input_tokens,
            output_tokens: self.output_tokens + o.output_tokens,
            cached_tokens: self.cached_tokens + o.cached_tokens,
            reasoning_tokens: self.reasoning_tokens + o.reasoning_tokens,
        }
    }
}

impl std::ops::AddAssign for Usage {
    fn add_assign(&mut self, o: Usage) {
        *self = *self + o;
    }
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub enum Currency {
    #[default]
    Usd,
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Currency::Usd => f.write_str("USD"),
        }
    }
}

/// Monetary value backed by `rust_decimal` (never `f64`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Cost {
    pub amount: Decimal,
    pub currency: Currency,
}

impl Cost {
    pub fn usd(amount: Decimal) -> Self {
        Self {
            amount,
            currency: Currency::Usd,
        }
    }

    pub fn zero() -> Self {
        Self::default()
    }
}

impl std::ops::Add for Cost {
    type Output = Cost;
    fn add(self, o: Cost) -> Cost {
        Cost {
            amount: self.amount + o.amount,
            currency: self.currency,
        }
    }
}

impl std::ops::AddAssign for Cost {
    fn add_assign(&mut self, o: Cost) {
        self.amount += o.amount;
    }
}

impl fmt::Display for Cost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.amount.normalize(), self.currency)
    }
}

/// Free-form labels attached to a call (tenant, user, feature, ...).
pub type Tags = BTreeMap<String, String>;

/// One recorded LLM call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageRecord {
    pub model: ModelId,
    pub usage: Usage,
    pub cost: Cost,
    pub tags: Tags,
    pub timestamp: DateTime<Utc>,
}

impl UsageRecord {
    pub fn new(model: ModelId, usage: Usage, cost: Cost) -> Self {
        Self {
            model,
            usage,
            cost,
            tags: Tags::new(),
            timestamp: Utc::now(),
        }
    }

    pub fn with_tag(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.tags.insert(key.into(), value.into());
        self
    }
}
