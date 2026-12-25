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
use speed_network_watch_core::settings::{
    AppSkin, PositionPreset, WidgetCorner, WidgetLayout, WIDGET_COLOR_PRESETS,
};
use speed_network_watch_core::wifi_qr::wifi_qr_payload;
use speed_network_watch_services::config::{resolve_config_dir, resolve_logs_dir};
use speed_network_watch_services::settings_store;
use speed_network_watch_ui::dashboard::DashboardView;
use speed_network_watch_ui::events::{IconTarget, UiCommand};
use speed_network_watch_ui::state::{AppState, BannerKind, CrashReportView};
use speed_network_watch_ui::widget::FloatingWidgetView;
use speed_network_watch_ui::{apply_skin, apply_theme};
use zeroize::Zeroize;

use crate::cli::CliArgs;
use crate::runtime::{
    run_self_test, stream_status_json, wifi_security_from_auth, AppRuntime, RuntimeEvent,
};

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

    if args.status_json {
        stream_status_json(&config_dir, args.interval_ms).map_err(anyhow::Error::msg)?;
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

    let shell_tx_for_sink = shell_tx.clone();
    let state_scale_slot = Arc::new(std::sync::atomic::AtomicU8::new(
        initial_settings.widget.scale_percent.clamp(70, 150),
    ));
    let allow_overlap_slot = Arc::new(std::sync::atomic::AtomicBool::new(
        initial_settings.allow_taskbar_overlap || initial_settings.taskbar_dock,
    ));
    let scale_slot_for_sink = Arc::clone(&state_scale_slot);
    let scale_slot_for_pump = Arc::clone(&state_scale_slot);
    let overlap_slot_for_sink = Arc::clone(&allow_overlap_slot);
    let overlap_slot_for_pump = Arc::clone(&allow_overlap_slot);

    let sink = Arc::new(move |cmd: UiCommand| match cmd {
        UiCommand::BeginWidgetDrag => {
            // Run pointer drag strictly off the GPUI UI thread to prevent `RefCell` re-entrancy
            // while still starting instantaneously with zero 80 ms channel lag.
            let tx_done = shell_tx_for_sink.clone();
            let allow_overlap = overlap_slot_for_sink.load(std::sync::atomic::Ordering::Acquire);
            let _ = std::thread::Builder::new()
                .name("snw-drag".to_owned())
                .spawn(move || {
                    win32::begin_drag(WIDGET_TITLE, allow_overlap);
                    let _ = tx_done.try_send(UiCommand::PersistWidgetPos);
                });
        }
        UiCommand::BeginWidgetResize => {
            let tx_scale = shell_tx_for_sink.clone();
            let start_pct = scale_slot_for_sink.load(std::sync::atomic::Ordering::Acquire);
            let _ = std::thread::Builder::new()
                .name("snw-resize".to_owned())
                .spawn(move || {
                    win32::begin_resize_scale(WIDGET_TITLE, start_pct, |next| {
                        let _ = tx_scale.try_send(UiCommand::SetWidgetScale(next));
                    });
                });
        }
        UiCommand::ShowMainWindow
        | UiCommand::OpenMainPage(_)
        | UiCommand::CloseMainWindowToTray
        | UiCommand::ToggleWidgetWindow
        | UiCommand::CloseWidgetWindow
        | UiCommand::PersistWidgetPos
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
        | UiCommand::RefreshSavedWifiProfiles
        | UiCommand::HideWifiPassword { .. }
        | UiCommand::RunMultiPing(_)
        | UiCommand::CopyLocalIp
        | UiCommand::CheckForUpdates
        | UiCommand::ClearCustomIcon(_)
        | UiCommand::ApplyThemeIconPack(_)
        | UiCommand::ApplyProfile(_)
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
            let (initial_shapes, initial_themes, initial_asset_errors) =
                runtime_for_pump.lock().load_initial_custom_assets();
            apply_initial_appearance(&initial_settings, &initial_themes, cx);

            let usage = runtime_for_pump.lock().initial_usage_data();
            let initial_history = runtime_for_pump.lock().initial_test_history();
            let initial_outages = runtime_for_pump.lock().initial_outages();
            runtime_for_pump.lock().set_main_visible(!start_minimized);

            let state = cx.new(move |_| {
                let mut st = AppState::new(initial_settings.clone(), sink.clone());
                st.usage_days = usage.days;
                st.usage_hourly = usage.hourly;
                st.usage_per_adapter = usage.per_adapter;
                st.usage_total_down = usage.total_down;
                st.usage_total_up = usage.total_up;
                st.test_history = initial_history;
                st.outage_log = initial_outages;
                st.custom_shapes = initial_shapes;
                st.custom_themes = initial_themes;
                st.custom_asset_errors = initial_asset_errors;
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

            // Open floating widget window using exact scaled size.
            let widget_open = std::rc::Rc::new(std::cell::Cell::new(false));
            if open_widget {
                let (w, h, _, _) = resolve_widget_geometry(state.read(cx));
                open_floating_widget(&state, &widget_open, w, h, cx);
            }

            // Kick off initial background Network Info + Wi-Fi + Activity Log snapshots.
            {
                let rt = runtime_for_pump.lock();
                rt.handle_command(UiCommand::RefreshNetworkInfo);
                rt.handle_command(UiCommand::RefreshLogs);
            }

            // Pump runtime events, shell commands, widget geometry, and fullscreen auto-hide.
            // CRITICAL: execute every Win32 HWND operation strictly OUTSIDE `cx.update(...)` so
            // synchronous `WM_MOVE`/`WM_SIZE`/`WM_WINDOWPOSCHANGED` messages never re-enter GPUI
            // while `RefCell<App>` is mutably borrowed.
            let events_rx = runtime_for_pump.lock().events_rx.clone();
            let runtime_shell = Arc::clone(&runtime_for_pump);
            let state_pump = state.clone();
            let widget_flag = std::rc::Rc::clone(&widget_open);
            let mut widget_init_pending = open_widget;
            let mut main_hidden_to_tray = start_minimized;
            let init_w = &state.read(cx).settings.widget;
            let mut last_topmost = init_w.always_on_top;
            let mut last_layout = init_w.layout;
            let mut last_show_header = init_w.show_header;
            let mut last_show_sys = init_w.show_sys_metrics;
            let mut last_sparkline = init_w.sparkline;
            let mut last_scale = init_w.scale_percent;
            let mut last_corner = init_w.corner;
            let mut last_custom_shape_id = init_w.custom_shape_id.clone();
            let mut last_custom_radius: Option<f32> = None;
            let mut last_click_through = init_w.lock_position && init_w.click_through_when_locked;
            let mut hidden_for_fullscreen = false;
            let mut tick_counter: u32 = 0;
            let executor = cx.background_executor().clone();
            cx.spawn(async move |cx: &mut AsyncApp| loop {
                let wait_ms = if main_hidden_to_tray && !widget_flag.get() {
                    320
                } else {
                    80
                };
                executor.timer(Duration::from_millis(wait_ms)).await;
                tick_counter = tick_counter.wrapping_add(1);
                let mut should_quit = false;
                let mut win_ops: Vec<Win32Op> = Vec::new();
                let widget_hwnd_exists = win32::find_window_by_title(WIDGET_TITLE).is_some();
                if tick_counter.is_multiple_of(8) && !main_hidden_to_tray {
                    if !win32::is_window_visible(MAIN_TITLE) {
                        runtime_shell.lock().set_main_visible(false);
                    } else {
                        runtime_shell.lock().set_main_visible(true);
                    }
                }
                let main_visible_now = !main_hidden_to_tray;
                let check_fullscreen = tick_counter.is_multiple_of(12) && widget_flag.get();
                let fs_now = if check_fullscreen {
                    win32::is_fullscreen_other_app(MAIN_TITLE, WIDGET_TITLE)
                } else {
                    hidden_for_fullscreen
                };

                cx.update(|cx| {
                    let (
                        desired_topmost,
                        desired_layout,
                        desired_header,
                        desired_sys,
                        desired_sparkline,
                        desired_scale,
                        desired_corner,
                        desired_custom_shape_id,
                        desired_click_through,
                        hide_fs,
                        allow_overlap,
                        taskbar_dock,
                        locked_x,
                        locked_y,
                        geo_w,
                        geo_h,
                        geo_radius,
                    ) = {
                        let st = state_pump.read(cx);
                        let wcfg = &st.settings.widget;
                        let (gw, gh, _, gr) = resolve_widget_geometry(st);
                        (
                            wcfg.always_on_top,
                            wcfg.layout,
                            wcfg.show_header,
                            wcfg.show_sys_metrics,
                            wcfg.sparkline,
                            wcfg.scale_percent.clamp(70, 150),
                            wcfg.corner,
                            wcfg.custom_shape_id.clone(),
                            wcfg.lock_position && wcfg.click_through_when_locked,
                            wcfg.hide_in_fullscreen,
                            st.settings.allow_taskbar_overlap || st.settings.taskbar_dock,
                            st.settings.taskbar_dock,
                            wcfg.position.locked_x,
                            wcfg.position.locked_y,
                            gw,
                            gh,
                            gr,
                        )
                    };
                    scale_slot_for_pump.store(desired_scale, std::sync::atomic::Ordering::Release);
                    overlap_slot_for_pump.store(allow_overlap, std::sync::atomic::Ordering::Release);

                    if widget_init_pending && widget_hwnd_exists {
                        win_ops.push(Win32Op::ResizeAndRegion {
                            w: geo_w,
                            h: geo_h,
                            corner: desired_corner,
                            custom_radius_px: geo_radius,
                        });
                        win_ops.push(Win32Op::ClickThrough(desired_click_through));
                        if let (Some(x), Some(y)) = (locked_x, locked_y) {
                            win_ops.push(Win32Op::MoveTo {
                                x,
                                y,
                                allow_overlap,
                            });
                        } else if taskbar_dock {
                            win_ops.push(Win32Op::SnapToTaskbar);
                        } else {
                            let topo = win32::monitor_topology_key();
                            let anchored = state_pump.read(cx).settings.monitor_anchors.by_topology.get(&topo).copied();
                            if let Some(a) = anchored {
                                win_ops.push(Win32Op::MoveTo {
                                    x: a.x,
                                    y: a.y,
                                    allow_overlap,
                                });
                            } else {
                                win_ops.push(Win32Op::MovePreset {
                                    preset: PositionPreset::NearTaskbar,
                                    allow_overlap,
                                });
                            }
                        }
                        win_ops.push(Win32Op::Topmost(desired_topmost));
                        last_topmost = desired_topmost;
                        last_layout = desired_layout;
                        last_show_header = desired_header;
                        last_show_sys = desired_sys;
                        last_sparkline = desired_sparkline;
                        last_scale = desired_scale;
                        last_corner = desired_corner;
                        last_custom_shape_id = desired_custom_shape_id;
                        last_custom_radius = geo_radius;
                        last_click_through = desired_click_through;
                        widget_init_pending = false;
                    } else if widget_hwnd_exists {
                        if desired_topmost != last_topmost {
                            win_ops.push(Win32Op::Topmost(desired_topmost));
                            last_topmost = desired_topmost;
                        } else if desired_topmost
                            && tick_counter.is_multiple_of(4)
                            && !hidden_for_fullscreen
                            && widget_flag.get()
                        {
                            // Lightweight safety net (~320 ms): raises only if an overlapping window sits above us.
                            // Primary instant response is handled by `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` in `tray.rs`.
                            win_ops.push(Win32Op::EnsureTopmost);
                        }
                        if desired_click_through != last_click_through {
                            win_ops.push(Win32Op::ClickThrough(desired_click_through));
                            last_click_through = desired_click_through;
                        }
                        if desired_layout != last_layout
                            || desired_header != last_show_header
                            || desired_sys != last_show_sys
                            || desired_sparkline != last_sparkline
                            || desired_scale != last_scale
                            || desired_corner != last_corner
                            || desired_custom_shape_id != last_custom_shape_id
                            || geo_radius != last_custom_radius
                        {
                            win_ops.push(Win32Op::ResizeAndRegion {
                                w: geo_w,
                                h: geo_h,
                                corner: desired_corner,
                                custom_radius_px: geo_radius,
                            });
                            last_layout = desired_layout;
                            last_show_header = desired_header;
                            last_show_sys = desired_sys;
                            last_sparkline = desired_sparkline;
                            last_scale = desired_scale;
                            last_corner = desired_corner;
                            last_custom_shape_id = desired_custom_shape_id;
                            last_custom_radius = geo_radius;
                        }
                    }

                    // Check true fullscreen apps about once per second so games/videos never get overlapped.
                    if hide_fs && check_fullscreen {
                        if fs_now && !hidden_for_fullscreen {
                            win_ops.push(Win32Op::Hide(WIDGET_TITLE));
                            hidden_for_fullscreen = true;
                            win32::set_fullscreen_hidden(true);
                        } else if !fs_now && hidden_for_fullscreen {
                            hidden_for_fullscreen = false;
                            win32::set_fullscreen_hidden(false);
                            win_ops.push(Win32Op::ShowWidget);
                            win_ops.push(Win32Op::Topmost(desired_topmost));
                        }
                    } else if !hide_fs && hidden_for_fullscreen && widget_flag.get() {
                        hidden_for_fullscreen = false;
                        win32::set_fullscreen_hidden(false);
                        win_ops.push(Win32Op::ShowWidget);
                        win_ops.push(Win32Op::Topmost(desired_topmost));
                    }

                    let mut changed = false;
                    let mut force_notify = false;
                    let mut reapply_custom_skin = false;
                    while let Ok(evt) = events_rx.try_recv() {
                        changed = true;
                        if matches!(
                            evt,
                            RuntimeEvent::Tick {
                                quota_alert_percent: Some(_),
                                ..
                            } | RuntimeEvent::Banner { .. }
                        ) {
                            force_notify = true;
                        }
                        if matches!(evt, RuntimeEvent::CustomAssetsLoaded { .. }) {
                            reapply_custom_skin = true;
                        }
                        let rescan_after_location = matches!(
                            &evt,
                            RuntimeEvent::LocationAccessResult {
                                allowed: true,
                                error: None
                            }
                        );
                        let reapply_picked_theme = matches!(
                            &evt,
                            RuntimeEvent::CustomIconPicked {
                                target: IconTarget::ThemeLogo
                                    | IconTarget::ThemeDownload
                                    | IconTarget::ThemeUpload
                                    | IconTarget::AppLogo,
                                ..
                            }
                        );
                        let market_applied = matches!(&evt, RuntimeEvent::MarketAssetApplied { .. });
                        let market_info = match &evt {
                            RuntimeEvent::MarketAssetApplied {
                                is_theme,
                                asset_id,
                                ..
                            } => Some((*is_theme, asset_id.clone())),
                            _ => None,
                        };
                        state_pump.update(cx, |st, _| apply_event(st, evt));
                        if reapply_picked_theme {
                            reapply_custom_skin = true;
                        }
                        if let Some((is_theme, asset_id)) = market_info {
                            if is_theme {
                                let custom = state_pump.update(cx, |st, cx| {
                                    st.settings.app_skin = AppSkin::Custom;
                                    st.settings.custom_theme_id = Some(asset_id.clone());
                                    let found = st
                                        .custom_themes
                                        .iter()
                                        .find(|t| t.id == asset_id)
                                        .cloned();
                                    cx.notify();
                                    found
                                });
                                apply_skin(AppSkin::Custom, custom.as_ref(), None, cx);
                            } else {
                                let (w, h, corner, radius) = state_pump.update(cx, |st, cx| {
                                    st.settings.widget.layout = WidgetLayout::Custom;
                                    st.settings.widget.custom_shape_id = Some(asset_id.clone());
                                    let geo = resolve_widget_geometry(st);
                                    cx.notify();
                                    geo
                                });
                                win_ops.push(Win32Op::ResizeAndRegion {
                                    w,
                                    h,
                                    corner,
                                    custom_radius_px: radius,
                                });
                                last_layout = WidgetLayout::Custom;
                                last_custom_shape_id = Some(asset_id);
                                last_custom_radius = radius;
                            }
                        }
                        if market_applied {
                            force_notify = true;
                        }
                        if rescan_after_location {
                            runtime_shell.lock().handle_command(UiCommand::ScanNearbyWifi);
                        }
                    }
                    if reapply_custom_skin {
                        let (skin, custom) = {
                            let st = state_pump.read(cx);
                            (st.settings.app_skin, active_custom_theme(st))
                        };
                        if skin == AppSkin::Custom {
                            apply_skin(skin, custom.as_ref(), None, cx);
                        }
                    }
                    if changed && (main_visible_now || widget_flag.get() || force_notify) {
                        state_pump.update(cx, |_, cx| cx.notify());
                    }

                    while let Ok(cmd) = shell_rx.try_recv() {
                        match cmd {
                            UiCommand::ShowMainWindow => {
                                main_hidden_to_tray = false;
                                runtime_shell.lock().set_main_visible(true);
                                win_ops.push(Win32Op::Show(MAIN_TITLE));
                            }
                            UiCommand::OpenMainPage(target) => {
                                main_hidden_to_tray = false;
                                runtime_shell.lock().set_main_visible(true);
                                state_pump.update(cx, |st, cx| {
                                    st.pending_nav = Some(target);
                                    cx.notify();
                                });
                                win_ops.push(Win32Op::Show(MAIN_TITLE));
                            }
                            UiCommand::CloseMainWindowToTray => {
                                main_hidden_to_tray = true;
                                runtime_shell.lock().set_main_visible(false);
                                win_ops.push(Win32Op::Hide(MAIN_TITLE));
                                win_ops.push(Win32Op::TrimWorkingSet);
                            }
                            UiCommand::ToggleWidgetWindow => {
                                if widget_flag.get() {
                                    win_ops.push(Win32Op::PersistPos);
                                    win_ops.push(Win32Op::Hide(WIDGET_TITLE));
                                    widget_flag.set(false);
                                    hidden_for_fullscreen = false;
                                    win32::set_fullscreen_hidden(false);
                                } else if widget_hwnd_exists {
                                    hidden_for_fullscreen = false;
                                    win32::set_fullscreen_hidden(false);
                                    win_ops.push(Win32Op::ShowWidget);
                                    win_ops.push(Win32Op::Topmost(
                                        state_pump.read(cx).settings.widget.always_on_top,
                                    ));
                                    widget_flag.set(true);
                                } else {
                                    let (w, h, _, _) = resolve_widget_geometry(state_pump.read(cx));
                                    open_floating_widget(&state_pump, &widget_flag, w, h, cx);
                                    widget_init_pending = true;
                                }
                            }
                            UiCommand::CloseWidgetWindow => {
                                win_ops.push(Win32Op::PersistPos);
                                win_ops.push(Win32Op::Hide(WIDGET_TITLE));
                                widget_flag.set(false);
                            }
                            UiCommand::BeginWidgetDrag | UiCommand::PersistWidgetPos => {
                                win_ops.push(Win32Op::PersistPos);
                            }
                            UiCommand::OpenWidgetContextMenu => {
                                let st = state_pump.read(cx);
                                sync_tray_state(&st.settings, st.monitoring_paused);
                                win_ops.push(Win32Op::OpenMenu);
                            }
                            UiCommand::ResizeWidgetForLayout(lay) => {
                                let (w, h, corner, radius, hdr, sys, sp, sc, shape_id) = {
                                    let st = state_pump.read(cx);
                                    let wcfg = &st.settings.widget;
                                    let (w, h, corner, radius) =
                                        geometry_for_layout(st, lay, wcfg.scale_percent);
                                    (
                                        w,
                                        h,
                                        corner,
                                        radius,
                                        wcfg.show_header,
                                        wcfg.show_sys_metrics,
                                        wcfg.sparkline,
                                        wcfg.scale_percent.clamp(70, 150),
                                        wcfg.custom_shape_id.clone(),
                                    )
                                };
                                win_ops.push(Win32Op::ResizeAndRegion {
                                    w,
                                    h,
                                    corner,
                                    custom_radius_px: radius,
                                });
                                last_layout = lay;
                                last_show_header = hdr;
                                last_show_sys = sys;
                                last_sparkline = sp;
                                last_scale = sc;
                                last_corner = corner;
                                last_custom_shape_id = shape_id;
                                last_custom_radius = radius;
                            }
                            UiCommand::SetWidgetScale(pct) => {
                                let clamped = pct.clamp(70, 150);
                                let (w, h, corner, radius) = state_pump.update(cx, |st, cx| {
                                    st.update_settings(cx, |s| {
                                        s.widget.scale_percent = clamped;
                                    });
                                    resolve_widget_geometry(st)
                                });
                                win_ops.push(Win32Op::ResizeAndRegion {
                                    w,
                                    h,
                                    corner,
                                    custom_radius_px: radius,
                                });
                                last_scale = clamped;
                                last_custom_radius = radius;
                            }
                            UiCommand::SetWidgetColorPreset(name) => {
                                state_pump.update(cx, |st, cx| {
                                    st.update_settings(cx, |s| {
                                        s.widget.colors.apply_preset(&name);
                                    });
                                });
                            }
                            UiCommand::SetAppTheme(mode) => {
                                state_pump.update(cx, |st, cx| {
                                    st.update_settings(cx, |s| {
                                        s.app_theme = mode;
                                        s.app_skin = match mode {
                                            speed_network_watch_core::settings::ThemeMode::Light => {
                                                AppSkin::Paper
                                            }
                                            _ => AppSkin::Graphite,
                                        };
                                    });
                                });
                                apply_theme(mode, None, cx);
                            }
                            UiCommand::SetAppSkin(skin) => {
                                let custom = state_pump.update(cx, |st, cx| {
                                    st.update_settings(cx, |s| {
                                        s.app_skin = skin;
                                    });
                                    active_custom_theme(st)
                                });
                                apply_skin(skin, custom.as_ref(), None, cx);
                                state_pump.update(cx, |_, cx| cx.notify());
                            }
                            UiCommand::SelectCustomTheme(id) => {
                                let (skin, custom) = state_pump.update(cx, |st, cx| {
                                    let trimmed = id.trim().to_owned();
                                    let found = st
                                        .custom_themes
                                        .iter()
                                        .find(|t| t.id == trimmed)
                                        .cloned();
                                    let next_skin = if found.is_some() {
                                        AppSkin::Custom
                                    } else {
                                        st.settings.app_skin
                                    };
                                    st.update_settings(cx, |s| {
                                        s.custom_theme_id = if trimmed.is_empty() {
                                            None
                                        } else {
                                            Some(trimmed)
                                        };
                                        s.app_skin = next_skin;
                                    });
                                    (next_skin, found)
                                });
                                apply_skin(skin, custom.as_ref(), None, cx);
                                state_pump.update(cx, |_, cx| cx.notify());
                            }
                            UiCommand::SelectCustomShape(id) => {
                                let (w, h, corner, radius, shape_id) =
                                    state_pump.update(cx, |st, cx| {
                                        let trimmed = id.trim().to_owned();
                                        st.update_settings(cx, |s| {
                                            s.widget.custom_shape_id = if trimmed.is_empty() {
                                                None
                                            } else {
                                                Some(trimmed.clone())
                                            };
                                            s.widget.layout = WidgetLayout::Custom;
                                        });
                                        let (w, h, corner, radius) = resolve_widget_geometry(st);
                                        (w, h, corner, radius, st.settings.widget.custom_shape_id.clone())
                                    });
                                win_ops.push(Win32Op::ResizeAndRegion {
                                    w,
                                    h,
                                    corner,
                                    custom_radius_px: radius,
                                });
                                last_layout = WidgetLayout::Custom;
                                last_custom_shape_id = shape_id;
                                last_custom_radius = radius;
                            }
                            UiCommand::MoveWidgetTo(preset) => {
                                if !widget_flag.get() {
                                    hidden_for_fullscreen = false;
                                    win32::set_fullscreen_hidden(false);
                                    if widget_hwnd_exists {
                                        win_ops.push(Win32Op::ShowWidget);
                                    } else {
                                        let (w, h, _, _) =
                                            resolve_widget_geometry(state_pump.read(cx));
                                        open_floating_widget(&state_pump, &widget_flag, w, h, cx);
                                    }
                                    widget_flag.set(true);
                                }
                                let allow_overlap = {
                                    let st = state_pump.read(cx);
                                    st.settings.allow_taskbar_overlap || st.settings.taskbar_dock
                                };
                                win_ops.push(Win32Op::MovePreset {
                                    preset,
                                    allow_overlap,
                                });
                                win_ops.push(Win32Op::PersistPos);
                            }
                            UiCommand::SnapWidgetToTaskbar => {
                                if !widget_flag.get() {
                                    hidden_for_fullscreen = false;
                                    win32::set_fullscreen_hidden(false);
                                    if widget_hwnd_exists {
                                        win_ops.push(Win32Op::ShowWidget);
                                    } else {
                                        let (w, h, _, _) =
                                            resolve_widget_geometry(state_pump.read(cx));
                                        open_floating_widget(&state_pump, &widget_flag, w, h, cx);
                                    }
                                    widget_flag.set(true);
                                }
                                state_pump.update(cx, |st, cx| {
                                    st.update_settings(cx, |s| {
                                        s.allow_taskbar_overlap = true;
                                        s.taskbar_dock = true;
                                        s.widget.always_on_top = true;
                                    });
                                });
                                overlap_slot_for_pump
                                    .store(true, std::sync::atomic::Ordering::Release);
                                win_ops.push(Win32Op::SnapToTaskbar);
                                win_ops.push(Win32Op::PersistPos);
                                last_topmost = true;
                            }
                            UiCommand::ToggleAllowTaskbarOverlap(on) => {
                                state_pump.update(cx, |st, cx| {
                                    st.update_settings(cx, |s| {
                                        s.allow_taskbar_overlap = on;
                                        if !on {
                                            s.taskbar_dock = false;
                                        }
                                    });
                                });
                                overlap_slot_for_pump
                                    .store(on, std::sync::atomic::Ordering::Release);
                            }
                            UiCommand::ApplyAlwaysOnTop(on) => {
                                win_ops.push(Win32Op::Topmost(on));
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
                                let (w, h, corner, radius, hdr, sys, sp, sc, shape_id) =
                                    state_pump.update(cx, |st, cx| {
                                        st.update_settings(cx, |s| s.widget.layout = lay);
                                        let (w, h, corner, radius) = resolve_widget_geometry(st);
                                        let wc = &st.settings.widget;
                                        (
                                            w,
                                            h,
                                            corner,
                                            radius,
                                            wc.show_header,
                                            wc.show_sys_metrics,
                                            wc.sparkline,
                                            wc.scale_percent.clamp(70, 150),
                                            wc.custom_shape_id.clone(),
                                        )
                                    });
                                win_ops.push(Win32Op::ResizeAndRegion {
                                    w,
                                    h,
                                    corner,
                                    custom_radius_px: radius,
                                });
                                last_layout = lay;
                                last_show_header = hdr;
                                last_show_sys = sys;
                                last_sparkline = sp;
                                last_scale = sc;
                                last_corner = corner;
                                last_custom_shape_id = shape_id;
                                last_custom_radius = radius;
                            }
                            UiCommand::ToggleAlwaysOnTop => {
                                let next = state_pump.update(cx, |st, cx| {
                                    let v = !st.settings.widget.always_on_top;
                                    st.update_settings(cx, |s| s.widget.always_on_top = v);
                                    v
                                });
                                win_ops.push(Win32Op::Topmost(next));
                                last_topmost = next;
                            }
                            UiCommand::ToggleLockPosition => {
                                state_pump.update(cx, |st, cx| {
                                    let v = !st.settings.widget.lock_position;
                                    st.update_settings(cx, |s| s.widget.lock_position = v);
                                });
                            }
                            UiCommand::CycleWidgetLayout => {
                                let (lay, w, h, corner, radius) =
                                    state_pump.update(cx, |st, cx| {
                                        let idx = WidgetLayout::ALL
                                            .iter()
                                            .position(|&l| l == st.settings.widget.layout)
                                            .unwrap_or(0);
                                        let next =
                                            WidgetLayout::ALL[(idx + 1) % WidgetLayout::ALL.len()];
                                        st.update_settings(cx, |s| s.widget.layout = next);
                                        let (w, h, corner, radius) = resolve_widget_geometry(st);
                                        (next, w, h, corner, radius)
                                    });
                                win_ops.push(Win32Op::ResizeAndRegion {
                                    w,
                                    h,
                                    corner,
                                    custom_radius_px: radius,
                                });
                                last_layout = lay;
                                last_corner = corner;
                                last_custom_radius = radius;
                            }
                            UiCommand::CycleAppSkin => {
                                let (next_skin, custom) = state_pump.update(cx, |st, cx| {
                                    let idx = AppSkin::ALL
                                        .iter()
                                        .position(|&s| s == st.settings.app_skin)
                                        .unwrap_or(0);
                                    let next = AppSkin::ALL[(idx + 1) % AppSkin::ALL.len()];
                                    st.update_settings(cx, |s| s.app_skin = next);
                                    (next, active_custom_theme(st))
                                });
                                apply_skin(next_skin, custom.as_ref(), None, cx);
                                let (uf, nf, fsc, logo, pack) = {
                                    let st_now = state_pump.read(cx);
                                    (
                                        st_now.settings.app_font_family.clone(),
                                        st_now.settings.app_numeric_font_family.clone(),
                                        st_now.settings.app_font_scale_percent,
                                        st_now.settings.app_logo_image.clone(),
                                        st_now.settings.app_icon_pack_id.clone(),
                                    )
                                };
                                speed_network_watch_ui::apply_chrome_overrides(
                                    &uf, &nf, fsc, &logo, &pack, cx,
                                );
                            }
                            UiCommand::ClearWifiRoamingLog => {
                                state_pump.update(cx, |st, cx| {
                                    st.wifi_roaming.events.clear();
                                    st.wifi_roaming.samples.clear();
                                    cx.notify();
                                });
                            }
                            UiCommand::ClearAppLogo => {
                                state_pump.update(cx, |st, cx| {
                                    st.update_settings(cx, |s| s.app_logo_image.clear());
                                });
                            }
                            UiCommand::ResetWidgetDefaults => {
                                let (w, h, corner, radius, hdr, sys, sp, sc, allow_overlap) =
                                    state_pump.update(cx, |st, cx| {
                                        st.update_settings(cx, |s| s.reset_widget_settings());
                                        let (w, h, corner, radius) = resolve_widget_geometry(st);
                                        let wc = &st.settings.widget;
                                        (
                                            w,
                                            h,
                                            corner,
                                            radius,
                                            wc.show_header,
                                            wc.show_sys_metrics,
                                            wc.sparkline,
                                            wc.scale_percent.clamp(70, 150),
                                            st.settings.allow_taskbar_overlap
                                                || st.settings.taskbar_dock,
                                        )
                                    });
                                win_ops.push(Win32Op::ResizeAndRegion {
                                    w,
                                    h,
                                    corner,
                                    custom_radius_px: radius,
                                });
                                win_ops.push(Win32Op::MovePreset {
                                    preset: PositionPreset::NearTaskbar,
                                    allow_overlap,
                                });
                                win_ops.push(Win32Op::Topmost(true));
                                last_topmost = true;
                                last_layout = WidgetLayout::default();
                                last_show_header = hdr;
                                last_show_sys = sys;
                                last_sparkline = sp;
                                last_scale = sc;
                                last_corner = corner;
                                last_custom_shape_id = None;
                                last_custom_radius = radius;
                            }
                            UiCommand::RefreshSavedWifiProfiles => {
                                state_pump.update(cx, |st, cx| {
                                    st.saved_wifi_loading = true;
                                    cx.notify();
                                });
                                runtime_shell
                                    .lock()
                                    .handle_command(UiCommand::RefreshSavedWifiProfiles);
                            }
                            UiCommand::HideWifiPassword { profile_name } => {
                                state_pump.update(cx, |st, cx| {
                                    for p in &mut st.saved_wifi_profiles {
                                        if p.name == profile_name {
                                            clear_profile_secrets(p, true);
                                        }
                                    }
                                    cx.notify();
                                });
                            }
                            UiCommand::RunMultiPing(targets) => {
                                state_pump.update(cx, |st, cx| {
                                    st.multi_ping_running = true;
                                    cx.notify();
                                });
                                runtime_shell
                                    .lock()
                                    .handle_command(UiCommand::RunMultiPing(targets));
                            }
                            UiCommand::CopyLocalIp => {
                                let (ip_opt, lang) = {
                                    let st = state_pump.read(cx);
                                    let ip = st.network_info.as_ref().and_then(|n| {
                                        n.local_ipv4.clone().or_else(|| n.local_ipv6.clone())
                                    });
                                    (ip, st.settings.language)
                                };
                                let is_id = matches!(
                                    lang,
                                    speed_network_watch_core::settings::Language::Id
                                );
                                if let Some(ip) = ip_opt {
                                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(ip));
                                    state_pump.update(cx, |st, cx| {
                                        st.set_banner(
                                            BannerKind::Info,
                                            if is_id {
                                                "IP lokal disalin ke clipboard."
                                            } else {
                                                "Local IP copied to clipboard."
                                            },
                                        );
                                        cx.notify();
                                    });
                                } else {
                                    state_pump.update(cx, |st, cx| {
                                        st.set_banner(
                                            BannerKind::Warning,
                                            if is_id {
                                                "IP lokal belum tersedia. Segarkan info jaringan terlebih dahulu."
                                            } else {
                                                "Local IP not available yet. Refresh network info first."
                                            },
                                        );
                                        cx.notify();
                                    });
                                }
                            }
                            UiCommand::CheckForUpdates => {
                                state_pump.update(cx, |st, cx| {
                                    st.update_checking = true;
                                    st.update_status = None;
                                    cx.notify();
                                });
                                runtime_shell.lock().handle_command(UiCommand::CheckForUpdates);
                            }
                            UiCommand::ClearCustomIcon(target) => {
                                let mut applied_theme = None;
                                state_pump.update(cx, |st, cx| {
                                    match target {
                                        IconTarget::ThemeLogo => {
                                            if let Some(id) = st.editor_theme().map(|t| t.id.clone())
                                            {
                                                if let Some(t) =
                                                    st.custom_themes.iter_mut().find(|x| x.id == id)
                                                {
                                                    t.logo_image.clear();
                                                    t.logo_svg.clear();
                                                    applied_theme = Some(t.clone());
                                                }
                                            }
                                        }
                                        IconTarget::ThemeDownload => {
                                            if let Some(id) = st.editor_theme().map(|t| t.id.clone())
                                            {
                                                if let Some(t) =
                                                    st.custom_themes.iter_mut().find(|x| x.id == id)
                                                {
                                                    t.icon_download = "↓".to_owned();
                                                    applied_theme = Some(t.clone());
                                                }
                                            }
                                            if let Some(sh) = st.editor_shape_mut() {
                                                sh.download_icon_image.clear();
                                                sh.download_icon_svg.clear();
                                            }
                                        }
                                        IconTarget::ThemeUpload => {
                                            if let Some(id) = st.editor_theme().map(|t| t.id.clone())
                                            {
                                                if let Some(t) =
                                                    st.custom_themes.iter_mut().find(|x| x.id == id)
                                                {
                                                    t.icon_upload = "↑".to_owned();
                                                    applied_theme = Some(t.clone());
                                                }
                                            }
                                            if let Some(sh) = st.editor_shape_mut() {
                                                sh.upload_icon_image.clear();
                                                sh.upload_icon_svg.clear();
                                            }
                                        }
                                        IconTarget::ShapeElement(eid) => {
                                            if let Some(sh) = st.editor_shape_mut() {
                                                if let Some(el) =
                                                    sh.elements.iter_mut().find(|x| x.id == eid)
                                                {
                                                    el.icon_image.clear();
                                                    el.icon_svg.clear();
                                                }
                                            }
                                        }
                                        IconTarget::AppLogo => {
                                            st.update_settings(cx, |cfg| {
                                                cfg.app_logo_image.clear();
                                            });
                                        }
                                        IconTarget::WidgetDownload => {
                                            st.update_settings(cx, |cfg| {
                                                cfg.widget.download_icon_image.clear();
                                                cfg.widget.download_icon_svg.clear();
                                            });
                                        }
                                        IconTarget::WidgetUpload => {
                                            st.update_settings(cx, |cfg| {
                                                cfg.widget.upload_icon_image.clear();
                                                cfg.widget.upload_icon_svg.clear();
                                            });
                                        }
                                    }
                                    st.set_banner(BannerKind::Info, "Ikon kustom dihapus.");
                                    cx.notify();
                                });
                                if let Some(t) = applied_theme {
                                    apply_skin(AppSkin::Custom, Some(&t), None, cx);
                                }
                            }
                            UiCommand::ApplyThemeIconPack(pack_id) => {
                                let mut applied_theme = None;
                                state_pump.update(cx, |st, cx| {
                                    if let Some(pack) =
                                        speed_network_watch_core::custom_assets::find_icon_pack(
                                            &pack_id,
                                        )
                                    {
                                        if let Some(id) = st.editor_theme().map(|t| t.id.clone()) {
                                            if let Some(t) =
                                                st.custom_themes.iter_mut().find(|x| x.id == id)
                                            {
                                                t.icon_download = pack.download_glyph.to_owned();
                                                t.icon_upload = pack.upload_glyph.to_owned();
                                                t.icon_cpu = pack.cpu_glyph.to_owned();
                                                t.icon_ram = pack.ram_glyph.to_owned();
                                                t.icon_gpu = pack.gpu_glyph.to_owned();
                                                applied_theme = Some(t.clone());
                                            }
                                        }
                                        if let Some(sh) = st.editor_shape_mut() {
                                            sh.download_icon = pack.download_glyph.to_owned();
                                            sh.upload_icon = pack.upload_glyph.to_owned();
                                            sh.download_icon_svg = pack.download_svg.to_owned();
                                            sh.upload_icon_svg = pack.upload_svg.to_owned();
                                            sh.download_icon_image.clear();
                                            sh.upload_icon_image.clear();
                                        }
                                        st.set_banner(
                                            BannerKind::Info,
                                            format!("Paket ikon diterapkan: {}", pack.label),
                                        );
                                    }
                                    cx.notify();
                                });
                                if let Some(t) = applied_theme {
                                    apply_skin(AppSkin::Custom, Some(&t), None, cx);
                                }
                            }
                            UiCommand::ApplyProfile(profile) => {
                                let (skin, custom, w, h, corner, radius, lay, sc, sp, sys, hdr, sh_id) =
                                    state_pump.update(cx, |st, cx| {
                                        st.update_settings(cx, |s| profile.apply_to(s));
                                        let custom = active_custom_theme(st);
                                        let (w, h, corner, radius) = resolve_widget_geometry(st);
                                        let wc = &st.settings.widget;
                                        let out = (
                                            st.settings.app_skin,
                                            custom,
                                            w,
                                            h,
                                            corner,
                                            radius,
                                            wc.layout,
                                            wc.scale_percent.clamp(70, 150),
                                            wc.sparkline,
                                            wc.show_sys_metrics,
                                            wc.show_header,
                                            wc.custom_shape_id.clone(),
                                        );
                                        st.set_banner(
                                            BannerKind::Info,
                                            format!("Profil aktif: {}", profile.label()),
                                        );
                                        out
                                    });
                                apply_skin(skin, custom.as_ref(), None, cx);
                                win_ops.push(Win32Op::ResizeAndRegion {
                                    w,
                                    h,
                                    corner,
                                    custom_radius_px: radius,
                                });
                                last_layout = lay;
                                last_scale = sc;
                                last_sparkline = sp;
                                last_show_sys = sys;
                                last_show_header = hdr;
                                last_custom_shape_id = sh_id;
                                last_custom_radius = radius;
                            }
                            UiCommand::QuitApplication => {
                                state_pump.update(cx, |st, _| {
                                    for p in &mut st.saved_wifi_profiles {
                                        clear_profile_secrets(p, false);
                                    }
                                });
                                win_ops.push(Win32Op::PersistPos);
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

                // Execute all Win32 HWND calls AFTER `cx.update` released its `RefCell<App>` borrow.
                let mut persist_coords: Option<(i32, i32)> = None;
                for op in win_ops {
                    match op {
                        Win32Op::Show(title) => win32::show_window(title),
                        Win32Op::ShowWidget => win32::show_window_noactivate(WIDGET_TITLE),
                        Win32Op::Hide(title) => win32::hide_window(title),
                        Win32Op::TrimWorkingSet => win32::trim_working_set(),
                        Win32Op::Topmost(on) => win32::set_topmost(WIDGET_TITLE, on),
                        Win32Op::EnsureTopmost => win32::ensure_topmost(WIDGET_TITLE),
                        Win32Op::ClickThrough(on) => win32::set_click_through(WIDGET_TITLE, on),
                        Win32Op::ResizeAndRegion {
                            w,
                            h,
                            corner,
                            custom_radius_px,
                        } => {
                            win32::resize_window(WIDGET_TITLE, w, h);
                            win32::apply_widget_region(WIDGET_TITLE, w, h, corner, custom_radius_px);
                        }
                        Win32Op::MoveTo {
                            x,
                            y,
                            allow_overlap,
                        } => win32::move_window_to(WIDGET_TITLE, x, y, allow_overlap),
                        Win32Op::MovePreset {
                            preset,
                            allow_overlap,
                        } => win32::move_window_preset(WIDGET_TITLE, preset, allow_overlap),
                        Win32Op::SnapToTaskbar => win32::snap_widget_to_taskbar(WIDGET_TITLE),
                        Win32Op::OpenMenu => tray::open_context_menu_at_cursor(),
                        Win32Op::PersistPos => {
                            if let Some((x, y, _, _)) = win32::get_window_rect(WIDGET_TITLE) {
                                persist_coords = Some((x, y));
                            }
                        }
                    }
                }
                if let Some((x, y)) = persist_coords {
                    let topo = win32::monitor_topology_key();
                    cx.update(|cx| {
                        state_pump.update(cx, |st, cx| {
                            st.update_settings(cx, |s| {
                                s.widget.position.locked_x = Some(x);
                                s.widget.position.locked_y = Some(y);
                                s.monitor_anchors.save(topo.clone(), x, y);
                            });
                        });
                    });
                }

                if should_quit {
                    break;
                }
            })
            .detach();
        });

    runtime_for_shutdown.lock().shutdown();
    Ok(())
}

enum Win32Op {
    Show(&'static str),
    ShowWidget,
    Hide(&'static str),
    TrimWorkingSet,
    Topmost(bool),
    EnsureTopmost,
    ClickThrough(bool),
    ResizeAndRegion {
        w: f32,
        h: f32,
        corner: WidgetCorner,
        custom_radius_px: Option<f32>,
    },
    MoveTo {
        x: i32,
        y: i32,
        allow_overlap: bool,
    },
    MovePreset {
        preset: PositionPreset,
        allow_overlap: bool,
    },
    SnapToTaskbar,
    OpenMenu,
    PersistPos,
}

fn apply_initial_appearance(
    settings: &speed_network_watch_core::settings::AppSettings,
    custom_themes: &[speed_network_watch_core::custom_assets::CustomAppTheme],
    cx: &mut gpui_kit::App,
) {
    if settings.app_skin == AppSkin::Custom {
        let custom = settings
            .custom_theme_id
            .as_deref()
            .and_then(|id| custom_themes.iter().find(|t| t.id == id));
        apply_skin(AppSkin::Custom, custom, None, cx);
    } else if settings.app_skin != AppSkin::Graphite {
        apply_skin(settings.app_skin, None, None, cx);
    } else {
        apply_theme(settings.app_theme, None, cx);
    }
    speed_network_watch_ui::apply_chrome_overrides(
        &settings.app_font_family,
        &settings.app_numeric_font_family,
        settings.app_font_scale_percent,
        &settings.app_logo_image,
        &settings.app_icon_pack_id,
        cx,
    );
}

fn clear_profile_secrets(
    profile: &mut speed_network_watch_ui::state::SavedWifiProfileView,
    reset_qr: bool,
) {
    if let Some(mut pw) = profile.revealed_password.take() {
        pw.zeroize();
    }
    profile.qr_payload.zeroize();
    if reset_qr {
        profile.qr_payload = wifi_qr_payload(
            &profile.ssid,
            None,
            wifi_security_from_auth(&profile.auth_algorithm),
            false,
        );
    }
}

fn active_custom_theme(
    st: &AppState,
) -> Option<speed_network_watch_core::custom_assets::CustomAppTheme> {
    st.settings
        .custom_theme_id
        .as_deref()
        .and_then(|id| st.custom_themes.iter().find(|t| t.id == id).cloned())
}

fn resolve_widget_geometry(st: &AppState) -> (f32, f32, WidgetCorner, Option<f32>) {
    let wcfg = &st.settings.widget;
    geometry_for_layout(st, wcfg.layout, wcfg.scale_percent)
}

fn geometry_for_layout(
    st: &AppState,
    layout: WidgetLayout,
    scale_percent: u8,
) -> (f32, f32, WidgetCorner, Option<f32>) {
    let wcfg = &st.settings.widget;
    let clamped = scale_percent.clamp(70, 150);
    if layout == WidgetLayout::Custom {
        let shape = wcfg
            .custom_shape_id
            .as_deref()
            .and_then(|id| st.custom_shapes.iter().find(|s| s.id == id))
            .or_else(|| st.custom_shapes.first());
        if let Some(s) = shape {
            let scale = f32::from(clamped) / 100.0;
            let (bw, bh) = s.window_size();
            let w = (bw * scale).round().max(80.0);
            let h = (bh * scale).round().max(22.0);
            let radius = s.corner_radius as f32 * scale;
            return (w, h, wcfg.corner, Some(radius));
        }
    }
    let (w, h) = layout.window_size_scaled(
        wcfg.show_header,
        wcfg.show_sys_metrics,
        wcfg.sparkline,
        clamped,
    );
    (w, h, wcfg.corner, None)
}

fn sync_tray_state(settings: &speed_network_watch_core::settings::AppSettings, paused: bool) {
    use speed_network_watch_core::selection::AdapterMode;
    let layout_idx = WidgetLayout::ALL
        .iter()
        .position(|&l| l == settings.widget.layout)
        .unwrap_or(0) as u8;
    let preset_idx = WIDGET_COLOR_PRESETS
        .iter()
        .position(|p| p.name == settings.widget.colors.preset)
        .unwrap_or(0) as u8;
    let app_skin_idx = AppSkin::ALL
        .iter()
        .position(|&s| s == settings.app_skin)
        .unwrap_or(0) as u8;
    tray::update_menu_state(tray::TrayMenuState {
        always_on_top: settings.widget.always_on_top,
        lock_position: settings.widget.lock_position,
        allow_taskbar_overlap: settings.allow_taskbar_overlap || settings.taskbar_dock,
        paused,
        refresh_ms: settings.widget.refresh_interval_ms,
        auto_adapter: settings.monitoring.mode == AdapterMode::Auto,
        all_adapters: settings.monitoring.mode == AdapterMode::All,
        widget_layout_idx: layout_idx,
        widget_scale_pct: settings.widget.scale_percent,
        widget_preset_idx: preset_idx,
        app_theme: settings.app_theme,
        app_skin_idx,
        language: settings.language,
    });
}

fn open_floating_widget(
    state: &gpui_kit::Entity<AppState>,
    widget_open: &std::rc::Rc<std::cell::Cell<bool>>,
    w: f32,
    h: f32,
    cx: &mut gpui_kit::App,
) {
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
            on_battery,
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
            st.on_battery = on_battery;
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
            if let Some(conn) = wifi.iter().find(|w| w.is_connected && !w.bssid.is_empty()) {
                let ts = jiff::ZonedDateTime::now().strftime("%H:%M:%S").to_string();
                let rssi = conn.signal_quality_pct.map(|q| (q as i32 / 2) - 100);
                let link = (conn.rx_rate_mbps > 0.0).then_some(conn.rx_rate_mbps.round() as u32);
                st.wifi_roaming
                    .record(ts, &conn.ssid, &conn.bssid, rssi, link);
            }
            st.network_info = info;
            st.wifi = wifi;
            st.wifi_note = wifi_note;
        }
        RuntimeEvent::PingFinished(p) => {
            st.ping_running = false;
            st.ping_result = Some(p);
        }
        RuntimeEvent::MultiPingFinished(list) => {
            st.multi_ping_running = false;
            st.multi_ping_results = list;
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
        RuntimeEvent::NearbyWifiUpdated { networks, note } => {
            st.wifi_scanning = false;
            st.nearby_wifi = networks;
            st.wifi_scan_note = note;
        }
        RuntimeEvent::SavedWifiProfilesUpdated { profiles, error } => {
            st.saved_wifi_loading = false;
            for old in &mut st.saved_wifi_profiles {
                clear_profile_secrets(old, false);
            }
            st.saved_wifi_profiles = profiles;
            if let Some(err) = error {
                st.set_banner(BannerKind::Warning, err);
            }
        }
        RuntimeEvent::WifiPasswordRevealed {
            interface_guid,
            profile_name,
            secret,
            error,
        } => {
            let is_id = matches!(
                st.settings.language,
                speed_network_watch_core::settings::Language::Id
            );
            if let Some(err) = error {
                st.set_banner(BannerKind::Error, err);
            } else if let Some(sec) = secret {
                if let Some(row) = st
                    .saved_wifi_profiles
                    .iter_mut()
                    .find(|p| p.interface_guid == interface_guid && p.name == profile_name)
                {
                    clear_profile_secrets(row, false);
                    let sec_kind = wifi_security_from_auth(&row.auth_algorithm);
                    row.qr_payload = wifi_qr_payload(&row.ssid, Some(&sec), sec_kind, false);
                    row.revealed_password = Some(sec.expose().to_owned());
                }
            } else {
                st.set_banner(
                    BannerKind::Info,
                    if is_id {
                        "Profil Wi-Fi ini tidak menyimpan kata sandi lokal."
                    } else {
                        "This Wi-Fi profile has no locally stored password."
                    },
                );
            }
        }
        RuntimeEvent::CustomAssetsLoaded {
            shapes,
            themes,
            errors,
        } => {
            let is_id = matches!(
                st.settings.language,
                speed_network_watch_core::settings::Language::Id
            );
            let s_len = shapes.len();
            let t_len = themes.len();
            let e_len = errors.len();
            st.custom_shapes = shapes;
            st.custom_themes = themes;
            st.custom_asset_errors = errors;
            st.set_banner(
                if e_len > 0 {
                    BannerKind::Warning
                } else {
                    BannerKind::Info
                },
                if is_id {
                    format!("Aset kustom dimuat: {s_len} bentuk, {t_len} tema, {e_len} peringatan.")
                } else {
                    format!(
                        "Custom assets loaded: {s_len} shapes, {t_len} themes, {e_len} warnings."
                    )
                },
            );
        }
        RuntimeEvent::UpdateCheckFinished(res) => {
            st.update_checking = false;
            st.update_status = Some(res);
        }
        RuntimeEvent::HardwareUpdated(hw) => {
            st.cpu_percent = hw.cpu_percent;
            st.ram_percent = hw.ram_percent;
            st.hardware = hw;
        }
        RuntimeEvent::LocationAccessResult { allowed, error } => {
            if let Some(err) = error {
                st.set_banner(
                    BannerKind::Error,
                    format!("Izin lokasi gagal diminta: {err}"),
                );
            } else if allowed {
                st.wifi_scanning = true;
                st.set_banner(
                    BannerKind::Info,
                    "Izin Lokasi diberikan. Memindai ulang detail BSSID & channel...",
                );
            } else {
                st.set_banner(
                    BannerKind::Warning,
                    "Izin Lokasi belum diberikan. Buka Pengaturan Lokasi Windows untuk detail BSSID & channel.",
                );
            }
        }
        RuntimeEvent::MarketCatalogUpdated { entries, status } => {
            st.market_syncing = false;
            if !entries.is_empty() {
                st.market_entries = entries;
            }
            st.market_status = status;
        }
        RuntimeEvent::UpdateDownloadProgress(pct) => {
            st.update_downloading = pct < 100;
            st.update_download_pct = pct.min(100);
        }
        RuntimeEvent::UpdateDownloaded {
            version,
            file_path,
            file_name,
        } => {
            st.update_downloading = false;
            st.update_download_pct = 100;
            st.update_ready_to_install = true;
            st.set_banner(
                BannerKind::Info,
                format!(
                    "Pembaruan v{version} berhasil diunduh ({file_name} di {}). Klik Instal Sekarang.",
                    file_path.display()
                ),
            );
        }
        RuntimeEvent::UpdateInstallFinished { message, is_error } => {
            st.update_installing = false;
            st.set_banner(
                if is_error {
                    BannerKind::Error
                } else {
                    BannerKind::Info
                },
                message,
            );
        }
        RuntimeEvent::SpeedTestSourcesRanked(ranked) => {
            st.speedtest_ranking = false;
            let count = ranked.len();
            st.speedtest_latencies = ranked;
            st.set_banner(
                BannerKind::Info,
                format!("{count} sumber speedtest berhasil diukur latensinya."),
            );
        }
        RuntimeEvent::ActivityLogsExported(path) => {
            st.set_banner(
                BannerKind::Info,
                format!("Log aktivitas diekspor ke {}", path.display()),
            );
        }
        RuntimeEvent::CustomIconPicked {
            target,
            content,
            is_svg,
            summary,
        } => {
            match target {
                IconTarget::ThemeLogo => {
                    if let Some(id) = st.editor_theme().map(|t| t.id.clone()) {
                        if let Some(t) = st.custom_themes.iter_mut().find(|x| x.id == id) {
                            if is_svg {
                                t.logo_svg = content;
                                t.logo_image.clear();
                            } else {
                                t.logo_image = content;
                                t.logo_svg.clear();
                            }
                        }
                    }
                }
                IconTarget::ThemeDownload => {
                    if let Some(sh) = st.editor_shape_mut() {
                        if is_svg {
                            sh.download_icon_svg = content;
                            sh.download_icon_image.clear();
                        } else {
                            sh.download_icon_image = content;
                            sh.download_icon_svg.clear();
                        }
                    }
                }
                IconTarget::ThemeUpload => {
                    if let Some(sh) = st.editor_shape_mut() {
                        if is_svg {
                            sh.upload_icon_svg = content;
                            sh.upload_icon_image.clear();
                        } else {
                            sh.upload_icon_image = content;
                            sh.upload_icon_svg.clear();
                        }
                    }
                }
                IconTarget::ShapeElement(eid) => {
                    if let Some(sh) = st.editor_shape_mut() {
                        if let Some(el) = sh.elements.iter_mut().find(|x| x.id == eid) {
                            if is_svg {
                                el.icon_svg = content;
                                el.icon_image.clear();
                            } else {
                                el.icon_image = content;
                                el.icon_svg.clear();
                            }
                        }
                    }
                }
                IconTarget::AppLogo => {
                    if !is_svg {
                        st.settings.app_logo_image = content;
                        st.settings.validate();
                        st.send(UiCommand::SaveSettings(Box::new(st.settings.clone())));
                    }
                }
                IconTarget::WidgetDownload => {
                    if is_svg {
                        st.settings.widget.download_icon_svg = content;
                        st.settings.widget.download_icon_image.clear();
                    } else {
                        st.settings.widget.download_icon_image = content;
                        st.settings.widget.download_icon_svg.clear();
                    }
                    st.settings.validate();
                    st.send(UiCommand::SaveSettings(Box::new(st.settings.clone())));
                }
                IconTarget::WidgetUpload => {
                    if is_svg {
                        st.settings.widget.upload_icon_svg = content;
                        st.settings.widget.upload_icon_image.clear();
                    } else {
                        st.settings.widget.upload_icon_image = content;
                        st.settings.widget.upload_icon_svg.clear();
                    }
                    st.settings.validate();
                    st.send(UiCommand::SaveSettings(Box::new(st.settings.clone())));
                }
            }
            st.set_banner(
                BannerKind::Info,
                format!("Ikon kustom dimuat: {summary}. Klik Simpan untuk menyimpan ke disk."),
            );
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
        RuntimeEvent::MarketAssetApplied {
            is_theme,
            asset_id,
            name,
        } => {
            if is_theme {
                st.settings.app_skin = AppSkin::Custom;
                st.settings.custom_theme_id = Some(asset_id);
            } else {
                st.settings.widget.layout = WidgetLayout::Custom;
                st.settings.widget.custom_shape_id = Some(asset_id);
            }
            st.set_banner(
                BannerKind::Info,
                format!("'{name}' berhasil dipasang dan langsung aktif."),
            );
        }
        RuntimeEvent::GeoIpLoaded { count, path } => {
            st.geoip_count = count;
            st.settings.geoip_path = Some(path);
            st.set_banner(
                BannerKind::Info,
                format!("GeoIP offline dimuat: {count} rentang IPv4."),
            );
        }
        RuntimeEvent::BlocklistLoaded { count, path } => {
            st.blocklist_count = count;
            st.settings.blocklist_path = Some(path);
            st.set_banner(
                BannerKind::Info,
                format!("IP Blocklist dimuat: {count} aturan."),
            );
        }
        RuntimeEvent::ConnectionLookupUpdated { geoip, flagged } => {
            st.geoip_lookup = geoip;
            st.blocklist_hits = flagged;
        }
        RuntimeEvent::ContinuousTraceUpdated(snap) => {
            st.continuous_trace_running = true;
            st.continuous_trace = snap;
        }
        RuntimeEvent::ContinuousTraceStopped => {
            st.continuous_trace_running = false;
        }
        RuntimeEvent::ConnectionHistoryCount(count) => {
            st.connection_history_count = count;
        }
        RuntimeEvent::AlertFired(msg) => {
            st.last_alert = Some(msg.clone());
            st.set_banner(BannerKind::Warning, msg);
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
