//! Floating always-on-top compact speed meter (`FloatingWidgetView`).

use gpui_kit::{
    div, px, rgb, Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Render, Styled, Subscription, Window,
};

use speed_network_watch_core::settings::{IndicatorStyle, MiniValue, WidgetLayout};
use speed_network_watch_core::units::format_speed;

use crate::events::UiCommand;
use crate::state::AppState;
use crate::theme::{bold_weight, hex_u32, readable_muted_for_bg, Palette, NUMERIC_FONT};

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

fn format_widget_speed(
    bps: u64,
    unit: speed_network_watch_core::units::SpeedUnit,
    decimals: u8,
    show_units: bool,
) -> String {
    let full = format_speed(bps, unit, decimals);
    if show_units {
        full
    } else {
        full.split_whitespace().next().unwrap_or(&full).to_owned()
    }
}

impl Render for FloatingWidgetView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx).clone();
        let w = &s.settings.widget;
        let p = Palette::current(cx);
        let (down_sym, up_sym) = Self::indicator_pair(w.indicator);

        let dl_val =
            format_widget_speed(s.tick.download_bps, w.speed_unit, w.decimals, w.show_units);
        let ul_val = format_widget_speed(s.tick.upload_bps, w.speed_unit, w.decimals, w.show_units);
        let down_text = if down_sym.is_empty() {
            dl_val
        } else {
            format!("{down_sym} {dl_val}")
        };
        let up_text = if up_sym.is_empty() {
            ul_val
        } else {
            format!("{up_sym} {ul_val}")
        };

        let bg_hex = hex_u32(&w.colors.background, p.card_bg);
        let muted_hex = readable_muted_for_bg(bg_hex);
        let border_hex = p.border;
        let down_hex = if w.colors.preset == "Custom" && w.colors.download_text == "#E5E7EB" {
            p.download
        } else {
            hex_u32(&w.colors.download_text, p.download)
        };
        let up_hex = if w.colors.preset == "Custom" && w.colors.upload_text == "#E5E7EB" {
            p.upload
        } else {
            hex_u32(&w.colors.upload_text, p.upload)
        };

        let font_size = (w.font_size_pt as f32 * 1.2).max(11.0);
        let weight = bold_weight(w.font_bold);
        let locked = w.lock_position;

        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py(px(2.))
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(rgb(muted_hex))
                    .when_else_cursor(locked)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _window, cx| {
                            if !locked {
                                let st = this.state.clone();
                                st.update(cx, |s, _| s.send(UiCommand::BeginWidgetDrag));
                            }
                        }),
                    )
                    .child(if locked { "SNW (locked)" } else { "SNW" }),
            )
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
                                cx.listener(|this, _ev, _window, cx| {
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
                                cx.listener(|this, _ev, _window, cx| {
                                    let st = this.state.clone();
                                    st.update(cx, |s, _| s.send(UiCommand::CloseWidgetWindow));
                                }),
                            )
                            .child("×"),
                    ),
            );

        let build_row = |down_first: bool, single_row: bool| {
            let dl = div()
                .font_family(NUMERIC_FONT)
                .text_color(rgb(down_hex))
                .font_weight(weight)
                .text_size(px(font_size))
                .child(down_text.clone());
            let ul = div()
                .font_family(NUMERIC_FONT)
                .text_color(rgb(up_hex))
                .font_weight(weight)
                .text_size(px(font_size))
                .child(up_text.clone());
            let mut row = div().px_2().flex().justify_between();
            if single_row {
                row = row.flex_row().items_center().gap_2();
            } else {
                row = row.flex_col().items_start().gap_0();
            }
            if down_first {
                row.child(dl).child(ul)
            } else {
                row.child(ul).child(dl)
            }
        };

        let content = match w.layout {
            WidgetLayout::TwoRow => build_row(w.download_first, false),
            WidgetLayout::OneRow => build_row(w.download_first, true),
            WidgetLayout::Mini => {
                let (val, color) = match w.mini_value {
                    MiniValue::Combined => (
                        s.tick.download_bps.saturating_add(s.tick.upload_bps),
                        down_hex,
                    ),
                    MiniValue::Download => (s.tick.download_bps, down_hex),
                    MiniValue::Upload => (s.tick.upload_bps, up_hex),
                };
                div().px_2().child(
                    div()
                        .font_family(NUMERIC_FONT)
                        .font_weight(weight)
                        .text_size(px(font_size + 2.0))
                        .text_color(rgb(color))
                        .child(format_widget_speed(
                            val,
                            w.speed_unit,
                            w.decimals,
                            w.show_units,
                        )),
                )
            }
        };

        let mut root = div()
            .size_full()
            .flex_col()
            .justify_between()
            .bg(rgb(bg_hex))
            .rounded_md()
            .border_1()
            .border_color(rgb(border_hex))
            .overflow_hidden()
            .child(header)
            .child(content);

        if w.sparkline && !matches!(w.layout, WidgetLayout::Mini) {
            let take_n = (w.sparkline_points as usize).min(24);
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
            let mut bars = div()
                .flex()
                .flex_row()
                .items_end()
                .h(px(12.))
                .gap(px(1.))
                .px_2();
            for v in pts {
                let h = ((v as f64 / max_v as f64) * 10.0 + 2.0) as f32;
                bars = bars.child(div().flex_1().h(px(h)).bg(rgb(down_hex)));
            }
            root = root.child(bars);
        }

        if !matches!(w.layout, WidgetLayout::Mini) {
            root = root.child(
                div()
                    .px_2()
                    .pb_1()
                    .text_xs()
                    .text_color(rgb(muted_hex))
                    .child(s.tick.mode_label.clone()),
            );
        }

        root.opacity(if w.colors.transparent_background {
            0.9
        } else {
            1.0
        })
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
