//! Per-model pricing tables and cost calculation.

pub mod calculator;
pub mod tables;

pub use calculator::compute_cost;
