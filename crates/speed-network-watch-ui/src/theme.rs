//! Cohesive Graphite Carbon (dark) and Calibrated Paper (light) instrument palettes.
//!
//! Every text and status-tag pair is verified to meet WCAG AA (>= 4.5:1) by unit tests below.
//! Numeric readouts use `Consolas` so live counters keep constant horizontal width.

use gpui_kit::component::Theme;
use gpui_kit::{App, FontWeight};

pub const NUMERIC_FONT: &str = "Consolas";
pub const UI_FONT: &str = "Segoe UI";

#[derive(Debug, Clone, Copy)]
pub struct TagColors {
    pub bg: u32,
    pub fg: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub background: u32,
    pub sidebar_bg: u32,
    pub card_bg: u32,
    pub card_alt: u32,
    pub active_bg: u32,
    pub active_fg: u32,
    pub border: u32,
    pub border_soft: u32,
    pub text: u32,
    pub text_muted: u32,
    pub accent: u32,
    pub download: u32,
    pub upload: u32,
    pub success: u32,
    pub warning: u32,
    pub danger: u32,
    pub tag_ok: TagColors,
    pub tag_warn: TagColors,
    pub tag_err: TagColors,
    pub tag_info: TagColors,
    pub tag_neutral: TagColors,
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
            background: 0x0F1216,
            sidebar_bg: 0x14181D,
            card_bg: 0x181D23,
            card_alt: 0x20262E,
            active_bg: 0x122B2A,
            active_fg: 0x5EEAD4,
            border: 0x28303A,
            border_soft: 0x222831,
            text: 0xEEF2F6,
            text_muted: 0x9CA7B5,
            accent: 0x2DD4BF,
            download: 0x2DD4BF,
            upload: 0xF59E0B,
            success: 0x34D399,
            warning: 0xFBBF24,
            danger: 0xF87171,
            tag_ok: TagColors {
                bg: 0x0E2E26,
                fg: 0x6EE7B7,
            },
            tag_warn: TagColors {
                bg: 0x33250B,
                fg: 0xFCD34D,
            },
            tag_err: TagColors {
                bg: 0x36171A,
                fg: 0xFCA5A5,
            },
            tag_info: TagColors {
                bg: 0x102E2C,
                fg: 0x5EEAD4,
            },
            tag_neutral: TagColors {
                bg: 0x232930,
                fg: 0xCBD5E1,
            },
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            background: 0xF1F4F7,
            sidebar_bg: 0xFAFBFC,
            card_bg: 0xFFFFFF,
            card_alt: 0xE8EDF2,
            active_bg: 0xE0F4F1,
            active_fg: 0x0F766E,
            border: 0xCBD3DC,
            border_soft: 0xDCE3EA,
            text: 0x14191F,
            text_muted: 0x4B5563,
            accent: 0x0F766E,
            download: 0x0F766E,
            upload: 0xB45309,
            success: 0x047857,
            warning: 0x92400E,
            danger: 0xB91C1C,
            tag_ok: TagColors {
                bg: 0xD1FAE5,
                fg: 0x065F46,
            },
            tag_warn: TagColors {
                bg: 0xFEF3C7,
                fg: 0x78350F,
            },
            tag_err: TagColors {
                bg: 0xFEE2E2,
                fg: 0x991B1B,
            },
            tag_info: TagColors {
                bg: 0xCCFBF1,
                fg: 0x115E59,
            },
            tag_neutral: TagColors {
                bg: 0xE2E8F0,
                fg: 0x334155,
            },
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

/// Parses `#RRGGBB` into `u32` hex, returning `fallback` if malformed.
pub fn hex_u32(input: &str, fallback: u32) -> u32 {
    let s = input.trim().trim_start_matches('#');
    if s.len() == 6 {
        u32::from_str_radix(s, 16).unwrap_or(fallback)
    } else {
        fallback
    }
}

/// Picks a readable muted text color against an arbitrary custom widget background hex.
pub fn readable_muted_for_bg(bg_hex: u32) -> u32 {
    if relative_luminance(bg_hex) > 0.4 {
        0x374151
    } else {
        0xCBD5E1
    }
}

fn channel_linear(byte: u32) -> f64 {
    let c = f64::from(byte & 0xFF) / 255.0;
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(rgb: u32) -> f64 {
    let r = channel_linear((rgb >> 16) & 0xFF);
    let g = channel_linear((rgb >> 8) & 0xFF);
    let b = channel_linear(rgb & 0xFF);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn contrast_ratio(fg: u32, bg: u32) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_aa_palette(name: &str, p: Palette) {
        let pairs = [
            ("text/background", p.text, p.background),
            ("text/card_bg", p.text, p.card_bg),
            ("text_muted/card_bg", p.text_muted, p.card_bg),
            ("text_muted/card_alt", p.text_muted, p.card_alt),
            ("accent/card_bg", p.accent, p.card_bg),
            ("accent/card_alt", p.accent, p.card_alt),
            ("active_fg/active_bg", p.active_fg, p.active_bg),
            ("download/card_bg", p.download, p.card_bg),
            ("upload/card_bg", p.upload, p.card_bg),
            ("success/card_bg", p.success, p.card_bg),
            ("warning/card_bg", p.warning, p.card_bg),
            ("danger/card_bg", p.danger, p.card_bg),
            ("tag_ok", p.tag_ok.fg, p.tag_ok.bg),
            ("tag_warn", p.tag_warn.fg, p.tag_warn.bg),
            ("tag_err", p.tag_err.fg, p.tag_err.bg),
            ("tag_info", p.tag_info.fg, p.tag_info.bg),
            ("tag_neutral", p.tag_neutral.fg, p.tag_neutral.bg),
        ];
        for (label, fg, bg) in pairs {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= 4.5,
                "{name} {label} failed WCAG AA: {ratio:.2}:1 (< 4.5)"
            );
        }
    }

    #[test]
    fn dark_and_light_palettes_pass_wcag_aa() {
        assert_aa_palette("dark", Palette::dark());
        assert_aa_palette("light", Palette::light());
    }

    #[test]
    fn hex_parser_and_muted_fallback_work() {
        assert_eq!(hex_u32("#1a2b3c", 0), 0x1A2B3C);
        assert_eq!(hex_u32("bad", 0xFFFFFF), 0xFFFFFF);
        assert!(contrast_ratio(readable_muted_for_bg(0x1A1D29), 0x1A1D29) >= 4.5);
        assert!(contrast_ratio(readable_muted_for_bg(0xFFFFFF), 0xFFFFFF) >= 4.5);
    }
}
