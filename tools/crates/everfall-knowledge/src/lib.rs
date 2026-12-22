//! Everfall's knowledge records: load them, check them, and compute progress.
//!
//! The formats and the meaning of every state are in `research/KNOWLEDGE.md`.

mod base;
mod front_matter;
mod pending_list;
mod record;
mod report;

pub use base::{KnowledgeBase, Problem};
pub use pending_list::PendingList;
pub use record::{
    Capability, Client, Date, EvidenceKind, EvidenceRef, Finding, FindingStatus, FunctionInventory,
    Hex, Knowledge, MeasuredBuild, Pending, PendingState, Priority, Run, RunResult, Server, Sha256,
    System,
};
pub use report::{FunctionTotal, Report, StateCount};
