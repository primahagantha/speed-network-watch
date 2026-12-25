//! Background worker orchestration for Speed Network Watch.
//!
//! Keeps every OS call, HTTP speed test, ICMP probe, WLAN query, `sysinfo` refresh, and disk write
//! off the GPUI UI thread, communicating strictly via owned `crossbeam-channel` messages.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::{bounded, Receiver, Sender};
use parking_lot::Mutex;
use speed_network_watch_core::community_market::{
    parse_and_validate_catalog, CommunityMarketEntry, MARKET_CATALOG_RAW_URL,
};
use speed_network_watch_core::connections::SocketEntry;
use speed_network_watch_core::csv::{format_test_history_csv, format_usage_csv};
use speed_network_watch_core::custom_assets::{
    encode_icon_bytes_to_data_uri, sanitize_svg_markup, CustomAppTheme, CustomWidgetShape,
    MAX_CUSTOM_ICON_BYTES, MAX_SVG_BYTES,
};
use speed_network_watch_core::dataplan::{CivilDate, DataPlanUsage};
use speed_network_watch_core::diagnostics::{
    evaluate_router_vs_isp, sanitize_ping_targets, DnsBenchResult, HealthStatus, HealthVerdict,
    OutageRecord, TraceHop, MAX_CUSTOM_PING_TARGETS,
};
use speed_network_watch_core::hardware::HardwareMetrics;
use speed_network_watch_core::lan::{mark_new_devices, LanDevice};
use speed_network_watch_core::secret::SecretString;
use speed_network_watch_core::selection::AdapterMode;
use speed_network_watch_core::settings::AppSettings;
use speed_network_watch_core::speedtest::{SpeedTestConfig, SpeedTestProgress, SpeedTestResult};
use speed_network_watch_core::units::format_bytes_decimal;
use speed_network_watch_core::wifi_analyzer::NearbyWifi;
use speed_network_watch_core::wifi_qr::{wifi_qr_payload, WifiSecurity};
use speed_network_watch_services::config::ConfigOverrides;
use speed_network_watch_services::custom_assets::{
    load_shapes_from_config, load_themes_from_config, save_custom_shape, save_custom_theme,
};
use speed_network_watch_services::hardware::HardwareSampler;
use speed_network_watch_services::history::{OutageLog, TestHistory, UsageTracker};
use speed_network_watch_services::processes::{ProcessEntry, ProcessMonitor};
use speed_network_watch_services::sampler::{SamplerService, SystemClock, TickOutcome};
use speed_network_watch_services::settings_store;
use speed_network_watch_services::speedtest::{run_speed_test, CancellationToken};
use speed_network_watch_ui::events::{IconTarget, UiCommand};
use speed_network_watch_ui::state::{
    AdapterRow, LogEntryView, LogFilter, NetworkInfoView, PingView, ProcessRow,
    SavedWifiProfileView, UpdateInfo, WifiRow,
};

const USAGE_FILE: &str = "usage.json";
const TEST_HISTORY_FILE: &str = "test-history.json";
const OUTAGES_FILE: &str = "outages.json";
const USAGE_PERSIST_INTERVAL: Duration = Duration::from_secs(30);
const GITHUB_RELEASES_API_URL: &str =
    "https://api.github.com/repos/primahagantha/speed-network-watch/releases/latest";
const GITHUB_RELEASES_PAGE_URL: &str =
    "https://github.com/primahagantha/speed-network-watch/releases";
const UPDATE_CHECK_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_MULTI_PING_CONCURRENCY: usize = 4;

/// Events pushed from background workers to the GPUI UI pump.
#[derive(Debug)]
pub enum RuntimeEvent {
    Tick {
        download_bps: u64,
        upload_bps: u64,
        interval_ms: u32,
        mode_used: AdapterMode,
        selected_summary: String,
        fell_back: bool,
        adapters: Vec<AdapterRow>,
        usage_days: Vec<(String, u64, u64)>,
        usage_hourly: Vec<(String, u64, u64)>,
        usage_per_adapter: Vec<(String, u64, u64)>,
        usage_total_down: u64,
        usage_total_up: u64,
        quota_alert_percent: Option<u32>,
        on_battery: Option<bool>,
    },
    NetworkInfo {
        info: Option<NetworkInfoView>,
        wifi: Vec<WifiRow>,
        wifi_note: Option<String>,
    },
    PingFinished(PingView),
    MultiPingFinished(Vec<PingView>),
    TracerouteFinished(Result<Vec<TraceHop>, String>),
    DnsBenchFinished(Vec<DnsBenchResult>),
    HealthCheckFinished {
        verdict: HealthVerdict,
        outages: Vec<OutageRecord>,
    },
    ConnectionsUpdated(Vec<SocketEntry>),
    LanDevicesUpdated(Vec<LanDevice>),
    NearbyWifiUpdated {
        networks: Vec<NearbyWifi>,
        note: Option<String>,
    },
    SavedWifiProfilesUpdated {
        profiles: Vec<SavedWifiProfileView>,
        error: Option<String>,
    },
    WifiPasswordRevealed {
        interface_guid: String,
        profile_name: String,
        secret: Option<SecretString>,
        error: Option<String>,
    },
    CustomAssetsLoaded {
        shapes: Vec<CustomWidgetShape>,
        themes: Vec<CustomAppTheme>,
        errors: Vec<String>,
    },
    UpdateCheckFinished(Result<UpdateInfo, String>),
    SysMetricsUpdated {
        cpu_percent: f32,
        ram_percent: f32,
    },
    ProcessesUpdated {
        rows: Vec<ProcessRow>,
        total_mem: u64,
        used_mem: u64,
    },
    SpeedTestProgress(SpeedTestProgress),
    SpeedTestFinished(Result<SpeedTestResult, String>),
    LogsUpdated(Vec<LogEntryView>),
    UsageCleared,
    TestHistoryCleared,
    CrashReportsCleared,
    HardwareUpdated(HardwareMetrics),
    LocationAccessResult {
        allowed: bool,
        error: Option<String>,
    },
    MarketCatalogUpdated {
        entries: Vec<CommunityMarketEntry>,
        status: Option<String>,
    },
    UpdateDownloadProgress(u8),
    UpdateDownloaded {
        version: String,
        file_path: PathBuf,
        file_name: String,
    },
    UpdateInstallFinished {
        message: String,
        is_error: bool,
    },
    SpeedTestSourcesRanked(Vec<(String, Option<f64>)>),
    ActivityLogsExported(PathBuf),
    CustomIconPicked {
        target: IconTarget,
        content: String,
        is_svg: bool,
        summary: String,
    },
    MarketAssetApplied {
        is_theme: bool,
        asset_id: String,
        name: String,
    },
    GeoIpLoaded {
        count: usize,
        path: String,
    },
    BlocklistLoaded {
        count: usize,
        path: String,
    },
    ConnectionLookupUpdated {
        geoip: std::collections::HashMap<String, String>,
        flagged: std::collections::HashMap<String, String>,
    },
    ContinuousTraceUpdated(speed_network_watch_core::v07::ContinuousTrace),
    ContinuousTraceStopped,
    ConnectionHistoryCount(usize),
    AlertFired(String),
    Banner {
        text: String,
        is_error: bool,
    },
}

/// Trusted release asset selected for the in-app auto-updater.
#[derive(Debug, Clone)]
struct UpdateAsset {
    version: String,
    name: String,
    url: String,
}

/// Shared runtime state accessible from UI command callbacks and worker threads.
pub struct AppRuntime {
    pub config_dir: PathBuf,
    pub events_rx: Receiver<RuntimeEvent>,
    events_tx: Sender<RuntimeEvent>,
    settings: Arc<Mutex<AppSettings>>,
    test_history: Arc<Mutex<TestHistory>>,
    outage_log: Arc<Mutex<OutageLog>>,
    conn_history: Arc<Mutex<speed_network_watch_core::v06::ConnectionHistory>>,
    geoip_table: Arc<Mutex<speed_network_watch_core::v06::GeoIpTable>>,
    blocklist: Arc<Mutex<speed_network_watch_core::v07::IpBlocklist>>,
    continuous_trace: Arc<Mutex<speed_network_watch_core::v07::ContinuousTrace>>,
    cont_trace_stop: Arc<AtomicBool>,
    latest_ping: Arc<Mutex<(Option<f64>, Option<f64>)>>,
    known_lan_macs: Arc<Mutex<std::collections::HashSet<String>>>,
    active_cancel: Arc<Mutex<Option<CancellationToken>>>,
    watching_processes: Arc<AtomicBool>,
    main_visible: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    clear_usage_seq: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
    speedtest_base_url: Option<String>,
    last_autostart: Arc<Mutex<bool>>,
    save_lock: Arc<Mutex<()>>,
    update_asset: Arc<Mutex<Option<UpdateAsset>>>,
    market_entries: Arc<Mutex<Vec<CommunityMarketEntry>>>,
}

pub struct UsageSnapshot {
    pub days: Vec<(String, u64, u64)>,
    pub hourly: Vec<(String, u64, u64)>,
    pub per_adapter: Vec<(String, u64, u64)>,
    pub total_down: u64,
    pub total_up: u64,
}

impl AppRuntime {
    pub fn start(config_dir: PathBuf, initial_settings: AppSettings) -> Self {
        let overrides = ConfigOverrides::from_process_env();
        let (events_tx, events_rx) = bounded::<RuntimeEvent>(256);
        let settings = Arc::new(Mutex::new(initial_settings.clone()));
        let history_path = config_dir.join(TEST_HISTORY_FILE);
        let test_history = Arc::new(Mutex::new(TestHistory::load_from_file(&history_path)));
        let outage_log = Arc::new(Mutex::new(OutageLog::load_from_file(
            &config_dir.join(OUTAGES_FILE),
        )));
        let conn_history_path = config_dir.join("history").join("connection-history.json");
        let initial_conn_history: speed_network_watch_core::v06::ConnectionHistory =
            speed_network_watch_services::atomic_io::load_json_with_backup(&conn_history_path)
                .unwrap_or_default();
        let conn_history = Arc::new(Mutex::new(initial_conn_history));
        let geoip_table = Arc::new(Mutex::new(
            initial_settings
                .geoip_path
                .as_deref()
                .and_then(|p| fs::read_to_string(p).ok())
                .map(|t| speed_network_watch_core::v06::GeoIpTable::from_csv(&t))
                .unwrap_or_default(),
        ));
        let blocklist = Arc::new(Mutex::new(
            initial_settings
                .blocklist_path
                .as_deref()
                .and_then(|p| fs::read_to_string(p).ok())
                .map(|t| speed_network_watch_core::v07::IpBlocklist::from_csv(&t))
                .unwrap_or_default(),
        ));
        let continuous_trace = Arc::new(Mutex::new(
            speed_network_watch_core::v07::ContinuousTrace::default(),
        ));
        let cont_trace_stop = Arc::new(AtomicBool::new(true));
        let latest_hw = Arc::new(Mutex::new((None, None)));
        let latest_ping = Arc::new(Mutex::new((None, None)));
        let known_lan_macs = Arc::new(Mutex::new(std::collections::HashSet::new()));
        let active_cancel = Arc::new(Mutex::new(None));
        let watching_processes = Arc::new(AtomicBool::new(false));
        let main_visible = Arc::new(AtomicBool::new(true));
        let paused = Arc::new(AtomicBool::new(false));
        let clear_usage_seq = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let last_autostart = Arc::new(Mutex::new(initial_settings.launch_on_startup));
        let save_lock = Arc::new(Mutex::new(()));

        let workers = vec![
            spawn_sampler(
                config_dir.clone(),
                Arc::clone(&settings),
                Arc::clone(&paused),
                Arc::clone(&clear_usage_seq),
                Arc::clone(&latest_hw),
                Arc::clone(&latest_ping),
                events_tx.clone(),
                Arc::clone(&stop),
            ),
            spawn_process_worker(
                Arc::clone(&watching_processes),
                Arc::clone(&main_visible),
                Arc::clone(&settings),
                events_tx.clone(),
                Arc::clone(&stop),
            ),
            spawn_hardware_worker(events_tx.clone(), Arc::clone(&latest_hw), Arc::clone(&stop)),
        ];
        let update_asset = Arc::new(Mutex::new(None));
        let market_entries = Arc::new(Mutex::new(
            speed_network_watch_core::community_market::bundled_community_catalog().entries,
        ));
        if initial_settings.auto_check_updates {
            spawn_automatic_update_check(
                events_tx.clone(),
                Arc::clone(&update_asset),
                Arc::clone(&stop),
            );
        }

        Self {
            config_dir,
            events_rx,
            events_tx,
            settings,
            test_history,
            outage_log,
            conn_history,
            geoip_table,
            blocklist,
            continuous_trace,
            cont_trace_stop,
            latest_ping,
            known_lan_macs,
            active_cancel,
            watching_processes,
            main_visible,
            paused,
            clear_usage_seq,
            stop,
            workers,
            speedtest_base_url: overrides.speedtest_base_url,
            last_autostart,
            save_lock,
            update_asset,
            market_entries,
        }
    }

    pub fn set_main_visible(&self, visible: bool) {
        self.main_visible.store(visible, Ordering::Release);
    }

    pub fn load_initial_custom_assets(
        &self,
    ) -> (Vec<CustomWidgetShape>, Vec<CustomAppTheme>, Vec<String>) {
        load_custom_assets(&self.config_dir)
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
        tracing::info!(paused, "monitoring state changed");
    }

    pub fn initial_test_history(&self) -> Vec<SpeedTestResult> {
        self.test_history.lock().entries.clone()
    }

    pub fn initial_outages(&self) -> Vec<OutageRecord> {
        self.outage_log.lock().entries.clone()
    }

    pub fn initial_usage_data(&self) -> UsageSnapshot {
        let tracker = UsageTracker::load_from_file(&self.config_dir.join(USAGE_FILE));
        let days = tracker
            .history
            .days
            .iter()
            .map(|d| (d.date.clone(), d.download_bytes, d.upload_bytes))
            .collect();
        let hourly = tracker
            .history
            .hourly
            .iter()
            .map(|d| (d.date.clone(), d.download_bytes, d.upload_bytes))
            .collect();
        let per_adapter = tracker
            .history
            .per_adapter
            .iter()
            .map(|(k, (d, u))| (k.clone(), *d, *u))
            .collect();
        UsageSnapshot {
            days,
            hourly,
            per_adapter,
            total_down: tracker.total_download_bytes(),
            total_up: tracker.total_upload_bytes(),
        }
    }

    pub fn handle_command(&self, cmd: UiCommand) {
        match cmd {
            UiCommand::SaveSettings(new_settings) => {
                let mut clean = *new_settings;
                clean.validate();
                let autostart_changed = {
                    let mut last = self.last_autostart.lock();
                    let changed = *last != clean.launch_on_startup;
                    *last = clean.launch_on_startup;
                    changed
                };
                *self.settings.lock() = clean.clone();
                let dir = self.config_dir.clone();
                let tx = self.events_tx.clone();
                let save_lock = Arc::clone(&self.save_lock);
                thread::spawn(move || {
                    let _guard = save_lock.lock();
                    if let Err(err) = settings_store::save_to_dir(&dir, &clean) {
                        tracing::error!(error = %err, "failed to save settings");
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Pengaturan gagal disimpan: {err}"),
                            is_error: true,
                        });
                    } else {
                        tracing::info!(
                            layout = ?clean.widget.layout,
                            refresh_ms = clean.widget.refresh_interval_ms,
                            mode = ?clean.monitoring.mode,
                            "settings saved"
                        );
                    }
                    if autostart_changed {
                        if let Err(err) = apply_autostart(clean.launch_on_startup) {
                            tracing::warn!(error = %err, "failed to update autostart registry key");
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("Gagal memperbarui mulai otomatis: {err}"),
                                is_error: true,
                            });
                        }
                    }
                });
            }
            UiCommand::RefreshNetworkInfo => {
                let tx = self.events_tx.clone();
                tracing::info!("refreshing connection info and Wi-Fi status");
                thread::spawn(move || {
                    let evt = collect_network_and_wifi();
                    let _ = tx.try_send(evt);
                });
            }
            UiCommand::RefreshLogs => {
                let logs_dir =
                    speed_network_watch_services::config::resolve_logs_dir(&self.config_dir);
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let tail = crate::logging::latest_log_tail(&logs_dir, 400, 98_304);
                    let entries: Vec<LogEntryView> = tail
                        .lines()
                        .rev()
                        .map(|line| {
                            let lower = line.to_ascii_lowercase();
                            let level = if line.contains(" ERROR ") || line.contains("ERROR ") {
                                LogFilter::Error
                            } else if line.contains(" WARN ") || line.contains("WARN ") {
                                LogFilter::Warn
                            } else if lower.contains(" ok ")
                                || lower.contains("success")
                                || lower.contains("berhasil")
                                || lower.contains("tersimpan")
                                || lower.contains("saved")
                            {
                                LogFilter::Ok
                            } else {
                                LogFilter::Info
                            };
                            LogEntryView {
                                level,
                                line: line.to_owned(),
                            }
                        })
                        .collect();
                    let _ = tx.try_send(RuntimeEvent::LogsUpdated(entries));
                });
            }
            UiCommand::RefreshConnections => {
                let tx = self.events_tx.clone();
                let history_path = self
                    .config_dir
                    .join("history")
                    .join("connection-history.json");
                let conn_hist = Arc::clone(&self.conn_history);
                let geo_tbl = Arc::clone(&self.geoip_table);
                let bl_tbl = Arc::clone(&self.blocklist);
                thread::spawn(move || {
                    let mut rows =
                        speed_network_watch_platform::active_connections().unwrap_or_default();
                    let mut mon = ProcessMonitor::new();
                    let names = mon.pid_name_map();
                    for r in &mut rows {
                        r.process_name = names
                            .get(&r.pid)
                            .cloned()
                            .unwrap_or_else(|| format!("PID {}", r.pid));
                    }
                    rows.sort_by(|a, b| {
                        a.process_name
                            .cmp(&b.process_name)
                            .then_with(|| a.local_port.cmp(&b.local_port))
                    });
                    rows.truncate(250);
                    let remotes: Vec<String> = rows
                        .iter()
                        .filter_map(|r| {
                            if r.remote_addr.is_empty() {
                                None
                            } else {
                                Some(format!("{}:{}", r.remote_addr, r.remote_port))
                            }
                        })
                        .collect();
                    let ts_secs = jiff::Timestamp::now().as_second().max(0) as u64;
                    let count = {
                        let mut h = conn_hist.lock();
                        h.record(ts_secs, rows.len(), remotes);
                        let _ =
                            speed_network_watch_services::atomic_io::atomic_write_json_with_backup(
                                &history_path,
                                &*h,
                            );
                        h.len()
                    };
                    let mut geoip_map = std::collections::HashMap::new();
                    let mut flagged_map = std::collections::HashMap::new();
                    {
                        let g = geo_tbl.lock();
                        let b = bl_tbl.lock();
                        for r in &rows {
                            if !r.remote_addr.is_empty() {
                                if let Some(cc) = g.lookup_str(&r.remote_addr) {
                                    geoip_map.insert(r.remote_addr.clone(), cc);
                                }
                                if let Some(lbl) = b.lookup(&r.remote_addr) {
                                    flagged_map.insert(r.remote_addr.clone(), lbl.to_owned());
                                }
                            }
                        }
                    }
                    let _ = tx.try_send(RuntimeEvent::ConnectionLookupUpdated {
                        geoip: geoip_map,
                        flagged: flagged_map,
                    });
                    let _ = tx.try_send(RuntimeEvent::ConnectionHistoryCount(count));
                    let _ = tx.try_send(RuntimeEvent::ConnectionsUpdated(rows));
                });
            }
            UiCommand::RunTraceroute(target) => {
                let tx = self.events_tx.clone();
                tracing::info!("running traceroute");
                thread::spawn(move || {
                    let res = speed_network_watch_platform::traceroute_host(&target, 20, 1_000)
                        .map_err(|e| e.to_string());
                    let _ = tx.try_send(RuntimeEvent::TracerouteFinished(res));
                });
            }
            UiCommand::RunDnsBenchmark => {
                let tx = self.events_tx.clone();
                tracing::info!("running DNS benchmark");
                thread::spawn(move || {
                    let mut servers = vec![
                        ("Cloudflare".to_owned(), "1.1.1.1".to_owned()),
                        ("Google".to_owned(), "8.8.8.8".to_owned()),
                        ("Quad9".to_owned(), "9.9.9.9".to_owned()),
                    ];
                    if let Ok(info) = speed_network_watch_platform::network_info() {
                        for dns in info.dns_servers.into_iter().take(2) {
                            if dns.parse::<std::net::Ipv4Addr>().is_ok()
                                && !servers.iter().any(|(_, ip)| ip == &dns)
                            {
                                servers.push(("DNS Lokal/ISP".to_owned(), dns));
                            }
                        }
                    }
                    let out =
                        speed_network_watch_platform::dns_benchmark(&servers, "example.com", 1_500);
                    let _ = tx.try_send(RuntimeEvent::DnsBenchFinished(out));
                });
            }
            UiCommand::RunHealthCheck => {
                let tx = self.events_tx.clone();
                let outages = Arc::clone(&self.outage_log);
                let out_path = self.config_dir.join(OUTAGES_FILE);
                tracing::info!("running router vs ISP health check");
                thread::spawn(move || {
                    let gw = speed_network_watch_platform::network_info()
                        .ok()
                        .and_then(|n| n.default_gateway);
                    let r_res = gw.as_deref().map(execute_ping);
                    let i_res = execute_ping("1.1.1.1");
                    let verdict = evaluate_router_vs_isp(
                        gw,
                        r_res.as_ref().and_then(|r| r.avg_ms),
                        r_res.as_ref().map(|r| r.loss_percent),
                        i_res.target.clone(),
                        i_res.avg_ms,
                        Some(i_res.loss_percent),
                    );
                    let list = {
                        let mut guard = outages.lock();
                        if verdict.status != HealthStatus::Healthy {
                            guard.push(OutageRecord {
                                started_at: jiff::Timestamp::now().to_string(),
                                target: i_res.target.clone(),
                                note: verdict
                                    .summary(speed_network_watch_core::settings::Language::Id),
                            });
                            let _ = guard.save_to_file(&out_path);
                        }
                        guard.entries.clone()
                    };
                    let _ = tx.try_send(RuntimeEvent::HealthCheckFinished {
                        verdict,
                        outages: list,
                    });
                });
            }
            UiCommand::ScanLanDevices => {
                let tx = self.events_tx.clone();
                let known = Arc::clone(&self.known_lan_macs);
                thread::spawn(move || {
                    let mut list =
                        speed_network_watch_platform::scan_lan_devices().unwrap_or_default();
                    let mut guard = known.lock();
                    mark_new_devices(&mut list, &guard);
                    for d in &list {
                        guard.insert(d.mac.to_ascii_uppercase());
                    }
                    let _ = tx.try_send(RuntimeEvent::LanDevicesUpdated(list));
                });
            }
            UiCommand::ScanNearbyWifi => {
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let (networks, note) = scan_nearby_wifi_detailed();
                    let _ = tx.try_send(RuntimeEvent::NearbyWifiUpdated { networks, note });
                });
            }
            UiCommand::RefreshSavedWifiProfiles => {
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let (profiles, error) = list_saved_wifi_profile_views();
                    let _ = tx.try_send(RuntimeEvent::SavedWifiProfilesUpdated { profiles, error });
                });
            }
            UiCommand::RevealWifiPassword {
                interface_guid,
                profile_name,
            } => {
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let (secret, error) =
                        reveal_saved_wifi_password(&interface_guid, &profile_name);
                    let _ = tx.try_send(RuntimeEvent::WifiPasswordRevealed {
                        interface_guid,
                        profile_name,
                        secret,
                        error,
                    });
                });
            }
            UiCommand::ReloadCustomAssets => {
                let dir = self.config_dir.clone();
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let (shapes, themes, errors) = load_custom_assets(&dir);
                    let _ = tx.try_send(RuntimeEvent::CustomAssetsLoaded {
                        shapes,
                        themes,
                        errors,
                    });
                });
            }
            UiCommand::OpenShapesFolder => {
                let dir =
                    speed_network_watch_services::config::resolve_shapes_dir(&self.config_dir);
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let _ = fs::create_dir_all(&dir);
                    if let Err(err) = crate::win32::open_folder(&dir) {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Cannot open shapes folder: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::OpenThemesFolder => {
                let dir =
                    speed_network_watch_services::config::resolve_themes_dir(&self.config_dir);
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let _ = fs::create_dir_all(&dir);
                    if let Err(err) = crate::win32::open_folder(&dir) {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Cannot open themes folder: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::OpenCommunityUrl(url) => {
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    if let Err(err) = crate::win32::open_community_url(&url) {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Cannot open community link: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::CheckForUpdates => {
                let tx = self.events_tx.clone();
                let asset_slot = Arc::clone(&self.update_asset);
                tracing::info!("checking GitHub releases for updates (manual user request)");
                thread::spawn(move || {
                    match check_for_updates_blocking(env!("CARGO_PKG_VERSION")) {
                        Ok((info, asset)) => {
                            if let Some(a) = asset {
                                *asset_slot.lock() = Some(a);
                            }
                            let _ = tx.try_send(RuntimeEvent::UpdateCheckFinished(Ok(info)));
                        }
                        Err(err) => {
                            let _ = tx.try_send(RuntimeEvent::UpdateCheckFinished(Err(err)));
                        }
                    }
                });
            }
            UiCommand::ExportUsageCsv => {
                let dir = self.config_dir.clone();
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let res = (|| -> Result<PathBuf, std::io::Error> {
                        let exports = dir.join("exports");
                        fs::create_dir_all(&exports)?;
                        let tracker = UsageTracker::load_from_file(&dir.join(USAGE_FILE));
                        let days: Vec<_> = tracker
                            .history
                            .days
                            .iter()
                            .map(|d| (d.date.clone(), d.download_bytes, d.upload_bytes))
                            .collect();
                        let hourly: Vec<_> = tracker
                            .history
                            .hourly
                            .iter()
                            .map(|d| (d.date.clone(), d.download_bytes, d.upload_bytes))
                            .collect();
                        let per_adapter: Vec<_> = tracker
                            .history
                            .per_adapter
                            .iter()
                            .map(|(k, (d, u))| (k.clone(), *d, *u))
                            .collect();
                        let stamp = jiff::Timestamp::now().as_second();
                        let path = exports.join(format!("usage-{stamp}.csv"));
                        fs::write(&path, format_usage_csv(&days, &hourly, &per_adapter))?;
                        Ok(path)
                    })();
                    match res {
                        Ok(p) => {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("CSV pemakaian tersimpan: {}", p.display()),
                                is_error: false,
                            });
                        }
                        Err(err) => {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("Gagal ekspor CSV: {err}"),
                                is_error: true,
                            });
                        }
                    }
                });
            }
            UiCommand::ExportHistoryCsv => {
                let dir = self.config_dir.clone();
                let history = self.test_history.lock().entries.clone();
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let res = (|| -> Result<PathBuf, std::io::Error> {
                        let exports = dir.join("exports");
                        fs::create_dir_all(&exports)?;
                        let stamp = jiff::Timestamp::now().as_second();
                        let path = exports.join(format!("speedtest-{stamp}.csv"));
                        fs::write(&path, format_test_history_csv(&history))?;
                        Ok(path)
                    })();
                    match res {
                        Ok(p) => {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("CSV riwayat tes tersimpan: {}", p.display()),
                                is_error: false,
                            });
                        }
                        Err(err) => {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("Gagal ekspor CSV: {err}"),
                                is_error: true,
                            });
                        }
                    }
                });
            }
            UiCommand::SetWatchingProcesses(watching) => {
                self.watching_processes.store(watching, Ordering::Relaxed);
            }
            UiCommand::RunPing(target) => {
                let tx = self.events_tx.clone();
                let ping_slot = Arc::clone(&self.latest_ping);
                tracing::info!("running connection check");
                thread::spawn(move || {
                    let ping = execute_ping(&target);
                    *ping_slot.lock() = (ping.avg_ms, Some(ping.loss_percent));
                    tracing::info!(
                        received = ping.received,
                        sent = ping.sent,
                        avg_ms = ?ping.avg_ms,
                        "connection check finished"
                    );
                    let _ = tx.try_send(RuntimeEvent::PingFinished(ping));
                });
            }
            UiCommand::RunMultiPing(targets) => {
                let tx = self.events_tx.clone();
                // Allow up to 4 built-in targets (1.1.1.1, 8.8.8.8, 9.9.9.9, gateway) plus all custom targets.
                let clean = sanitize_ping_targets(&targets, MAX_CUSTOM_PING_TARGETS + 4);
                tracing::info!(count = clean.len(), "running multi-target connection check");
                thread::spawn(move || {
                    let results = execute_multi_ping(&clean);
                    let _ = tx.try_send(RuntimeEvent::MultiPingFinished(results));
                });
            }
            UiCommand::StartSpeedTest => {
                self.start_speed_test();
            }
            UiCommand::CancelSpeedTest => {
                if let Some(tok) = self.active_cancel.lock().as_ref() {
                    tok.cancel();
                }
            }
            UiCommand::ClearTestHistory => {
                let path = self.config_dir.join(TEST_HISTORY_FILE);
                let history = Arc::clone(&self.test_history);
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let mut h = history.lock();
                    h.clear();
                    let _ = h.save_to_file(&path);
                    let _ = tx.try_send(RuntimeEvent::TestHistoryCleared);
                });
            }
            UiCommand::ClearUsageHistory => {
                self.clear_usage_seq.fetch_add(1, Ordering::Release);
                let path = self.config_dir.join(USAGE_FILE);
                let _ = fs::remove_file(&path);
                let _ = self.events_tx.try_send(RuntimeEvent::UsageCleared);
            }
            UiCommand::ExportReport => {
                let dir = self.config_dir.clone();
                let history = self.test_history.lock().entries.clone();
                let tx = self.events_tx.clone();
                thread::spawn(move || match write_export_report(&dir, &history) {
                    Ok(path) => {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Exported report: {}", path.display()),
                            is_error: false,
                        });
                    }
                    Err(err) => {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Export failed: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::OpenConfigFolder => {
                let dir = self.config_dir.clone();
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let _ = fs::create_dir_all(&dir);
                    if let Err(err) = crate::win32::open_folder(&dir) {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Cannot open folder: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::OpenLogsFolder => {
                let dir = speed_network_watch_services::config::resolve_logs_dir(&self.config_dir);
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let _ = fs::create_dir_all(&dir);
                    if let Err(err) = crate::win32::open_folder(&dir) {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Cannot open logs folder: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::OpenCrashesFolder => {
                let dir =
                    speed_network_watch_services::config::resolve_crashes_dir(&self.config_dir);
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let _ = fs::create_dir_all(&dir);
                    if let Err(err) = crate::win32::open_folder(&dir) {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Cannot open crashes folder: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::ReportCrashToGitHub => {
                let url = crate::crash::latest_crash_report(&self.config_dir)
                    .map(|info| crate::crash::build_github_crash_issue_url(&info))
                    .unwrap_or_else(|| {
                        format!(
                            "{}?template=bug_report.yml",
                            crate::crash::GITHUB_ISSUE_NEW_URL
                        )
                    });
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    if let Err(err) = crate::win32::open_github_url(&url) {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Cannot open browser: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::ClearCrashReports => {
                match crate::crash::clear_crash_reports(&self.config_dir) {
                    Ok(_) => {
                        let _ = self.events_tx.try_send(RuntimeEvent::CrashReportsCleared);
                    }
                    Err(err) => {
                        let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                            text: format!("Cannot clear crash reports: {err}"),
                            is_error: true,
                        });
                    }
                }
            }
            UiCommand::OpenRepoUrl => {
                let url = format!("{}/", crate::crash::GITHUB_REPO_URL);
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    if let Err(err) = crate::win32::open_github_url(&url) {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Cannot open repository: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::RequestLocationAccess => {
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let result = speed_network_watch_platform::request_location_access();
                    let (allowed, error) = match result {
                        Ok(ok) => (ok, None),
                        Err(err) => (false, Some(err.to_string())),
                    };
                    tracing::info!(allowed, "Windows Location permission result");
                    let _ = tx.try_send(RuntimeEvent::LocationAccessResult { allowed, error });
                });
            }
            UiCommand::OpenLocationSettings => {
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    if let Err(err) = speed_network_watch_platform::open_location_settings() {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Gagal membuka pengaturan lokasi: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::SelectSpeedTestSource(id) => {
                let mut cfg = self.settings.lock().clone();
                cfg.speedtest_source_id = id;
                self.save_current_settings(cfg);
            }
            UiCommand::SetCustomSpeedTestUrl(url) => {
                let mut cfg = self.settings.lock().clone();
                cfg.custom_speedtest_url = url.trim().to_owned();
                self.save_current_settings(cfg);
            }
            UiCommand::SetSpeedTestStreams(streams) => {
                let mut cfg = self.settings.lock().clone();
                cfg.speedtest_streams = streams.clamp(1, 8);
                self.save_current_settings(cfg);
            }
            UiCommand::RankSpeedTestSources => {
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    let ranked =
                        speed_network_watch_services::speedtest::rank_speedtest_sources(1_200)
                            .into_iter()
                            .map(|(src, lat)| (src.id, lat))
                            .collect();
                    let _ = tx.try_send(RuntimeEvent::SpeedTestSourcesRanked(ranked));
                });
            }
            UiCommand::DownloadUpdate => {
                self.start_download_update();
            }
            UiCommand::InstallDownloadedUpdate => {
                self.start_install_update();
            }
            UiCommand::OpenAuthorProfile => {
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    if let Err(err) =
                        crate::win32::open_community_url("https://github.com/primahagantha/")
                    {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Gagal membuka profil penulis: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::PickCustomIcon(target) => {
                let tx = self.events_tx.clone();
                thread::spawn(
                    move || match speed_network_watch_platform::pick_icon_file() {
                        Ok(None) => {}
                        Ok(Some(path)) => match load_validated_icon(&path) {
                            Ok((content, is_svg, summary)) => {
                                let _ = tx.try_send(RuntimeEvent::CustomIconPicked {
                                    target,
                                    content,
                                    is_svg,
                                    summary,
                                });
                            }
                            Err(err) => {
                                let _ = tx.try_send(RuntimeEvent::Banner {
                                    text: format!("Ikon ditolak: {err}"),
                                    is_error: true,
                                });
                            }
                        },
                        Err(err) => {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("Pemilih ikon gagal: {err}"),
                                is_error: true,
                            });
                        }
                    },
                );
            }
            UiCommand::OpenWebsiteUrl(url) => {
                const ALLOWED: [&str; 2] = [
                    "https://primahagantha.github.io/speed-network-watch/",
                    "https://github.com/primahagantha/speed-network-watch/",
                ];
                if ALLOWED.iter().any(|p| url.starts_with(p))
                    && !url.chars().any(|c| c.is_whitespace() || c.is_control())
                {
                    let tx = self.events_tx.clone();
                    thread::spawn(move || {
                        if let Err(err) = crate::win32::open_community_url(&url) {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("Gagal membuka situs: {err}"),
                                is_error: true,
                            });
                        }
                    });
                }
            }
            UiCommand::ToggleAutoUpdate(enabled) => {
                let mut cfg = self.settings.lock().clone();
                cfg.auto_check_updates = enabled;
                self.save_current_settings(cfg);
                if enabled {
                    spawn_automatic_update_check(
                        self.events_tx.clone(),
                        Arc::clone(&self.update_asset),
                        Arc::clone(&self.stop),
                    );
                }
            }
            UiCommand::RefreshMarketCatalog => {
                self.refresh_market_catalog();
            }
            UiCommand::ApplyMarketTheme(id) => {
                self.apply_market_asset(&id, true);
            }
            UiCommand::ApplyMarketShape(id) => {
                self.apply_market_asset(&id, false);
            }
            UiCommand::SaveCustomShape(shape) => {
                self.save_asset_shape(*shape);
            }
            UiCommand::SaveCustomTheme(theme) => {
                self.save_asset_theme(*theme);
            }
            UiCommand::DeleteCustomShape(id) => {
                self.delete_asset(
                    &speed_network_watch_services::config::resolve_shapes_dir(&self.config_dir),
                    &id,
                );
            }
            UiCommand::DeleteCustomTheme(id) => {
                self.delete_asset(
                    &speed_network_watch_services::config::resolve_themes_dir(&self.config_dir),
                    &id,
                );
            }
            UiCommand::ImportCustomAssetText(text) => {
                self.import_custom_asset_text(&text);
            }
            UiCommand::CloneCurrentSkinToCustom => {
                self.clone_current_skin_to_custom();
            }
            UiCommand::ExportActivityLogs => {
                self.export_activity_logs();
            }
            UiCommand::ClearActivityView => {}
            UiCommand::NudgeShapeElement { .. }
            | UiCommand::ResizeShapeElement { .. }
            | UiCommand::AddShapeElement(_)
            | UiCommand::RemoveShapeElement(_)
            | UiCommand::SetShapeBodyShape(_)
            | UiCommand::SetShapeDimensions { .. }
            | UiCommand::SetShapeTypography { .. }
            | UiCommand::SetEditorSelectedElement(_) => {}
            // Window lifecycle and tray-menu commands are handled directly by the GPUI shell in `main.rs`.
            UiCommand::ShowMainWindow
            | UiCommand::OpenMainPage(_)
            | UiCommand::CloseMainWindowToTray
            | UiCommand::ToggleWidgetWindow
            | UiCommand::CloseWidgetWindow
            | UiCommand::BeginWidgetDrag
            | UiCommand::PersistWidgetPos
            | UiCommand::BeginWidgetResize
            | UiCommand::OpenWidgetContextMenu
            | UiCommand::ResizeWidgetForLayout(_)
            | UiCommand::SetWidgetScale(_)
            | UiCommand::SetWidgetColorPreset(_)
            | UiCommand::SetAppTheme(_)
            | UiCommand::SetAppSkin(_)
            | UiCommand::SelectCustomTheme(_)
            | UiCommand::SelectCustomShape(_)
            | UiCommand::MoveWidgetTo(_)
            | UiCommand::SnapWidgetToTaskbar
            | UiCommand::ToggleAllowTaskbarOverlap(_)
            | UiCommand::ApplyAlwaysOnTop(_)
            | UiCommand::TogglePauseMonitoring
            | UiCommand::SetRefreshIntervalMs(_)
            | UiCommand::SetAdapterMode(_)
            | UiCommand::SetWidgetLayout(_)
            | UiCommand::ToggleAlwaysOnTop
            | UiCommand::ToggleLockPosition
            | UiCommand::ResetWidgetDefaults
            | UiCommand::HideWifiPassword { .. }
            | UiCommand::CopyLocalIp
            | UiCommand::ClearCustomIcon(_)
            | UiCommand::ApplyThemeIconPack(_)
            | UiCommand::ApplyProfile(_)
            | UiCommand::QuitApplication => {}
            UiCommand::OpenNetworkSettings(kind) => {
                let target = match kind.as_str() {
                    "ncpa" => "ncpa.cpl",
                    "wifi" => "ms-settings:network-wifi",
                    "ethernet" => "ms-settings:network-ethernet",
                    _ => "ms-settings:network-status",
                };
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    if let Err(err) = speed_network_watch_platform::open_folder_or_url(target) {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: format!("Gagal membuka pengaturan jaringan: {err}"),
                            is_error: true,
                        });
                    }
                });
            }
            UiCommand::PickGeoIpFile => {
                let tx = self.events_tx.clone();
                let cfg_slot = Arc::clone(&self.settings);
                let geo_slot = Arc::clone(&self.geoip_table);
                let config_dir = self.config_dir.clone();
                thread::spawn(
                    move || match speed_network_watch_platform::pick_geoip_file() {
                        Ok(None) => {}
                        Ok(Some(path)) => match fs::read_to_string(&path) {
                            Ok(text) => {
                                let table =
                                    speed_network_watch_core::v06::GeoIpTable::from_csv(&text);
                                let count = table.len();
                                *geo_slot.lock() = table;
                                let path_str = path.display().to_string();
                                let mut cfg = cfg_slot.lock().clone();
                                cfg.geoip_path = Some(path_str.clone());
                                let _ = settings_store::save_to_dir(&config_dir, &cfg);
                                *cfg_slot.lock() = cfg;
                                let _ = tx.try_send(RuntimeEvent::GeoIpLoaded {
                                    count,
                                    path: path_str,
                                });
                            }
                            Err(err) => {
                                let _ = tx.try_send(RuntimeEvent::Banner {
                                    text: format!("Gagal membaca file GeoIP: {err}"),
                                    is_error: true,
                                });
                            }
                        },
                        Err(err) => {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("Pemilih file GeoIP gagal: {err}"),
                                is_error: true,
                            });
                        }
                    },
                );
            }
            UiCommand::PickBlocklistFile => {
                let tx = self.events_tx.clone();
                let cfg_slot = Arc::clone(&self.settings);
                let bl_slot = Arc::clone(&self.blocklist);
                let config_dir = self.config_dir.clone();
                thread::spawn(
                    move || match speed_network_watch_platform::pick_blocklist_file() {
                        Ok(None) => {}
                        Ok(Some(path)) => match fs::read_to_string(&path) {
                            Ok(text) => {
                                let table =
                                    speed_network_watch_core::v07::IpBlocklist::from_csv(&text);
                                let count = table.len();
                                *bl_slot.lock() = table;
                                let path_str = path.display().to_string();
                                let mut cfg = cfg_slot.lock().clone();
                                cfg.blocklist_path = Some(path_str.clone());
                                let _ = settings_store::save_to_dir(&config_dir, &cfg);
                                *cfg_slot.lock() = cfg;
                                let _ = tx.try_send(RuntimeEvent::BlocklistLoaded {
                                    count,
                                    path: path_str,
                                });
                            }
                            Err(err) => {
                                let _ = tx.try_send(RuntimeEvent::Banner {
                                    text: format!("Gagal membaca blocklist: {err}"),
                                    is_error: true,
                                });
                            }
                        },
                        Err(err) => {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("Pemilih blocklist gagal: {err}"),
                                is_error: true,
                            });
                        }
                    },
                );
            }
            UiCommand::SetAlertWebhookUrl(raw) => {
                let trimmed = raw.trim().to_owned();
                let mut cfg = self.settings.lock().clone();
                if trimmed.is_empty() {
                    cfg.alerts.webhook_url.clear();
                    cfg.alerts.webhook_enabled = false;
                    self.save_current_settings(cfg);
                    let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                        text: "URL webhook dihapus dan dinonaktifkan.".to_owned(),
                        is_error: false,
                    });
                } else {
                    match speed_network_watch_core::v06::validate_webhook_url(&trimmed) {
                        Ok(valid) => {
                            cfg.alerts.webhook_url = valid;
                            cfg.alerts.webhook_enabled = true;
                            self.save_current_settings(cfg);
                            let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                                text: "URL webhook tersimpan dan aktif.".to_owned(),
                                is_error: false,
                            });
                        }
                        Err(err) => {
                            let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                                text: format!("URL webhook ditolak: {err}"),
                                is_error: true,
                            });
                        }
                    }
                }
            }
            UiCommand::StartContinuousTrace {
                target,
                interval_secs,
            } => {
                self.cont_trace_stop.store(false, Ordering::Release);
                let loop_stop = Arc::clone(&self.cont_trace_stop);
                let app_stop = Arc::clone(&self.stop);
                let trace_slot = Arc::clone(&self.continuous_trace);
                let ping_slot = Arc::clone(&self.latest_ping);
                let tx = self.events_tx.clone();
                let secs = interval_secs.clamp(5, 60);
                trace_slot.lock().reset(target.clone());
                thread::spawn(move || {
                    while !loop_stop.load(Ordering::Acquire) && !app_stop.load(Ordering::Relaxed) {
                        if let Ok(hops) =
                            speed_network_watch_platform::traceroute_host(&target, 20, 800)
                        {
                            let round: Vec<(u8, Option<String>, Option<f64>)> = hops
                                .iter()
                                .map(|h| (h.ttl, h.ip.clone(), h.rtt_ms))
                                .collect();
                            if let Some(last) = hops.iter().rev().find(|h| h.rtt_ms.is_some()) {
                                let loss = hops.iter().filter(|h| h.rtt_ms.is_none()).count()
                                    as f64
                                    * 100.0
                                    / hops.len().max(1) as f64;
                                *ping_slot.lock() = (last.rtt_ms, Some(loss));
                            }
                            let snap = {
                                let mut tr = trace_slot.lock();
                                tr.push_round(&round);
                                tr.clone()
                            };
                            let _ = tx.try_send(RuntimeEvent::ContinuousTraceUpdated(snap));
                        }
                        let mut rem = secs * 1000;
                        while rem > 0
                            && !loop_stop.load(Ordering::Acquire)
                            && !app_stop.load(Ordering::Relaxed)
                        {
                            let s = rem.min(200);
                            thread::sleep(Duration::from_millis(s));
                            rem -= s;
                        }
                    }
                    let _ = tx.try_send(RuntimeEvent::ContinuousTraceStopped);
                });
            }
            UiCommand::StopContinuousTrace => {
                self.cont_trace_stop.store(true, Ordering::Release);
            }
            UiCommand::ExportTraceReport => {
                let dir = self.config_dir.join("reports");
                let snap = self.continuous_trace.lock().clone();
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    if snap.hops.is_empty() {
                        let _ = tx.try_send(RuntimeEvent::Banner {
                            text: "Belum ada data traceroute untuk diekspor.".to_owned(),
                            is_error: true,
                        });
                        return;
                    }
                    let _ = fs::create_dir_all(&dir);
                    let stamp = jiff::Timestamp::now().as_second();
                    let csv_path = dir.join(format!("isp-trace-{stamp}.csv"));
                    let md_path = dir.join(format!("isp-trace-{stamp}.md"));
                    let res = fs::write(&csv_path, snap.to_csv())
                        .and_then(|_| fs::write(&md_path, snap.to_markdown()));
                    match res {
                        Ok(()) => {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("Laporan ISP diekspor ke {}", dir.display()),
                                is_error: false,
                            });
                        }
                        Err(err) => {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("Ekspor laporan ISP gagal: {err}"),
                                is_error: true,
                            });
                        }
                    }
                });
            }
            UiCommand::TestAlertWebhook => {
                let url = self.settings.lock().alerts.webhook_url.clone();
                let tx = self.events_tx.clone();
                thread::spawn(move || {
                    match send_alert_webhook(&url, "test", "Speed Network Watch test alert") {
                        Ok(()) => {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: "Webhook uji coba berhasil dikirim.".to_owned(),
                                is_error: false,
                            });
                        }
                        Err(err) => {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!("Webhook gagal: {err}"),
                                is_error: true,
                            });
                        }
                    }
                });
            }
            UiCommand::ClearConnectionHistory => {
                let path = self
                    .config_dir
                    .join("history")
                    .join("connection-history.json");
                *self.conn_history.lock() =
                    speed_network_watch_core::v06::ConnectionHistory::default();
                let _ = fs::remove_file(&path);
                let _ = fs::remove_file(path.with_extension("json.bak"));
                let _ = self
                    .events_tx
                    .try_send(RuntimeEvent::ConnectionHistoryCount(0));
                let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                    text: "Riwayat koneksi 24 jam dihapus.".to_owned(),
                    is_error: false,
                });
            }
            UiCommand::SubmitCrashWizard(_) => {
                std::thread::spawn(|| {
                    let _ = crate::win32::open_github_url(
                        "https://github.com/primahagantha/speed-network-watch/issues/new",
                    );
                });
            }
            UiCommand::SetScheduledPing {
                enabled,
                target,
                interval_secs,
                alert_ms,
            } => {
                static GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
                let my_gen = GEN.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1;
                if !enabled {
                    return;
                }
                let tx = self.events_tx.clone();
                let secs = u64::from(interval_secs.clamp(15, 3600));
                let tgt = if target.trim().is_empty() {
                    "1.1.1.1".to_owned()
                } else {
                    target
                };
                std::thread::spawn(move || loop {
                    if GEN.load(std::sync::atomic::Ordering::Acquire) != my_gen {
                        break;
                    }
                    if let Ok(stats) = speed_network_watch_platform::ping_host(&tgt, 2, 1_500) {
                        let avg_ms = stats.avg_ms;
                        if avg_ms.is_some_and(|ms| ms > f64::from(alert_ms)) {
                            let _ = tx.try_send(RuntimeEvent::Banner {
                                text: format!(
                                    "Ping terjadwal {tgt} tinggi: {:.1} ms (> {alert_ms} ms).",
                                    avg_ms.unwrap_or(0.0)
                                ),
                                is_error: false,
                            });
                        }
                        let _ = tx.try_send(RuntimeEvent::PingFinished(
                            speed_network_watch_ui::state::PingView {
                                target: tgt.clone(),
                                sent: stats.sent,
                                received: stats.received,
                                loss_percent: stats.loss_percent,
                                min_ms: stats.min_ms,
                                avg_ms: stats.avg_ms,
                                max_ms: stats.max_ms,
                                jitter_ms: stats.jitter_ms,
                                samples_ms: stats.samples_ms,
                                error: None,
                            },
                        ));
                    }
                    for _ in 0..secs {
                        if GEN.load(std::sync::atomic::Ordering::Acquire) != my_gen {
                            return;
                        }
                        std::thread::sleep(std::time::Duration::from_secs(1));
                    }
                });
            }
            UiCommand::CycleWidgetLayout
            | UiCommand::CycleAppSkin
            | UiCommand::ClearWifiRoamingLog
            | UiCommand::ClearAppLogo => {}
        }
    }

    fn start_speed_test(&self) {
        let mut slot = self.active_cancel.lock();
        if slot.is_some() {
            return;
        }
        let token = CancellationToken::new();
        *slot = Some(token.clone());
        drop(slot);

        let base_url = self.speedtest_base_url.clone();
        let tx = self.events_tx.clone();
        let cancel_slot = Arc::clone(&self.active_cancel);
        let history = Arc::clone(&self.test_history);
        let history_path = self.config_dir.join(TEST_HISTORY_FILE);

        tracing::info!("speed test started");
        thread::spawn(move || {
            let tx_prog = tx.clone();
            let result = run_speed_test(SpeedTestConfig::default(), base_url, token, &move |p| {
                let _ = tx_prog.try_send(RuntimeEvent::SpeedTestProgress(p));
            });

            *cancel_slot.lock() = None;

            match result {
                Ok(r) => {
                    if !r.cancelled {
                        tracing::info!(
                            dl_mbps = format!("{:.2}", r.download_mbps()),
                            ul_mbps = format!("{:.2}", r.upload_mbps()),
                            ping_ms = ?r.ping_ms,
                            "speed test finished"
                        );
                        let mut h = history.lock();
                        h.push(r.clone());
                        let _ = h.save_to_file(&history_path);
                    } else {
                        tracing::info!("speed test cancelled by user");
                    }
                    let _ = tx.try_send(RuntimeEvent::SpeedTestFinished(Ok(r)));
                }
                Err(err) => {
                    tracing::error!(error = %err, "speed test failed");
                    let _ = tx.try_send(RuntimeEvent::SpeedTestFinished(Err(err.to_string())));
                }
            }
        });
    }

    /// Persists a settings snapshot off the GPUI thread with backup + serialization lock.
    pub fn save_current_settings(&self, mut clean: AppSettings) {
        clean.validate();
        *self.settings.lock() = clean.clone();
        let dir = self.config_dir.clone();
        let tx = self.events_tx.clone();
        let save_lock = Arc::clone(&self.save_lock);
        thread::spawn(move || {
            let _guard = save_lock.lock();
            if let Err(err) = settings_store::save_to_dir(&dir, &clean) {
                tracing::error!(error = %err, "failed to save settings");
                let _ = tx.try_send(RuntimeEvent::Banner {
                    text: format!("Pengaturan gagal disimpan: {err}"),
                    is_error: true,
                });
            }
        });
    }

    fn start_download_update(&self) {
        let asset = match self.update_asset.lock().clone() {
            Some(a) => a,
            None => {
                let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                    text: "Belum ada rilis yang terdeteksi. Klik Cek Pembaruan terlebih dahulu."
                        .to_owned(),
                    is_error: true,
                });
                return;
            }
        };
        let dir = self.config_dir.clone().join("updates");
        let tx = self.events_tx.clone();
        thread::spawn(move || {
            if let Err(err) = download_release_asset(&asset, &dir, &tx) {
                tracing::warn!(error = %err, "update download failed");
                let _ = tx.try_send(RuntimeEvent::Banner {
                    text: format!("Unduhan pembaruan gagal: {err}"),
                    is_error: true,
                });
            }
        });
    }

    fn start_install_update(&self) {
        let asset = self.update_asset.lock().clone();
        let dir = self.config_dir.clone().join("updates");
        let tx = self.events_tx.clone();
        thread::spawn(move || {
            let message = match install_downloaded_asset(&dir, asset.as_ref()) {
                Ok(msg) => msg,
                Err(err) => {
                    let _ = tx.try_send(RuntimeEvent::UpdateInstallFinished {
                        message: format!("Instalasi pembaruan gagal: {err}"),
                        is_error: true,
                    });
                    return;
                }
            };
            let _ = tx.try_send(RuntimeEvent::UpdateInstallFinished {
                message,
                is_error: false,
            });
        });
    }

    fn refresh_market_catalog(&self) {
        let tx = self.events_tx.clone();
        let store = Arc::clone(&self.market_entries);
        thread::spawn(move || match fetch_market_catalog_blocking() {
            Ok(catalog) => {
                *store.lock() = catalog.entries.clone();
                let status = format!(
                    "Katalog komunitas tersinkron ({} entri, diperbarui {}).",
                    catalog.entries.len(),
                    catalog.updated_at
                );
                let _ = tx.try_send(RuntimeEvent::MarketCatalogUpdated {
                    entries: catalog.entries,
                    status: Some(status),
                });
            }
            Err(err) => {
                tracing::warn!(error = %err, "market catalog sync failed");
                let _ = tx.try_send(RuntimeEvent::MarketCatalogUpdated {
                    entries: Vec::new(),
                    status: Some(format!("Sinkronisasi katalog gagal: {err}")),
                });
            }
        });
    }

    fn apply_market_asset(&self, id: &str, is_theme: bool) {
        let entry = self
            .market_entries
            .lock()
            .iter()
            .find(|e| e.id == id)
            .cloned();
        let Some(entry) = entry else {
            let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                text: format!("Entri katalog '{id}' tidak ditemukan."),
                is_error: true,
            });
            return;
        };
        let config_dir = self.config_dir.clone();
        let tx = self.events_tx.clone();
        let name = entry.name.clone();
        let current = self.settings.lock().clone();
        let settings_slot = Arc::clone(&self.settings);
        thread::spawn(move || {
            let res = if is_theme {
                entry.validated_theme().and_then(|mut theme| {
                    save_custom_theme(
                        &speed_network_watch_services::config::resolve_themes_dir(&config_dir),
                        &theme,
                    )
                    .map_err(|e| e.to_string())?;
                    theme.validate().map_err(|e| e.to_string())?;
                    Ok(theme.id)
                })
            } else {
                entry.validated_shape().and_then(|mut shape| {
                    save_custom_shape(
                        &speed_network_watch_services::config::resolve_shapes_dir(&config_dir),
                        &shape,
                    )
                    .map_err(|e| e.to_string())?;
                    shape.validate().map_err(|e| e.to_string())?;
                    Ok(shape.id)
                })
            };
            match res {
                Ok(asset_id) => {
                    let mut cfg = current;
                    if is_theme {
                        cfg.app_skin = speed_network_watch_core::settings::AppSkin::Custom;
                        cfg.custom_theme_id = Some(asset_id.clone());
                    } else {
                        cfg.widget.layout =
                            speed_network_watch_core::settings::WidgetLayout::Custom;
                        cfg.widget.custom_shape_id = Some(asset_id.clone());
                    }
                    let _ = settings_store::save_to_dir(&config_dir, &cfg);
                    *settings_slot.lock() = cfg;
                    let (shapes, themes, errors) = load_custom_assets(&config_dir);
                    let _ = tx.try_send(RuntimeEvent::CustomAssetsLoaded {
                        shapes,
                        themes,
                        errors,
                    });
                    let _ = tx.try_send(RuntimeEvent::MarketAssetApplied {
                        is_theme,
                        asset_id,
                        name: name.clone(),
                    });
                    let _ = tx.try_send(RuntimeEvent::Banner {
                        text: format!(
                            "'{name}' berhasil dipasang dari Market Komunitas dan langsung aktif."
                        ),
                        is_error: false,
                    });
                }
                Err(err) => {
                    let _ = tx.try_send(RuntimeEvent::Banner {
                        text: format!("Gagal memasang '{name}': {err}"),
                        is_error: true,
                    });
                }
            }
        });
    }

    fn save_asset_shape(&self, shape: CustomWidgetShape) {
        let dir = speed_network_watch_services::config::resolve_shapes_dir(&self.config_dir);
        let tx = self.events_tx.clone();
        let config_dir = self.config_dir.clone();
        thread::spawn(move || {
            let res = save_custom_shape(&dir, &shape)
                .map_err(|e| e.to_string())
                .and_then(|_| {
                    let mut cfg = settings_store::load_from_dir(&config_dir).settings;
                    cfg.widget.layout = speed_network_watch_core::settings::WidgetLayout::Custom;
                    cfg.widget.custom_shape_id = Some(shape.id.clone());
                    settings_store::save_to_dir(&config_dir, &cfg).map_err(|e| e.to_string())?;
                    Ok(())
                });
            emit_asset_saved(tx, config_dir, "bentuk", "shape", res);
        });
    }

    fn save_asset_theme(&self, theme: CustomAppTheme) {
        let dir = speed_network_watch_services::config::resolve_themes_dir(&self.config_dir);
        let tx = self.events_tx.clone();
        let config_dir = self.config_dir.clone();
        thread::spawn(move || {
            let res = save_custom_theme(&dir, &theme)
                .map_err(|e| e.to_string())
                .and_then(|_| {
                    let mut cfg = settings_store::load_from_dir(&config_dir).settings;
                    cfg.app_skin = speed_network_watch_core::settings::AppSkin::Custom;
                    cfg.custom_theme_id = Some(theme.id.clone());
                    settings_store::save_to_dir(&config_dir, &cfg).map_err(|e| e.to_string())?;
                    Ok(())
                });
            emit_asset_saved(tx, config_dir, "tema", "theme", res);
        });
    }

    fn delete_asset(&self, dir: &Path, id: &str) {
        let tx = self.events_tx.clone();
        let config_dir = self.config_dir.clone();
        let dir = dir.to_path_buf();
        let id = id.to_owned();
        thread::spawn(move || {
            let safe = speed_network_watch_core::custom_assets::is_valid_asset_id(&id);
            let res = if safe {
                fs::remove_file(dir.join(format!("{id}.json"))).map_err(|e| e.to_string())
            } else {
                Err("invalid asset id".to_owned())
            };
            emit_asset_saved(tx, config_dir, "aset", "asset", res);
        });
    }

    fn import_custom_asset_text(&self, text: &str) {
        let config_dir = self.config_dir.clone();
        let tx = self.events_tx.clone();
        let payload = text.to_owned();
        thread::spawn(move || {
            let trimmed = payload.trim().trim_start_matches('\u{feff}');
            // Try theme first (schema v2 with is_dark), then shape; both share `id`/`schema_version`.
            let looks_like_theme =
                trimmed.contains("\"background\"") && trimmed.contains("\"accent\"");
            let res: Result<(), String> = if looks_like_theme {
                (|| -> Result<(), String> {
                    let mut theme: CustomAppTheme = serde_json::from_str(trimmed)
                        .map_err(|e| format!("JSON tema tidak valid: {e}"))?;
                    theme
                        .validate()
                        .map_err(|e| format!("validasi tema gagal: {e}"))?;
                    save_custom_theme(
                        &speed_network_watch_services::config::resolve_themes_dir(&config_dir),
                        &theme,
                    )
                    .map_err(|e| e.to_string())?;
                    Ok(())
                })()
            } else {
                (|| -> Result<(), String> {
                    let mut shape: CustomWidgetShape = serde_json::from_str(trimmed)
                        .map_err(|e| format!("JSON bentuk tidak valid: {e}"))?;
                    shape
                        .validate()
                        .map_err(|e| format!("validasi bentuk gagal: {e}"))?;
                    save_custom_shape(
                        &speed_network_watch_services::config::resolve_shapes_dir(&config_dir),
                        &shape,
                    )
                    .map_err(|e| e.to_string())?;
                    Ok(())
                })()
            };
            emit_asset_saved(tx, config_dir, "aset", "asset", res);
        });
    }

    fn clone_current_skin_to_custom(&self) {
        let cfg = self.settings.lock().clone();
        let palette = speed_network_watch_ui::theme::palette_for_skin(cfg.app_skin, None);
        let to_hex = |v: u32| format!("#{v:06X}");
        let mut theme = CustomAppTheme {
            schema_version: 2,
            id: format!(
                "custom-{}",
                speed_network_watch_ui::theme::skin_label(cfg.app_skin)
                    .to_lowercase()
                    .replace([' ', '\''], "-")
            ),
            name: format!(
                "{} Custom",
                speed_network_watch_ui::theme::skin_label(cfg.app_skin)
            ),
            author: "primahagantha".to_owned(),
            is_dark: palette.is_dark,
            background: to_hex(palette.background),
            sidebar_bg: to_hex(palette.sidebar_bg),
            card_bg: to_hex(palette.card_bg),
            card_alt: to_hex(palette.card_alt),
            active_bg: to_hex(palette.active_bg),
            active_fg: to_hex(palette.active_fg),
            border: to_hex(palette.border),
            border_soft: to_hex(palette.border_soft),
            text: to_hex(palette.text),
            text_muted: to_hex(palette.text_muted),
            accent: to_hex(palette.accent),
            download: to_hex(palette.download),
            upload: to_hex(palette.upload),
            success: to_hex(palette.success),
            warning: to_hex(palette.warning),
            danger: to_hex(palette.danger),
            font_family: "Segoe UI".to_owned(),
            numeric_font_family: "Consolas".to_owned(),
            font_scale_percent: 100,
            card_radius: 8,
            ..CustomAppTheme::default()
        };
        let _ = theme.validate();
        self.save_asset_theme(theme);
    }

    fn export_activity_logs(&self) {
        let logs_dir = speed_network_watch_services::config::resolve_logs_dir(&self.config_dir);
        let exports = self.config_dir.clone().join("exports");
        let tx = self.events_tx.clone();
        thread::spawn(move || {
            let tail = crate::logging::latest_log_tail(&logs_dir, 500, 262_144);
            let stamp = jiff::Timestamp::now().strftime("%Y%m%d-%H%M%S").to_string();
            let path = exports.join(format!("activity-log-{stamp}.log"));
            let res = (|| -> std::io::Result<PathBuf> {
                fs::create_dir_all(&exports)?;
                fs::write(&path, tail.as_bytes())?;
                Ok(path)
            })();
            match res {
                Ok(p) => {
                    let _ = tx.try_send(RuntimeEvent::ActivityLogsExported(p));
                }
                Err(err) => {
                    let _ = tx.try_send(RuntimeEvent::Banner {
                        text: format!("Ekspor log aktivitas gagal: {err}"),
                        is_error: true,
                    });
                }
            }
        });
    }

    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(tok) = self.active_cancel.lock().as_ref() {
            tok.cancel();
        }
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

impl Drop for AppRuntime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn today_civil() -> CivilDate {
    let days = jiff::Timestamp::now().as_second().div_euclid(86_400);
    CivilDate::from_days(days)
}

fn spawn_sampler(
    config_dir: PathBuf,
    settings: Arc<Mutex<AppSettings>>,
    paused: Arc<AtomicBool>,
    clear_usage_seq: Arc<AtomicU64>,
    latest_hw: Arc<Mutex<(Option<f32>, Option<f32>)>>,
    latest_ping: Arc<Mutex<(Option<f64>, Option<f64>)>>,
    tx: Sender<RuntimeEvent>,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::Builder::new()
        .name("snw-sampler".to_owned())
        .spawn(move || {
            let source = speed_network_watch_platform::default_nic_source();

            let mut sampler = SamplerService::new(source, SystemClock);
            let usage_path = config_dir.join(USAGE_FILE);
            let mut tracker = UsageTracker::load_from_file(&usage_path);
            let mut seen_clear_seq = clear_usage_seq.load(Ordering::Acquire);
            let initial_day = today_civil();
            let initial_billing = settings.lock().data_plan.billing_day;
            let mut plan = DataPlanUsage::new(initial_day, initial_billing);
            let mut last_selected: Vec<String> = Vec::new();
            let mut last_persist = Instant::now();
            let mut prev_adapter_bytes: std::collections::HashMap<String, (u64, u64)> =
                std::collections::HashMap::new();
            let mut prev_sample_at: Option<Instant> = None;
            let mut alert_eval = speed_network_watch_core::v06::AlertEvaluator::default();

            while !stop.load(Ordering::Relaxed) {
                let current_seq = clear_usage_seq.load(Ordering::Acquire);
                if current_seq != seen_clear_seq {
                    tracker = UsageTracker::default();
                    plan = DataPlanUsage::new(today_civil(), settings.lock().data_plan.billing_day);
                    let _ = fs::remove_file(&usage_path);
                    seen_clear_seq = current_seq;
                }
                let current_settings = settings.lock().clone();
                let on_battery = current_on_battery();
                let base_interval_ms = current_settings
                    .widget
                    .refresh_interval_ms
                    .clamp(500, 5_000);
                let interval_ms = effective_refresh_ms(
                    base_interval_ms,
                    current_settings.battery_saver_auto,
                    on_battery,
                );

                if paused.load(Ordering::Acquire) {
                    thread::sleep(Duration::from_millis(120));
                    continue;
                }

                if let Ok(outcome) = sampler.tick(&current_settings) {
                    let today = today_civil();
                    plan.rollover_if_needed(today, current_settings.data_plan.billing_day);

                    if outcome.selection.selected_ids != last_selected {
                        tracker.reset_baseline();
                        last_selected.clone_from(&outcome.selection.selected_ids);
                    }

                    let (rx_sum, tx_sum) = selected_totals(&outcome);
                    let prev_day_total = tracker
                        .history
                        .days
                        .last()
                        .map(|d| d.total_bytes())
                        .unwrap_or(0);
                    if current_settings.monitoring.history_enabled {
                        let now_sec = jiff::Timestamp::now().as_second();
                        let hour_of_day = (now_sec.div_euclid(3_600)).rem_euclid(24);
                        let hour_key = format!("{}T{hour_of_day:02}", today.key());
                        let profile = outcome
                            .adapters
                            .iter()
                            .filter(|a| outcome.selection.selected_ids.contains(&a.id))
                            .map(|a| a.name.as_str())
                            .collect::<Vec<_>>()
                            .join(" + ");
                        tracker.observe_extended(
                            &today.key(),
                            &hour_key,
                            &profile,
                            rx_sum,
                            tx_sum,
                            current_settings.monitoring.history_retention_days,
                        );
                    }
                    let new_day_total = tracker
                        .history
                        .days
                        .last()
                        .map(|d| d.total_bytes())
                        .unwrap_or(0);
                    let delta = new_day_total.saturating_sub(prev_day_total);
                    let crossed = if current_settings.data_plan.smart_alerts {
                        plan.add_usage_and_check_alerts(
                            delta,
                            current_settings.data_plan.monthly_limit_bytes,
                            &current_settings.data_plan.thresholds_percent,
                        )
                    } else {
                        Vec::new()
                    };

                    if last_persist.elapsed() >= USAGE_PERSIST_INTERVAL {
                        if current_settings.monitoring.history_enabled {
                            let _ = tracker.save_to_file(&usage_path);
                        }
                        last_persist = Instant::now();
                    }

                    let now_inst = Instant::now();
                    let elapsed_secs = prev_sample_at
                        .map(|t| now_inst.duration_since(t).as_secs_f64())
                        .unwrap_or(0.0);
                    let mut adapter_rates: std::collections::HashMap<String, (u64, u64)> =
                        std::collections::HashMap::with_capacity(outcome.adapters.len());
                    for a in &outcome.adapters {
                        if let Some(&(prx, ptx)) = prev_adapter_bytes.get(&a.id) {
                            if elapsed_secs > 0.05 {
                                let rx_bps = ((a.rx_bytes.saturating_sub(prx)) as f64
                                    / elapsed_secs)
                                    .round() as u64;
                                let tx_bps = ((a.tx_bytes.saturating_sub(ptx)) as f64
                                    / elapsed_secs)
                                    .round() as u64;
                                adapter_rates.insert(a.id.clone(), (rx_bps, tx_bps));
                            }
                        }
                        prev_adapter_bytes.insert(a.id.clone(), (a.rx_bytes, a.tx_bytes));
                    }
                    prev_sample_at = Some(now_inst);

                    if current_settings.alerts.enabled {
                        let (ram_pct, gpu_pct) = *latest_hw.lock();
                        let (ping_ms, packet_loss_pct) = *latest_ping.lock();
                        let sample = speed_network_watch_core::v06::AlertSample {
                            now_secs: jiff::Timestamp::now().as_second().max(0) as u64,
                            download_bps: outcome.sample.download_bps,
                            ping_ms,
                            packet_loss_pct,
                            ram_pct,
                            gpu_pct,
                        };
                        for ev in alert_eval.evaluate(&current_settings.alerts, &sample) {
                            let _ = tx.try_send(RuntimeEvent::AlertFired(ev.message.clone()));
                            if current_settings.alerts.webhook_enabled {
                                let wh_url = current_settings.alerts.webhook_url.clone();
                                let kind = ev.kind;
                                let msg = ev.message;
                                thread::spawn(move || {
                                    let _ = send_alert_webhook(&wh_url, &kind, &msg);
                                });
                            }
                        }
                    }

                    let evt = build_tick_event(
                        &outcome,
                        interval_ms,
                        &tracker,
                        crossed.into_iter().last(),
                        on_battery,
                        &adapter_rates,
                    );
                    let _ = tx.try_send(evt);
                }

                // Sleep in short slices so shutdown returns promptly (< 50 ms).
                let mut remaining = interval_ms;
                while remaining > 0 && !stop.load(Ordering::Relaxed) {
                    let slice = remaining.min(50);
                    thread::sleep(Duration::from_millis(u64::from(slice)));
                    remaining -= slice;
                }
            }

            if settings.lock().monitoring.history_enabled
                && clear_usage_seq.load(Ordering::Acquire) == seen_clear_seq
                && !tracker.history.days.is_empty()
            {
                let _ = tracker.save_to_file(&usage_path);
            }
        })
        .expect("spawn sampler thread")
}

fn spawn_process_worker(
    watching: Arc<AtomicBool>,
    main_visible: Arc<AtomicBool>,
    settings: Arc<Mutex<AppSettings>>,
    tx: Sender<RuntimeEvent>,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::Builder::new()
        .name("snw-processes".to_owned())
        .spawn(move || {
            let mut monitor: Option<ProcessMonitor> = None;
            let mut last_sys_tick = Instant::now() - Duration::from_secs(5);
            while !stop.load(Ordering::Relaxed) {
                let want_proc =
                    watching.load(Ordering::Relaxed) && main_visible.load(Ordering::Acquire);
                let want_widget_sys = settings.lock().widget.show_sys_metrics;
                if want_proc {
                    let mon = monitor.get_or_insert_with(ProcessMonitor::new);
                    let entries: Vec<ProcessEntry> = mon.refresh(40);
                    let (total_mem, used_mem) = mon.memory_totals();
                    let (cpu_pct, ram_pct) = mon.system_usage_pct();
                    let _ = tx.try_send(RuntimeEvent::SysMetricsUpdated {
                        cpu_percent: cpu_pct,
                        ram_percent: ram_pct,
                    });
                    let rows = entries
                        .into_iter()
                        .map(|p| ProcessRow {
                            pid: p.pid,
                            name: p.name,
                            memory_bytes: p.memory_bytes,
                            cpu_percent: p.cpu_percent,
                        })
                        .collect();
                    let _ = tx.try_send(RuntimeEvent::ProcessesUpdated {
                        rows,
                        total_mem,
                        used_mem,
                    });
                    for _ in 0..30 {
                        if stop.load(Ordering::Relaxed) || !watching.load(Ordering::Relaxed) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                } else if want_widget_sys && last_sys_tick.elapsed() >= Duration::from_secs(2) {
                    let mon = monitor.get_or_insert_with(ProcessMonitor::new);
                    let (cpu_pct, ram_pct) = mon.system_usage_pct();
                    let _ = tx.try_send(RuntimeEvent::SysMetricsUpdated {
                        cpu_percent: cpu_pct,
                        ram_percent: ram_pct,
                    });
                    last_sys_tick = Instant::now();
                    thread::sleep(Duration::from_millis(120));
                } else {
                    thread::sleep(Duration::from_millis(120));
                }
            }
        })
        .expect("spawn process monitor thread")
}

fn selected_totals(outcome: &TickOutcome) -> (u64, u64) {
    let mut rx = 0u64;
    let mut tx = 0u64;
    for a in &outcome.adapters {
        if outcome.selection.selected_ids.contains(&a.id) {
            rx = rx.saturating_add(a.rx_bytes);
            tx = tx.saturating_add(a.tx_bytes);
        }
    }
    (rx, tx)
}

fn shorten_adapter_label(name: &str, max_chars: usize) -> String {
    let trimmed = name.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_owned()
    } else {
        let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn build_tick_event(
    outcome: &TickOutcome,
    interval_ms: u32,
    tracker: &UsageTracker,
    quota_alert_percent: Option<u32>,
    on_battery: Option<bool>,
    adapter_rates: &std::collections::HashMap<String, (u64, u64)>,
) -> RuntimeEvent {
    let adapters: Vec<AdapterRow> = outcome
        .adapters
        .iter()
        .map(|a| {
            let (rx_bps, tx_bps) = adapter_rates.get(&a.id).copied().unwrap_or((0, 0));
            AdapterRow {
                id: a.id.clone(),
                index: a.index,
                name: a.name.clone(),
                description: a.description.clone(),
                kind_label: a.kind.label().to_owned(),
                is_up: a.is_up,
                link_mbps: a.link_speed_bps / 1_000_000,
                rx_bytes: a.rx_bytes,
                tx_bytes: a.tx_bytes,
                rx_bps,
                tx_bps,
                mac: a.mac.clone().unwrap_or_else(|| "-".to_owned()),
                is_default_route: a.is_default_route,
                is_selected: outcome.selection.selected_ids.contains(&a.id),
            }
        })
        .collect();

    let selected_names: Vec<&str> = outcome
        .adapters
        .iter()
        .filter(|a| outcome.selection.selected_ids.contains(&a.id))
        .map(|a| a.name.as_str())
        .collect();
    let selected_summary = match selected_names.as_slice() {
        [] => String::new(),
        [only] => shorten_adapter_label(only, 32),
        [first, rest @ ..] => format!("{} (+{})", shorten_adapter_label(first, 26), rest.len()),
    };

    let usage_days = tracker
        .history
        .days
        .iter()
        .map(|d| (d.date.clone(), d.download_bytes, d.upload_bytes))
        .collect();
    let usage_hourly = tracker
        .history
        .hourly
        .iter()
        .map(|d| (d.date.clone(), d.download_bytes, d.upload_bytes))
        .collect();
    let usage_per_adapter = tracker
        .history
        .per_adapter
        .iter()
        .map(|(k, (d, u))| (k.clone(), *d, *u))
        .collect();

    RuntimeEvent::Tick {
        download_bps: outcome.sample.download_bps,
        upload_bps: outcome.sample.upload_bps,
        interval_ms,
        mode_used: outcome.selection.mode_used,
        selected_summary,
        fell_back: outcome.selection.fell_back,
        adapters,
        usage_days,
        usage_hourly,
        usage_per_adapter,
        usage_total_down: tracker.total_download_bytes(),
        usage_total_up: tracker.total_upload_bytes(),
        quota_alert_percent,
        on_battery,
    }
}

fn current_on_battery() -> Option<bool> {
    speed_network_watch_platform::is_on_battery()
}

fn effective_refresh_ms(base_ms: u32, battery_saver_auto: bool, on_battery: Option<bool>) -> u32 {
    if battery_saver_auto && on_battery == Some(true) {
        base_ms.max(2_000)
    } else {
        base_ms
    }
}

fn load_custom_assets(
    config_dir: &Path,
) -> (Vec<CustomWidgetShape>, Vec<CustomAppTheme>, Vec<String>) {
    let shapes = load_shapes_from_config(config_dir);
    let themes = load_themes_from_config(config_dir);
    let mut errors = Vec::with_capacity(shapes.errors.len() + themes.errors.len());
    for err in shapes.errors {
        errors.push(format!("shapes/{}: {}", err.file_name, err.reason));
    }
    for err in themes.errors {
        errors.push(format!("themes/{}: {}", err.file_name, err.reason));
    }
    (shapes.items, themes.items, errors)
}

fn scan_nearby_wifi_detailed() -> (Vec<NearbyWifi>, Option<String>) {
    match speed_network_watch_platform::scan_wifi_detailed() {
        Ok(report) => (report.networks, report.status_note),
        Err(err) => (Vec::new(), Some(err.to_string())),
    }
}

pub fn wifi_security_from_auth(auth: &str) -> WifiSecurity {
    match auth.trim().to_ascii_lowercase().as_str() {
        "open" | "802.11 open" | "owe" => WifiSecurity::Open,
        "shared" | "wep" => WifiSecurity::Wep,
        _ => WifiSecurity::Wpa,
    }
}

fn list_saved_wifi_profile_views() -> (Vec<SavedWifiProfileView>, Option<String>) {
    match speed_network_watch_platform::list_saved_wifi_profiles() {
        Ok(list) => {
            let views = list
                .into_iter()
                .map(|p| {
                    let qr_payload = wifi_qr_payload(
                        &p.ssid,
                        None,
                        wifi_security_from_auth(&p.auth_algorithm),
                        false,
                    );
                    SavedWifiProfileView {
                        interface_guid: p.interface_guid,
                        interface_description: p.interface_description,
                        name: p.name,
                        ssid: p.ssid,
                        security: p.security,
                        auth_algorithm: p.auth_algorithm,
                        cipher_algorithm: p.cipher_algorithm,
                        has_password: p.has_password,
                        revealed_password: None,
                        qr_payload,
                    }
                })
                .collect();
            (views, None)
        }
        Err(err) => (Vec::new(), Some(err.to_string())),
    }
}

fn reveal_saved_wifi_password(
    interface_guid: &str,
    profile_name: &str,
) -> (Option<SecretString>, Option<String>) {
    match speed_network_watch_platform::get_saved_wifi_password(interface_guid, profile_name) {
        Ok(secret) => (secret, None),
        Err(err) => (None, Some(err.to_string())),
    }
}

fn execute_multi_ping(targets: &[String]) -> Vec<PingView> {
    if targets.is_empty() {
        return Vec::new();
    }
    let mut results = Vec::with_capacity(targets.len());
    for chunk in targets.chunks(MAX_MULTI_PING_CONCURRENCY) {
        thread::scope(|scope| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|target| scope.spawn(move || execute_ping(target)))
                .collect();
            for handle in handles {
                if let Ok(view) = handle.join() {
                    results.push(view);
                }
            }
        });
    }
    results
}

/// Platform TLS: Schannel (`native-tls`) on Windows, rustls with platform verifier on Linux.
trait PlatformTls {
    fn use_platform_tls(self) -> Self;
}

impl PlatformTls for reqwest::ClientBuilder {
    fn use_platform_tls(self) -> Self {
        #[cfg(windows)]
        {
            self.use_native_tls()
        }
        #[cfg(not(windows))]
        {
            self.use_rustls_tls()
        }
    }
}

fn check_for_updates_blocking(
    current_version: &str,
) -> Result<(UpdateInfo, Option<UpdateAsset>), String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("failed to initialize runtime: {e}"))?;
    rt.block_on(check_for_updates_async(current_version))
}

fn spawn_automatic_update_check(
    tx: Sender<RuntimeEvent>,
    asset_slot: Arc<Mutex<Option<UpdateAsset>>>,
    stop: Arc<AtomicBool>,
) {
    thread::spawn(move || {
        // Delay startup check so the app window appears immediately.
        if stop.load(Ordering::Relaxed) {
            return;
        }
        thread::sleep(Duration::from_secs(12));
        if stop.load(Ordering::Relaxed) {
            return;
        }
        match check_for_updates_blocking(env!("CARGO_PKG_VERSION")) {
            Ok((info, asset)) => {
                if let Some(a) = asset {
                    *asset_slot.lock() = Some(a);
                }
                if info.has_update {
                    tracing::info!(version = %info.latest_version, "automatic update check found new release");
                    let _ = tx.try_send(RuntimeEvent::UpdateCheckFinished(Ok(info)));
                }
            }
            Err(err) => tracing::debug!(error = %err, "automatic update check skipped"),
        }
    });
}

fn spawn_hardware_worker(
    tx: Sender<RuntimeEvent>,
    latest_hw: Arc<Mutex<(Option<f32>, Option<f32>)>>,
    stop: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut sampler = HardwareSampler::new();
        // Initial refresh establishes GPU usage deltas on sysinfo.
        let _ = sampler.sample();
        while !stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(950));
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let mut hw = sampler.sample();
            hw.battery_percent = speed_network_watch_platform::battery_percent().map(|v| v as f32);
            *latest_hw.lock() = (Some(hw.ram_percent), hw.gpu_percent);
            let _ = tx.try_send(RuntimeEvent::HardwareUpdated(hw.clone()));
        }
    })
}

fn emit_asset_saved(
    tx: Sender<RuntimeEvent>,
    config_dir: PathBuf,
    id_label: &'static str,
    en_label: &'static str,
    res: Result<(), String>,
) {
    match res {
        Ok(()) => {
            let (shapes, themes, errors) = load_custom_assets(&config_dir);
            let _ = tx.try_send(RuntimeEvent::CustomAssetsLoaded {
                shapes,
                themes,
                errors,
            });
            let _ = tx.try_send(RuntimeEvent::Banner {
                text: format!("{id_label}/ {en_label} berhasil disimpan dan dimuat ulang."),
                is_error: false,
            });
        }
        Err(err) => {
            let _ = tx.try_send(RuntimeEvent::Banner {
                text: format!("Gagal menyimpan {en_label}: {err}"),
                is_error: true,
            });
        }
    }
}

async fn check_for_updates_async(
    current_version: &str,
) -> Result<(UpdateInfo, Option<UpdateAsset>), String> {
    let user_agent = format!("speed-network-watch/{current_version}");
    let client = reqwest::Client::builder()
        .timeout(UPDATE_CHECK_TIMEOUT)
        .use_platform_tls()
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent(user_agent)
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let mut resp = client
        .get(GITHUB_RELEASES_API_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "GitHub API returned HTTP {}",
            resp.status().as_u16()
        ));
    }
    const MAX_RELEASE_JSON_BYTES: usize = 512 * 1024;
    if resp
        .content_length()
        .is_some_and(|len| len > MAX_RELEASE_JSON_BYTES as u64)
    {
        return Err("release response exceeded size limit".to_owned());
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("failed reading response: {e}"))?
    {
        if body.len().saturating_add(chunk.len()) > MAX_RELEASE_JSON_BYTES {
            return Err("release response exceeded size limit".to_owned());
        }
        body.extend_from_slice(&chunk);
    }
    let json: serde_json::Value =
        serde_json::from_slice(&body).map_err(|e| format!("invalid release JSON: {e}"))?;
    parse_release_update_info(current_version, &json)
}

fn parse_release_update_info(
    current_version: &str,
    json: &serde_json::Value,
) -> Result<(UpdateInfo, Option<UpdateAsset>), String> {
    let raw_tag = json
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "missing tag_name in release response".to_owned())?;
    let latest_version = raw_tag
        .strip_prefix('v')
        .or_else(|| raw_tag.strip_prefix('V'))
        .unwrap_or(raw_tag)
        .to_owned();
    let has_update = is_newer_version(current_version, &latest_version);
    let raw_url = json
        .get("html_url")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let release_url = sanitize_release_url(raw_url);
    let raw_notes = json
        .get("body")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let notes_summary = summarize_release_notes(raw_notes, 240);
    let published_at = json
        .get("published_at")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_owned();
    let mut asset_names = Vec::new();
    let mut chosen: Option<(u8, UpdateAsset)> = None;
    if let Some(assets) = json.get("assets").and_then(serde_json::Value::as_array) {
        for a in assets {
            let Some(name) = a.get("name").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let Some(url) = a
                .get("browser_download_url")
                .and_then(serde_json::Value::as_str)
            else {
                continue;
            };
            if !is_trusted_asset_url(url)
                || name
                    .chars()
                    .any(|c| c.is_control() || c == '/' || c == '\\')
            {
                continue;
            }
            asset_names.push(name.to_owned());
            let lower = name.to_lowercase();
            let priority: Option<u8> = if cfg!(windows) {
                if lower.ends_with(".exe") {
                    Some(0)
                } else if lower.ends_with(".msi") {
                    Some(1)
                } else {
                    None
                }
            } else if lower.ends_with(".appimage") {
                Some(0)
            } else if lower.ends_with(".deb") {
                Some(1)
            } else if lower.ends_with(".tar.gz") {
                Some(2)
            } else {
                None
            };
            if let Some(prio) = priority {
                if chosen.as_ref().is_none_or(|(best, _)| prio < *best) {
                    chosen = Some((
                        prio,
                        UpdateAsset {
                            version: latest_version.clone(),
                            name: name.to_owned(),
                            url: url.to_owned(),
                        },
                    ));
                }
            }
        }
    }
    asset_names.sort();
    Ok((
        UpdateInfo {
            latest_version,
            has_update,
            release_url,
            notes_summary,
            full_notes: raw_notes.to_owned(),
            asset_names,
            published_at,
        },
        chosen.map(|(_, a)| a),
    ))
}

fn is_trusted_asset_url(url: &str) -> bool {
    const ALLOWED: &str = "https://github.com/primahagantha/speed-network-watch/releases/download/";
    url.starts_with(ALLOWED) && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn fetch_market_catalog_blocking(
) -> Result<speed_network_watch_core::community_market::CommunityCatalog, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("failed to initialize runtime: {e}"))?;
    rt.block_on(async {
        let client = reqwest::Client::builder()
            .timeout(UPDATE_CHECK_TIMEOUT)
            .use_platform_tls()
            .redirect(reqwest::redirect::Policy::limited(3))
            .user_agent("speed-network-watch-community-catalog")
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;
        let mut resp = client
            .get(MARKET_CATALOG_RAW_URL)
            .send()
            .await
            .map_err(|e| format!("request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("GitHub returned HTTP {}", resp.status().as_u16()));
        }
        const MAX_BYTES: usize = speed_network_watch_core::community_market::MAX_CATALOG_BYTES;
        let mut body = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("failed reading response: {e}"))?
        {
            if body.len().saturating_add(chunk.len()) > MAX_BYTES {
                return Err("catalog exceeded size limit".to_owned());
            }
            body.extend_from_slice(&chunk);
        }
        let text = String::from_utf8(body).map_err(|e| format!("invalid UTF-8: {e}"))?;
        parse_and_validate_catalog(&text)
    })
}

fn download_release_asset(
    asset: &UpdateAsset,
    dir: &Path,
    tx: &Sender<RuntimeEvent>,
) -> Result<PathBuf, String> {
    if !is_trusted_asset_url(&asset.url) {
        return Err("update asset URL is not on the official release domain".to_owned());
    }
    const MAX_ASSET_BYTES: u64 = 180 * 1024 * 1024;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("failed to initialize runtime: {e}"))?;
    rt.block_on(async {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(180))
            .use_platform_tls()
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::limited(5))
            .user_agent(format!("speed-network-watch/{}", asset.version))
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;
        let mut resp = client
            .get(&asset.url)
            .send()
            .await
            .map_err(|e| format!("request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("GitHub returned HTTP {}", resp.status().as_u16()));
        }
        let total = resp
            .content_length()
            .filter(|&n| n > 0 && n <= MAX_ASSET_BYTES);
        if resp.content_length().is_some_and(|n| n > MAX_ASSET_BYTES) {
            return Err("update asset exceeds 180 MB safety limit".to_owned());
        }
        fs::create_dir_all(dir).map_err(|e| format!("create updates dir: {e}"))?;
        let target = dir.join(&asset.name);
        let tmp = dir.join(format!("{}.part", asset.name));
        let mut file = fs::File::create(&tmp).map_err(|e| format!("create temp file: {e}"))?;
        let mut written = 0u64;
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("download stream failed: {e}"))?
        {
            written = written.saturating_add(chunk.len() as u64);
            if written > MAX_ASSET_BYTES {
                let _ = fs::remove_file(&tmp);
                return Err("update asset exceeded 180 MB safety limit".to_owned());
            }
            use std::io::Write;
            file.write_all(&chunk)
                .map_err(|e| format!("write failed: {e}"))?;
            if let Some(total) = total {
                let pct = ((written as f64 / total as f64) * 100.0).round() as u8;
                let _ = tx.try_send(RuntimeEvent::UpdateDownloadProgress(pct.min(100)));
            }
        }
        drop(file);
        fs::rename(&tmp, &target).map_err(|e| format!("finalize file: {e}"))?;
        let _ = tx.try_send(RuntimeEvent::UpdateDownloadProgress(100));
        let _ = tx.try_send(RuntimeEvent::UpdateDownloaded {
            version: asset.version.clone(),
            file_path: target.clone(),
            file_name: asset.name.clone(),
        });
        Ok(target)
    })
}

fn install_downloaded_asset(dir: &Path, asset: Option<&UpdateAsset>) -> Result<String, String> {
    let canon_dir = fs::canonicalize(dir).map_err(|e| format!("updates folder missing: {e}"))?;
    let name = asset
        .map(|a| a.name.as_str())
        .ok_or_else(|| "no downloaded update detected".to_owned())?;
    let path = canon_dir.join(name);
    if !path.starts_with(&canon_dir) || !path.is_file() {
        return Err("downloaded installer not found".to_owned());
    }
    let lower = name.to_lowercase();
    if cfg!(windows) {
        if lower.ends_with(".msi") {
            let _ = std::process::Command::new("msiexec")
                .arg("/i")
                .arg(&path)
                .spawn()
                .map_err(|e| format!("launch msiexec: {e}"))?;
            Ok("Pemasang MSI dibuka. Ikuti petunjuk instalasi di layar.".to_owned())
        } else if lower.ends_with(".exe") {
            let _ = std::process::Command::new(&path)
                .spawn()
                .map_err(|e| format!("launch installer: {e}"))?;
            Ok("Pemasang pembaruan dibuka. Aplikasi lama akan diperbarui setelah instalasi selesai."
                .to_owned())
        } else {
            Err("format berkas pembaruan tidak didukung di Windows".to_owned())
        }
    } else if lower.ends_with(".appimage") {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&path)
                .map_err(|e| format!("metadata: {e}"))?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&path, perms).map_err(|e| format!("chmod: {e}"))?;
        }
        let _ = std::process::Command::new(&path)
            .spawn()
            .map_err(|e| format!("launch AppImage: {e}"))?;
        Ok("AppImage pembaruan diluncurkan.".to_owned())
    } else {
        Ok(format!(
            "Beraset pembaruan siap di {} ({}). Tutup aplikasi lalu ganti biner/paket dengan berkas ini.",
            path.display(),
            name
        ))
    }
}

fn sanitize_release_url(raw: &str) -> String {
    const ALLOWED_PREFIX: &str = "https://github.com/primahagantha/speed-network-watch/";
    let trimmed = raw.trim();
    if trimmed.starts_with(ALLOWED_PREFIX)
        && !trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        trimmed.to_owned()
    } else {
        GITHUB_RELEASES_PAGE_URL.to_owned()
    }
}

fn summarize_release_notes(body: &str, max_chars: usize) -> String {
    let collapsed = body
        .split_whitespace()
        .filter(|tok| !tok.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if collapsed.chars().count() <= max_chars {
        collapsed
    } else {
        let mut out: String = collapsed
            .chars()
            .take(max_chars.saturating_sub(1))
            .collect();
        out.push('…');
        out
    }
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedSemver {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<String>,
}

fn parse_semver(raw: &str) -> Option<ParsedSemver> {
    let trimmed = raw.trim();
    let no_v = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let no_build = no_v.split('+').next()?;
    let (core, pre) = match no_build.split_once('-') {
        Some((c, p)) => (c, Some(p.to_owned())),
        None => (no_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(ParsedSemver {
        major,
        minor,
        patch,
        pre,
    })
}

fn compare_prerelease(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ia = a.split('.');
    let mut ib = b.split('.');
    loop {
        match (ia.next(), ib.next()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(pa), Some(pb)) => {
                if pa == pb {
                    continue;
                }
                match (pa.parse::<u64>(), pb.parse::<u64>()) {
                    (Ok(na), Ok(nb)) => return na.cmp(&nb),
                    (Ok(_), Err(_)) => return std::cmp::Ordering::Less,
                    (Err(_), Ok(_)) => return std::cmp::Ordering::Greater,
                    (Err(_), Err(_)) => return pa.cmp(pb),
                }
            }
        }
    }
}

fn is_newer_version(current: &str, latest: &str) -> bool {
    let (Some(cur), Some(lat)) = (parse_semver(current), parse_semver(latest)) else {
        return false;
    };
    match (lat.major, lat.minor, lat.patch).cmp(&(cur.major, cur.minor, cur.patch)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (&cur.pre, &lat.pre) {
            (Some(_), None) => true,
            (None, Some(_)) | (None, None) => false,
            (Some(cp), Some(lp)) => compare_prerelease(lp, cp) == std::cmp::Ordering::Greater,
        },
    }
}

fn collect_network_and_wifi() -> RuntimeEvent {
    let info = speed_network_watch_platform::network_info()
        .ok()
        .map(|ni| NetworkInfoView {
            hostname: ni.hostname,
            os_description: ni.os_description,
            dns_servers: ni.dns_servers,
            default_gateway: ni.default_gateway,
            local_ipv4: ni.local_ipv4,
            local_ipv6: ni.local_ipv6,
            primary_adapter: ni.primary_adapter,
            adapter_description: ni.adapter_description,
            adapter_type: ni.adapter_type,
            mac_address: ni.mac_address,
            mtu: ni.mtu,
            link_speed_mbps: ni.link_speed_mbps,
            ipv4_prefix_len: ni.ipv4_prefix_len,
            dns_suffix: ni.dns_suffix,
            dhcp_enabled: ni.dhcp_enabled,
            dhcp_server: ni.dhcp_server,
        });
    let (wifi, wifi_note) = match speed_network_watch_platform::wifi_status() {
        Ok(list) => {
            let rows = list
                .into_iter()
                .map(|w| {
                    let ssid = w.ssid.unwrap_or_else(|| "-".to_owned());
                    let qr_payload = wifi_qr_payload(&ssid, None, WifiSecurity::Open, false);
                    WifiRow {
                        description: w.description,
                        is_connected: w.is_connected,
                        ssid,
                        profile_name: w.profile_name.unwrap_or_else(|| "-".to_owned()),
                        signal_quality_pct: w.signal_quality_pct,
                        bssid: w.bssid.unwrap_or_else(|| "-".to_owned()),
                        phy_standard: w.phy_standard.unwrap_or_else(|| "-".to_owned()),
                        rx_rate_mbps: w.rx_rate_mbps.unwrap_or(0.0),
                        tx_rate_mbps: w.tx_rate_mbps.unwrap_or(0.0),
                        qr_payload,
                    }
                })
                .collect();
            (rows, None)
        }
        Err(err) => (Vec::new(), Some(err.to_string())),
    };
    RuntimeEvent::NetworkInfo {
        info,
        wifi,
        wifi_note,
    }
}

fn execute_ping(target: &str) -> PingView {
    match speed_network_watch_platform::ping_host(target, 4, 1_500) {
        Ok(r) => PingView {
            target: r.target,
            sent: r.sent,
            received: r.received,
            loss_percent: r.loss_percent,
            min_ms: r.min_ms,
            avg_ms: r.avg_ms,
            max_ms: r.max_ms,
            jitter_ms: r.jitter_ms,
            samples_ms: r.samples_ms,
            error: r.error,
        },
        Err(err) => PingView {
            target: target.to_owned(),
            sent: 0,
            received: 0,
            loss_percent: 0.0,
            min_ms: None,
            avg_ms: None,
            max_ms: None,
            jitter_ms: None,
            samples_ms: Vec::new(),
            error: Some(err.to_string()),
        },
    }
}

fn apply_autostart(enabled: bool) -> Result<(), String> {
    speed_network_watch_platform::set_autostart_enabled(enabled).map_err(|e| e.to_string())
}

fn write_export_report(dir: &Path, history: &[SpeedTestResult]) -> Result<PathBuf, std::io::Error> {
    let exports = dir.join("exports");
    fs::create_dir_all(&exports)?;
    let stamp = jiff::Timestamp::now().as_second();
    let path = exports.join(format!("speed-network-watch-report-{stamp}.txt"));

    let tracker = UsageTracker::load_from_file(&dir.join(USAGE_FILE));
    let mut out = String::new();
    out.push_str("Speed Network Watch - Local Export Report\n");
    out.push_str("=========================================\n");
    out.push_str(&format!(
        "Generated: {}\nTotal Download Tracked: {}\nTotal Upload Tracked: {}\n\n",
        jiff::Timestamp::now(),
        format_bytes_decimal(tracker.total_download_bytes()),
        format_bytes_decimal(tracker.total_upload_bytes()),
    ));
    out.push_str("Speed Test History:\n");
    if history.is_empty() {
        out.push_str("  (no tests recorded)\n");
    } else {
        for r in history {
            out.push_str(&format!(
                "  {} | ↓ {:.2} Mbps | ↑ {:.2} Mbps | Ping {:?} ms | Server {}\n",
                r.started_at,
                r.download_mbps(),
                r.upload_mbps(),
                r.ping_ms,
                r.server_label,
            ));
        }
    }
    fs::write(&path, out)?;
    Ok(path)
}

/// Sends an opt-in user-configured alert JSON payload over HTTP(S) without credentials.
fn send_alert_webhook(raw_url: &str, kind: &str, message: &str) -> Result<(), String> {
    let url =
        speed_network_watch_core::v06::validate_webhook_url(raw_url).map_err(|e| e.to_owned())?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let body = serde_json::json!({
        "app": "speed-network-watch",
        "version": env!("CARGO_PKG_VERSION"),
        "kind": kind,
        "message": message,
        "ts_ms": jiff::Timestamp::now().as_millisecond(),
    })
    .to_string();
    rt.block_on(async move {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client
            .post(&url)
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        Ok(())
    })
}

/// Reads and validates a user-picked PNG/WebP (<= 64 KB, 16..=512 px) or SVG (<= 16 KB) icon.
fn load_validated_icon(path: &Path) -> Result<(String, bool, String), String> {
    let meta = fs::metadata(path).map_err(|e| format!("cannot stat icon file: {e}"))?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "svg" {
        if meta.len() > MAX_SVG_BYTES as u64 {
            return Err("SVG exceeds 16 KB limit".to_owned());
        }
        let raw = fs::read_to_string(path).map_err(|e| format!("cannot read SVG: {e}"))?;
        let clean = sanitize_svg_markup(&raw, "icon_svg").map_err(|e| e.to_string())?;
        let kb = (clean.len() as f64) / 1024.0;
        return Ok((clean, true, format!("SVG {kb:.1} KB")));
    }
    if meta.len() > MAX_CUSTOM_ICON_BYTES as u64 {
        return Err("PNG/WebP icon exceeds 64 KB limit".to_owned());
    }
    let bytes = fs::read(path).map_err(|e| format!("cannot read icon file: {e}"))?;
    let (uri, info) =
        encode_icon_bytes_to_data_uri(&bytes, "icon_image").map_err(|e| e.to_string())?;
    let alpha_tag = if info.has_alpha { "alpha" } else { "opaque" };
    Ok((
        uri,
        false,
        format!(
            "{} {}x{} ({:.1} KB, {alpha_tag})",
            info.mime.trim_start_matches("image/").to_ascii_uppercase(),
            info.width,
            info.height,
            info.bytes as f64 / 1024.0
        ),
    ))
}

/// Streams newline-delimited JSON status ticks to stdout (for Waybar, Polybar, tmux, or scripts).
/// Exits cleanly with `Ok(())` when the downstream pipe closes.
pub fn stream_status_json(config_dir: &Path, interval_ms: u64) -> Result<(), String> {
    use std::io::Write;
    let clamped_ms = interval_ms.clamp(250, 10_000);
    let loaded = settings_store::load_from_dir(config_dir);
    let mut settings = loaded.settings;
    settings.validate();

    let source = speed_network_watch_platform::default_nic_source();
    let mut sampler = SamplerService::new(source, SystemClock);
    let mut hw_sampler = HardwareSampler::new();
    let _ = sampler.tick(&settings);
    let _ = hw_sampler.sample();

    let mut cached_ssid: Option<String> = None;
    let mut cached_signal: Option<u32> = None;
    let mut tick_idx: u64 = 0;
    let stdout = std::io::stdout();

    loop {
        thread::sleep(Duration::from_millis(clamped_ms));
        let Ok(tick) = sampler.tick(&settings) else {
            continue;
        };
        let hw = hw_sampler.sample();
        if tick_idx.is_multiple_of(5) {
            if let Ok(list) = speed_network_watch_platform::wifi_status() {
                if let Some(conn) = list.into_iter().find(|w| w.is_connected) {
                    cached_ssid = conn.ssid;
                    cached_signal = conn.signal_quality_pct;
                } else {
                    cached_ssid = None;
                    cached_signal = None;
                }
            }
        }
        tick_idx = tick_idx.wrapping_add(1);
        let ts_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let selected_names: Vec<&str> = tick
            .adapters
            .iter()
            .filter(|a| tick.selection.selected_ids.contains(&a.id))
            .map(|a| a.name.as_str())
            .collect();
        let adapter_summary = match selected_names.as_slice() {
            [] => String::new(),
            [only] => shorten_adapter_label(only, 32),
            [first, rest @ ..] => format!("{} (+{})", shorten_adapter_label(first, 26), rest.len()),
        };
        let payload = serde_json::json!({
            "ts_ms": ts_ms,
            "download_bps": tick.sample.download_bps,
            "upload_bps": tick.sample.upload_bps,
            "adapter": adapter_summary,
            "ssid": cached_ssid,
            "signal_pct": cached_signal,
            "cpu_pct": (hw.cpu_percent * 10.0).round() / 10.0,
            "ram_pct": (hw.ram_percent * 10.0).round() / 10.0,
            "ram_used_bytes": hw.ram_used_bytes,
            "ram_total_bytes": hw.ram_total_bytes,
            "gpu_pct": hw.gpu_percent.map(|v| (v * 10.0).round() / 10.0),
            "vram_used_bytes": hw.gpu_vram_used_bytes,
            "on_battery": speed_network_watch_platform::is_on_battery(),
            "battery_pct": speed_network_watch_platform::battery_percent(),
        });
        let mut handle = stdout.lock();
        if writeln!(handle, "{payload}").is_err() || handle.flush().is_err() {
            return Ok(());
        }
    }
}

/// Runs a headless end-to-end diagnostic check against live OS APIs and exits cleanly.
pub fn run_self_test(config_dir: &Path) -> Result<serde_json::Value, String> {
    let loaded = settings_store::load_from_dir(config_dir);
    let mut settings = loaded.settings;
    settings.validate();

    let (adapter_count, up_count, sample1_dl, sample1_ul, hostname, wifi_status_str) = {
        let source = speed_network_watch_platform::default_nic_source();
        let mut sampler = SamplerService::new(source, SystemClock);
        let t1 = sampler.tick(&settings).map_err(|e| e.to_string())?;
        thread::sleep(Duration::from_millis(250));
        let t2 = sampler.tick(&settings).map_err(|e| e.to_string())?;
        let up = t2.adapters.iter().filter(|a| a.is_up).count();
        let net = speed_network_watch_platform::network_info().map_err(|e| e.to_string())?;
        let wifi = match speed_network_watch_platform::wifi_status() {
            Ok(list) => format!("ok:{}", list.len()),
            Err(err) => format!("unavailable:{err}"),
        };
        (
            t2.adapters.len(),
            up,
            t1.sample.download_bps.max(t2.sample.download_bps),
            t1.sample.upload_bps.max(t2.sample.upload_bps),
            net.hostname,
            wifi,
        )
    };

    let mut mon = ProcessMonitor::new();
    let procs = mon.refresh(5);
    let (mem_total, mem_used) = mon.memory_totals();

    Ok(serde_json::json!({
        "app": "Speed Network Watch",
        "version": env!("CARGO_PKG_VERSION"),
        "config_dir_resolved": true,
        "used_default_settings": loaded.used_default,
        "adapters_total": adapter_count,
        "adapters_up": up_count,
        "sample_download_bps": sample1_dl,
        "sample_upload_bps": sample1_ul,
        "hostname_present": !hostname.is_empty(),
        "wifi_probe": wifi_status_str,
        "process_sample_count": procs.len(),
        "memory_total_bytes": mem_total,
        "memory_used_bytes": mem_used,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_compare_handles_stable_prerelease_and_build_metadata() {
        assert!(is_newer_version("0.3.0", "0.3.1"));
        assert!(is_newer_version("0.3.0", "v0.4.0"));
        assert!(is_newer_version("0.3.0-rc.1", "0.3.0"));
        assert!(is_newer_version("0.3.0-alpha.2", "0.3.0-alpha.10"));
        assert!(!is_newer_version("0.3.0", "0.3.0"));
        assert!(!is_newer_version("0.3.0", "0.3.0-rc.1"));
        assert!(!is_newer_version("0.4.0", "0.3.9"));
        assert!(!is_newer_version("0.3.0", "0.3.0+build.5"));
    }

    #[test]
    fn release_url_sanitizer_blocks_off_repo_links() {
        assert_eq!(
            sanitize_release_url(
                "https://github.com/primahagantha/speed-network-watch/releases/tag/v0.4.0"
            ),
            "https://github.com/primahagantha/speed-network-watch/releases/tag/v0.4.0"
        );
        assert_eq!(
            sanitize_release_url("https://evil.example/download.exe"),
            GITHUB_RELEASES_PAGE_URL
        );
    }

    #[test]
    fn battery_saver_clamps_fast_intervals_and_preserves_5s() {
        assert_eq!(effective_refresh_ms(500, true, Some(true)), 2_000);
        assert_eq!(effective_refresh_ms(1_000, true, Some(true)), 2_000);
        assert_eq!(effective_refresh_ms(5_000, true, Some(true)), 5_000);
        assert_eq!(effective_refresh_ms(500, true, Some(false)), 500);
        assert_eq!(effective_refresh_ms(500, false, Some(true)), 500);
    }
}
