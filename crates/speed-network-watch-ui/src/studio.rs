//! Shape & Theme Studio: literal freeform widget editor (positions, silhouettes, typography,
//! custom icons, GPU/RAM/CPU metric formats) and full custom theme editor (fonts, icons,
//! widget placement, colors, WCAG AA feedback).

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{div, px, rgb, AnyElement, Context, FontWeight, IntoElement, ParentElement, Styled};

use speed_network_watch_core::custom_assets::{
    CustomAppTheme, CustomWidgetShape, ElementAlign, ShapeElement, ShapeLayoutMode,
    ShapeOrientation, WidgetBodyShape, WidgetIconStyle,
};
use speed_network_watch_core::hardware::MetricFormat;
use speed_network_watch_core::settings::{AppSkin, Language, WidgetLayout};

use crate::components::{badge, card_shell, page_intro};
use crate::dashboard::DashboardView;
use crate::events::{IconTarget, UiCommand};
use crate::state::{AppState, BannerKind};
use crate::theme::{hex_u32, skin_label, Palette, NUMERIC_FONT};
use crate::{apply_skin, t};

const FONT_CHOICES: [&str; 8] = [
    "Segoe UI",
    "Inter",
    "Consolas",
    "JetBrains Mono",
    "Cascadia Code",
    "Arial",
    "Georgia",
    "Trebuchet MS",
];

const ELEMENT_KINDS: [(&str, &str, &str); 32] = [
    ("download", "Unduh", "Download"),
    ("upload", "Unggah", "Upload"),
    ("combined", "Gabungan", "Combined"),
    ("speed_peak", "Puncak", "Peak Speed"),
    ("cpu_percent", "CPU %", "CPU %"),
    ("ram_percent", "RAM", "RAM (format)"),
    ("ram_used", "RAM Terpakai", "RAM Used"),
    ("ram_total", "RAM Total", "RAM Total"),
    ("ram_used_total", "RAM Terpakai/Total", "RAM Used / Total"),
    ("gpu_percent", "GPU", "GPU (format)"),
    ("gpu_name", "Nama GPU", "GPU Name"),
    ("gpu_vram", "VRAM", "VRAM (format)"),
    ("gpu_vram_used", "VRAM Terpakai", "VRAM Used"),
    ("disk_used", "Disk Terpakai", "Disk Used"),
    ("disk_free", "Disk Bebas", "Disk Free"),
    ("disk_percent", "Disk %", "Disk %"),
    ("battery_percent", "Baterai", "Battery"),
    ("swap_used", "Swap", "Swap Used"),
    ("uptime", "Waktu Aktif", "Uptime"),
    ("ping", "Ping", "Ping"),
    ("adapter", "Adapter", "Adapter"),
    ("status_dot", "Titik Status", "Status Dot"),
    ("icon_download", "Ikon Unduh", "Download Icon"),
    ("icon_upload", "Ikon Unggah", "Upload Icon"),
    ("custom_icon", "Ikon Kustom", "Custom Icon"),
    ("logo", "Logo Aplikasi", "App Logo"),
    ("label", "Teks Statis", "Static Label"),
    ("separator", "Garis Pemisah", "Separator"),
    ("sparkline", "Sparkline", "Sparkline"),
    ("meter_ram", "Bar RAM", "RAM Meter"),
    ("meter_cpu", "Bar CPU", "CPU Meter"),
    ("meter_gpu", "Bar GPU", "GPU Meter"),
];

const COLOR_FIELDS_SHAPE: [(&str, &str, &str); 3] = [
    ("accent_color", "Aksen", "Accent"),
    ("border_color", "Bingkai", "Border"),
    ("gradient_end", "Gradasi Akhir", "Gradient End"),
];

const COLOR_FIELDS_THEME: [(&str, &str, &str); 10] = [
    ("background", "Latar", "Background"),
    ("sidebar_bg", "Sidebar", "Sidebar"),
    ("card_bg", "Kartu", "Card"),
    ("card_alt", "Kartu Alt", "Card Alt"),
    ("accent", "Aksen", "Accent"),
    ("download", "Unduh", "Download"),
    ("upload", "Unggah", "Upload"),
    ("text", "Teks", "Text"),
    ("success", "Sukses", "Success"),
    ("danger", "Bahaya", "Danger"),
];

const SWATCHES: [&str; 16] = [
    "#0B1220", "#111827", "#181D27", "#242933", "#0F172A", "#102A3A", "#1C1917", "#0D1B17",
    "#2DD4BF", "#38BDF8", "#FBBF24", "#34D399", "#FB7185", "#A78BFA", "#EEF2F7", "#FFFFFF",
];

fn body_shape_label(s: WidgetBodyShape) -> &'static str {
    match s {
        WidgetBodyShape::RoundedRect => "Rounded Rect",
        WidgetBodyShape::Capsule => "Capsule",
        WidgetBodyShape::Circle => "Circle",
        WidgetBodyShape::Ellipse => "Ellipse",
        WidgetBodyShape::Chamfer => "Chamfer",
        WidgetBodyShape::Hexagon => "Hexagon",
        WidgetBodyShape::Octagon => "Octagon",
        WidgetBodyShape::Parallelogram => "Parallelogram",
        WidgetBodyShape::Ticket => "Ticket",
        WidgetBodyShape::Arch => "Arch",
    }
}

fn format_label(f: MetricFormat) -> &'static str {
    match f {
        MetricFormat::Auto => "Auto",
        MetricFormat::Percent => "Percent (%)",
        MetricFormat::BytesUsed => "Bytes Used",
        MetricFormat::UsedTotal => "Used / Total",
        MetricFormat::PercentAndUsed => "% + Bytes",
        MetricFormat::Speed => "Speed",
        MetricFormat::Raw => "Raw",
    }
}

fn icon_style_label(s: WidgetIconStyle) -> &'static str {
    match s {
        WidgetIconStyle::Arrows => "Arrows",
        WidgetIconStyle::Chevrons => "Chevrons",
        WidgetIconStyle::Triangles => "Triangles",
        WidgetIconStyle::Minimal => "Minimal",
        WidgetIconStyle::CustomGlyph => "Custom Glyph",
        WidgetIconStyle::None => "None",
    }
}

fn starter_shape() -> CustomWidgetShape {
    let mut shape = CustomWidgetShape {
        schema_version: 2,
        id: "studio-capsule-v2".to_owned(),
        name: "Studio Capsule v2".to_owned(),
        author: "primahagantha".to_owned(),
        description: "Freeform Schema v2 widget with GPU/RAM readouts and capsule silhouette."
            .to_owned(),
        width: 248,
        height: 66,
        corner_radius: 18,
        layout_mode: ShapeLayoutMode::Freeform,
        body_shape: WidgetBodyShape::Capsule,
        accent_color: "#2DD4BF".to_owned(),
        font_family: "Segoe UI".to_owned(),
        font_size_pt: 11.0,
        icon_style: WidgetIconStyle::CustomGlyph,
        download_icon: "▼".to_owned(),
        upload_icon: "▲".to_owned(),
        elements: vec![
            ShapeElement::of("status_dot", 12.0, 27.0, 10.0, 10.0),
            ShapeElement::of("download", 28.0, 10.0, 100.0, 22.0),
            ShapeElement::of("upload", 28.0, 34.0, 100.0, 22.0),
            ShapeElement::of("ram_percent", 128.0, 10.0, 110.0, 22.0),
            ShapeElement::of("gpu_percent", 128.0, 34.0, 110.0, 22.0),
        ],
        ..CustomWidgetShape::default()
    };
    if let Some(ram) = shape.elements.iter_mut().find(|e| e.kind == "ram_percent") {
        ram.format = MetricFormat::BytesUsed;
        ram.font_size = 10.0;
    }
    if let Some(gpu) = shape.elements.iter_mut().find(|e| e.kind == "gpu_percent") {
        gpu.format = MetricFormat::Percent;
        gpu.font_size = 10.0;
    }
    shape
}

fn starter_theme() -> CustomAppTheme {
    CustomAppTheme {
        schema_version: 2,
        id: "studio-nebula-v2".to_owned(),
        name: "Studio Nebula v2".to_owned(),
        author: "primahagantha".to_owned(),
        is_dark: true,
        background: "#0B1220".to_owned(),
        sidebar_bg: "#080D18".to_owned(),
        card_bg: "#121C30".to_owned(),
        card_alt: "#182640".to_owned(),
        active_bg: "#1D3B4A".to_owned(),
        active_fg: "#5EEAD4".to_owned(),
        border: "#233550".to_owned(),
        border_soft: "#19283F".to_owned(),
        text: "#F1F5F9".to_owned(),
        text_muted: "#A5B8CE".to_owned(),
        accent: "#2DD4BF".to_owned(),
        download: "#34D399".to_owned(),
        upload: "#A78BFA".to_owned(),
        success: "#4ADE80".to_owned(),
        warning: "#FBBF24".to_owned(),
        danger: "#FB7185".to_owned(),
        font_family: "Inter".to_owned(),
        numeric_font_family: "JetBrains Mono".to_owned(),
        font_scale_percent: 105,
        card_radius: 16,
        icon_download: "▼".to_owned(),
        icon_upload: "▲".to_owned(),
        icon_cpu: "◈".to_owned(),
        icon_ram: "▤".to_owned(),
        icon_gpu: "◆".to_owned(),
        widget_rel_x: Some(0.94),
        widget_rel_y: Some(0.02),
        widget_scale_percent: Some(100),
        ..CustomAppTheme::default()
    }
}

impl DashboardView {
    pub fn render_studio(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let tabs: Vec<AnyElement> = [
            (0u8, "Bentuk", "Shape"),
            (1, "Tema", "Theme"),
            (2, "JSON", "JSON"),
        ]
        .into_iter()
        .map(|(id, id_lbl, en_lbl)| {
            Button::new(("studio-tab", id as usize))
                .compact()
                .label(t(lang, id_lbl, en_lbl))
                .when(self.studio_tab == id, |b| b.info().aria_selected(true))
                .when(self.studio_tab != id, |b| b.outline())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.studio_tab = id;
                    cx.notify();
                }))
                .into_any_element()
        })
        .collect();

        let tab_bar = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .items_center()
            .children(tabs);

        let body = match self.studio_tab {
            0 => self.render_shape_studio(p, lang, s, cx).into_any_element(),
            1 => self.render_theme_studio(p, lang, s, cx).into_any_element(),
            _ => self.render_json_studio(p, lang, s, cx).into_any_element(),
        };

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
                    "Rancang bentuk widget secara bebas: posisi tiap elemen, siluet tubuh, font, ikon, dan format angka (RAM/VRAM dalam byte, bukan persentase). Semua langsung dari tema & bentuk.",
                    "Design widget shapes with literal control: per-element positions, body silhouettes, fonts, icons, and metric formats (RAM/VRAM in bytes instead of percent). Everything driven by theme & shape.",
                ),
            ))
            .child(tab_bar)
            .child(body)
    }

    fn render_shape_studio(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if let Some(sh) = s.editor_shape().cloned() {
            self.render_shape_editor(p, lang, s, &sh, cx)
                .into_any_element()
        } else {
            card_shell(p)
                .flex()
                .flex_col()
                .gap_3()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                    lang,
                    "Belum ada bentuk kustom untuk diedit",
                    "No custom shape selected to edit",
                )))
                .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                    lang,
                    "Buat bentuk baru dari template Schema v2 atau pilih bentuk yang sudah terpasang.",
                    "Create a new Schema v2 shape from the template or pick an installed shape below.",
                )))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("studio-new-shape")
                                .primary()
                                .compact()
                                .label(t(lang, "Buat Bentuk Baru", "Create New Shape"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let shape = starter_shape();
                                    let id = shape.id.clone();
                                    this.state.update(cx, |s, cx| {
                                        if !s.custom_shapes.iter().any(|x| x.id == id) {
                                            s.custom_shapes.push(shape);
                                        }
                                        s.editor_shape_id = Some(id);
                                        s.editor_selected_element = None;
                                        cx.notify();
                                    });
                                })),
                        )
                        .children(s.custom_shapes.iter().enumerate().map(|(i, sh)| {
                            let id = sh.id.clone();
                            Button::new(("studio-pick-shape", i))
                                .outline()
                                .compact()
                                .label(sh.name.clone())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.update(cx, |s, cx| {
                                        s.editor_shape_id = Some(id.clone());
                                        s.editor_selected_element = None;
                                        cx.notify();
                                    });
                                }))
                        })),
                )
                .into_any_element()
        }
    }

    fn render_shape_editor(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        sh: &CustomWidgetShape,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sid = sh.id.clone();
        let save_sid = sid.clone();

        let shape_selector = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                Button::new("studio-cycle-shape")
                    .outline()
                    .compact()
                    .label(format!("◈ {}  ▾", sh.name))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let st = this.state.clone();
                        st.update(cx, |s, _| {
                            if !s.custom_shapes.is_empty() {
                                let cur = s
                                    .custom_shapes
                                    .iter()
                                    .position(|x| {
                                        Some(x.id.as_str()) == s.editor_shape_id.as_deref()
                                    })
                                    .unwrap_or(0);
                                let next = &s.custom_shapes[(cur + 1) % s.custom_shapes.len()];
                                s.editor_shape_id = Some(next.id.clone());
                                s.editor_selected_element = None;
                            }
                        });
                    })),
            )
            .child(
                Button::new("studio-new-shape-2")
                    .outline()
                    .compact()
                    .label(t(lang, "+ Template v2", "+ Template v2"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let shape = starter_shape();
                        let id = shape.id.clone();
                        this.state.update(cx, |s, cx| {
                            if !s.custom_shapes.iter().any(|x| x.id == id) {
                                s.custom_shapes.push(shape);
                            }
                            s.editor_shape_id = Some(id);
                            s.editor_selected_element = None;
                            cx.notify();
                        });
                    })),
            )
            .child(
                Button::new(format!("studio-save-shape-{sid}"))
                    .primary()
                    .compact()
                    .label(t(lang, "Simpan Bentuk", "Save Shape"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let st = this.state.clone();
                        let id = save_sid.clone();
                        st.update(cx, |s, cx| {
                            if let Some(shape) =
                                s.custom_shapes.iter().find(|x| x.id == id).cloned()
                            {
                                s.update_settings(cx, |cfg| {
                                    cfg.widget.layout = WidgetLayout::Custom;
                                    cfg.widget.custom_shape_id = Some(id.clone());
                                });
                                s.send(UiCommand::SaveCustomShape(Box::new(shape)));
                            }
                        });
                    })),
            )
            .child(badge(
                format!(
                    "{}×{} px · {} elemen",
                    sh.width,
                    sh.height,
                    sh.elements.len()
                ),
                p.tag_info,
            ));

        let mut dim_row = div().flex().flex_row().flex_wrap().gap_2().items_center();
        let dw = sh.width;
        let dh = sh.height;
        for (label, w_delta, h_delta) in [
            ("↔ −8", -8i32, 0i32),
            ("↔ +8", 8, 0),
            ("↕ −8", 0, -8),
            ("↕ +8", 0, 8),
        ] {
            let id = format!("studio-dim-{label}");
            dim_row = dim_row.child(Button::new(id).outline().compact().label(label).on_click(
                cx.listener(move |this, _, _, cx| {
                    let st = this.state.clone();
                    st.update(cx, |s, cx| {
                        if let Some(sh) = s.editor_shape_mut() {
                            sh.width = (sh.width as i32 + w_delta).clamp(80, 600) as u32;
                            sh.height = (sh.height as i32 + h_delta).clamp(22, 320) as u32;
                        }
                        cx.notify();
                    });
                }),
            ));
        }
        let dim_row = dim_row.child(
            div()
                .font_family(NUMERIC_FONT)
                .text_xs()
                .text_color(rgb(p.text_muted))
                .child(format!("{dw} × {dh}")),
        );

        let body_buttons: Vec<AnyElement> = WidgetBodyShape::ALL
            .iter()
            .enumerate()
            .map(|(i, &bs)| {
                Button::new(("studio-body-shape", i))
                    .compact()
                    .label(body_shape_label(bs))
                    .when(sh.body_shape == bs, |b| b.info().aria_selected(true))
                    .when(sh.body_shape != bs, |b| b.outline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let st = this.state.clone();
                        st.update(cx, |s, cx| {
                            if let Some(sh) = s.editor_shape_mut() {
                                sh.body_shape = bs;
                            }
                            cx.notify();
                        });
                    }))
                    .into_any_element()
            })
            .collect();

        let layout_buttons: Vec<AnyElement> = [
            ("Freeform (x,y)", ShapeLayoutMode::Freeform),
            ("Flex", ShapeLayoutMode::Flex),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (lbl, mode))| {
            Button::new(("studio-layout-mode", i))
                .compact()
                .label(lbl)
                .when(sh.layout_mode == mode, |b| b.info().aria_selected(true))
                .when(sh.layout_mode != mode, |b| b.outline())
                .on_click(cx.listener(move |this, _, _, cx| {
                    let st = this.state.clone();
                    st.update(cx, |s, cx| {
                        if let Some(sh) = s.editor_shape_mut() {
                            sh.layout_mode = mode;
                        }
                        cx.notify();
                    });
                }))
                .into_any_element()
        })
        .collect();

        let icon_buttons: Vec<AnyElement> = [
            WidgetIconStyle::Arrows,
            WidgetIconStyle::Chevrons,
            WidgetIconStyle::Triangles,
            WidgetIconStyle::Minimal,
            WidgetIconStyle::CustomGlyph,
            WidgetIconStyle::None,
        ]
        .iter()
        .enumerate()
        .map(|(i, &style)| {
            Button::new(("studio-icon-style", i))
                .compact()
                .label(icon_style_label(style))
                .when(sh.icon_style == style, |b| b.info().aria_selected(true))
                .when(sh.icon_style != style, |b| b.outline())
                .on_click(cx.listener(move |this, _, _, cx| {
                    let st = this.state.clone();
                    st.update(cx, |s, cx| {
                        if let Some(sh) = s.editor_shape_mut() {
                            sh.icon_style = style;
                        }
                        cx.notify();
                    });
                }))
                .into_any_element()
        })
        .collect();

        let font_buttons: Vec<AnyElement> = FONT_CHOICES
            .iter()
            .enumerate()
            .map(|(i, &font)| {
                Button::new(("studio-shape-font", i))
                    .compact()
                    .label(font)
                    .when(sh.font_family.eq_ignore_ascii_case(font), |b| {
                        b.info().aria_selected(true)
                    })
                    .when(!sh.font_family.eq_ignore_ascii_case(font), |b| b.outline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let st = this.state.clone();
                        st.update(cx, |s, cx| {
                            if let Some(sh) = s.editor_shape_mut() {
                                sh.font_family = font.to_owned();
                            }
                            cx.notify();
                        });
                    }))
                    .into_any_element()
            })
            .collect();

        let shape_colors: Vec<AnyElement> = COLOR_FIELDS_SHAPE
            .iter()
            .enumerate()
            .map(|(i, &(field, id_lbl, en_lbl))| {
                let cur = match field {
                    "accent_color" => sh.accent_color.as_str(),
                    "border_color" => sh.border_color.as_str(),
                    _ => sh.gradient_end.as_str(),
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(t(lang, id_lbl, en_lbl)),
                    )
                    .child(div().flex().flex_row().flex_wrap().gap_1().children(
                        SWATCHES.iter().enumerate().map(|(si, &hex)| {
                            let field = field.to_owned();
                            let sw = hex_u32(hex, p.accent);
                            Button::new(format!("studio-shape-swatch-{i}-{si}"))
                                .outline()
                                .compact()
                                .label(if cur.eq_ignore_ascii_case(hex) {
                                    "✓".to_owned()
                                } else {
                                    " ".to_owned()
                                })
                                .bg(rgb(sw))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let st = this.state.clone();
                                    let hex = hex.to_owned();
                                    st.update(cx, |s, cx| {
                                        if let Some(sh) = s.editor_shape_mut() {
                                            match field.as_str() {
                                                "accent_color" => sh.accent_color = hex.clone(),
                                                "border_color" => sh.border_color = hex.clone(),
                                                _ => sh.gradient_end = hex.clone(),
                                            }
                                        }
                                        cx.notify();
                                    });
                                }))
                        }),
                    ))
                    .into_any_element()
            })
            .collect();

        let element_rows: Vec<AnyElement> = sh
            .elements
            .iter()
            .enumerate()
            .map(|(i, el)| {
                let eid = el.id.clone();
                let eid_select = eid.clone();
                let eid_remove = eid.clone();
                let kind = el.kind.clone();
                let active = s.editor_selected_element.as_deref() == Some(eid.as_str());
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .py(px(4.))
                    .border_b_1()
                    .border_color(rgb(p.border_soft))
                    .child(
                        Button::new(("studio-select-el", i))
                            .compact()
                            .when(active, |b| b.info().aria_selected(true))
                            .when(!active, |b| b.outline())
                            .label(format!(
                                "{:02} · {} · ({:.0},{:.0}) {:.0}×{:.0} · {}",
                                i + 1,
                                kind,
                                el.x,
                                el.y,
                                el.width,
                                el.height,
                                format_label(el.format)
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, cx| {
                                    s.editor_selected_element = Some(eid_select.clone());
                                    cx.notify();
                                });
                            })),
                    )
                    .child(
                        Button::new(("studio-remove-el", i))
                            .outline()
                            .compact()
                            .label(t(lang, "Hapus", "Delete"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, cx| {
                                    if let Some(sh) = s.editor_shape_mut() {
                                        sh.elements.retain(|e| e.id != eid_remove);
                                    }
                                    if s.editor_selected_element.as_deref()
                                        == Some(eid_remove.as_str())
                                    {
                                        s.editor_selected_element = None;
                                    }
                                    cx.notify();
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let add_element_buttons: Vec<AnyElement> = ELEMENT_KINDS
            .iter()
            .enumerate()
            .map(|(i, (kind, id_lbl, en_lbl))| {
                let kind = (*kind).to_owned();
                Button::new(("studio-add-el", i))
                    .outline()
                    .compact()
                    .label(t(lang, id_lbl, en_lbl))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let st = this.state.clone();
                        let kind = kind.clone();
                        st.update(cx, |s, cx| {
                            let new_id = if let Some(sh) = s.editor_shape_mut() {
                                let mut el = ShapeElement::of(
                                    &kind,
                                    8.0 + (sh.elements.len() % 3) as f32 * 64.0,
                                    8.0 + (sh.elements.len() / 3) as f32 * 22.0,
                                    80.0,
                                    20.0,
                                );
                                el.id = format!("el-{}-{kind}", sh.elements.len() + 1);
                                if kind == "ram_percent" || kind == "gpu_percent" {
                                    el.format = MetricFormat::BytesUsed;
                                }
                                let id = el.id.clone();
                                sh.elements.push(el);
                                Some(id)
                            } else {
                                None
                            };
                            if let Some(id) = new_id {
                                s.editor_selected_element = Some(id);
                            }
                            cx.notify();
                        });
                    }))
                    .into_any_element()
            })
            .collect();

        let selected_editor = s.selected_shape_element().cloned().map(|el| {
            let eid = el.id.clone();
            let mut nudge_row = div().flex().flex_row().flex_wrap().gap_2().items_center();
            for (lbl, dx, dy, dw2, dh2) in [
                ("← −4", -4.0f32, 0.0f32, 0.0f32, 0.0f32),
                ("→ +4", 4.0, 0.0, 0.0, 0.0),
                ("↑ −4", 0.0, -4.0, 0.0, 0.0),
                ("↓ +4", 0.0, 4.0, 0.0, 0.0),
                ("W −8", 0.0, 0.0, -8.0, 0.0),
                ("W +8", 0.0, 0.0, 8.0, 0.0),
                ("H −4", 0.0, 0.0, 0.0, -4.0),
                ("H +4", 0.0, 0.0, 0.0, 4.0),
            ] {
                let id = eid.clone();
                nudge_row = nudge_row.child(
                    Button::new(format!("studio-nudge-{id}-{lbl}"))
                        .outline()
                        .compact()
                        .label(lbl)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let st = this.state.clone();
                            let eid = id.clone();
                            st.update(cx, |s, cx| {
                                if let Some(sh) = s.editor_shape_mut() {
                                    if let Some(e) = sh.elements.iter_mut().find(|x| x.id == eid) {
                                        e.x = (e.x + dx).clamp(0.0, 560.0);
                                        e.y = (e.y + dy).clamp(0.0, 280.0);
                                        e.width = (e.width + dw2).clamp(12.0, 560.0);
                                        e.height = (e.height + dh2).clamp(8.0, 280.0);
                                    }
                                }
                                cx.notify();
                            });
                        })),
                );
            }

            let format_buttons: Vec<AnyElement> = [
                MetricFormat::Auto,
                MetricFormat::Percent,
                MetricFormat::BytesUsed,
                MetricFormat::UsedTotal,
                MetricFormat::PercentAndUsed,
                MetricFormat::Speed,
                MetricFormat::Raw,
            ]
            .into_iter()
            .enumerate()
            .map(|(i, fmt)| {
                let eid = eid.clone();
                Button::new(("studio-el-format", i))
                    .compact()
                    .label(format_label(fmt))
                    .when(el.format == fmt, |b| b.info().aria_selected(true))
                    .when(el.format != fmt, |b| b.outline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let st = this.state.clone();
                        let eid = eid.clone();
                        st.update(cx, |s, cx| {
                            if let Some(sh) = s.editor_shape_mut() {
                                if let Some(e) = sh.elements.iter_mut().find(|x| x.id == eid) {
                                    e.format = fmt;
                                }
                            }
                            cx.notify();
                        });
                    }))
                    .into_any_element()
            })
            .collect();

            let align_buttons: Vec<AnyElement> = [
                ("Left", ElementAlign::Left),
                ("Center", ElementAlign::Center),
                ("Right", ElementAlign::Right),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (lbl, align))| {
                let eid = eid.clone();
                Button::new(("studio-el-align", i))
                    .compact()
                    .label(lbl)
                    .when(el.align == align, |b| b.info().aria_selected(true))
                    .when(el.align != align, |b| b.outline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let st = this.state.clone();
                        let eid = eid.clone();
                        st.update(cx, |s, cx| {
                            if let Some(sh) = s.editor_shape_mut() {
                                if let Some(e) = sh.elements.iter_mut().find(|x| x.id == eid) {
                                    e.align = align;
                                }
                            }
                            cx.notify();
                        });
                    }))
                    .into_any_element()
            })
            .collect();

            let eid_font = eid.clone();
            let font_size_buttons =
                [("A−", -1.0f32), ("A+", 1.0)]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (lbl, d))| {
                        let eid = eid_font.clone();
                        Button::new(("studio-el-fontsize", i))
                            .outline()
                            .compact()
                            .label(lbl)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let st = this.state.clone();
                                let eid = eid.clone();
                                st.update(cx, |s, cx| {
                                    if let Some(sh) = s.editor_shape_mut() {
                                        if let Some(e) =
                                            sh.elements.iter_mut().find(|x| x.id == eid)
                                        {
                                            e.font_size = (e.font_size + d).clamp(6.0, 32.0);
                                        }
                                    }
                                    cx.notify();
                                });
                            }))
                    });

            card_shell(p)
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!(
                                    "{} · {}",
                                    t(lang, "Elemen Terpilih", "Selected Element"),
                                    el.kind
                                )),
                        )
                        .child(badge(
                            format!(
                                "x{:.0} y{:.0} · {:.0}×{:.0} · A{:.0}",
                                el.x, el.y, el.width, el.height, el.font_size
                            ),
                            p.tag_ok,
                        )),
                )
                .child(nudge_row)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(p.text_muted))
                                .child(t(lang, "Format:", "Format:")),
                        )
                        .children(format_buttons),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(p.text_muted))
                                .child(t(lang, "Rata:", "Align:")),
                        )
                        .children(align_buttons)
                        .children(font_size_buttons),
                )
                .child(Input::new(&self.studio_text_input))
                .child(
                    Button::new("studio-apply-el-text")
                        .outline()
                        .compact()
                        .label(t(
                            lang,
                            "Terapkan teks ke label / ikon / prefiks elemen ini",
                            "Apply text to this element's label / icon / prefix",
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let text = this.studio_text_input.read(cx).value().to_string();
                            let st = this.state.clone();
                            let eid = eid.clone();
                            st.update(cx, |s, _| {
                                if let Some(sh) = s.editor_shape_mut() {
                                    if let Some(e) = sh.elements.iter_mut().find(|x| x.id == eid) {
                                        match e.kind.as_str() {
                                            "label" | "custom_icon" => e.text = text.clone(),
                                            _ => e.prefix = text.clone(),
                                        }
                                    }
                                }
                                s.set_banner(
                                    BannerKind::Info,
                                    format!("{}: {text}", t(lang, "Diterapkan", "Applied")),
                                );
                            });
                        })),
                )
                .when(el.kind == "custom_icon", |d| {
                    let eid_pick = el.id.clone();
                    let eid_clear = el.id.clone();
                    let has_img = !el.icon_image.trim().is_empty();
                    d.child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .pt_1()
                            .child(
                                Button::new("studio-pick-el-icon")
                                    .outline()
                                    .compact()
                                    .label(t(
                                        lang,
                                        "Pilih Gambar Ikon (PNG/WebP/SVG)...",
                                        "Pick Icon Image (PNG/WebP/SVG)...",
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.state.read(cx).send(UiCommand::PickCustomIcon(
                                            IconTarget::ShapeElement(eid_pick.clone()),
                                        ));
                                    })),
                            )
                            .when(has_img, |r| {
                                r.child(
                                    Button::new("studio-clear-el-icon")
                                        .outline()
                                        .compact()
                                        .label(t(lang, "Hapus Ikon", "Clear Icon"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.state.read(cx).send(UiCommand::ClearCustomIcon(
                                                IconTarget::ShapeElement(eid_clear.clone()),
                                            ));
                                        })),
                                )
                            }),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .pt_1()
                        .child({
                            let el_json = serde_json::to_string_pretty(&el).unwrap_or_default();
                            Button::new("studio-copy-el-json")
                                .outline()
                                .compact()
                                .label(t(lang, "Salin JSON Elemen", "Copy Element JSON"))
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                        el_json.clone(),
                                    ));
                                })
                        })
                        .child(
                            Button::new("studio-paste-el-json")
                                .outline()
                                .compact()
                                .label(t(lang, "Tempel JSON Elemen", "Paste Element JSON"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(txt) =
                                        cx.read_from_clipboard().and_then(|c| c.text())
                                    {
                                        if let Ok(mut parsed) =
                                            serde_json::from_str::<ShapeElement>(&txt)
                                        {
                                            let st = this.state.clone();
                                            st.update(cx, |s, _| {
                                                if let Some(sh) = s.editor_shape_mut() {
                                                    if sh.elements.len() < 64 {
                                                        parsed.id =
                                                            format!("el-{}", sh.elements.len() + 1);
                                                        parsed.x =
                                                            (parsed.x + 8.0).clamp(0.0, 560.0);
                                                        parsed.y =
                                                            (parsed.y + 8.0).clamp(0.0, 300.0);
                                                        sh.elements.push(parsed);
                                                        s.set_banner(
                                                            BannerKind::Info,
                                                            "Elemen JSON ditempel.",
                                                        );
                                                    }
                                                }
                                            });
                                        }
                                    }
                                })),
                        ),
                )
        });

        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .child(shape_selector)
            .child(
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Ukuran, Siluet Tubuh & Tata Letak",
                        "Dimensions, Body Silhouette & Layout",
                    )))
                    .child(dim_row)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(layout_buttons)
                            .child(
                                Button::new("studio-orientation")
                                    .outline()
                                    .compact()
                                    .label(match sh.orientation {
                                        ShapeOrientation::Horizontal => "↔ Horizontal",
                                        ShapeOrientation::Vertical => "↕ Vertical",
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| {
                                            if let Some(sh) = s.editor_shape_mut() {
                                                sh.orientation = match sh.orientation {
                                                    ShapeOrientation::Horizontal => {
                                                        ShapeOrientation::Vertical
                                                    }
                                                    ShapeOrientation::Vertical => {
                                                        ShapeOrientation::Horizontal
                                                    }
                                                };
                                            }
                                            cx.notify();
                                        });
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(body_buttons),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(shape_colors),
                    ),
            )
            .child(
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Tipografi, Ikon & Warna Aksen",
                        "Typography, Icons & Accent",
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(font_buttons),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(icon_buttons)
                            .child(
                                Button::new("studio-shape-fontsize-minus")
                                    .outline()
                                    .compact()
                                    .label("Font −")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| {
                                            if let Some(sh) = s.editor_shape_mut() {
                                                sh.font_size_pt = (sh.font_size_pt - 1.0).clamp(6.0, 32.0);
                                            }
                                            cx.notify();
                                        });
                                    })),
                            )
                            .child(
                                Button::new("studio-shape-fontsize-plus")
                                    .outline()
                                    .compact()
                                    .label("Font +")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| {
                                            if let Some(sh) = s.editor_shape_mut() {
                                                sh.font_size_pt = (sh.font_size_pt + 1.0).clamp(6.0, 32.0);
                                            }
                                            cx.notify();
                                        });
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(format!(
                                "{} {:.1} pt · {} / {}",
                                t(lang, "Ukuran font dasar", "Base font size"),
                                sh.font_size_pt,
                                sh.download_icon,
                                sh.upload_icon
                            )),
                    ),
            )
            .child(
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                                lang,
                                "Elemen & Posisi (Freeform x/y)",
                                "Elements & Literal Positions (x/y)",
                            )))
                            .child(badge(format!("{} elemen", sh.elements.len()), p.tag_info)),
                    )
                    .children(element_rows)
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(t(
                                lang,
                                "Tambah elemen (klik untuk menambah, lalu atur posisi & format di bawah):",
                                "Add an element (click to add, then tune position & format below):",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_1()
                            .children(add_element_buttons),
                    ),
            )
            .children(selected_editor)
            .child(
                div().text_xs().text_color(rgb(p.text_muted)).child(t(
                    lang,
                    "Tip: RAM & VRAM bisa ditampilkan sebagai byte terpakai, Used/Total, atau persentase lewat Format elemen.",
                    "Tip: RAM & VRAM can render as bytes used, Used/Total, or percent via each element's Format.",
                )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("studio-snap-guides")
                            .outline()
                            .compact()
                            .label(t(lang, "Snap ke Garis Bantu", "Snap to Guides"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, cx| {
                                    let sel = s.editor_selected_element.clone();
                                    if let Some(sh) = s.editor_shape_mut() {
                                        let idx = sel
                                            .as_deref()
                                            .and_then(|id| {
                                                sh.elements.iter().position(|e| e.id == id)
                                            })
                                            .unwrap_or(0);
                                        let (cw, ch) = sh.window_size();
                                        if let Some(snap) =
                                            speed_network_watch_core::v07_extras::compute_snap_guides(
                                                idx,
                                                &sh.elements,
                                                cw,
                                                ch,
                                                10.0,
                                            )
                                        {
                                            if let Some(el) = sh.elements.get_mut(idx) {
                                                el.x = snap.x;
                                                el.y = snap.y;
                                            }
                                        }
                                    }
                                    cx.notify();
                                });
                            })),
                    )
                    .child(
                        Button::new("studio-save-shape-bottom")
                        .outline()
                        .compact()
                        .label(t(lang, "Simpan & Aktifkan Bentuk", "Save & Activate Shape"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let st = this.state.clone();
                            st.update(cx, |s, cx| {
                                if let Some(shape) = s.editor_shape().cloned() {
                                    let id = shape.id.clone();
                                    s.update_settings(cx, |cfg| {
                                        cfg.widget.layout = WidgetLayout::Custom;
                                        cfg.widget.custom_shape_id = Some(id);
                                    });
                                    s.send(UiCommand::SaveCustomShape(Box::new(shape)));
                                }
                            });
                        })),
                ),
            )
    }

    fn render_theme_studio(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut cards: Vec<AnyElement> = Vec::new();
        let Some(th) = s.editor_theme().cloned() else {
            cards.push(
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Belum ada tema kustom dipilih",
                        "No custom theme selected",
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("studio-new-theme")
                                    .primary()
                                    .compact()
                                    .label(t(lang, "Buat Tema Baru", "Create New Theme"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let theme = starter_theme();
                                        let id = theme.id.clone();
                                        this.state.update(cx, |s, cx| {
                                            if !s.custom_themes.iter().any(|x| x.id == id) {
                                                s.custom_themes.push(theme.clone());
                                            }
                                            s.editor_theme_id = Some(id);
                                            apply_skin(AppSkin::Custom, Some(&theme), None, cx);
                                            cx.notify();
                                        });
                                    })),
                            )
                            .child(
                                Button::new("studio-clone-skin")
                                    .outline()
                                    .compact()
                                    .label(t(
                                        lang,
                                        "Kloning Skin Saat Ini ke Tema Kustom",
                                        "Clone Current Skin to Custom Theme",
                                    ))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state
                                            .read(cx)
                                            .send(UiCommand::CloneCurrentSkinToCustom);
                                    })),
                            )
                            .children(s.custom_themes.iter().enumerate().map(|(i, t)| {
                                let id = t.id.clone();
                                let pick_id = id.clone();
                                Button::new(("studio-pick-theme", i))
                                    .outline()
                                    .compact()
                                    .label(t.name.clone())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.state.update(cx, |s, cx| {
                                            s.editor_theme_id = Some(pick_id.clone());
                                            cx.notify();
                                        });
                                    }))
                            })),
                    )
                    .into_any_element(),
            );
            return div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_4()
                .children(cards);
        };

        let tid = th.id.clone();
        let save_tid = tid.clone();
        let contrast = th.text_contrast_ratio().unwrap_or(0.0);
        let wcag_ok = th.meets_wcag_aa();

        let theme_selector = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                Button::new("studio-cycle-theme")
                    .outline()
                    .compact()
                    .label(format!("◈ {}  ▾", th.name))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let st = this.state.clone();
                        st.update(cx, |s, _| {
                            if !s.custom_themes.is_empty() {
                                let cur = s
                                    .custom_themes
                                    .iter()
                                    .position(|x| {
                                        Some(x.id.as_str()) == s.editor_theme_id.as_deref()
                                    })
                                    .unwrap_or(0);
                                let next = &s.custom_themes[(cur + 1) % s.custom_themes.len()];
                                s.editor_theme_id = Some(next.id.clone());
                            }
                        });
                    })),
            )
            .child(
                Button::new("studio-clone-skin-2")
                    .outline()
                    .compact()
                    .label(t(lang, "Kloning Skin Aktif", "Clone Active Skin"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state
                            .read(cx)
                            .send(UiCommand::CloneCurrentSkinToCustom);
                    })),
            )
            .child(
                Button::new("studio-new-theme-2")
                    .outline()
                    .compact()
                    .label(t(lang, "+ Template v2", "+ Template v2"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let theme = starter_theme();
                        let id = theme.id.clone();
                        this.state.update(cx, |s, cx| {
                            if !s.custom_themes.iter().any(|x| x.id == id) {
                                s.custom_themes.push(theme.clone());
                            }
                            s.editor_theme_id = Some(id);
                            apply_skin(AppSkin::Custom, Some(&theme), None, cx);
                            cx.notify();
                        });
                    })),
            )
            .child(
                Button::new("studio-save-theme")
                    .primary()
                    .compact()
                    .label(t(lang, "Simpan & Pakai Tema", "Save & Apply Theme"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let st = this.state.clone();
                        let id = save_tid.clone();
                        st.update(cx, |s, cx| {
                            if let Some(theme) =
                                s.custom_themes.iter().find(|x| x.id == id).cloned()
                            {
                                s.update_settings(cx, |cfg| {
                                    cfg.app_skin = AppSkin::Custom;
                                    cfg.custom_theme_id = Some(id.clone());
                                });
                                s.send(UiCommand::SaveCustomTheme(Box::new(theme.clone())));
                                apply_skin(AppSkin::Custom, Some(&theme), Some(window), cx);
                            }
                        });
                    })),
            )
            .child(badge(
                format!(
                    "WCAG AA {} · {contrast:.2}:1",
                    if wcag_ok { "OK" } else { "Low" }
                ),
                if wcag_ok { p.tag_ok } else { p.tag_warn },
            ));

        let ui_font_buttons: Vec<AnyElement> = FONT_CHOICES
            .iter()
            .enumerate()
            .map(|(i, &font)| {
                Button::new(("studio-theme-font", i))
                    .compact()
                    .label(font)
                    .when(th.font_family.eq_ignore_ascii_case(font), |b| {
                        b.info().aria_selected(true)
                    })
                    .when(!th.font_family.eq_ignore_ascii_case(font), |b| b.outline())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let st = this.state.clone();
                        let updated = st.update(cx, |s, cx| {
                            if let Some(t) = s.editor_theme_mut() {
                                t.font_family = font.to_owned();
                            }
                            cx.notify();
                            s.editor_theme().cloned()
                        });
                        if let Some(t) = updated {
                            apply_skin(AppSkin::Custom, Some(&t), Some(window), cx);
                        }
                    }))
                    .into_any_element()
            })
            .collect();

        let numeric_font_buttons: Vec<AnyElement> =
            ["Consolas", "JetBrains Mono", "Cascadia Code", "Courier New"]
                .iter()
                .enumerate()
                .map(|(i, &font)| {
                    Button::new(("studio-theme-numfont", i))
                        .compact()
                        .label(font)
                        .when(th.numeric_font_family.eq_ignore_ascii_case(font), |b| {
                            b.info().aria_selected(true)
                        })
                        .when(!th.numeric_font_family.eq_ignore_ascii_case(font), |b| {
                            b.outline()
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let st = this.state.clone();
                            let updated = st.update(cx, |s, cx| {
                                if let Some(t) = s.editor_theme_mut() {
                                    t.numeric_font_family = font.to_owned();
                                }
                                cx.notify();
                                s.editor_theme().cloned()
                            });
                            if let Some(t) = updated {
                                apply_skin(AppSkin::Custom, Some(&t), Some(window), cx);
                            }
                        }))
                        .into_any_element()
                })
                .collect();

        let color_cards: Vec<AnyElement> = COLOR_FIELDS_THEME
            .iter()
            .enumerate()
            .map(|(i, &(field, id_lbl, en_lbl))| {
                let cur = theme_color(&th, field);
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(lang, id_lbl, en_lbl)),
                            )
                            .child(
                                div()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .child(cur.to_uppercase()),
                            ),
                    )
                    .child(div().flex().flex_row().flex_wrap().gap_1().children(
                        SWATCHES.iter().enumerate().map(|(si, &hex)| {
                            let field = field.to_owned();
                            let sw = hex_u32(hex, p.accent);
                            Button::new(format!("studio-theme-swatch-{i}-{si}"))
                                .outline()
                                .compact()
                                .label(if cur.eq_ignore_ascii_case(hex) {
                                    "✓".to_owned()
                                } else {
                                    " ".to_owned()
                                })
                                .bg(rgb(sw))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let st = this.state.clone();
                                    let hex = hex.to_owned();
                                    let updated = st.update(cx, |s, cx| {
                                        if let Some(t) = s.editor_theme_mut() {
                                            set_theme_color(t, &field, &hex);
                                        }
                                        cx.notify();
                                        s.editor_theme().cloned()
                                    });
                                    if let Some(t) = updated {
                                        apply_skin(AppSkin::Custom, Some(&t), Some(window), cx);
                                    }
                                }))
                        }),
                    ))
                    .into_any_element()
            })
            .collect();

        let tid_scale = tid.clone();
        let tid_radius = tid.clone();
        let tid_pos = tid.clone();
        let tid_icons = tid.clone();

        cards.push(theme_selector.into_any_element());
        cards.push(
            card_shell(p)
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                    lang,
                    "Font, Ukuran & Radius Tema",
                    "Theme Fonts, Size & Radius",
                )))
                .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                    lang,
                    "Font antarmuka:",
                    "UI font:",
                )))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .children(ui_font_buttons),
                )
                .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                    lang,
                    "Font angka:",
                    "Numeric font:",
                )))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .children(numeric_font_buttons),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("studio-theme-scale-down")
                                .outline()
                                .compact()
                                .label("Skala −5%")
                                .on_click(cx.listener({
                                    let id = tid_scale.clone();
                                    move |this, _, window, cx| {
                                        let st = this.state.clone();
                                        let id = id.clone();
                                        let updated = st.update(cx, |s, _cx| {
                                            if let Some(t) =
                                                s.custom_themes.iter_mut().find(|x| x.id == id)
                                            {
                                                t.font_scale_percent = t
                                                    .font_scale_percent
                                                    .saturating_sub(5)
                                                    .clamp(85, 135);
                                            }
                                            s.editor_theme().cloned()
                                        });
                                        if let Some(t) = updated {
                                            apply_skin(AppSkin::Custom, Some(&t), Some(window), cx);
                                        }
                                    }
                                })),
                        )
                        .child(
                            Button::new("studio-theme-scale-up")
                                .outline()
                                .compact()
                                .label("Skala +5%")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let st = this.state.clone();
                                    let id = tid_scale.clone();
                                    let updated = st.update(cx, |s, _cx| {
                                        if let Some(t) =
                                            s.custom_themes.iter_mut().find(|x| x.id == id)
                                        {
                                            t.font_scale_percent =
                                                (t.font_scale_percent + 5).clamp(85, 135);
                                        }
                                        s.editor_theme().cloned()
                                    });
                                    if let Some(t) = updated {
                                        apply_skin(AppSkin::Custom, Some(&t), Some(window), cx);
                                    }
                                })),
                        )
                        .child(
                            Button::new("studio-theme-radius-down")
                                .outline()
                                .compact()
                                .label("Radius −2")
                                .on_click(cx.listener({
                                    let id = tid_radius.clone();
                                    move |this, _, window, cx| {
                                        let st = this.state.clone();
                                        let id = id.clone();
                                        let updated = st.update(cx, |s, _cx| {
                                            if let Some(t) =
                                                s.custom_themes.iter_mut().find(|x| x.id == id)
                                            {
                                                t.card_radius =
                                                    t.card_radius.saturating_sub(2).clamp(0, 28);
                                            }
                                            s.editor_theme().cloned()
                                        });
                                        if let Some(t) = updated {
                                            apply_skin(AppSkin::Custom, Some(&t), Some(window), cx);
                                        }
                                    }
                                })),
                        )
                        .child(
                            Button::new("studio-theme-radius-up")
                                .outline()
                                .compact()
                                .label("Radius +2")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let st = this.state.clone();
                                    let id = tid_radius.clone();
                                    let updated = st.update(cx, |s, _cx| {
                                        if let Some(t) =
                                            s.custom_themes.iter_mut().find(|x| x.id == id)
                                        {
                                            t.card_radius = (t.card_radius + 2).clamp(0, 28);
                                        }
                                        s.editor_theme().cloned()
                                    });
                                    if let Some(t) = updated {
                                        apply_skin(AppSkin::Custom, Some(&t), Some(window), cx);
                                    }
                                })),
                        )
                        .child(badge(
                            format!("{}% · r{}", th.font_scale_percent, th.card_radius),
                            p.tag_info,
                        )),
                )
                .into_any_element(),
        );
        cards.push(
            card_shell(p)
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                    lang,
                    "Ikon Tema & Posisi Widget",
                    "Theme Icons & Widget Placement",
                )))
                .child(div().flex().flex_row().flex_wrap().gap_2().child(
                    div().text_xs().text_color(rgb(p.text_muted)).child(format!(
                        "DL {} · UL {} · CPU {} · RAM {} · GPU {}",
                        th.icon_download, th.icon_upload, th.icon_cpu, th.icon_ram, th.icon_gpu
                    )),
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(Input::new(&self.studio_text_input))
                        .child(
                            Button::new("studio-theme-icons-apply")
                                .outline()
                                .compact()
                                .label(t(
                                    lang,
                                    "Terapkan ke Ikon Unduh/Unggah",
                                    "Apply to Download/Upload Icons",
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let text = this.studio_text_input.read(cx).value().to_string();
                                    let st = this.state.clone();
                                    let id = tid_icons.clone();
                                    st.update(cx, |s, _| {
                                        if let Some(t) =
                                            s.custom_themes.iter_mut().find(|x| x.id == id)
                                        {
                                            t.icon_download = text.clone();
                                            t.icon_upload = text.clone();
                                        }
                                    });
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                            lang,
                            "Paket ikon:",
                            "Icon pack:",
                        )))
                        .children(
                            speed_network_watch_core::custom_assets::builtin_icon_packs()
                                .iter()
                                .enumerate()
                                .map(|(i, pack)| {
                                    let pid = pack.id;
                                    Button::new(("studio-icon-pack", i))
                                        .outline()
                                        .compact()
                                        .label(pack.label)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.state.read(cx).send(
                                                UiCommand::ApplyThemeIconPack(pid.to_owned()),
                                            );
                                        }))
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("studio-pick-theme-logo")
                                .outline()
                                .compact()
                                .label(t(lang, "Pilih Logo...", "Pick Logo..."))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state
                                        .read(cx)
                                        .send(UiCommand::PickCustomIcon(IconTarget::ThemeLogo));
                                })),
                        )
                        .child(
                            Button::new("studio-pick-theme-dl")
                                .outline()
                                .compact()
                                .label(t(lang, "Pilih Ikon Unduh...", "Pick DL Icon..."))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state
                                        .read(cx)
                                        .send(UiCommand::PickCustomIcon(IconTarget::ThemeDownload));
                                })),
                        )
                        .child(
                            Button::new("studio-pick-theme-ul")
                                .outline()
                                .compact()
                                .label(t(lang, "Pilih Ikon Unggah...", "Pick UL Icon..."))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state
                                        .read(cx)
                                        .send(UiCommand::PickCustomIcon(IconTarget::ThemeUpload));
                                })),
                        )
                        .when(
                            !th.logo_image.trim().is_empty() || !th.logo_svg.trim().is_empty(),
                            |r| {
                                r.child(
                                    Button::new("studio-clear-theme-logo")
                                        .outline()
                                        .compact()
                                        .label(t(lang, "Reset Logo", "Clear Logo"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.state.read(cx).send(UiCommand::ClearCustomIcon(
                                                IconTarget::ThemeLogo,
                                            ));
                                        })),
                                )
                            },
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .children(
                            ["◀ X−", "X+ ▶", "▲ Y−", "Y+ ▼", "Skala −5%", "Skala +5%"]
                                .into_iter()
                                .enumerate()
                                .map(|(i, lbl)| {
                                    let id = tid_pos.clone();
                                    Button::new(("studio-theme-pos", i))
                                        .outline()
                                        .compact()
                                        .label(lbl)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let st = this.state.clone();
                                            let id = id.clone();
                                            st.update(cx, |s, _| {
                                                if let Some(t) =
                                                    s.custom_themes.iter_mut().find(|x| x.id == id)
                                                {
                                                    let rx = t.widget_rel_x.get_or_insert(0.94);
                                                    let ry = t.widget_rel_y.get_or_insert(0.02);
                                                    let sc =
                                                        t.widget_scale_percent.get_or_insert(100);
                                                    match i {
                                                        0 => *rx = (*rx - 0.02).clamp(0.0, 1.0),
                                                        1 => *rx = (*rx + 0.02).clamp(0.0, 1.0),
                                                        2 => *ry = (*ry - 0.02).clamp(0.0, 1.0),
                                                        3 => *ry = (*ry + 0.02).clamp(0.0, 1.0),
                                                        4 => {
                                                            *sc =
                                                                sc.saturating_sub(5).clamp(70, 150)
                                                        }
                                                        _ => *sc = (*sc + 5).clamp(70, 150),
                                                    }
                                                }
                                            });
                                        }))
                                }),
                        )
                        .child(badge(
                            format!(
                                "x={:.2} y={:.2} scale={}%",
                                th.widget_rel_x.unwrap_or(0.94),
                                th.widget_rel_y.unwrap_or(0.02),
                                th.widget_scale_percent.unwrap_or(100)
                            ),
                            p.tag_ok,
                        )),
                )
                .into_any_element(),
        );
        let tid_contrast = tid.clone();
        cards.push(
            card_shell(p)
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                            lang,
                            "Palet Warna Tema",
                            "Theme Color Palette",
                        )))
                        .child(
                            Button::new("studio-auto-fix-contrast")
                                .outline()
                                .compact()
                                .label(t(lang, "Perbaiki Kontras AA", "Auto Fix Contrast"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let st = this.state.clone();
                                    let id = tid_contrast.clone();
                                    let updated = st.update(cx, |s, _| {
                                        let mut out = None;
                                        if let Some(th) =
                                            s.custom_themes.iter_mut().find(|x| x.id == id)
                                        {
                                            let bg = th.card_bg.clone();
                                            if let Some(f) =
                                                speed_network_watch_core::v07::auto_fix_contrast(
                                                    &th.text, &bg, 4.5,
                                                )
                                            {
                                                th.text = f;
                                            }
                                            if let Some(f) =
                                                speed_network_watch_core::v07::auto_fix_contrast(
                                                    &th.text_muted,
                                                    &bg,
                                                    4.5,
                                                )
                                            {
                                                th.text_muted = f;
                                            }
                                            if let Some(f) =
                                                speed_network_watch_core::v07::auto_fix_contrast(
                                                    &th.accent, &bg, 4.5,
                                                )
                                            {
                                                th.accent = f;
                                            }
                                            out = Some(th.clone());
                                        }
                                        s.set_banner(
                                            BannerKind::Info,
                                            "Kontras teks & aksen disesuaikan ke WCAG AA (>= 4.5:1).",
                                        );
                                        out
                                    });
                                    if let Some(t) = updated {
                                        apply_skin(AppSkin::Custom, Some(&t), Some(window), cx);
                                    }
                                })),
                        ),
                )
                .children(color_cards)
                .into_any_element(),
        );
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .children(cards)
    }

    fn render_json_studio(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Impor JSON Tema / Bentuk",
                        "Import Theme / Shape JSON",
                    )))
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                        lang,
                        "Tempel JSON tema atau bentuk Schema v2 (dari builder web atau komunitas). Validasi ketat, SVG dibersihkan, dan file disimpan aman di folder kustom.",
                        "Paste a Schema v2 theme or shape JSON (from the web builder or community). Strict validation, sanitized SVG, and safe storage in your custom folder.",
                    )))
                    .child(Input::new(&self.studio_json_input))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("studio-import-json")
                                    .primary()
                                    .compact()
                                    .label(t(lang, "Validasi & Impor", "Validate & Import"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let text = this.studio_json_input.read(cx).value().to_string();
                                        this.state.read(cx).send(UiCommand::ImportCustomAssetText(text));
                                    })),
                            )
                            .child(
                                Button::new("studio-open-community")
                                    .outline()
                                    .compact()
                                    .label(t(
                                        lang,
                                        "Buka Market Komunitas & Builder Web",
                                        "Open Community Market & Web Builder",
                                    ))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.on_nav_clicked(crate::dashboard::Page::Community, cx);
                                    })),
                            ),
                    ),
            )
            .child(
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Skin Bawaan Tersedia",
                        "Available Built-in Skins",
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(AppSkin::ALL.iter().enumerate().map(|(i, &skin)| {
                                let active = s.settings.app_skin == skin;
                                Button::new(("studio-skin", i))
                                    .compact()
                                    .label(skin_label(skin))
                                    .when(active, |b| b.info().aria_selected(true))
                                    .when(!active, |b| b.outline())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| {
                                            s.update_settings(cx, |cfg| cfg.app_skin = skin);
                                            s.send(UiCommand::SetAppSkin(skin));
                                            apply_skin(skin, None, Some(window), cx);
                                        });
                                    }))
                                    .into_any_element()
                            })),
                    ),
        )
    }
}

fn theme_color<'a>(th: &'a CustomAppTheme, field: &str) -> &'a str {
    match field {
        "background" => &th.background,
        "sidebar_bg" => &th.sidebar_bg,
        "card_bg" => &th.card_bg,
        "card_alt" => &th.card_alt,
        "active_bg" => &th.active_bg,
        "active_fg" => &th.active_fg,
        "border" => &th.border,
        "border_soft" => &th.border_soft,
        "accent" => &th.accent,
        "download" => &th.download,
        "upload" => &th.upload,
        "text" => &th.text,
        "text_muted" => &th.text_muted,
        "success" => &th.success,
        "warning" => &th.warning,
        "danger" => &th.danger,
        _ => "",
    }
}

fn set_theme_color(th: &mut CustomAppTheme, field: &str, hex: &str) {
    match field {
        "background" => th.background = hex.to_owned(),
        "sidebar_bg" => th.sidebar_bg = hex.to_owned(),
        "card_bg" => th.card_bg = hex.to_owned(),
        "card_alt" => th.card_alt = hex.to_owned(),
        "active_bg" => th.active_bg = hex.to_owned(),
        "active_fg" => th.active_fg = hex.to_owned(),
        "border" => th.border = hex.to_owned(),
        "border_soft" => th.border_soft = hex.to_owned(),
        "accent" => th.accent = hex.to_owned(),
        "download" => th.download = hex.to_owned(),
        "upload" => th.upload = hex.to_owned(),
        "text" => th.text = hex.to_owned(),
        "text_muted" => th.text_muted = hex.to_owned(),
        "success" => th.success = hex.to_owned(),
        "warning" => th.warning = hex.to_owned(),
        "danger" => th.danger = hex.to_owned(),
        _ => {}
    }
}
