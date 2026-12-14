pub mod analysis;
pub mod docs;
pub mod health;
pub mod i18n;
pub mod memory;
pub mod models;
pub mod outbound;
pub mod permissions;
pub mod planner;
pub mod release;
pub mod schedule;

pub use analysis::*;
pub use docs::*;
pub use health::*;
pub use i18n::*;
pub use memory::*;
pub use models::*;
pub use outbound::*;
pub use permissions::*;
pub use planner::*;
pub use release::*;
pub use schedule::*;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("Approval required: {0}")]
    ApprovalRequired(String),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("Storage error: {0}")]
    Storage(String),
    #[error("Git error: {0}")]
    Git(String),
}

pub type CoreResult<T> = Result<T, CoreError>;
