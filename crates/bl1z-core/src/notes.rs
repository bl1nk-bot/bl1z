//! ความสามารถของโน้ต Markdown: หัวข้อ งาน แท็ก การแทรกข้อความ โน้ตประจำวัน เทมเพลต
//!
//! ทำงานกับข้อความดิบของไฟล์ เพื่อให้เลขบรรทัดตรงกับไฟล์จริงและไม่จัดรูปเนื้อหาของผู้ใช้ใหม่

use crate::document_store::{PropertyValue, frontmatter_bounds};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// โฟลเดอร์เทมเพลตใน vault
pub const TEMPLATE_DIR: &str = "Templates";

/// หัวข้อหนึ่งบรรทัด
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// เลขบรรทัดในไฟล์ เริ่มที่ 1
    pub line: usize,
    /// ระดับ 1–6
    pub level: usize,
    /// ข้อความหัวข้อ
    pub title: String,
}

/// งาน (`- [ ] ...`) หนึ่งบรรทัด
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// เลขบรรทัดในไฟล์ เริ่มที่ 1
    pub line: usize,
    /// อักขระในวงเล็บ: เว้นวรรค = ยังไม่เสร็จ, `x` = เสร็จ
    pub status: char,
    /// ข้อความงาน
    pub text: String,
}

impl Task {
    /// งานนี้เสร็จแล้วหรือไม่
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// `true` เมื่อสถานะเป็น `x` หรือ `X`
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(bl1z_core::notes::tasks("- [x] a")[0].is_done());
    /// ```
    pub fn is_done(&self) -> bool {
        matches!(self.status, 'x' | 'X')
    }
}

/// บรรทัดเนื้อหาพร้อมเลขบรรทัด ข้าม frontmatter และ code fence
fn content_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let body_start = frontmatter_bounds(text).map_or(0, |(_, _, end)| end);
    let skipped = text[..body_start].lines().count();
    let mut fence: Option<&str> = None;
    text[body_start..]
        .lines()
        .enumerate()
        .filter_map(move |(index, line)| {
            let trimmed = line.trim_start();
            if let Some(open) = fence {
                if trimmed.starts_with(open) {
                    fence = None;
                }
                return None;
            }
            if let Some(open) = ["```", "~~~"].into_iter().find(|f| trimmed.starts_with(f)) {
                fence = Some(open);
                return None;
            }
            Some((skipped + index + 1, line))
        })
}

fn heading_of(line: &str) -> Option<(usize, &str)> {
    let level = line.len() - line.trim_start_matches('#').len();
    let title = line[level..].strip_prefix(' ')?;
    (1..=6).contains(&level).then(|| (level, title.trim()))
}

/// หัวข้อทั้งหมดของโน้ต
///
/// # Arguments
///
/// * `text` - เนื้อหาทั้งไฟล์
///
/// # Returns
///
/// หัวข้อตามลำดับในไฟล์
///
/// # Examples
///
/// ```
/// let all = bl1z_core::notes::headings("# A\n```\n# no\n```\n## B\n");
/// assert_eq!((all.len(), all[1].line, all[1].level), (2, 5, 2));
/// ```
pub fn headings(text: &str) -> Vec<Heading> {
    content_lines(text)
        .filter_map(|(line, raw)| {
            let (level, title) = heading_of(raw)?;
            Some(Heading {
                line,
                level,
                title: title.to_owned(),
            })
        })
        .collect()
}

/// ตำแหน่ง byte ของอักขระสถานะในบรรทัดงาน
fn status_offset(line: &str) -> Option<(usize, char)> {
    let trimmed = line.trim_start();
    let after_marker = trimmed
        .strip_prefix(['-', '*', '+'])
        .or_else(|| {
            let rest = trimmed.trim_start_matches(|c: char| c.is_ascii_digit());
            (rest.len() < trimmed.len())
                .then(|| rest.strip_prefix(['.', ')']))
                .flatten()
        })?
        .strip_prefix(" [")?;
    let mut chars = after_marker.chars();
    let status = chars.next()?;
    let tail = chars.as_str().strip_prefix(']')?;
    (tail.is_empty() || tail.starts_with(' ')).then(|| (line.len() - after_marker.len(), status))
}

/// งานทั้งหมดของโน้ต
///
/// # Arguments
///
/// * `text` - เนื้อหาทั้งไฟล์
///
/// # Returns
///
/// งานตามลำดับในไฟล์
///
/// # Examples
///
/// ```
/// let all = bl1z_core::notes::tasks("- [ ] buy\n1. [x] done\n- [link](u)\n");
/// assert_eq!(all.len(), 2);
/// assert_eq!(all[0].text, "buy");
/// ```
pub fn tasks(text: &str) -> Vec<Task> {
    content_lines(text)
        .filter_map(|(line, raw)| {
            let (at, status) = status_offset(raw)?;
            Some(Task {
                line,
                status,
                text: raw[at + status.len_utf8() + 1..].trim().to_owned(),
            })
        })
        .collect()
}

/// เปลี่ยนสถานะของงานที่บรรทัด `line`
///
/// # Arguments
///
/// * `text` - เนื้อหาทั้งไฟล์
/// * `line` - เลขบรรทัด เริ่มที่ 1
/// * `status` - อักขระสถานะใหม่
///
/// # Returns
///
/// เนื้อหาใหม่ (ส่วนอื่นเหมือนเดิมทุก byte) หรือ `None` เมื่อบรรทัดนั้นไม่ใช่งาน
///
/// # Examples
///
/// ```
/// let out = bl1z_core::notes::set_task("- [ ] a\r\n", 1, 'x').unwrap();
/// assert_eq!(out, "- [x] a\r\n");
/// ```
pub fn set_task(text: &str, line: usize, status: char) -> Option<String> {
    let old = tasks(text).into_iter().find(|task| task.line == line)?;
    let start: usize = text
        .split_inclusive('\n')
        .take(line - 1)
        .map(str::len)
        .sum();
    let (at, _) = status_offset(text[start..].lines().next()?)?;
    let mut out = text.to_owned();
    out.replace_range(
        start + at..start + at + old.status.len_utf8(),
        &status.to_string(),
    );
    Some(out)
}

// อักขระนอก ASCII นับเป็นส่วนของแท็กทั้งหมด เพราะวรรณยุกต์ไทยไม่ใช่ alphanumeric
fn is_tag_char(c: char) -> bool {
    !c.is_whitespace() && (!c.is_ascii() || c.is_ascii_alphanumeric() || "_-/".contains(c))
}

/// แท็กของโน้ต ทั้งใน frontmatter (`tags`) และ `#tag` ในเนื้อหา
///
/// # Arguments
///
/// * `text` - เนื้อหาทั้งไฟล์
/// * `frontmatter` - property ของโน้ต
///
/// # Returns
///
/// ชื่อแท็กไม่มี `#` หนึ่งรายการต่อการพบหนึ่งครั้ง
///
/// # Examples
///
/// ```
/// let found = bl1z_core::notes::tags("a #งาน/ด่วน `#no` x#no #1", &Default::default());
/// assert_eq!(found, ["งาน/ด่วน"]);
/// ```
pub fn tags(text: &str, frontmatter: &BTreeMap<String, PropertyValue>) -> Vec<String> {
    let mut found = Vec::new();
    for key in ["tags", "tag"] {
        let values = match frontmatter.get(key) {
            Some(PropertyValue::Sequence(values)) => values.iter().collect(),
            Some(value) => vec![value],
            None => Vec::new(),
        };
        found.extend(
            values
                .into_iter()
                .filter_map(PropertyValue::as_str)
                .flat_map(|value| value.split([',', ' ']))
                .map(|tag| tag.trim_start_matches('#').to_owned())
                .filter(|tag| !tag.is_empty()),
        );
    }
    for (_, line) in content_lines(text) {
        // ส่วนคี่หลังแยกด้วย backtick คือ inline code
        for part in line.split('`').step_by(2) {
            for word in part.split_whitespace() {
                let Some(rest) = word.strip_prefix('#') else {
                    continue;
                };
                let tag: String = rest.chars().take_while(|&c| is_tag_char(c)).collect();
                if tag.chars().any(|c| !c.is_ascii_digit()) {
                    found.push(tag);
                }
            }
        }
    }
    found
}

/// แทรกข้อความท้ายหรือต้นโน้ต (หรือภายในหัวข้อ)
///
/// ต้นโน้ต = หลัง frontmatter; ภายในหัวข้อ = ต้นหรือท้ายส่วนของหัวข้อนั้น
///
/// # Arguments
///
/// * `text` - เนื้อหาเดิม
/// * `content` - ข้อความที่จะแทรก
/// * `heading` - หัวข้อเป้าหมาย
/// * `prepend` - แทรกที่ต้นแทนท้าย
/// * `inline` - ไม่เติมบรรทัดใหม่
///
/// # Returns
///
/// เนื้อหาใหม่ หรือ `None` เมื่อไม่พบหัวข้อ
///
/// # Examples
///
/// ```
/// use bl1z_core::notes::insert;
/// assert_eq!(insert("a", "b", None, false, false).unwrap(), "a\nb\n");
/// assert_eq!(insert("# T\nx\n\n# U\n", "y", Some("T"), false, false).unwrap(), "# T\nx\ny\n\n# U\n");
/// ```
pub fn insert(
    text: &str,
    content: &str,
    heading: Option<&str>,
    prepend: bool,
    inline: bool,
) -> Option<String> {
    let offset_of_line = |line: usize| -> usize {
        text.split_inclusive('\n')
            .take(line - 1)
            .map(str::len)
            .sum()
    };
    let (start, end) = match heading {
        None => (
            frontmatter_bounds(text).map_or(0, |(_, _, end)| end),
            text.len(),
        ),
        Some(name) => {
            let all = headings(text);
            let index = all.iter().position(|h| h.title == name)?;
            let end = all[index + 1..]
                .iter()
                .find(|h| h.level <= all[index].level)
                .map_or(text.len(), |h| offset_of_line(h.line));
            (offset_of_line(all[index].line + 1), end)
        }
    };
    let mut at = if prepend {
        start
    } else if heading.is_some() {
        // แทรกก่อนบรรทัดว่างท้ายส่วน
        let section = &text[start..end];
        let kept = section.trim_end().len();
        start + section[kept..].find('\n').map_or(kept, |n| kept + n + 1)
    } else {
        end
    };
    // inline ท้ายส่วนต้องต่อท้ายบรรทัดสุดท้าย ไม่ใช่ขึ้นบรรทัดใหม่
    if inline && !prepend {
        let head = &text[..at];
        let line = head.strip_suffix('\n').unwrap_or(head);
        at = line.strip_suffix('\r').unwrap_or(line).len();
    }
    let mut out = text[..at].to_owned();
    if !inline && !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(content);
    if !inline {
        out.push('\n');
    }
    out.push_str(&text[at..]);
    Some(out)
}

/// หาไฟล์จากชื่อแบบ wikilink: path ตรงตัวก่อน ไม่พบจึงเทียบชื่อไฟล์ (ไม่ต้องใส่ `.md`)
///
/// # Arguments
///
/// * `files` - path ทั้งหมดใน vault
/// * `name` - ชื่อหรือ path
///
/// # Returns
///
/// ไฟล์ที่ตรงทั้งหมด (มากกว่าหนึ่ง = ชื่อกำกวม)
///
/// # Examples
///
/// ```
/// let files = ["a/x.md".into(), "b/x.md".into()];
/// assert_eq!(bl1z_core::notes::resolve(&files, "x").len(), 2);
/// assert_eq!(bl1z_core::notes::resolve(&files, "b/x").len(), 1);
/// ```
pub fn resolve<'a>(files: &'a [PathBuf], name: &str) -> Vec<&'a PathBuf> {
    let wanted = name.trim().trim_end_matches(".md");
    let without_extension = |path: &Path| {
        let full = path.to_string_lossy().replace('\\', "/");
        full.trim_end_matches(".md").to_owned()
    };
    let exact: Vec<_> = files
        .iter()
        .filter(|path| without_extension(path) == wanted)
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    files
        .iter()
        .filter(|path| path.file_stem().is_some_and(|stem| stem == wanted))
        .collect()
}

/// path ของโน้ตประจำวันนี้ (เวลาเครื่อง) ที่รากของ vault
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// `YYYY-MM-DD.md`
///
/// # Examples
///
/// ```
/// assert_eq!(bl1z_core::notes::daily_path().extension().unwrap(), "md");
/// ```
pub fn daily_path() -> PathBuf {
    PathBuf::from(format!("{}.md", jiff::ZonedDateTime::now().date()))
}

/// แทนตัวแปร `{{date}}`, `{{time}}`, `{{title}}` ในเทมเพลต
///
/// # Arguments
///
/// * `template` - เนื้อหาเทมเพลต
/// * `title` - ชื่อโน้ต
///
/// # Returns
///
/// เนื้อหาที่แทนค่าแล้ว
///
/// # Examples
///
/// ```
/// assert_eq!(bl1z_core::notes::render_template("# {{title}}", "A"), "# A");
/// ```
pub fn render_template(template: &str, title: &str) -> String {
    let now = jiff::ZonedDateTime::now();
    template
        .replace("{{date}}", &now.date().to_string())
        .replace("{{time}}", &now.strftime("%H:%M").to_string())
        .replace("{{title}}", title)
}
