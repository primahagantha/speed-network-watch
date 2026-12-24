//! Validated JSON schemas for community custom widget shapes and custom app themes.
//!
//! Files live under `<config_dir>/shapes/*.json` and `<config_dir>/themes/*.json`.
//! Pure validation only — filesystem loading lives in `speed-network-watch-services`.
//!
//! Schema v2 adds freeform absolute positioning (`layout_mode: "freeform"` + `elements[]` with
//! `x`, `y`, `width`, `height` in logical canvas pixels), geometric body silhouettes, per-element
//! fonts/colors/formats/icons, inline SVG icon/logo payloads, and theme-level typography/iconography.
//! Schema v1 files deserialize cleanly because every new field has a serde default.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const CUSTOM_ASSET_SCHEMA_VERSION: u32 = 2;
pub const MAX_CUSTOM_ASSET_BYTES: u64 = 256 * 1024;
pub const MAX_CUSTOM_ASSETS_PER_DIR: usize = 64;
pub const MAX_ASSET_ID_LEN: usize = 64;
pub const MAX_ASSET_NAME_LEN: usize = 64;
pub const MAX_ASSET_AUTHOR_LEN: usize = 64;
pub const MAX_ASSET_DESC_LEN: usize = 240;
pub const MAX_SHAPE_SLOTS: usize = 24;
pub const MAX_SHAPE_ELEMENTS: usize = 64;
pub const MAX_SVG_BYTES: usize = 16 * 1024;
pub const MAX_CUSTOM_ICON_BYTES: usize = 64 * 1024;
pub const MIN_CUSTOM_ICON_PX: u32 = 16;
pub const MAX_CUSTOM_ICON_PX: u32 = 512;
pub const MAX_CUSTOM_ICON_ASPECT_RATIO: u32 = 4;

pub const KNOWN_SHAPE_SLOTS: &[&str] = &[
    "download",
    "upload",
    "combined",
    "sparkline",
    "dual_sparkline",
    "cpu",
    "ram",
    "cpu_ram",
    "ping",
    "adapter",
    "status_dot",
    "label",
];

/// Metric and visual element kinds accepted inside `ShapeElement.kind` (and modern `slots`).
pub const KNOWN_ELEMENT_KINDS: &[&str] = &[
    // Speed & throughput
    "download",
    "upload",
    "combined",
    "download_value",
    "upload_value",
    "speed_peak",
    "sparkline",
    "sparkline_ul",
    "dual_sparkline",
    "meter_dl",
    "meter_ul",
    "meter_combined",
    // Hardware & memory
    "cpu",
    "cpu_percent",
    "cpu_bar",
    "meter_cpu",
    "ram",
    "ram_percent",
    "ram_used",
    "ram_total",
    "ram_used_total",
    "ram_bar",
    "meter_ram",
    "cpu_ram",
    "gpu_percent",
    "gpu_bar",
    "meter_gpu",
    "gpu_vram",
    "gpu_vram_used",
    "gpu_vram_total",
    "meter_vram",
    "gpu_name",
    "disk_used",
    "disk_free",
    "disk_percent",
    "disk_bar",
    "swap_used",
    "battery_percent",
    // Network status & diagnostics
    "ping",
    "jitter",
    "ip_address",
    "gateway",
    "ssid",
    "adapter",
    "status_dot",
    // Time & decorative / brand elements
    "clock",
    "date",
    "uptime",
    "label",
    "custom_icon",
    "brand_logo",
    "divider_h",
    "divider_v",
    "chip_bg",
];

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AssetValidationError {
    #[error("unsupported schema_version {0} (expected 1..={CUSTOM_ASSET_SCHEMA_VERSION})")]
    UnsupportedSchemaVersion(u32),
    #[error("invalid asset id '{0}' (use 1..=64 ASCII letters, digits, '-' or '_', no '..')")]
    InvalidId(String),
    #[error("asset name must be non-empty and free of control characters")]
    InvalidName,
    #[error("author must be free of control characters")]
    InvalidAuthor,
    #[error("description must be free of control characters")]
    InvalidDescription,
    #[error("invalid slot '{0}' (use 1..=32 lowercase ASCII letters, digits, '-' or '_')")]
    InvalidSlot(String),
    #[error("unknown element kind '{0}' (see KNOWN_ELEMENT_KINDS)")]
    UnknownElementKind(String),
    #[error("too many elements ({0} > MAX_SHAPE_ELEMENTS)")]
    TooManyElements(usize),
    #[error("invalid hex color for '{field}': '{value}' (expected #RRGGBB or #RGB)")]
    InvalidColor { field: &'static str, value: String },
    #[error("unsafe or oversized SVG markup in '{0}' (scripts, handlers, and external hrefs are forbidden)")]
    UnsafeSvg(&'static str),
    #[error("invalid custom icon image in '{field}': {reason}")]
    InvalidIconImage {
        field: &'static str,
        reason: &'static str,
    },
    #[error("invalid author_url '{0}' (must be empty or start with https://github.com/)")]
    InvalidAuthorUrl(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ShapeOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// How child elements are laid out inside the widget canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ShapeLayoutMode {
    /// Classic flow layout honoring `orientation` and `slots` (v1 behavior).
    #[default]
    Flex,
    /// Literal freeform positioning: every entry in `elements` uses its own `(x, y, width, height)`.
    Freeform,
}

/// Outer body silhouette painted behind widget elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WidgetBodyShape {
    #[default]
    RoundedRect,
    Capsule,
    Circle,
    Ellipse,
    Chamfer,
    Hexagon,
    Octagon,
    Parallelogram,
    Ticket,
    Arch,
}

impl WidgetBodyShape {
    pub const ALL: [WidgetBodyShape; 10] = [
        WidgetBodyShape::RoundedRect,
        WidgetBodyShape::Capsule,
        WidgetBodyShape::Circle,
        WidgetBodyShape::Ellipse,
        WidgetBodyShape::Chamfer,
        WidgetBodyShape::Hexagon,
        WidgetBodyShape::Octagon,
        WidgetBodyShape::Parallelogram,
        WidgetBodyShape::Ticket,
        WidgetBodyShape::Arch,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ElementAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WidgetIconStyle {
    #[default]
    Arrows,
    Chevrons,
    Triangles,
    Minimal,
    CustomGlyph,
    None,
}

/// One positioned element in a v2 widget shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShapeElement {
    pub id: String,
    pub kind: String,
    /// Logical pixel coordinates relative to the widget body top-left (before scale).
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub font_size: f32,
    pub font_family: String,
    /// Optional hex override; empty string inherits kind default.
    pub color: String,
    /// Optional chip/track background hex; empty string for transparent.
    pub bg_color: String,
    pub align: ElementAlign,
    pub format: super::hardware::MetricFormat,
    pub prefix: String,
    pub suffix: String,
    /// Static text for `label`, or glyph/emoji for `custom_icon`.
    pub text: String,
    /// Optional inline SVG for `custom_icon` (sanitized).
    pub icon_svg: String,
    /// Optional base64 PNG/WebP data URI (`<= 64 KB`, `16..=512 px`) for `custom_icon`.
    #[serde(default)]
    pub icon_image: String,
    pub corner_radius: f32,
    pub opacity_percent: u8,
}

impl Default for ShapeElement {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: "download".to_owned(),
            x: 8.0,
            y: 6.0,
            width: 100.0,
            height: 24.0,
            font_size: 0.0,
            font_family: String::new(),
            color: String::new(),
            bg_color: String::new(),
            align: ElementAlign::Left,
            format: super::hardware::MetricFormat::Auto,
            prefix: String::new(),
            suffix: String::new(),
            text: String::new(),
            icon_svg: String::new(),
            icon_image: String::new(),
            corner_radius: 8.0,
            opacity_percent: 100,
        }
    }
}

impl ShapeElement {
    pub fn of(kind: &str, x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            kind: kind.to_owned(),
            x,
            y,
            width,
            height,
            ..Self::default()
        }
    }

    fn sanitize(&mut self, index: usize) -> Result<(), AssetValidationError> {
        self.id = sanitize_text(&self.id, 48).ok_or(AssetValidationError::InvalidName)?;
        if self.id.is_empty() {
            self.id = format!("el-{index}");
        }
        self.kind = self.kind.trim().to_ascii_lowercase();
        if !KNOWN_ELEMENT_KINDS.contains(&self.kind.as_str()) {
            return Err(AssetValidationError::UnknownElementKind(self.kind.clone()));
        }
        self.x = clean_f32(self.x, -2_000.0, 2_000.0, 8.0);
        self.y = clean_f32(self.y, -2_000.0, 2_000.0, 6.0);
        self.width = clean_f32(self.width, 4.0, 1_600.0, 100.0);
        self.height = clean_f32(self.height, 4.0, 1_200.0, 24.0);
        self.font_size = clean_f32(self.font_size, 0.0, 96.0, 0.0);
        if self.font_size > 0.0 && self.font_size < 5.0 {
            self.font_size = 5.0;
        }
        self.font_family = sanitize_font_name(&self.font_family);
        if !self.color.trim().is_empty() {
            self.color = normalize_hex_strict("element.color", &self.color)?;
        } else {
            self.color = String::new();
        }
        if !self.bg_color.trim().is_empty() {
            self.bg_color = normalize_hex_strict("element.bg_color", &self.bg_color)?;
        } else {
            self.bg_color = String::new();
        }
        self.prefix = sanitize_text(&self.prefix, 32).ok_or(AssetValidationError::InvalidName)?;
        self.suffix = sanitize_text(&self.suffix, 32).ok_or(AssetValidationError::InvalidName)?;
        self.text = sanitize_text(&self.text, 64).ok_or(AssetValidationError::InvalidName)?;
        self.icon_svg = sanitize_svg_markup(&self.icon_svg, "element.icon_svg")?;
        self.icon_image = validate_icon_data_uri(&self.icon_image, "element.icon_image")?;
        self.corner_radius = clean_f32(self.corner_radius, 0.0, 200.0, 8.0);
        self.opacity_percent = self.opacity_percent.clamp(10, 100);
        Ok(())
    }
}

fn clean_f32(v: f32, min: f32, max: f32, default: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        default
    }
}

fn sanitize_text(raw: &str, max_chars: usize) -> Option<String> {
    if raw.chars().any(char::is_control) {
        return None;
    }
    Some(raw.trim().chars().take(max_chars).collect())
}

fn sanitize_font_name(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        .take(64)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Parsed metadata for a validated PNG or WebP custom icon data URI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomIconMeta {
    pub mime: &'static str,
    pub width: u32,
    pub height: u32,
    pub bytes: usize,
    pub has_alpha: bool,
}

fn decode_base64_strict(input: &str) -> Result<Vec<u8>, &'static str> {
    let mut clean = Vec::with_capacity(input.len());
    for b in input.bytes() {
        if matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
            continue;
        }
        clean.push(b);
    }
    if clean.is_empty() || clean.len() % 4 != 0 {
        return Err("invalid base64 length");
    }
    let val = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let max_out = (clean.len() / 4) * 3;
    if max_out > MAX_CUSTOM_ICON_BYTES + 3 {
        return Err("icon exceeds 64 KB decoded limit");
    }
    let mut out = Vec::with_capacity(max_out);
    let mut i = 0;
    while i + 4 <= clean.len() {
        let chunk = &clean[i..i + 4];
        i += 4;
        let a = val(chunk[0]).ok_or("invalid base64 character")?;
        let b = val(chunk[1]).ok_or("invalid base64 character")?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] == b'=' {
            if chunk[3] != b'=' {
                return Err("invalid base64 padding");
            }
            break;
        }
        let c = val(chunk[2]).ok_or("invalid base64 character")?;
        out.push((b << 4) | (c >> 2));
        if chunk[3] == b'=' {
            break;
        }
        let d = val(chunk[3]).ok_or("invalid base64 character")?;
        out.push((c << 6) | d);
    }
    if out.len() > MAX_CUSTOM_ICON_BYTES {
        return Err("icon exceeds 64 KB decoded limit");
    }
    Ok(out)
}

fn check_icon_dims(width: u32, height: u32) -> Result<(), &'static str> {
    if !(MIN_CUSTOM_ICON_PX..=MAX_CUSTOM_ICON_PX).contains(&width)
        || !(MIN_CUSTOM_ICON_PX..=MAX_CUSTOM_ICON_PX).contains(&height)
    {
        return Err("icon dimensions must be 16x16 to 512x512 px");
    }
    let hi = width.max(height);
    let lo = width.min(height);
    if hi > lo.saturating_mul(MAX_CUSTOM_ICON_ASPECT_RATIO) {
        return Err("icon aspect ratio must be at most 4:1");
    }
    Ok(())
}

fn parse_png_info(bytes: &[u8]) -> Result<CustomIconMeta, &'static str> {
    const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.len() < 33 || bytes[..8] != PNG_SIG || &bytes[12..16] != b"IHDR" {
        return Err("invalid PNG header");
    }
    let ihdr_len = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if ihdr_len != 13 {
        return Err("invalid PNG IHDR chunk");
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    check_icon_dims(width, height)?;
    let color_type = bytes[25];
    let has_trns = bytes[33..].windows(4).any(|w| w == b"tRNS");
    let has_alpha = matches!(color_type, 4 | 6) || has_trns;
    Ok(CustomIconMeta {
        mime: "image/png",
        width,
        height,
        bytes: bytes.len(),
        has_alpha,
    })
}

fn parse_webp_info(bytes: &[u8]) -> Result<CustomIconMeta, &'static str> {
    if bytes.len() < 25 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Err("invalid WebP header");
    }
    let chunk = &bytes[12..16];
    let (width, height, has_alpha) = match chunk {
        b"VP8X" if bytes.len() >= 30 => {
            let flags = bytes[20];
            let w = 1 + u32::from_le_bytes([bytes[24], bytes[25], bytes[26], 0]);
            let h = 1 + u32::from_le_bytes([bytes[27], bytes[28], bytes[29], 0]);
            (w, h, (flags & 0x10) != 0)
        }
        b"VP8L" if bytes.len() >= 25 && bytes[20] == 0x2F => {
            let b0 = bytes[21] as u32;
            let b1 = bytes[22] as u32;
            let b2 = bytes[23] as u32;
            let b3 = bytes[24] as u32;
            let w = 1 + (((b1 & 0x3F) << 8) | b0);
            let h = 1 + (((b3 & 0x0F) << 10) | (b2 << 2) | ((b1 & 0xC0) >> 6));
            let alpha = (b3 & 0x10) != 0;
            (w, h, alpha)
        }
        b"VP8 " if bytes.len() >= 30 && bytes[23..26] == [0x9D, 0x01, 0x2A] => {
            let w = u16::from_le_bytes([bytes[26], bytes[27]]) as u32 & 0x3FFF;
            let h = u16::from_le_bytes([bytes[28], bytes[29]]) as u32 & 0x3FFF;
            (w, h, false)
        }
        _ => return Err("unsupported WebP chunk format"),
    };
    check_icon_dims(width, height)?;
    Ok(CustomIconMeta {
        mime: "image/webp",
        width,
        height,
        bytes: bytes.len(),
        has_alpha,
    })
}

/// Decodes and validates a `data:image/png;base64,...` or `data:image/webp;base64,...` icon URI.
pub fn decode_icon_data_uri(raw: &str) -> Result<Option<(CustomIconMeta, Vec<u8>)>, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let (is_png, payload) = if let Some(rest) = trimmed.strip_prefix("data:image/png;base64,") {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix("data:image/webp;base64,") {
        (false, rest)
    } else {
        return Err("only data:image/png;base64 or data:image/webp;base64 URIs are allowed");
    };
    let bytes = decode_base64_strict(payload)?;
    let meta = if is_png {
        parse_png_info(&bytes)?
    } else {
        parse_webp_info(&bytes)?
    };
    Ok(Some((meta, bytes)))
}

/// Pure-Rust RFC 4648 base64 encoder used by the desktop custom-icon file picker.
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i];
        let b1 = if i + 1 < input.len() { input[i + 1] } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] } else { 0 };
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(if i + 1 < input.len() {
            TABLE[((n >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if i + 2 < input.len() {
            TABLE[(n & 0x3F) as usize] as char
        } else {
            '='
        });
        i += 3;
    }
    out
}

/// Validates raw PNG or WebP icon bytes (<= 64 KB, 16..=512 px, aspect <= 4:1) and returns a
/// normalized `data:image/...;base64,...` URI plus parsed metadata.
pub fn encode_icon_bytes_to_data_uri(
    bytes: &[u8],
    field: &'static str,
) -> Result<(String, CustomIconMeta), AssetValidationError> {
    if bytes.is_empty() {
        return Err(AssetValidationError::InvalidIconImage {
            field,
            reason: "icon file is empty",
        });
    }
    if bytes.len() > MAX_CUSTOM_ICON_BYTES {
        return Err(AssetValidationError::InvalidIconImage {
            field,
            reason: "icon exceeds 64 KB decoded limit",
        });
    }
    let meta = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        parse_png_info(bytes)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        parse_webp_info(bytes)
    } else {
        Err("only PNG, WebP, or safe SVG icons are supported")
    }
    .map_err(|reason| AssetValidationError::InvalidIconImage { field, reason })?;

    let uri = format!("data:{};base64,{}", meta.mime, encode_base64(bytes));
    Ok((uri, meta))
}

/// Curated monochrome inline SVG icon pack applied across download/upload/system glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconPack {
    pub id: &'static str,
    pub label: &'static str,
    pub download_glyph: &'static str,
    pub upload_glyph: &'static str,
    pub download_svg: &'static str,
    pub upload_svg: &'static str,
    pub cpu_glyph: &'static str,
    pub ram_glyph: &'static str,
    pub gpu_glyph: &'static str,
}

const BUILTIN_ICON_PACKS: &[IconPack] = &[
    IconPack {
        id: "arrows",
        label: "Arrows",
        download_glyph: "↓",
        upload_glyph: "↑",
        download_svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v15"/><path d="M6 13l6 6 6-6"/></svg>"#,
        upload_svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20V5"/><path d="M6 11l6-6 6 6"/></svg>"#,
        cpu_glyph: "◈",
        ram_glyph: "▤",
        gpu_glyph: "✦",
    },
    IconPack {
        id: "chevrons",
        label: "Chevrons",
        download_glyph: "▾",
        upload_glyph: "▴",
        download_svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 7l7 7 7-7"/><path d="M5 13l7 7 7-7"/></svg>"#,
        upload_svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 17l7-7 7 7"/><path d="M5 11l7-7 7 7"/></svg>"#,
        cpu_glyph: "◇",
        ram_glyph: "▥",
        gpu_glyph: "◆",
    },
    IconPack {
        id: "minimal",
        label: "Minimal",
        download_glyph: "D",
        upload_glyph: "U",
        download_svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M7 9l5 6 5-6"/></svg>"#,
        upload_svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M7 15l5-6 5 6"/></svg>"#,
        cpu_glyph: "C",
        ram_glyph: "R",
        gpu_glyph: "G",
    },
    IconPack {
        id: "signal",
        label: "Signal",
        download_glyph: "▼",
        upload_glyph: "▲",
        download_svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 18L5 8h14z"/></svg>"#,
        upload_svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 6l7 10H5z"/></svg>"#,
        cpu_glyph: "◉",
        ram_glyph: "▦",
        gpu_glyph: "⚡",
    },
    IconPack {
        id: "telemetry",
        label: "Telemetry",
        download_glyph: "↙",
        upload_glyph: "↗",
        download_svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M17 7L7 17"/><path d="M15 17H7V9"/></svg>"#,
        upload_svg: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M7 17L17 7"/><path d="M9 7h8v8"/></svg>"#,
        cpu_glyph: "◫",
        ram_glyph: "◨",
        gpu_glyph: "◩",
    },
];

pub fn builtin_icon_packs() -> &'static [IconPack] {
    BUILTIN_ICON_PACKS
}

pub fn find_icon_pack(id: &str) -> Option<&'static IconPack> {
    BUILTIN_ICON_PACKS
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(id.trim()))
}

/// Validates a custom raster icon data URI and trims whitespace.
pub fn validate_icon_data_uri(
    raw: &str,
    field: &'static str,
) -> Result<String, AssetValidationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    decode_icon_data_uri(trimmed)
        .map_err(|reason| AssetValidationError::InvalidIconImage { field, reason })?;
    Ok(trimmed.to_owned())
}

/// Validates inline SVG for GPUI's static resvg renderer.
/// resvg never executes scripts, and we additionally reject script tags, event attributes,
/// `javascript:` URIs, external `href`s, and `<foreignObject>` for defense-in-depth.
pub fn sanitize_svg_markup(raw: &str, field: &'static str) -> Result<String, AssetValidationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let lower = trimmed.to_ascii_lowercase();
    let bad = trimmed.len() > MAX_SVG_BYTES
        || !lower.contains("<svg")
        || [
            "<script",
            "javascript:",
            "<foreignobject",
            "onload",
            "onclick",
            "onerror",
            "onmouseover",
            "onmouseenter",
            "onpointerdown",
            "onbegin",
            "href=",
            "xlink:href",
        ]
        .iter()
        .any(|needle| lower.contains(needle));
    if bad {
        return Err(AssetValidationError::UnsafeSvg(field));
    }
    Ok(trimmed.to_owned())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomWidgetShape {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub width: u32,
    pub height: u32,
    pub corner_radius: u32,
    pub show_sparkline: bool,
    pub show_units: bool,
    pub show_cpu_ram: bool,
    pub orientation: ShapeOrientation,
    pub padding_x: u32,
    pub padding_y: u32,
    pub border_width: u32,
    pub bg_opacity_percent: u8,
    #[serde(default = "default_slots")]
    pub slots: Vec<String>,
    // ---- Schema v2 fields ----
    #[serde(default)]
    pub layout_mode: ShapeLayoutMode,
    #[serde(default)]
    pub body_shape: WidgetBodyShape,
    #[serde(default = "default_accent_hex")]
    pub accent_color: String,
    #[serde(default)]
    pub border_color: String,
    #[serde(default)]
    pub gradient_end: String,
    #[serde(default)]
    pub font_family: String,
    #[serde(default)]
    pub font_size_pt: f32,
    #[serde(default)]
    pub icon_style: WidgetIconStyle,
    #[serde(default)]
    pub download_icon: String,
    #[serde(default)]
    pub upload_icon: String,
    #[serde(default)]
    pub download_icon_svg: String,
    #[serde(default)]
    pub upload_icon_svg: String,
    #[serde(default)]
    pub download_icon_image: String,
    #[serde(default)]
    pub upload_icon_image: String,
    #[serde(default)]
    pub elements: Vec<ShapeElement>,
}

fn default_schema_version() -> u32 {
    CUSTOM_ASSET_SCHEMA_VERSION
}

fn default_slots() -> Vec<String> {
    vec!["download".to_owned(), "upload".to_owned()]
}

fn default_accent_hex() -> String {
    "#2DD4BF".to_owned()
}

impl Default for CustomWidgetShape {
    fn default() -> Self {
        Self {
            schema_version: CUSTOM_ASSET_SCHEMA_VERSION,
            id: "custom-default".to_owned(),
            name: "Custom Shape".to_owned(),
            author: String::new(),
            description: String::new(),
            width: 188,
            height: 58,
            corner_radius: 10,
            show_sparkline: false,
            show_units: true,
            show_cpu_ram: false,
            orientation: ShapeOrientation::Horizontal,
            padding_x: 10,
            padding_y: 6,
            border_width: 1,
            bg_opacity_percent: 96,
            slots: default_slots(),
            layout_mode: ShapeLayoutMode::Flex,
            body_shape: WidgetBodyShape::RoundedRect,
            accent_color: default_accent_hex(),
            border_color: String::new(),
            gradient_end: String::new(),
            font_family: String::new(),
            font_size_pt: 0.0,
            icon_style: WidgetIconStyle::Arrows,
            download_icon: String::new(),
            upload_icon: String::new(),
            download_icon_svg: String::new(),
            upload_icon_svg: String::new(),
            download_icon_image: String::new(),
            upload_icon_image: String::new(),
            elements: Vec::new(),
        }
    }
}

impl CustomWidgetShape {
    /// Validates identifiers and strings, and clamps geometry fields to safe logical pixel bounds.
    pub fn validate(&mut self) -> Result<(), AssetValidationError> {
        if self.schema_version == 0 || self.schema_version > CUSTOM_ASSET_SCHEMA_VERSION {
            return Err(AssetValidationError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        self.id = normalize_asset_id(&self.id)?;
        self.name = sanitize_text(&self.name, MAX_ASSET_NAME_LEN)
            .ok_or(AssetValidationError::InvalidName)?;
        if self.name.is_empty() {
            return Err(AssetValidationError::InvalidName);
        }
        self.author = sanitize_text(&self.author, MAX_ASSET_AUTHOR_LEN)
            .ok_or(AssetValidationError::InvalidAuthor)?;
        self.description = sanitize_text(&self.description, MAX_ASSET_DESC_LEN)
            .ok_or(AssetValidationError::InvalidDescription)?;

        self.width = self.width.clamp(60, 900);
        self.height = self.height.clamp(20, 520);
        self.corner_radius = self.corner_radius.min(260);
        self.padding_x = self.padding_x.min(60);
        self.padding_y = self.padding_y.min(48);
        self.border_width = self.border_width.min(8);
        self.bg_opacity_percent = self.bg_opacity_percent.clamp(20, 100);

        let mut clean_slots = Vec::with_capacity(self.slots.len().min(MAX_SHAPE_SLOTS));
        for raw_slot in self.slots.iter().take(MAX_SHAPE_SLOTS) {
            let norm = raw_slot.trim().to_ascii_lowercase();
            if norm.is_empty()
                || norm.len() > 32
                || !norm
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
            {
                return Err(AssetValidationError::InvalidSlot(raw_slot.clone()));
            }
            clean_slots.push(norm);
        }
        if clean_slots.is_empty() {
            clean_slots = default_slots();
        }
        self.slots = clean_slots;

        self.accent_color = normalize_hex_strict("accent_color", &self.accent_color)?;
        if !self.border_color.trim().is_empty() {
            self.border_color = normalize_hex_strict("border_color", &self.border_color)?;
        } else {
            self.border_color = String::new();
        }
        if !self.gradient_end.trim().is_empty() {
            self.gradient_end = normalize_hex_strict("gradient_end", &self.gradient_end)?;
        } else {
            self.gradient_end = String::new();
        }
        self.font_family = sanitize_font_name(&self.font_family);
        self.font_size_pt = clean_f32(self.font_size_pt, 0.0, 64.0, 0.0);
        if self.font_size_pt > 0.0 && self.font_size_pt < 6.0 {
            self.font_size_pt = 6.0;
        }
        self.download_icon =
            sanitize_text(&self.download_icon, 8).ok_or(AssetValidationError::InvalidName)?;
        self.upload_icon =
            sanitize_text(&self.upload_icon, 8).ok_or(AssetValidationError::InvalidName)?;
        self.download_icon_svg = sanitize_svg_markup(&self.download_icon_svg, "download_icon_svg")?;
        self.upload_icon_svg = sanitize_svg_markup(&self.upload_icon_svg, "upload_icon_svg")?;
        self.download_icon_image =
            validate_icon_data_uri(&self.download_icon_image, "download_icon_image")?;
        self.upload_icon_image =
            validate_icon_data_uri(&self.upload_icon_image, "upload_icon_image")?;

        if self.elements.len() > MAX_SHAPE_ELEMENTS {
            return Err(AssetValidationError::TooManyElements(self.elements.len()));
        }
        for (idx, el) in self.elements.iter_mut().enumerate() {
            el.sanitize(idx)?;
        }

        self.schema_version = CUSTOM_ASSET_SCHEMA_VERSION;
        Ok(())
    }

    /// Logical unscaled `(width, height)` matching `WidgetLayout::window_size`.
    pub fn window_size(&self) -> (f32, f32) {
        (self.width as f32, self.height as f32)
    }

    /// Resolves effective icon pair for legacy flex slots based on icon style / glyph overrides.
    pub fn icon_pair(&self) -> (&str, &str) {
        match self.icon_style {
            WidgetIconStyle::Arrows => ("↓", "↑"),
            WidgetIconStyle::Chevrons => ("▾", "▴"),
            WidgetIconStyle::Triangles => ("▼", "▲"),
            WidgetIconStyle::Minimal => ("▪", "▫"),
            WidgetIconStyle::CustomGlyph => {
                let d = if self.download_icon.is_empty() {
                    "↓"
                } else {
                    &self.download_icon
                };
                let u = if self.upload_icon.is_empty() {
                    "↑"
                } else {
                    &self.upload_icon
                };
                (d, u)
            }
            WidgetIconStyle::None => ("", ""),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomAppTheme {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub author: String,
    pub is_dark: bool,
    pub background: String,
    pub sidebar_bg: String,
    pub card_bg: String,
    pub card_alt: String,
    pub active_bg: String,
    pub active_fg: String,
    pub border: String,
    pub border_soft: String,
    pub text: String,
    pub text_muted: String,
    pub accent: String,
    pub download: String,
    pub upload: String,
    pub success: String,
    pub warning: String,
    pub danger: String,
    // ---- Schema v2 typography, iconography, shape & placement controls ----
    #[serde(default)]
    pub font_family: String,
    #[serde(default)]
    pub numeric_font_family: String,
    #[serde(default = "default_font_scale")]
    pub font_scale_percent: u16,
    #[serde(default = "default_card_radius")]
    pub card_radius: u32,
    #[serde(default)]
    pub icon_download: String,
    #[serde(default)]
    pub icon_upload: String,
    #[serde(default)]
    pub icon_cpu: String,
    #[serde(default)]
    pub icon_ram: String,
    #[serde(default)]
    pub icon_gpu: String,
    #[serde(default)]
    pub logo_svg: String,
    #[serde(default)]
    pub logo_image: String,
    /// Optional widget background override when this theme is active (`""` = keep widget setting).
    #[serde(default)]
    pub widget_bg: String,
    #[serde(default)]
    pub widget_dl_color: String,
    #[serde(default)]
    pub widget_ul_color: String,
    /// Optional relative screen placement controlled by theme (`0.0..=1.0`), `None` = keep user's.
    #[serde(default)]
    pub widget_rel_x: Option<f32>,
    #[serde(default)]
    pub widget_rel_y: Option<f32>,
    /// Optional widget scale percent controlled by theme, `None` = keep user's.
    #[serde(default)]
    pub widget_scale_percent: Option<u8>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_min_app_version")]
    pub min_app_version: String,
    #[serde(default)]
    pub author_url: String,
}

fn default_font_scale() -> u16 {
    100
}
fn default_card_radius() -> u32 {
    8
}
fn default_min_app_version() -> String {
    "0.4.0".to_owned()
}

impl Default for CustomAppTheme {
    fn default() -> Self {
        Self {
            schema_version: CUSTOM_ASSET_SCHEMA_VERSION,
            id: "graphite-custom".to_owned(),
            name: "Graphite Custom".to_owned(),
            author: String::new(),
            is_dark: true,
            background: "#0F1216".to_owned(),
            sidebar_bg: "#13171C".to_owned(),
            card_bg: "#171C22".to_owned(),
            card_alt: "#1E242C".to_owned(),
            active_bg: "#24303C".to_owned(),
            active_fg: "#F3F6FA".to_owned(),
            border: "#2A323C".to_owned(),
            border_soft: "#202730".to_owned(),
            text: "#EEF2F6".to_owned(),
            text_muted: "#9AA5B4".to_owned(),
            accent: "#2DD4BF".to_owned(),
            download: "#2DD4BF".to_owned(),
            upload: "#F59E0B".to_owned(),
            success: "#34D399".to_owned(),
            warning: "#FBBF24".to_owned(),
            danger: "#F87171".to_owned(),
            font_family: String::new(),
            numeric_font_family: String::new(),
            font_scale_percent: 100,
            card_radius: 8,
            icon_download: String::new(),
            icon_upload: String::new(),
            icon_cpu: String::new(),
            icon_ram: String::new(),
            icon_gpu: String::new(),
            logo_svg: String::new(),
            logo_image: String::new(),
            widget_bg: String::new(),
            widget_dl_color: String::new(),
            widget_ul_color: String::new(),
            widget_rel_x: None,
            widget_rel_y: None,
            widget_scale_percent: None,
            tags: Vec::new(),
            min_app_version: default_min_app_version(),
            author_url: String::new(),
        }
    }
}

impl CustomAppTheme {
    /// Validates identifiers/strings and normalizes every hex color to uppercase `#RRGGBB`.
    pub fn validate(&mut self) -> Result<(), AssetValidationError> {
        if self.schema_version == 0 || self.schema_version > CUSTOM_ASSET_SCHEMA_VERSION {
            return Err(AssetValidationError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        self.id = normalize_asset_id(&self.id)?;
        self.name = sanitize_text(&self.name, MAX_ASSET_NAME_LEN)
            .ok_or(AssetValidationError::InvalidName)?;
        if self.name.is_empty() {
            return Err(AssetValidationError::InvalidName);
        }
        self.author = sanitize_text(&self.author, MAX_ASSET_AUTHOR_LEN)
            .ok_or(AssetValidationError::InvalidAuthor)?;

        self.background = normalize_hex_strict("background", &self.background)?;
        self.sidebar_bg = normalize_hex_strict("sidebar_bg", &self.sidebar_bg)?;
        self.card_bg = normalize_hex_strict("card_bg", &self.card_bg)?;
        self.card_alt = normalize_hex_strict("card_alt", &self.card_alt)?;
        self.active_bg = normalize_hex_strict("active_bg", &self.active_bg)?;
        self.active_fg = normalize_hex_strict("active_fg", &self.active_fg)?;
        self.border = normalize_hex_strict("border", &self.border)?;
        self.border_soft = normalize_hex_strict("border_soft", &self.border_soft)?;
        self.text = normalize_hex_strict("text", &self.text)?;
        self.text_muted = normalize_hex_strict("text_muted", &self.text_muted)?;
        self.accent = normalize_hex_strict("accent", &self.accent)?;
        self.download = normalize_hex_strict("download", &self.download)?;
        self.upload = normalize_hex_strict("upload", &self.upload)?;
        self.success = normalize_hex_strict("success", &self.success)?;
        self.warning = normalize_hex_strict("warning", &self.warning)?;
        self.danger = normalize_hex_strict("danger", &self.danger)?;

        self.font_family = sanitize_font_name(&self.font_family);
        self.numeric_font_family = sanitize_font_name(&self.numeric_font_family);
        self.font_scale_percent = self.font_scale_percent.clamp(85, 135);
        self.card_radius = self.card_radius.min(28);
        for (glyph, limit) in [
            (&mut self.icon_download, 8usize),
            (&mut self.icon_upload, 8),
            (&mut self.icon_cpu, 8),
            (&mut self.icon_ram, 8),
            (&mut self.icon_gpu, 8),
        ] {
            *glyph = sanitize_text(glyph, limit).ok_or(AssetValidationError::InvalidName)?;
        }
        self.logo_svg = sanitize_svg_markup(&self.logo_svg, "logo_svg")?;
        self.logo_image = validate_icon_data_uri(&self.logo_image, "logo_image")?;
        for (field, hex) in [
            ("widget_bg", &mut self.widget_bg),
            ("widget_dl_color", &mut self.widget_dl_color),
            ("widget_ul_color", &mut self.widget_ul_color),
        ] {
            if hex.trim().is_empty() {
                *hex = String::new();
            } else {
                *hex = normalize_hex_strict(field, hex)?;
            }
        }
        self.widget_rel_x = self.widget_rel_x.map(|v| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.94
            }
        });
        self.widget_rel_y = self.widget_rel_y.map(|v| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.02
            }
        });
        self.widget_scale_percent = self.widget_scale_percent.map(|s| s.clamp(70, 150));

        let mut tags: Vec<String> = Vec::new();
        for raw in self.tags.iter().take(12) {
            let t = raw
                .trim()
                .to_ascii_lowercase()
                .chars()
                .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
                .take(24)
                .collect::<String>();
            if !t.is_empty() && !tags.contains(&t) {
                tags.push(t);
            }
        }
        self.tags = tags;
        self.min_app_version = self
            .min_app_version
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '.')
            .take(20)
            .collect();
        if self.min_app_version.is_empty() {
            self.min_app_version = default_min_app_version();
        }
        self.author_url = self.author_url.trim().to_owned();
        if !self.author_url.is_empty()
            && (!self.author_url.starts_with("https://github.com/")
                || self
                    .author_url
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control()))
        {
            return Err(AssetValidationError::InvalidAuthorUrl(
                self.author_url.clone(),
            ));
        }

        self.schema_version = CUSTOM_ASSET_SCHEMA_VERSION;
        Ok(())
    }

    pub fn text_contrast_ratio(&self) -> Option<f64> {
        wcag_contrast_ratio(&self.text, &self.background)
    }

    pub fn muted_contrast_ratio(&self) -> Option<f64> {
        wcag_contrast_ratio(&self.text_muted, &self.background)
    }

    pub fn card_text_contrast_ratio(&self) -> Option<f64> {
        wcag_contrast_ratio(&self.text, &self.card_bg)
    }

    pub fn meets_wcag_aa(&self) -> bool {
        self.text_contrast_ratio().is_some_and(|r| r >= 4.5)
            && self.card_text_contrast_ratio().is_some_and(|r| r >= 4.5)
            && self.muted_contrast_ratio().is_some_and(|r| r >= 4.5)
            && wcag_contrast_ratio(&self.text_muted, &self.card_bg).is_some_and(|r| r >= 4.5)
            && wcag_contrast_ratio(&self.active_fg, &self.active_bg).is_some_and(|r| r >= 4.5)
            && wcag_contrast_ratio(&self.accent, &self.card_bg).is_some_and(|r| r >= 4.5)
            && wcag_contrast_ratio(&self.download, &self.card_bg).is_some_and(|r| r >= 4.5)
            && wcag_contrast_ratio(&self.upload, &self.card_bg).is_some_and(|r| r >= 4.5)
    }
}

/// Validates and lowercases an asset identifier used as a safe lookup key / filename stem.
pub fn normalize_asset_id(raw: &str) -> Result<String, AssetValidationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_ASSET_ID_LEN || trimmed.contains("..") {
        return Err(AssetValidationError::InvalidId(raw.to_owned()));
    }
    let bytes = trimmed.as_bytes();
    if !bytes[0].is_ascii_alphanumeric() {
        return Err(AssetValidationError::InvalidId(raw.to_owned()));
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_')
    {
        return Err(AssetValidationError::InvalidId(raw.to_owned()));
    }
    Ok(trimmed.to_ascii_lowercase())
}

/// Returns `true` if `raw` is a safe asset ID (no path separators, traversal, or control chars).
pub fn is_valid_asset_id(raw: &str) -> bool {
    normalize_asset_id(raw).is_ok()
}

/// Parses `#RRGGBB`, `RRGGBB`, `#RGB`, or `RGB` into `(r, g, b)`.
pub fn parse_hex_rgb(raw: &str) -> Option<(u8, u8, u8)> {
    let hex = raw.trim().strip_prefix('#').unwrap_or_else(|| raw.trim());
    match hex.len() {
        3 => {
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let b = hex.as_bytes();
            let expand = |ch: u8| -> Option<u8> {
                let s = [ch, ch];
                let s_str = std::str::from_utf8(&s).ok()?;
                u8::from_str_radix(s_str, 16).ok()
            };
            Some((expand(b[0])?, expand(b[1])?, expand(b[2])?))
        }
        6 => {
            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}

/// Normalizes a hex color string to uppercase `#RRGGBB` or returns `Err(InvalidColor)`.
pub fn normalize_hex_color(raw: &str) -> Option<String> {
    let (r, g, b) = parse_hex_rgb(raw)?;
    Some(format!("#{r:02X}{g:02X}{b:02X}"))
}

fn normalize_hex_strict(field: &'static str, raw: &str) -> Result<String, AssetValidationError> {
    normalize_hex_color(raw).ok_or_else(|| AssetValidationError::InvalidColor {
        field,
        value: raw.to_owned(),
    })
}

/// WCAG 2.x relative luminance for an sRGB color triplet.
pub fn relative_luminance(rgb: (u8, u8, u8)) -> f64 {
    let lin = |c: u8| {
        let s = f64::from(c) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(rgb.0) + 0.7152 * lin(rgb.1) + 0.0722 * lin(rgb.2)
}

/// WCAG 2.x contrast ratio (`1.0..=21.0`) between two hex color strings.
pub fn wcag_contrast_ratio(fg_hex: &str, bg_hex: &str) -> Option<f64> {
    let l1 = relative_luminance(parse_hex_rgb(fg_hex)?);
    let l2 = relative_luminance(parse_hex_rgb(bg_hex)?);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    Some((hi + 0.05) / (lo + 0.05))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_clamps_custom_shape() {
        let mut s = CustomWidgetShape {
            id: "Compact-Ribbon".to_owned(),
            name: "  Compact Ribbon  ".to_owned(),
            width: 9_999,
            height: 5,
            corner_radius: 999,
            padding_x: 99,
            padding_y: 99,
            border_width: 99,
            bg_opacity_percent: 10,
            slots: vec!["Download".to_owned(), "sparkline".to_owned()],
            ..Default::default()
        };
        s.validate().expect("valid shape");
        assert_eq!(s.id, "compact-ribbon");
        assert_eq!(s.name, "Compact Ribbon");
        assert_eq!(s.width, 900);
        assert_eq!(s.height, 20);
        assert_eq!(s.corner_radius, 260);
        assert_eq!(s.padding_x, 60);
        assert_eq!(s.padding_y, 48);
        assert_eq!(s.border_width, 8);
        assert_eq!(s.bg_opacity_percent, 20);
        assert_eq!(s.slots, vec!["download", "sparkline"]);
    }

    #[test]
    fn rejects_traversal_ids_and_bad_slots() {
        for bad in [
            "../evil",
            "a/b",
            "a\\b",
            "",
            "-leading",
            "has space",
            "a..b",
        ] {
            assert!(!is_valid_asset_id(bad), "should reject {bad:?}");
        }
        let mut s = CustomWidgetShape {
            slots: vec!["bad slot!".to_owned()],
            ..Default::default()
        };
        assert!(s.validate().is_err());

        let mut bad_ver = CustomWidgetShape {
            schema_version: 99,
            ..Default::default()
        };
        assert!(bad_ver.validate().is_err());
    }

    #[test]
    fn v1_json_loads_into_v2_defaults_and_freeform_elements_validate() {
        let v1 = r#"{"schema_version":1,"id":"old-pill","name":"Old Pill"}"#;
        let mut s: CustomWidgetShape = serde_json::from_str(v1).expect("v1 json parses");
        assert_eq!(s.layout_mode, ShapeLayoutMode::Flex);
        s.layout_mode = ShapeLayoutMode::Freeform;
        s.elements = vec![
            ShapeElement::of("gpu_percent", 10.0, 8.0, 90.0, 22.0),
            ShapeElement {
                kind: "ram_used".to_owned(),
                x: 10.0,
                y: 32.0,
                width: 120.0,
                height: 20.0,
                format: crate::hardware::MetricFormat::UsedTotal,
                ..ShapeElement::default()
            },
        ];
        s.validate().expect("v2 freeform validates");
        assert_eq!(s.schema_version, 2);
        assert_eq!(s.elements[0].id, "el-0");

        let bad_kind = ShapeElement::of("unknown_gpu_thing", 0.0, 0.0, 10.0, 10.0);
        let mut owner = s.clone();
        owner.elements.push(bad_kind);
        assert!(matches!(
            owner.validate(),
            Err(AssetValidationError::UnknownElementKind(_))
        ));
    }

    #[test]
    fn svg_sanitizer_rejects_scripts_and_external_hrefs() {
        assert!(sanitize_svg_markup(
            "<svg viewBox=\"0 0 24 24\"><path d=\"M1 1h22\"/></svg>",
            "t"
        )
        .is_ok());
        assert!(sanitize_svg_markup("<svg><script>alert(1)</script></svg>", "t").is_err());
        assert!(sanitize_svg_markup("<svg onload=\"x()\"></svg>", "t").is_err());
        assert!(
            sanitize_svg_markup("<svg><a href=\"https://evil.example\">x</a></svg>", "t").is_err()
        );
    }

    #[test]
    fn normalizes_custom_theme_colors_and_checks_wcag() {
        let mut t = CustomAppTheme {
            id: "cyber_slate".to_owned(),
            name: "Cyber Slate".to_owned(),
            background: "#0f1216".to_owned(),
            text: "fff".to_owned(),
            accent: "2dd4bf".to_owned(),
            ..Default::default()
        };
        t.validate().expect("valid theme");
        assert_eq!(t.background, "#0F1216");
        assert_eq!(t.text, "#FFFFFF");
        assert_eq!(t.accent, "#2DD4BF");
        assert!(t.meets_wcag_aa());
        let ratio = wcag_contrast_ratio("#000000", "#FFFFFF").expect("contrast");
        assert!((ratio - 21.0).abs() < 0.01);

        let mut bad = CustomAppTheme {
            accent: "#GGGGGG".to_owned(),
            ..Default::default()
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn custom_icon_validator_checks_png_webp_dims_and_rejects_bad_uris() {
        // Minimal 16x16 RGBA PNG header (synthetic bytes sufficient for header check).
        let mut png = vec![
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
        ];
        png.extend_from_slice(&16u32.to_be_bytes());
        png.extend_from_slice(&16u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        let enc = |data: &[u8]| -> String {
            const TBL: &[u8; 64] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut out = String::new();
            for c in data.chunks(3) {
                let b0 = c[0] as u32;
                let b1 = if c.len() > 1 { c[1] as u32 } else { 0 };
                let b2 = if c.len() > 2 { c[2] as u32 } else { 0 };
                let n = (b0 << 16) | (b1 << 8) | b2;
                out.push(TBL[((n >> 18) & 63) as usize] as char);
                out.push(TBL[((n >> 12) & 63) as usize] as char);
                out.push(if c.len() > 1 {
                    TBL[((n >> 6) & 63) as usize] as char
                } else {
                    '='
                });
                out.push(if c.len() > 2 {
                    TBL[(n & 63) as usize] as char
                } else {
                    '='
                });
            }
            out
        };
        let uri = format!("data:image/png;base64,{}", enc(&png));
        let (meta, _) = decode_icon_data_uri(&uri).expect("valid").expect("some");
        assert_eq!(meta.mime, "image/png");
        assert_eq!((meta.width, meta.height), (16, 16));
        assert!(meta.has_alpha);

        // Minimal 32x32 VP8L WebP header with alpha bit set.
        let mut webp = b"RIFF\x14\x00\x00\x00WEBPVP8L\x05\x00\x00\x00\x2F".to_vec();
        // w-1 = 31 (0x01F), h-1 = 31 (0x01F), alpha = 1
        let w = 31u32;
        let h = 31u32;
        webp.push((w & 0xFF) as u8);
        webp.push((((w >> 8) & 0x3F) | ((h & 0x03) << 6)) as u8);
        webp.push(((h >> 2) & 0xFF) as u8);
        webp.push((((h >> 10) & 0x0F) | 0x10) as u8);
        let w_uri = format!("data:image/webp;base64,{}", enc(&webp));
        let (wmeta, _) = decode_icon_data_uri(&w_uri).expect("valid").expect("some");
        assert_eq!(wmeta.mime, "image/webp");
        assert_eq!((wmeta.width, wmeta.height), (32, 32));
        assert!(wmeta.has_alpha);

        assert!(decode_icon_data_uri("https://evil.example/icon.png").is_err());
        assert!(decode_icon_data_uri("data:image/svg+xml;base64,PHN2Zz4=").is_err());
        let mut tiny = png.clone();
        tiny[16..20].copy_from_slice(&8u32.to_be_bytes());
        assert!(decode_icon_data_uri(&format!("data:image/png;base64,{}", enc(&tiny))).is_err());
        let mut wide = png;
        wide[16..20].copy_from_slice(&200u32.to_be_bytes());
        assert!(decode_icon_data_uri(&format!("data:image/png;base64,{}", enc(&wide))).is_err());
    }

    #[test]
    fn encodes_raw_png_and_validates_builtin_icon_packs() {
        let mut png = vec![
            0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n', 0, 0, 0, 13, b'I', b'H', b'D', b'R',
        ];
        png.extend_from_slice(&24u32.to_be_bytes());
        png.extend_from_slice(&24u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        let (uri, meta) = encode_icon_bytes_to_data_uri(&png, "test").expect("valid png");
        assert!(uri.starts_with("data:image/png;base64,"));
        assert_eq!((meta.width, meta.height), (24, 24));
        assert!(decode_icon_data_uri(&uri).is_ok());

        assert!(encode_icon_bytes_to_data_uri(b"not an image", "test").is_err());
        let packs = builtin_icon_packs();
        assert!(packs.len() >= 5);
        for pack in packs {
            assert!(sanitize_svg_markup(pack.download_svg, "dl").is_ok());
            assert!(sanitize_svg_markup(pack.upload_svg, "ul").is_ok());
            assert!(find_icon_pack(pack.id).is_some());
        }
    }
}
