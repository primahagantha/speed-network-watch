//! Flexible, customizable always-on-top floating speed widget (`FloatingWidgetView`).
//!
//! Drag from anywhere (unless locked), right-click for the full quick menu, double-click to open Home.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Render, Styled, Subscription, Window,
};

use speed_network_watch_core::settings::{IndicatorStyle, MiniValue, WidgetCorner, WidgetLayout};
use speed_network_watch_core::units::format_speed;

use crate::events::UiCommand;
use crate::state::AppState;
use crate::theme::{bold_weight, hex_u32, readable_muted_for_bg, Palette, UI_FONT};

pub struct FloatingWidgetView {
    pub state: Entity<AppState>,
    _subscription: Subscription,
}

impl FloatingWidgetView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&state, |_this, _obs, cx| cx.notify());
        Self {
            state,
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

fn apply_corner(d: Div, corner: WidgetCorner) -> Div {
    match corner {
        WidgetCorner::Sharp => d.rounded(px(2.)),
        WidgetCorner::Rounded => d.rounded(px(10.)),
        WidgetCorner::Pill => d.rounded(px(22.)),
    }
}

/// Shared pure renderer so Settings displays an exact live preview of the real desktop widget.
pub fn render_widget_surface(s: &AppState, p: &Palette, preview: bool) -> Div {
    let w = &s.settings.widget;
    let static_header =
        if preview && w.show_header && !matches!(w.layout, WidgetLayout::TaskbarStrip) {
            let bg_hex = hex_u32(&w.colors.background, p.card_bg);
            let muted_hex = readable_muted_for_bg(bg_hex);
            Some(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .px_2()
                    .pt(px(3.))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(muted_hex))
                            .child(if w.lock_position {
                                "Terkunci"
                            } else {
                                "Speed Watch"
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .text_xs()
                            .text_color(rgb(muted_hex))
                            .child("□ ×"),
                    ),
            )
        } else {
            None
        };
    render_widget_surface_with_header(s, p, preview, static_header)
}

fn render_widget_surface_with_header(
    s: &AppState,
    p: &Palette,
    preview: bool,
    top_header: Option<Div>,
) -> Div {
    let w = &s.settings.widget;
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

    let font_size = (w.font_size_pt as f32 * 1.18).max(11.0);
    let unit_size = (font_size * 0.76).max(9.5);
    let weight = bold_weight(w.font_bold);
    let effective_opacity = if w.colors.transparent_background {
        (f32::from(w.opacity_percent) / 100.0).min(0.84)
    } else {
        f32::from(w.opacity_percent) / 100.0
    };

    let make_speed_pair =
        |sym: &'static str, num: String, unit: String, color: u32, size_px: f32| {
            let u_sz = (size_px * 0.74).max(9.5);
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .gap(px(4.))
                .font_family(UI_FONT)
                .when(!sym.is_empty(), |d| {
                    d.child(
                        div()
                            .w(px(12.))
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
                            .text_size(px(u_sz))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(muted_hex))
                            .child(unit),
                    )
                })
        };

    let make_speed_row =
        |sym: &'static str, num: String, unit: String, color: u32, size_px: f32| {
            let u_sz = (size_px * 0.74).max(9.5);
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_baseline()
                .gap(px(5.))
                .font_family(UI_FONT)
                .when(!sym.is_empty(), |d| {
                    d.child(
                        div()
                            .w(px(12.))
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
                            .text_size(px(u_sz))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(muted_hex))
                            .child(unit),
                    )
                })
        };

    let spark_row = |height_px: f32| {
        let take_n = (w.sparkline_points as usize).clamp(16, 36);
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
            .gap(px(1.5));
        for _ in 0..empty {
            bars = bars.child(div().flex_1().h(px(1.5)).bg(rgb(border_hex)));
        }
        for v in pts {
            let h = ((v as f64 / max_v as f64) * (f64::from(height_px) - 2.0) + 2.0) as f32;
            bars = bars.child(div().flex_1().h(px(h)).bg(rgb(down_hex)).rounded_sm());
        }
        bars
    };

    let (pw, ph) = w
        .layout
        .window_size_with_options(w.show_header, w.show_sys_metrics);
    let mut root = div().flex().flex_col().overflow_hidden();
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
    root = apply_corner(root, w.corner).opacity(if click_through_preview {
        effective_opacity.min(0.75)
    } else {
        effective_opacity
    });

    if let Some(header) = top_header {
        root = root.child(header);
    }

    let mut body = div().flex_1().flex().flex_col().justify_center();

    if s.monitoring_paused {
        return root.child(
            body.items_center().px_3().child(
                div()
                    .font_family(UI_FONT)
                    .text_xs()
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
                body = body.px_3().py_1().child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().flex_col().gap(px(2.)).child(first).child(second))
                        .child(div().w(px(72.)).child(spark_row(30.0))),
                );
            } else {
                body = body.px_3().py_1().gap(px(2.)).child(first).child(second);
            }
        }
        WidgetLayout::OneRow => {
            let dl = make_speed_pair(down_sym, dl_num, dl_unit, down_hex, font_size);
            let ul = make_speed_pair(up_sym, ul_num, ul_unit, up_hex, font_size);
            let sep = div().w(px(1.)).h(px(16.)).bg(rgb(border_hex));
            let row = div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .px_3();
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
            body = body.items_center().px_3().child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(7.)).h(px(7.)).rounded(px(4.)).bg(rgb(
                        if s.monitoring_paused {
                            p.warning
                        } else {
                            p.success
                        },
                    )))
                    .child(make_speed_pair(sym, num, u, color, font_size + 1.0)),
            );
        }
        WidgetLayout::SplitCard => {
            let dl_cell = div()
                .flex_1()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .child(
                    div()
                        .font_family(UI_FONT)
                        .text_size(px(unit_size))
                        .text_color(rgb(muted_hex))
                        .child("Unduh"),
                )
                .child(make_speed_pair(
                    down_sym, dl_num, dl_unit, down_hex, font_size,
                ));
            let ul_cell = div()
                .flex_1()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .child(
                    div()
                        .font_family(UI_FONT)
                        .text_size(px(unit_size))
                        .text_color(rgb(muted_hex))
                        .child("Unggah"),
                )
                .child(make_speed_pair(up_sym, ul_num, ul_unit, up_hex, font_size));
            let divider = div().w(px(1.)).h(px(36.)).bg(rgb(border_hex));
            let row = div().w_full().flex().flex_row().items_center().px_2();
            body = body.child(if w.download_first {
                row.child(dl_cell).child(divider).child(ul_cell)
            } else {
                row.child(ul_cell).child(divider).child(dl_cell)
            });
        }
        WidgetLayout::TaskbarStrip => {
            let sz = (font_size - 1.0).max(10.5);
            let dl = make_speed_pair(down_sym, dl_num, dl_unit, down_hex, sz);
            let ul = make_speed_pair(up_sym, ul_num, ul_unit, up_hex, sz);
            let sep = div().w(px(1.)).h(px(14.)).bg(rgb(border_hex));
            let row = div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .px_3();
            let row = if w.download_first {
                row.child(dl).child(sep).child(ul)
            } else {
                row.child(ul).child(sep).child(dl)
            };
            let row = if w.show_sys_metrics {
                row.child(div().w(px(1.)).h(px(14.)).bg(rgb(border_hex)))
                    .child(
                        div()
                            .font_family(UI_FONT)
                            .text_size(px(10.))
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
                .gap_2()
                .child(make_speed_pair(
                    down_sym, dl_num, dl_unit, down_hex, font_size,
                ))
                .child(make_speed_pair(
                    up_sym,
                    ul_num,
                    ul_unit,
                    up_hex,
                    (font_size - 1.0).max(10.5),
                ));
            body = body.px_3().py_2().gap_2().child(top).child(spark_row(40.0));
        }
    }

    let root = root.child(body);
    if w.show_sys_metrics && !matches!(w.layout, WidgetLayout::TaskbarStrip) {
        root.child(
            div()
                .w_full()
                .px_3()
                .pb(px(3.))
                .pt(px(2.))
                .border_t_1()
                .border_color(rgb(border_hex))
                .flex()
                .flex_row()
                .justify_between()
                .font_family(UI_FONT)
                .text_size(px(10.))
                .text_color(rgb(muted_hex))
                .child(format!("CPU {:.0}%", s.cpu_percent))
                .child(format!("RAM {:.0}%", s.ram_percent)),
        )
    } else {
        root
    }
}

impl Render for FloatingWidgetView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx).clone();
        let p = Palette::current(cx);
        let locked = s.settings.widget.lock_position;
        let show_header = s.settings.widget.show_header;
        let bg_hex = hex_u32(&s.settings.widget.colors.background, p.card_bg);
        let muted_hex = readable_muted_for_bg(bg_hex);

        let top_header = if show_header
            && !matches!(s.settings.widget.layout, WidgetLayout::TaskbarStrip)
        {
            Some(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .px_2()
                    .pt(px(3.))
                    .child(div().text_xs().text_color(rgb(muted_hex)).child(if locked {
                        "Terkunci"
                    } else {
                        "Speed Watch"
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(
                                div()
                                    .px_1()
                                    .text_xs()
                                    .text_color(rgb(muted_hex))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            let st = this.state.clone();
                                            st.update(cx, |s, _| s.send(UiCommand::ShowMainWindow));
                                        }),
                                    )
                                    .child("□"),
                            )
                            .child(
                                div()
                                    .px_1()
                                    .text_xs()
                                    .text_color(rgb(p.danger))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _ev, _w, cx| {
                                            let st = this.state.clone();
                                            st.update(cx, |s, _| {
                                                s.send(UiCommand::CloseWidgetWindow)
                                            });
                                        }),
                                    )
                                    .child("×"),
                            ),
                    ),
            )
        } else {
            None
        };

        let surface = render_widget_surface_with_header(&s, &p, false, top_header);

        // Drag anywhere on the widget surface (synchronous 4 px deadzone), double-click opens Home, right-click opens full menu.
        surface
            .when_else_cursor(locked)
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
                    st.update(cx, |s, _| s.send(UiCommand::OpenWidgetContextMenu));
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
