//! Speed Network Watch pure domain logic.
//!
//! Dependency & purity invariants:
//! - `#![forbid(unsafe_code)]`: zero FFI, zero OS handles, zero process spawns.
//! - Speeds inside `core` are **bytes per second** (`u64`), never bits; formatting converts explicitly.
//! - Intervals use `std::time::Duration` / monotonic `Instant`; billing/quota dates are passed in as `CivilDate`.

#![forbid(unsafe_code)]

pub mod adapter;
pub mod community_market;
pub mod connections;
pub mod csv;
pub mod custom_assets;
pub mod dataplan;
pub mod diagnostics;
pub mod hardware;
pub mod i18n;
pub mod lan;
pub mod nic_source;
pub mod quality;
pub mod rate;
pub mod secret;
pub mod selection;
pub mod settings;
pub mod speedtest;
pub mod speedtest_servers;
pub mod stats;
pub mod units;
pub mod v06;
pub mod v07;
pub mod v07_extras;
pub mod wifi_analyzer;
pub mod wifi_qr;
