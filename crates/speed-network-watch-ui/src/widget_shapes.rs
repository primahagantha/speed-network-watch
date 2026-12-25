//! v0.5.0 advanced widget shapes: 20 extra built-in layouts and Schema v2 freeform / silhouette
//! rendering for `CustomWidgetShape` (literal positions, shapes, fonts, icons and formats).

#![forbid(unsafe_code)]

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    canvas, div, linear_color_stop, linear_gradient, point, px, relative, rgb, svg, App, Bounds,
    Div, FontWeight, IntoElement, ParentElement, PathBuilder, Pixels, Styled, Window,
};

use speed_network_watch_core::custom_assets::{
    CustomAppTheme, CustomWidgetShape, ShapeElement, ShapeLayoutMode, WidgetBodyShape,
    WidgetIconStyle,
};
use speed_network_watch_core::hardware::{format_metric_value, metric_ratio, MetricFormat};
use speed_network_watch_core::settings::{IndicatorStyle, WidgetLayout, WidgetSettings};

use crate::state::AppState;
use crate::theme::{hex_u32, readable_muted_for_bg, Palette, NUMERIC_FONT, UI_FONT};

/// Resolves widget UI font, numeric/mono font, and `FontWeight` honoring user overrides.
pub fn resolved_widget_fonts(w: &WidgetSettings) -> (String, String, FontWeight) {
    let ui = if w.font_family.trim().is_empty() {
        UI_FONT.to_owned()
    } else {
        w.font_family.trim().to_owned()
    };
    let num = if w.numeric_font_family.trim().is_empty() {
        NUMERIC_FONT.to_owned()
    } else {
        w.numeric_font_family.trim().to_owned()
    };
    let weight = match w.font_weight {
        0..=449 => FontWeight::NORMAL,
        450..=549 => FontWeight::MEDIUM,
        550..=649 if !w.font_bold => FontWeight::MEDIUM,
        550..=649 => FontWeight::SEMIBOLD,
        650..=749 => FontWeight::BOLD,
        _ => FontWeight::EXTRA_BOLD,
    };
    (ui, num, weight)
}

/// Renders download/upload icon across all 34 widget shapes:
/// custom PNG/WebP -> custom SVG -> selected built-in IconPack SVG -> fallback glyph.
pub fn dir_icon_element(
    is_down: bool,
    w: &WidgetSettings,
    size_px: f32,
    default_color: u32,
    fallback_glyph: &str,
) -> gpui_kit::AnyElement {
    let eff_sz = if w.icon_size_px > 0 {
        f32::from(w.icon_size_px).clamp(8.0, 32.0)
    } else {
        size_px.clamp(8.0, 28.0)
    };
    let tint = {
        let raw = if is_down {
            &w.download_icon_tint
        } else {
            &w.upload_icon_tint
        };
        if raw.trim().is_empty() {
            default_color
        } else {
            hex_u32(raw, default_color)
        }
    };
    let img_uri = if is_down {
        &w.download_icon_image
    } else {
        &w.upload_icon_image
    };
    if let Some(raster) = crate::raster_icon_element(img_uri, eff_sz) {
        return raster.into_any_element();
    }
    let custom_svg = if is_down {
        &w.download_icon_svg
    } else {
        &w.upload_icon_svg
    };
    if !custom_svg.trim().is_empty() {
        return svg()
            .data(custom_svg.as_bytes())
            .size(px(eff_sz))
            .text_color(rgb(tint))
            .flex_shrink_0()
            .into_any_element();
    }
    if w.indicator == IndicatorStyle::Arrows && !w.icon_pack_id.eq_ignore_ascii_case("arrows") {
        if let Some(pack) = speed_network_watch_core::custom_assets::find_icon_pack(&w.icon_pack_id)
        {
            let markup = if is_down {
                pack.download_svg
            } else {
                pack.upload_svg
            };
            return svg()
                .data(markup.as_bytes())
                .size(px(eff_sz))
                .text_color(rgb(tint))
                .flex_shrink_0()
                .into_any_element();
        }
    }
    let (ui_font, _, _) = resolved_widget_fonts(w);
    div()
        .flex_shrink_0()
        .font_family(ui_font)
        .text_size(px(eff_sz))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(tint))
        .child(fallback_glyph.to_owned())
        .into_any_element()
}

pub struct WidgetPaletteRefs {
    pub bg: u32,
    pub muted: u32,
    pub down: u32,
    pub up: u32,
    pub track: u32,
    pub border: u32,
    pub accent: u32,
    pub card_alt: u32,
}

impl WidgetPaletteRefs {
    pub fn from_settings(s: &AppState, p: &Palette) -> Self {
        let w = &s.settings.widget;
        let bg = hex_u32(&w.colors.background, p.card_bg);
        let muted = readable_muted_for_bg(bg);
        Self {
            bg,
            muted,
            down: hex_u32(&w.colors.download_text, p.download),
            up: hex_u32(&w.colors.upload_text, p.upload),
            track: if bg > 0x808080 { 0xDCE3EA } else { 0x2A3441 },
            border: if bg > 0x808080 { 0xCBD3DC } else { 0x2D3748 },
            accent: p.accent,
            card_alt: p.card_alt,
        }
    }
}

fn bar_trace_node(
    history: &std::collections::VecDeque<u64>,
    take_n: usize,
    h_px: f32,
    bar_hex: u32,
    track_hex: u32,
) -> Div {
    let take_n = take_n.clamp(8, 36);
    let vals: Vec<u64> = history
        .iter()
        .rev()
        .take(take_n)
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let max_v = vals.iter().copied().max().unwrap_or(1).max(1);
    let pad = take_n.saturating_sub(vals.len());
    let mut row = div()
        .w_full()
        .h(px(h_px))
        .flex()
        .flex_row()
        .items_end()
        .gap(px(1.0));
    for _ in 0..pad {
        row = row.child(div().flex_1().h(px(2.0)).bg(rgb(track_hex)));
    }
    for v in vals {
        let bh = ((v as f32 / max_v as f32) * h_px).max(2.0);
        row = row.child(div().flex_1().h(px(bh)).bg(rgb(bar_hex)));
    }
    row
}

fn meter_node(track_hex: u32, fill_hex: u32, ratio: f64, h_px: f32) -> Div {
    let r = ratio.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(h_px.max(3.0)))
        .rounded(px(h_px / 2.0))
        .bg(rgb(track_hex))
        .overflow_hidden()
        .child(
            div()
                .w(relative(r as f32))
                .h_full()
                .rounded(px(h_px / 2.0))
                .bg(rgb(fill_hex)),
        )
}

fn txt(s: &str, size: f32, color: u32, font: &str, bold: bool) -> Div {
    div()
        .font_family(font.to_owned())
        .text_size(px(size.max(6.0)))
        .font_weight(if bold {
            FontWeight::BOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(rgb(color))
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .line_height(relative(1.1))
        .child(s.to_owned())
}

fn widget_clock(fmt: &str) -> String {
    let now = jiff::ZonedDateTime::now();
    now.strftime(fmt).to_string()
}

pub fn icon_pair_for_shape(
    cs: &CustomWidgetShape,
    fallback: (&'static str, &'static str),
) -> (String, String) {
    match cs.icon_style {
        WidgetIconStyle::Arrows => ("↓".to_owned(), "↑".to_owned()),
        WidgetIconStyle::Chevrons => ("▾".to_owned(), "▴".to_owned()),
        WidgetIconStyle::Triangles => ("▼".to_owned(), "▲".to_owned()),
        WidgetIconStyle::Minimal => ("·".to_owned(), "·".to_owned()),
        WidgetIconStyle::CustomGlyph => {
            let d = if cs.download_icon.trim().is_empty() {
                fallback.0.to_owned()
            } else {
                cs.download_icon.clone()
            };
            let u = if cs.upload_icon.trim().is_empty() {
                fallback.1.to_owned()
            } else {
                cs.upload_icon.clone()
            };
            (d, u)
        }
        WidgetIconStyle::None => (String::new(), String::new()),
    }
}

fn element_text(el: &ShapeElement, s: &AppState, cs: &CustomWidgetShape, peak_bps: u64) -> String {
    let w = &s.settings.widget;
    let hw = &s.hardware;
    let k = el.kind.as_str();
    let custom = match k {
        "download_value" => Some(speed_network_watch_core::units::format_speed(
            s.tick.download_bps,
            w.speed_unit,
            w.decimals,
        )),
        "upload_value" => Some(speed_network_watch_core::units::format_speed(
            s.tick.upload_bps,
            w.speed_unit,
            w.decimals,
        )),
        "ping" => Some(
            s.ping_result
                .as_ref()
                .and_then(|p| p.avg_ms)
                .or(s.widget_ping_ms)
                .map(|v| format!("{v:.0} ms"))
                .unwrap_or_else(|| "-".to_owned()),
        ),
        "jitter" => Some(
            s.ping_result
                .as_ref()
                .and_then(|p| p.jitter_ms)
                .map(|v| format!("{v:.1} ms"))
                .unwrap_or_else(|| "-".to_owned()),
        ),
        "ip_address" => Some(
            s.network_info
                .as_ref()
                .and_then(|n| n.local_ipv4.clone())
                .unwrap_or_else(|| "-".to_owned()),
        ),
        "gateway" => Some(
            s.network_info
                .as_ref()
                .and_then(|n| n.default_gateway.clone())
                .unwrap_or_else(|| "-".to_owned()),
        ),
        "ssid" => Some(
            s.wifi
                .iter()
                .find(|r| r.is_connected)
                .map(|r| r.ssid.clone())
                .unwrap_or_else(|| "Offline".to_owned()),
        ),
        "adapter" => Some(s.tick.mode_label.clone()),
        "clock" => Some(widget_clock("%H:%M")),
        "date" => Some(widget_clock("%d %b")),
        "label" => Some(if el.text.trim().is_empty() {
            cs.name.clone()
        } else {
            el.text.clone()
        }),
        "custom_icon" => Some(if el.text.trim().is_empty() {
            "✦".to_owned()
        } else {
            el.text.clone()
        }),
        "ram" => Some(match w.ram_display {
            MetricFormat::Percent => format!("{:.0}%", hw.ram_percent),
            MetricFormat::BytesUsed => format_metric_value(
                "ram_used",
                MetricFormat::BytesUsed,
                hw,
                0,
                0,
                0,
                w.speed_unit,
                w.decimals,
                cs.show_units,
            ),
            MetricFormat::PercentAndUsed => format_metric_value(
                "ram_percent",
                MetricFormat::PercentAndUsed,
                hw,
                0,
                0,
                0,
                w.speed_unit,
                w.decimals,
                cs.show_units,
            ),
            _ => format_metric_value(
                "ram_used_total",
                MetricFormat::UsedTotal,
                hw,
                0,
                0,
                0,
                w.speed_unit,
                w.decimals,
                cs.show_units,
            ),
        }),
        _ => None,
    };
    let mut text = custom.unwrap_or_else(|| {
        format_metric_value(
            k,
            el.format,
            hw,
            s.tick.download_bps,
            s.tick.upload_bps,
            peak_bps,
            w.speed_unit,
            w.decimals,
            cs.show_units,
        )
    });
    if !el.prefix.is_empty() {
        text = format!("{}{}", el.prefix, text);
    }
    if !el.suffix.is_empty() {
        text = format!("{}{}", text, el.suffix);
    }
    text
}

fn default_color_for_kind(kind: &str, r: &WidgetPaletteRefs) -> u32 {
    match kind {
        "download" | "download_value" | "meter_dl" | "sparkline" => r.down,
        "upload" | "upload_value" | "meter_ul" | "sparkline_ul" => r.up,
        "label" | "date" | "uptime" | "adapter" | "ssid" | "gateway" | "gpu_name" => r.muted,
        "gpu_percent" | "gpu_vram" | "gpu_vram_used" | "meter_gpu" | "meter_vram" | "gpu_bar" => {
            r.accent
        }
        _ => r.muted,
    }
}

fn is_numeric_kind(kind: &str) -> bool {
    matches!(
        kind,
        "download"
            | "upload"
            | "combined"
            | "download_value"
            | "upload_value"
            | "speed_peak"
            | "cpu_percent"
            | "ram_percent"
            | "ram_used"
            | "ram_total"
            | "ram_used_total"
            | "ram"
            | "gpu_percent"
            | "gpu_vram"
            | "gpu_vram_used"
            | "gpu_vram_total"
            | "disk_used"
            | "disk_free"
            | "disk_percent"
            | "battery_percent"
            | "swap_used"
            | "clock"
            | "ping"
            | "jitter"
            | "uptime"
            | "cpu_ram"
    )
}

fn build_element_content(
    el: &ShapeElement,
    s: &AppState,
    cs: &CustomWidgetShape,
    r: &WidgetPaletteRefs,
    scale: f32,
    custom_theme_svg: &str,
    custom_theme_image: &str,
) -> (Div, u32) {
    let k = el.kind.as_str();
    let color = if el.color.trim().is_empty() {
        default_color_for_kind(k, r)
    } else {
        hex_u32(&el.color, r.muted)
    };
    let w = &s.settings.widget;
    let peak_bps = s
        .download_history
        .iter()
        .chain(s.upload_history.iter())
        .copied()
        .max()
        .unwrap_or(1)
        .max(1);
    let font_family = if !el.font_family.trim().is_empty() {
        el.font_family.clone()
    } else if !cs.font_family.trim().is_empty() {
        cs.font_family.clone()
    } else if is_numeric_kind(k) {
        NUMERIC_FONT.to_owned()
    } else {
        UI_FONT.to_owned()
    };
    let font_size = if el.font_size > 0.0 {
        el.font_size
    } else if cs.font_size_pt > 0.0 {
        cs.font_size_pt
    } else {
        12.0
    } * scale;

    let content = match k {
        "sparkline" => div()
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .child(bar_trace_node(
                &s.download_history,
                24,
                (el.height.max(10.0) * scale * 0.7).max(8.0),
                color,
                r.track,
            )),
        "sparkline_ul" => div()
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .child(bar_trace_node(
                &s.upload_history,
                24,
                (el.height.max(10.0) * scale * 0.7).max(8.0),
                color,
                r.track,
            )),
        "dual_sparkline" => div()
            .w_full()
            .h_full()
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(2.0))
            .child(bar_trace_node(
                &s.download_history,
                20,
                (el.height * scale * 0.3).max(5.0),
                r.down,
                r.track,
            ))
            .child(bar_trace_node(
                &s.upload_history,
                20,
                (el.height * scale * 0.3).max(5.0),
                r.up,
                r.track,
            )),
        "meter_ram" | "ram_bar" | "meter_cpu" | "cpu_bar" | "meter_gpu" | "gpu_bar"
        | "meter_vram" | "disk_bar" => meter_node(
            r.track,
            color,
            metric_ratio(k, &s.hardware),
            (el.height * scale * 0.35).max(4.0),
        ),
        "meter_dl" => {
            let peak = s.download_history.iter().copied().max().unwrap_or(1).max(1);
            meter_node(
                r.track,
                r.down,
                s.tick.download_bps as f64 / peak as f64,
                (el.height * scale * 0.35).max(4.0),
            )
        }
        "meter_ul" => {
            let peak = s.upload_history.iter().copied().max().unwrap_or(1).max(1);
            meter_node(
                r.track,
                r.up,
                s.tick.upload_bps as f64 / peak as f64,
                (el.height * scale * 0.35).max(4.0),
            )
        }
        "meter_combined" => {
            let peak = s.download_history.iter().max().copied().unwrap_or(1).max(1);
            meter_node(
                r.track,
                color,
                ((s.tick.download_bps + s.tick.upload_bps) as f64 / (peak * 2) as f64).min(1.0),
                (el.height * scale * 0.35).max(4.0),
            )
        }
        "divider_h" => div().w_full().h(px(1.0)).bg(rgb(color)),
        "divider_v" => div().h_full().w(px(1.0)).bg(rgb(color)),
        "status_dot" => {
            let dot = (el.height.min(el.width).max(4.0) * scale).max(4.0);
            div().w(px(dot)).h(px(dot)).rounded_full().bg(rgb(r.down))
        }
        "brand_logo" => {
            let sz = el.height.min(el.width).max(12.0) * scale;
            div()
                .w(px(sz))
                .h(px(sz))
                .flex()
                .items_center()
                .justify_center()
                .child(crate::brand_logo_any(
                    sz,
                    custom_theme_svg,
                    custom_theme_image,
                ))
        }
        "custom_icon" if !el.icon_image.trim().is_empty() => {
            let sz = el.height.min(el.width).max(12.0) * scale;
            if let Some(raster) = crate::raster_icon_element(&el.icon_image, sz) {
                div()
                    .w(px(sz))
                    .h(px(sz))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(raster)
            } else {
                let text = element_text(el, s, cs, peak_bps);
                txt(&text, font_size, color, &font_family, w.font_bold)
            }
        }
        "custom_icon" if !el.icon_svg.trim().is_empty() => {
            let sz = el.height.min(el.width).max(12.0) * scale;
            div()
                .w(px(sz))
                .h(px(sz))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .data(el.icon_svg.as_bytes())
                        .size(px(sz))
                        .text_color(rgb(color)),
                )
        }
        "download" | "download_value" if !cs.download_icon_image.trim().is_empty() => {
            let text = element_text(el, s, cs, peak_bps);
            let sz = (font_size * 1.1).max(10.0);
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px((4.0 * scale).max(2.0)))
                .when_some(
                    crate::raster_icon_element(&cs.download_icon_image, sz),
                    |d, img| d.child(img),
                )
                .child(txt(&text, font_size, color, &font_family, w.font_bold))
        }
        "download" | "download_value" if !cs.download_icon_svg.trim().is_empty() => {
            let text = element_text(el, s, cs, peak_bps);
            let sz = (font_size * 1.1).max(10.0);
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px((4.0 * scale).max(2.0)))
                .child(
                    svg()
                        .data(cs.download_icon_svg.as_bytes())
                        .size(px(sz))
                        .text_color(rgb(color))
                        .flex_shrink_0(),
                )
                .child(txt(&text, font_size, color, &font_family, w.font_bold))
        }
        "upload" | "upload_value" if !cs.upload_icon_image.trim().is_empty() => {
            let text = element_text(el, s, cs, peak_bps);
            let sz = (font_size * 1.1).max(10.0);
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px((4.0 * scale).max(2.0)))
                .when_some(
                    crate::raster_icon_element(&cs.upload_icon_image, sz),
                    |d, img| d.child(img),
                )
                .child(txt(&text, font_size, color, &font_family, w.font_bold))
        }
        "upload" | "upload_value" if !cs.upload_icon_svg.trim().is_empty() => {
            let text = element_text(el, s, cs, peak_bps);
            let sz = (font_size * 1.1).max(10.0);
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px((4.0 * scale).max(2.0)))
                .child(
                    svg()
                        .data(cs.upload_icon_svg.as_bytes())
                        .size(px(sz))
                        .text_color(rgb(color))
                        .flex_shrink_0(),
                )
                .child(txt(&text, font_size, color, &font_family, w.font_bold))
        }
        _ => {
            let text = element_text(el, s, cs, peak_bps);
            txt(&text, font_size, color, &font_family, w.font_bold)
        }
    };
    (content, color)
}

fn body_silhouette_points(shape: WidgetBodyShape, w: f32, h: f32) -> Vec<(f32, f32)> {
    match shape {
        WidgetBodyShape::Hexagon => vec![
            (w * 0.08, 0.0),
            (w * 0.92, 0.0),
            (w, h * 0.5),
            (w * 0.92, h),
            (w * 0.08, h),
            (0.0, h * 0.5),
        ],
        WidgetBodyShape::Octagon => {
            let cx = w * 0.16;
            let cy = h * 0.24;
            vec![
                (cx, 0.0),
                (w - cx, 0.0),
                (w, cy),
                (w, h - cy),
                (w - cx, h),
                (cx, h),
                (0.0, h - cy),
                (0.0, cy),
            ]
        }
        WidgetBodyShape::Parallelogram => {
            let skew = (w * 0.12).min(h * 0.6);
            vec![(skew, 0.0), (w, 0.0), (w - skew, h), (0.0, h)]
        }
        WidgetBodyShape::Chamfer => {
            let c = (w.min(h) * 0.22).min(22.0);
            vec![
                (c, 0.0),
                (w, 0.0),
                (w, h - c),
                (w - c, h),
                (0.0, h),
                (0.0, c),
            ]
        }
        WidgetBodyShape::Ticket => {
            let r = (h * 0.18).min(18.0);
            // Notched ticket polygon approximated with 24 vertices around two side semicircle cutouts.
            let mut pts = vec![(0.0, 0.0), (w, 0.0), (w, h * 0.5 - r)];
            for i in 1..=8 {
                let a = -std::f32::consts::FRAC_PI_2 + (std::f32::consts::PI * i as f32 / 8.0);
                pts.push((w - r + r * a.cos(), h * 0.5 + r * a.sin()));
            }
            pts.push((w, h));
            pts.push((0.0, h));
            pts.push((0.0, h * 0.5 + r));
            for i in 1..=8 {
                let a = std::f32::consts::FRAC_PI_2 + (std::f32::consts::PI * i as f32 / 8.0);
                pts.push((r + r * a.cos(), h * 0.5 + r * a.sin()));
            }
            pts
        }
        WidgetBodyShape::Arch => {
            let mut pts = Vec::new();
            let rx = w / 2.0;
            let ry = (w * 0.5).min(h * 0.45);
            let cy = ry;
            for i in 0..=24 {
                let a = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 24.0;
                pts.push((rx + rx * a.cos(), cy + ry * a.sin()));
            }
            pts.push((w, h));
            pts.push((0.0, h));
            pts
        }
        WidgetBodyShape::Circle | WidgetBodyShape::Ellipse => {
            let mut pts = Vec::new();
            for i in 0..48 {
                let a = std::f32::consts::TAU * i as f32 / 48.0;
                pts.push((
                    w * 0.5 + (w * 0.49) * a.cos(),
                    h * 0.5 + (h * 0.49) * a.sin(),
                ));
            }
            pts
        }
        WidgetBodyShape::Capsule => {
            let r = h * 0.5;
            let mut pts = Vec::new();
            for i in 0..=12 {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 12.0;
                pts.push((w - r + r * a.cos(), h * 0.5 + r * a.sin()));
            }
            for i in 0..=12 {
                let a = std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 12.0;
                pts.push((r + r * a.cos(), h * 0.5 + r * a.sin()));
            }
            pts
        }
        WidgetBodyShape::RoundedRect => vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)],
    }
}

pub fn body_needs_canvas(shape: WidgetBodyShape) -> bool {
    !matches!(shape, WidgetBodyShape::RoundedRect)
}

pub fn silhouette_canvas(
    shape: WidgetBodyShape,
    bg_hex: u32,
    _accent_hex: u32,
    gradient_end_hex: Option<u32>,
    border_hex: u32,
    border_w: f32,
) -> impl IntoElement {
    canvas(
        move |_b: Bounds<Pixels>, _w: &mut Window, _cx: &mut App| (),
        move |b: Bounds<Pixels>, _prep, window: &mut Window, _cx: &mut App| {
            let w = b.size.width.as_f32();
            let h = b.size.height.as_f32();
            let ox = b.origin.x.as_f32();
            let oy = b.origin.y.as_f32();
            let pts: Vec<gpui_kit::Point<Pixels>> = body_silhouette_points(shape, w, h)
                .into_iter()
                .map(|(x, y)| point(px(x + ox), px(y + oy)))
                .collect();
            let mut builder = PathBuilder::fill();
            builder.add_polygon(&pts, true);
            if let Ok(path) = builder.build() {
                if let Some(gend) = gradient_end_hex {
                    window.paint_path(
                        path,
                        linear_gradient(
                            115.0,
                            linear_color_stop(rgb(bg_hex), 0.0),
                            linear_color_stop(rgb(gend), 1.0),
                        ),
                    );
                } else {
                    window.paint_path(path, rgb(bg_hex));
                }
            }
            if border_w > 0.0 {
                let mut sb = PathBuilder::stroke(px(border_w));
                sb.add_polygon(&pts, true);
                if let Ok(sp) = sb.build() {
                    window.paint_path(sp, rgb(border_hex));
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

fn arc_gauge_canvas(
    ratio: f64,
    track_hex: u32,
    fill_hex: u32,
    accent_hex: u32,
    start_frac: f64,
    sweep_frac: f64,
    thickness: f32,
) -> impl IntoElement {
    canvas(
        move |_b: Bounds<Pixels>, _w: &mut Window, _cx: &mut App| (),
        move |b: Bounds<Pixels>, _prep, window: &mut Window, _cx: &mut App| {
            let w = b.size.width.as_f32();
            let h = b.size.height.as_f32();
            let ox = b.origin.x.as_f32();
            let oy = b.origin.y.as_f32();
            let cx = ox + w * 0.5;
            let cy = oy + h * 0.78;
            let radius = (w * 0.44).min(h * 0.72).max(10.0);
            let start_angle = std::f32::consts::PI + std::f32::consts::PI * start_frac as f32;
            let end_angle = start_angle + std::f32::consts::PI * sweep_frac as f32;
            let ring_pts = |a0: f32, a1: f32| -> Vec<gpui_kit::Point<Pixels>> {
                (0..=48)
                    .map(|i| {
                        let t = i as f32 / 48.0;
                        let a = a0 + (a1 - a0) * t;
                        point(px(cx + radius * a.cos()), px(cy + radius * a.sin()))
                    })
                    .collect()
            };
            let mut tb = PathBuilder::stroke(px(thickness));
            tb.add_polygon(
                &ring_pts(start_angle, start_angle + std::f32::consts::PI),
                false,
            );
            if let Ok(tp) = tb.build() {
                window.paint_path(tp, rgb(track_hex));
            }
            let frac_end = start_angle + (end_angle - start_angle) * ratio.clamp(0.0, 1.0) as f32;
            if ratio > 0.005 {
                let mut fb = PathBuilder::stroke(px(thickness));
                fb.add_polygon(&ring_pts(start_angle, frac_end), false);
                if let Ok(fp) = fb.build() {
                    window.paint_path(fp, rgb(fill_hex));
                }
            }
            // Needle at current ratio
            let na = frac_end;
            let nx = cx + (radius - thickness - 2.0) * na.cos();
            let ny = cy + (radius - thickness - 2.0) * na.sin();
            let mut nb = PathBuilder::stroke(px(2.5));
            nb.move_to(point(px(cx), px(cy)));
            nb.line_to(point(px(nx), px(ny)));
            if let Ok(np) = nb.build() {
                window.paint_path(np, rgb(accent_hex));
            }
        },
    )
    .w_full()
    .h_full()
}

/// Renders the 20 new built-in `WidgetLayout` shapes. Returns `None` for legacy layouts.
pub fn render_new_builtin_layout(
    layout: WidgetLayout,
    s: &AppState,
    _p: &Palette,
    scale: f32,
    r: &WidgetPaletteRefs,
) -> Option<Div> {
    let w = &s.settings.widget;
    let (dlsym, ulsym) = match w.indicator {
        speed_network_watch_core::settings::IndicatorStyle::Arrows => ("↓", "↑"),
        speed_network_watch_core::settings::IndicatorStyle::BoldArrows => ("⬇", "⬆"),
        speed_network_watch_core::settings::IndicatorStyle::Chevrons => ("▾", "▴"),
        speed_network_watch_core::settings::IndicatorStyle::Triangles => ("▼", "▲"),
        speed_network_watch_core::settings::IndicatorStyle::Angles => ("‹", "›"),
        speed_network_watch_core::settings::IndicatorStyle::Circles => ("●", "○"),
        speed_network_watch_core::settings::IndicatorStyle::Letters => ("D", "U"),
        speed_network_watch_core::settings::IndicatorStyle::None => ("", ""),
    };
    let (_, mono_owned, resolved_w) = resolved_widget_fonts(w);
    let mono = mono_owned.as_str();
    let num_sz = (12.5 * scale).clamp(9.0, 20.0);
    let big_sz = (17.0 * scale).clamp(12.0, 26.0);
    let lbl_sz = (8.5 * scale).clamp(6.5, 12.0);
    let fsz = (w.font_size_pt as f32 * scale).clamp(9.0, 22.0);
    let ram_txt = match w.ram_display {
        MetricFormat::Percent => format!("RAM {:.0}%", s.hardware.ram_percent),
        MetricFormat::BytesUsed => format!(
            "RAM {}",
            speed_network_watch_core::units::format_bytes_iec(s.hardware.ram_used_bytes)
        ),
        MetricFormat::PercentAndUsed => format!(
            "RAM {:.0}% · {}",
            s.hardware.ram_percent,
            speed_network_watch_core::units::format_bytes_iec(s.hardware.ram_used_bytes)
        ),
        _ => format!(
            "RAM {} / {}",
            speed_network_watch_core::units::format_bytes_iec(s.hardware.ram_used_bytes),
            speed_network_watch_core::units::format_bytes_iec(s.hardware.ram_total_bytes)
        ),
    };
    let gpu_pct_txt = s
        .hardware
        .gpu_percent
        .map(|v| format!("{v:.0}%"))
        .unwrap_or_else(|| "-".to_owned());
    let speed_pair = |sym: &str, bps: u64, color: u32, sz: f32| {
        let is_down = sym == dlsym;
        let full = speed_network_watch_core::units::format_speed(bps, w.speed_unit, w.decimals);
        let txt_full = if w.show_units {
            full
        } else {
            full.split_whitespace().next().unwrap_or("0").to_owned()
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(3.5 * scale))
            .font_family(mono.to_owned())
            .when(
                !sym.is_empty()
                    || !w.download_icon_image.is_empty()
                    || !w.download_icon_svg.is_empty(),
                |d| {
                    d.child(dir_icon_element(
                        is_down,
                        w,
                        (sz * 0.9).max(9.0),
                        color,
                        sym,
                    ))
                },
            )
            .child(
                div()
                    .font_family(mono.to_owned())
                    .text_size(px(sz))
                    .font_weight(resolved_w)
                    .text_color(rgb(color))
                    .child(txt_full),
            )
    };

    let body = match layout {
        WidgetLayout::Capsule => div()
            .w_full()
            .h_full()
            .rounded_full()
            .border(px(1.5))
            .border_color(rgb(r.accent))
            .px(px(14.0 * scale))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(speed_pair(dlsym, s.tick.download_bps, r.down, num_sz))
            .child(div().w(px(1.0)).h(px(16.0 * scale)).bg(rgb(r.track)))
            .child(speed_pair(ulsym, s.tick.upload_bps, r.up, num_sz)),

        WidgetLayout::CapsuleStack => div()
            .w_full()
            .h_full()
            .px(px(8.0 * scale))
            .py(px(6.0 * scale))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(5.0 * scale))
            .child(
                div()
                    .w_full()
                    .rounded_full()
                    .bg(rgb(blend_dark(r.bg, r.down, 0.18)))
                    .px(px(11.0 * scale))
                    .py(px(3.0 * scale))
                    .child(speed_pair(
                        dlsym,
                        s.tick.download_bps,
                        r.down,
                        num_sz * 0.92,
                    )),
            )
            .child(
                div()
                    .w_full()
                    .rounded_full()
                    .bg(rgb(blend_dark(r.bg, r.up, 0.18)))
                    .px(px(11.0 * scale))
                    .py(px(3.0 * scale))
                    .child(speed_pair(ulsym, s.tick.upload_bps, r.up, num_sz * 0.92)),
            )
            .child(
                div()
                    .px(px(6.0 * scale))
                    .child(txt(&ram_txt, lbl_sz, r.muted, mono, false)),
            ),

        WidgetLayout::ChamferHud => div()
            .w_full()
            .h_full()
            .m(px(2.0 * scale))
            .border(px(2.0))
            .border_color(rgb(r.accent))
            .px(px(12.0 * scale))
            .py(px(4.0 * scale))
            .flex()
            .flex_col()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(txt(
                        "▰ NET-TELEMETRY // LINK",
                        lbl_sz * 0.92,
                        r.accent,
                        mono,
                        true,
                    ))
                    .child(txt(
                        &format!("GPU {}", gpu_pct_txt),
                        lbl_sz * 0.92,
                        r.muted,
                        mono,
                        false,
                    )),
            )
            .child(div().mt(px(2.0 * scale)).child(speed_pair(
                dlsym,
                s.tick.download_bps,
                r.down,
                big_sz,
            )))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(speed_pair(ulsym, s.tick.upload_bps, r.up, num_sz * 0.95))
                    .child(txt(
                        &format!("CPU {:.0}%", s.hardware.cpu_percent),
                        lbl_sz,
                        r.muted,
                        mono,
                        false,
                    )),
            ),

        WidgetLayout::HexBadge => div()
            .w_full()
            .h_full()
            .px(px(10.0 * scale))
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(px(10.0 * scale))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0 * scale))
                    .child(txt("▲ UL", lbl_sz, r.up, mono, true))
                    .child(txt(
                        &format_speed_short(s.tick.upload_bps, s),
                        fsz * 0.95,
                        r.up,
                        mono,
                        true,
                    ))
                    .child(txt(
                        &format!("CPU {:.0}%", s.hardware.cpu_percent),
                        lbl_sz * 0.9,
                        r.muted,
                        mono,
                        false,
                    )),
            )
            .child(div().w(px(1.0)).h(px(44.0 * scale)).bg(rgb(r.accent)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0 * scale))
                    .child(txt("DOWNLOAD", lbl_sz, r.muted, mono, true))
                    .child(speed_pair(dlsym, s.tick.download_bps, r.down, big_sz))
                    .child(meter_node(r.track, r.down, meter_dl_ratio(s), 4.0)),
            ),

        WidgetLayout::OrbitalRing => {
            let ratio = (s.tick.download_bps + s.tick.upload_bps) as f64 / meter_dl_peak(s) as f64;
            div()
                .w_full()
                .h_full()
                .flex()
                .flex_row()
                .items_center()
                .px(px(12.0 * scale))
                .gap(px(10.0 * scale))
                .child(
                    div()
                        .w(px(66.0 * scale))
                        .h(px(72.0 * scale))
                        .flex_shrink_0()
                        .relative()
                        .child(arc_gauge_canvas(
                            ratio.min(1.0),
                            r.track,
                            r.accent,
                            r.up,
                            0.0,
                            1.0,
                            5.0 * scale,
                        ))
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .pb(px(12.0 * scale))
                                .child(txt(
                                    &speed_number_only(s.tick.download_bps, s),
                                    12.0 * scale,
                                    r.down,
                                    mono,
                                    true,
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0 * scale))
                        .flex_1()
                        .child(speed_pair(dlsym, s.tick.download_bps, r.down, num_sz))
                        .child(speed_pair(ulsym, s.tick.upload_bps, r.up, num_sz * 0.92))
                        .child(txt(&ram_txt, lbl_sz, r.muted, mono, false)),
                )
        }

        WidgetLayout::SpeedometerArc => {
            let ratio = s.tick.download_bps as f64 / meter_dl_peak(s) as f64;
            div()
                .w_full()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(164.0 * scale))
                        .h(px(62.0 * scale))
                        .relative()
                        .child(arc_gauge_canvas(
                            ratio.min(1.0),
                            r.track,
                            r.down,
                            r.up,
                            0.0,
                            1.0,
                            7.0 * scale,
                        ))
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .flex()
                                .items_end()
                                .justify_center()
                                .pb(px(2.0 * scale))
                                .child(txt(
                                    &speed_number_only(s.tick.download_bps, s),
                                    big_sz * 0.95,
                                    r.down,
                                    mono,
                                    true,
                                )),
                        ),
                )
                .child(
                    div()
                        .w(px(150.0 * scale))
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(txt(
                            &format!("UL {}", speed_number_only(s.tick.upload_bps, s)),
                            lbl_sz,
                            r.up,
                            mono,
                            false,
                        ))
                        .child(txt(
                            &format!("MAX {}", speed_number_only(meter_dl_peak(s), s)),
                            lbl_sz,
                            r.muted,
                            mono,
                            false,
                        )),
                )
        }

        WidgetLayout::DockShelf => div()
            .w_full()
            .h_full()
            .rounded(px(14.0 * scale))
            .bg(rgb(blend_dark(r.bg, r.card_alt, 0.5)))
            .border(px(1.0))
            .border_color(rgb(r.border))
            .px(px(10.0 * scale))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(dock_icon_tile(
                "↓",
                &speed_number_only(s.tick.download_bps, s),
                r.down,
                scale,
                r,
            ))
            .child(dock_icon_tile(
                "↑",
                &speed_number_only(s.tick.upload_bps, s),
                r.up,
                scale,
                r,
            ))
            .child(dock_icon_tile(
                "C",
                &format!("{:.0}%", s.hardware.cpu_percent),
                r.muted,
                scale,
                r,
            ))
            .child(dock_icon_tile(
                "M",
                &format!("{:.0}%", s.hardware.ram_percent),
                r.accent,
                scale,
                r,
            ))
            .child(dock_icon_tile("G", &gpu_pct_txt, r.accent, scale, r)),

        WidgetLayout::TelemetryDeck => div()
            .w_full()
            .h_full()
            .p(px(8.0 * scale))
            .flex()
            .flex_row()
            .gap(px(6.0 * scale))
            .child(deck_column(
                "NETWORK",
                &speed_number_only(s.tick.download_bps, s),
                &speed_number_only(s.tick.upload_bps, s),
                "DL / UL",
                r.down,
                scale,
                r,
            ))
            .child(deck_column(
                "PROCESSOR",
                &format!("{:.0}%", s.hardware.cpu_percent),
                &gpu_pct_txt,
                "CPU / GPU",
                r.accent,
                scale,
                r,
            ))
            .child(deck_column(
                "MEMORY",
                &speed_network_watch_core::units::format_bytes_iec(s.hardware.ram_used_bytes),
                &speed_network_watch_core::units::format_bytes_iec(s.hardware.ram_total_bytes),
                "USED / TOTAL",
                r.up,
                scale,
                r,
            )),

        WidgetLayout::MatrixGrid => {
            let tile = |label: &str, val: String, col: u32| {
                div()
                    .flex_1()
                    .min_w_0()
                    .rounded(px(6.0 * scale))
                    .bg(rgb(r.card_alt))
                    .px(px(6.0 * scale))
                    .py(px(3.0 * scale))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(txt(label, lbl_sz * 0.85, r.muted, mono, false))
                    .child(txt(&val, num_sz * 0.9, col, mono, true))
            };
            div()
                .w_full()
                .h_full()
                .p(px(7.0 * scale))
                .flex()
                .flex_col()
                .gap(px(5.0 * scale))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(5.0 * scale))
                        .child(tile(
                            "DOWNLOAD",
                            speed_number_only(s.tick.download_bps, s),
                            r.down,
                        ))
                        .child(tile(
                            "UPLOAD",
                            speed_number_only(s.tick.upload_bps, s),
                            r.up,
                        ))
                        .child(tile(
                            "PING",
                            s.ping_result
                                .as_ref()
                                .and_then(|p| p.avg_ms)
                                .map(|v| format!("{v:.0}ms"))
                                .unwrap_or_else(|| "-".into()),
                            r.muted,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(5.0 * scale))
                        .child(tile(
                            "CPU",
                            format!("{:.0}%", s.hardware.cpu_percent),
                            r.accent,
                        ))
                        .child(tile(
                            "RAM",
                            format!("{:.0}%", s.hardware.ram_percent),
                            r.muted,
                        ))
                        .child(tile("GPU", gpu_pct_txt, r.accent)),
                )
        }

        WidgetLayout::LedgerList => div()
            .w_full()
            .h_full()
            .px(px(12.0 * scale))
            .py(px(6.0 * scale))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(4.0 * scale))
            .child(ledger_row(
                "Download",
                &format_speed_full(s.tick.download_bps, s),
                r.down,
                scale,
            ))
            .child(ledger_row(
                "Upload",
                &format_speed_full(s.tick.upload_bps, s),
                r.up,
                scale,
            ))
            .child(ledger_row(
                "Memory",
                &ram_txt.replace("RAM ", ""),
                r.muted,
                scale,
            ))
            .child(ledger_row("GPU Core", &gpu_pct_txt, r.accent, scale)),

        WidgetLayout::MinimalHairline => div()
            .w_full()
            .h_full()
            .border_b(px(1.0))
            .border_color(rgb(r.accent))
            .px(px(10.0 * scale))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(txt("DOWN", lbl_sz * 0.8, r.muted, UI_FONT, false))
                    .child(txt(
                        &speed_number_only(s.tick.download_bps, s),
                        fsz,
                        r.down,
                        mono,
                        false,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(txt("UP", lbl_sz * 0.8, r.muted, UI_FONT, false))
                    .child(txt(
                        &speed_number_only(s.tick.upload_bps, s),
                        fsz,
                        r.up,
                        mono,
                        false,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(txt("MEM", lbl_sz * 0.8, r.muted, UI_FONT, false))
                    .child(txt(
                        &format!("{:.0}%", s.hardware.ram_percent),
                        fsz,
                        r.muted,
                        mono,
                        false,
                    )),
            ),

        WidgetLayout::RetroTerminal => div()
            .w_full()
            .h_full()
            .px(px(10.0 * scale))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .font_family(mono)
            .child(txt(
                &format!("> rx {}", speed_number_only(s.tick.download_bps, s)),
                num_sz,
                r.down,
                mono,
                false,
            ))
            .child(txt(
                &format!("> tx {}", speed_number_only(s.tick.upload_bps, s)),
                num_sz,
                r.up,
                mono,
                false,
            ))
            .child(txt("█", num_sz * 0.9, r.down, mono, false)),

        WidgetLayout::NeonFrame => div()
            .w_full()
            .h_full()
            .m(px(2.0 * scale))
            .rounded(px(10.0 * scale))
            .border(px(2.0))
            .border_color(rgb(r.down))
            .p(px(3.0 * scale))
            .child(
                div()
                    .w_full()
                    .h_full()
                    .rounded(px(6.0 * scale))
                    .border(px(1.0))
                    .border_color(rgb(r.up))
                    .px(px(10.0 * scale))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(speed_pair(dlsym, s.tick.download_bps, r.down, big_sz * 0.9))
                    .child(speed_pair(ulsym, s.tick.upload_bps, r.up, big_sz * 0.78)),
            ),

        WidgetLayout::VerticalBars => {
            let vbar = |label: &str, ratio: f64, col: u32| {
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_end()
                    .gap(px(3.0 * scale))
                    .child(
                        div()
                            .w(px(20.0 * scale))
                            .h(px(64.0 * scale))
                            .rounded(px(4.0 * scale))
                            .bg(rgb(r.track))
                            .flex()
                            .flex_col()
                            .justify_end()
                            .overflow_hidden()
                            .child(
                                div()
                                    .w_full()
                                    .h(relative(ratio.clamp(0.02, 1.0) as f32))
                                    .bg(rgb(col)),
                            ),
                    )
                    .child(txt(label, lbl_sz * 0.85, r.muted, mono, false))
            };
            div()
                .w_full()
                .h_full()
                .px(px(12.0 * scale))
                .py(px(6.0 * scale))
                .flex()
                .flex_row()
                .gap(px(8.0 * scale))
                .child(vbar("DL", meter_dl_ratio(s), r.down))
                .child(vbar(
                    "UL",
                    (s.tick.upload_bps as f64 / meter_dl_peak(s) as f64).min(1.0),
                    r.up,
                ))
                .child(vbar(
                    "CPU",
                    f64::from(s.hardware.cpu_percent) / 100.0,
                    r.accent,
                ))
                .child(vbar(
                    "GPU",
                    f64::from(s.hardware.gpu_percent.unwrap_or(0.0)) / 100.0,
                    r.up,
                ))
                .child(vbar(
                    "RAM",
                    f64::from(s.hardware.ram_percent) / 100.0,
                    r.muted,
                ))
        }

        WidgetLayout::PingSpeedDuo => {
            let ping_ms = s
                .ping_result
                .as_ref()
                .and_then(|p| p.avg_ms)
                .or(s.widget_ping_ms);
            div()
                .w_full()
                .h_full()
                .p(px(7.0 * scale))
                .flex()
                .flex_row()
                .gap(px(8.0 * scale))
                .child(
                    div()
                        .w(px(76.0 * scale))
                        .rounded(px(8.0 * scale))
                        .bg(rgb(r.card_alt))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .child(txt("PING", lbl_sz * 0.85, r.muted, mono, true))
                        .child(txt(
                            &ping_ms
                                .map(|v| format!("{v:.0}ms"))
                                .unwrap_or_else(|| "-".into()),
                            num_sz,
                            r.accent,
                            mono,
                            true,
                        ))
                        .child(txt(
                            &s.ping_result
                                .as_ref()
                                .and_then(|p| p.jitter_ms)
                                .map(|j| format!("±{j:.1}"))
                                .unwrap_or_else(|| "±-".into()),
                            lbl_sz * 0.85,
                            r.muted,
                            mono,
                            false,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .gap(px(4.0 * scale))
                        .child(speed_pair(dlsym, s.tick.download_bps, r.down, num_sz))
                        .child(speed_pair(ulsym, s.tick.upload_bps, r.up, num_sz * 0.95)),
                )
        }

        WidgetLayout::GpuMonitorBar => div()
            .w_full()
            .h_full()
            .px(px(12.0 * scale))
            .py(px(6.0 * scale))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(4.0 * scale))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(txt("GPU TELEMETRY", lbl_sz, r.accent, mono, true))
                    .child(txt(&gpu_pct_txt, big_sz * 0.9, r.accent, mono, true)),
            )
            .child(meter_node(
                r.track,
                r.accent,
                f64::from(s.hardware.gpu_percent.unwrap_or(0.0)) / 100.0,
                5.0,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(txt(
                        &speed_network_watch_core::hardware::format_metric_value(
                            "gpu_vram",
                            MetricFormat::Auto,
                            &s.hardware,
                            0,
                            0,
                            0,
                            w.speed_unit,
                            w.decimals,
                            w.show_units,
                        ),
                        lbl_sz,
                        r.muted,
                        mono,
                        false,
                    ))
                    .child(txt(
                        &format!(
                            "↓{}  ↑{}",
                            speed_number_only(s.tick.download_bps, s),
                            speed_number_only(s.tick.upload_bps, s)
                        ),
                        lbl_sz,
                        r.down,
                        mono,
                        true,
                    )),
            ),

        WidgetLayout::MemoryFocus => div()
            .w_full()
            .h_full()
            .px(px(12.0 * scale))
            .py(px(6.0 * scale))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(4.0 * scale))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_baseline()
                    .child(txt(
                        &format!("{:.0}%", s.hardware.ram_percent),
                        big_sz,
                        r.down,
                        mono,
                        true,
                    ))
                    .child(txt(
                        &format!(
                            "{} / {}",
                            speed_network_watch_core::units::format_bytes_iec(
                                s.hardware.ram_used_bytes
                            ),
                            speed_network_watch_core::units::format_bytes_iec(
                                s.hardware.ram_total_bytes
                            )
                        ),
                        lbl_sz * 1.05,
                        r.muted,
                        mono,
                        false,
                    )),
            )
            .child(meter_node(
                r.track,
                r.down,
                f64::from(s.hardware.ram_percent) / 100.0,
                6.0,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .child(txt(
                        &format!("CPU {:.0}%", s.hardware.cpu_percent),
                        lbl_sz,
                        r.muted,
                        mono,
                        false,
                    ))
                    .child(txt(
                        &format!(
                            "SWAP {}",
                            speed_network_watch_core::units::format_bytes_iec(
                                s.hardware.swap_used_bytes
                            )
                        ),
                        lbl_sz,
                        r.muted,
                        mono,
                        false,
                    )),
            ),

        WidgetLayout::ClockSpeedBar => div()
            .w_full()
            .h_full()
            .px(px(12.0 * scale))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(txt(&widget_clock("%H:%M"), big_sz, r.accent, mono, true))
                    .child(txt(
                        &widget_clock("%a %d %b"),
                        lbl_sz * 0.9,
                        r.muted,
                        UI_FONT,
                        false,
                    )),
            )
            .child(div().w(px(1.0)).h(px(28.0 * scale)).bg(rgb(r.border)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0 * scale))
                    .child(speed_pair(dlsym, s.tick.download_bps, r.down, num_sz))
                    .child(speed_pair(ulsym, s.tick.upload_bps, r.up, num_sz * 0.88)),
            ),

        WidgetLayout::WaveformRibbon => div()
            .w_full()
            .h_full()
            .relative()
            .p(px(10.0 * scale))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .px(px(6.0 * scale))
                    .py(px(8.0 * scale))
                    .opacity(0.35)
                    .child(bar_trace_node(
                        &s.download_history,
                        32,
                        52.0 * scale,
                        r.down,
                        r.track,
                    )),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h_full()
                    .flex()
                    .flex_row()
                    .items_end()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(txt(
                                "THROUGHPUT WAVEFORM",
                                lbl_sz * 0.9,
                                r.muted,
                                mono,
                                true,
                            ))
                            .child(txt(
                                &format_speed_full(s.tick.download_bps, s),
                                big_sz,
                                r.down,
                                mono,
                                true,
                            )),
                    )
                    .child(txt(
                        &format!("↑ {}", format_speed_short(s.tick.upload_bps, s)),
                        num_sz * 0.9,
                        r.up,
                        mono,
                        true,
                    )),
            ),

        WidgetLayout::CornerRibbon => div()
            .w_full()
            .h_full()
            .relative()
            .overflow_hidden()
            .px(px(12.0 * scale))
            .flex()
            .flex_col()
            .justify_center()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .px(px(8.0 * scale))
                    .py(px(2.0 * scale))
                    .bg(rgb(r.accent))
                    .rounded_bl(px(6.0 * scale))
                    .child(txt(
                        &format!("{:.0}% RAM", s.hardware.ram_percent),
                        lbl_sz * 0.85,
                        r.bg,
                        mono,
                        true,
                    )),
            )
            .child(speed_pair(dlsym, s.tick.download_bps, r.down, num_sz))
            .child(speed_pair(ulsym, s.tick.upload_bps, r.up, num_sz * 0.85)),

        _ => return None,
    };
    Some(body)
}

fn blend_dark(bg: u32, accent: u32, alpha: f32) -> u32 {
    crate::theme::blend_rgb(bg, accent, alpha)
}

fn speed_number_only(bps: u64, s: &AppState) -> String {
    let w = &s.settings.widget;
    let full = speed_network_watch_core::units::format_speed(bps, w.speed_unit, w.decimals);
    full.split_whitespace().next().unwrap_or("0").to_owned()
}

fn format_speed_short(bps: u64, s: &AppState) -> String {
    let w = &s.settings.widget;
    speed_network_watch_core::units::format_speed(bps, w.speed_unit, w.decimals)
}

fn format_speed_full(bps: u64, s: &AppState) -> String {
    let w = &s.settings.widget;
    speed_network_watch_core::units::format_speed(bps, w.speed_unit, w.decimals)
}

fn meter_dl_peak(s: &AppState) -> u64 {
    s.download_history
        .iter()
        .chain(s.upload_history.iter())
        .copied()
        .max()
        .unwrap_or(10_000_000)
        .max(10_000_000)
}

fn meter_dl_ratio(s: &AppState) -> f64 {
    (s.tick.download_bps as f64 / meter_dl_peak(s) as f64).clamp(0.0, 1.0)
}

fn dock_icon_tile(icon: &str, val: &str, col: u32, scale: f32, r: &WidgetPaletteRefs) -> Div {
    div()
        .w(px(38.0 * scale))
        .h(px(40.0 * scale))
        .rounded(px(9.0 * scale))
        .bg(rgb(r.bg))
        .border(px(1.0))
        .border_color(rgb(r.border))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(txt(icon, (12.0 * scale).max(9.0), col, UI_FONT, true))
        .child(txt(
            val,
            (7.5 * scale).max(6.5),
            r.muted,
            NUMERIC_FONT,
            false,
        ))
}

fn deck_column(
    title: &str,
    v1: &str,
    v2: &str,
    foot: &str,
    col: u32,
    scale: f32,
    r: &WidgetPaletteRefs,
) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .rounded(px(8.0 * scale))
        .border_t(px(2.0))
        .border_color(rgb(col))
        .bg(rgb(r.card_alt))
        .p(px(7.0 * scale))
        .flex()
        .flex_col()
        .justify_between()
        .child(txt(
            title,
            (7.5 * scale).max(6.5),
            r.muted,
            NUMERIC_FONT,
            true,
        ))
        .child(txt(v1, (14.0 * scale).max(10.0), col, NUMERIC_FONT, true))
        .child(txt(
            v2,
            (11.0 * scale).max(8.0),
            r.text(),
            NUMERIC_FONT,
            true,
        ))
        .child(txt(
            foot,
            (6.8 * scale).max(6.0),
            r.muted,
            NUMERIC_FONT,
            false,
        ))
}

impl WidgetPaletteRefs {
    fn text(&self) -> u32 {
        if self.bg > 0x808080 {
            0x1E293B
        } else {
            0xE2E8F0
        }
    }
}

fn ledger_row(label: &str, val: &str, col: u32, scale: f32) -> Div {
    div()
        .w_full()
        .flex()
        .flex_row()
        .justify_between()
        .items_baseline()
        .border_b(px(1.0))
        .border_color(rgb(0x2A3340))
        .pb(px(2.0 * scale))
        .child(txt(label, (10.0 * scale).max(8.0), col, UI_FONT, false))
        .child(txt(val, (11.0 * scale).max(8.0), col, NUMERIC_FONT, true))
}

/// Renders a Schema v2 `CustomWidgetShape` into the widget body container.
pub fn render_custom_shape_v2(
    cs: &CustomWidgetShape,
    s: &AppState,
    _p: &Palette,
    scale: f32,
    r: &WidgetPaletteRefs,
    custom_theme: Option<&CustomAppTheme>,
) -> Div {
    let theme_logo_svg = custom_theme.map(|t| t.logo_svg.as_str()).unwrap_or("");
    let theme_logo_image = custom_theme.map(|t| t.logo_image.as_str()).unwrap_or("");

    if cs.layout_mode == ShapeLayoutMode::Freeform {
        let bg_color = hex_u32(
            &custom_theme
                .and_then(|t| {
                    if t.widget_bg.is_empty() {
                        None
                    } else {
                        Some(t.widget_bg.clone())
                    }
                })
                .unwrap_or_default(),
            r.bg,
        );
        let canvas_bg = if s.settings.widget.colors.background.trim().is_empty() {
            bg_color
        } else {
            r.bg
        };
        let border_col = if cs.border_color.trim().is_empty() {
            cs_accent_u32(cs)
        } else {
            hex_u32(&cs.border_color, r.border)
        };
        let grad_end = if cs.gradient_end.trim().is_empty() {
            None
        } else {
            Some(hex_u32(&cs.gradient_end, canvas_bg))
        };
        let needs_canvas = body_needs_canvas(cs.body_shape) || grad_end.is_some();
        let accent = cs_accent_u32(cs);
        let mut stage = div().relative().w_full().h_full().overflow_hidden();
        if needs_canvas {
            stage = stage.child(silhouette_canvas(
                cs.body_shape,
                canvas_bg,
                accent,
                grad_end,
                border_col,
                (cs.border_width as f32).min(4.0) * scale,
            ));
        } else if cs.body_shape == WidgetBodyShape::Capsule {
            // Rounded pill background painted via GPUI style (crisp corners).
            stage = stage.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px((cs.corner_radius.max(20) as f32 * scale).max(8.0)))
                    .bg(rgb(canvas_bg))
                    .when_border(cs.border_width, border_col, scale),
            );
        }

        let mut overlay = div().absolute().inset_0();
        for el in &cs.elements {
            let (content, _col) =
                build_element_content(el, s, cs, r, scale, theme_logo_svg, theme_logo_image);
            let font_size = if el.font_size > 0.0 {
                el.font_size
            } else if cs.font_size_pt > 0.0 {
                cs.font_size_pt
            } else {
                12.0
            } * scale;
            let font_family = if !el.font_family.trim().is_empty() {
                el.font_family.clone()
            } else if !cs.font_family.trim().is_empty() {
                cs.font_family.clone()
            } else if is_numeric_kind(&el.kind) {
                NUMERIC_FONT.to_owned()
            } else {
                UI_FONT.to_owned()
            };
            let mut slot = div()
                .absolute()
                .left(px(el.x * scale))
                .top(px(el.y * scale))
                .w(px((el.width * scale).max(4.0)))
                .h(px((el.height * scale).max(4.0)))
                .flex()
                .flex_row()
                .items_center()
                .overflow_hidden()
                .font_family(font_family)
                .text_size(px(font_size.max(6.0)))
                .opacity((f32::from(el.opacity_percent) / 100.0).clamp(0.1, 1.0));
            if !el.bg_color.trim().is_empty() {
                slot = slot
                    .bg(rgb(hex_u32(&el.bg_color, r.track)))
                    .rounded(px(el.corner_radius.max(0.0) * scale))
                    .px(px(4.0 * scale));
            }
            overlay = overlay.child(slot.child(content));
        }

        if cs.show_cpu_ram
            && !cs.elements.iter().any(|e| {
                matches!(
                    e.kind.as_str(),
                    "cpu" | "cpu_percent" | "ram" | "ram_percent"
                )
            })
        {
            overlay = overlay.child(
                div()
                    .absolute()
                    .right(px((if s.settings.widget.lock_position {
                        10.0
                    } else {
                        15.0
                    }) * scale))
                    .bottom(px(4.0 * scale))
                    .child(txt(
                        &format!("CPU {:.0}% · {}", s.hardware.cpu_percent, ram_short(s)),
                        (8.5 * scale).max(7.0),
                        r.muted,
                        NUMERIC_FONT,
                        false,
                    )),
            );
        }

        return div()
            .w_full()
            .h_full()
            .relative()
            .child(stage)
            .child(overlay);
    }

    // Flex layout mode (v1 slots upgraded with all v2 metric kinds & custom icons).
    let is_vert = cs.orientation == ShapeOrientation::Vertical;
    let pad_x = (cs.padding_x as f32 * scale).clamp(4.0, 28.0);
    let pad_y = (cs.padding_y as f32 * scale).clamp(2.0, 22.0);
    let mut container = div()
        .w_full()
        .h_full()
        .px(px(pad_x))
        .py(px(pad_y))
        .flex()
        .gap(px((5.0 * scale).max(3.0)));
    container = if is_vert {
        container.flex_col().justify_center().items_center()
    } else {
        container
            .flex_row()
            .items_center()
            .justify_center()
            .gap(px((10.0 * scale).max(5.0)))
    };

    let mut rendered = false;
    for slot in &cs.slots {
        let default_el = {
            let mut e = ShapeElement::of(slot, 0.0, 0.0, 100.0, 20.0);
            if slot == "label" {
                e.text = cs.name.clone();
            }
            e
        };
        let (content, _col) = build_element_content(
            &default_el,
            s,
            cs,
            r,
            scale,
            theme_logo_svg,
            theme_logo_image,
        );
        container = container.child(div().min_w_0().child(content));
        rendered = true;
    }
    if cs.show_sparkline && !cs.slots.iter().any(|x| x.contains("sparkline")) {
        container = container.child(div().flex_1().min_w(px(32.0 * scale)).child(bar_trace_node(
            &s.download_history,
            18,
            16.0 * scale,
            r.down,
            r.track,
        )));
    }
    if !rendered {
        container = container
            .child(txt(
                &format_speed_short(s.tick.download_bps, s),
                13.0 * scale,
                r.down,
                NUMERIC_FONT,
                true,
            ))
            .child(txt(
                &format_speed_short(s.tick.upload_bps, s),
                13.0 * scale,
                r.up,
                NUMERIC_FONT,
                true,
            ));
    }
    container
}

fn ram_short(s: &AppState) -> String {
    match s.settings.widget.ram_display {
        MetricFormat::Percent => format!("{:.0}% RAM", s.hardware.ram_percent),
        _ => speed_network_watch_core::units::format_bytes_iec(s.hardware.ram_used_bytes),
    }
}

fn cs_accent_u32(cs: &CustomWidgetShape) -> u32 {
    hex_u32(&cs.accent_color, 0x2DD4BF)
}

use speed_network_watch_core::custom_assets::ShapeOrientation;

trait BorderWhen {
    fn when_border(self, bw: u32, col: u32, scale: f32) -> Self;
}
impl BorderWhen for Div {
    fn when_border(self, bw: u32, col: u32, scale: f32) -> Self {
        if bw == 0 {
            self
        } else {
            self.border(px((bw as f32 * scale).max(1.0)))
                .border_color(rgb(col))
        }
    }
}

/// Footer RAM label honoring `WidgetSettings.ram_display`.
pub fn footer_ram_label(s: &AppState) -> String {
    let hw = &s.hardware;
    match s.settings.widget.ram_display {
        MetricFormat::Percent => format!("RAM {:.0}%", hw.ram_percent),
        MetricFormat::BytesUsed => format!(
            "RAM {}",
            speed_network_watch_core::units::format_bytes_iec(hw.ram_used_bytes)
        ),
        MetricFormat::PercentAndUsed => format!(
            "{:.0}% · {}",
            hw.ram_percent,
            speed_network_watch_core::units::format_bytes_iec(hw.ram_used_bytes)
        ),
        _ => format!(
            "{} / {}",
            speed_network_watch_core::units::format_bytes_iec(hw.ram_used_bytes),
            speed_network_watch_core::units::format_bytes_iec(hw.ram_total_bytes)
        ),
    }
}
