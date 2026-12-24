//! UI <-> runtime command contracts. Pure types; no OS or GPUI handles cross these messages.

#![forbid(unsafe_code)]

use std::sync::Arc;

use speed_network_watch_core::custom_assets::{CustomAppTheme, CustomWidgetShape, WidgetBodyShape};
use speed_network_watch_core::selection::AdapterMode;
use speed_network_watch_core::settings::{
    AppSettings, AppSkin, PositionPreset, ThemeMode, WidgetLayout,
};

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
    Community,
    Studio,
    About,
}

/// Target slot when picking or clearing a custom PNG/WebP/SVG icon inside Studio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconTarget {
    ThemeLogo,
    ThemeDownload,
    ThemeUpload,
    ShapeElement(String),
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
    SetAppSkin(AppSkin),
    SelectCustomTheme(String),
    SelectCustomShape(String),
    ReloadCustomAssets,
    OpenShapesFolder,
    OpenThemesFolder,
    OpenCommunityUrl(String),
    SnapWidgetToTaskbar,
    ToggleAllowTaskbarOverlap(bool),
    RefreshSavedWifiProfiles,
    RevealWifiPassword {
        interface_guid: String,
        profile_name: String,
    },
    HideWifiPassword {
        profile_name: String,
    },
    RunMultiPing(Vec<String>),
    CopyLocalIp,
    CheckForUpdates,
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
    RequestLocationAccess,
    OpenLocationSettings,
    SelectSpeedTestSource(String),
    SetCustomSpeedTestUrl(String),
    SetSpeedTestStreams(u8),
    RankSpeedTestSources,
    DownloadUpdate,
    InstallDownloadedUpdate,
    OpenAuthorProfile,
    OpenWebsiteUrl(String),
    ToggleAutoUpdate(bool),
    ImportCustomAssetText(String),
    ApplyMarketTheme(String),
    ApplyMarketShape(String),
    RefreshMarketCatalog,
    SaveCustomShape(Box<CustomWidgetShape>),
    SaveCustomTheme(Box<CustomAppTheme>),
    DeleteCustomShape(String),
    DeleteCustomTheme(String),
    CloneCurrentSkinToCustom,
    NudgeShapeElement {
        element_id: String,
        dx: f32,
        dy: f32,
    },
    ResizeShapeElement {
        element_id: String,
        dw: f32,
        dh: f32,
    },
    AddShapeElement(String),
    RemoveShapeElement(String),
    SetShapeBodyShape(WidgetBodyShape),
    SetShapeDimensions {
        width: u32,
        height: u32,
    },
    SetShapeTypography {
        font_family: String,
        font_size_pt: f32,
    },
    ExportActivityLogs,
    ClearActivityView,
    SetEditorSelectedElement(Option<String>),
    PickCustomIcon(IconTarget),
    ClearCustomIcon(IconTarget),
    ApplyThemeIconPack(String),
}

/// Type-erased sender so `ui` crate stays free of channel-library and runtime dependencies.
pub type CommandSink = Arc<dyn Fn(UiCommand) + Send + Sync>;
