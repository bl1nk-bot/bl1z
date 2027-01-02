//! แปลงเอกสาร (markdown ใน vault) เป็น "บรรทัดพร้อมวาด" ให้หน้า preview ของแอป
//!
//! ใช้ [`doc`] crate เป็นตัวแปลง: markdown → Universal IR → view model ที่ไม่ผูกกับ GPUI
//! (ทดสอบได้โดยไม่ต้องมีหน้าต่าง) แอปเอา [`Line`] ไปวาดเป็น element เอง
//!
//! ที่นี่คือผู้ใช้จริงของ `doc` crate ในผลิตภัณฑ์: preview ไม่ได้ใช้
//! `TextView::markdown` ดิบ ๆ อีกแล้ว แต่ใช้ IR เพื่อให้คุม callout/ตาราง/task ได้

use doc::converter::notion_markdown::NotionMarkdownConverter;
use doc::ir::blocks::UniversalBlock;
use doc::ir::inline::{InlineElement, TextStyle};
use doc::{FromPlatform, UniversalDocument};

/// ชิ้นข้อความในบรรทัดหนึ่ง พร้อมสไตล์ที่ต้องวาด
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strike: bool,
    pub link: Option<String>,
    /// ปลายทางของ wikilink `[[โน้ต]]` / `[[โน้ต|ชื่อ]]` — ใช้ให้แอปเปิดโน้ตได้
    pub wiki_target: Option<String>,
}

impl Span {
    fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            bold: false,
            italic: false,
            code: false,
            strike: false,
            link: None,
            wiki_target: None,
        }
    }
}

/// หนึ่งบรรทัดบนหน้า preview (1 บรรทัด = 1 บล็อก ตามกติกาของ vault)
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Heading {
        level: u8,
        spans: Vec<Span>,
    },
    Paragraph(Vec<Span>),
    Bullet {
        depth: usize,
        spans: Vec<Span>,
    },
    Ordered {
        depth: usize,
        number: u32,
        spans: Vec<Span>,
    },
    Task {
        checked: bool,
        spans: Vec<Span>,
    },
    Code {
        language: Option<String>,
        text: String,
    },
    Quote(Vec<Span>),
    Table {
        header: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    /// สื่อในเนื้อหา (รูป/ไฟล์/วิดีโอ/ลิงก์ฝัง) — เก็บ "ชนิด" ไม่เก็บเอโมจิ
    /// เพื่อให้แอปเลือกไอคอนเองได้ (UI ไม่ใช้เอโมจิ)
    Media {
        kind: MediaKind,
        label: String,
    },
    Callout {
        icon: Option<String>,
        color: Option<String>,
        lines: Vec<Line>,
    },
    Rule,
    /// ตาราง base ที่ฝังในโน้ต
    Base(BaseEmbed),
}

/// ที่มาของตาราง base ที่ฝังในโน้ต
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BaseEmbed {
    /// `![[ชื่อ.base]]` หรือ `![[ชื่อ.base#วิว]]`
    File {
        target: String,
        view: Option<String>,
    },
    /// บล็อกโค้ดภาษา `base`: YAML ของ base อยู่ในโน้ตเอง
    Inline(String),
}

/// ย่อหน้าที่มีแค่ `![[x.base]]`
fn base_embed(spans: &[Span]) -> Option<BaseEmbed> {
    let [bang, link] = spans else {
        return None;
    };
    if bang.text.trim() != "!" {
        return None;
    }
    let wiki = link.wiki_target.as_deref()?;
    let (target, view) = match wiki.split_once('#') {
        Some((target, view)) => (target, Some(view.to_owned())),
        None => (wiki, None),
    };
    target
        .to_ascii_lowercase()
        .ends_with(".base")
        .then(|| BaseEmbed::File {
            target: target.to_owned(),
            view,
        })
}

/// ชนิดของสื่อในเนื้อหา — แอปแมปเป็นไอคอน Fluent (outline) เอง
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    File,
    Video,
    Link,
}

impl Line {
    /// ข้อความล้วนของบรรทัด (ใช้ทดสอบ/คัดลอก)
    pub fn text(&self) -> String {
        match self {
            Self::Heading { spans, .. }
            | Self::Paragraph(spans)
            | Self::Quote(spans)
            | Self::Bullet { spans, .. }
            | Self::Ordered { spans, .. }
            | Self::Task { spans, .. } => join_spans(spans),
            Self::Code { text, .. } => text.clone(),
            Self::Media { label, .. } => label.clone(),
            Self::Table { header, rows } => {
                let mut out = header.join(" | ");
                for row in rows {
                    out.push('\n');
                    out.push_str(&row.join(" | "));
                }
                out
            }
            Self::Callout { lines, .. } => {
                lines.iter().map(Line::text).collect::<Vec<_>>().join("\n")
            }
            Self::Rule => String::new(),
            Self::Base(BaseEmbed::File { target, .. }) => target.clone(),
            Self::Base(BaseEmbed::Inline(source)) => source.clone(),
        }
    }
}

fn join_spans(spans: &[Span]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

/// แปลงข้อความ markdown เป็นบรรทัดสำหรับวาด — error เป็นข้อความที่แสดงให้ผู้ใช้เห็นได้
pub fn lines(source: &str) -> Result<Vec<Line>, String> {
    let document = NotionMarkdownConverter::from_platform(source.to_owned())
        .map_err(|error| error.to_string())?;
    Ok(from_document(&document))
}

/// แปลง IR เป็น view model (ไม่มี GPUI อยู่ในนี้ จึงเทสต์ได้ตรง ๆ)
pub fn from_document(document: &UniversalDocument) -> Vec<Line> {
    let mut out = Vec::new();
    push_blocks(&document.blocks, 0, &mut out);
    out
}

/// แยก "บรรทัดแรก" ของ list item ออกจากบล็อกย่อยที่เหลือ
///
/// Keeping child blocks matters: รายการที่มีหลายบล็อก (ย่อหน้า + nested list)
/// ต้องไม่ถูกตัดทิ้ง — คืน spans ของบรรทัดแรกกับบล็อกที่เหลือไว้ต่อท้าย
fn split_item(rows: Vec<Line>) -> (Vec<Span>, Vec<Line>) {
    let mut iter = rows.into_iter();
    let mut spans = Vec::new();
    if let Some(first) = iter.next() {
        match first {
            Line::Paragraph(items) | Line::Quote(items) => spans = items,
            other => spans = vec![Span::plain(other.text())],
        }
    }
    (spans, iter.collect())
}

/// ความลึกสูงสุดที่ preview จะ recurse — เกินกว่านี้ flatten เป็นข้อความบรรทัดเดียว
///
/// IR อาจมาจาก import (docx/pdf) ที่มี block ซ้อนลึกไม่จำกัด จึงต้องมีเพดาน
/// เพื่อไม่ให้ stack overflow ตอนวาด
const MAX_PREVIEW_DEPTH: usize = 32;

fn push_blocks(blocks: &[UniversalBlock], depth: usize, out: &mut Vec<Line>) {
    if depth > MAX_PREVIEW_DEPTH {
        let text = blocks
            .iter()
            .map(plain_text_of)
            .filter(|line| !line.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if !text.trim().is_empty() {
            out.push(Line::Paragraph(vec![Span::plain(text)]));
        }
        return;
    }
    for block in blocks {
        match block {
            UniversalBlock::Heading { level, content, .. } => out.push(Line::Heading {
                level: *level,
                spans: spans(content),
            }),
            UniversalBlock::Paragraph { content, .. } => {
                // ย่อหน้าว่างใน IR = บรรทัดว่าง ไม่ต้องวาดอะไร
                if !content.is_empty() {
                    let spans = spans(content);
                    out.push(match base_embed(&spans) {
                        Some(embed) => Line::Base(embed),
                        None => Line::Paragraph(spans),
                    });
                }
            }
            UniversalBlock::CodeBlock {
                language, content, ..
            } => out.push(match language.as_deref() {
                Some("base") => Line::Base(BaseEmbed::Inline(content.clone())),
                _ => Line::Code {
                    language: language.clone(),
                    text: content.clone(),
                },
            }),
            UniversalBlock::Quote { content, .. } => {
                let mut inner = Vec::new();
                push_blocks(content, depth, &mut inner);
                for line in inner {
                    out.push(Line::Quote(match line {
                        Line::Paragraph(spans) | Line::Quote(spans) => spans,
                        other => vec![Span::plain(other.text())],
                    }));
                }
            }
            UniversalBlock::BulletList { items, .. } => {
                for item in items {
                    let mut rows = Vec::new();
                    push_blocks(&item.content, depth + 1, &mut rows);
                    let (spans, rest) = split_item(rows);
                    out.push(Line::Bullet { depth, spans });
                    out.extend(rest);
                }
            }
            UniversalBlock::OrderedList { items, start, .. } => {
                for (index, item) in items.iter().enumerate() {
                    let mut rows = Vec::new();
                    push_blocks(&item.content, depth + 1, &mut rows);
                    let (spans, rest) = split_item(rows);
                    out.push(Line::Ordered {
                        depth,
                        number: start + index as u32,
                        spans,
                    });
                    out.extend(rest);
                }
            }
            UniversalBlock::TaskList { items, .. } => {
                for item in items {
                    let mut rows = Vec::new();
                    push_blocks(&item.content, depth + 1, &mut rows);
                    let (spans, rest) = split_item(rows);
                    out.push(Line::Task {
                        checked: item.checked,
                        spans,
                    });
                    out.extend(rest);
                }
            }
            UniversalBlock::Table { rows, header, .. } => {
                // รับทั้งสองสำเนียง: GFM เก็บหัวใน `header`, HTML/Lark เก็บเป็นแถว Header
                let (header_cells, body) = doc::ir::table::split_header(rows, header);
                out.push(Line::Table {
                    header: cells(&header_cells),
                    rows: body.iter().map(|row| cells(&row.cells)).collect(),
                })
            }
            UniversalBlock::Callout {
                icon,
                color,
                content,
                ..
            } => {
                let mut inner = Vec::new();
                push_blocks(content, depth, &mut inner);
                out.push(Line::Callout {
                    icon: icon.clone(),
                    color: color.clone(),
                    lines: inner.into_iter().map(strip_markup_wrappers).collect(),
                });
            }
            UniversalBlock::Toggle {
                summary, content, ..
            } => {
                out.push(Line::Paragraph(spans(summary)));
                push_blocks(content, depth, out);
            }
            UniversalBlock::Columns { columns, .. } => {
                for column in columns {
                    push_blocks(column, depth, out);
                }
            }
            UniversalBlock::PageBreak => out.push(Line::Rule),
            UniversalBlock::Image { alt, src, .. } => out.push(Line::Media {
                kind: MediaKind::Image,
                label: alt.clone().unwrap_or_else(|| media_url(src)),
            }),
            UniversalBlock::File { name, src, .. } => out.push(Line::Media {
                kind: MediaKind::File,
                label: format!("{name} ({})", media_url(src)),
            }),
            UniversalBlock::Video { src, .. } => out.push(Line::Media {
                kind: MediaKind::Video,
                label: media_url(src),
            }),
            UniversalBlock::Embed { url, .. } => out.push(Line::Media {
                kind: MediaKind::Link,
                label: url.clone(),
            }),
            // ชนิดที่ยังไม่รองรับใน preview: แสดงข้อความดิบ ไม่ทิ้งข้อมูลเงียบ ๆ
            other => out.push(Line::Paragraph(vec![Span::plain(format!(
                "[{}]",
                block_name(other)
            ))])),
        }
    }
}

/// NFM เก็บแท็ก `<p>` ไว้ในข้อความ (เพื่อให้เขียนไฟล์กลับได้เป๊ะทุก byte)
/// ตอนวาดจึงถอดแท็กออก — มันเป็น markup ไม่ใช่เนื้อหา
fn strip_markup_wrappers(line: Line) -> Line {
    match line {
        Line::Paragraph(spans) => Line::Paragraph(clean_wrapped(spans)),
        Line::Quote(spans) => Line::Quote(clean_wrapped(spans)),
        other => other,
    }
}

/// ตัด `<p>` / `</p>` ที่ห่อข้อความอยู่ออก โดยคงสไตล์ของแต่ละ span ไว้
///
/// parser แยก `<p>` ออกเป็นหลาย span ("<", "p>ข้อความ", ...) จึงตัดด้วยจำนวน
/// ตัวอักษรจากหัว/ท้ายของข้อความที่ต่อกัน ไม่ใช่ replace ต่อ span
fn clean_wrapped(spans: Vec<Span>) -> Vec<Span> {
    const OPEN: &str = "<p>";
    const CLOSE: &str = "</p>";
    let joined: String = spans.iter().map(|span| span.text.as_str()).collect();
    if !joined.starts_with(OPEN) || !joined.ends_with(CLOSE) {
        return spans;
    }
    let mut budget_head = OPEN.chars().count();
    let mut budget_tail = CLOSE.chars().count();
    let mut buckets: Vec<Vec<char>> = spans.iter().map(|s| s.text.chars().collect()).collect();
    // หัว: เดินหน้า
    for bucket in buckets.iter_mut() {
        while budget_head > 0 && !bucket.is_empty() {
            bucket.remove(0);
            budget_head -= 1;
        }
    }
    // ท้าย: เดินย้อน
    for bucket in buckets.iter_mut().rev() {
        while budget_tail > 0 && !bucket.is_empty() {
            bucket.pop();
            budget_tail -= 1;
        }
    }
    spans
        .into_iter()
        .zip(buckets)
        .filter_map(|(span, chars)| {
            (!chars.is_empty()).then(|| Span {
                text: chars.into_iter().collect(),
                ..span
            })
        })
        .collect()
}

/// แยก `[[โน้ต]]` / `[[โน้ต|ชื่อที่แสดง]]` ออกจากข้อความ แล้วติด `wiki_target` ให้กดได้
///
/// converter เก็บ wikilink เป็นข้อความดิบ (เพื่อ round-trip เป๊ะ) และ parser อาจตัด
/// ข้อความเป็นหลาย span ("[", "[โน้ต", "]]") จึงต้องสแกนข้าม span พร้อมคงสไตล์เดิมไว้
fn split_wikilinks_all(spans: Vec<Span>) -> Vec<Span> {
    if !spans
        .iter()
        .map(|span| span.text.as_str())
        .collect::<String>()
        .contains("[[")
    {
        return spans;
    }
    let mut chars: Vec<char> = Vec::new();
    let mut style_of: Vec<usize> = Vec::new();
    for (index, span) in spans.iter().enumerate() {
        for ch in span.text.chars() {
            chars.push(ch);
            style_of.push(index);
        }
    }

    let flush = |out: &mut Vec<Span>, from: usize, to: usize| {
        let mut run = from;
        while run < to {
            let style = style_of[run];
            let mut run_end = run + 1;
            while run_end < to && style_of[run_end] == style {
                run_end += 1;
            }
            let text: String = chars[run..run_end].iter().collect();
            if !text.is_empty() {
                out.push(Span {
                    text,
                    ..spans[style].clone()
                });
            }
            run = run_end;
        }
    };

    let mut out: Vec<Span> = Vec::new();
    let mut plain_start = 0usize;
    let mut i = 0usize;
    while i + 1 < chars.len() {
        // วงเล็บที่อยู่ใน inline code เป็นโค้ด ไม่ใช่ลิงก์
        let in_code = |at: usize| spans[style_of[at]].code;
        if chars[i] == '[' && chars[i + 1] == '[' && !in_code(i) && !in_code(i + 1) {
            if let Some(offset) = chars[i + 2..]
                .windows(2)
                .position(|pair| pair[0] == ']' && pair[1] == ']')
            {
                let close = i + 2 + offset;
                // `[[` ก่อนถึงตรงนี้เจอ `]]` ตัวเดียวกันหมด จึงกระโดดข้ามได้ ไม่ค้นซ้ำ
                if in_code(close) || in_code(close + 1) {
                    i = close;
                    continue;
                }
                let inner: String = chars[i + 2..close].iter().collect();
                let (target, label) = match inner.split_once('|') {
                    Some((target, label)) => (target.trim().to_owned(), label.trim().to_owned()),
                    None => (inner.trim().to_owned(), inner.trim().to_owned()),
                };
                flush(&mut out, plain_start, i);
                let template = &spans[style_of[i]];
                out.push(Span {
                    text: label,
                    bold: template.bold,
                    italic: template.italic,
                    strike: template.strike,
                    code: false,
                    link: template.link.clone(),
                    wiki_target: Some(target),
                });
                i = close + 2;
                plain_start = i;
                continue;
            }
        }
        i += 1;
    }
    flush(&mut out, plain_start, chars.len());
    out
}

/// ข้อความล้วนของ block หนึ่ง (ใช้ตอน flatten ชั้นที่ลึกเกินเพดาน)
fn plain_text_of(block: &UniversalBlock) -> String {
    match block {
        UniversalBlock::Heading { content, .. } | UniversalBlock::Paragraph { content, .. } => {
            join_spans(&spans(content))
        }
        UniversalBlock::CodeBlock { content, .. } => content.clone(),
        UniversalBlock::Quote { content, .. }
        | UniversalBlock::Callout { content, .. }
        | UniversalBlock::Toggle { content, .. } => content
            .iter()
            .map(plain_text_of)
            .collect::<Vec<_>>()
            .join("\n"),
        UniversalBlock::BulletList { items, .. } | UniversalBlock::OrderedList { items, .. } => {
            items
                .iter()
                .map(|item| {
                    item.content
                        .iter()
                        .map(plain_text_of)
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        UniversalBlock::TaskList { items, .. } => items
            .iter()
            .map(|item| {
                item.content
                    .iter()
                    .map(plain_text_of)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn cells(cells: &[doc::ir::table::TableCell]) -> Vec<String> {
    cells
        .iter()
        .map(|cell| join_spans(&spans(&cell.content)))
        .collect()
}

fn media_url(source: &doc::ir::blocks::MediaSource) -> String {
    match source {
        doc::ir::blocks::MediaSource::External { url } => url.clone(),
        doc::ir::blocks::MediaSource::Uploaded { url, .. } => url.clone(),
        doc::ir::blocks::MediaSource::Base64 { mime_type, .. } => format!("({mime_type})"),
    }
}

fn block_name(block: &UniversalBlock) -> &'static str {
    match block {
        UniversalBlock::Mention { .. } => "mention",
        UniversalBlock::TableOfContents { .. } => "table of contents",
        UniversalBlock::Raw { .. } => "raw",
        _ => "block",
    }
}

fn spans(inlines: &[InlineElement]) -> Vec<Span> {
    let mut out = Vec::new();
    for inline in inlines {
        match inline {
            InlineElement::TextRun { content, style } => {
                out.push(styled(content, style.as_ref()));
            }
            InlineElement::Mention { label, target, .. } => out.push(Span::plain(format!(
                "@{}",
                label.clone().unwrap_or_else(|| target.clone())
            ))),
            InlineElement::Equation { expression, .. } => {
                out.push(Span::plain(format!("${expression}$")))
            }
            InlineElement::HardBreak => out.push(Span::plain("\n")),
            InlineElement::SoftBreak => out.push(Span::plain(" ")),
        }
    }
    split_wikilinks_all(out)
}

fn styled(text: &str, style: Option<&TextStyle>) -> Span {
    let Some(style) = style else {
        return Span::plain(text);
    };
    Span {
        text: text.to_owned(),
        bold: style.bold.unwrap_or(false),
        italic: style.italic.unwrap_or(false),
        code: style.code.unwrap_or(false),
        strike: style.strikethrough.unwrap_or(false),
        link: style.link.clone(),
        wiki_target: None,
    }
}

/// แปลง PDF (bytes) เป็นบรรทัดสำหรับวาด — ใช้ PDF adapter ใน crate `doc`
///
/// สำคัญ: preview ต้องไม่ panic ต่อไฟล์ผิดรูปแบบ — คืน error ที่ผู้ใช้เห็นได้
pub fn preview_pdf(bytes: &[u8]) -> Result<Vec<Line>, String> {
    let document =
        doc::converter::PdfAdapter::read_bytes(bytes).map_err(|error| error.to_string())?;
    Ok(from_document(&document))
}

#[cfg(test)]
mod tests {
    #[test]
    fn base_embeds_are_recognised() {
        use super::{lines, BaseEmbed, Line};
        let source = "![[x.base#Done]]\n\nsee ![[x.base]]\n\n```base\nviews: []\n```\n";
        let parsed = lines(source).unwrap();
        assert_eq!(
            parsed[0],
            Line::Base(BaseEmbed::File {
                target: "x.base".into(),
                view: Some("Done".into())
            })
        );
        assert!(matches!(parsed[1], Line::Paragraph(_)));
        assert!(matches!(parsed[2], Line::Base(BaseEmbed::Inline(_))));
    }

    use super::{lines, Line, MediaKind};

    fn text_of(line: &Line) -> String {
        line.text()
    }

    #[test]
    fn heading_and_paragraph_become_lines() {
        let parsed = lines("# หัวข้อ\n\nเนื้อหา\n").expect("parse");
        assert!(matches!(parsed[0], Line::Heading { level: 1, .. }));
        assert_eq!(text_of(&parsed[0]), "หัวข้อ");
        assert!(matches!(parsed[1], Line::Paragraph(_)));
        assert_eq!(text_of(&parsed[1]), "เนื้อหา");
    }

    #[test]
    fn frontmatter_is_not_drawn_as_text() {
        let source = "---\ntitle: โน้ต\ntags:\n  - a\n---\n\n# หัว\n";
        let parsed = lines(source).expect("parse");
        assert!(
            matches!(parsed[0], Line::Heading { level: 1, .. }),
            "frontmatter ต้องไม่กลายเป็นบรรทัดแรก: {parsed:?}"
        );
        assert!(!parsed.iter().any(|line| line.text().contains("title:")));
    }

    #[test]
    fn wikilink_is_clickable_not_shown_as_brackets() {
        let parsed = lines("ลิงก์ไป [[โน้ตอื่น]]\n").expect("parse");
        // ผู้ใช้เห็นชื่อโน้ต ไม่เห็นวงเล็บเหลี่ยม และกดได้ (wiki_target ติดมา)
        assert_eq!(text_of(&parsed[0]), "ลิงก์ไป โน้ตอื่น");
        let Line::Paragraph(spans) = &parsed[0] else {
            panic!("ต้องเป็นย่อหน้า: {parsed:?}");
        };
        assert!(spans.iter().any(|span| span.wiki_target.is_some()));
    }

    #[test]
    fn html_table_keeps_its_header_row() {
        // ตารางจาก HTML/Lark: หัวอยู่ในแถวแรก (row_type = Header) ไม่ใช่ field `header`
        let source = "<table>\n\t<tr>\n\t\t<td>ชื่อ</td>\n\t\t<td>จำนวน</td>\n\t</tr>\n\t<tr>\n\t\t<td>หนึ่ง</td>\n\t\t<td>1</td>\n\t</tr>\n</table>\n";
        let parsed = lines(source).expect("parse");
        let table = parsed
            .iter()
            .find_map(|line| match line {
                Line::Table { header, rows } => Some((header.clone(), rows.clone())),
                _ => None,
            })
            .expect("ต้องได้ตาราง");
        assert_eq!(
            table.0,
            vec!["ชื่อ".to_owned(), "จำนวน".to_owned()],
            "หัวตารางต้องไม่หาย"
        );
        assert_eq!(table.1.len(), 1, "แถวหัวต้องไม่ถูกนับเป็นข้อมูล: {table:?}");
    }

    #[test]
    fn media_blocks_carry_kind_not_emoji() {
        let parsed = lines("![ภาพประกอบ](pic.png)\n\n[เอกสาร](doc.pdf)\n").expect("parse");
        let media: Vec<_> = parsed
            .iter()
            .filter_map(|line| match line {
                Line::Media { kind, label } => Some((*kind, label.clone())),
                _ => None,
            })
            .collect();
        assert!(!media.is_empty(), "ต้องมีอย่างน้อยหนึ่ง Media: {parsed:?}");
        assert!(
            media.iter().any(|(kind, _)| *kind == MediaKind::Image),
            "รูปต้องเป็น MediaKind::Image: {media:?}"
        );
        // ห้ามมีเอโมจิในข้อความ (UI เลือกไอคอนเอง)
        for (_, label) in &media {
            assert!(
                !label.contains('🖼') && !label.contains('📎'),
                "label ต้องไม่มีเอโมจิ: {label}"
            );
        }
    }

    #[test]
    fn gfm_table_keeps_header_and_rows() {
        let parsed =
            lines("| งาน | สถานะ |\n| --- | --- |\n| a | เสร็จ |\n| b | ค้าง |\n").expect("parse");
        let Line::Table { header, rows } = &parsed[0] else {
            panic!("ต้องเป็นตาราง: {parsed:?}");
        };
        assert_eq!(header, &vec!["งาน".to_owned(), "สถานะ".to_owned()]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1], vec!["b".to_owned(), "ค้าง".to_owned()]);
    }

    #[test]
    fn callout_keeps_icon_and_inner_lines() {
        let source = "<callout icon=\"💡\" color=\"yellow_bg\">\n\t<p>ข้อความ</p>\n</callout>\n";
        let parsed = lines(source).expect("parse");
        let Line::Callout { icon, lines, .. } = &parsed[0] else {
            panic!("ต้องเป็น callout: {parsed:?}");
        };
        assert_eq!(icon.as_deref(), Some("💡"));
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text(), "ข้อความ");
    }

    #[test]
    fn task_list_keeps_checked_state() {
        let parsed = lines("- [x] ทำแล้ว\n- [ ] ยังไม่ทำ\n").expect("parse");
        assert!(matches!(parsed[0], Line::Task { checked: true, .. }));
        assert!(matches!(parsed[1], Line::Task { checked: false, .. }));
    }

    #[test]
    fn inline_styles_survive() {
        let parsed = lines("**หนา** *เอียง* `โค้ด`\n").expect("parse");
        let Line::Paragraph(spans) = &parsed[0] else {
            panic!("ต้องเป็นย่อหน้า: {parsed:?}");
        };
        assert!(spans.iter().any(|span| span.bold && span.text == "หนา"));
        assert!(spans.iter().any(|span| span.italic && span.text == "เอียง"));
        assert!(spans.iter().any(|span| span.code && span.text == "โค้ด"));
    }

    #[test]
    fn code_block_keeps_language_and_text() {
        let parsed = lines("```rust\nlet a = 1;\n```\n").expect("parse");
        let Line::Code { language, text } = &parsed[0] else {
            panic!("ต้องเป็น code block: {parsed:?}");
        };
        assert_eq!(language.as_deref(), Some("rust"));
        assert!(text.contains("let a = 1;"));
    }

    #[test]
    fn deeply_nested_blocks_do_not_recurse_forever() {
        // 40 ชั้น: เกินเพดาน 32 → ต้องได้ข้อความคืนมา ไม่ใช่ stack overflow
        let mut source = String::new();
        for level in 0..40 {
            source.push_str(&"\t".repeat(level));
            source.push_str("<callout>\n");
        }
        source.push_str(&"\t".repeat(40));
        source.push_str("<p>ลึกมาก</p>\n");
        let parsed = lines(&source).expect("parse ไฟล์ซ้อนลึกได้");
        let text = parsed
            .iter()
            .map(|line| line.text())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("ลึกมาก"), "เนื้อหาต้องไม่หาย: {text}");
    }

    #[test]
    fn ordered_list_numbering_round_trips() {
        use doc::converter::notion_markdown::NotionMarkdownConverter;
        use doc::{FromPlatform, ToPlatform};

        let source = "3. สาม\n4. สี่\n";
        let parsed = lines(source).expect("parse");
        assert!(
            matches!(parsed[0], Line::Ordered { number: 3, .. }),
            "{parsed:?}"
        );
        assert!(
            matches!(parsed[1], Line::Ordered { number: 4, .. }),
            "{parsed:?}"
        );
        let document = NotionMarkdownConverter::from_platform(source.to_owned()).expect("parse");
        let out = NotionMarkdownConverter::from_universal(&document).expect("render");
        assert_eq!(out, source, "เลขรายการต้องเขียนกลับตามจริง");
    }

    #[test]
    fn nested_children_of_list_items_are_kept() {
        let source = "- แม่\n\t- ลูก\n";
        let parsed = lines(source).expect("parse");
        let text = parsed
            .iter()
            .map(|line| line.text())
            .collect::<Vec<_>>()
            .join("|");
        assert!(text.contains("แม่"), "{text}");
        assert!(text.contains("ลูก"), "บล็อกย่อยของรายการต้องไม่หาย: {text}");
    }

    #[test]
    fn nested_children_of_ordered_items_are_kept() {
        let parsed = lines("1. แม่\n\t- ลูก\n").expect("parse");
        let text: Vec<_> = parsed.iter().map(Line::text).collect();
        assert_eq!(text, ["แม่", "ลูก"], "{parsed:?}");
    }

    #[test]
    fn wikilink_inside_inline_code_stays_code() {
        let parsed = lines("`[[x]]` และ [[y]]\n").expect("parse");
        let Line::Paragraph(spans) = &parsed[0] else {
            panic!("ต้องเป็นย่อหน้า: {parsed:?}");
        };
        assert!(
            spans
                .iter()
                .any(|s| s.code && s.text == "[[x]]" && s.wiki_target.is_none()),
            "{spans:?}"
        );
        let targets: Vec<_> = spans
            .iter()
            .filter_map(|s| s.wiki_target.as_deref())
            .collect();
        assert_eq!(targets, ["y"], "{spans:?}");
    }

    #[test]
    fn wikilink_becomes_clickable_target_with_alias_label() {
        let parsed = lines("ไป [[โปรเจกต์|โครงการแรก]] ต่อ\n").expect("parse");
        let Line::Paragraph(spans) = &parsed[0] else {
            panic!("ต้องเป็นย่อหน้า: {parsed:?}");
        };
        let wiki = spans
            .iter()
            .find(|span| span.wiki_target.is_some())
            .expect("ต้องมี wikilink");
        assert_eq!(wiki.wiki_target.as_deref(), Some("โปรเจกต์"));
        assert_eq!(wiki.text, "โครงการแรก", "แสดงชื่อที่ให้มา ไม่ใช่ target");
        let plain: String = spans
            .iter()
            .filter(|span| span.wiki_target.is_none())
            .map(|span| span.text.as_str())
            .collect();
        assert!(plain.contains("ไป") && plain.contains("ต่อ"), "{plain}");
    }

    #[test]
    fn wikilink_without_alias_shows_target() {
        let parsed = lines("[[โน้ตอื่น]]\n").expect("parse");
        let Line::Paragraph(spans) = &parsed[0] else {
            panic!("ต้องเป็นย่อหน้า: {parsed:?}");
        };
        assert_eq!(spans.len(), 1, "{spans:?}");
        assert_eq!(spans[0].text, "โน้ตอื่น");
        assert_eq!(spans[0].wiki_target.as_deref(), Some("โน้ตอื่น"));
    }
}
