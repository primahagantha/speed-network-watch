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

    let config_dir = resolve_config_dir(args.config_dir);

    if args.self_test {
        let report = run_self_test(&config_dir).map_err(anyhow::Error::msg)?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    let _instance = match win32::SingleInstanceGuard::acquire(SINGLE_INSTANCE_MUTEX) {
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

    let (shell_tx, shell_rx) = crossbeam_channel::bounded::<UiCommand>(64);
    let _tray = tray::TrayIcon::start(shell_tx.clone());

    let sink = Arc::new(move |cmd: UiCommand| match cmd {
        UiCommand::ShowMainWindow
        | UiCommand::CloseMainWindowToTray
        | UiCommand::ToggleWidgetWindow
        | UiCommand::CloseWidgetWindow
        | UiCommand::BeginWidgetDrag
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

            let (usage_days, usage_total_down, usage_total_up) =
                runtime_for_pump.lock().initial_usage_days();
            let initial_history = runtime_for_pump.lock().initial_test_history();

            let state = cx.new(move |_| {
                let mut st = AppState::new(initial_settings.clone(), sink.clone());
                st.usage_days = usage_days;
                st.usage_total_down = usage_total_down;
                st.usage_total_up = usage_total_up;
                st.test_history = initial_history;
                if let Some(crash_view) = initial_crash.clone() {
                    st.set_banner(
                        BannerKind::Warning,
                        format!(
                            "Previous crash captured ({}). Open About to review or report on GitHub.",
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

            // Optionally open floating widget window.
            let widget_open = std::rc::Rc::new(std::cell::Cell::new(false));
            if open_widget {
                open_floating_widget(&state, &widget_open, cx);
            }

            // Kick off an initial background Network Info + Wi-Fi snapshot.
            runtime_for_pump
                .lock()
                .handle_command(UiCommand::RefreshNetworkInfo);

            // Pump runtime events & shell commands on the GPUI foreground executor.
            let events_rx = runtime_for_pump.lock().events_rx.clone();
            let state_pump = state.clone();
            let widget_flag = std::rc::Rc::clone(&widget_open);
            // Keep z-order synchronized with `settings.widget.always_on_top`.
            let mut widget_topmost_pending = open_widget;
            let mut last_topmost = state.read(cx).settings.widget.always_on_top;
            let executor = cx.background_executor().clone();
            cx.spawn(async move |cx: &mut AsyncApp| loop {
                executor.timer(Duration::from_millis(80)).await;
                let mut should_quit = false;

                cx.update(|cx| {
                    let desired_topmost = state_pump.read(cx).settings.widget.always_on_top;
                    if (widget_topmost_pending || desired_topmost != last_topmost)
                        && win32::find_window_by_title(WIDGET_TITLE).is_some()
                    {
                        win32::set_topmost(WIDGET_TITLE, desired_topmost);
                        last_topmost = desired_topmost;
                        widget_topmost_pending = false;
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
                            UiCommand::CloseMainWindowToTray => {
                                win32::hide_window(MAIN_TITLE);
                            }
                            UiCommand::ToggleWidgetWindow => {
                                if widget_flag.get() {
                                    win32::hide_window(WIDGET_TITLE);
                                    widget_flag.set(false);
                                } else if win32::find_window_by_title(WIDGET_TITLE).is_some() {
                                    win32::show_window(WIDGET_TITLE);
                                    widget_flag.set(true);
                                    widget_topmost_pending = true;
                                } else {
                                    open_floating_widget(&state_pump, &widget_flag, cx);
                                    widget_topmost_pending = true;
                                }
                            }
                            UiCommand::CloseWidgetWindow => {
                                win32::hide_window(WIDGET_TITLE);
                                widget_flag.set(false);
                            }
                            UiCommand::BeginWidgetDrag => win32::begin_drag(WIDGET_TITLE),
                            UiCommand::QuitApplication => {
                                should_quit = true;
                            }
                            _ => {}
                        }
                    }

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

fn open_floating_widget(
    state: &gpui_kit::Entity<AppState>,
    widget_open: &std::rc::Rc<std::cell::Cell<bool>>,
    cx: &mut gpui_kit::App,
) {
    let bounds = Bounds::centered(None, size(px(210.), px(98.)), cx);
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
            st.usage_total_down = usage_total_down;
            st.usage_total_up = usage_total_up;
            if let Some(pct) = quota_alert_percent {
                st.set_banner(
                    BannerKind::Warning,
                    format!("Data plan alert: {pct}% of monthly quota used."),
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
        RuntimeEvent::UsageCleared => {
            st.usage_days.clear();
            st.usage_total_down = 0;
            st.usage_total_up = 0;
            st.set_banner(BannerKind::Info, "Usage history cleared.");
        }
        RuntimeEvent::TestHistoryCleared => {
            st.test_history.clear();
            st.last_result = None;
            st.set_banner(BannerKind::Info, "Test history cleared.");
        }
        RuntimeEvent::CrashReportsCleared => {
            st.last_crash = None;
            st.set_banner(BannerKind::Info, "Crash reports cleared.");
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
