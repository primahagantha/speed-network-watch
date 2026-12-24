//! UI <-> runtime command contracts. Pure types; no OS or GPUI handles cross these messages.

#![forbid(unsafe_code)]

use std::sync::Arc;

use speed_network_watch_core::selection::AdapterMode;
use speed_network_watch_core::settings::{AppSettings, PositionPreset, ThemeMode, WidgetLayout};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTarget {
    Dashboard,
    SpeedTest,
    AdapterConfig,
    NetworkInterface,
    UsageStats,
    DataPlan,
    TestHistory,
    WiFi,
    NetworkInfo,
    ActiveProcess,
    NetworkTools,
    StopWatch,
    Logs,
    Settings,
    About,
}

#[derive(Debug, Clone)]
pub enum UiCommand {
    ShowMainWindow,
    OpenMainPage(NavTarget),
    CloseMainWindowToTray,
    ToggleWidgetWindow,
    CloseWidgetWindow,
    BeginWidgetDrag,
    PersistWidgetPos,
    BeginWidgetResize,
    OpenWidgetContextMenu,
    ResizeWidgetForLayout(WidgetLayout),
    SetWidgetScale(u8),
    SetWidgetColorPreset(String),
    SetAppTheme(ThemeMode),
    MoveWidgetTo(PositionPreset),
    ApplyAlwaysOnTop(bool),
    SaveSettings(Box<AppSettings>),
    TogglePauseMonitoring,
    SetRefreshIntervalMs(u32),
    SetAdapterMode(AdapterMode),
    SetWidgetLayout(WidgetLayout),
    ToggleAlwaysOnTop,
    ToggleLockPosition,
    ResetWidgetDefaults,
    RefreshNetworkInfo,
    RefreshLogs,
    RefreshConnections,
    SetWatchingProcesses(bool),
    RunPing(String),
    RunTraceroute(String),
    RunDnsBenchmark,
    RunHealthCheck,
    ScanLanDevices,
    ScanNearbyWifi,
    StartSpeedTest,
    CancelSpeedTest,
    ClearTestHistory,
    ClearUsageHistory,
    ExportReport,
    ExportUsageCsv,
    ExportHistoryCsv,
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
