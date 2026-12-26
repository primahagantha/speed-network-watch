//! Community & Docs page: curated Market catalog (themes & shapes), maintainer approval workflow,
//! submission links, Schema v2 JSON builders, local asset manager, and full technical docs.

use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, AnyElement, App, ClickEvent, ClipboardItem, Context, FontWeight, IntoElement,
    ParentElement, Styled, Window,
};
use speed_network_watch_core::community_market::{
    build_submission_issue_url, CommunityEntryKind, GITHUB_REPO_URL,
};
use speed_network_watch_core::custom_assets::CustomAppTheme;
use speed_network_watch_core::settings::{AppSkin, Language, WidgetLayout};

use crate::components::{badge, card_shell, page_intro};
use crate::dashboard::{DashboardView, Page};
use crate::events::UiCommand;
use crate::state::{AppState, BannerKind};
use crate::theme::{hex_u32, Palette, NUMERIC_FONT};
use crate::{apply_skin, t};

const SHAPE_STARTER_JSON: &str = r#"{
  "schema_version": 2,
  "id": "cyber-capsule",
  "name": "Cyber Capsule",
  "author": "primahagantha",
  "description": "Freeform capsule with GPU and RAM bytes readouts.",
  "width": 248,
  "height": 66,
  "corner_radius": 18,
  "layout_mode": "freeform",
  "body_shape": "capsule",
  "font_family": "Segoe UI",
  "font_size_pt": 11,
  "icon_style": "customGlyph",
  "download_icon": "▼",
  "upload_icon": "▲",
  "elements": [
    { "id": "dl", "kind": "download", "x": 28, "y": 10, "width": 100, "height": 22 },
    { "id": "ul", "kind": "upload", "x": 28, "y": 34, "width": 100, "height": 22 },
    { "id": "ram", "kind": "ram_percent", "x": 128, "y": 10, "width": 110, "height": 22, "format": "bytesUsed" },
    { "id": "gpu", "kind": "gpu_percent", "x": 128, "y": 34, "width": 110, "height": 22, "format": "percent" }
  ]
}"#;

const THEME_STARTER_JSON: &str = r##"{
  "schema_version": 2,
  "id": "cyber-slate",
  "name": "Cyber Slate",
  "author": "primahagantha",
  "is_dark": true,
  "background": "#0B1220",
  "sidebar_bg": "#080D18",
  "card_bg": "#121C30",
  "card_alt": "#182640",
  "active_bg": "#1D3B4A",
  "active_fg": "#5EEAD4",
  "border": "#233550",
  "border_soft": "#19283F",
  "text": "#F1F5F9",
  "text_muted": "#A5B8CE",
  "accent": "#2DD4BF",
  "download": "#34D399",
  "upload": "#A78BFA",
  "success": "#4ADE80",
  "warning": "#FBBF24",
  "danger": "#FB7185",
  "font_family": "Inter",
  "numeric_font_family": "JetBrains Mono",
  "font_scale_percent": 105,
  "card_radius": 16,
  "icon_download": "▼",
  "icon_upload": "▲",
  "icon_cpu": "◈",
  "icon_ram": "▤",
  "icon_gpu": "◆",
  "widget_rel_x": 0.94,
  "widget_rel_y": 0.02,
  "widget_scale_percent": 100
}"##;

pub fn render_community(
    p: &Palette,
    lang: Language,
    s: &AppState,
    cx: &mut Context<DashboardView>,
) -> impl IntoElement {
    let links: &[(&str, &str, &str, &str)] = &[
        (
            "author",
            "Profil @primahagantha",
            "Author @primahagantha",
            "https://github.com/primahagantha/",
        ),
        (
            "repo",
            "Repositori GitHub",
            "GitHub Repository",
            "https://github.com/primahagantha/speed-network-watch/",
        ),
        (
            "docs",
            "Dokumentasi Teknis Web",
            "Web Technical Docs",
            "https://primahagantha.github.io/speed-network-watch/",
        ),
        (
            "custom",
            "Panduan Tema & Bentuk",
            "Theme & Shape Guide",
            "https://github.com/primahagantha/speed-network-watch/blob/master/docs/customization/custom-themes.md",
        ),
        (
            "adr",
            "Arsitektur & ADR",
            "Architecture & ADRs",
            "https://github.com/primahagantha/speed-network-watch/tree/master/docs/adr",
        ),
        (
            "contrib",
            "Panduan Kontributor",
            "Contributing Guide",
            "https://github.com/primahagantha/speed-network-watch/blob/master/CONTRIBUTING.md",
        ),
        (
            "disc",
            "Diskusi Komunitas",
            "Discussions",
            "https://github.com/primahagantha/speed-network-watch/discussions",
        ),
        (
            "pr",
            "Kirim PR Tema / Bentuk",
            "Submit Theme / Shape PR",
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
            "https://github.com/primahagantha/speed-network-watch/blob/master/LICENSE",
        ),
    ];

    // ---- Market catalog browser (includes built-in Icon Packs strip) ----
    let icon_pack_strip = div()
        .w_full()
        .min_w_0()
        .pb_3()
        .border_b_1()
        .border_color(rgb(p.border_soft))
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
            lang,
            "Paket Ikon Bawaan (5)",
            "Built-in Icon Packs (5)",
        )))
        .child(
            div().flex().flex_row().flex_wrap().gap_2().children(
                speed_network_watch_core::custom_assets::builtin_icon_packs()
                    .iter()
                    .enumerate()
                    .map(|(i, pack)| {
                        let pid = pack.id;
                        Button::new(("market-icon-pack", i))
                            .outline()
                            .compact()
                            .label(format!(
                                "{}  {} / {}",
                                pack.label, pack.download_glyph, pack.upload_glyph
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state
                                    .read(cx)
                                    .send(UiCommand::ApplyThemeIconPack(pid.to_owned()));
                            }))
                    }),
            ),
        );

    let mut authors: Vec<String> = s
        .market_entries
        .iter()
        .map(|e| e.author.trim().to_owned())
        .filter(|a| !a.is_empty())
        .collect();
    authors.sort();
    authors.dedup();
    let author_filter_strip = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
            lang,
            "Filter Author:",
            "Author Filter:",
        )))
        .child(
            Button::new("market-author-all")
                .compact()
                .label(t(lang, "Semua", "All"))
                .when(s.market_author_filter.is_none(), |b| {
                    b.info().aria_selected(true)
                })
                .when(s.market_author_filter.is_some(), |b| b.outline())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.update(cx, |s, cx| {
                        s.market_author_filter = None;
                        cx.notify();
                    });
                })),
        )
        .children(authors.into_iter().take(12).enumerate().map(|(ai, auth)| {
            let active = s.market_author_filter.as_deref() == Some(auth.as_str());
            let lbl = format!("@{auth}");
            Button::new(("market-author-chip", ai))
                .compact()
                .label(lbl)
                .when(active, |b| b.info().aria_selected(true))
                .when(!active, |b| b.outline())
                .on_click(cx.listener(move |this, _, _, cx| {
                    let a = auth.clone();
                    this.state.update(cx, |s, cx| {
                        s.market_author_filter = Some(a);
                        cx.notify();
                    });
                }))
        }));

    let entries: Vec<AnyElement> = s
        .market_entries
        .iter()
        .filter(|e| match s.market_author_filter.as_deref() {
            Some(af) => e.author.eq_ignore_ascii_case(af),
            None => true,
        })
        .take(60)
        .enumerate()
        .map(|(i, entry)| {
            let eid = entry.id.clone();
            let kind = entry.kind;
            let is_theme = kind == CommunityEntryKind::Theme;
            let (sw_bg, sw_ac) = entry
                .theme
                .as_ref()
                .and_then(|v| serde_json::from_value::<CustomAppTheme>(v.clone()).ok())
                .map(|th| {
                    (
                        hex_u32(&th.background, p.background),
                        hex_u32(&th.accent, p.accent),
                    )
                })
                .unwrap_or((p.card_alt, p.accent));
            let active = if is_theme {
                s.settings.app_skin == AppSkin::Custom
                    && s.settings.custom_theme_id.as_deref() == Some(eid.as_str())
            } else {
                s.settings.widget.layout == WidgetLayout::Custom
                    && s.settings.widget.custom_shape_id.as_deref() == Some(eid.as_str())
            };
            let payload = if is_theme {
                entry.theme.clone()
            } else {
                entry.shape.clone()
            }
            .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
            .unwrap_or_default();
            let submit_url = build_submission_issue_url(&entry.name, &payload);
            let author_url = if entry.author_url.is_empty() {
                "https://github.com/primahagantha/".to_owned()
            } else {
                entry.author_url.clone()
            };

            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_md()
                .bg(rgb(p.card_alt))
                .border_1()
                .border_color(rgb(if active { p.accent } else { p.border_soft }))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(24.))
                                .h(px(24.))
                                .rounded_sm()
                                .flex_shrink_0()
                                .bg(rgb(sw_bg))
                                .border_2()
                                .border_color(rgb(sw_ac)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .truncate()
                                                .child(entry.name.clone()),
                                        )
                                        .when(entry.featured, |d| {
                                            d.child(badge(
                                                t(lang, "Pilihan", "Featured"),
                                                p.tag_warn,
                                            ))
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(p.text_muted))
                                        .truncate()
                                        .child(format!(
                                            "@{} · {}",
                                            entry.author,
                                            if is_theme {
                                                t(lang, "Tema", "Theme")
                                            } else {
                                                t(lang, "Bentuk", "Shape")
                                            }
                                        )),
                                ),
                        )
                        .child(badge(format!("v{}", entry.min_app_version), p.tag_info)),
                )
                .when(!entry.description.is_empty(), |d| {
                    d.child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(entry.description.clone()),
                    )
                })
                .when(!entry.tags.is_empty(), |d| {
                    d.child(
                        div().flex().flex_row().flex_wrap().gap_1().children(
                            entry
                                .tags
                                .iter()
                                .take(6)
                                .map(|tag| badge(tag.clone(), p.tag_ok)),
                        ),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new(("market-apply", i))
                                .compact()
                                .when(active, |b| b.info().aria_selected(true))
                                .when(!active, |b| b.outline())
                                .label(if active {
                                    t(lang, "Terpasang", "Installed")
                                } else {
                                    t(lang, "Pasang", "Install")
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let st = this.state.clone();
                                    let id = eid.clone();
                                    st.update(cx, |s, _| {
                                        if is_theme {
                                            s.send(UiCommand::ApplyMarketTheme(id.clone()));
                                        } else {
                                            s.send(UiCommand::ApplyMarketShape(id.clone()));
                                        }
                                    });
                                })),
                        )
                        .child(
                            Button::new(("market-copy", i))
                                .outline()
                                .compact()
                                .label(t(lang, "Salin JSON", "Copy JSON"))
                                .on_click(
                                    move |_ev: &ClickEvent, _w: &mut Window, cx: &mut App| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            payload.clone(),
                                        ));
                                    },
                                ),
                        )
                        .child(
                            Button::new(("market-author", i))
                                .outline()
                                .compact()
                                .label(t(lang, "Penulis", "Author"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state
                                        .read(cx)
                                        .send(UiCommand::OpenCommunityUrl(author_url.clone()));
                                })),
                        )
                        .child(
                            Button::new(("market-submit-similar", i))
                                .outline()
                                .compact()
                                .label(t(lang, "Kirim Varian", "Submit Variant"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state
                                        .read(cx)
                                        .send(UiCommand::OpenCommunityUrl(submit_url.clone()));
                                })),
                        ),
                )
                .into_any_element()
        })
        .collect();

    let market_card = card_shell(p)
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_3()
        .child(icon_pack_strip)
        .child(author_filter_strip)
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
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                            lang,
                            "Market Tema & Bentuk Komunitas",
                            "Community Theme & Shape Market",
                        )))
                        .child(div().text_xs().text_color(rgb(p.text_muted)).child(format!(
                            "{} · {}",
                            t(
                                lang,
                                "Kurasi @primahagantha, tervalidasi WCAG AA & SVG aman",
                                "Curated by @primahagantha, WCAG AA & safe-SVG validated"
                            ),
                            s.market_entries.len()
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("market-sync")
                                .outline()
                                .compact()
                                .disabled(s.market_syncing)
                                .label(if s.market_syncing {
                                    t(lang, "Menyinkron...", "Syncing...")
                                } else {
                                    t(lang, "Sinkron Katalog", "Sync Catalog")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.update(cx, |s, _| {
                                        s.market_syncing = true;
                                        s.send(UiCommand::RefreshMarketCatalog);
                                    });
                                })),
                        )
                        .child(
                            Button::new("market-open-studio")
                                .primary()
                                .compact()
                                .label(t(lang, "Buka Studio Editor", "Open Shape & Theme Studio"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.on_nav_clicked(Page::Studio, cx);
                                })),
                        ),
                ),
        )
        .when_some(s.market_status.clone(), |d, status| {
            d.child(div().text_xs().text_color(rgb(p.text_muted)).child(status))
        })
        .child(div().grid().grid_cols(2).gap_3().children(entries));

    let approval_card = card_shell(p)
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
            lang,
            "Alur Persetujuan Tema Komunitas",
            "Community Theme Approval Flow",
        )))
        .child(bullet_line(
            p,
            t(
                lang,
                "1. Rancang di Studio atau builder web, lalu salin JSON Schema v2.",
                "1. Design in the Studio or web builder, then copy the Schema v2 JSON.",
            ),
        ))
        .child(bullet_line(
            p,
            t(
                lang,
                "2. Kirim via tombol 'Kirim Tema / Bentuk' (GitHub Issue terisi otomatis) atau Pull Request.",
                "2. Submit with the 'Submit Theme / Shape' button (prefilled GitHub Issue) or a Pull Request.",
            ),
        ))
        .child(bullet_line(
            p,
            t(
                lang,
                "3. @primahagantha meninjau kontras WCAG AA (≥4.5:1), keamanan SVG, batas ukuran, dan kompatibilitas versi.",
                "3. @primahagantha reviews WCAG AA contrast (≥4.5:1), SVG safety, size caps, and version compatibility.",
            ),
        ))
        .child(bullet_line(
            p,
            t(
                lang,
                "4. Setelah disetujui & digabung ke community/catalog.json, tekan 'Sinkron Katalog' untuk memasang langsung.",
                "4. Once approved and merged into community/catalog.json, click 'Sync Catalog' to install right from the app.",
            ),
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("submit-theme-json")
                        .outline()
                        .compact()
                        .label(t(lang, "Kirim Tema Contoh", "Submit Starter Theme"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let url =
                                build_submission_issue_url("My Cyber Slate Theme", THEME_STARTER_JSON);
                            this.state.read(cx).send(UiCommand::OpenCommunityUrl(url));
                        })),
                )
                .child(
                    Button::new("submit-shape-json")
                        .outline()
                        .compact()
                        .label(t(lang, "Kirim Bentuk Contoh", "Submit Starter Shape"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let url =
                                build_submission_issue_url("My Cyber Capsule Shape", SHAPE_STARTER_JSON);
                            this.state.read(cx).send(UiCommand::OpenCommunityUrl(url));
                        })),
                ),
        );

    // ---- Local custom asset manager ----
    let shape_rows: Vec<AnyElement> = s
        .custom_shapes
        .iter()
        .enumerate()
        .map(|(i, sh)| {
            let sid = sh.id.clone();
            let sid_del = sid.clone();
            let body_shape = format!("{:?}", sh.body_shape);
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
                        .flex()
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
                                    "{} · {}×{} px · {} · {} el",
                                    sh.id,
                                    sh.width,
                                    sh.height,
                                    body_shape.clone(),
                                    sh.elements.len()
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .child(
                            Button::new(("comm-use-shape", i))
                                .compact()
                                .label(if active {
                                    t(lang, "Aktif", "Active")
                                } else {
                                    t(lang, "Pakai", "Apply")
                                })
                                .when(active, |b| b.info().aria_selected(true))
                                .when(!active, |b| b.outline())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let s = this.state.clone();
                                    s.update(cx, |st, cx| {
                                        st.update_settings(cx, |cfg| {
                                            cfg.widget.layout = WidgetLayout::Custom;
                                            cfg.widget.custom_shape_id = Some(sid.clone());
                                        });
                                        st.editor_shape_id = Some(sid.clone());
                                        st.send(UiCommand::SelectCustomShape(sid.clone()));
                                    });
                                })),
                        )
                        .child(
                            Button::new(("comm-del-shape", i))
                                .outline()
                                .compact()
                                .label(t(lang, "Hapus", "Delete"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state
                                        .read(cx)
                                        .send(UiCommand::DeleteCustomShape(sid_del.clone()));
                                })),
                        ),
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
            let tid_del = tid.clone();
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
                                .flex()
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
                    div()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .child(
                            Button::new(("comm-use-theme", i))
                                .compact()
                                .label(if active {
                                    t(lang, "Aktif", "Active")
                                } else {
                                    t(lang, "Pakai", "Apply")
                                })
                                .when(active, |b| b.info().aria_selected(true))
                                .when(!active, |b| b.outline())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let id = tid.clone();
                                    let custom = th_clone.clone();
                                    let st = this.state.clone();
                                    st.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| {
                                            cfg.app_skin = AppSkin::Custom;
                                            cfg.custom_theme_id = Some(id.clone());
                                        });
                                        s.editor_theme_id = Some(id.clone());
                                        s.send(UiCommand::SelectCustomTheme(id));
                                    });
                                    apply_skin(AppSkin::Custom, Some(&custom), Some(window), cx);
                                })),
                        )
                        .child(
                            Button::new(("comm-del-theme", i))
                                .outline()
                                .compact()
                                .label(t(lang, "Hapus", "Delete"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state
                                        .read(cx)
                                        .send(UiCommand::DeleteCustomTheme(tid_del.clone()));
                                })),
                        ),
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
                .flex()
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
                        "Belum ada bentuk kustom. Buat di Studio atau salin contoh di bawah ke folder Shapes.",
                        "No custom shapes yet. Create one in Studio or copy the starter below into the Shapes folder.",
                    )))
                })
                .children(shape_rows),
        )
        .child(
            card_shell(p)
                .flex_1()
                .min_w(px(260.))
                .flex()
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
                        "Belum ada tema kustom. Kloning skin aktif di Studio atau salin contoh di bawah.",
                        "No custom themes yet. Clone the active skin in Studio or copy the starter below.",
                    )))
                })
                .children(theme_rows),
        );

    let errors_card = (!s.custom_asset_errors.is_empty()).then(|| {
        card_shell(p)
            .w_full()
            .min_w_0()
            .border_color(rgb(p.danger))
            .flex()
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
                s.set_banner(
                    BannerKind::Info,
                    t(
                        s.settings.language,
                        "Contoh JSON bentuk Schema v2 disalin ke clipboard.",
                        "Schema v2 shape JSON starter copied to clipboard.",
                    )
                    .to_owned(),
                );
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
                s.set_banner(
                    BannerKind::Info,
                    t(
                        s.settings.language,
                        "Contoh JSON tema Schema v2 disalin ke clipboard.",
                        "Schema v2 theme JSON starter copied to clipboard.",
                    )
                    .to_owned(),
                );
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
                .flex()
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
                            "Panduan Bentuk Schema v2 (shapes/*.json)",
                            "Shape Schema v2 Guide (shapes/*.json)",
                        )))
                        .child(copy_shape_btn),
                )
                .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                    lang,
                    "Elemen bebas (x, y, width, height, font, format RAM/VRAM byte), 10 siluet tubuh, ikon kustom SVG, dan warna gradasi.",
                    "Freeform elements (x, y, width, height, font, RAM/VRAM byte formats), 10 body silhouettes, custom SVG icons, and gradients.",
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
                .flex()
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
                            "Panduan Tema Schema v2 (themes/*.json)",
                            "Theme Schema v2 Guide (themes/*.json)",
                        )))
                        .child(copy_theme_btn),
                )
                .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                    lang,
                    "Font antarmuka & angka, skala font, radius kartu, ikon DL/UL/CPU/RAM/GPU, logo SVG, dan posisi widget relatif.",
                    "UI & numeric fonts, font scale, card radius, DL/UL/CPU/RAM/GPU icons, logo SVG, and relative widget placement.",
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
        .flex()
        .flex_col()
        .gap_3()
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
            lang,
            "Repositori, Dokumentasi Teknis & Kontribusi",
            "Repository, Technical Docs & Contributions",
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
                "Dibangun & dirawat oleh @primahagantha. Tautan hanya dibuka saat Anda menekan tombol; aplikasi tidak mengirim telemetri atau mengunduh tema diam-diam.",
                "Built & maintained by @primahagantha. Links only open when clicked; this app never sends telemetry or silently downloads remote themes.",
            )),
        );

    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_4()
        .child(page_intro(
            p,
            t(
                lang,
                "Jelajahi Market tema & bentuk komunitas, kirim karya Anda untuk ditinjau @primahagantha, dan baca dokumentasi teknis lengkap.",
                "Browse the community theme & shape Market, submit your work for review by @primahagantha, and read the full technical docs.",
            ),
        ))
        .child(market_card)
        .child(approval_card)
        .children(errors_card)
        .child(loaded_card)
        .child(templates_grid)
        .child(links_card)
        .child(
            div().text_xs().text_color(rgb(p.text_muted)).child(format!(
                "{} · {} · {}",
                GITHUB_REPO_URL, "MIT OR Apache-2.0", "© primahagantha"
            )),
        )
}

fn bullet_line(p: &Palette, text: &str) -> impl IntoElement {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_row()
        .items_start()
        .gap_2()
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .text_color(rgb(p.accent))
                .child("•"),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(rgb(p.text))
                .child(text.to_owned()),
        )
}
