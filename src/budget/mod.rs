//! Spending limits: rolling windows plus Soft/Hard enforcement.

pub mod enforcement;
pub mod window;

pub use enforcement::{BudgetDecision, BudgetEnforcer, BudgetPolicy, EnforcementMode};
pub use window::{BudgetLimit, RollingWindow};
