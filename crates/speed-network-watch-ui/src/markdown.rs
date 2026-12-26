//! Lightweight pure-GPUI Markdown renderer for GitHub Release notes in the About update card.
//!
//! Zero extra crate dependencies and zero HTML execution. Renders headings (`#`/`##`/`###`),
//! blockquotes (`>`), bullet lists (`-`/`*`), pipe tables, inline `**bold**`, `` `code` ``, and
//! `[label](url)` links (only repo-scoped HTTPS links are clickable; all others display clean text).

#![forbid(unsafe_code)]

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, AnyElement, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Styled,
};

use crate::events::UiCommand;
use crate::state::AppState;
use crate::theme::{Palette, NUMERIC_FONT};

const REPO_HTTPS_PREFIX: &str = "https://github.com/primahagantha/speed-network-watch/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InlineSpan {
    Text(String),
    Bold(String),
    Code(String),
    Link { label: String, url: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MdBlock {
    Heading {
        level: u8,
        text: String,
    },
    Quote(String),
    Bullet(String),
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Rule,
    Paragraph(String),
}

pub fn parse_inline_spans(input: &str) -> Vec<InlineSpan> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    let flush_buf = |b: &mut String, list: &mut Vec<InlineSpan>| {
        if !b.is_empty() {
            list.push(InlineSpan::Text(std::mem::take(b)));
        }
    };

    while i < chars.len() {
        // Inline code: `...`
        if chars[i] == '`' {
            if let Some(rel) = chars[i + 1..].iter().position(|&c| c == '`') {
                flush_buf(&mut buf, &mut out);
                let code: String = chars[i + 1..i + 1 + rel].iter().collect();
                out.push(InlineSpan::Code(code));
                i += rel + 2;
                continue;
            }
        }
        // Bold: **...**
        if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            let mut close = None;
            let mut j = i + 2;
            while j + 1 < chars.len() {
                if chars[j] == '*' && chars[j + 1] == '*' {
                    close = Some(j);
                    break;
                }
                j += 1;
            }
            if let Some(end) = close {
                flush_buf(&mut buf, &mut out);
                let bold_raw: String = chars[i + 2..end].iter().collect();
                // Strip inner backticks cleanly inside bold spans.
                out.push(InlineSpan::Bold(bold_raw.replace('`', "")));
                i = end + 2;
                continue;
            }
        }
        // Markdown link: [label](url)
        if chars[i] == '[' {
            if let Some(close_br) = chars[i + 1..].iter().position(|&c| c == ']') {
                let after_br = i + 1 + close_br + 1;
                if after_br < chars.len() && chars[after_br] == '(' {
                    if let Some(close_par) = chars[after_br + 1..].iter().position(|&c| c == ')') {
                        flush_buf(&mut buf, &mut out);
                        let label_raw: String = chars[i + 1..i + 1 + close_br].iter().collect();
                        let url: String = chars[after_br + 1..after_br + 1 + close_par]
                            .iter()
                            .collect();
                        out.push(InlineSpan::Link {
                            label: label_raw.replace('`', ""),
                            url: url.trim().to_owned(),
                        });
                        i = after_br + 1 + close_par + 1;
                        continue;
                    }
                }
            }
        }
        buf.push(chars[i]);
        i += 1;
    }
    flush_buf(&mut buf, &mut out);
    out
}

fn is_table_separator(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.contains('|') {
        return false;
    }
    let inner = trimmed.trim_matches('|');
    let parts: Vec<&str> = inner.split('|').collect();
    !parts.is_empty()
        && parts.iter().all(|c| {
            let s = c.trim();
            !s.is_empty() && s.chars().all(|ch| ch == '-' || ch == ':' || ch == ' ')
        })
}

fn split_table_row(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|c| c.trim().to_owned())
        .collect()
}

pub fn parse_markdown_blocks(input: &str) -> Vec<MdBlock> {
    let lines: Vec<&str> = input.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let raw = lines[i];
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed == "---" || trimmed == "***" {
            out.push(MdBlock::Rule);
            i += 1;
            continue;
        }
        // Headings (# .. ####)
        let hashes = trimmed.chars().take_while(|&c| c == '#').count();
        if (1..=4).contains(&hashes) {
            let rest = trimmed[hashes..].trim();
            if !rest.is_empty() && trimmed.chars().nth(hashes) == Some(' ') {
                out.push(MdBlock::Heading {
                    level: hashes as u8,
                    text: rest.to_owned(),
                });
                i += 1;
                continue;
            }
        }
        // Pipe table: header line + separator line + body rows
        if trimmed.contains('|') && i + 1 < lines.len() && is_table_separator(lines[i + 1]) {
            let headers = split_table_row(trimmed);
            i += 2;
            let mut rows = Vec::new();
            while i < lines.len() {
                let row_line = lines[i].trim();
                if row_line.is_empty() || !row_line.contains('|') {
                    break;
                }
                rows.push(split_table_row(row_line));
                i += 1;
            }
            out.push(MdBlock::Table { headers, rows });
            continue;
        }
        // Blockquote
        if let Some(rest) = trimmed.strip_prefix('>') {
            let mut quote = rest.trim().to_owned();
            i += 1;
            while i < lines.len() {
                if let Some(more) = lines[i].trim().strip_prefix('>') {
                    if !quote.is_empty() {
                        quote.push(' ');
                    }
                    quote.push_str(more.trim());
                    i += 1;
                } else {
                    break;
                }
            }
            out.push(MdBlock::Quote(quote));
            continue;
        }
        // Bullet list item
        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            out.push(MdBlock::Bullet(rest.trim().to_owned()));
            i += 1;
            continue;
        }
        // Paragraph line
        out.push(MdBlock::Paragraph(trimmed.to_owned()));
        i += 1;
    }
    out
}

fn is_safe_repo_link(url: &str) -> bool {
    url.starts_with(REPO_HTTPS_PREFIX) && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn render_inline(
    p: &Palette,
    text: &str,
    base_color: u32,
    is_bold_default: bool,
    state: &AppState,
) -> AnyElement {
    let spans = parse_inline_spans(text);
    let mut row = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_x(px(3.))
        .gap_y(px(2.))
        .text_xs()
        .text_color(rgb(base_color))
        .when(is_bold_default, |d| d.font_weight(FontWeight::SEMIBOLD));

    for span in spans {
        match span {
            InlineSpan::Text(t) => {
                for word in t.split_inclusive(' ') {
                    row = row.child(div().child(word.to_owned()));
                }
            }
            InlineSpan::Bold(b) => {
                for word in b.split_inclusive(' ') {
                    row = row.child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text))
                            .child(word.to_owned()),
                    );
                }
            }
            InlineSpan::Code(c) => {
                row = row.child(
                    div()
                        .px(px(4.))
                        .py(px(1.))
                        .rounded_sm()
                        .bg(rgb(p.card_bg))
                        .font_family(NUMERIC_FONT)
                        .text_xs()
                        .text_color(rgb(p.text))
                        .child(c),
                );
            }
            InlineSpan::Link { label, url } => {
                let safe = is_safe_repo_link(&url);
                let link_state = state.clone();
                let mut el = div().text_color(rgb(p.accent));
                if safe {
                    el = el
                        .font_weight(FontWeight::MEDIUM)
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_, _, _| {
                            link_state.send(UiCommand::OpenCommunityUrl(url.clone()));
                        });
                }
                row = row.child(el.child(label));
            }
        }
    }
    row.into_any_element()
}

/// Renders Markdown release notes into native GPUI elements without raw Markdown syntax clutter.
pub fn render_markdown(p: &Palette, md: &str, state: &AppState) -> AnyElement {
    let blocks = parse_markdown_blocks(md);
    let mut container = div().w_full().min_w_0().flex().flex_col().gap_2();

    for block in blocks {
        match block {
            MdBlock::Heading { level, text } => {
                let clean = text.replace('`', "");
                let el = match level {
                    1 => div()
                        .pt_1()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text))
                        .child(clean),
                    2 => div()
                        .pt_2()
                        .pb_1()
                        .border_b_1()
                        .border_color(rgb(p.border_soft))
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text))
                        .child(clean),
                    _ => div()
                        .pt_2()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.accent))
                        .child(clean),
                };
                container = container.child(el);
            }
            MdBlock::Rule => {
                container = container.child(div().w_full().h(px(1.)).bg(rgb(p.border_soft)).my_1());
            }
            MdBlock::Quote(q) => {
                container = container.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .px_3()
                        .py_2()
                        .rounded_sm()
                        .bg(rgb(p.card_bg))
                        .border_1()
                        .border_color(rgb(p.border_soft))
                        .child(render_inline(p, &q, p.text_muted, false, state)),
                );
            }
            MdBlock::Bullet(item) => {
                container = container.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap_2()
                        .pl_1()
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(rgb(p.accent))
                                .child("•"),
                        )
                        .child(div().flex_1().min_w_0().child(render_inline(
                            p,
                            &item,
                            p.text_muted,
                            false,
                            state,
                        ))),
                );
            }
            MdBlock::Table { headers, rows } => {
                let mut table = div()
                    .w_full()
                    .min_w_0()
                    .rounded_sm()
                    .bg(rgb(p.card_bg))
                    .border_1()
                    .border_color(rgb(p.border_soft))
                    .overflow_hidden()
                    .flex()
                    .flex_col();
                let mut hrow = div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .bg(rgb(p.card_alt))
                    .border_b_1()
                    .border_color(rgb(p.border_soft));
                for (idx, h) in headers.iter().enumerate() {
                    let mut cell = div().min_w_0();
                    cell = if idx == 0 {
                        cell.w(px(190.)).flex_shrink_0()
                    } else if idx == 1 {
                        cell.w(px(110.)).flex_shrink_0()
                    } else {
                        cell.flex_1()
                    };
                    hrow = hrow.child(cell.child(render_inline(p, h, p.text, true, state)));
                }
                table = table.child(hrow);
                for (ri, r) in rows.iter().enumerate() {
                    let mut row_el = div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .gap_3()
                        .px_3()
                        .py(px(6.))
                        .when(ri + 1 < rows.len(), |d| {
                            d.border_b_1().border_color(rgb(p.border_soft))
                        });
                    for (idx, c) in r.iter().enumerate() {
                        let mut cell = div().min_w_0();
                        cell = if idx == 0 {
                            cell.w(px(190.)).flex_shrink_0()
                        } else if idx == 1 {
                            cell.w(px(110.)).flex_shrink_0()
                        } else {
                            cell.flex_1()
                        };
                        row_el = row_el.child(cell.child(render_inline(
                            p,
                            c,
                            p.text_muted,
                            false,
                            state,
                        )));
                    }
                    table = table.child(row_el);
                }
                container = container.child(table);
            }
            MdBlock::Paragraph(txt) => {
                container = container.child(render_inline(p, &txt, p.text_muted, false, state));
            }
        }
    }

    container.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_tables_quotes_bullets_and_inline_links() {
        let md = "# Title\n\n## Download\n\n| Platform | Link |\n| :--- | :--- |\n| Windows | [Setup EXE](https://github.com/primahagantha/speed-network-watch/releases/tag/v0.6.0) |\n\n> Verify `SHA256SUMS.txt`\n\n- **Added** · [`5070f59`](https://github.com/primahagantha/speed-network-watch/commit/5070f59)";
        let blocks = parse_markdown_blocks(md);
        assert!(matches!(&blocks[0], MdBlock::Heading { level: 1, .. }));
        assert!(matches!(&blocks[1], MdBlock::Heading { level: 2, .. }));
        assert!(
            matches!(&blocks[2], MdBlock::Table { headers, rows } if headers.len() == 2 && rows.len() == 1)
        );
        assert!(matches!(&blocks[3], MdBlock::Quote(_)));
        assert!(matches!(&blocks[4], MdBlock::Bullet(_)));

        let spans = parse_inline_spans(
            "**Added** · [`5070f59`](https://github.com/primahagantha/speed-network-watch/commit/5070f59)",
        );
        assert!(spans
            .iter()
            .any(|s| matches!(s, InlineSpan::Bold(b) if b == "Added")));
        assert!(spans
            .iter()
            .any(|s| matches!(s, InlineSpan::Link { label, .. } if label == "5070f59")));
        assert!(is_safe_repo_link(
            "https://github.com/primahagantha/speed-network-watch/releases/tag/v0.6.0"
        ));
        assert!(!is_safe_repo_link("https://evil.example/payload.exe"));
    }
}
