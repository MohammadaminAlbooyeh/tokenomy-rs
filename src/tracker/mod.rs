//! Usage recording and querying via the swappable `UsageStore` trait.

#[cfg(feature = "memory")]
pub mod memory;
#[cfg(feature = "postgres")]
pub mod postgres;
#[cfg(feature = "sqlite")]
pub mod sqlite;

// TODO: define `UsageStore` trait (record, query, aggregate_by).
