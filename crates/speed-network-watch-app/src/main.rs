//! Speed Network Watch desktop binary (`speed-network-watch.exe`).
//!
//! Launches a single native Rust + GPUI Kit process hosting:
//! - `DashboardView` (14-section diagnostics & configuration window)
//! - `FloatingWidgetView` (always-on-top compact speed meter)
//! - Background worker threads (`AppRuntime`) communicating via `crossbeam-channel`

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod cli;
mod crash;
mod logging;
mod runtime;
mod tray;
mod win32;

use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use gpui_kit::{
    px, size, AppContext, AsyncApp, Bounds, TaskExt, WindowBounds, WindowKind, WindowOptions,
};
use speed_network_watch_core::settings::{PositionPreset, WidgetLayout};
use speed_network_watch_services::config::{resolve_config_dir, resolve_logs_dir};
use speed_network_watch_services::settings_store;
use speed_network_watch_ui::apply_theme;
use speed_network_watch_ui::dashboard::DashboardView;
use speed_network_watch_ui::events::UiCommand;
use speed_network_watch_ui::state::{AppState, BannerKind, CrashReportView};
use speed_network_watch_ui::widget::FloatingWidgetView;

use crate::cli::CliArgs;
use crate::runtime::{run_self_test, AppRuntime, RuntimeEvent};

const MAIN_TITLE: &str = "Speed Network Watch";
const WIDGET_TITLE: &str = "Speed Network Watch Widget";
const SINGLE_INSTANCE_MUTEX: &str = "Local\\SpeedNetworkWatch.SingleInstance";

fn main() -> anyhow::Result<()> {
    let args = CliArgs::parse();
    if args.console {
        win32::attach_or_alloc_console();
    }

    let explicit_profile = args.config_dir.is_some();
    let config_dir = resolve_config_dir(args.config_dir);

    if args.self_test {
        let report = run_self_test(&config_dir).map_err(anyhow::Error::msg)?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    // Scope single-instance guard per explicit `--config-dir` so isolated profiles do not conflict.
    let mutex_name = if explicit_profile {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        config_dir.to_string_lossy().to_lowercase().hash(&mut h);
        format!("Local\\SpeedNetworkWatch.Profile.{:016x}", h.finish())
    } else {
        SINGLE_INSTANCE_MUTEX.to_owned()
    };

    let _instance = match win32::SingleInstanceGuard::acquire(&mutex_name) {
        Ok(Some(g)) => g,
        Ok(None) => {
            win32::show_window(MAIN_TITLE);
            return Ok(());
        }
        Err(err) => {
            eprintln!("single-instance warning: {err}");
            win32::SingleInstanceGuard::acquire("Local\\SpeedNetworkWatch.Fallback")
                .ok()
                .flatten()
                .ok_or_else(|| anyhow::anyhow!("another instance is running"))?
        }
    };

    let logs_dir = resolve_logs_dir(&config_dir);
    let _log_guard = logging::init_logging(&logs_dir);
    crash::install_panic_hook(config_dir.clone(), logs_dir);
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "starting Speed Network Watch"
    );

    let initial_crash = crash::latest_crash_report(&config_dir).map(|info| {
        let github_url = crash::build_github_crash_issue_url(&info);
        CrashReportView {
            file_name: info.file_name,
            excerpt: info.markdown,
            github_url,
        }
    });

    let loaded = settings_store::load_from_dir(&config_dir);
    if loaded.recovered_from_backup {
        tracing::warn!("settings.json was corrupted; recovered from settings.json.bak");
    }
    let initial_settings = loaded.settings;
    let open_widget = initial_settings.widget.show_on_launch && !args.no_widget;
    let start_minimized = args.minimized;

    let runtime = Arc::new(parking_lot::Mutex::new(AppRuntime::start(
        config_dir,
        initial_settings.clone(),
    )));
    let runtime_for_sink = Arc::clone(&runtime);
    let runtime_for_pump = Arc::clone(&runtime);
    let runtime_for_shutdown = Arc::clone(&runtime);

    let (shell_tx, shell_rx) = crossbeam_channel::bounded::<UiCommand>(128);
    let _tray = tray::TrayIcon::start(shell_tx.clone());
    sync_tray_state(&initial_settings, false);

    let sink = Arc::new(move |cmd: UiCommand| match cmd {
        UiCommand::BeginWidgetDrag => {
            // Run synchronous pointer drag immediately (zero 80 ms channel lag!), then queue position persistence.
            win32::begin_drag(WIDGET_TITLE);
            let _ = shell_tx.try_send(UiCommand::BeginWidgetDrag);
        }
        UiCommand::ShowMainWindow
        | UiCommand::OpenMainPage(_)
        | UiCommand::CloseMainWindowToTray
        | UiCommand::ToggleWidgetWindow
        | UiCommand::CloseWidgetWindow
        | UiCommand::OpenWidgetContextMenu
        | UiCommand::ResizeWidgetForLayout(_)
        | UiCommand::MoveWidgetTo(_)
        | UiCommand::ApplyAlwaysOnTop(_)
        | UiCommand::TogglePauseMonitoring
        | UiCommand::SetRefreshIntervalMs(_)
        | UiCommand::SetAdapterMode(_)
        | UiCommand::SetWidgetLayout(_)
        | UiCommand::ToggleAlwaysOnTop
        | UiCommand::ToggleLockPosition
        | UiCommand::ResetWidgetDefaults
        | UiCommand::QuitApplication => {
            let _ = shell_tx.try_send(cmd);
        }
        other => {
            runtime_for_sink.lock().handle_command(other);
        }
    });

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            apply_theme(initial_settings.app_theme, None, cx);

            let usage = runtime_for_pump.lock().initial_usage_data();
            let initial_history = runtime_for_pump.lock().initial_test_history();
            let initial_outages = runtime_for_pump.lock().initial_outages();

            let state = cx.new(move |_| {
                let mut st = AppState::new(initial_settings.clone(), sink.clone());
                st.usage_days = usage.days;
                st.usage_hourly = usage.hourly;
                st.usage_per_adapter = usage.per_adapter;
                st.usage_total_down = usage.total_down;
                st.usage_total_up = usage.total_up;
                st.test_history = initial_history;
                st.outage_log = initial_outages;
                if let Some(crash_view) = initial_crash.clone() {
                    st.set_banner(
                        BannerKind::Warning,
                        format!(
                            "Ditemukan catatan kendala sesi sebelumnya ({}). Buka Tentang untuk meninjau.",
                            crash_view.file_name
                        ),
                    );
                    st.last_crash = Some(crash_view);
                }
                st
            });

            // Open main dashboard window.
            let main_bounds = Bounds::centered(None, size(px(1140.), px(760.)), cx);
            let main_opts = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(main_bounds)),
                show: !start_minimized,
                ..Default::default()
            };
            let state_main = state.clone();
            gpui_kit::open_window(main_opts, cx, move |window, cx| {
                window.set_window_title(MAIN_TITLE);
                cx.new(|cx| DashboardView::new(state_main, window, cx))
            })
            .detach_and_log_err(cx);

            // Open floating widget window using layout size.
            let widget_open = std::rc::Rc::new(std::cell::Cell::new(false));
            if open_widget {
                let wcfg = &state.read(cx).settings.widget;
                open_floating_widget(
                    &state,
                    &widget_open,
                    wcfg.layout,
                    wcfg.show_header,
                    wcfg.show_sys_metrics,
                    cx,
                );
            }

            // Kick off initial background Network Info + Wi-Fi + Activity Log snapshots.
            {
                let rt = runtime_for_pump.lock();
                rt.handle_command(UiCommand::RefreshNetworkInfo);
                rt.handle_command(UiCommand::RefreshLogs);
            }

            // Pump runtime events, shell commands, widget geometry, and fullscreen auto-hide.
            let events_rx = runtime_for_pump.lock().events_rx.clone();
            let runtime_shell = Arc::clone(&runtime_for_pump);
            let state_pump = state.clone();
            let widget_flag = std::rc::Rc::clone(&widget_open);
            let mut widget_init_pending = open_widget;
            let mut last_topmost = state.read(cx).settings.widget.always_on_top;
            let mut last_layout = state.read(cx).settings.widget.layout;
            let mut last_show_header = state.read(cx).settings.widget.show_header;
            let mut last_show_sys = state.read(cx).settings.widget.show_sys_metrics;
            let mut last_corner = state.read(cx).settings.widget.corner;
            let mut last_click_through = {
                let wcfg = &state.read(cx).settings.widget;
                wcfg.lock_position && wcfg.click_through_when_locked
            };
            let mut hidden_for_fullscreen = false;
            let mut tick_counter: u32 = 0;
            let executor = cx.background_executor().clone();
            cx.spawn(async move |cx: &mut AsyncApp| loop {
                executor.timer(Duration::from_millis(80)).await;
                tick_counter = tick_counter.wrapping_add(1);
                let mut should_quit = false;

                cx.update(|cx| {
                    let (
                        desired_topmost,
                        desired_layout,
                        desired_header,
                        desired_sys,
                        desired_corner,
                        desired_click_through,
                        hide_fs,
                        locked_x,
                        locked_y,
                    ) = {
                        let st = state_pump.read(cx);
                        let wcfg = &st.settings.widget;
                        (
                            wcfg.always_on_top,
                            wcfg.layout,
                            wcfg.show_header,
                            wcfg.show_sys_metrics,
                            wcfg.corner,
                            wcfg.lock_position && wcfg.click_through_when_locked,
                            wcfg.hide_in_fullscreen,
                            wcfg.position.locked_x,
                            wcfg.position.locked_y,
                        )
                    };
                    if widget_init_pending && win32::find_window_by_title(WIDGET_TITLE).is_some() {
                        let (w, h) = desired_layout.window_size_with_options(desired_header, desired_sys);
                        win32::resize_window(WIDGET_TITLE, w, h);
                        win32::apply_widget_region(WIDGET_TITLE, w, h, desired_corner);
                        win32::set_click_through(WIDGET_TITLE, desired_click_through);
                        if let (Some(x), Some(y)) = (locked_x, locked_y) {
                            win32::move_window_to(WIDGET_TITLE, x, y);
                        } else {
                            win32::move_window_preset(WIDGET_TITLE, PositionPreset::NearTaskbar);
                        }
                        win32::set_topmost(WIDGET_TITLE, desired_topmost);
                        last_topmost = desired_topmost;
                        last_layout = desired_layout;
                        last_show_header = desired_header;
                        last_show_sys = desired_sys;
                        last_corner = desired_corner;
                        last_click_through = desired_click_through;
                        widget_init_pending = false;
                    } else if win32::find_window_by_title(WIDGET_TITLE).is_some() {
                        if desired_topmost != last_topmost {
                            win32::set_topmost(WIDGET_TITLE, desired_topmost);
                            last_topmost = desired_topmost;
                        }
                        if desired_click_through != last_click_through {
                            win32::set_click_through(WIDGET_TITLE, desired_click_through);
                            last_click_through = desired_click_through;
                        }
                        if desired_layout != last_layout
                            || desired_header != last_show_header
                            || desired_sys != last_show_sys
                            || desired_corner != last_corner
                        {
                            let (w, h) =
                                desired_layout.window_size_with_options(desired_header, desired_sys);
                            win32::resize_window(WIDGET_TITLE, w, h);
                            win32::apply_widget_region(WIDGET_TITLE, w, h, desired_corner);
                            last_layout = desired_layout;
                            last_show_header = desired_header;
                            last_show_sys = desired_sys;
                            last_corner = desired_corner;
                        }
                    }

                    // Check fullscreen apps about once per second so games/videos never get overlapped.
                    if hide_fs && tick_counter.is_multiple_of(12) && widget_flag.get() {
                        let fs_now = win32::is_fullscreen_other_app(MAIN_TITLE, WIDGET_TITLE);
                        if fs_now && !hidden_for_fullscreen {
                            win32::hide_window(WIDGET_TITLE);
                            hidden_for_fullscreen = true;
                        } else if !fs_now && hidden_for_fullscreen {
                            win32::show_window(WIDGET_TITLE);
                            win32::set_topmost(WIDGET_TITLE, desired_topmost);
                            hidden_for_fullscreen = false;
                        }
                    } else if !hide_fs && hidden_for_fullscreen && widget_flag.get() {
                        win32::show_window(WIDGET_TITLE);
                        hidden_for_fullscreen = false;
                    }

                    let mut changed = false;
                    while let Ok(evt) = events_rx.try_recv() {
                        changed = true;
                        state_pump.update(cx, |st, _| apply_event(st, evt));
                    }
                    if changed {
                        state_pump.update(cx, |_, cx| cx.notify());
                    }

                    while let Ok(cmd) = shell_rx.try_recv() {
                        match cmd {
                            UiCommand::ShowMainWindow => win32::show_window(MAIN_TITLE),
                            UiCommand::OpenMainPage(target) => {
                                state_pump.update(cx, |st, cx| {
                                    st.pending_nav = Some(target);
                                    cx.notify();
                                });
                                win32::show_window(MAIN_TITLE);
                            }
                            UiCommand::CloseMainWindowToTray => {
                                win32::hide_window(MAIN_TITLE);
                            }
                            UiCommand::ToggleWidgetWindow => {
                                if widget_flag.get() {
                                    persist_widget_pos(&state_pump, cx);
                                    win32::hide_window(WIDGET_TITLE);
                                    widget_flag.set(false);
                                    hidden_for_fullscreen = false;
                                } else if win32::find_window_by_title(WIDGET_TITLE).is_some() {
                                    win32::show_window(WIDGET_TITLE);
                                    win32::set_topmost(
                                        WIDGET_TITLE,
                                        state_pump.read(cx).settings.widget.always_on_top,
                                    );
                                    widget_flag.set(true);
                                    hidden_for_fullscreen = false;
                                } else {
                                    let (lay, hdr, sys) = {
                                        let wcfg = &state_pump.read(cx).settings.widget;
                                        (wcfg.layout, wcfg.show_header, wcfg.show_sys_metrics)
                                    };
                                    open_floating_widget(
                                        &state_pump,
                                        &widget_flag,
                                        lay,
                                        hdr,
                                        sys,
                                        cx,
                                    );
                                    widget_init_pending = true;
                                }
                            }
                            UiCommand::CloseWidgetWindow => {
                                persist_widget_pos(&state_pump, cx);
                                win32::hide_window(WIDGET_TITLE);
                                widget_flag.set(false);
                            }
                            UiCommand::BeginWidgetDrag => {
                                // Drag already completed synchronously in `sink`; persist final resting coordinates.
                                persist_widget_pos(&state_pump, cx);
                            }
                            UiCommand::OpenWidgetContextMenu => {
                                let st = state_pump.read(cx);
                                sync_tray_state(&st.settings, st.monitoring_paused);
                                tray::open_context_menu_at_cursor();
                            }
                            UiCommand::ResizeWidgetForLayout(lay) => {
                                let (hdr, sys, corner) = {
                                    let wcfg = &state_pump.read(cx).settings.widget;
                                    (wcfg.show_header, wcfg.show_sys_metrics, wcfg.corner)
                                };
                                let (w, h) = lay.window_size_with_options(hdr, sys);
                                win32::resize_window(WIDGET_TITLE, w, h);
                                win32::apply_widget_region(WIDGET_TITLE, w, h, corner);
                                last_layout = lay;
                                last_show_header = hdr;
                                last_show_sys = sys;
                                last_corner = corner;
                            }
                            UiCommand::MoveWidgetTo(preset) => {
                                if !widget_flag.get() {
                                    let (lay, hdr, sys) = {
                                        let wcfg = &state_pump.read(cx).settings.widget;
                                        (wcfg.layout, wcfg.show_header, wcfg.show_sys_metrics)
                                    };
                                    if win32::find_window_by_title(WIDGET_TITLE).is_some() {
                                        win32::show_window(WIDGET_TITLE);
                                    } else {
                                        open_floating_widget(
                                            &state_pump,
                                            &widget_flag,
                                            lay,
                                            hdr,
                                            sys,
                                            cx,
                                        );
                                    }
                                    widget_flag.set(true);
                                }
                                win32::move_window_preset(WIDGET_TITLE, preset);
                                persist_widget_pos(&state_pump, cx);
                            }
                            UiCommand::ApplyAlwaysOnTop(on) => {
                                win32::set_topmost(WIDGET_TITLE, on);
                                last_topmost = on;
                            }
                            UiCommand::TogglePauseMonitoring => {
                                let paused_now = state_pump.update(cx, |st, cx| {
                                    st.monitoring_paused = !st.monitoring_paused;
                                    cx.notify();
                                    st.monitoring_paused
                                });
                                runtime_shell.lock().set_paused(paused_now);
                            }
                            UiCommand::SetRefreshIntervalMs(ms) => {
                                state_pump.update(cx, |st, cx| {
                                    st.update_settings(cx, |s| s.widget.refresh_interval_ms = ms);
                                });
                            }
                            UiCommand::SetAdapterMode(mode) => {
                                state_pump.update(cx, |st, cx| {
                                    st.update_settings(cx, |s| s.monitoring.mode = mode);
                                });
                            }
                            UiCommand::SetWidgetLayout(lay) => {
                                let (hdr, corner) = state_pump.update(cx, |st, cx| {
                                    st.update_settings(cx, |s| s.widget.layout = lay);
                                    (st.settings.widget.show_header, st.settings.widget.corner)
                                });
                                let (w, h) = lay.window_size_with_header(hdr);
                                win32::resize_window(WIDGET_TITLE, w, h);
                                win32::apply_widget_region(WIDGET_TITLE, w, h, corner);
                                last_layout = lay;
                                last_show_header = hdr;
                                last_corner = corner;
                            }
                            UiCommand::ToggleAlwaysOnTop => {
                                let next = state_pump.update(cx, |st, cx| {
                                    let v = !st.settings.widget.always_on_top;
                                    st.update_settings(cx, |s| s.widget.always_on_top = v);
                                    v
                                });
                                win32::set_topmost(WIDGET_TITLE, next);
                                last_topmost = next;
                            }
                            UiCommand::ToggleLockPosition => {
                                state_pump.update(cx, |st, cx| {
                                    let v = !st.settings.widget.lock_position;
                                    st.update_settings(cx, |s| s.widget.lock_position = v);
                                });
                            }
                            UiCommand::ResetWidgetDefaults => {
                                let (hdr, corner) = state_pump.update(cx, |st, cx| {
                                    st.update_settings(cx, |s| s.reset_widget_settings());
                                    (st.settings.widget.show_header, st.settings.widget.corner)
                                });
                                let (w, h) = WidgetLayout::default().window_size_with_header(hdr);
                                win32::resize_window(WIDGET_TITLE, w, h);
                                win32::apply_widget_region(WIDGET_TITLE, w, h, corner);
                                win32::move_window_preset(WIDGET_TITLE, PositionPreset::NearTaskbar);
                                win32::set_topmost(WIDGET_TITLE, true);
                                last_topmost = true;
                                last_layout = WidgetLayout::default();
                                last_show_header = hdr;
                                last_corner = corner;
                            }
                            UiCommand::QuitApplication => {
                                persist_widget_pos(&state_pump, cx);
                                should_quit = true;
                            }
                            _ => {}
                        }
                    }

                    let st_now = state_pump.read(cx);
                    sync_tray_state(&st_now.settings, st_now.monitoring_paused);

                    if should_quit {
                        cx.quit();
                    }
                });

                if should_quit {
                    break;
                }
            })
            .detach();
        });

    runtime_for_shutdown.lock().shutdown();
    Ok(())
}

fn persist_widget_pos(state: &gpui_kit::Entity<AppState>, cx: &mut gpui_kit::App) {
    if let Some((x, y, _, _)) = win32::get_window_rect(WIDGET_TITLE) {
        state.update(cx, |st, cx| {
            st.update_settings(cx, |s| {
                s.widget.position.locked_x = Some(x);
                s.widget.position.locked_y = Some(y);
            });
        });
    }
}

fn sync_tray_state(settings: &speed_network_watch_core::settings::AppSettings, paused: bool) {
    use speed_network_watch_core::selection::AdapterMode;
    let layout_idx = WidgetLayout::ALL
        .iter()
        .position(|&l| l == settings.widget.layout)
        .unwrap_or(0) as u8;
    tray::update_menu_state(tray::TrayMenuState {
        always_on_top: settings.widget.always_on_top,
        lock_position: settings.widget.lock_position,
        paused,
        refresh_ms: settings.widget.refresh_interval_ms,
        auto_adapter: settings.monitoring.mode == AdapterMode::Auto,
        all_adapters: settings.monitoring.mode == AdapterMode::All,
        widget_layout_idx: layout_idx,
        language: settings.language,
    });
}

fn open_floating_widget(
    state: &gpui_kit::Entity<AppState>,
    widget_open: &std::rc::Rc<std::cell::Cell<bool>>,
    layout: WidgetLayout,
    show_header: bool,
    show_sys_metrics: bool,
    cx: &mut gpui_kit::App,
) {
    let (w, h) = layout.window_size_with_options(show_header, show_sys_metrics);
    let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        kind: WindowKind::PopUp,
        ..Default::default()
    };
    let st = state.clone();
    widget_open.set(true);
    gpui_kit::open_window(opts, cx, move |window, cx| {
        window.set_window_title(WIDGET_TITLE);
        cx.new(|cx| FloatingWidgetView::new(st, cx))
    })
    .detach_and_log_err(cx);
}

fn apply_event(st: &mut AppState, evt: RuntimeEvent) {
    match evt {
        RuntimeEvent::Tick {
            download_bps,
            upload_bps,
            interval_ms,
            mode_used,
            selected_summary,
            fell_back,
            adapters,
            usage_days,
            usage_hourly,
            usage_per_adapter,
            usage_total_down,
            usage_total_up,
            quota_alert_percent,
        } => {
            st.tick.download_bps = download_bps;
            st.tick.upload_bps = upload_bps;
            st.set_mode_label(mode_used);
            st.tick.selected_summary = selected_summary;
            st.tick.fell_back = fell_back;
            st.tick.sample_count = st.tick.sample_count.saturating_add(1);
            st.push_speed_sample(download_bps, upload_bps, interval_ms);
            st.adapters = adapters;
            st.usage_days = usage_days;
            st.usage_hourly = usage_hourly;
            st.usage_per_adapter = usage_per_adapter;
            st.usage_total_down = usage_total_down;
            st.usage_total_up = usage_total_up;
            if let Some(pct) = quota_alert_percent {
                st.set_banner(
                    BannerKind::Warning,
                    format!("Pengingat kuota: pemakaian sudah mencapai {pct}% dari batas bulanan."),
                );
            }
        }
        RuntimeEvent::NetworkInfo {
            info,
            wifi,
            wifi_note,
        } => {
            st.network_info = info;
            st.wifi = wifi;
            st.wifi_note = wifi_note;
        }
        RuntimeEvent::PingFinished(p) => {
            st.ping_running = false;
            st.ping_result = Some(p);
        }
        RuntimeEvent::TracerouteFinished(res) => {
            st.trace_running = false;
            match res {
                Ok(hops) => st.trace_hops = hops,
                Err(err) => st.set_banner(BannerKind::Error, format!("Lacak rute gagal: {err}")),
            }
        }
        RuntimeEvent::DnsBenchFinished(list) => {
            st.dns_running = false;
            st.dns_results = list;
        }
        RuntimeEvent::HealthCheckFinished { verdict, outages } => {
            st.health_running = false;
            st.health_verdict = Some(verdict);
            st.outage_log = outages;
        }
        RuntimeEvent::ConnectionsUpdated(list) => {
            st.connections_loading = false;
            st.connections = list;
        }
        RuntimeEvent::LanDevicesUpdated(list) => {
            st.lan_scanning = false;
            st.lan_devices = list;
        }
        RuntimeEvent::NearbyWifiUpdated(list) => {
            st.wifi_scanning = false;
            st.nearby_wifi = list;
        }
        RuntimeEvent::SysMetricsUpdated {
            cpu_percent,
            ram_percent,
        } => {
            st.cpu_percent = cpu_percent;
            st.ram_percent = ram_percent;
        }
        RuntimeEvent::ProcessesUpdated {
            rows,
            total_mem,
            used_mem,
        } => {
            st.processes = rows;
            st.process_mem = (total_mem, used_mem);
        }
        RuntimeEvent::SpeedTestProgress(p) => st.record_speedtest_progress(p),
        RuntimeEvent::SpeedTestFinished(res) => st.record_speedtest_finished(res),
        RuntimeEvent::LogsUpdated(entries) => {
            st.log_entries = entries;
        }
        RuntimeEvent::UsageCleared => {
            st.usage_days.clear();
            st.usage_hourly.clear();
            st.usage_per_adapter.clear();
            st.usage_total_down = 0;
            st.usage_total_up = 0;
            st.set_banner(BannerKind::Info, "Riwayat pemakaian berhasil dihapus.");
        }
        RuntimeEvent::TestHistoryCleared => {
            st.test_history.clear();
            st.last_result = None;
            st.set_banner(BannerKind::Info, "Riwayat tes berhasil dihapus.");
        }
        RuntimeEvent::CrashReportsCleared => {
            st.last_crash = None;
            st.set_banner(BannerKind::Info, "Laporan kendala lokal berhasil dihapus.");
        }
        RuntimeEvent::Banner { text, is_error } => {
            st.set_banner(
                if is_error {
                    BannerKind::Error
                } else {
                    BannerKind::Info
                },
                text,
            );
        }
    }
}
