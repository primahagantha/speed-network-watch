//! Compact, responsively scalable, always-on-top floating speed widget (`FloatingWidgetView`).
//!
//! - Drag anywhere (unless locked) to move smoothly off the UI thread.
//! - Hold Ctrl + mouse wheel (or drag the subtle bottom-right grip when unlocked) to resize `70–150%`.
//! - Right-click for the full quick menu (shape, size, widget theme, app theme, lock, hide).
//! - Double-click to open Home.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, relative, rgb, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Render, ScrollDelta, ScrollEvent, StatefulInteractiveElement,
    Styled, Subscription, Window,
};

use speed_network_watch_core::settings::{IndicatorStyle, MiniValue, WidgetCorner, WidgetLayout};
use speed_network_watch_core::units::format_speed;

use crate::events::UiCommand;
use crate::state::AppState;
use crate::theme::{bold_weight, hex_u32, readable_muted_for_bg, Palette, NUMERIC_FONT, UI_FONT};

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
        WidgetCorner::Pill => d.rounded(px((22.0 * scale).clamp(12.0, 32.0))),
    }
}

/// Shared pure renderer so Settings displays an exact live scaled preview of the real desktop widget.
pub fn render_widget_surface(s: &AppState, p: &Palette, preview: bool) -> Div {
    let w = &s.settings.widget;
    let scale = f32::from(w.scale_percent.clamp(70, 150)) / 100.0;
    let static_header =
        if preview && w.show_header && !matches!(w.layout, WidgetLayout::TaskbarStrip) {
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
                                "Terkunci"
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
    let scale = f32::from(w.scale_percent.clamp(70, 150)) / 100.0;
    let (down_sym, up_sym) = FloatingWidgetView::indicator_pair(w.indicator);

    let (dl_num, dl_unit) =
        split_speed_parts(s.tick.download_bps, w.speed_unit, w.decimals, w.show_units);
    let (ul_num, ul_unit) =
        split_speed_parts(s.tick.upload_bps, w.speed_unit, w.decimals, w.show_units);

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

    // Scale font tightly with widget dimensions so text never clips at 70..150% or any DPI.
    let font_size = ((w.font_size_pt as f32 * 1.05).clamp(10.0, 15.0) * scale).clamp(9.0, 20.0);
    let unit_size = (font_size * 0.74).clamp(7.5, 14.0);
    let sym_w = (font_size * 0.85).clamp(8.0, 15.0);
    let pad_x = (8.0 * scale).clamp(5.0, 14.0);
    let pad_y = (3.0 * scale).clamp(2.0, 8.0);
    let gap_sm = (3.0 * scale).clamp(2.0, 6.0);
    let weight = bold_weight(w.font_bold);
    let effective_opacity = if w.colors.transparent_background {
        (f32::from(w.opacity_percent) / 100.0).min(0.84)
    } else {
        f32::from(w.opacity_percent) / 100.0
    };

    let make_speed_pair =
        |sym: &'static str, num: String, unit: String, color: u32, size_px: f32| {
            let u_sz = (size_px * 0.74).clamp(7.5, 14.0);
            div()
                .flex()
                .flex_row()
                .flex_shrink_0()
                .items_baseline()
                .gap(px(gap_sm))
                .line_height(relative(1.08))
                .font_family(NUMERIC_FONT)
                .when(!sym.is_empty(), |d| {
                    d.child(
                        div()
                            .w(px(sym_w))
                            .font_family(UI_FONT)
                            .text_size(px(size_px))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(color))
                            .child(sym),
                    )
                })
                .child(
                    div()
                        .font_weight(weight)
                        .text_size(px(size_px))
                        .text_color(rgb(color))
                        .child(num),
                )
                .when(!unit.is_empty(), |d| {
                    d.child(
                        div()
                            .font_family(UI_FONT)
                            .text_size(px(u_sz))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(muted_hex))
                            .child(unit),
                    )
                })
        };

    let make_speed_row =
        |sym: &'static str, num: String, unit: String, color: u32, size_px: f32| {
            let u_sz = (size_px * 0.74).clamp(7.5, 14.0);
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_baseline()
                .gap(px(gap_sm))
                .line_height(relative(1.08))
                .font_family(NUMERIC_FONT)
                .when(!sym.is_empty(), |d| {
                    d.child(
                        div()
                            .w(px(sym_w))
                            .font_family(UI_FONT)
                            .text_size(px(size_px))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(color))
                            .child(sym),
                    )
                })
                .child(
                    div()
                        .font_weight(weight)
                        .text_size(px(size_px))
                        .text_color(rgb(color))
                        .child(num),
                )
                .when(!unit.is_empty(), |d| {
                    d.child(
                        div()
                            .font_family(UI_FONT)
                            .text_size(px(u_sz))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(muted_hex))
                            .child(unit),
                    )
                })
        };

    let spark_row = |height_px: f32| {
        let take_n = (w.sparkline_points as usize).clamp(14, 30);
        let pts: Vec<u64> = s
            .download_history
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
                    .min_w(px(1.5))
                    .h(px(2.0))
                    .bg(rgb(border_hex))
                    .rounded_sm(),
            );
        }
        for v in pts {
            let h = ((v as f64 / max_v as f64) * (f64::from(height_px) - 2.0) + 2.0) as f32;
            bars = bars.child(
                div()
                    .flex_1()
                    .min_w(px(1.5))
                    .h(px(h))
                    .bg(rgb(down_hex))
                    .rounded_sm(),
            );
        }
        bars
    };

    let (pw, ph) = w.layout.window_size_scaled(
        w.show_header,
        w.show_sys_metrics,
        w.sparkline,
        w.scale_percent,
    );
    let mut root = div().relative().flex().flex_col().overflow_hidden();
    root = if preview {
        root.w(px(pw)).h(px(ph))
    } else {
        root.size_full()
    };

    let click_through_preview = preview && w.lock_position && w.click_through_when_locked;
    if !w.colors.transparent_background {
        root = root
            .bg(rgb(bg_hex))
            .border_1()
            .border_color(rgb(if click_through_preview {
                p.warning
            } else {
                border_hex
            }));
    } else {
        root = root.bg(rgb(bg_hex));
    }
    root = apply_corner(root, w.corner, scale).opacity(if click_through_preview {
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
                    .font_family(UI_FONT)
                    .text_size(px(font_size))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(muted_hex))
                    .child("Dijeda"),
            ),
        );
    }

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
                                .flex_col()
                                .gap(px(2.0 * scale))
                                .child(first)
                                .child(second),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(48.0 * scale))
                                .overflow_hidden()
                                .child(spark_row(24.0 * scale)),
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
            let dot = (6.0 * scale).clamp(4.0, 9.0);
            body = body.items_center().px(px(pad_x)).child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(5.0 * scale))
                    .child(div().w(px(dot)).h(px(dot)).rounded(px(dot / 2.0)).bg(rgb(
                        if s.monitoring_paused {
                            p.warning
                        } else {
                            p.success
                        },
                    )))
                    .child(make_speed_pair(sym, num, u, color, font_size)),
            );
        }
        WidgetLayout::SplitCard => {
            let dl_cell = div()
                .flex_1()
                .min_w_0()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(1.5 * scale))
                .child(
                    div()
                        .font_family(UI_FONT)
                        .text_size(px(unit_size))
                        .line_height(relative(1.05))
                        .text_color(rgb(muted_hex))
                        .child("Unduh"),
                )
                .child(make_speed_pair(
                    down_sym, dl_num, dl_unit, down_hex, font_size,
                ));
            let ul_cell = div()
                .flex_1()
                .min_w_0()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(1.5 * scale))
                .child(
                    div()
                        .font_family(UI_FONT)
                        .text_size(px(unit_size))
                        .line_height(relative(1.05))
                        .text_color(rgb(muted_hex))
                        .child("Unggah"),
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
                            .font_family(UI_FONT)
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
                .child(spark_row(32.0 * scale));
        }
    }

    let mut out = root.child(body);
    if w.show_sys_metrics && !matches!(w.layout, WidgetLayout::TaskbarStrip) {
        out = out.child(
            div()
                .flex_shrink_0()
                .w_full()
                .h(px((16.0 * scale).max(12.0)))
                .px(px(pad_x))
                .border_t_1()
                .border_color(rgb(border_hex))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .font_family(UI_FONT)
                .text_size(px((9.0 * scale).clamp(7.5, 12.5)))
                .line_height(relative(1.05))
                .text_color(rgb(muted_hex))
                .child(format!("CPU {:.0}%", s.cpu_percent))
                .child(format!("RAM {:.0}%", s.ram_percent)),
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
        let locked = s.settings.widget.lock_position;
        let show_header = s.settings.widget.show_header;
        let scale = f32::from(s.settings.widget.scale_percent.clamp(70, 150)) / 100.0;
        let bg_hex = hex_u32(&s.settings.widget.colors.background, p.card_bg);
        let muted_hex = readable_muted_for_bg(bg_hex);

        let top_header =
            if show_header && !matches!(s.settings.widget.layout, WidgetLayout::TaskbarStrip) {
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
                                .child(if locked { "Terkunci" } else { "Speed Watch" }),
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

        // Drag anywhere (off-thread, zero `RefCell` error), Ctrl+Wheel scales 70–150%,
        // double-click opens Home, right-click opens full menu (shape, size, themes).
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
                        st.read(cx).send(UiCommand::ShowMainWindow);
                    } else if !locked {
                        st.read(cx).send(UiCommand::BeginWidgetDrag);
                    }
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
