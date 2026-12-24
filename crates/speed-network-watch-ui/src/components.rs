//! Reusable pure-GPUI building blocks (no image buffers required for bars or QR matrices).

use gpui_kit::{div, px, rgb, AnyElement, Div, IntoElement, ParentElement, Styled};

use crate::theme::{Palette, NUMERIC_FONT};

pub fn card_shell(p: &Palette) -> Div {
    div()
        .bg(rgb(p.card_bg))
        .border_1()
        .border_color(rgb(p.border))
        .rounded_md()
        .p_4()
}

pub fn badge(label: impl Into<gpui_kit::SharedString>, bg_hex: u32, fg_hex: u32) -> Div {
    div()
        .px_2()
        .py(px(2.))
        .rounded_md()
        .bg(rgb(bg_hex))
        .text_color(rgb(fg_hex))
        .text_xs()
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .child(label.into())
}

pub fn stat_card(
    p: &Palette,
    title: impl Into<gpui_kit::SharedString>,
    value: impl Into<gpui_kit::SharedString>,
    subtitle: impl Into<gpui_kit::SharedString>,
    accent_hex: u32,
) -> Div {
    card_shell(p)
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(div().w(px(4.)).h(px(14.)).rounded_md().bg(rgb(accent_hex)))
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(p.text_muted))
                        .child(title.into()),
                ),
        )
        .child(
            div()
                .font_family(NUMERIC_FONT)
                .text_2xl()
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(rgb(p.text))
                .child(value.into()),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(p.text_muted))
                .child(subtitle.into()),
        )
}

/// Bar-chart sparkline normalized to the maximum value in `values` (each bar is `flex_1`).
pub fn sparkline(p: &Palette, values: &[u64], color_hex: u32, height_px: f32) -> Div {
    let max_v = values.iter().copied().max().unwrap_or(1).max(1);
    let mut row = div()
        .flex()
        .flex_row()
        .items_end()
        .w_full()
        .h(px(height_px))
        .gap(px(1.))
        .bg(rgb(p.card_alt))
        .p(px(4.))
        .rounded_md();
    if values.is_empty() {
        return row;
    }
    for &v in values {
        let ratio = (v as f64 / max_v as f64).clamp(0.0, 1.0);
        let h = (2.0 + ratio * (f64::from(height_px) - 10.0)).max(2.0);
        row = row.child(
            div()
                .flex_1()
                .h(px(h as f32))
                .bg(rgb(color_hex))
                .rounded_md(),
        );
    }
    let _ = p;
    row
}

pub fn progress_bar(track_hex: u32, fill_hex: u32, pct: f64) -> Div {
    let pct = pct.clamp(0.0, 100.0) as f32;
    div()
        .w_full()
        .h(px(8.))
        .rounded_md()
        .bg(rgb(track_hex))
        .flex()
        .flex_row()
        .child(
            div()
                .w(gpui_kit::relative(pct / 100.0))
                .h_full()
                .bg(rgb(fill_hex))
                .rounded_md(),
        )
}

pub fn kv_row(
    p: &Palette,
    key: impl Into<gpui_kit::SharedString>,
    value: impl Into<gpui_kit::SharedString>,
) -> Div {
    div()
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .gap_4()
        .py_1()
        .child(
            div()
                .text_sm()
                .text_color(rgb(p.text_muted))
                .child(key.into()),
        )
        .child(
            div()
                .font_family(NUMERIC_FONT)
                .text_sm()
                .text_color(rgb(p.text))
                .child(value.into()),
        )
}

pub fn section_header(
    p: &Palette,
    title: impl Into<gpui_kit::SharedString>,
    subtitle: impl Into<gpui_kit::SharedString>,
) -> Div {
    div()
        .flex_col()
        .gap_1()
        .mb_3()
        .child(
            div()
                .text_xl()
                .font_weight(gpui_kit::FontWeight::BOLD)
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

/// Renders a QR code with run-length-encoded rows to minimize element count.
pub fn qr_matrix(payload: &str, module_px: f32) -> AnyElement {
    use qrcode::QrCode;
    let Ok(code) = QrCode::new(payload.as_bytes()) else {
        return div().child("QR encode failed").into_any_element();
    };
    let w = code.width();
    let quiet = 2usize;
    let total = w + quiet * 2;
    let outer_px = (total as f32) * module_px;

    let mut grid = div()
        .flex_col()
        .w(px(outer_px))
        .h(px(outer_px))
        .bg(rgb(0xFFFFFF))
        .rounded_md()
        .border_1()
        .border_color(rgb(0xCBD5E1));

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
                0x0F172A
            } else {
                0xFFFFFF
            })));
        }
        grid = grid.child(row);
    }
    grid.into_any_element()
}
