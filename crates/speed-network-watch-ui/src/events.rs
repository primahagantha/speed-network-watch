//! UI <-> runtime command contracts. Pure types; no OS or GPUI handles cross these messages.

#![forbid(unsafe_code)]

use std::sync::Arc;

use speed_network_watch_core::settings::AppSettings;

#[derive(Debug, Clone)]
pub enum UiCommand {
    ShowMainWindow,
    CloseMainWindowToTray,
    ToggleWidgetWindow,
    CloseWidgetWindow,
    BeginWidgetDrag,
    SaveSettings(Box<AppSettings>),
    RefreshNetworkInfo,
    SetWatchingProcesses(bool),
    RunPing(String),
    StartSpeedTest,
    CancelSpeedTest,
    ClearTestHistory,
    ClearUsageHistory,
    ExportReport,
    OpenConfigFolder,
    OpenLogsFolder,
    OpenCrashesFolder,
    ReportCrashToGitHub,
    ClearCrashReports,
    OpenRepoUrl,
    QuitApplication,
}

/// Type-erased sender so `ui` crate stays free of channel-library and runtime dependencies.
pub type CommandSink = Arc<dyn Fn(UiCommand) + Send + Sync>;
