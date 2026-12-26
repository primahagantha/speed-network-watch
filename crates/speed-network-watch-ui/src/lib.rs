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
use speed_network_watch_core::custom_assets::CustomAppTheme;
use speed_network_watch_core::settings::{AppSkin, Language};

pub mod community;
pub mod components;
pub mod dashboard;
pub mod events;
pub mod markdown;
pub mod panels_v07;
pub mod state;
pub mod studio;
pub mod theme;
pub mod widget;
pub mod widget_shapes;

/// Applies a specific `AppSkin` (and optional validated `CustomAppTheme`) to `gpui-component`
/// and stores the resolved `Palette` in `ActivePalette` so every view stays cohesive.
pub fn apply_skin(
    skin: AppSkin,
    custom: Option<&CustomAppTheme>,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    let p = theme::palette_for_skin(skin, custom);
    let mode = if p.is_dark {
        ComponentThemeMode::Dark
    } else {
        ComponentThemeMode::Light
    };
    Theme::change(mode, window, cx);
    let chrome = if skin == AppSkin::Custom {
        if let Some(c) = custom {
            let mut cs = theme::ActiveChromeStyle::default();
            if !c.font_family.trim().is_empty() {
                cs.font_family = c.font_family.trim().to_owned();
            }
            if !c.numeric_font_family.trim().is_empty() {
                cs.numeric_font_family = c.numeric_font_family.trim().to_owned();
            }
            cs.font_scale_percent = c.font_scale_percent.clamp(85, 135);
            cs.card_radius = c.card_radius.min(28);
            cs
        } else {
            theme::ActiveChromeStyle::default()
        }
    } else {
        theme::ActiveChromeStyle::default()
    };
    sync_theme_tokens(p, cx);
    let scale = f32::from(chrome.font_scale_percent) / 100.0;
    {
        let theme = Theme::global_mut(cx);
        theme.font_family = chrome.font_family.clone().into();
        theme.mono_font_family = chrome.numeric_font_family.clone().into();
        theme.font_size = gpui_kit::px(16.0 * scale);
        theme.mono_font_size = gpui_kit::px(13.0 * scale);
        theme.radius = gpui_kit::px(chrome.card_radius as f32);
        theme.radius_lg = gpui_kit::px((chrome.card_radius as f32) * 1.25);
    }
    cx.set_global(chrome);
}

/// Applies the user's Dark/Light/System theme preference to `gpui-component` and syncs semantic
/// tokens so `Button::primary()`, `Button::danger()`, `Switch`, and outlines match our palette.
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

    let is_dark = Theme::global(cx).is_dark();
    let p = if is_dark {
        theme::Palette::dark()
    } else {
        theme::Palette::light()
    };
    sync_theme_tokens(p, cx);
}

fn sync_theme_tokens(p: theme::Palette, cx: &mut App) {
    use gpui_kit::{rgb, Hsla};
    cx.set_global(theme::ActivePalette(p));
    let is_dark = p.is_dark;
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
    let shift_target = if is_dark { 0xFFFFFF } else { 0x000000 };
    c.secondary_hover = Hsla::from(rgb(theme::blend_rgb(p.card_alt, shift_target, 0.08)));
    c.secondary_active = Hsla::from(rgb(theme::blend_rgb(p.card_alt, shift_target, 0.14)));

    c.button_secondary = c.secondary;
    c.button_secondary_foreground = c.secondary_foreground;
    c.button_secondary_hover = c.secondary_hover;
    c.button_secondary_active = c.secondary_active;

    let prim = Hsla::from(rgb(p.accent));
    let prim_hover = Hsla::from(rgb(theme::blend_rgb(p.accent, shift_target, 0.14)));
    let prim_active = Hsla::from(rgb(theme::blend_rgb(p.accent, 0x000000, 0.16)));
    let prim_fg = Hsla::from(rgb(
        if theme::contrast_ratio(0x0A0F14, p.accent) >= theme::contrast_ratio(0xFFFFFF, p.accent) {
            0x0A0F14
        } else {
            0xFFFFFF
        },
    ));
    c.primary = prim;
    c.primary_hover = prim_hover;
    c.primary_active = prim_active;
    c.primary_foreground = prim_fg;
    c.button_primary = prim;
    c.button_primary_hover = prim_hover;
    c.button_primary_active = prim_active;
    c.button_primary_foreground = prim_fg;

    // Info variant powers selected filter chips, tabs, and toggle options cleanly without
    // competing with the single solid `.primary()` CTA per screen/card (Von Restorff).
    let chip_bg = Hsla::from(rgb(p.active_bg));
    let chip_hover = Hsla::from(rgb(theme::blend_rgb(p.active_bg, shift_target, 0.08)));
    let chip_active = Hsla::from(rgb(theme::blend_rgb(p.active_bg, shift_target, 0.14)));
    let chip_fg = Hsla::from(rgb(p.active_fg));
    c.info = Hsla::from(rgb(p.accent));
    c.info_hover = chip_hover;
    c.info_active = chip_active;
    c.info_foreground = chip_fg;
    c.button_info = chip_bg;
    c.button_info_hover = chip_hover;
    c.button_info_active = chip_active;
    c.button_info_foreground = chip_fg;

    // Crisp accessible danger button across dark and light skins.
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

    // Switch: calm muted track when OFF, skin accent when ON, crisp thumb.
    c.switch = Hsla::from(rgb(theme::blend_rgb(p.border, p.card_alt, 0.45)));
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

/// Renders the official full-color brand icon (`assets/icon.png`), cached once per process.
pub fn brand_icon_png(size_px: f32) -> gpui_kit::Img {
    use gpui_kit::{img, px, Image, ImageFormat, ImageSource, Styled};
    use std::sync::{Arc, OnceLock};
    static ICON: OnceLock<Arc<Image>> = OnceLock::new();
    let image = ICON.get_or_init(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../../assets/icon.png").to_vec(),
        ))
    });
    img(ImageSource::Image(image.clone()))
        .size(px(size_px))
        .rounded(px(size_px * 0.22))
        .flex_shrink_0()
}

/// Official brand logo SVG element (`assets/logo.svg`), or a validated theme `logo_svg` override.
pub fn brand_logo(size_px: f32, custom_svg: &str) -> gpui_kit::Svg {
    use gpui_kit::{px, Styled};
    let el = if custom_svg.trim().is_empty() {
        gpui_kit::svg().data(include_bytes!("../../../assets/logo.svg"))
    } else {
        gpui_kit::svg().data(custom_svg.as_bytes())
    };
    el.size(px(size_px)).flex_shrink_0()
}

/// Decodes and caches a validated `data:image/png;base64,...` or `data:image/webp;base64,...` icon.
pub fn raster_icon_element(data_uri: &str, size_px: f32) -> Option<gpui_kit::Img> {
    use gpui_kit::{img, px, Image, ImageFormat, ImageSource, Styled};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};

    let key = data_uri.trim();
    if key.is_empty() {
        return None;
    }
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Image>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let image = {
        let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = guard.get(key) {
            hit.clone()
        } else {
            let (meta, bytes) = speed_network_watch_core::custom_assets::decode_icon_data_uri(key)
                .ok()
                .flatten()?;
            let fmt = if meta.mime == "image/webp" {
                ImageFormat::Webp
            } else {
                ImageFormat::Png
            };
            let arc = Arc::new(Image::from_bytes(fmt, bytes));
            if guard.len() >= 64 {
                guard.clear();
            }
            guard.insert(key.to_owned(), arc.clone());
            arc
        }
    };
    Some(
        img(ImageSource::Image(image))
            .size(px(size_px))
            .flex_shrink_0(),
    )
}

/// Applies user-level font, scale, logo, and icon-pack overrides on top of any skin (built-in or custom).
pub fn apply_chrome_overrides(
    font_family: &str,
    numeric_font_family: &str,
    font_scale_percent: u16,
    app_logo_image: &str,
    app_icon_pack_id: &str,
    cx: &mut App,
) {
    let mut chrome = theme::ActiveChromeStyle::current(cx);
    if !font_family.trim().is_empty() {
        chrome.font_family = font_family.trim().to_owned();
    }
    if !numeric_font_family.trim().is_empty() {
        chrome.numeric_font_family = numeric_font_family.trim().to_owned();
    }
    if font_scale_percent != 100 {
        chrome.font_scale_percent = font_scale_percent.clamp(80, 130);
    }
    chrome.app_logo_image = app_logo_image.trim().to_owned();
    chrome.app_icon_pack_id = app_icon_pack_id.trim().to_owned();
    let scale = f32::from(chrome.font_scale_percent) / 100.0;
    {
        let theme = Theme::global_mut(cx);
        theme.font_family = chrome.font_family.clone().into();
        theme.mono_font_family = chrome.numeric_font_family.clone().into();
        theme.font_size = gpui_kit::px(16.0 * scale);
        theme.mono_font_size = gpui_kit::px(13.0 * scale);
    }
    cx.set_global(chrome);
}

/// Renders the active app logo (user override -> custom theme image -> custom theme SVG -> official PNG).
pub fn active_brand_logo(
    size_px: f32,
    theme_svg: &str,
    theme_image: &str,
    cx: &App,
) -> gpui_kit::AnyElement {
    use gpui_kit::IntoElement;
    let chrome = theme::ActiveChromeStyle::current(cx);
    if let Some(img) = raster_icon_element(&chrome.app_logo_image, size_px) {
        return img.into_any_element();
    }
    if let Some(img) = raster_icon_element(theme_image, size_px) {
        return img.into_any_element();
    }
    if !theme_svg.trim().is_empty() {
        return brand_logo(size_px, theme_svg).into_any_element();
    }
    brand_icon_png(size_px).into_any_element()
}

/// Renders the brand logo using a custom PNG/WebP data URI if valid, else inline SVG, else built-in logo.
pub fn brand_logo_any(size_px: f32, custom_svg: &str, custom_image: &str) -> gpui_kit::AnyElement {
    use gpui_kit::IntoElement;
    if let Some(raster) = raster_icon_element(custom_image, size_px) {
        raster.into_any_element()
    } else if !custom_svg.trim().is_empty() {
        brand_logo(size_px, custom_svg).into_any_element()
    } else {
        brand_icon_png(size_px).into_any_element()
    }
}
