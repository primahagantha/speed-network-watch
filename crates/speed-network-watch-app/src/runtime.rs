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
use speed_network_watch_core::connections::SocketEntry;
use speed_network_watch_core::csv::{format_test_history_csv, format_usage_csv};
use speed_network_watch_core::custom_assets::{CustomAppTheme, CustomWidgetShape};
use speed_network_watch_core::dataplan::{CivilDate, DataPlanUsage};
use speed_network_watch_core::diagnostics::{
    evaluate_router_vs_isp, sanitize_ping_targets, DnsBenchResult, HealthStatus, HealthVerdict,
    OutageRecord, TraceHop, MAX_CUSTOM_PING_TARGETS,
};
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
    load_shapes_from_config, load_themes_from_config,
};
use speed_network_watch_services::history::{OutageLog, TestHistory, UsageTracker};
use speed_network_watch_services::processes::{ProcessEntry, ProcessMonitor};
use speed_network_watch_services::sampler::{SamplerService, SystemClock, TickOutcome};
use speed_network_watch_services::settings_store;
use speed_network_watch_services::speedtest::{run_speed_test, CancellationToken};
use speed_network_watch_ui::events::UiCommand;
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
    Banner {
        text: String,
        is_error: bool,
    },
}

/// Shared runtime state accessible from UI command callbacks and worker threads.
pub struct AppRuntime {
    pub config_dir: PathBuf,
    pub events_rx: Receiver<RuntimeEvent>,
    events_tx: Sender<RuntimeEvent>,
    settings: Arc<Mutex<AppSettings>>,
    test_history: Arc<Mutex<TestHistory>>,
    outage_log: Arc<Mutex<OutageLog>>,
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
        ];

        Self {
            config_dir,
            events_rx,
            events_tx,
            settings,
            test_history,
            outage_log,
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
                    let tail = crate::logging::latest_log_tail(&logs_dir, 150, 24_576);
                    let entries: Vec<LogEntryView> = tail
                        .lines()
                        .rev()
                        .map(|line| {
                            let level = if line.contains(" ERROR ") || line.contains("ERROR ") {
                                LogFilter::Error
                            } else if line.contains(" WARN ") || line.contains("WARN ") {
                                LogFilter::Warn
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
                tracing::info!("checking GitHub releases for updates (manual user request)");
                thread::spawn(move || {
                    let res = check_for_updates_blocking(env!("CARGO_PKG_VERSION"));
                    let _ = tx.try_send(RuntimeEvent::UpdateCheckFinished(res));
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
                tracing::info!("running connection check");
                thread::spawn(move || {
                    let ping = execute_ping(&target);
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
                let _ = fs::create_dir_all(&self.config_dir);
                if let Err(err) = crate::win32::open_folder(&self.config_dir) {
                    let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                        text: format!("Cannot open folder: {err}"),
                        is_error: true,
                    });
                }
            }
            UiCommand::OpenLogsFolder => {
                let dir = speed_network_watch_services::config::resolve_logs_dir(&self.config_dir);
                let _ = fs::create_dir_all(&dir);
                if let Err(err) = crate::win32::open_folder(&dir) {
                    let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                        text: format!("Cannot open logs folder: {err}"),
                        is_error: true,
                    });
                }
            }
            UiCommand::OpenCrashesFolder => {
                let dir =
                    speed_network_watch_services::config::resolve_crashes_dir(&self.config_dir);
                let _ = fs::create_dir_all(&dir);
                if let Err(err) = crate::win32::open_folder(&dir) {
                    let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                        text: format!("Cannot open crashes folder: {err}"),
                        is_error: true,
                    });
                }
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
                if let Err(err) = crate::win32::open_github_url(&url) {
                    let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                        text: format!("Cannot open browser: {err}"),
                        is_error: true,
                    });
                }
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
                if let Err(err) = crate::win32::open_github_url(&url) {
                    let _ = self.events_tx.try_send(RuntimeEvent::Banner {
                        text: format!("Cannot open repository: {err}"),
                        is_error: true,
                    });
                }
            }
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
            | UiCommand::QuitApplication => {}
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
    tx: Sender<RuntimeEvent>,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::Builder::new()
        .name("snw-sampler".to_owned())
        .spawn(move || {
            #[cfg(windows)]
            let source = speed_network_watch_platform::default_nic_source();
            #[cfg(not(windows))]
            let source = {
                struct Unsupported;
                impl speed_network_watch_core::nic_source::NicSource for Unsupported {
                    fn snapshot(
                        &self,
                    ) -> Result<
                        Vec<speed_network_watch_core::adapter::AdapterSnapshot>,
                        speed_network_watch_core::nic_source::NicSourceError,
                    > {
                        Err(speed_network_watch_core::nic_source::NicSourceError::UnsupportedOs)
                    }
                }
                Unsupported
            };

            let mut sampler = SamplerService::new(source, SystemClock);
            let usage_path = config_dir.join(USAGE_FILE);
            let mut tracker = UsageTracker::load_from_file(&usage_path);
            let mut seen_clear_seq = clear_usage_seq.load(Ordering::Acquire);
            let initial_day = today_civil();
            let initial_billing = settings.lock().data_plan.billing_day;
            let mut plan = DataPlanUsage::new(initial_day, initial_billing);
            let mut last_selected: Vec<String> = Vec::new();
            let mut last_persist = Instant::now();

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

                    let evt = build_tick_event(
                        &outcome,
                        interval_ms,
                        &tracker,
                        crossed.into_iter().last(),
                        on_battery,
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
) -> RuntimeEvent {
    let adapters: Vec<AdapterRow> = outcome
        .adapters
        .iter()
        .map(|a| AdapterRow {
            id: a.id.clone(),
            index: a.index,
            name: a.name.clone(),
            description: a.description.clone(),
            kind_label: a.kind.label().to_owned(),
            is_up: a.is_up,
            link_mbps: a.link_speed_bps / 1_000_000,
            rx_bytes: a.rx_bytes,
            tx_bytes: a.tx_bytes,
            mac: a.mac.clone().unwrap_or_else(|| "-".to_owned()),
            is_default_route: a.is_default_route,
            is_selected: outcome.selection.selected_ids.contains(&a.id),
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
    #[cfg(windows)]
    {
        speed_network_watch_platform::is_on_battery()
    }
    #[cfg(not(windows))]
    {
        None
    }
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
    #[cfg(windows)]
    {
        match speed_network_watch_platform::scan_wifi_detailed() {
            Ok(report) => (report.networks, report.status_note),
            Err(err) => (Vec::new(), Some(err.to_string())),
        }
    }
    #[cfg(not(windows))]
    {
        (
            Vec::new(),
            Some("Windows WLAN API unavailable on this OS".to_owned()),
        )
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
    #[cfg(windows)]
    {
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
    #[cfg(not(windows))]
    {
        (
            Vec::new(),
            Some("Windows WLAN API unavailable on this OS".to_owned()),
        )
    }
}

fn reveal_saved_wifi_password(
    interface_guid: &str,
    profile_name: &str,
) -> (Option<SecretString>, Option<String>) {
    #[cfg(windows)]
    {
        match speed_network_watch_platform::get_saved_wifi_password(interface_guid, profile_name) {
            Ok(secret) => (secret, None),
            Err(err) => (None, Some(err.to_string())),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (interface_guid, profile_name);
        (
            None,
            Some("Windows WLAN API unavailable on this OS".to_owned()),
        )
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

fn check_for_updates_blocking(current_version: &str) -> Result<UpdateInfo, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("failed to initialize runtime: {e}"))?;
    rt.block_on(check_for_updates_async(current_version))
}

async fn check_for_updates_async(current_version: &str) -> Result<UpdateInfo, String> {
    let user_agent = format!("speed-network-watch/{current_version}");
    let client = reqwest::Client::builder()
        .timeout(UPDATE_CHECK_TIMEOUT)
        .use_native_tls()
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
) -> Result<UpdateInfo, String> {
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
    Ok(UpdateInfo {
        latest_version,
        has_update,
        release_url,
        notes_summary,
    })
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

fn collect_network_and_wifi() -> RuntimeEvent {
    #[cfg(windows)]
    {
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
    #[cfg(not(windows))]
    {
        RuntimeEvent::NetworkInfo {
            info: None,
            wifi: Vec::new(),
            wifi_note: Some("Windows WLAN API unavailable on this OS".to_owned()),
        }
    }
}

fn execute_ping(target: &str) -> PingView {
    #[cfg(windows)]
    {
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
    #[cfg(not(windows))]
    {
        PingView {
            target: target.to_owned(),
            sent: 0,
            received: 0,
            loss_percent: 0.0,
            min_ms: None,
            avg_ms: None,
            max_ms: None,
            jitter_ms: None,
            samples_ms: Vec::new(),
            error: Some("ICMP ping requires Windows IP Helper".to_owned()),
        }
    }
}

fn apply_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        speed_network_watch_platform::set_autostart_enabled(enabled).map_err(|e| e.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(())
    }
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

/// Runs a headless end-to-end diagnostic check against live OS APIs and exits cleanly.
pub fn run_self_test(config_dir: &Path) -> Result<serde_json::Value, String> {
    let loaded = settings_store::load_from_dir(config_dir);
    let mut settings = loaded.settings;
    settings.validate();

    #[cfg(windows)]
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
    #[cfg(not(windows))]
    let (adapter_count, up_count, sample1_dl, sample1_ul, hostname, wifi_status_str) = (
        0usize,
        0usize,
        0u64,
        0u64,
        "non-windows".to_owned(),
        "unsupported".to_owned(),
    );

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
