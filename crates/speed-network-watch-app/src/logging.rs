//! Daily rotating structured logging under `<config_dir>/logs`.
//!
//! Security rule: never log Wi-Fi passphrases, DPAPI blobs, Authorization headers, or raw secrets.

use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{fmt, EnvFilter};

pub fn init_logging(logs_dir: &Path) -> Option<WorkerGuard> {
    if std::fs::create_dir_all(logs_dir).is_err() {
        return None;
    }
    let file_appender = tracing_appender::rolling::daily(logs_dir, "speed-network-watch.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let default_level = if cfg!(debug_assertions) {
        "info"
    } else {
        "warn"
    };
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_level));

    let _ = fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(non_blocking)
        .try_init();

    Some(guard)
}
