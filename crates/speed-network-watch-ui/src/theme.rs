//! Cohesive dark/light color palette. Numeric values use tabular fonts (`Consolas`) so live counters
//! never shift horizontally when digits change width.

use gpui_kit::component::Theme;
use gpui_kit::{App, FontWeight};

pub const NUMERIC_FONT: &str = "Consolas";

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub background: u32,
    pub sidebar_bg: u32,
    pub card_bg: u32,
    pub card_alt: u32,
    pub border: u32,
    pub text: u32,
    pub text_muted: u32,
    pub accent: u32,
    pub download: u32,
    pub upload: u32,
    pub success: u32,
    pub warning: u32,
    pub danger: u32,
}

impl Palette {
    pub fn current(cx: &App) -> Self {
        if Theme::global(cx).is_dark() {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn dark() -> Self {
        Self {
            is_dark: true,
            background: 0x0B1220,
            sidebar_bg: 0x0F172A,
            card_bg: 0x131E33,
            card_alt: 0x1A2942,
            border: 0x243450,
            text: 0xF1F5F9,
            text_muted: 0x94A3B8,
            accent: 0x38BDF8,
            download: 0x22D3EE,
            upload: 0xA78BFA,
            success: 0x34D399,
            warning: 0xFBBF24,
            danger: 0xFB7185,
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            background: 0xF1F5F9,
            sidebar_bg: 0xFFFFFF,
            card_bg: 0xFFFFFF,
            card_alt: 0xEEF4FC,
            border: 0xD8E2F0,
            text: 0x0F172A,
            text_muted: 0x475569,
            accent: 0x0284C7,
            download: 0x0891B2,
            upload: 0x7C3AED,
            success: 0x059669,
            warning: 0xD97706,
            danger: 0xE11D48,
        }
    }
}

pub fn bold_weight(bold: bool) -> FontWeight {
    if bold {
        FontWeight::BOLD
    } else {
        FontWeight::NORMAL
    }
}

/// Parses validated `#RRGGBB` into `u32` hex (fallback to `fallback` if malformed).
pub fn hex_u32(input: &str, fallback: u32) -> u32 {
    let s = input.trim().trim_start_matches('#');
    if s.len() == 6 {
        u32::from_str_radix(s, 16).unwrap_or(fallback)
    } else {
        fallback
    }
}
