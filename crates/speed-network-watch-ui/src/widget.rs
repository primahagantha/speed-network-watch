//! Floating always-on-top mini speed widget (`FloatingWidgetView`).

use gpui_kit::{
    div, px, rgb, Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Render, Styled, Subscription, Window,
};

use speed_network_watch_core::settings::{IndicatorStyle, MiniValue, WidgetLayout};
use speed_network_watch_core::units::format_speed;

use crate::events::UiCommand;
use crate::state::AppState;
use crate::theme::{bold_weight, hex_u32, NUMERIC_FONT};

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

    fn indicator_pair(style: IndicatorStyle) -> (&'static str, &'static str) {
        match style {
            IndicatorStyle::Arrows => ("↓", "↑"),
            IndicatorStyle::BoldArrows => ("⬇", "⬆"),
            IndicatorStyle::Chevrons => ("▾", "▴"),
            IndicatorStyle::Angles => ("↓", "↑"),
            IndicatorStyle::Triangles => ("▼", "▲"),
            IndicatorStyle::Circles => ("◆", "●"),
            IndicatorStyle::Letters => ("D", "U"),
            IndicatorStyle::None => ("", ""),
        }
    }
}

impl Render for FloatingWidgetView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.state.read(cx).clone();
        let w = &s.settings.widget;
        let (down_sym, up_sym) = Self::indicator_pair(w.indicator);
        let down_text = format!(
            "{}{}",
            if down_sym.is_empty() {
                String::new()
            } else {
                format!("{down_sym} ")
            },
            format_speed(s.tick.download_bps, w.speed_unit, w.decimals)
        );
        let up_text = format!(
            "{}{}",
            if up_sym.is_empty() {
                String::new()
            } else {
                format!("{up_sym} ")
            },
            format_speed(s.tick.upload_bps, w.speed_unit, w.decimals)
        );

        let bg_hex = hex_u32(&w.colors.background, 0x0F172A);
        let down_hex = hex_u32(&w.colors.download_text, 0x22D3EE);
        let up_hex = hex_u32(&w.colors.upload_text, 0xA78BFA);

        let font_size = (w.font_size_pt as f32 * 1.25).max(10.0);
        let weight = bold_weight(w.font_bold);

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
                    .text_color(rgb(0x94A3B8))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, cx| {
                            let st = this.state.clone();
                            st.update(cx, |s, _| s.send(UiCommand::BeginWidgetDrag));
                        }),
                    )
                    .child("Speed Network Watch"),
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
                            .text_color(rgb(0xE2E8F0))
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
                            .text_color(rgb(0xFB7185))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _ev, _window, cx| {
                                    let st = this.state.clone();
                                    st.update(cx, |s, _| s.send(UiCommand::CloseWidgetWindow));
                                }),
                            )
                            .child("✕"),
                    ),
            );

        let speed_row = |down_first: bool, single_row: bool| {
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
            let mut row = div().px_2().flex().items_center().gap_2().justify_between();
            if single_row {
                row = row.flex_row();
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
            WidgetLayout::TwoRow => {
                if w.download_first {
                    speed_row(true, false)
                } else {
                    div()
                        .px_2()
                        .flex_col()
                        .gap_0()
                        .child(
                            div()
                                .font_family(NUMERIC_FONT)
                                .text_color(rgb(up_hex))
                                .font_weight(weight)
                                .text_size(px(font_size))
                                .child(up_text),
                        )
                        .child(
                            div()
                                .font_family(NUMERIC_FONT)
                                .text_color(rgb(down_hex))
                                .font_weight(weight)
                                .text_size(px(font_size))
                                .child(down_text),
                        )
                }
            }
            WidgetLayout::OneRow => speed_row(w.download_first, true),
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
                        .child(format_speed(val, w.speed_unit, w.decimals)),
                )
            }
        };

        div()
            .size_full()
            .flex_col()
            .justify_between()
            .bg(rgb(bg_hex))
            .rounded_md()
            .border_1()
            .border_color(rgb(down_hex))
            .overflow_hidden()
            .child(header)
            .child(
                div()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                    .child(content),
            )
            .child(
                div()
                    .px_2()
                    .pb_1()
                    .text_xs()
                    .text_color(rgb(0x64748B))
                    .child(s.tick.mode_label.clone()),
            )
            .opacity(if w.colors.transparent_background {
                0.92
            } else {
                1.0
            })
    }
}
