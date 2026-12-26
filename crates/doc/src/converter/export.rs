//! Markdown → PDF writer (พื้นฐาน: heading, bullet, paragraph, ขึ้นหน้าอัตโนมัติ)
//!
//! ใช้ Helvetica/Helvetica-Bold standard font (ไม่ embed font) — เหมาะกับ Latin/ASCII
//! ไม่รองรับตาราง/รูป/formatting ซับซ้อน และ Thai จะไม่แสดงผลถ้าไม่ embed font

use crate::converter::ConverterError;

const PAGE_W: f32 = 612.0;
const PAGE_H: f32 = 792.0;
const MARGIN: f32 = 72.0;
const LINE_H: f32 = 18.0;
const FIRST_Y: f32 = PAGE_H - MARGIN;
const BOTTOM_Y: f32 = MARGIN;

struct RenderedLine {
    text: String,
    size: f32,
    bold: bool,
}

fn escape_pdf(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '(' || c == ')' || c as u32 == 92 {
            out.push(char::from(92));
        }
        out.push(c);
    }
    out
}

fn chars_for(size: f32) -> usize {
    ((PAGE_W - 2.0 * MARGIN) / (size * 0.55)).max(20.0) as usize
}

fn wrap(text: &str, max_chars: usize) -> Vec<String> {
    if text.chars().count() <= max_chars {
        return vec![text.to_string()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if word.chars().count() > max_chars {
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            let chars: Vec<char> = word.chars().collect();
            for chunk in chars.chunks(max_chars) {
                lines.push(chunk.iter().collect());
            }
            current.clear();
            continue;
        }
        if current.is_empty() {
            current = word.to_string();
        } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn render_markdown(markdown: &str) -> Vec<RenderedLine> {
    let mut out = Vec::new();
    for raw in markdown.lines() {
        let line = raw.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if let Some(stripped) = line.strip_prefix('#') {
            let level = stripped.chars().take_while(|c| *c == '#').count().min(3);
            let rest = stripped[level..].trim_start();
            if !rest.is_empty() {
                let size = if level == 1 { 20.0 } else { 15.0 };
                for wrapped in wrap(rest, chars_for(size)) {
                    out.push(RenderedLine {
                        text: wrapped,
                        size,
                        bold: true,
                    });
                }
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("- ") {
            if !rest.is_empty() {
                for wrapped in wrap(&format!("- {rest}"), chars_for(12.0)) {
                    out.push(RenderedLine {
                        text: wrapped,
                        size: 12.0,
                        bold: false,
                    });
                }
                continue;
            }
        }
        for wrapped in wrap(line, chars_for(12.0)) {
            out.push(RenderedLine {
                text: wrapped,
                size: 12.0,
                bold: false,
            });
        }
    }
    out
}

fn content_body(lines: &[RenderedLine]) -> Vec<u8> {
    let mut out = String::new();
    let mut y = FIRST_Y;
    for line in lines {
        if y < BOTTOM_Y {
            break;
        }
        let font = if line.bold { "F2" } else { "F1" };
        out.push_str(&format!(
            "BT /{font} {} Tf 1 0 0 1 72 {} Tm ({}) Tj ET\n",
            line.size,
            y,
            escape_pdf(&line.text)
        ));
        y -= LINE_H;
    }
    out.into_bytes()
}

fn push_object(body: &str, out: &mut String, offsets: &mut Vec<u64>, next_id: &mut u32) {
    offsets.push(out.len() as u64);
    out.push_str(&format!("{} 0 obj\n{}\nendobj\n", *next_id, body));
    *next_id += 1;
}

/// แปลง markdown เป็น PDF (bytes) — heading, bullet, paragraph, ขึ้นหน้าอัตโนมัติ
pub fn markdown_to_pdf(markdown: &str) -> Result<Vec<u8>, ConverterError> {
    let rendered = render_markdown(markdown);
    if rendered.is_empty() {
        return Err(ConverterError::InvalidData("markdown ว่างเปล่า".to_string()));
    }
    if rendered.iter().any(|line| !line.text.is_ascii()) {
        return Err(ConverterError::InvalidData(
            "export PDF รับเฉพาะ ASCII ได้ตอนนี้ (Thai/อักขระนอก ASCII ต้องใช้ font ที่ embed แล้ว)"
                .to_string(),
        ));
    }

    let mut pages: Vec<Vec<RenderedLine>> = Vec::new();
    let mut current: Vec<RenderedLine> = Vec::new();
    let mut y = FIRST_Y;
    for line in rendered {
        if y - LINE_H < BOTTOM_Y && !current.is_empty() {
            pages.push(std::mem::take(&mut current));
            y = FIRST_Y;
        }
        current.push(line);
        y -= LINE_H;
    }
    if !current.is_empty() {
        pages.push(current);
    }

    let page_ids: Vec<u32> = (0..pages.len()).map(|i| 5 + (i as u32) * 2).collect();
    let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();

    let mut out = String::from("%PDF-1.4\n");
    let mut offsets: Vec<u64> = Vec::new();
    let mut next_id: u32 = 1;

    push_object(
        "<< /Type /Catalog /Pages 2 0 R >>",
        &mut out,
        &mut offsets,
        &mut next_id,
    );
    push_object(
        &format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            pages.len()
        ),
        &mut out,
        &mut offsets,
        &mut next_id,
    );
    push_object(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        &mut out,
        &mut offsets,
        &mut next_id,
    );
    push_object(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>",
        &mut out,
        &mut offsets,
        &mut next_id,
    );

    for (i, page_lines) in pages.iter().enumerate() {
        let page_id = page_ids[i];
        let content_id = page_id + 1;
        let content = String::from_utf8_lossy(&content_body(page_lines)).into_owned();
        push_object(
            &format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_id} 0 R >>"
            ),
            &mut out,
            &mut offsets,
            &mut next_id,
        );
        push_object(
            &format!(
                "<< /Length {} >>\nstream\n{}\nendstream",
                content.len(),
                content
            ),
            &mut out,
            &mut offsets,
            &mut next_id,
        );
    }

    let xref_pos = out.len() as u64;
    out.push_str(&format!("xref\n0 {}\n", offsets.len() + 1));
    out.push_str("0000000000 65535 f \n");
    for off in &offsets {
        out.push_str(&format!("{:010} 00000 n \n", off));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
        offsets.len() + 1,
        xref_pos
    ));

    Ok(out.into_bytes())
}
