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

/// Applies the user's theme preference to `gpui-component` (which drives `Button`, `Switch`, etc.).
pub fn apply_theme(
    mode: speed_network_watch_core::settings::ThemeMode,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    use speed_network_watch_core::settings::ThemeMode as AppTheme;
    match mode {
        AppTheme::Dark => Theme::change(ComponentThemeMode::Dark, window, cx),
        AppTheme::Light => Theme::change(ComponentThemeMode::Light, window, cx),
        AppTheme::System => Theme::sync_system_appearance(window, cx),
    }
}

/// Bilingual string helper for labels not in the static `i18n::text` table.
pub fn t<'a>(lang: Language, id: &'a str, en: &'a str) -> &'a str {
    match lang {
        Language::Id => id,
        Language::En => en,
    }
}
