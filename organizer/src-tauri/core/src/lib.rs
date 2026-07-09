//! TidyDesk core engine: filesystem scanning, rule-based organization
//! planning, safe plan execution, and undo journaling.
//!
//! This crate is GUI-free so it can be unit/integration tested anywhere;
//! the Tauri shell wraps it with IPC commands.

pub mod executor;
pub mod journal;
pub mod planner;
pub mod rules;
pub mod scanner;
pub mod settings;

pub use executor::{execute_plan, ExecuteProgress, ExecutionReport};
pub use journal::{list_runs, undo_run, RunSummary, UndoReport};
pub use planner::{build_plan, MovePlan, PlanSummary, PlannedMove};
pub use rules::{default_ruleset, DateScheme, Matcher, Rule, RuleSet};
pub use scanner::{scan, DuplicateGroup, FileEntry, ScanOptions, ScanProgress, ScanResult};
pub use settings::AppSettings;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid rule regex `{pattern}`: {source}")]
    Regex {
        pattern: String,
        source: regex::Error,
    },
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;
