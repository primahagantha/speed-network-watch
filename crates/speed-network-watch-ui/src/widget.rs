//! Compact, responsively scalable, always-on-top floating speed widget (`FloatingWidgetView`).
//!
//! - Renders all 14 built-in `WidgetLayout` shapes plus community JSON `CustomWidgetShape`s.
//! - Drag anywhere (unless locked) to move smoothly off the UI thread.
//! - Hold Ctrl + mouse wheel (or drag the subtle bottom-right grip when unlocked) to resize `70-150%`.
//! - Right-click for the full quick menu (shape, size, widget theme, app theme, lock, hide).
//! - Double-click to open Home.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, relative, rgb, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Render, ScrollDelta, ScrollEvent, StatefulInteractiveElement,
    Styled, Subscription, Window,
};

use speed_network_watch_core::settings::{
    IndicatorStyle, MiniValue, WidgetAction, WidgetCorner, WidgetLayout,
};
use speed_network_watch_core::units::format_speed;

use crate::events::UiCommand;
use crate::state::AppState;
use crate::t;
use crate::theme::{hex_u32, readable_muted_for_bg, Palette};
use crate::widget_shapes::{dir_icon_element, resolved_widget_fonts};

pub struct FloatingWidgetView {
    pub state: Entity<AppState>,
    hovered: bool,
    _subscription: Subscription,
}

impl FloatingWidgetView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&state, |_this, _obs, cx| cx.notify());
        Self {
            state,
            hovered: false,
            _subscription: sub,
        }
    }

    pub fn indicator_pair(style: IndicatorStyle) -> (&'static str, &'static str) {
        match style {
            IndicatorStyle::Arrows => ("↓", "↑"),
            IndicatorStyle::BoldArrows => ("⬇", "⬆"),
            IndicatorStyle::Chevrons => ("▾", "▴"),
            IndicatorStyle::Angles => ("‹", "›"),
            IndicatorStyle::Triangles => ("▼", "▲"),
            IndicatorStyle::Circles => ("●", "○"),
            IndicatorStyle::Letters => ("D", "U"),
            IndicatorStyle::None => ("", ""),
        }
    }
}

/// Returns the effective scaled `(width, height)` in logical pixels, honoring `CustomWidgetShape`.
pub fn effective_widget_size(s: &AppState) -> (f32, f32) {
    let w = &s.settings.widget;
    let scale = f32::from(w.scale_percent.clamp(70, 150)) / 100.0;
    if w.layout == WidgetLayout::Custom {
        if let Some(cs) = s.active_custom_shape() {
            let (cw, mut ch) = cs.window_size();
            if w.show_header {
                ch += 18.0;
            }
            if w.show_sys_metrics && !cs.show_cpu_ram {
                ch += 18.0;
            }
            return (
                (cw * scale).round().max(80.0),
                (ch * scale).round().max(22.0),
            );
        }
    }
    w.layout.window_size_scaled(
        w.show_header,
        w.show_sys_metrics,
        w.sparkline,
        w.scale_percent,
    )
}

fn split_speed_parts(
    bps: u64,
    unit: speed_network_watch_core::units::SpeedUnit,
    decimals: u8,
    show_units: bool,
) -> (String, String) {
    let full = format_speed(bps, unit, decimals);
    if !show_units {
        let num = full.split_whitespace().next().unwrap_or(&full).to_owned();
        return (num, String::new());
    }
    let mut parts = full.split_whitespace();
    let num = parts.next().unwrap_or(&full).to_owned();
    let u = parts.next().unwrap_or("").to_owned();
    (num, u)
}

fn apply_corner(d: Div, corner: WidgetCorner, scale: f32) -> Div {
    match corner {
        WidgetCorner::Sharp => d.rounded(px((2.0 * scale).max(1.0))),
        WidgetCorner::Rounded => d.rounded(px((8.0 * scale).clamp(4.0, 14.0))),
        WidgetCorner::Pill => d.rounded_full(),
    }
}

fn is_strip_layout(layout: WidgetLayout) -> bool {
    matches!(layout, WidgetLayout::TaskbarStrip | WidgetLayout::Ticker)
}

fn render_bar_trace(
    history: &std::collections::VecDeque<u64>,
    take_n: usize,
    height_px: f32,
    scale: f32,
    bar_hex: u32,
    empty_hex: u32,
) -> Div {
    let take_n = take_n.clamp(10, 36);
    let pts: Vec<u64> = history
        .iter()
        .rev()
        .take(take_n)
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let max_v = pts.iter().copied().max().unwrap_or(1).max(1);
    let empty = take_n.saturating_sub(pts.len());
    let mut bars = div()
        .flex()
        .flex_row()
        .items_end()
        .w_full()
        .h(px(height_px))
        .gap(px(1.5 * scale));
    for _ in 0..empty {
        bars = bars.child(
            div()
                .flex_1()
                .min_w(px(1.2))
                .h(px(2.0))
                .bg(rgb(empty_hex))
                .rounded_sm(),
        );
    }
    for v in pts {
        let h = ((v as f64 / max_v as f64) * (f64::from(height_px) - 2.0) + 2.0) as f32;
        bars = bars.child(
            div()
                .flex_1()
                .min_w(px(1.2))
                .h(px(h))
                .bg(rgb(bar_hex))
                .rounded_sm(),
        );
    }
    bars
}

fn render_meter_bar(track_hex: u32, fill_hex: u32, ratio: f64, height_px: f32) -> Div {
    let r = ratio.clamp(0.0, 1.0) as f32;
    div()
        .w_full()
        .h(px(height_px))
        .rounded(px(height_px / 2.0))
        .bg(rgb(track_hex))
        .flex()
        .flex_row()
        .overflow_hidden()
        .when(r > 0.0, |d| {
            d.child(
                div()
                    .w(relative(r.max(0.03)))
                    .h_full()
                    .rounded(px(height_px / 2.0))
                    .bg(rgb(fill_hex)),
            )
        })
}

/// Shared pure renderer so Settings displays an exact live scaled preview of the real desktop widget.
pub fn render_widget_surface(s: &AppState, p: &Palette, preview: bool) -> Div {
    let w = &s.settings.widget;
    let lang = s.settings.language;
    let scale = f32::from(w.scale_percent.clamp(70, 150)) / 100.0;
    let static_header = if preview && w.show_header && !is_strip_layout(w.layout) {
        let bg_hex = hex_u32(&w.colors.background, p.card_bg);
        let muted_hex = readable_muted_for_bg(bg_hex);
        Some(
            div()
                .flex_shrink_0()
                .w_full()
                .h(px((16.0 * scale).max(12.0)))
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .px(px(6.0 * scale))
                .child(
                    div()
                        .text_size(px((9.0 * scale).max(7.5)))
                        .line_height(relative(1.05))
                        .text_color(rgb(muted_hex))
                        .child(if w.lock_position {
                            t(lang, "Terkunci", "Locked")
                        } else {
                            "Speed Watch"
                        }),
                )
                .child(
                    div()
                        .text_size(px((9.0 * scale).max(7.5)))
                        .line_height(relative(1.05))
                        .text_color(rgb(muted_hex))
                        .child("□ ×"),
                ),
        )
    } else {
        None
    };
    render_widget_surface_with_header(s, p, preview, static_header, None)
}

fn render_widget_surface_with_header(
    s: &AppState,
    p: &Palette,
    preview: bool,
    top_header: Option<Div>,
    resize_grip: Option<Div>,
) -> Div {
    let w = &s.settings.widget;
    let lang = s.settings.language;
    let scale = f32::from(w.scale_percent.clamp(70, 150)) / 100.0;
    let (down_sym, up_sym) = FloatingWidgetView::indicator_pair(w.indicator);

    let custom_shape = (w.layout == WidgetLayout::Custom)
        .then(|| s.active_custom_shape())
        .flatten();
    let effective_show_units = custom_shape.map(|c| c.show_units).unwrap_or(w.show_units);

    let (dl_num, dl_unit) = split_speed_parts(
        s.tick.download_bps,
        w.speed_unit,
        w.decimals,
        effective_show_units,
    );
    let (ul_num, ul_unit) = split_speed_parts(
        s.tick.upload_bps,
        w.speed_unit,
        w.decimals,
        effective_show_units,
    );

    let bg_hex = hex_u32(&w.colors.background, p.card_bg);
    let muted_hex = readable_muted_for_bg(bg_hex);
    let down_hex = hex_u32(&w.colors.download_text, p.download);
    let up_hex = hex_u32(&w.colors.upload_text, p.upload);
    let border_hex = if w.colors.transparent_background {
        bg_hex
    } else if bg_hex == 0xFFFFFF {
        0xCBD3DC
    } else {
        0x2D3748
    };
    let track_hex = if crate::theme::relative_luminance(bg_hex) > 0.4 {
        0xDCE3EA
    } else {
        0x2A3441
    };

    // Scale font tightly with widget dimensions so text never clips at 70..150% or any DPI.
    let font_size = ((w.font_size_pt as f32 * 1.05).clamp(10.0, 15.0) * scale).clamp(8.5, 20.0);
    let unit_size = (font_size * 0.72).clamp(7.5, 13.5);
    let sym_w = (font_size * 0.82).clamp(7.5, 14.5);
    let (ui_font, num_font, weight) = resolved_widget_fonts(w);
    let pad_x = custom_shape
        .map(|c| c.padding_x as f32 * scale)
        .unwrap_or_else(|| f32::from(w.padding_px.clamp(2, 20)) * scale)
        .clamp(3.0, 32.0);
    let pad_y = custom_shape
        .map(|c| c.padding_y as f32 * scale)
        .unwrap_or_else(|| (f32::from(w.padding_px.clamp(2, 20)) * 0.45 * scale).max(2.0))
        .clamp(2.0, 24.0);
    let gap_sm = (3.0 * scale).clamp(2.0, 6.0);
    let base_opacity = custom_shape
        .map(|c| f32::from(c.bg_opacity_percent) / 100.0)
        .unwrap_or_else(|| f32::from(w.opacity_percent) / 100.0);
    let effective_opacity = if w.colors.transparent_background {
        base_opacity.min(0.84)
    } else {
        base_opacity
    };

    let make_speed_pair =
        |sym: &'static str, num: String, unit: String, color: u32, size_px: f32| {
            let u_sz = (size_px * 0.72).clamp(7.0, 13.5);
            let is_down = sym == down_sym;
            let show_icon = !sym.is_empty()
                || (is_down
                    && (!w.download_icon_image.is_empty() || !w.download_icon_svg.is_empty()))
                || (!is_down && (!w.upload_icon_image.is_empty() || !w.upload_icon_svg.is_empty()));
            div()
                .flex()
                .flex_row()
                .flex_shrink_0()
                .items_center()
                .gap(px(gap_sm))
                .line_height(relative(1.06))
                .font_family(num_font.clone())
                .when(show_icon, |d| {
                    d.child(
                        div()
                            .min_w(px(sym_w * 0.85))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(dir_icon_element(
                                is_down,
                                w,
                                (size_px * 0.92).max(9.0),
                                color,
                                sym,
                            )),
                    )
                })
                .child(
                    div()
                        .font_family(num_font.clone())
                        .font_weight(weight)
                        .text_size(px(size_px))
                        .text_color(rgb(color))
                        .child(num),
                )
                .when(!unit.is_empty(), |d| {
                    d.child(
                        div()
                            .font_family(ui_font.clone())
                            .text_size(px(u_sz))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(muted_hex))
                            .child(unit),
                    )
                })
        };

    let make_speed_row =
        |sym: &'static str, num: String, unit: String, color: u32, size_px: f32| {
            let u_sz = (size_px * 0.72).clamp(7.0, 13.5);
            let is_down = sym == down_sym;
            let show_icon = !sym.is_empty()
                || (is_down
                    && (!w.download_icon_image.is_empty() || !w.download_icon_svg.is_empty()))
                || (!is_down && (!w.upload_icon_image.is_empty() || !w.upload_icon_svg.is_empty()));
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(gap_sm))
                .line_height(relative(1.06))
                .font_family(num_font.clone())
                .when(show_icon, |d| {
                    d.child(
                        div()
                            .min_w(px(sym_w * 0.85))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(dir_icon_element(
                                is_down,
                                w,
                                (size_px * 0.92).max(9.0),
                                color,
                                sym,
                            )),
                    )
                })
                .child(
                    div()
                        .font_family(num_font.clone())
                        .font_weight(weight)
                        .text_size(px(size_px))
                        .text_color(rgb(color))
                        .child(num),
                )
                .when(!unit.is_empty(), |d| {
                    d.child(
                        div()
                            .font_family(ui_font.clone())
                            .text_size(px(u_sz))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(muted_hex))
                            .child(unit),
                    )
                })
        };

    let dl_peak = s.download_history.iter().copied().max().unwrap_or(1).max(1);
    let ul_peak = s.upload_history.iter().copied().max().unwrap_or(1).max(1);
    let combined_peak = dl_peak.max(ul_peak).max(1);

    let (pw, ph) = effective_widget_size(s);
    let refs = crate::widget_shapes::WidgetPaletteRefs::from_settings(s, p);
    let mut root = div().relative().flex().flex_col().overflow_hidden();
    root = if preview {
        root.w(px(pw)).h(px(ph))
    } else {
        root.size_full()
    };

    let click_through_preview = preview && w.lock_position && w.click_through_when_locked;
    let silhouette_only = custom_shape
        .map(|cs| {
            crate::widget_shapes::body_needs_canvas(cs.body_shape)
                || !cs.gradient_end.trim().is_empty()
        })
        .unwrap_or(false);
    if silhouette_only {
        root = root.bg(gpui_kit::rgba(0x00000000));
    } else if !w.colors.transparent_background {
        let bw = custom_shape.map(|c| c.border_width as f32).unwrap_or(1.0);
        if bw > 0.0 {
            root =
                root.bg(rgb(bg_hex))
                    .border(px(bw))
                    .border_color(rgb(if click_through_preview {
                        p.warning
                    } else {
                        border_hex
                    }));
        } else {
            root = root.bg(rgb(bg_hex));
        }
    } else {
        root = root.bg(rgb(bg_hex));
    }

    root = if let Some(cs) = custom_shape {
        root.rounded(px((cs.corner_radius as f32 * scale).clamp(0.0, 64.0)))
    } else {
        apply_corner(root, w.corner, scale)
    };
    root = root.opacity(if click_through_preview {
        effective_opacity.min(0.75)
    } else {
        effective_opacity
    });

    if let Some(header) = top_header {
        root = root.child(header);
    }

    let mut body = div()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .overflow_hidden()
        .flex()
        .flex_col()
        .justify_center();

    if s.monitoring_paused {
        return root.child(
            body.items_center().px(px(pad_x)).child(
                div()
                    .font_family(ui_font.clone())
                    .text_size(px(font_size))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(muted_hex))
                    .child(t(lang, "Dijeda", "Paused")),
            ),
        );
    }

    let take_n = (w.sparkline_points as usize).clamp(14, 30);
    let dot_sz = (6.0 * scale).clamp(4.0, 9.0);
    let status_dot = || {
        div()
            .flex_shrink_0()
            .w(px(dot_sz))
            .h(px(dot_sz))
            .rounded(px(dot_sz / 2.0))
            .bg(rgb(p.success))
    };

    match w.layout {
        WidgetLayout::TwoRow => {
            let first = if w.download_first {
                make_speed_row(
                    down_sym,
                    dl_num.clone(),
                    dl_unit.clone(),
                    down_hex,
                    font_size,
                )
            } else {
                make_speed_row(up_sym, ul_num.clone(), ul_unit.clone(), up_hex, font_size)
            };
            let second = if w.download_first {
                make_speed_row(up_sym, ul_num, ul_unit, up_hex, font_size)
            } else {
                make_speed_row(down_sym, dl_num, dl_unit, down_hex, font_size)
            };
            if w.sparkline {
                body = body.px(px(pad_x)).py(px(pad_y)).child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0 * scale))
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.0 * scale))
                                .child(first)
                                .child(second),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(44.0 * scale))
                                .overflow_hidden()
                                .child(render_bar_trace(
                                    &s.download_history,
                                    take_n,
                                    24.0 * scale,
                                    scale,
                                    down_hex,
                                    border_hex,
                                )),
                        ),
                );
            } else {
                body = body
                    .px(px(pad_x))
                    .py(px(pad_y))
                    .gap(px(2.0 * scale))
                    .child(first)
                    .child(second);
            }
        }
        WidgetLayout::OneRow => {
            let dl = make_speed_pair(down_sym, dl_num, dl_unit, down_hex, font_size);
            let ul = make_speed_pair(up_sym, ul_num, ul_unit, up_hex, font_size);
            let sep = div().w(px(1.)).h(px(12.0 * scale)).bg(rgb(border_hex));
            let row = div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(gap_sm))
                .px(px(pad_x));
            body = body.child(if w.download_first {
                row.child(dl).child(sep).child(ul)
            } else {
                row.child(ul).child(sep).child(dl)
            });
        }
        WidgetLayout::Mini => {
            let (val, color, sym) = match w.mini_value {
                MiniValue::Combined => (
                    s.tick.download_bps.saturating_add(s.tick.upload_bps),
                    down_hex,
                    "",
                ),
                MiniValue::Download => (s.tick.download_bps, down_hex, down_sym),
                MiniValue::Upload => (s.tick.upload_bps, up_hex, up_sym),
            };
            let (num, u) = split_speed_parts(val, w.speed_unit, w.decimals, w.show_units);
            body = body.items_center().px(px(pad_x)).child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(5.0 * scale))
                    .child(status_dot())
                    .child(make_speed_pair(sym, num, u, color, font_size)),
            );
        }
        WidgetLayout::SplitCard => {
            let dl_cell = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(1.5 * scale))
                .child(
                    div()
                        .font_family(ui_font.clone())
                        .text_size(px(unit_size))
                        .line_height(relative(1.05))
                        .text_color(rgb(muted_hex))
                        .child(t(lang, "Unduh", "Down")),
                )
                .child(make_speed_pair(
                    down_sym, dl_num, dl_unit, down_hex, font_size,
                ));
            let ul_cell = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(1.5 * scale))
                .child(
                    div()
                        .font_family(ui_font.clone())
                        .text_size(px(unit_size))
                        .line_height(relative(1.05))
                        .text_color(rgb(muted_hex))
                        .child(t(lang, "Unggah", "Up")),
                )
                .child(make_speed_pair(up_sym, ul_num, ul_unit, up_hex, font_size));
            let divider = div().w(px(1.)).h(px(28.0 * scale)).bg(rgb(border_hex));
            let row = div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .px(px(pad_x * 0.75));
            body = body.child(if w.download_first {
                row.child(dl_cell).child(divider).child(ul_cell)
            } else {
                row.child(ul_cell).child(divider).child(dl_cell)
            });
        }
        WidgetLayout::TaskbarStrip => {
            let sz = (font_size - 0.5).max(8.5);
            let dl = make_speed_pair(down_sym, dl_num, dl_unit, down_hex, sz);
            let ul = make_speed_pair(up_sym, ul_num, ul_unit, up_hex, sz);
            let sep = div().w(px(1.)).h(px(12.0 * scale)).bg(rgb(border_hex));
            let row = div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(gap_sm))
                .px(px(pad_x));
            let row = if w.download_first {
                row.child(dl).child(sep).child(ul)
            } else {
                row.child(ul).child(sep).child(dl)
            };
            let row = if w.show_sys_metrics {
                row.child(div().w(px(1.)).h(px(12.0 * scale)).bg(rgb(border_hex)))
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_family(ui_font.clone())
                            .text_size(px((9.0 * scale).clamp(7.5, 13.0)))
                            .line_height(relative(1.05))
                            .text_color(rgb(muted_hex))
                            .child(format!(
                                "CPU {:.0}%  RAM {:.0}%",
                                s.cpu_percent, s.ram_percent
                            )),
                    )
            } else {
                row
            };
            body = body.child(row);
        }
        WidgetLayout::GraphCard => {
            let top = div()
                .w_full()
                .flex()
                .flex_row()
                .items_baseline()
                .justify_between()
                .gap(px(gap_sm))
                .child(make_speed_pair(
                    down_sym, dl_num, dl_unit, down_hex, font_size,
                ))
                .child(make_speed_pair(
                    up_sym,
                    ul_num,
                    ul_unit,
                    up_hex,
                    (font_size - 1.0).max(8.5),
                ));
            body = body
                .px(px(pad_x))
                .py(px(pad_y + 1.0))
                .gap(px(4.0 * scale))
                .child(top)
                .child(render_bar_trace(
                    &s.download_history,
                    take_n,
                    34.0 * scale,
                    scale,
                    down_hex,
                    border_hex,
                ));
        }
        WidgetLayout::RingGauge => {
            let ring_sz = (44.0 * scale).clamp(30.0, 64.0);
            let inner_sz = (ring_sz - 10.0 * scale).max(20.0);
            let dom_down = s.tick.download_bps >= s.tick.upload_bps;
            let ring_color = if dom_down { down_hex } else { up_hex };
            let pct_val = ((s.tick.download_bps.saturating_add(s.tick.upload_bps) as f64
                / (combined_peak.saturating_mul(2)) as f64)
                * 100.0)
                .clamp(0.0, 99.0);
            let ring = div()
                .flex_shrink_0()
                .w(px(ring_sz))
                .h(px(ring_sz))
                .rounded(px(ring_sz / 2.0))
                .border_2()
                .border_color(rgb(ring_color))
                .bg(rgb(track_hex))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(inner_sz))
                        .h(px(inner_sz))
                        .rounded(px(inner_sz / 2.0))
                        .bg(rgb(bg_hex))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .font_family(num_font.clone())
                                .text_size(px((9.0 * scale).clamp(7.0, 12.0)))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(ring_color))
                                .line_height(relative(1.0))
                                .child(format!("{pct_val:.0}%")),
                        )
                        .child(
                            div()
                                .font_family(ui_font.clone())
                                .text_size(px((6.5 * scale).clamp(5.5, 8.5)))
                                .text_color(rgb(muted_hex))
                                .line_height(relative(1.0))
                                .child("LOAD"),
                        ),
                );
            body = body.px(px(pad_x)).py(px(pad_y)).child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0 * scale))
                    .child(ring)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0 * scale))
                            .child(make_speed_row(
                                down_sym,
                                dl_num,
                                dl_unit,
                                down_hex,
                                (font_size - 1.0).max(8.5),
                            ))
                            .child(make_speed_row(
                                up_sym,
                                ul_num,
                                ul_unit,
                                up_hex,
                                (font_size - 1.0).max(8.5),
                            )),
                    ),
            );
        }
        WidgetLayout::BarMeter => {
            let dl_ratio = s.tick.download_bps as f64 / combined_peak as f64;
            let ul_ratio = s.tick.upload_bps as f64 / combined_peak as f64;
            let bar_h = (5.0 * scale).clamp(3.0, 8.0);
            let sz = (font_size - 0.8).max(8.5);
            body = body
                .px(px(pad_x))
                .py(px(pad_y))
                .gap(px(3.5 * scale))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(1.5 * scale))
                        .child(make_speed_row(down_sym, dl_num, dl_unit, down_hex, sz))
                        .child(render_meter_bar(track_hex, down_hex, dl_ratio, bar_h)),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(1.5 * scale))
                        .child(make_speed_row(up_sym, ul_num, ul_unit, up_hex, sz))
                        .child(render_meter_bar(track_hex, up_hex, ul_ratio, bar_h)),
                );
        }
        WidgetLayout::Ticker => {
            let sz = (font_size - 0.8).max(8.0);
            let (pk_num, pk_unit) =
                split_speed_parts(dl_peak, w.speed_unit, w.decimals, w.show_units);
            let row = div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(gap_sm + 1.0))
                .px(px(pad_x))
                .child(status_dot())
                .child(make_speed_pair(down_sym, dl_num, dl_unit, down_hex, sz))
                .child(div().w(px(1.)).h(px(11.0 * scale)).bg(rgb(border_hex)))
                .child(make_speed_pair(up_sym, ul_num, ul_unit, up_hex, sz))
                .child(div().w(px(1.)).h(px(11.0 * scale)).bg(rgb(border_hex)))
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(num_font.clone())
                        .text_size(px((8.5 * scale).clamp(7.0, 12.0)))
                        .text_color(rgb(muted_hex))
                        .child(format!("Peak {pk_num} {pk_unit}")),
                )
                .when(w.show_sys_metrics, |d| {
                    d.child(div().w(px(1.)).h(px(11.0 * scale)).bg(rgb(border_hex)))
                        .child(
                            div()
                                .flex_shrink_0()
                                .font_family(ui_font.clone())
                                .text_size(px((8.5 * scale).clamp(7.0, 12.0)))
                                .text_color(rgb(muted_hex))
                                .child(format!(
                                    "CPU {:.0}% RAM {:.0}%",
                                    s.cpu_percent, s.ram_percent
                                )),
                        )
                });
            body = body.child(row);
        }
        WidgetLayout::VerticalStack => {
            let sz = (font_size - 0.5).max(8.5);
            body = body
                .px(px(pad_x))
                .py(px(pad_y + 2.0))
                .items_center()
                .gap(px(3.5 * scale))
                .child(make_speed_pair(down_sym, dl_num, dl_unit, down_hex, sz))
                .child(div().w_full().h(px(1.)).bg(rgb(border_hex)))
                .child(make_speed_pair(up_sym, ul_num, ul_unit, up_hex, sz))
                .child(render_bar_trace(
                    &s.download_history,
                    14,
                    20.0 * scale,
                    scale,
                    down_hex,
                    border_hex,
                ));
        }
        WidgetLayout::BadgeIcon => {
            let dom_down = s.tick.download_bps >= s.tick.upload_bps;
            let (val, col, sym) = if dom_down {
                (s.tick.download_bps, down_hex, down_sym)
            } else {
                (s.tick.upload_bps, up_hex, up_sym)
            };
            let (num, u) = split_speed_parts(val, w.speed_unit, w.decimals, w.show_units);
            body = body.items_center().px(px(pad_x * 0.75)).child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0 * scale))
                    .child(
                        div()
                            .w(px((18.0 * scale).clamp(13.0, 26.0)))
                            .h(px((18.0 * scale).clamp(13.0, 26.0)))
                            .rounded(px(9.0 * scale))
                            .bg(rgb(track_hex))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(dir_icon_element(
                                dom_down,
                                w,
                                (10.0 * scale).clamp(8.0, 14.0),
                                col,
                                if sym.is_empty() { "↕" } else { sym },
                            )),
                    )
                    .child(make_speed_pair("", num, u, col, (font_size - 0.5).max(8.5))),
            );
        }
        WidgetLayout::DualSpark => {
            let sz = (font_size - 1.2).max(8.0);
            body = body
                .px(px(pad_x))
                .py(px(pad_y + 1.0))
                .gap(px(3.0 * scale))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0 * scale))
                        .child(
                            div()
                                .w(px(68.0 * scale))
                                .flex_shrink_0()
                                .child(make_speed_pair(down_sym, dl_num, dl_unit, down_hex, sz)),
                        )
                        .child(div().flex_1().min_w_0().child(render_bar_trace(
                            &s.download_history,
                            take_n,
                            20.0 * scale,
                            scale,
                            down_hex,
                            track_hex,
                        ))),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0 * scale))
                        .child(
                            div()
                                .w(px(68.0 * scale))
                                .flex_shrink_0()
                                .child(make_speed_pair(up_sym, ul_num, ul_unit, up_hex, sz)),
                        )
                        .child(div().flex_1().min_w_0().child(render_bar_trace(
                            &s.upload_history,
                            take_n,
                            20.0 * scale,
                            scale,
                            up_hex,
                            track_hex,
                        ))),
                );
        }
        WidgetLayout::CompactHud => {
            let sz = (font_size - 0.8).max(8.5);
            body = body.child(
                div()
                    .w_full()
                    .h_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(gap_sm + 2.0))
                    .px(px(pad_x))
                    .child(
                        div()
                            .flex_shrink_0()
                            .w(px((5.0 * scale).max(4.0)))
                            .h(px((5.0 * scale).max(4.0)))
                            .rounded_full()
                            .bg(rgb(p.accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(gap_sm))
                            .child(make_speed_pair(down_sym, dl_num, dl_unit, down_hex, sz))
                            .child(make_speed_pair(up_sym, ul_num, ul_unit, up_hex, sz)),
                    ),
            );
        }
        WidgetLayout::Capsule
        | WidgetLayout::CapsuleStack
        | WidgetLayout::ChamferHud
        | WidgetLayout::HexBadge
        | WidgetLayout::OrbitalRing
        | WidgetLayout::SpeedometerArc
        | WidgetLayout::DockShelf
        | WidgetLayout::TelemetryDeck
        | WidgetLayout::MatrixGrid
        | WidgetLayout::LedgerList
        | WidgetLayout::MinimalHairline
        | WidgetLayout::RetroTerminal
        | WidgetLayout::NeonFrame
        | WidgetLayout::VerticalBars
        | WidgetLayout::PingSpeedDuo
        | WidgetLayout::GpuMonitorBar
        | WidgetLayout::MemoryFocus
        | WidgetLayout::ClockSpeedBar
        | WidgetLayout::WaveformRibbon
        | WidgetLayout::CornerRibbon => {
            if let Some(node) =
                crate::widget_shapes::render_new_builtin_layout(w.layout, s, p, scale, &refs)
            {
                body = body.child(node);
            }
        }
        WidgetLayout::Custom => {
            if let Some(cs) = custom_shape {
                body = body.child(crate::widget_shapes::render_custom_shape_v2(
                    cs,
                    s,
                    p,
                    scale,
                    &refs,
                    s.active_custom_theme(),
                ));
            } else {
                body = body
                    .px(px(pad_x))
                    .py(px(pad_y))
                    .gap(px(2.0 * scale))
                    .child(make_speed_row(
                        down_sym, dl_num, dl_unit, down_hex, font_size,
                    ))
                    .child(make_speed_row(up_sym, ul_num, ul_unit, up_hex, font_size));
            }
        }
    }

    let mut out = root.child(body);
    let hide_footer_sys = is_strip_layout(w.layout)
        || custom_shape.is_some_and(|cs| {
            cs.show_cpu_ram
                || cs.layout_mode
                    == speed_network_watch_core::custom_assets::ShapeLayoutMode::Freeform
        });
    if w.show_sys_metrics && !hide_footer_sys {
        let right_pad = if !w.lock_position {
            (pad_x + 10.0 * scale).max(14.0 * scale)
        } else {
            pad_x
        };
        out = out.child(
            div()
                .flex_shrink_0()
                .w_full()
                .h(px((17.0 * scale).max(13.0)))
                .pl(px(pad_x))
                .pr(px(right_pad))
                .border_t_1()
                .border_color(rgb(border_hex))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .font_family(ui_font.clone())
                .text_size(px((9.0 * scale).clamp(7.5, 12.5)))
                .line_height(relative(1.05))
                .text_color(rgb(muted_hex))
                .child(format!(
                    "CPU {:.0}%",
                    s.hardware.cpu_percent.max(s.cpu_percent)
                ))
                .child(crate::widget_shapes::footer_ram_label(s)),
        );
    }
    if let Some(grip) = resize_grip {
        out = out.child(grip);
    }
    out
}

impl Render for FloatingWidgetView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx).clone();
        let p = Palette::current(cx);
        let lang = s.settings.language;
        let locked = s.settings.widget.lock_position;
        let show_header = s.settings.widget.show_header;
        let scale = f32::from(s.settings.widget.scale_percent.clamp(70, 150)) / 100.0;
        let bg_hex = hex_u32(&s.settings.widget.colors.background, p.card_bg);
        let muted_hex = readable_muted_for_bg(bg_hex);

        let top_header = if show_header && !is_strip_layout(s.settings.widget.layout) {
            Some(
                div()
                    .flex_shrink_0()
                    .w_full()
                    .h(px((16.0 * scale).max(12.0)))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .px(px(6.0 * scale))
                    .child(
                        div()
                            .text_size(px((9.0 * scale).max(7.5)))
                            .line_height(relative(1.05))
                            .text_color(rgb(muted_hex))
                            .child(if locked {
                                t(lang, "Terkunci", "Locked")
                            } else {
                                "Speed Watch"
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(
                                div()
                                    .px_1()
                                    .text_size(px((9.0 * scale).max(7.5)))
                                    .line_height(relative(1.05))
                                    .text_color(rgb(muted_hex))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            let st = this.state.clone();
                                            st.read(cx).send(UiCommand::ShowMainWindow);
                                        }),
                                    )
                                    .child("□"),
                            )
                            .child(
                                div()
                                    .px_1()
                                    .text_size(px((9.0 * scale).max(7.5)))
                                    .line_height(relative(1.05))
                                    .text_color(rgb(p.danger))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            let st = this.state.clone();
                                            st.read(cx).send(UiCommand::CloseWidgetWindow);
                                        }),
                                    )
                                    .child("×"),
                            ),
                    ),
            )
        } else {
            None
        };

        // Bottom-right resize handle stays active when unlocked, while only painting the `⌟` grip
        // on hover so compact XS/S rounded pill silhouettes stay crisp and unobstructed at rest.
        let show_grip = self.hovered;
        let resize_grip = if !locked {
            Some(
                div()
                    .absolute()
                    .right(px(2.))
                    .bottom(px(2.))
                    .w(px(12.))
                    .h(px(12.))
                    .cursor_nwse_resize()
                    .flex()
                    .items_end()
                    .justify_end()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _w, cx| {
                            cx.stop_propagation();
                            let st = this.state.clone();
                            st.read(cx).send(UiCommand::BeginWidgetResize);
                        }),
                    )
                    .when(show_grip, |d| {
                        d.child(
                            div()
                                .w(px(6.))
                                .h(px(6.))
                                .border_r_2()
                                .border_b_2()
                                .border_color(rgb(muted_hex))
                                .opacity(0.6),
                        )
                    }),
            )
        } else {
            None
        };

        let surface = render_widget_surface_with_header(&s, &p, false, top_header, resize_grip);

        // Drag anywhere (off-thread), Ctrl+Wheel scales 70-150%,
        // double-click opens Home, right-click opens full menu (shape, size, themes).
        let dbl_action = s.settings.widget.double_click_action;
        let mid_action = s.settings.widget.middle_click_action;
        surface
            .id("floating-widget-surface")
            .when_else_cursor(locked)
            .on_hover(cx.listener(|this, is_hovered: &bool, _w, cx| {
                if this.hovered != *is_hovered {
                    this.hovered = *is_hovered;
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _w, cx| {
                if !ev.modifiers.control {
                    return;
                }
                let dy = match ev.delta {
                    ScrollDelta::Lines(pt) => pt.y,
                    ScrollDelta::Pixels(pt) => f32::from(pt.y) / 24.0,
                };
                if dy.abs() < 0.01 {
                    return;
                }
                let cur = this.state.read(cx).settings.widget.scale_percent;
                let next = if dy > 0.0 {
                    cur.saturating_add(5).min(150)
                } else {
                    cur.saturating_sub(5).max(70)
                };
                if next != cur {
                    this.state.read(cx).send(UiCommand::SetWidgetScale(next));
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _w, cx| {
                    let st = this.state.clone();
                    if ev.click_count >= 2 {
                        dispatch_widget_action(st.read(cx), dbl_action);
                    } else if !locked {
                        st.read(cx).send(UiCommand::BeginWidgetDrag);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |this, _ev: &gpui_kit::MouseDownEvent, _w, cx| {
                    let st = this.state.clone();
                    dispatch_widget_action(st.read(cx), mid_action);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _ev, _w, cx| {
                    let st = this.state.clone();
                    st.read(cx).send(UiCommand::OpenWidgetContextMenu);
                }),
            )
    }
}

fn dispatch_widget_action(st: &AppState, action: WidgetAction) {
    let cmd = match action {
        WidgetAction::None => return,
        WidgetAction::OpenDashboard => UiCommand::ShowMainWindow,
        WidgetAction::TogglePause => UiCommand::TogglePauseMonitoring,
        WidgetAction::QuickSpeedTest => UiCommand::StartSpeedTest,
        WidgetAction::CopyLocalIp => UiCommand::CopyLocalIp,
        WidgetAction::CycleLayout => UiCommand::CycleWidgetLayout,
        WidgetAction::CycleTheme => UiCommand::CycleAppSkin,
    };
    st.send(cmd);
}

trait CursorExt: Styled + Sized {
    fn when_else_cursor(self, locked: bool) -> Self {
        if locked {
            self
        } else {
            self.cursor_pointer()
        }
    }
}

impl<T: Styled> CursorExt for T {}
