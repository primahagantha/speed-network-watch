//! Community & Docs page: starter JSON templates, custom asset manager, validation errors,
//! and curated GitHub links for sharing custom widget shapes and app themes.

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, AnyElement, App, ClickEvent, ClipboardItem, Context, FontWeight, IntoElement,
    ParentElement, Styled, Window,
};
use speed_network_watch_core::settings::{AppSkin, Language, WidgetLayout};

use crate::components::{badge, card_shell, page_intro};
use crate::dashboard::DashboardView;
use crate::events::UiCommand;
use crate::state::{AppState, BannerKind};
use crate::theme::{hex_u32, Palette, NUMERIC_FONT};
use crate::{apply_skin, t};

const SHAPE_STARTER_JSON: &str = r#"{
  "schema_version": 1,
  "id": "compact-ribbon",
  "name": "Compact Ribbon",
  "author": "your-handle",
  "description": "Slim horizontal pill bar showing live download and upload rates.",
  "width": 210,
  "height": 30,
  "corner_radius": 15,
  "show_sparkline": false,
  "show_units": true,
  "show_cpu_ram": false,
  "orientation": "horizontal",
  "padding_x": 10,
  "padding_y": 4,
  "border_width": 1,
  "bg_opacity_percent": 92,
  "slots": ["status_dot", "download", "upload"]
}"#;

const THEME_STARTER_JSON: &str = r##"{
  "schema_version": 1,
  "id": "cyber-slate",
  "name": "Cyber Slate",
  "author": "your-handle",
  "is_dark": true,
  "background": "#0E1117",
  "sidebar_bg": "#131720",
  "card_bg": "#181D27",
  "card_alt": "#222936",
  "active_bg": "#102A3A",
  "active_fg": "#7DD3FC",
  "border": "#2D3648",
  "border_soft": "#232B3A",
  "text": "#EEF2F7",
  "text_muted": "#9AA6B8",
  "accent": "#38BDF8",
  "download": "#38BDF8",
  "upload": "#FBBF24",
  "success": "#34D399",
  "warning": "#FCD34D",
  "danger": "#F87171"
}"##;

pub fn render_community(
    p: &Palette,
    lang: Language,
    s: &AppState,
    cx: &mut Context<DashboardView>,
) -> impl IntoElement {
    let links: &[(&str, &str, &str, &str)] = &[
        (
            "repo",
            "Repositori GitHub",
            "GitHub Repository",
            "https://github.com/primahagantha/speed-network-watch",
        ),
        (
            "docs",
            "Situs & Dokumentasi",
            "Website & Docs",
            "https://primahagantha.github.io/speed-network-watch/",
        ),
        (
            "disc",
            "Diskusi Komunitas",
            "Discussions",
            "https://github.com/primahagantha/speed-network-watch/discussions",
        ),
        (
            "pr",
            "Kirim Bentuk / Tema (PR)",
            "Submit Shape / Theme PR",
            "https://github.com/primahagantha/speed-network-watch/pulls",
        ),
        (
            "bug",
            "Laporkan Bug",
            "Report Bug",
            "https://github.com/primahagantha/speed-network-watch/issues/new",
        ),
        (
            "lic",
            "Lisensi (MIT / Apache-2.0)",
            "License (MIT / Apache-2.0)",
            "https://github.com/primahagantha/speed-network-watch/blob/main/LICENSE",
        ),
    ];

    let quick_actions = card_shell(p)
        .w_full()
        .min_w_0()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .justify_between()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_col()
                        .gap_1()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                            lang,
                            "Folder Bentuk & Tema Kustom Lokal",
                            "Local Custom Shapes & Themes Folders",
                        )))
                        .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                            lang,
                            "Taruh file JSON valid di folder shapes atau themes, lalu klik Muat Ulang.",
                            "Drop valid JSON files into the shapes or themes folder, then click Reload Custom.",
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            badge(
                                format!(
                                    "{} {}",
                                    s.custom_shapes.len(),
                                    t(lang, "bentuk", "shapes")
                                ),
                                p.tag_info,
                            ),
                        )
                        .child(
                            badge(
                                format!(
                                    "{} {}",
                                    s.custom_themes.len(),
                                    t(lang, "tema", "themes")
                                ),
                                p.tag_ok,
                            ),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("comm-open-shapes")
                        .outline()
                        .compact()
                        .label(t(lang, "Buka Folder Shapes", "Open Shapes Folder"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.read(cx).send(UiCommand::OpenShapesFolder);
                        })),
                )
                .child(
                    Button::new("comm-open-themes")
                        .outline()
                        .compact()
                        .label(t(lang, "Buka Folder Themes", "Open Themes Folder"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.read(cx).send(UiCommand::OpenThemesFolder);
                        })),
                )
                .child(
                    Button::new("comm-reload-assets")
                        .primary()
                        .compact()
                        .label(t(lang, "Muat Ulang Kustom", "Reload Custom"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.read(cx).send(UiCommand::ReloadCustomAssets);
                        })),
                ),
        );

    let shape_rows: Vec<AnyElement> = s
        .custom_shapes
        .iter()
        .enumerate()
        .map(|(i, sh)| {
            let sid = sh.id.clone();
            let active = s.settings.widget.layout == WidgetLayout::Custom
                && s.settings.widget.custom_shape_id.as_deref() == Some(sid.as_str());
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .gap_2()
                .py(px(6.))
                .border_b_1()
                .border_color(rgb(p.border_soft))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .truncate()
                                .child(sh.name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(p.text_muted))
                                .font_family(NUMERIC_FONT)
                                .truncate()
                                .child(format!(
                                    "{} · {}×{} px · r{}",
                                    sh.id, sh.width, sh.height, sh.corner_radius
                                )),
                        ),
                )
                .child(
                    Button::new(("comm-use-shape", i))
                        .outline()
                        .compact()
                        .label(if active {
                            t(lang, "Aktif", "Active")
                        } else {
                            t(lang, "Pakai", "Apply")
                        })
                        .when(active, |b| b.primary())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let id = sid.clone();
                            let st = this.state.clone();
                            st.update(cx, |s, cx| {
                                s.update_settings(cx, |cfg| {
                                    cfg.widget.layout = WidgetLayout::Custom;
                                    cfg.widget.custom_shape_id = Some(id.clone());
                                });
                                s.send(UiCommand::SelectCustomShape(id));
                            });
                        })),
                )
                .into_any_element()
        })
        .collect();

    let theme_rows: Vec<AnyElement> = s
        .custom_themes
        .iter()
        .enumerate()
        .map(|(i, th)| {
            let tid = th.id.clone();
            let th_clone = th.clone();
            let active = s.settings.app_skin == AppSkin::Custom
                && s.settings.custom_theme_id.as_deref() == Some(tid.as_str());
            let bg_sw = hex_u32(&th.background, p.background);
            let ac_sw = hex_u32(&th.accent, p.accent);
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .gap_2()
                .py(px(6.))
                .border_b_1()
                .border_color(rgb(p.border_soft))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .w(px(18.))
                                .h(px(18.))
                                .rounded_sm()
                                .flex_shrink_0()
                                .bg(rgb(bg_sw))
                                .border_2()
                                .border_color(rgb(ac_sw)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex_col()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .truncate()
                                        .child(th.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(p.text_muted))
                                        .truncate()
                                        .child(if th.author.is_empty() {
                                            th.id.clone()
                                        } else {
                                            format!("{} · @{}", th.id, th.author)
                                        }),
                                ),
                        ),
                )
                .child(
                    Button::new(("comm-use-theme", i))
                        .outline()
                        .compact()
                        .label(if active {
                            t(lang, "Aktif", "Active")
                        } else {
                            t(lang, "Pakai", "Apply")
                        })
                        .when(active, |b| b.primary())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let id = tid.clone();
                            let custom = th_clone.clone();
                            let st = this.state.clone();
                            st.update(cx, |s, cx| {
                                s.update_settings(cx, |cfg| {
                                    cfg.app_skin = AppSkin::Custom;
                                    cfg.custom_theme_id = Some(id.clone());
                                });
                                s.send(UiCommand::SelectCustomTheme(id));
                            });
                            apply_skin(AppSkin::Custom, Some(&custom), Some(window), cx);
                        })),
                )
                .into_any_element()
        })
        .collect();

    let loaded_card = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_4()
        .child(
            card_shell(p)
                .flex_1()
                .min_w(px(260.))
                .flex_col()
                .gap_2()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                    lang,
                    "Bentuk Kustom Terpasang",
                    "Installed Custom Shapes",
                )))
                .when(shape_rows.is_empty(), |d| {
                    d.child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                        lang,
                        "Belum ada file JSON bentuk kustom. Salin contoh di bawah ke folder Shapes.",
                        "No custom shape JSON files yet. Copy the starter template below into the Shapes folder.",
                    )))
                })
                .children(shape_rows),
        )
        .child(
            card_shell(p)
                .flex_1()
                .min_w(px(260.))
                .flex_col()
                .gap_2()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                    lang,
                    "Tema Kustom Terpasang",
                    "Installed Custom Themes",
                )))
                .when(theme_rows.is_empty(), |d| {
                    d.child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                        lang,
                        "Belum ada file JSON tema kustom. Salin contoh di bawah ke folder Themes.",
                        "No custom theme JSON files yet. Copy the starter template below into the Themes folder.",
                    )))
                })
                .children(theme_rows),
        );

    let errors_card = (!s.custom_asset_errors.is_empty()).then(|| {
        card_shell(p)
            .w_full()
            .min_w_0()
            .border_color(rgb(p.danger))
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.danger))
                    .child(t(
                        lang,
                        "Kendala Validasi File Kustom",
                        "Custom File Validation Errors",
                    )),
            )
            .children(s.custom_asset_errors.iter().map(|err| {
                div()
                    .font_family(NUMERIC_FONT)
                    .text_xs()
                    .text_color(rgb(p.tag_err.fg))
                    .bg(rgb(p.tag_err.bg))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .child(err.clone())
            }))
    });

    let copy_shape_btn = Button::new("copy-shape-json")
        .outline()
        .compact()
        .label(t(lang, "Salin JSON", "Copy JSON"))
        .on_click(cx.listener(|this, _ev: &ClickEvent, _w, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(SHAPE_STARTER_JSON.to_owned()));
            this.state.update(cx, |s, cx| {
                let msg = t(
                    s.settings.language,
                    "Contoh JSON bentuk kustom disalin ke clipboard.",
                    "Custom shape JSON starter copied to clipboard.",
                )
                .to_owned();
                s.set_banner(BannerKind::Info, msg);
                cx.notify();
            });
        }));

    let copy_theme_btn = Button::new("copy-theme-json")
        .outline()
        .compact()
        .label(t(lang, "Salin JSON", "Copy JSON"))
        .on_click(cx.listener(|this, _ev: &ClickEvent, _w, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(THEME_STARTER_JSON.to_owned()));
            this.state.update(cx, |s, cx| {
                let msg = t(
                    s.settings.language,
                    "Contoh JSON tema kustom disalin ke clipboard.",
                    "Custom theme JSON starter copied to clipboard.",
                )
                .to_owned();
                s.set_banner(BannerKind::Info, msg);
                cx.notify();
            });
        }));

    let templates_grid = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_4()
        .child(
            card_shell(p)
                .flex_1()
                .min_w(px(300.))
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                            lang,
                            "Panduan Bentuk Kustom (shapes/*.json)",
                            "Custom Shape Guide (shapes/*.json)",
                        )))
                        .child(copy_shape_btn),
                )
                .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                    lang,
                    "Slot yang didukung: download, upload, combined, sparkline, dual_sparkline, cpu, ram, cpu_ram, ping, adapter, status_dot, label. Ukuran dibatasi 80-600 x 22-320 px.",
                    "Supported slots: download, upload, combined, sparkline, dual_sparkline, cpu, ram, cpu_ram, ping, adapter, status_dot, label. Size clamps to 80-600 x 22-320 px.",
                )))
                .child(
                    div()
                        .p_3()
                        .rounded_sm()
                        .bg(rgb(p.background))
                        .border_1()
                        .border_color(rgb(p.border_soft))
                        .font_family(NUMERIC_FONT)
                        .text_xs()
                        .text_color(rgb(p.text))
                        .child(SHAPE_STARTER_JSON),
                ),
        )
        .child(
            card_shell(p)
                .flex_1()
                .min_w(px(300.))
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                            lang,
                            "Panduan Tema Kustom (themes/*.json)",
                            "Custom Theme Guide (themes/*.json)",
                        )))
                        .child(copy_theme_btn),
                )
                .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                    lang,
                    "Gunakan kode warna #RRGGBB atau #RGB. Pastikan kontras teks terhadap latar minimal 4.5:1 (WCAG AA) agar tetap mudah dibaca.",
                    "Use #RRGGBB or #RGB hex colors. Keep text contrast against backgrounds at 4.5:1 or higher (WCAG AA) for crisp legibility.",
                )))
                .child(
                    div()
                        .p_3()
                        .rounded_sm()
                        .bg(rgb(p.background))
                        .border_1()
                        .border_color(rgb(p.border_soft))
                        .font_family(NUMERIC_FONT)
                        .text_xs()
                        .text_color(rgb(p.text))
                        .child(THEME_STARTER_JSON),
                ),
        );

    let links_card = card_shell(p)
        .w_full()
        .min_w_0()
        .flex_col()
        .gap_3()
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
            lang,
            "Tautan Komunitas & Kontribusi",
            "Community & Contribution Links",
        )))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .children(links.iter().enumerate().map(|(i, (_id, id_lbl, en_lbl, url))| {
                    let target_url = (*url).to_owned();
                    Button::new(("comm-link", i))
                        .outline()
                        .compact()
                        .label(t(lang, id_lbl, en_lbl))
                        .on_click(cx.listener(move |this, _ev: &ClickEvent, _w: &mut Window, cx: &mut Context<DashboardView>| {
                            this.state
                                .read(cx)
                                .send(UiCommand::OpenCommunityUrl(target_url.clone()));
                        }))
                })),
        )
        .child(
            div().text_xs().text_color(rgb(p.text_muted)).child(t(
                lang,
                "Tautan hanya dibuka di browser saat Anda menekan tombol. Aplikasi ini tidak mengirim telemetri atau mengunduh tema diam-diam.",
                "Links only open in your browser when clicked. This app never sends telemetry or silently downloads remote themes.",
            )),
        );

    let _ = |_: &mut App| {};

    div()
        .w_full()
        .min_w_0()
        .flex_col()
        .gap_4()
        .child(page_intro(
            p,
            t(
                lang,
                "Buat dan bagikan bentuk widget serta tema warna kustom dengan file JSON sederhana.",
                "Create and share custom widget shapes and color themes using simple local JSON files.",
            ),
        ))
        .child(quick_actions)
        .children(errors_card)
        .child(loaded_card)
        .child(templates_grid)
        .child(links_card)
}
