//! Focused v0.7.0 UI panels (KISS, `#![forbid(unsafe_code)]`, bilingual `id`/`en`):
//! - Unified App & Widget Font / Custom Icon / Click-Action controls
//! - Sniffnet-style Connection Protocol / Country / Host summary bar
//! - NetWorx-style Download ETA Calculator & Billing Cycle window
//! - PingPlotter + GlassWire-style Voice/Gaming MOS Grade & Bandwidth Spike strip
//! - Wi-Fi Roaming & Signal History log card
//! - Opt-in Scheduled Ping card
//! - Guided 3-step Crash & Log Wizard card

#![forbid(unsafe_code)]

use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{div, rgb, AnyElement, ClipboardItem, Context, IntoElement, ParentElement, Styled};

use speed_network_watch_core::custom_assets::builtin_icon_packs;
use speed_network_watch_core::settings::{Language, WidgetAction};
use speed_network_watch_core::units::format_speed;
use speed_network_watch_core::v07_extras::{
    billing_cycle_window, compute_quality_grade, detect_speed_spikes, estimate_download_eta_secs,
    format_eta, summarize_connections, CrashCategory, NUMERIC_FONT_PRESETS, UI_FONT_PRESETS,
};

use crate::components::{badge, card_shell};
use crate::dashboard::DashboardView;
use crate::events::{IconTarget, UiCommand};
use crate::state::AppState;
use crate::t;
use crate::theme::{Palette, NUMERIC_FONT};

fn section_title(p: &Palette, title: impl Into<gpui_kit::SharedString>) -> AnyElement {
    div()
        .text_sm()
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(rgb(p.text))
        .child(title.into())
        .into_any_element()
}

fn muted_note(p: &Palette, text: impl Into<gpui_kit::SharedString>) -> AnyElement {
    div()
        .text_xs()
        .text_color(rgb(p.text_muted))
        .child(text.into())
        .into_any_element()
}

/// Sniffnet-inspired summary bar above Active Connections table.
pub fn render_connections_summary_bar(p: &Palette, lang: Language, s: &AppState) -> AnyElement {
    let summary = summarize_connections(s.connections.iter().map(|c| {
        let cc = s
            .geoip_lookup
            .get(&c.remote_addr)
            .map(String::as_str)
            .unwrap_or("");
        let flagged = s.blocklist_hits.contains_key(&c.remote_addr);
        (c.proto.label(), c.remote_addr.as_str(), cc, flagged)
    }));
    let countries = if summary.top_countries.is_empty() {
        "-".to_owned()
    } else {
        summary
            .top_countries
            .iter()
            .map(|(cc, n)| format!("{cc} ({n})"))
            .collect::<Vec<_>>()
            .join(" · ")
    };
    let hosts = if summary.top_hosts.is_empty() {
        "-".to_owned()
    } else {
        summary
            .top_hosts
            .iter()
            .take(3)
            .map(|(ip, n)| format!("{ip} ({n})"))
            .collect::<Vec<_>>()
            .join(" · ")
    };
    card_shell(p)
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(badge(format!("TCP {}", summary.tcp), p.tag_info))
                .child(badge(format!("UDP {}", summary.udp), p.tag_neutral))
                .child(badge(format!("IPv4 {}", summary.ipv4), p.tag_neutral))
                .child(badge(format!("IPv6 {}", summary.ipv6), p.tag_neutral))
                .when(summary.flagged > 0, |d| {
                    d.child(badge(
                        format!("{} {}", summary.flagged, t(lang, "Ditandai", "Flagged")),
                        p.tag_err,
                    ))
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_4()
                .child(muted_note(
                    p,
                    format!(
                        "{}: {countries}",
                        t(lang, "Negara teratas", "Top countries")
                    ),
                ))
                .child(muted_note(
                    p,
                    format!("{}: {hosts}", t(lang, "Host teratas", "Top hosts")),
                )),
        )
        .into_any_element()
}

/// NetWorx-inspired Download ETA Calculator & Billing Cycle countdown.
pub fn render_eta_calculator_card(
    p: &Palette,
    lang: Language,
    s: &AppState,
    cx: &mut Context<DashboardView>,
) -> AnyElement {
    let today = jiff::ZonedDateTime::now().day() as u32;
    let (cycle_day, days_left) = billing_cycle_window(today, s.settings.data_plan.billing_day);
    let size_bytes = s.eta_size_gb.max(1).saturating_mul(1_000_000_000);
    let live_bps = s.tick.download_bps;
    let peak_bps = s.download_history.iter().copied().max().unwrap_or(0);
    let live_eta = estimate_download_eta_secs(size_bytes, live_bps)
        .map(|sec| format_eta(sec, lang))
        .unwrap_or_else(|| "-".to_owned());
    let peak_eta = estimate_download_eta_secs(size_bytes, peak_bps)
        .map(|sec| format_eta(sec, lang))
        .unwrap_or_else(|| "-".to_owned());

    let presets = [1u64, 5, 10, 25, 50, 100];
    card_shell(p)
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_3()
        .child(section_title(
            p,
            t(
                lang,
                "Kalkulator Waktu Unduh & Siklus Kuota",
                "Download ETA Calculator & Billing Cycle",
            ),
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(presets.into_iter().map(|gb| {
                    Button::new(("eta-gb", gb as usize))
                        .compact()
                        .label(format!("{gb} GB"))
                        .when(s.eta_size_gb == gb, |b| b.info().aria_selected(true))
                        .when(s.eta_size_gb != gb, |b| b.outline())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let st = this.state.clone();
                            st.update(cx, |state, cx| {
                                state.eta_size_gb = gb;
                                cx.notify();
                            });
                        }))
                })),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_4()
                .text_xs()
                .font_family(NUMERIC_FONT)
                .child(badge(
                    format!(
                        "{}: {live_eta} ({})",
                        t(lang, "Live", "Live"),
                        format_speed(live_bps, s.settings.widget.speed_unit, 1)
                    ),
                    p.tag_info,
                ))
                .child(badge(
                    format!(
                        "{}: {peak_eta} ({})",
                        t(lang, "Puncak", "Peak"),
                        format_speed(peak_bps, s.settings.widget.speed_unit, 1)
                    ),
                    p.tag_ok,
                ))
                .child(badge(
                    format!(
                        "{} {cycle_day} · {days_left} {}",
                        t(lang, "Reset tgl", "Reset day"),
                        t(lang, "hari lagi", "days left")
                    ),
                    p.tag_neutral,
                )),
        )
        .into_any_element()
}

/// PingPlotter + GlassWire-inspired Voice/Gaming MOS grade and bandwidth spike strip.
pub fn render_quality_and_spike_strip(p: &Palette, lang: Language, s: &AppState) -> AnyElement {
    let samples: Vec<u64> = s.download_history.iter().copied().collect();
    let spikes = detect_speed_spikes(&samples, 2.2, 250_000);
    let max_spike = spikes.iter().map(|sp| sp.total_bps).max().unwrap_or(0);
    let ping_ref = s.ping_result.as_ref().or(s.scheduled_ping_last.as_ref());
    let grade_badge = if let Some(pr) = ping_ref {
        if let Some(avg) = pr.avg_ms {
            let g = compute_quality_grade(avg, pr.jitter_ms.unwrap_or(0.0), pr.loss_percent);
            let tag = if matches!(g.grade, "A" | "B") {
                p.tag_ok
            } else if g.grade == "C" {
                p.tag_warn
            } else {
                p.tag_err
            };
            badge(
                format!(
                    "{} {} (MOS {:.2}) · {}",
                    t(lang, "Kualitas", "Quality"),
                    g.grade,
                    g.mos,
                    g.label(lang)
                ),
                tag,
            )
        } else {
            badge(t(lang, "Kualitas: -", "Quality: -"), p.tag_neutral)
        }
    } else {
        badge(
            t(
                lang,
                "Jalankan Ping untuk skor MOS Call/Game",
                "Run Ping for Call/Game MOS grade",
            ),
            p.tag_neutral,
        )
    };
    let spike_badge = if spikes.is_empty() {
        badge(t(lang, "0 lonjakan baru", "0 recent spikes"), p.tag_ok)
    } else {
        badge(
            format!(
                "{} {} · {} {}",
                spikes.len(),
                t(lang, "lonjakan", "spikes"),
                t(lang, "maks", "peak"),
                format_speed(max_spike, s.settings.widget.speed_unit, 1)
            ),
            p.tag_warn,
        )
    };
    div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(grade_badge)
        .child(spike_badge)
        .into_any_element()
}

/// Wi-Fi Roaming & Signal History card (v0.7.0 roadmap).
pub fn render_wifi_roaming_card(
    p: &Palette,
    lang: Language,
    s: &AppState,
    cx: &mut Context<DashboardView>,
) -> AnyElement {
    let log = &s.wifi_roaming;
    let mut card = card_shell(p)
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .gap_2()
                .child(section_title(
                    p,
                    t(
                        lang,
                        "Riwayat Roaming & Sinyal Wi-Fi",
                        "Wi-Fi Roaming & Signal History",
                    ),
                ))
                .child(
                    Button::new("clear-wifi-roaming")
                        .outline()
                        .compact()
                        .disabled(log.events.is_empty())
                        .label(t(lang, "Bersihkan", "Clear"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.read(cx).send(UiCommand::ClearWifiRoamingLog);
                        })),
                ),
        )
        .child(muted_note(
            p,
            format!(
                "{} {} · {} {}",
                log.events.len(),
                t(lang, "transisi/drop tercatat", "roam/drop events"),
                log.samples.len(),
                t(lang, "sampel sinyal", "signal samples")
            ),
        ));
    if log.events.is_empty() {
        card = card.child(muted_note(
            p,
            t(
                lang,
                "Belum ada perpindahan BSSID atau penurunan sinyal drastis.",
                "No BSSID roaming or steep RSSI drops recorded yet.",
            ),
        ));
    } else {
        for ev in log.events.iter().rev().take(12) {
            card = card.child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .justify_between()
                    .gap_2()
                    .py_1()
                    .border_b_1()
                    .border_color(rgb(p.border_soft))
                    .font_family(NUMERIC_FONT)
                    .text_xs()
                    .child(format!("{} · {} ({})", ev.timestamp, ev.ssid, ev.reason))
                    .child(format!("{} -> {}", ev.from_bssid, ev.to_bssid)),
            );
        }
    }
    card.into_any_element()
}

/// Opt-in Scheduled Ping card inside Settings (v0.7.0 roadmap).
pub fn render_scheduled_ping_card(
    p: &Palette,
    lang: Language,
    s: &AppState,
    cx: &mut Context<DashboardView>,
) -> AnyElement {
    let st = &s.settings;
    let enabled = st.scheduled_ping_enabled;
    let target = st.scheduled_ping_target.clone();
    let interval = st.scheduled_ping_interval_secs;
    let alert_ms = st.scheduled_ping_alert_ms;
    let t_save = target.clone();
    let last_txt = s
        .scheduled_ping_last
        .as_ref()
        .and_then(|pr| pr.avg_ms)
        .map(|ms| format!("{ms:.1} ms"))
        .unwrap_or_else(|| "-".to_owned());

    card_shell(p)
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .gap_2()
                .child(section_title(
                    p,
                    t(
                        lang,
                        "Ping Terjadwal Otomatis (Hemat Kuota)",
                        "Scheduled Background Ping (Low Data)",
                    ),
                ))
                .child(badge(format!("Last: {last_txt}"), p.tag_neutral)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    Switch::new("sched-ping-sw")
                        .checked(enabled)
                        .on_change(cx.listener(move |this, on: &bool, _, cx| {
                            let val = *on;
                            let state = this.state.clone();
                            let tgt = t_save.clone();
                            state.update(cx, |s, cx| {
                                s.update_settings(cx, |cfg| cfg.scheduled_ping_enabled = val);
                                s.send(UiCommand::SetScheduledPing {
                                    enabled: val,
                                    target: tgt,
                                    interval_secs: interval,
                                    alert_ms,
                                });
                            });
                        })),
                )
                .child(muted_note(
                    p,
                    format!(
                        "{}: {target} · {}s · > {alert_ms} ms",
                        t(lang, "Target", "Target"),
                        interval
                    ),
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .children([30u32, 60, 120, 300].into_iter().map(|secs| {
                    let tgt = target.clone();
                    Button::new(("sping-int", secs as usize))
                        .compact()
                        .label(format!("{secs}s"))
                        .when(interval == secs, |b| b.info().aria_selected(true))
                        .when(interval != secs, |b| b.outline())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let state = this.state.clone();
                            let tgt = tgt.clone();
                            state.update(cx, |s, cx| {
                                s.update_settings(cx, |cfg| {
                                    cfg.scheduled_ping_interval_secs = secs
                                });
                                s.send(UiCommand::SetScheduledPing {
                                    enabled,
                                    target: tgt,
                                    interval_secs: secs,
                                    alert_ms,
                                });
                            });
                        }))
                }))
                .children(
                    ["1.1.1.1", "8.8.8.8", "9.9.9.9"]
                        .into_iter()
                        .enumerate()
                        .map(|(i, host)| {
                            Button::new(("sping-host", i))
                                .compact()
                                .label(host)
                                .when(target == host, |b| b.info().aria_selected(true))
                                .when(target != host, |b| b.outline())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| {
                                            cfg.scheduled_ping_target = host.to_owned()
                                        });
                                        s.send(UiCommand::SetScheduledPing {
                                            enabled,
                                            target: host.to_owned(),
                                            interval_secs: interval,
                                            alert_ms,
                                        });
                                    });
                                }))
                        }),
                ),
        )
        .into_any_element()
}

/// Unified Font, Custom Icon (34 shapes + App Logo), Padding, Weight & Click-Action card.
pub fn render_font_icon_actions_card(
    p: &Palette,
    lang: Language,
    s: &AppState,
    cx: &mut Context<DashboardView>,
) -> AnyElement {
    let w = &s.settings.widget;
    let st = &s.settings;
    let active_app_font = if st.app_font_family.is_empty() {
        "Segoe UI"
    } else {
        st.app_font_family.as_str()
    };
    let active_app_num = if st.app_numeric_font_family.is_empty() {
        "Consolas"
    } else {
        st.app_numeric_font_family.as_str()
    };

    card_shell(p)
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_4()
        .child(section_title(
            p,
            t(
                lang,
                "Font, Custom Icon (Semua Shape & App) & Aksi Widget",
                "Fonts, Custom Icons (All Shapes & App) & Widget Actions",
            ),
        ))
        // 1. App Fonts & Logo
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(muted_note(
                    p,
                    t(
                        lang,
                        "Font Aplikasi & Logo Kustom:",
                        "App Fonts & Custom Logo:",
                    ),
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .children(UI_FONT_PRESETS.iter().take(6).enumerate().map(|(i, f)| {
                            let f_owned = (*f).to_owned();
                            Button::new(("app-ui-font", i))
                                .compact()
                                .label(*f)
                                .when(active_app_font == *f, |b| b.info().aria_selected(true))
                                .when(active_app_font != *f, |b| b.outline())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let state = this.state.clone();
                                    let fo = f_owned.clone();
                                    let (nf, sc, logo, pack) = state.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| {
                                            cfg.app_font_family = fo.clone()
                                        });
                                        let c = &s.settings;
                                        (
                                            c.app_numeric_font_family.clone(),
                                            c.app_font_scale_percent,
                                            c.app_logo_image.clone(),
                                            c.app_icon_pack_id.clone(),
                                        )
                                    });
                                    crate::apply_chrome_overrides(
                                        &f_owned, &nf, sc, &logo, &pack, cx,
                                    );
                                    window.refresh();
                                }))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .children(NUMERIC_FONT_PRESETS.iter().take(5).enumerate().map(|(i, f)| {
                            let f_owned = (*f).to_owned();
                            Button::new(("app-num-font", i))
                                .compact()
                                .label(*f)
                                .when(active_app_num == *f, |b| b.info().aria_selected(true))
                                .when(active_app_num != *f, |b| b.outline())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let state = this.state.clone();
                                    let fo = f_owned.clone();
                                    let (uf, sc, logo, pack) = state.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| {
                                            cfg.app_numeric_font_family = fo.clone()
                                        });
                                        let c = &s.settings;
                                        (
                                            c.app_font_family.clone(),
                                            c.app_font_scale_percent,
                                            c.app_logo_image.clone(),
                                            c.app_icon_pack_id.clone(),
                                        )
                                    });
                                    crate::apply_chrome_overrides(
                                        &uf, &f_owned, sc, &logo, &pack, cx,
                                    );
                                    window.refresh();
                                }))
                        }))
                        .child(
                            Button::new("pick-app-logo")
                                .outline()
                                .compact()
                                .label(t(lang, "Pilih Logo PNG/WebP", "Pick App Logo PNG/WebP"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state
                                        .read(cx)
                                        .send(UiCommand::PickCustomIcon(IconTarget::AppLogo));
                                })),
                        )
                        .when(!st.app_logo_image.is_empty(), |d| {
                            d.child(
                                Button::new("clear-app-logo")
                                    .ghost()
                                    .compact()
                                    .label(t(lang, "Reset Logo", "Reset Logo"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let state = this.state.clone();
                                        let (uf, nf, sc, pack) = state.update(cx, |s, cx| {
                                            s.update_settings(cx, |cfg| {
                                                cfg.app_logo_image.clear()
                                            });
                                            s.send(UiCommand::ClearAppLogo);
                                            let c = &s.settings;
                                            (
                                                c.app_font_family.clone(),
                                                c.app_numeric_font_family.clone(),
                                                c.app_font_scale_percent,
                                                c.app_icon_pack_id.clone(),
                                            )
                                        });
                                        crate::apply_chrome_overrides(
                                            &uf, &nf, sc, "", &pack, cx,
                                        );
                                        window.refresh();
                                    })),
                            )
                        }),
                ),
        )
        // 2. Widget Fonts, Weight & Padding
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(muted_note(
                    p,
                    t(
                        lang,
                        "Font, Ketebalan & Padding Widget (berlaku ke semua 34 shape):",
                        "Widget Fonts, Weight & Padding (applies to all 34 shapes):",
                    ),
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .children(NUMERIC_FONT_PRESETS.iter().take(5).enumerate().map(|(i, f)| {
                            let f_owned = (*f).to_owned();
                            let active = w.numeric_font_family == *f
                                || (w.numeric_font_family.is_empty() && *f == "Consolas");
                            Button::new(("w-num-font", i))
                                .compact()
                                .label(*f)
                                .when(active, |b| b.info().aria_selected(true))
                                .when(!active, |b| b.outline())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let state = this.state.clone();
                                    let fo = f_owned.clone();
                                    state.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| {
                                            cfg.widget.numeric_font_family = fo
                                        });
                                    });
                                }))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .children([400u16, 500, 600, 700, 800].into_iter().map(|wt| {
                            Button::new(("w-weight", wt as usize))
                                .compact()
                                .label(format!("W{wt}"))
                                .when(w.font_weight == wt, |b| b.info().aria_selected(true))
                                .when(w.font_weight != wt, |b| b.outline())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| cfg.widget.font_weight = wt);
                                    });
                                }))
                        }))
                        .children([4u8, 8, 12, 16].into_iter().map(|pad| {
                            Button::new(("w-pad", pad as usize))
                                .compact()
                                .label(format!("Pad {pad}px"))
                                .when(w.padding_px == pad, |b| b.info().aria_selected(true))
                                .when(w.padding_px != pad, |b| b.outline())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| cfg.widget.padding_px = pad);
                                    });
                                }))
                        })),
                ),
        )
        // 3. Unified Icon Packs & Custom PNG/WebP Icons for ALL 34 shapes
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(muted_note(
                    p,
                    t(
                        lang,
                        "Ikon Unduh/Unggah (5 Pack + PNG/WebP Kustom di 34 Shape):",
                        "Download/Upload Icons (5 Packs + Custom PNG/WebP on all 34 Shapes):",
                    ),
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .children(builtin_icon_packs().iter().enumerate().map(|(i, pack)| {
                            let pid = pack.id;
                            Button::new(("w-icon-pack", i))
                                .compact()
                                .label(format!(
                                    "{} {} {}",
                                    pack.label, pack.download_glyph, pack.upload_glyph
                                ))
                                .when(w.icon_pack_id == pid, |b| b.info().aria_selected(true))
                                .when(w.icon_pack_id != pid, |b| b.outline())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| {
                                            cfg.widget.icon_pack_id = pid.to_owned();
                                            cfg.widget.indicator =
                                                speed_network_watch_core::settings::IndicatorStyle::Arrows;
                                        });
                                    });
                                }))
                        }))
                        .child(
                            Button::new("pick-w-dl-icon")
                                .outline()
                                .compact()
                                .label(t(lang, "Icon ↓ Kustom", "Custom ↓ Icon"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::PickCustomIcon(
                                        IconTarget::WidgetDownload,
                                    ));
                                })),
                        )
                        .child(
                            Button::new("pick-w-ul-icon")
                                .outline()
                                .compact()
                                .label(t(lang, "Icon ↑ Kustom", "Custom ↑ Icon"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state
                                        .read(cx)
                                        .send(UiCommand::PickCustomIcon(IconTarget::WidgetUpload));
                                })),
                        )
                        .when(
                            !w.download_icon_image.is_empty() || !w.upload_icon_image.is_empty(),
                            |d| {
                                d.child(
                                    Button::new("clear-w-icons")
                                        .ghost()
                                        .compact()
                                        .label(t(lang, "Reset Ikon", "Reset Icons"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let state = this.state.clone();
                                            state.update(cx, |s, cx| {
                                                s.update_settings(cx, |cfg| {
                                                    cfg.widget.download_icon_image.clear();
                                                    cfg.widget.upload_icon_image.clear();
                                                    cfg.widget.download_icon_svg.clear();
                                                    cfg.widget.upload_icon_svg.clear();
                                                });
                                            });
                                        })),
                                )
                            },
                        ),
                ),
        )
        // 4. Widget Double-Click & Middle-Click Actions
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(muted_note(
                    p,
                    t(
                        lang,
                        "Aksi Klik Ganda & Klik Tengah pada Widget:",
                        "Widget Double-Click & Middle-Click Actions:",
                    ),
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("w-dbl-action")
                                .outline()
                                .compact()
                                .label(format!(
                                    "{}: {}",
                                    t(lang, "Klik 2x", "Double"),
                                    w.double_click_action.label(lang)
                                ))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| {
                                            cfg.widget.double_click_action =
                                                next_action(cfg.widget.double_click_action);
                                        });
                                    });
                                })),
                        )
                        .child(
                            Button::new("w-mid-action")
                                .outline()
                                .compact()
                                .label(format!(
                                    "{}: {}",
                                    t(lang, "Klik Tengah", "Middle"),
                                    w.middle_click_action.label(lang)
                                ))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| {
                                            cfg.widget.middle_click_action =
                                                next_action(cfg.widget.middle_click_action);
                                        });
                                    });
                                })),
                        ),
                ),
        )
        .into_any_element()
}

fn next_action(cur: WidgetAction) -> WidgetAction {
    let idx = WidgetAction::ALL
        .iter()
        .position(|&a| a == cur)
        .unwrap_or(0);
    WidgetAction::ALL[(idx + 1) % WidgetAction::ALL.len()]
}

/// Guided 3-step plain-language Crash & Log Wizard card (v0.7.0 roadmap).
pub fn render_crash_wizard_card(
    p: &Palette,
    lang: Language,
    s: &AppState,
    cx: &mut Context<DashboardView>,
) -> AnyElement {
    let wiz = &s.crash_wizard;
    let log_tail: String = s
        .log_entries
        .iter()
        .rev()
        .take(20)
        .map(|e| e.line.as_str())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n");
    let preview_md = wiz.build_markdown(env!("CARGO_PKG_VERSION"), std::env::consts::OS, &log_tail);

    let mut card = card_shell(p)
        .w_full()
        .min_w_0()
        .p_6()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .gap_2()
                .child(section_title(
                    p,
                    t(
                        lang,
                        "Asisten Laporan Kendala (3 Langkah)",
                        "Guided Issue Wizard (3 Steps)",
                    ),
                ))
                .child(badge(
                    format!("Step {}/3", wiz.step.clamp(1, 3)),
                    p.tag_info,
                )),
        );

    match wiz.step.clamp(1, 3) {
        1 => {
            card = card
                .child(muted_note(
                    p,
                    t(
                        lang,
                        "Bagian mana yang bermasalah? Tidak yakin? Pilih 'Tidak tahu'.",
                        "Which area acted up? Not sure? Keep 'Not sure'.",
                    ),
                ))
                .child(div().flex().flex_row().flex_wrap().gap_2().children(
                    CrashCategory::ALL.into_iter().enumerate().map(|(i, cat)| {
                        Button::new(("wiz-cat", i))
                            .compact()
                            .label(cat.label(lang))
                            .when(wiz.category == cat, |b| b.info().aria_selected(true))
                            .when(wiz.category != cat, |b| b.outline())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.crash_wizard.category = cat;
                                    cx.notify();
                                });
                            }))
                    }),
                ))
                .child(
                    div().flex().flex_row().gap_2().child(
                        Button::new("wiz-next-1")
                            .primary()
                            .compact()
                            .label(t(lang, "Lanjut ke Pratinjau", "Next: Preview"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.crash_wizard.step = 2;
                                    cx.notify();
                                });
                            })),
                    ),
                );
        }
        2 => {
            let preview_short: String = preview_md.lines().take(12).collect::<Vec<_>>().join("\n");
            card = card
                .child(muted_note(
                    p,
                    t(
                        lang,
                        "Pratinjau laporan (data pribadi & password sudah disaring):",
                        "Report preview (personal data and passwords are redacted):",
                    ),
                ))
                .child(
                    div()
                        .w_full()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(p.card_alt))
                        .font_family(NUMERIC_FONT)
                        .text_xs()
                        .text_color(rgb(p.text_muted))
                        .child(preview_short),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(
                            Button::new("wiz-back-2")
                                .outline()
                                .compact()
                                .label(t(lang, "Kembali", "Back"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| {
                                        s.crash_wizard.step = 1;
                                        cx.notify();
                                    });
                                })),
                        )
                        .child(
                            Button::new("wiz-next-2")
                                .primary()
                                .compact()
                                .label(t(lang, "Lanjut ke Kirim", "Next: Submit"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| {
                                        s.crash_wizard.step = 3;
                                        cx.notify();
                                    });
                                })),
                        ),
                );
        }
        _ => {
            let md_copy = preview_md.clone();
            let md_send = preview_md;
            card = card
                .child(muted_note(
                    p,
                    t(
                        lang,
                        "Salin ringkasan ini, lalu buka halaman GitHub Issue baru. Tidak ada data dikirim diam-diam.",
                        "Copy this summary and open a new GitHub Issue. Nothing is sent automatically.",
                    ),
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("wiz-back-3")
                                .outline()
                                .compact()
                                .label(t(lang, "Kembali", "Back"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| {
                                        s.crash_wizard.step = 2;
                                        cx.notify();
                                    });
                                })),
                        )
                        .child(
                            Button::new("wiz-copy")
                                .outline()
                                .compact()
                                .label(t(lang, "Salin Laporan", "Copy Report"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        md_copy.clone(),
                                    ));
                                    this.state.update(cx, |s, cx| {
                                        s.set_banner(
                                            crate::state::BannerKind::Info,
                                            t(
                                                s.settings.language,
                                                "Laporan tersaring disalin ke clipboard.",
                                                "Redacted report copied to clipboard.",
                                            ),
                                        );
                                        cx.notify();
                                    });
                                })),
                        )
                        .child(
                            Button::new("wiz-submit")
                                .primary()
                                .compact()
                                .label(t(lang, "Salin & Buka GitHub Issue", "Copy & Open GitHub Issue"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        md_send.clone(),
                                    ));
                                    this.state
                                        .read(cx)
                                        .send(UiCommand::SubmitCrashWizard(md_send.clone()));
                                })),
                        ),
                );
        }
    }
    card.into_any_element()
}
