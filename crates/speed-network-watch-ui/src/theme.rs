//! Cohesive multi-skin instrument palettes with WCAG AA (>= 4.5:1) contrast guarantees.
//!
//! Every built-in `AppSkin` palette is verified by unit tests below.
//! Numeric readouts use `Consolas` so live counters keep constant horizontal width.

use gpui_kit::component::Theme;
use gpui_kit::{App, FontWeight, Global};
use speed_network_watch_core::custom_assets::CustomAppTheme;
use speed_network_watch_core::settings::AppSkin;

pub const NUMERIC_FONT: &str = "Consolas";
pub const UI_FONT: &str = "Segoe UI";

/// Active resolved palette stored in GPUI global state so every view matches the active skin.
#[derive(Debug, Clone, Copy)]
pub struct ActivePalette(pub Palette);

impl Global for ActivePalette {}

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
        if let Some(active) = cx.try_global::<ActivePalette>() {
            return active.0;
        }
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

/// Returns a display label for each `AppSkin`.
pub fn skin_label(skin: AppSkin) -> &'static str {
    match skin {
        AppSkin::Graphite => "Graphite",
        AppSkin::Paper => "Paper",
        AppSkin::Nord => "Nord",
        AppSkin::Dracula => "Dracula",
        AppSkin::TokyoNight => "Tokyo Night",
        AppSkin::Catppuccin => "Catppuccin",
        AppSkin::SolarizedDark => "Solarized",
        AppSkin::Forest => "Forest",
        AppSkin::Ocean => "Ocean",
        AppSkin::Sunset => "Sunset",
        AppSkin::RosePine => "Rose Pine",
        AppSkin::Mono => "Mono",
        AppSkin::Custom => "Custom",
    }
}

/// Resolves a complete `Palette` for any `AppSkin`, optionally loading a validated `CustomAppTheme`.
pub fn palette_for_skin(skin: AppSkin, custom: Option<&CustomAppTheme>) -> Palette {
    match skin {
        AppSkin::Graphite => Palette::dark(),
        AppSkin::Paper => Palette::light(),
        AppSkin::Nord => Palette {
            is_dark: true,
            background: 0x242933,
            sidebar_bg: 0x292F3A,
            card_bg: 0x2E3440,
            card_alt: 0x363D4B,
            active_bg: 0x233E4A,
            active_fg: 0x8FDBEE,
            border: 0x434C5E,
            border_soft: 0x3B4252,
            text: 0xECEFF4,
            text_muted: 0xC6CEDC,
            accent: 0x88C0D0,
            download: 0x88C0D0,
            upload: 0xEBCB8B,
            success: 0xA3BE8C,
            warning: 0xEBCB8B,
            danger: 0xE59AA2,
            tag_ok: TagColors {
                bg: 0x263829,
                fg: 0xB8D4A2,
            },
            tag_warn: TagColors {
                bg: 0x3F331E,
                fg: 0xF0D9A3,
            },
            tag_err: TagColors {
                bg: 0x42242A,
                fg: 0xF2B1B7,
            },
            tag_info: TagColors {
                bg: 0x233A46,
                fg: 0x99D8E9,
            },
            tag_neutral: TagColors {
                bg: 0x3B4252,
                fg: 0xE5E9F0,
            },
        },
        AppSkin::Dracula => Palette {
            is_dark: true,
            background: 0x1E1F29,
            sidebar_bg: 0x232531,
            card_bg: 0x282A36,
            card_alt: 0x313444,
            active_bg: 0x382C4C,
            active_fg: 0xD2BAFF,
            border: 0x44475A,
            border_soft: 0x36394A,
            text: 0xF8F8F2,
            text_muted: 0xBFC6DE,
            accent: 0xBD93F9,
            download: 0x8BE9FD,
            upload: 0xFFB86C,
            success: 0x50FA7B,
            warning: 0xF1FA8C,
            danger: 0xFF8A8A,
            tag_ok: TagColors {
                bg: 0x183825,
                fg: 0x86FBA4,
            },
            tag_warn: TagColors {
                bg: 0x3B3716,
                fg: 0xF4FA9E,
            },
            tag_err: TagColors {
                bg: 0x401E24,
                fg: 0xFFA5A5,
            },
            tag_info: TagColors {
                bg: 0x1D3742,
                fg: 0x9BEBFD,
            },
            tag_neutral: TagColors {
                bg: 0x373A4D,
                fg: 0xE4E6F0,
            },
        },
        AppSkin::TokyoNight => Palette {
            is_dark: true,
            background: 0x14161F,
            sidebar_bg: 0x181B26,
            card_bg: 0x1D212F,
            card_alt: 0x24293A,
            active_bg: 0x1E2F4A,
            active_fg: 0x8BB8FF,
            border: 0x333A52,
            border_soft: 0x272D42,
            text: 0xE4EAFA,
            text_muted: 0xA9B4D2,
            accent: 0x7AA2F7,
            download: 0x7DCFFF,
            upload: 0xFF9E64,
            success: 0x9ECE6A,
            warning: 0xE0AF68,
            danger: 0xF7839A,
            tag_ok: TagColors {
                bg: 0x1E2F1B,
                fg: 0xB3DF82,
            },
            tag_warn: TagColors {
                bg: 0x382B16,
                fg: 0xF0C782,
            },
            tag_err: TagColors {
                bg: 0x3A1B24,
                fg: 0xFBA0B3,
            },
            tag_info: TagColors {
                bg: 0x1A2E44,
                fg: 0x90D4FF,
            },
            tag_neutral: TagColors {
                bg: 0x2A3044,
                fg: 0xCBD5EC,
            },
        },
        AppSkin::Catppuccin => Palette {
            is_dark: true,
            background: 0x161622,
            sidebar_bg: 0x1B1B2A,
            card_bg: 0x202033,
            card_alt: 0x292940,
            active_bg: 0x2F294D,
            active_fg: 0xD2BBFA,
            border: 0x3D3E57,
            border_soft: 0x303047,
            text: 0xE6ECFA,
            text_muted: 0xB4BDD6,
            accent: 0xCBA6F7,
            download: 0x89DCEB,
            upload: 0xFAB387,
            success: 0xA6E3A1,
            warning: 0xF9E2AF,
            danger: 0xF599B2,
            tag_ok: TagColors {
                bg: 0x1C3121,
                fg: 0xB8EBB3,
            },
            tag_warn: TagColors {
                bg: 0x382F1B,
                fg: 0xFBE9C0,
            },
            tag_err: TagColors {
                bg: 0x3A1D29,
                fg: 0xF9B0C5,
            },
            tag_info: TagColors {
                bg: 0x1B313B,
                fg: 0xA0E5F2,
            },
            tag_neutral: TagColors {
                bg: 0x2E3046,
                fg: 0xD5DCF0,
            },
        },
        AppSkin::SolarizedDark => Palette {
            is_dark: true,
            background: 0x00212B,
            sidebar_bg: 0x032630,
            card_bg: 0x07313C,
            card_alt: 0x0C3C4A,
            active_bg: 0x0C434F,
            active_fg: 0x62E1D8,
            border: 0x1A4E5D,
            border_soft: 0x12404D,
            text: 0xE9F0EA,
            text_muted: 0xA5BAC0,
            accent: 0x36BDB3,
            download: 0x3DC2B8,
            upload: 0xE29B3F,
            success: 0x9BC44D,
            warning: 0xE4B637,
            danger: 0xF28482,
            tag_ok: TagColors {
                bg: 0x183819,
                fg: 0xB4D96A,
            },
            tag_warn: TagColors {
                bg: 0x382E0F,
                fg: 0xF0CC59,
            },
            tag_err: TagColors {
                bg: 0x3D1E1D,
                fg: 0xF7A19F,
            },
            tag_info: TagColors {
                bg: 0x0E3D43,
                fg: 0x62E1D8,
            },
            tag_neutral: TagColors {
                bg: 0x14414D,
                fg: 0xCFDCE0,
            },
        },
        AppSkin::Forest => Palette {
            is_dark: true,
            background: 0x0F1713,
            sidebar_bg: 0x131D18,
            card_bg: 0x18241E,
            card_alt: 0x202F27,
            active_bg: 0x183827,
            active_fg: 0x86EFAC,
            border: 0x2C4035,
            border_soft: 0x23332A,
            text: 0xECF4EE,
            text_muted: 0xA8C0B1,
            accent: 0x4ADE80,
            download: 0x4ADE80,
            upload: 0xF6B352,
            success: 0x6EE7B7,
            warning: 0xFCD34D,
            danger: 0xFCA5A5,
            tag_ok: TagColors {
                bg: 0x123222,
                fg: 0x86EFAC,
            },
            tag_warn: TagColors {
                bg: 0x34290E,
                fg: 0xFDE073,
            },
            tag_err: TagColors {
                bg: 0x381A1C,
                fg: 0xFBB3B3,
            },
            tag_info: TagColors {
                bg: 0x14332C,
                fg: 0x7CF0DA,
            },
            tag_neutral: TagColors {
                bg: 0x25352C,
                fg: 0xD2E3D8,
            },
        },
        AppSkin::Ocean => Palette {
            is_dark: true,
            background: 0x0A1520,
            sidebar_bg: 0x0D1A28,
            card_bg: 0x122233,
            card_alt: 0x182C42,
            active_bg: 0x123752,
            active_fg: 0x7DD3FC,
            border: 0x243F5A,
            border_soft: 0x1C3248,
            text: 0xEBF4FC,
            text_muted: 0xA3BAD2,
            accent: 0x38BDF8,
            download: 0x38BDF8,
            upload: 0xFBBF24,
            success: 0x34D399,
            warning: 0xFCD34D,
            danger: 0xFB8F99,
            tag_ok: TagColors {
                bg: 0x0C3028,
                fg: 0x6EE7B7,
            },
            tag_warn: TagColors {
                bg: 0x33270D,
                fg: 0xFDE073,
            },
            tag_err: TagColors {
                bg: 0x381A22,
                fg: 0xFCAAB1,
            },
            tag_info: TagColors {
                bg: 0x10334D,
                fg: 0x7DD3FC,
            },
            tag_neutral: TagColors {
                bg: 0x1F3347,
                fg: 0xCFE0F0,
            },
        },
        AppSkin::Sunset => Palette {
            is_dark: true,
            background: 0x191214,
            sidebar_bg: 0x20171A,
            card_bg: 0x261B1F,
            card_alt: 0x312328,
            active_bg: 0x45261D,
            active_fg: 0xFDBA74,
            border: 0x463138,
            border_soft: 0x39272D,
            text: 0xFAF0EE,
            text_muted: 0xCCB2B0,
            accent: 0xFB923C,
            download: 0xFDBA74,
            upload: 0xF472B6,
            success: 0x6EE7B7,
            warning: 0xFCD34D,
            danger: 0xFCA5A5,
            tag_ok: TagColors {
                bg: 0x153328,
                fg: 0x86EFAC,
            },
            tag_warn: TagColors {
                bg: 0x3A280F,
                fg: 0xFDE073,
            },
            tag_err: TagColors {
                bg: 0x3E1B20,
                fg: 0xFDB4B4,
            },
            tag_info: TagColors {
                bg: 0x3E251A,
                fg: 0xFDBA74,
            },
            tag_neutral: TagColors {
                bg: 0x36282D,
                fg: 0xEAD6D4,
            },
        },
        AppSkin::RosePine => Palette {
            is_dark: true,
            background: 0x15131E,
            sidebar_bg: 0x1A1726,
            card_bg: 0x201D30,
            card_alt: 0x29253C,
            active_bg: 0x39243A,
            active_fg: 0xF7B8CC,
            border: 0x3F3957,
            border_soft: 0x322D47,
            text: 0xEAE6F6,
            text_muted: 0xB8B1CE,
            accent: 0xEBBCBA,
            download: 0x9CCFD8,
            upload: 0xF6C177,
            success: 0x9CCFD8,
            warning: 0xF6C177,
            danger: 0xF09BB2,
            tag_ok: TagColors {
                bg: 0x1A3038,
                fg: 0xAEE0E9,
            },
            tag_warn: TagColors {
                bg: 0x3A2D1A,
                fg: 0xF9CFA0,
            },
            tag_err: TagColors {
                bg: 0x3E1E2C,
                fg: 0xF7B2C5,
            },
            tag_info: TagColors {
                bg: 0x34243A,
                fg: 0xF5D0CE,
            },
            tag_neutral: TagColors {
                bg: 0x2E2942,
                fg: 0xDCD7EB,
            },
        },
        AppSkin::Mono => Palette {
            is_dark: true,
            background: 0x101010,
            sidebar_bg: 0x151515,
            card_bg: 0x1B1B1B,
            card_alt: 0x242424,
            active_bg: 0x2E2E2E,
            active_fg: 0xFFFFFF,
            border: 0x383838,
            border_soft: 0x2B2B2B,
            text: 0xF5F5F5,
            text_muted: 0xB8B8B8,
            accent: 0xE5E5E5,
            download: 0xF0F0F0,
            upload: 0xC8C8C8,
            success: 0xD4D4D4,
            warning: 0xE2E2E2,
            danger: 0xFCA5A5,
            tag_ok: TagColors {
                bg: 0x262626,
                fg: 0xEAEAEA,
            },
            tag_warn: TagColors {
                bg: 0x2C2C2C,
                fg: 0xF5F5F5,
            },
            tag_err: TagColors {
                bg: 0x361A1A,
                fg: 0xFCA5A5,
            },
            tag_info: TagColors {
                bg: 0x2A2A2A,
                fg: 0xF0F0F0,
            },
            tag_neutral: TagColors {
                bg: 0x262626,
                fg: 0xDCDCDC,
            },
        },
        AppSkin::Custom => match custom {
            Some(c) => palette_from_custom(c),
            None => Palette::dark(),
        },
    }
}

fn palette_from_custom(c: &CustomAppTheme) -> Palette {
    let base = if c.is_dark {
        Palette::dark()
    } else {
        Palette::light()
    };
    let background = hex_u32(&c.background, base.background);
    let sidebar_bg = hex_u32(&c.sidebar_bg, base.sidebar_bg);
    let card_bg = hex_u32(&c.card_bg, base.card_bg);
    let card_alt = hex_u32(&c.card_alt, base.card_alt);
    let active_bg = hex_u32(&c.active_bg, base.active_bg);
    let active_fg = hex_u32(&c.active_fg, base.active_fg);
    let border = hex_u32(&c.border, base.border);
    let border_soft = hex_u32(&c.border_soft, base.border_soft);
    let text = hex_u32(&c.text, base.text);
    let text_muted = hex_u32(&c.text_muted, base.text_muted);
    let accent = hex_u32(&c.accent, base.accent);
    let download = hex_u32(&c.download, base.download);
    let upload = hex_u32(&c.upload, base.upload);
    let success = hex_u32(&c.success, base.success);
    let warning = hex_u32(&c.warning, base.warning);
    let danger = hex_u32(&c.danger, base.danger);
    let tag = |fg: u32, fallback_bg: u32| -> TagColors {
        let bg = blend_rgb(card_bg, fg, if c.is_dark { 0.16 } else { 0.12 });
        if contrast_ratio(fg, bg) >= 4.5 {
            TagColors { bg, fg }
        } else {
            TagColors {
                bg: fallback_bg,
                fg: if relative_luminance(fallback_bg) > 0.4 {
                    0x111827
                } else {
                    0xF8FAFC
                },
            }
        }
    };
    Palette {
        is_dark: c.is_dark,
        background,
        sidebar_bg,
        card_bg,
        card_alt,
        active_bg,
        active_fg,
        border,
        border_soft,
        text,
        text_muted,
        accent,
        download,
        upload,
        success,
        warning,
        danger,
        tag_ok: tag(success, base.tag_ok.bg),
        tag_warn: tag(warning, base.tag_warn.bg),
        tag_err: tag(danger, base.tag_err.bg),
        tag_info: tag(accent, base.tag_info.bg),
        tag_neutral: TagColors {
            bg: card_alt,
            fg: if contrast_ratio(text, card_alt) >= 4.5 {
                text
            } else {
                base.tag_neutral.fg
            },
        },
    }
}

pub fn blend_rgb(bg: u32, fg: u32, alpha: f32) -> u32 {
    let a = alpha.clamp(0.0, 1.0);
    let mix = |shift: u32| -> u32 {
        let b = ((bg >> shift) & 0xFF) as f32;
        let f = ((fg >> shift) & 0xFF) as f32;
        (b * (1.0 - a) + f * a).round().clamp(0.0, 255.0) as u32
    };
    (mix(16) << 16) | (mix(8) << 8) | mix(0)
}

pub fn bold_weight(bold: bool) -> FontWeight {
    if bold {
        FontWeight::BOLD
    } else {
        FontWeight::NORMAL
    }
}

/// Parses `#RRGGBB` or `#RGB` into `u32` hex, returning `fallback` if malformed.
pub fn hex_u32(input: &str, fallback: u32) -> u32 {
    let s = input.trim().trim_start_matches('#');
    if s.len() == 6 {
        u32::from_str_radix(s, 16).unwrap_or(fallback)
    } else if s.len() == 3 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
        let expanded: String = s.chars().flat_map(|c| std::iter::repeat_n(c, 2)).collect();
        u32::from_str_radix(&expanded, 16).unwrap_or(fallback)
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
    fn all_builtin_skins_pass_wcag_aa() {
        for skin in AppSkin::ALL {
            if skin == AppSkin::Custom {
                let p = palette_for_skin(skin, Some(&CustomAppTheme::default()));
                assert_aa_palette("Custom(default)", p);
                assert_aa_palette("Custom(none)", palette_for_skin(skin, None));
            } else {
                assert_aa_palette(skin_label(skin), palette_for_skin(skin, None));
            }
        }
    }

    #[test]
    fn hex_parser_and_muted_fallback_work() {
        assert_eq!(hex_u32("#1a2b3c", 0), 0x1A2B3C);
        assert_eq!(hex_u32("#abc", 0), 0xAABBCC);
        assert_eq!(hex_u32("xyz", 0xFFFFFF), 0xFFFFFF);
        assert!(contrast_ratio(readable_muted_for_bg(0x1A1D29), 0x1A1D29) >= 4.5);
        assert!(contrast_ratio(readable_muted_for_bg(0xFFFFFF), 0xFFFFFF) >= 4.5);
    }
}
