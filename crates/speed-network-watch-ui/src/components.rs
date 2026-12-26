//! Reusable pure-GPUI building blocks following the calm hardware-instrument design system.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{div, px, rgb, AnyElement, Div, FontWeight, IntoElement, ParentElement, Styled};

use crate::theme::{Palette, TagColors, NUMERIC_FONT};

pub fn card_shell(p: &Palette) -> Div {
    div()
        .bg(rgb(p.card_bg))
        .border_1()
        .border_color(rgb(p.border_soft))
        .rounded_lg()
        .p_4()
}

pub fn badge(label: impl Into<gpui_kit::SharedString>, colors: TagColors) -> Div {
    div()
        .flex_shrink_0()
        .px_2()
        .py(px(2.))
        .rounded_sm()
        .bg(rgb(colors.bg))
        .text_color(rgb(colors.fg))
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .child(label.into())
}

pub fn metric_readout(
    p: &Palette,
    label: impl Into<gpui_kit::SharedString>,
    value: impl Into<gpui_kit::SharedString>,
    subtitle: impl Into<gpui_kit::SharedString>,
    value_color: u32,
) -> Div {
    div()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(p.text_muted))
                .child(label.into()),
        )
        .child(
            div()
                .font_family(NUMERIC_FONT)
                .text_2xl()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(value_color))
                .child(value.into()),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(p.text_muted))
                .child(subtitle.into()),
        )
}

pub fn compact_metric_cell(
    p: &Palette,
    label: impl Into<gpui_kit::SharedString>,
    value: impl Into<gpui_kit::SharedString>,
    note: impl Into<gpui_kit::SharedString>,
) -> Div {
    card_shell(p)
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xs()
                .text_color(rgb(p.text_muted))
                .child(label.into()),
        )
        .child(
            div()
                .font_family(NUMERIC_FONT)
                .text_lg()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.text))
                .child(value.into()),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(p.text_muted))
                .child(note.into()),
        )
}

/// Fixed-slot right-aligned bar trace so early samples never stretch into giant slabs.
pub fn sparkline(p: &Palette, values: &[u64], color_hex: u32, height_px: f32) -> Div {
    const SLOTS: usize = 48;
    let slice = if values.len() > SLOTS {
        &values[values.len() - SLOTS..]
    } else {
        values
    };
    let max_v = slice.iter().copied().max().unwrap_or(1).max(1);
    let empty_slots = SLOTS.saturating_sub(slice.len());
    let usable_h = (height_px - 14.0).max(10.0);

    let mut bars = div()
        .relative()
        .flex()
        .flex_row()
        .items_end()
        .w_full()
        .h(px(height_px))
        .gap(px(2.))
        .pt(px(8.))
        .pb(px(4.))
        .px(px(6.))
        .bg(rgb(p.card_alt))
        .border_1()
        .border_color(rgb(p.border_soft))
        .rounded_md();

    for _ in 0..empty_slots {
        bars = bars.child(div().flex_1().h(px(2.)).bg(rgb(p.border_soft)).rounded_sm());
    }
    for &v in slice {
        let ratio = (v as f64 / max_v as f64).clamp(0.0, 1.0);
        let h = (2.0 + ratio * f64::from(usable_h)).max(2.0);
        bars = bars.child(
            div()
                .flex_1()
                .h(px(h as f32))
                .bg(rgb(color_hex))
                .rounded_sm(),
        );
    }
    bars
}

pub fn progress_bar(track_hex: u32, fill_hex: u32, pct: f64) -> Div {
    let pct = pct.clamp(0.0, 100.0) as f32;
    let border_hex = if crate::theme::relative_luminance(track_hex) > 0.4 {
        0xCBD3DC
    } else {
        0x343E4B
    };
    div()
        .w_full()
        .h(px(8.))
        .rounded(px(4.))
        .bg(rgb(track_hex))
        .border_1()
        .border_color(rgb(border_hex))
        .flex()
        .flex_row()
        .overflow_hidden()
        .when(pct >= 0.5, |d| {
            d.child(
                div()
                    .w(gpui_kit::relative(pct / 100.0))
                    .h_full()
                    .rounded(px(4.))
                    .bg(rgb(fill_hex)),
            )
        })
}

pub fn kv_row(
    p: &Palette,
    key: impl Into<gpui_kit::SharedString>,
    value: impl Into<gpui_kit::SharedString>,
) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .gap_3()
        .py_2()
        .border_b_1()
        .border_color(rgb(p.border_soft))
        .child(
            div()
                .flex_shrink_0()
                .text_sm()
                .text_color(rgb(p.text_muted))
                .child(key.into()),
        )
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .font_family(NUMERIC_FONT)
                .text_sm()
                .text_color(rgb(p.text))
                .child(value.into()),
        )
}

/// Compact subtitle strip for pages whose title is already visible in the sticky header.
pub fn page_intro(p: &Palette, subtitle: impl Into<gpui_kit::SharedString>) -> Div {
    div()
        .min_w_0()
        .text_sm()
        .text_color(rgb(p.text_muted))
        .child(subtitle.into())
}

pub fn section_header(
    p: &Palette,
    title: impl Into<gpui_kit::SharedString>,
    subtitle: impl Into<gpui_kit::SharedString>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .mb_1()
        .child(
            div()
                .text_lg()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.text))
                .child(title.into()),
        )
        .child(
            div()
                .text_sm()
                .text_color(rgb(p.text_muted))
                .child(subtitle.into()),
        )
}

/// Renders a QR code with run-length-encoded rows and a 4-module ISO/IEC 18004 quiet zone.
pub fn qr_matrix(payload: &str, module_px: f32) -> AnyElement {
    use qrcode::QrCode;
    let Ok(code) = QrCode::new(payload.as_bytes()) else {
        return div().child("QR encode failed").into_any_element();
    };
    let w = code.width();
    let quiet = 4usize;
    let total = w + quiet * 2;
    let outer_px = (total as f32) * module_px;

    let mut grid = div()
        .flex()
        .flex_col()
        .w(px(outer_px))
        .h(px(outer_px))
        .bg(rgb(0xFFFFFF))
        .rounded_sm()
        .border_1()
        .border_color(rgb(0xCBD2DA));

    for y in 0..total {
        let mut row = div().flex().flex_row();
        let mut x = 0usize;
        while x < total {
            let is_dark = if x < quiet || x >= quiet + w || y < quiet || y >= quiet + w {
                false
            } else {
                code[(x - quiet, y - quiet)] == qrcode::Color::Dark
            };
            let start = x;
            x += 1;
            while x < total {
                let next_dark = if x < quiet || x >= quiet + w || y < quiet || y >= quiet + w {
                    false
                } else {
                    code[(x - quiet, y - quiet)] == qrcode::Color::Dark
                };
                if next_dark != is_dark {
                    break;
                }
                x += 1;
            }
            let span = (x - start) as f32 * module_px;
            row = row.child(div().w(px(span)).h(px(module_px)).bg(rgb(if is_dark {
                0x111316
            } else {
                0xFFFFFF
            })));
        }
        grid = grid.child(row);
    }
    grid.into_any_element()
}
