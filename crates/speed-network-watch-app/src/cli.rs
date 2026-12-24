//! Command-line arguments for Speed Network Watch.

use std::path::PathBuf;

use clap::Parser;

#[derive(Debug, Clone, Parser)]
#[command(
    name = "speed-network-watch",
    version,
    about = "Free, open-source native Rust + GPUI network speed monitor and diagnostics toolkit"
)]
pub struct CliArgs {
    /// Override configuration, history, and log directory.
    #[arg(long)]
    pub config_dir: Option<PathBuf>,

    /// Start with the main dashboard window hidden (floating widget remains controlled by settings).
    #[arg(long)]
    pub minimized: bool,

    /// Do not open the floating speed widget on startup.
    #[arg(long)]
    pub no_widget: bool,

    /// Keep a console attached on Windows release builds for diagnostic logs.
    #[arg(long)]
    pub console: bool,

    /// Run headless end-to-end smoke checks (config, NIC sampling, network info, Wi-Fi), print JSON, and exit.
    #[arg(long)]
    pub self_test: bool,

    /// Stream newline-delimited JSON status ticks to stdout (for Waybar, Polybar, tmux, or scripts).
    #[arg(long)]
    pub status_json: bool,

    /// Sampling interval in milliseconds for `--status-json` (clamped to 250..=10000).
    #[arg(long, default_value_t = 1000)]
    pub interval_ms: u64,
}
