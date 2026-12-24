//! Validated JSON schemas for community custom widget shapes and custom app themes.
//!
//! Files live under `<config_dir>/shapes/*.json` and `<config_dir>/themes/*.json`.
//! Pure validation only — filesystem loading lives in `speed-network-watch-services`.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const CUSTOM_ASSET_SCHEMA_VERSION: u32 = 1;
pub const MAX_CUSTOM_ASSET_BYTES: u64 = 64 * 1024;
pub const MAX_CUSTOM_ASSETS_PER_DIR: usize = 64;
pub const MAX_ASSET_ID_LEN: usize = 64;
pub const MAX_ASSET_NAME_LEN: usize = 64;
pub const MAX_ASSET_AUTHOR_LEN: usize = 64;
pub const MAX_ASSET_DESC_LEN: usize = 240;
pub const MAX_SHAPE_SLOTS: usize = 12;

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

fn default_schema_version() -> u32 {
    CUSTOM_ASSET_SCHEMA_VERSION
}

fn default_slots() -> Vec<String> {
    vec!["download".to_owned(), "upload".to_owned()]
}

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
    #[error("invalid hex color for '{field}': '{value}' (expected #RRGGBB or #RGB)")]
    InvalidColor { field: &'static str, value: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ShapeOrientation {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
        self.name = sanitize_single_line(&self.name, MAX_ASSET_NAME_LEN)
            .ok_or(AssetValidationError::InvalidName)?;
        if self.name.is_empty() {
            return Err(AssetValidationError::InvalidName);
        }
        self.author = sanitize_single_line(&self.author, MAX_ASSET_AUTHOR_LEN)
            .ok_or(AssetValidationError::InvalidAuthor)?;
        self.description = sanitize_single_line(&self.description, MAX_ASSET_DESC_LEN)
            .ok_or(AssetValidationError::InvalidDescription)?;

        self.width = self.width.clamp(80, 600);
        self.height = self.height.clamp(22, 320);
        self.corner_radius = self.corner_radius.min(64);
        self.padding_x = self.padding_x.min(40);
        self.padding_y = self.padding_y.min(32);
        self.border_width = self.border_width.min(6);
        self.bg_opacity_percent = self.bg_opacity_percent.clamp(30, 100);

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
        self.schema_version = CUSTOM_ASSET_SCHEMA_VERSION;
        Ok(())
    }

    /// Logical unscaled `(width, height)` matching `WidgetLayout::window_size`.
    pub fn window_size(&self) -> (f32, f32) {
        (self.width as f32, self.height as f32)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
        self.name = sanitize_single_line(&self.name, MAX_ASSET_NAME_LEN)
            .ok_or(AssetValidationError::InvalidName)?;
        if self.name.is_empty() {
            return Err(AssetValidationError::InvalidName);
        }
        self.author = sanitize_single_line(&self.author, MAX_ASSET_AUTHOR_LEN)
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

fn sanitize_single_line(raw: &str, max_chars: usize) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.chars().any(char::is_control) {
        return None;
    }
    Some(trimmed.chars().take(max_chars).collect())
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
        assert_eq!(s.width, 600);
        assert_eq!(s.height, 22);
        assert_eq!(s.corner_radius, 64);
        assert_eq!(s.padding_x, 40);
        assert_eq!(s.padding_y, 32);
        assert_eq!(s.border_width, 6);
        assert_eq!(s.bg_opacity_percent, 30);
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
}
