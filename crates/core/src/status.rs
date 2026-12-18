//! The unified status every store's own status is mapped to.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    InReview,
    Rejected,
    /// Approved but not yet on sale (e.g. waiting for a scheduled release).
    Pending,
    Live,
    Withdrawn,
    Unknown,
}
