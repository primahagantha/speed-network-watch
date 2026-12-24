//! Interface boundary between platform NIC backends and orchestration services.
//!
//! Lives in `core` so `platform` and `services` both depend downward on `core`
//! without creating a `platform <-> services` cycle.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::adapter::AdapterSnapshot;

#[derive(Debug, thiserror::Error)]
pub enum NicSourceError {
    #[error("Windows IP Helper API error {0}")]
    Win32(u32),
    #[error("unexpected OS table header from IP Helper API")]
    InvalidTable,
    #[error("network adapter sampling not supported on this OS")]
    UnsupportedOs,
    #[error("nic source failure: {0}")]
    Backend(String),
}

/// Snapshot source for cumulative per-interface octet counters.
/// Implementations must be safe to call repeatedly from a single worker thread (`Send`).
pub trait NicSource: Send {
    fn snapshot(&self) -> Result<Vec<AdapterSnapshot>, NicSourceError>;
}

/// Serializable helper used by diagnostic reports.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NicProbeError {
    pub message: String,
}
