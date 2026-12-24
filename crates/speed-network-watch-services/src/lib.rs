//! Orchestration services for Speed Network Watch.
//!
//! Services are `#![forbid(unsafe_code)]`, run on worker threads (never block the GPUI UI thread),
//! and communicate with UI exclusively through owned messages (`crossbeam-channel` / GPUI events).

#![forbid(unsafe_code)]

pub mod atomic_io;
pub mod config;
pub mod custom_assets;
pub mod hardware;
pub mod history;
pub mod processes;
pub mod qr_export;
pub mod sampler;
pub mod settings_store;
pub mod speedtest;
