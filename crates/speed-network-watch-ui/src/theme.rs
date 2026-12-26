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

/// Active typography, corner-radius & brand overrides driven by the active skin or user settings.
#[derive(Debug, Clone)]
pub struct ActiveChromeStyle {
    pub font_family: String,
    pub numeric_font_family: String,
    pub font_scale_percent: u16,
    pub card_radius: u32,
    pub app_logo_image: String,
    pub app_icon_pack_id: String,
}

impl Global for ActiveChromeStyle {}

impl Default for ActiveChromeStyle {
    fn default() -> Self {
        Self {
            font_family: UI_FONT.to_owned(),
            numeric_font_family: NUMERIC_FONT.to_owned(),
            font_scale_percent: 100,
            card_radius: 8,
            app_logo_image: String::new(),
            app_icon_pack_id: String::new(),
        }
    }
}

impl ActiveChromeStyle {
    pub fn current(cx: &App) -> Self {
        cx.try_global::<ActiveChromeStyle>()
            .cloned()
            .unwrap_or_default()
    }
}

pub fn scaled_font(base_pt: f32, cx: &App) -> f32 {
    base_pt * (f32::from(ActiveChromeStyle::current(cx).font_scale_percent) / 100.0)
}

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
            border: 0x35404E,
            border_soft: 0x262E38,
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
            background: 0xE8EDF2,
            sidebar_bg: 0xF5F7FA,
            card_bg: 0xFFFFFF,
            card_alt: 0xE3E9EF,
            active_bg: 0xD8EFEA,
            active_fg: 0x0A5C55,
            border: 0xAEBAC7,
            border_soft: 0xCBD3DC,
            text: 0x14191F,
            text_muted: 0x454F5D,
            accent: 0x0B615A,
            download: 0x0B615A,
            upload: 0x9A4204,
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
        AppSkin::Everforest => "Everforest",
        AppSkin::Kanagawa => "Kanagawa",
        AppSkin::Gruvbox => "Gruvbox Dark",
        AppSkin::CyberpunkNeon => "Cyberpunk Neon",
        AppSkin::Synthwave => "Synthwave '84",
        AppSkin::OneDark => "One Dark",
        AppSkin::AyuDark => "Ayu Dark",
        AppSkin::MaterialPalenight => "Material Palenight",
        AppSkin::ObsidianGold => "Obsidian Gold",
        AppSkin::AmberTerminal => "Amber Terminal",
        AppSkin::MatrixTerminal => "Matrix Terminal",
        AppSkin::MidnightAmethyst => "Midnight Amethyst",
        AppSkin::Nebula => "Nebula",
        AppSkin::CopperForge => "Copper Forge",
        AppSkin::CyberEmerald => "Cyber Emerald",
        AppSkin::GruvboxLight => "Gruvbox Light",
        AppSkin::CatppuccinLatte => "Catppuccin Latte",
        AppSkin::OneLight => "One Light",
        AppSkin::RosePineDawn => "Rosé Pine Dawn",
        AppSkin::SakuraBloom => "Sakura Bloom",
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
            download: 0xFCD34D,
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
        AppSkin::Everforest => Palette {
            is_dark: true,
            background: 0x2D353B,
            sidebar_bg: 0x232A2E,
            card_bg: 0x343F44,
            card_alt: 0x3D484D,
            active_bg: 0x293E3B,
            active_fg: 0xA7C080,
            border: 0x4F5B58,
            border_soft: 0x3D484D,
            text: 0xD3C6AA,
            text_muted: 0xAFB9B2,
            accent: 0xA7C080,
            download: 0x83C092,
            upload: 0xDBBC7F,
            success: 0xA7C080,
            warning: 0xDBBC7F,
            danger: 0xEA9293,
            tag_ok: TagColors {
                bg: 0x46544E,
                fg: 0xBACD9B,
            },
            tag_warn: TagColors {
                bg: 0x4F534D,
                fg: 0xE0C58F,
            },
            tag_err: TagColors {
                bg: 0x514C51,
                fg: 0xF0B2B2,
            },
            tag_info: TagColors {
                bg: 0x46544E,
                fg: 0xBACD9B,
            },
            tag_neutral: TagColors {
                bg: 0x3D484D,
                fg: 0xD3C6AA,
            },
        },
        AppSkin::Kanagawa => Palette {
            is_dark: true,
            background: 0x1F1F28,
            sidebar_bg: 0x16161D,
            card_bg: 0x2A2A37,
            card_alt: 0x363646,
            active_bg: 0x26344A,
            active_fg: 0xAEC1E7,
            border: 0x54546D,
            border_soft: 0x363646,
            text: 0xDCD7BA,
            text_muted: 0xA8A0AC,
            accent: 0x87A3DB,
            download: 0x7FB4CA,
            upload: 0xE6C384,
            success: 0x98BB6C,
            warning: 0xE6C384,
            danger: 0xEF6B6B,
            tag_ok: TagColors {
                bg: 0x3C413F,
                fg: 0x98BB6C,
            },
            tag_warn: TagColors {
                bg: 0x484243,
                fg: 0xE6C384,
            },
            tag_err: TagColors {
                bg: 0x4A343F,
                fg: 0xF28888,
            },
            tag_info: TagColors {
                bg: 0x393D51,
                fg: 0x92ACDE,
            },
            tag_neutral: TagColors {
                bg: 0x363646,
                fg: 0xDCD7BA,
            },
        },
        AppSkin::Gruvbox => Palette {
            is_dark: true,
            background: 0x282828,
            sidebar_bg: 0x1D2021,
            card_bg: 0x3C3836,
            card_alt: 0x504945,
            active_bg: 0x3C3836,
            active_fg: 0xFE821D,
            border: 0x665C54,
            border_soft: 0x504945,
            text: 0xEBDBB2,
            text_muted: 0xC8BBA4,
            accent: 0xFEA964,
            download: 0x8BAB9F,
            upload: 0xFE821D,
            success: 0xB8BB26,
            warning: 0xFABD2F,
            danger: 0xFC8172,
            tag_ok: TagColors {
                bg: 0x504D33,
                fg: 0xC3C547,
            },
            tag_warn: TagColors {
                bg: 0x5A4D35,
                fg: 0xFABD2F,
            },
            tag_err: TagColors {
                bg: 0x5B4440,
                fg: 0xFDA49A,
            },
            tag_info: TagColors {
                bg: 0x5B4A3D,
                fg: 0xFEB070,
            },
            tag_neutral: TagColors {
                bg: 0x504945,
                fg: 0xEBDBB2,
            },
        },
        AppSkin::CyberpunkNeon => Palette {
            is_dark: true,
            background: 0x0C0914,
            sidebar_bg: 0x090710,
            card_bg: 0x161124,
            card_alt: 0x201933,
            active_bg: 0x172F3B,
            active_fg: 0x67E8F9,
            border: 0x3A2D54,
            border_soft: 0x251C38,
            text: 0xF2ECFA,
            text_muted: 0xB8ABC9,
            accent: 0x22D3EE,
            download: 0x22D3EE,
            upload: 0xFB7185,
            success: 0x05D9E8,
            warning: 0xFCEE0A,
            danger: 0xFF2A6D,
            tag_ok: TagColors {
                bg: 0x142C47,
                fg: 0x05D9E8,
            },
            tag_warn: TagColors {
                bg: 0x3C2F23,
                fg: 0xFCEE0A,
            },
            tag_err: TagColors {
                bg: 0x3C1033,
                fg: 0xFF3A78,
            },
            tag_info: TagColors {
                bg: 0x13304A,
                fg: 0x00F0FF,
            },
            tag_neutral: TagColors {
                bg: 0x24113D,
                fg: 0xF4E9FF,
            },
        },
        AppSkin::Synthwave => Palette {
            is_dark: true,
            background: 0x181024,
            sidebar_bg: 0x120B1C,
            card_bg: 0x231734,
            card_alt: 0x2E2044,
            active_bg: 0x3E1E3C,
            active_fg: 0xF9A8D4,
            border: 0x4A335F,
            border_soft: 0x332245,
            text: 0xF9EDF8,
            text_muted: 0xC4AACB,
            accent: 0xF472B6,
            download: 0x38BDF8,
            upload: 0xFDBA74,
            success: 0x72F1B8,
            warning: 0xFEDE5D,
            danger: 0xFE4450,
            tag_ok: TagColors {
                bg: 0x323751,
                fg: 0x72F1B8,
            },
            tag_warn: TagColors {
                bg: 0x493442,
                fg: 0xFEDE5D,
            },
            tag_err: TagColors {
                bg: 0x491C40,
                fg: 0xFE616B,
            },
            tag_info: TagColors {
                bg: 0x492556,
                fg: 0xFF7EDB,
            },
            tag_neutral: TagColors {
                bg: 0x341B52,
                fg: 0xFFE6FB,
            },
        },
        AppSkin::OneDark => Palette {
            is_dark: true,
            background: 0x282C34,
            sidebar_bg: 0x21252B,
            card_bg: 0x2F343F,
            card_alt: 0x3A3F4B,
            active_bg: 0x353B45,
            active_fg: 0x76BAF1,
            border: 0x4B5263,
            border_soft: 0x3A3F4B,
            text: 0xABB2BF,
            text_muted: 0xB4BCCB,
            accent: 0x69B3F0,
            download: 0x56B6C2,
            upload: 0xCB83E0,
            success: 0x98C379,
            warning: 0xE5C07B,
            danger: 0xE5828A,
            tag_ok: TagColors {
                bg: 0x404B48,
                fg: 0x9CC67F,
            },
            tag_warn: TagColors {
                bg: 0x4C4A49,
                fg: 0xE5C07B,
            },
            tag_err: TagColors {
                bg: 0x4C404B,
                fg: 0xEB9FA5,
            },
            tag_info: TagColors {
                bg: 0x38485B,
                fg: 0x7FBEF2,
            },
            tag_neutral: TagColors {
                bg: 0x3A3F4B,
                fg: 0xABB2BF,
            },
        },
        AppSkin::AyuDark => Palette {
            is_dark: true,
            background: 0x0F1419,
            sidebar_bg: 0x0B0E14,
            card_bg: 0x1F2937,
            card_alt: 0x273242,
            active_bg: 0x253A47,
            active_fg: 0x39BAE6,
            border: 0x475569,
            border_soft: 0x283344,
            text: 0xB3B1AD,
            text_muted: 0xA3ADB8,
            accent: 0x39BAE6,
            download: 0x39BAE6,
            upload: 0xFF8F40,
            success: 0xC2D94C,
            warning: 0xFFB454,
            danger: 0xF07178,
            tag_ok: TagColors {
                bg: 0x39453A,
                fg: 0xC2D94C,
            },
            tag_warn: TagColors {
                bg: 0x433F3C,
                fg: 0xFFB454,
            },
            tag_err: TagColors {
                bg: 0x403541,
                fg: 0xF2848A,
            },
            tag_info: TagColors {
                bg: 0x234053,
                fg: 0x39BAE6,
            },
            tag_neutral: TagColors {
                bg: 0x273242,
                fg: 0xB3B1AD,
            },
        },
        AppSkin::MaterialPalenight => Palette {
            is_dark: true,
            background: 0x252A3A,
            sidebar_bg: 0x1E2230,
            card_bg: 0x2D3347,
            card_alt: 0x383E56,
            active_bg: 0x313C58,
            active_fg: 0x99CCFF,
            border: 0x525777,
            border_soft: 0x3A3F59,
            text: 0xEEFFFF,
            text_muted: 0xB5BED8,
            accent: 0xBFA0E8,
            download: 0x82AAFF,
            upload: 0xFDBA74,
            success: 0xC3E88D,
            warning: 0xFFCB6B,
            danger: 0xF17D83,
            tag_ok: TagColors {
                bg: 0x475155,
                fg: 0xC3E88D,
            },
            tag_warn: TagColors {
                bg: 0x504C4F,
                fg: 0xFFCB6B,
            },
            tag_err: TagColors {
                bg: 0x4E4053,
                fg: 0xF49DA2,
            },
            tag_info: TagColors {
                bg: 0x484464,
                fg: 0xD3A9EF,
            },
            tag_neutral: TagColors {
                bg: 0x3A3F58,
                fg: 0xEEFFFF,
            },
        },
        AppSkin::ObsidianGold => Palette {
            is_dark: true,
            background: 0x0E0D0B,
            sidebar_bg: 0x090807,
            card_bg: 0x191714,
            card_alt: 0x24211C,
            active_bg: 0x2E2616,
            active_fg: 0xE5C07B,
            border: 0x3D372C,
            border_soft: 0x27231C,
            text: 0xF3EBDD,
            text_muted: 0xBDB09B,
            accent: 0xE5C07B,
            download: 0xE5C07B,
            upload: 0x93C5FD,
            success: 0xB5C99A,
            warning: 0xE5C07B,
            danger: 0xE5989B,
            tag_ok: TagColors {
                bg: 0x323329,
                fg: 0xB5C99A,
            },
            tag_warn: TagColors {
                bg: 0x3A3224,
                fg: 0xE5C07B,
            },
            tag_err: TagColors {
                bg: 0x3A2C2A,
                fg: 0xE5989B,
            },
            tag_info: TagColors {
                bg: 0x3A3224,
                fg: 0xE5C07B,
            },
            tag_neutral: TagColors {
                bg: 0x24211C,
                fg: 0xF3EBDD,
            },
        },
        AppSkin::AmberTerminal => Palette {
            is_dark: true,
            background: 0x151109,
            sidebar_bg: 0x0E0B05,
            card_bg: 0x20190C,
            card_alt: 0x2C2211,
            active_bg: 0x3A2A12,
            active_fg: 0xFCD34D,
            border: 0x59421E,
            border_soft: 0x302412,
            text: 0xFCE8C4,
            text_muted: 0xD6B884,
            accent: 0xF59E0B,
            download: 0xF59E0B,
            upload: 0xC4E59B,
            success: 0xB5FF4D,
            warning: 0xFFB000,
            danger: 0xFF5544,
            tag_ok: TagColors {
                bg: 0x363B14,
                fg: 0xB5FF4D,
            },
            tag_warn: TagColors {
                bg: 0x422F08,
                fg: 0xFFB000,
            },
            tag_err: TagColors {
                bg: 0x422012,
                fg: 0xFF5847,
            },
            tag_info: TagColors {
                bg: 0x422F08,
                fg: 0xFFB000,
            },
            tag_neutral: TagColors {
                bg: 0x2A1F0D,
                fg: 0xFFE4B5,
            },
        },
        AppSkin::MatrixTerminal => Palette {
            is_dark: true,
            background: 0x08110B,
            sidebar_bg: 0x050C08,
            card_bg: 0x0F1D14,
            card_alt: 0x16291D,
            active_bg: 0x183422,
            active_fg: 0x86EFAC,
            border: 0x2A5238,
            border_soft: 0x183322,
            text: 0xDFF7E5,
            text_muted: 0x9AD0AA,
            accent: 0x4ADE80,
            download: 0x4ADE80,
            upload: 0xFACC15,
            success: 0x00FF66,
            warning: 0xC6FF00,
            danger: 0xFF5252,
            tag_ok: TagColors {
                bg: 0x063F1B,
                fg: 0x00FF66,
            },
            tag_warn: TagColors {
                bg: 0x263F0B,
                fg: 0xC6FF00,
            },
            tag_err: TagColors {
                bg: 0x2F2318,
                fg: 0xFF5252,
            },
            tag_info: TagColors {
                bg: 0x0F3F0E,
                fg: 0x39FF14,
            },
            tag_neutral: TagColors {
                bg: 0x0C2814,
                fg: 0xD8FFE0,
            },
        },
        AppSkin::MidnightAmethyst => Palette {
            is_dark: true,
            background: 0x151020,
            sidebar_bg: 0x0E0A17,
            card_bg: 0x20182E,
            card_alt: 0x2C2140,
            active_bg: 0x35214F,
            active_fg: 0xD8B4FE,
            border: 0x5B4480,
            border_soft: 0x2E2142,
            text: 0xF3E8FF,
            text_muted: 0xC4B5FD,
            accent: 0xC084FC,
            download: 0x38BDF8,
            upload: 0xF472B6,
            success: 0x4ADE80,
            warning: 0xFACC15,
            danger: 0xFB7185,
            tag_ok: TagColors {
                bg: 0x27383B,
                fg: 0x4ADE80,
            },
            tag_warn: TagColors {
                bg: 0x43352A,
                fg: 0xFACC15,
            },
            tag_err: TagColors {
                bg: 0x43263C,
                fg: 0xFB7185,
            },
            tag_info: TagColors {
                bg: 0x3A294F,
                fg: 0xC084FC,
            },
            tag_neutral: TagColors {
                bg: 0x2C2140,
                fg: 0xF3E8FF,
            },
        },
        AppSkin::Nebula => Palette {
            is_dark: true,
            background: 0x0D1424,
            sidebar_bg: 0x080D19,
            card_bg: 0x162136,
            card_alt: 0x1F2D47,
            active_bg: 0x1E3550,
            active_fg: 0x67E8F9,
            border: 0x38537E,
            border_soft: 0x1B2C44,
            text: 0xE0F2FE,
            text_muted: 0x9AB4D4,
            accent: 0x22D3EE,
            download: 0x38BDF8,
            upload: 0xFB7185,
            success: 0x34D399,
            warning: 0xFBBF24,
            danger: 0xF87171,
            tag_ok: TagColors {
                bg: 0x1B3D46,
                fg: 0x34D399,
            },
            tag_warn: TagColors {
                bg: 0x3B3A33,
                fg: 0xFBBF24,
            },
            tag_err: TagColors {
                bg: 0x3A2E3F,
                fg: 0xF87272,
            },
            tag_info: TagColors {
                bg: 0x183D53,
                fg: 0x22D3EE,
            },
            tag_neutral: TagColors {
                bg: 0x1F2D47,
                fg: 0xE0F2FE,
            },
        },
        AppSkin::CopperForge => Palette {
            is_dark: true,
            background: 0x18110E,
            sidebar_bg: 0x110C0A,
            card_bg: 0x241914,
            card_alt: 0x31221B,
            active_bg: 0x3B2419,
            active_fg: 0xF4A261,
            border: 0x523528,
            border_soft: 0x2E2019,
            text: 0xF6E7DC,
            text_muted: 0xCBB2A2,
            accent: 0xE76F51,
            download: 0xE9C46A,
            upload: 0x7DD3FC,
            success: 0xA7C957,
            warning: 0xE9C46A,
            danger: 0xEF6461,
            tag_ok: TagColors {
                bg: 0x39351F,
                fg: 0xA7C957,
            },
            tag_warn: TagColors {
                bg: 0x443422,
                fg: 0xE9C46A,
            },
            tag_err: TagColors {
                bg: 0x442520,
                fg: 0xF06F6C,
            },
            tag_info: TagColors {
                bg: 0x43271E,
                fg: 0xE8785B,
            },
            tag_neutral: TagColors {
                bg: 0x31221B,
                fg: 0xF6E7DC,
            },
        },
        AppSkin::CyberEmerald => Palette {
            is_dark: true,
            background: 0x041310,
            sidebar_bg: 0x020C09,
            card_bg: 0x0A201B,
            card_alt: 0x102E26,
            active_bg: 0x123F31,
            active_fg: 0x34D399,
            border: 0x224B3F,
            border_soft: 0x133328,
            text: 0xE6FFF5,
            text_muted: 0xA7F3D0,
            accent: 0x10B981,
            download: 0x34D399,
            upload: 0xF59E0B,
            success: 0x4ADE80,
            warning: 0xFBBF24,
            danger: 0xF87171,
            tag_ok: TagColors {
                bg: 0x143E2B,
                fg: 0x4ADE80,
            },
            tag_warn: TagColors {
                bg: 0x31391C,
                fg: 0xFBBF24,
            },
            tag_err: TagColors {
                bg: 0x302D29,
                fg: 0xF87171,
            },
            tag_info: TagColors {
                bg: 0x0B382B,
                fg: 0x10B981,
            },
            tag_neutral: TagColors {
                bg: 0x102E26,
                fg: 0xE6FFF5,
            },
        },
        AppSkin::GruvboxLight => Palette {
            is_dark: false,
            background: 0xF2E5BC,
            sidebar_bg: 0xEAD9A8,
            card_bg: 0xFFFBDF,
            card_alt: 0xEBDBB2,
            active_bg: 0xF0DFB8,
            active_fg: 0x7C2D12,
            border: 0xC3B18D,
            border_soft: 0xDFD0AE,
            text: 0x282828,
            text_muted: 0x504945,
            accent: 0x8C2D02,
            download: 0x055261,
            upload: 0x7A4304,
            success: 0x6B660D,
            warning: 0x7E4E0A,
            danger: 0x9D0006,
            tag_ok: TagColors {
                bg: 0xE9E5BF,
                fg: 0x6B660D,
            },
            tag_warn: TagColors {
                bg: 0xEDE3BF,
                fg: 0x88590F,
            },
            tag_err: TagColors {
                bg: 0xEED8BE,
                fg: 0x9D0006,
            },
            tag_info: TagColors {
                bg: 0xEFDEBE,
                fg: 0xA93803,
            },
            tag_neutral: TagColors {
                bg: 0xEBDBB2,
                fg: 0x282828,
            },
        },
        AppSkin::CatppuccinLatte => Palette {
            is_dark: false,
            background: 0xEFF1F5,
            sidebar_bg: 0xE6E9EF,
            card_bg: 0xFFFFFF,
            card_alt: 0xE6E9EF,
            active_bg: 0xDCE5F8,
            active_fg: 0x1B4FD1,
            border: 0xBCC0CC,
            border_soft: 0xCCD0DA,
            text: 0x4C4F69,
            text_muted: 0x5C5F77,
            accent: 0x1B5DE0,
            download: 0x036D9A,
            upload: 0x8839EF,
            success: 0x358323,
            warning: 0xA26715,
            danger: 0xD20F39,
            tag_ok: TagColors {
                bg: 0xE7F0E5,
                fg: 0x307820,
            },
            tag_warn: TagColors {
                bg: 0xF4EDE3,
                fg: 0x945E13,
            },
            tag_err: TagColors {
                bg: 0xFAE2E7,
                fg: 0xCB0E37,
            },
            tag_info: TagColors {
                bg: 0xE4ECFB,
                fg: 0x1B5DE0,
            },
            tag_neutral: TagColors {
                bg: 0xE6E9EF,
                fg: 0x4C4F69,
            },
        },
        AppSkin::OneLight => Palette {
            is_dark: false,
            background: 0xF4F5F7,
            sidebar_bg: 0xECEEF2,
            card_bg: 0xFFFFFF,
            card_alt: 0xE8EAEE,
            active_bg: 0xDDE6F6,
            active_fg: 0x1E4E9C,
            border: 0xD1D5DB,
            border_soft: 0xE5E7EB,
            text: 0x383A42,
            text_muted: 0x4F525E,
            accent: 0x3563C6,
            download: 0x016996,
            upload: 0x2E6F36,
            success: 0x408240,
            warning: 0x9B6A01,
            danger: 0xC74B40,
            tag_ok: TagColors {
                bg: 0xE8F0E8,
                fg: 0x3A763A,
            },
            tag_warn: TagColors {
                bg: 0xF3EDE1,
                fg: 0x8E6101,
            },
            tag_err: TagColors {
                bg: 0xF8E9E8,
                fg: 0xB4443A,
            },
            tag_info: TagColors {
                bg: 0xE7ECF8,
                fg: 0x3563C6,
            },
            tag_neutral: TagColors {
                bg: 0xEAEAEB,
                fg: 0x383A42,
            },
        },
        AppSkin::RosePineDawn => Palette {
            is_dark: false,
            background: 0xF5EFE8,
            sidebar_bg: 0xF0E6DD,
            card_bg: 0xFFFAF3,
            card_alt: 0xF2E9E1,
            active_bg: 0xF0E2DF,
            active_fg: 0x7E3B4E,
            border: 0xB8AEA8,
            border_soft: 0xDDD4CE,
            text: 0x575279,
            text_muted: 0x5B5670,
            accent: 0x873D52,
            download: 0x1F546A,
            upload: 0x5E4A75,
            success: 0x286983,
            warning: 0x986622,
            danger: 0xA55B70,
            tag_ok: TagColors {
                bg: 0xE5E9E6,
                fg: 0x286983,
            },
            tag_warn: TagColors {
                bg: 0xF3E8DA,
                fg: 0x8B5D1F,
            },
            tag_err: TagColors {
                bg: 0xF4E7E3,
                fg: 0x965266,
            },
            tag_info: TagColors {
                bg: 0xF3E6E2,
                fg: 0x965265,
            },
            tag_neutral: TagColors {
                bg: 0xF2E9E1,
                fg: 0x575279,
            },
        },
        AppSkin::SakuraBloom => Palette {
            is_dark: false,
            background: 0xFFF2F6,
            sidebar_bg: 0xFDE8F0,
            card_bg: 0xFFFFFF,
            card_alt: 0xFCE7EF,
            active_bg: 0xF9DCE7,
            active_fg: 0x9D174D,
            border: 0xEBB8CA,
            border_soft: 0xF5D2DF,
            text: 0x3B1F2B,
            text_muted: 0x633B50,
            accent: 0xBE185D,
            download: 0xBE185D,
            upload: 0x0F766E,
            success: 0x15803D,
            warning: 0xB45309,
            danger: 0xBE123C,
            tag_ok: TagColors {
                bg: 0xE3F0E8,
                fg: 0x14793A,
            },
            tag_warn: TagColors {
                bg: 0xF6EAE1,
                fg: 0xA94E08,
            },
            tag_err: TagColors {
                bg: 0xF7E3E8,
                fg: 0xBE123C,
            },
            tag_info: TagColors {
                bg: 0xF7E3EC,
                fg: 0xBE185D,
            },
            tag_neutral: TagColors {
                bg: 0xFCE7EF,
                fg: 0x3B1F2B,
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
            ("text/sidebar_bg", p.text, p.sidebar_bg),
            ("text/card_bg", p.text, p.card_bg),
            ("text_muted/background", p.text_muted, p.background),
            ("text_muted/card_bg", p.text_muted, p.card_bg),
            ("text_muted/card_alt", p.text_muted, p.card_alt),
            ("text_muted/active_bg", p.text_muted, p.active_bg),
            ("accent/card_bg", p.accent, p.card_bg),
            ("accent/card_alt", p.accent, p.card_alt),
            ("active_fg/active_bg", p.active_fg, p.active_bg),
            ("active_fg/sidebar_bg", p.active_fg, p.sidebar_bg),
            ("download/background", p.download, p.background),
            ("download/card_bg", p.download, p.card_bg),
            ("upload/background", p.upload, p.background),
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
        let border_sep = contrast_ratio(p.border, p.card_bg);
        assert!(
            border_sep >= 1.35,
            "{name} border/card_bg too faint: {border_sep:.2}:1 (< 1.35)"
        );
        let card_sep = contrast_ratio(p.card_bg, p.background);
        assert!(
            card_sep >= 1.05,
            "{name} card_bg/background too flat: {card_sep:.2}:1 (< 1.05)"
        );
        let best_btn_fg =
            contrast_ratio(0x0A0F14, p.accent).max(contrast_ratio(0xFFFFFF, p.accent));
        assert!(
            best_btn_fg >= 4.5,
            "{name} primary button fg/accent failed WCAG AA: {best_btn_fg:.2}:1 (< 4.5)"
        );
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
