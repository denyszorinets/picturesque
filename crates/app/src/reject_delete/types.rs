//! Plan, arguments and status of deleting rejects (ADR-0018).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What `plan_delete_rejects` reports before deleting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RejectDeletePlan {
    pub photos: usize,
    pub files: usize,
    #[ts(type = "number")]
    pub bytes: u64,
    /// Of those photos, how many are in `_Rejected` already.
    pub in_rejected: usize,
    /// Files the catalog lists that are not on disk any more.
    pub missing_files: usize,
    /// Deleted media files remembered so far.
    pub remembered: usize,
}

/// Arguments of `delete_rejects`: the plan the user confirmed.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct DeleteRejectsArgs {
    pub expected_photos: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RejectDeleteState {
    Idle,
    Running,
    Completed,
    Cancelled,
}

/// A photo that was not deleted, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RejectDeleteKept {
    #[ts(type = "number")]
    pub photo_id: i64,
    pub reason: String,
}

/// Returned by `delete_rejects` and `delete_rejects_status`, and sent as
/// `reject_delete_progress`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct RejectDeleteStatus {
    pub state: RejectDeleteState,
    /// Photos looked at so far, deleted or kept.
    pub done: usize,
    pub total: usize,
    pub deleted: usize,
    /// Photos whose files were gone already (deleted by hand).
    pub gone: usize,
    pub files: usize,
    #[ts(type = "number")]
    pub bytes: u64,
    pub kept: Vec<RejectDeleteKept>,
}

impl RejectDeleteStatus {
    pub(super) fn idle() -> Self {
        Self {
            state: RejectDeleteState::Idle,
            done: 0,
            total: 0,
            deleted: 0,
            gone: 0,
            files: 0,
            bytes: 0,
            kept: Vec::new(),
        }
    }
}
