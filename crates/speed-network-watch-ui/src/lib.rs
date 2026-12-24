//! GPUI user interface for Speed Network Watch.
//!
//! Architecture invariants:
//! - `#![forbid(unsafe_code)]` and zero `windows` crate / Win32 calls (HWND & tray belong to `app`).
//! - Never blocks the UI thread: network tests, ICMP ping, process refresh, and disk writes are
//!   executed by workers and delivered back into `AppState` on the GPUI main thread.
//! - User-facing strings come from `speed_network_watch_core::i18n::text` or bilingual `t(lang, id, en)`.

#![forbid(unsafe_code)]

use gpui_kit::component::{Theme, ThemeMode as ComponentThemeMode};
use gpui_kit::{App, Window};
use speed_network_watch_core::settings::Language;

pub mod components;
pub mod dashboard;
pub mod events;
pub mod state;
pub mod theme;
pub mod widget;

/// Applies the user's theme preference to `gpui-component` and syncs semantic tokens
/// so `Button::primary()`, `Button::danger()`, `Switch`, and outlines match our palette.
pub fn apply_theme(
    mode: speed_network_watch_core::settings::ThemeMode,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    use gpui_kit::{rgb, Hsla};
    use speed_network_watch_core::settings::ThemeMode as AppTheme;
    match mode {
        AppTheme::Dark => Theme::change(ComponentThemeMode::Dark, window, cx),
        AppTheme::Light => Theme::change(ComponentThemeMode::Light, window, cx),
        AppTheme::System => Theme::sync_system_appearance(window, cx),
    }

    let is_dark = Theme::global(cx).is_dark();
    let p = if is_dark {
        theme::Palette::dark()
    } else {
        theme::Palette::light()
    };
    let theme = Theme::global_mut(cx);
    let c = &mut theme.colors;
    c.background = Hsla::from(rgb(p.background));
    c.foreground = Hsla::from(rgb(p.text));
    c.border = Hsla::from(rgb(p.border));
    c.input = Hsla::from(rgb(p.border));
    c.ring = Hsla::from(rgb(p.accent));
    c.muted = Hsla::from(rgb(p.card_alt));
    c.muted_foreground = Hsla::from(rgb(p.text_muted));
    c.secondary = Hsla::from(rgb(p.card_alt));
    c.secondary_foreground = Hsla::from(rgb(p.text));
    c.secondary_hover = Hsla::from(rgb(if is_dark { 0x2B333E } else { 0xDCE3EA }));
    c.secondary_active = Hsla::from(rgb(if is_dark { 0x323B47 } else { 0xCBD3DC }));

    c.button_secondary = c.secondary;
    c.button_secondary_foreground = c.secondary_foreground;
    c.button_secondary_hover = c.secondary_hover;
    c.button_secondary_active = c.secondary_active;

    // Teal primary CTA across buttons AND switch checked tracks (never stark white/black).
    let prim = Hsla::from(rgb(p.accent));
    let prim_hover = Hsla::from(rgb(if is_dark { 0x5EEAD4 } else { 0x0D9488 }));
    let prim_active = Hsla::from(rgb(if is_dark { 0x14B8A6 } else { 0x115E59 }));
    let prim_fg = Hsla::from(rgb(if is_dark { 0x06201D } else { 0xFFFFFF }));
    c.primary = prim;
    c.primary_hover = prim_hover;
    c.primary_active = prim_active;
    c.primary_foreground = prim_fg;
    c.button_primary = prim;
    c.button_primary_hover = prim_hover;
    c.button_primary_active = prim_active;
    c.button_primary_foreground = prim_fg;

    // Crisp accessible danger button (never muddy dark maroon on red).
    let dang = Hsla::from(rgb(if is_dark { 0xDC2626 } else { 0xB91C1C }));
    let dang_hover = Hsla::from(rgb(if is_dark { 0xEF4444 } else { 0xDC2626 }));
    let dang_active = Hsla::from(rgb(if is_dark { 0xB91C1C } else { 0x991B1B }));
    let dang_fg = Hsla::from(rgb(0xFFFFFF));
    c.danger = dang;
    c.danger_hover = dang_hover;
    c.danger_active = dang_active;
    c.danger_foreground = dang_fg;
    c.button_danger = dang;
    c.button_danger_hover = dang_hover;
    c.button_danger_active = dang_active;
    c.button_danger_foreground = dang_fg;

    // Switch: calm muted slate track when OFF, teal accent when ON, crisp thumb.
    c.switch = Hsla::from(rgb(if is_dark { 0x334155 } else { 0xCBD5E1 }));
    c.switch_thumb = Hsla::from(rgb(0xFFFFFF));

    // Sync resolved `tokens` (gpui-component 1.1 Button/Switch read `theme.tokens.*`).
    theme.tokens = (*c).into();
}

/// Bilingual string helper for labels not in the static `i18n::text` table.
pub fn t<'a>(lang: Language, id: &'a str, en: &'a str) -> &'a str {
    match lang {
        Language::Id => id,
        Language::En => en,
    }
}
