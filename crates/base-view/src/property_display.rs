//! Display policy for links and images inside Base properties and note content.

use std::path::Path;

/// The surface on which a property value is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayMode {
    Preview,
    Edit,
    ContentEdit,
}

/// พื้นผิวที่แสดงค่า: preview แสดงลิงก์และรูป, โหมดแก้คง source เดิม
///
/// preview บอกว่าค่าไหนเป็นรูป (`DisplayValue::Image`) ส่วนจะวาดรูปหรือไม่เป็นเรื่องของแต่ละพื้นผิว:
/// ตารางไม่วาดรูป (แสดงเป็นลิงก์ชื่อไฟล์) รูปแสดงที่หน้าการ์ด
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayContext {
    pub mode: DisplayMode,
}

impl DisplayContext {
    /// พื้นผิว preview
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// context โหมด [`DisplayMode::Preview`]
    ///
    /// # Examples
    ///
    /// ```
    /// use base_view::{DisplayContext, DisplayMode};
    /// assert_eq!(DisplayContext::preview().mode, DisplayMode::Preview);
    /// ```
    pub const fn preview() -> Self {
        Self {
            mode: DisplayMode::Preview,
        }
    }
}

/// The renderer-neutral result of applying the link display policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisplayValue {
    Text(String),
    /// A clickable URL-style value. Preview renderers should underline it.
    UnderlinedUrl {
        label: String,
        href: String,
    },
    /// Multiple automatic link properties rendered as separate URL values.
    UnderlinedUrls {
        urls: Vec<String>,
    },
    /// Raw source syntax preserved for edit surfaces.
    Source(String),
    Image {
        source: String,
    },
}

impl DisplayValue {
    /// ข้อความเดียวของค่านี้ สำหรับที่ที่วาดได้แค่ตัวอักษร (ชื่อการ์ด, รายการ, kanban)
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// ป้ายของลิงก์, รายการลิงก์คั่นด้วย ` · `, path ของรูปใน vault หรือข้อความเดิม
    ///
    /// # Examples
    ///
    /// ```
    /// use base_view::{display_value, DisplayContext};
    /// assert_eq!(display_value("[[a]]", DisplayContext::preview()).text(), "a");
    /// ```
    pub fn text(&self) -> String {
        match self {
            DisplayValue::Text(text) | DisplayValue::Source(text) => text.clone(),
            DisplayValue::UnderlinedUrl { label, .. } => label.clone(),
            DisplayValue::UnderlinedUrls { urls } => urls.join(" · "),
            DisplayValue::Image { source } => source.clone(),
        }
    }
}

/// ข้อความที่ตารางแสดงของ property หนึ่ง (โหมด preview) สำหรับที่ที่วาดได้แค่ตัวอักษร
///
/// # Arguments
///
/// * `property` - ชื่อ property เช่น `related` หรือ `file.outlinks`
/// * `value` - ค่าดิบในช่องตาราง
///
/// # Returns
///
/// ข้อความเดียวกับที่ตารางแสดง (ลิงก์ไม่มีวงเล็บ)
///
/// # Examples
///
/// ```
/// assert_eq!(base_view::display_text("related", "[[notes/a|A]]"), "notes/a");
/// ```
pub fn display_text(property: &str, value: &str) -> String {
    display_property_value(property, value, DisplayContext::preview()).text()
}

/// Resolve one property/content value using the shared display rules.
///
/// Preview renders links as underlined URL-style values. Edit surfaces retain
/// the original backlink, wikilink, or full URL syntax. Images render as images
/// on every preview surface.
pub fn display_value(value: &str, context: DisplayContext) -> DisplayValue {
    let Some(target) = parse_link(value).filter(|target| !is_host_like(&target.href)) else {
        return DisplayValue::Text(value.to_owned());
    };

    if matches!(context.mode, DisplayMode::Edit | DisplayMode::ContentEdit) {
        return DisplayValue::Source(value.to_owned());
    }

    if target.is_image {
        return DisplayValue::Image {
            source: target.href,
        };
    }

    DisplayValue::UnderlinedUrl {
        label: target.href.clone(),
        href: target.href,
    }
}

/// Resolve a named property, including automatic properties containing a
/// comma-separated list of vault-relative links.
pub fn display_property_value(
    property: &str,
    value: &str,
    context: DisplayContext,
) -> DisplayValue {
    let lowered = property.to_ascii_lowercase();
    if matches!(
        lowered.as_str(),
        "file.inlinks" | "file.outlinks" | "file.embeds"
    ) {
        if !matches!(context.mode, DisplayMode::Preview) {
            return DisplayValue::Source(value.to_owned());
        }
        let items = split_link_list(value);
        if lowered == "file.embeds" {
            if let [only] = items.as_slice() {
                let target = link_target(only);
                if target.is_image && !is_host_like(&target.href) {
                    return DisplayValue::Image {
                        source: target.href,
                    };
                }
            }
        }
        if !items.is_empty() {
            return DisplayValue::UnderlinedUrls { urls: items };
        }
    }

    // Link-like properties accept backlinks, wikilinks, embeds, markdown links
    // and bare vault-relative paths. Other properties treat only image paths
    // as links so that cover/icon values render as images.
    let target = if is_link_like_property(&lowered) {
        match parse_link(value) {
            // markup ที่รู้จักแต่ชี้ host path เป็นข้อความ ไม่ retry เป็น bare path
            Some(target) => (!is_host_like(&target.href)).then_some(target),
            None => parse_relative_link(value),
        }
    } else {
        parse_image_path(value)
    };
    if let Some(target) = target {
        if matches!(context.mode, DisplayMode::Edit | DisplayMode::ContentEdit) {
            return DisplayValue::Source(value.to_owned());
        }
        if target.is_image {
            return DisplayValue::Image {
                source: target.href,
            };
        }
        return DisplayValue::UnderlinedUrl {
            label: target.href.clone(),
            href: target.href,
        };
    }
    display_value(value, context)
}

/// เป้าหมายที่เป็นรูปใน vault (ไม่ใช่ URL หรือ path ของเครื่อง) จาก `targets` ตามลำดับ
/// ใช้กับค่าใน `file.embeds` / `file.outlinks` หรือลิงก์ที่อ่านจากเนื้อหาโน้ต
pub(crate) fn image_targets<'a>(targets: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    targets
        .into_iter()
        .map(link_target)
        .filter(|target| target.is_image && !is_host_like(&target.href))
        .map(|target| target.href)
        .collect()
}

/// แยกค่า automatic link ด้วย "," (เว้นวรรคหรือไม่ก็ได้) โดยไม่ตัดชื่อที่ไม่มี "/" หรือนามสกุล
fn split_link_list(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    for part in value.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if current.is_empty() {
            current = part.to_owned();
        } else if looks_like_link(part) {
            out.push(current);
            current = part.to_owned();
        } else {
            current.push_str(", ");
            current.push_str(part);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn looks_like_link(part: &str) -> bool {
    part.contains('/') || Path::new(part).extension().is_some()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LinkTarget {
    href: String,
    is_image: bool,
}

fn parse_link(value: &str) -> Option<LinkTarget> {
    // `![[note]]` เป็น embed ของ note ไม่ใช่รูป: link_target นับรูปตามนามสกุลเท่านั้น
    if let Some(href) = markup_href(value) {
        return Some(link_target(href));
    }
    let trimmed = value.trim();
    is_url(trimmed).then(|| link_target(trimmed))
}

/// href ดิบ (ยังไม่ตัด `/` ข้างหน้า) ของ wikilink, embed หรือ markdown link ที่เป็นค่าทั้งหมดของ `value`
fn markup_href(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    let body = match trimmed.strip_prefix('!') {
        Some(rest) if rest.starts_with('[') => rest,
        _ => trimmed,
    };
    if body.starts_with("[[") && body.ends_with("]]") {
        let inner = &body[2..body.len() - 2];
        let href = inner.split('|').next()?.split('#').next()?.trim();
        return (!href.is_empty()).then_some(href);
    }
    if body.starts_with('[') {
        return markdown_destination(body);
    }
    None
}

/// ลิงก์ใน `value` (markup หรือ path เปล่า) ชี้จากราก vault: ขึ้นต้นด้วย `/` ตัวเดียว
///
/// ลิงก์แบบนี้หาที่ราก vault เท่านั้น ไม่หาจากโฟลเดอร์ของโน้ตก่อน (`//host` ไม่นับ)
pub(crate) fn is_vault_rooted(value: &str) -> bool {
    let href = markup_href(value).unwrap_or_else(|| value.trim());
    href.starts_with('/') && !href.starts_with("//")
}

/// เป้าหมายของ link หนึ่งตัว: URL ภายนอกเป็นลิงก์เสมอ (ไม่โหลดรูปจากเน็ตและไม่ส่งไปหาใน vault)
/// ส่วน path ใน vault ตัด `/` ตัวเดียวข้างหน้า (= vault root) ให้ตรงกับ bare path
/// `//host` ไม่ตัด เพื่อให้ตัวกรอง host path ยังเห็นและปฏิเสธได้
fn link_target(href: &str) -> LinkTarget {
    if is_url(href) {
        return LinkTarget {
            href: href.to_owned(),
            is_image: false,
        };
    }
    let href = match href.strip_prefix('/') {
        Some(rest) if !rest.is_empty() && !rest.starts_with('/') => rest,
        _ => href,
    };
    LinkTarget {
        href: href.to_owned(),
        is_image: is_image_path(href),
    }
}

/// Destination of `[label](dest)`, `[label](<dest>)` or `[label](dest "title")`.
fn markdown_destination(link: &str) -> Option<&str> {
    if !link.starts_with('[') || !link.ends_with(')') {
        return None;
    }
    let open = link.find("](")?;
    let dest = link[open + 2..link.len() - 1].trim();
    let dest = match dest.strip_prefix('<') {
        Some(angled) => angled.split('>').next().unwrap_or_default(),
        None => match title_start(dest) {
            Some(index) => &dest[..index],
            None => dest,
        },
    }
    .trim();
    (!dest.is_empty()).then_some(dest)
}

/// ตำแหน่งเครื่องหมายคำพูดแรกที่ตามหลังช่องว่าง (จุดเริ่ม title) เช่น `notes/a.md "Title"`
fn title_start(raw: &str) -> Option<usize> {
    raw.char_indices()
        .find(|(index, character)| {
            matches!(character, '"' | '\'')
                && *index > 0
                && raw[..*index].ends_with(char::is_whitespace)
        })
        .map(|(index, _)| index)
}

fn parse_relative_link(value: &str) -> Option<LinkTarget> {
    let value = value.trim();
    if value.is_empty() || is_host_path(value) {
        return None;
    }
    // `/notes/a.md` = path จาก vault root ทุก OS (ยกเว้น `//host` ที่เป็น network path)
    let href = value.strip_prefix('/').unwrap_or(value);
    if href.is_empty() || href.starts_with('/') || is_host_path(href) {
        return None;
    }
    match Path::new(href)
        .extension()
        .and_then(|extension| extension.to_str())
    {
        Some(extension) => {
            let valid =
                extension.len() <= 8 && extension.chars().all(|c| c.is_ascii_alphanumeric());
            if !valid {
                return None;
            }
        }
        // ไม่มีนามสกุล: ต้องมี "/" เพื่อไม่ให้ข้อความธรรมดากลายเป็น link
        None if !href.contains('/') => return None,
        None => {}
    }
    Some(link_target(href))
}

fn parse_image_path(value: &str) -> Option<LinkTarget> {
    if is_host_like(value.trim()) {
        return None;
    }
    let target = parse_link(value)
        .filter(|target| !is_host_like(&target.href))
        .or_else(|| parse_relative_link(value))?;
    target.is_image.then_some(target)
}

/// host path หรือ vault path ที่ซ่อน host path ไว้หลัง `/` (`/C:/...`, `/~/...`)
fn is_host_like(value: &str) -> bool {
    if is_host_path(value) {
        return true;
    }
    match value.strip_prefix('/') {
        Some(rest) => !rest.starts_with('/') && is_host_path(rest),
        None => false,
    }
}

/// host path (absolute) ไม่ใช่ link ใน vault; ปฏิเสธทุก OS ให้ผลเหมือนกัน
fn is_host_path(value: &str) -> bool {
    let bytes = value.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let unc = value.starts_with("\\\\") || value.starts_with("//");
    let home = value == "~" || value.starts_with("~/") || value.starts_with("~\\");
    drive || unc || home
}

fn is_link_like_property(property: &str) -> bool {
    property.contains("link")
        || property.contains("path")
        || property.contains("related")
        || property.contains("attachment")
}

fn is_url(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("www.")
        || lower.starts_with("obsidian://")
}

/// นามสกุลที่แสดงเป็นรูปได้จริง: ตรงกับตัวถอดรหัสที่ตัววาดรูปเปิดไว้ (png, jpeg, gif, webp, bmp)
/// และ SVG ที่ GPUI วาดเอง (.avif ไม่มีตัวถอดแบบ pure Rust จึงแสดงเป็นลิงก์)
fn is_image_path(value: &str) -> bool {
    let path = value.split(['?', '#']).next().unwrap_or(value);
    ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp"]
        .iter()
        .any(|extension| {
            path.to_ascii_lowercase()
                .ends_with(&format!(".{extension}"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    // ที่ที่วาดได้แค่ตัวอักษร (ชื่อการ์ด, รายการ, kanban) ต้องได้ข้อความเดียวกับที่ตารางแสดง
    // ลิงก์ `[[notes/a|A]]` = notes/a ไม่ใช่วงเล็บดิบ, ข้อความธรรมดาคงเดิม,
    // รายการลิงก์อัตโนมัติคั่นด้วย " · " และรูปแสดงชื่อไฟล์
    #[test]
    fn display_text_matches_what_the_table_shows() {
        assert_eq!(display_text("related", "[[notes/a|A]]"), "notes/a");
        assert_eq!(display_text("status", "todo"), "todo");
        assert_eq!(display_text("file.outlinks", "a.md, b.md"), "a.md · b.md");
        assert_eq!(display_text("cover", "![[cover.png]]"), "cover.png");
    }

    #[test]
    fn preview_uses_underlined_url_for_wikilinks() {
        assert_eq!(
            display_value("[[notes/a|A]]", DisplayContext::preview()),
            DisplayValue::UnderlinedUrl {
                label: "notes/a".into(),
                href: "notes/a".into(),
            }
        );
    }

    // .avif ถอดรหัสไม่ได้ (crate image ไม่มีตัวถอด AVIF แบบ pure Rust) จึงไม่นับเป็นรูป
    // ให้แสดงเป็นลิงก์แทนช่องเตือนว่าอ่านรูปไม่ได้
    #[test]
    fn avif_is_not_shown_as_an_image() {
        assert_eq!(
            display_value("[[cover.avif]]", DisplayContext::preview()),
            DisplayValue::UnderlinedUrl {
                label: "cover.avif".into(),
                href: "cover.avif".into(),
            }
        );
    }

    #[test]
    fn edit_surfaces_preserve_wikilink_source() {
        for mode in [DisplayMode::Edit, DisplayMode::ContentEdit] {
            assert_eq!(
                display_value("[[notes/a|A]]", DisplayContext { mode }),
                DisplayValue::Source("[[notes/a|A]]".into())
            );
        }
    }

    #[test]
    // ค่าที่เป็นรูปใน property ถูกบอกว่าเป็นรูปในโหมด preview (พื้นผิวตัดสินเองว่าจะวาดหรือไม่)
    // ส่วนโหมดแก้คง source
    fn images_are_classified_as_images_in_preview() {
        assert_eq!(
            display_value("[[assets/cover.png]]", DisplayContext::preview()),
            DisplayValue::Image {
                source: "assets/cover.png".into(),
            }
        );
        assert_eq!(
            display_value(
                "[[assets/cover.png]]",
                DisplayContext {
                    mode: DisplayMode::Edit
                }
            ),
            DisplayValue::Source("[[assets/cover.png]]".into())
        );
    }

    #[test]
    fn normal_text_is_unchanged() {
        assert_eq!(
            display_value("plain text", DisplayContext::preview()),
            DisplayValue::Text("plain text".into())
        );
    }

    #[test]
    fn automatic_link_properties_are_rendered_as_separate_urls() {
        assert_eq!(
            display_property_value(
                "file.outlinks",
                "notes/a, notes/b",
                DisplayContext::preview()
            ),
            DisplayValue::UnderlinedUrls {
                urls: vec!["notes/a".into(), "notes/b".into()]
            }
        );
    }

    #[test]
    fn relative_file_links_are_links_when_the_property_is_link_like() {
        assert_eq!(
            display_property_value("related", "notes/a.md", DisplayContext::preview()),
            DisplayValue::UnderlinedUrl {
                label: "notes/a.md".into(),
                href: "notes/a.md".into(),
            }
        );
    }

    #[test]
    fn wikilink_heading_is_not_a_tag() {
        let value = "[[notes/a#section]]";
        assert_eq!(
            display_value(value, DisplayContext::preview()),
            DisplayValue::UnderlinedUrl {
                label: "notes/a".into(),
                href: "notes/a".into(),
            }
        );
    }

    #[test]
    fn paths_with_spaces_are_still_links() {
        assert_eq!(
            display_property_value("related", "notes/my note.md", DisplayContext::preview()),
            DisplayValue::UnderlinedUrl {
                label: "notes/my note.md".into(),
                href: "notes/my note.md".into(),
            }
        );
    }

    #[test]
    fn host_absolute_paths_are_not_vault_links() {
        for value in [
            "C:/Users/me/x.png",
            "C:\\Users\\me\\x.png",
            "\\\\server\\share\\x.png",
        ] {
            assert_eq!(
                display_property_value("related", value, DisplayContext::preview()),
                DisplayValue::Text(value.into()),
                "{value}"
            );
        }
    }

    #[test]
    fn markdown_links_are_links_in_preview() {
        for (value, href) in [
            // `/` นำหน้า = จาก vault root เหมือน bare path จึงตัดออกแบบเดียวกัน
            ("[Notes](/notes/a.md)", "notes/a.md"),
            ("[A](notes/a.md \"Title\")", "notes/a.md"),
            ("[A](<notes/my note.md>)", "notes/my note.md"),
        ] {
            assert_eq!(
                display_property_value("related", value, DisplayContext::preview()),
                DisplayValue::UnderlinedUrl {
                    label: href.into(),
                    href: href.into(),
                },
                "{value}"
            );
        }
    }

    #[test]
    fn markdown_images_and_embeds_are_images_in_preview() {
        for value in ["![cover](assets/cover.png)", "![[assets/cover.png]]"] {
            assert_eq!(
                display_value(value, DisplayContext::preview()),
                DisplayValue::Image {
                    source: "assets/cover.png".into()
                },
                "{value}"
            );
        }
    }

    #[test]
    fn bare_image_paths_render_as_images_regardless_of_property_name() {
        assert_eq!(
            display_property_value("cover", "assets/cover.png", DisplayContext::preview()),
            DisplayValue::Image {
                source: "assets/cover.png".into()
            }
        );
        assert_eq!(
            display_property_value("cover", "plain text", DisplayContext::preview()),
            DisplayValue::Text("plain text".into())
        );
    }

    #[test]
    fn automatic_link_lists_split_on_commas_without_space() {
        assert_eq!(
            display_property_value(
                "file.inlinks",
                "notes/a,notes/b , notes/c",
                DisplayContext::preview()
            ),
            DisplayValue::UnderlinedUrls {
                urls: vec!["notes/a".into(), "notes/b".into(), "notes/c".into()]
            }
        );
    }

    #[test]
    fn single_image_embed_is_an_image() {
        assert_eq!(
            display_property_value("file.embeds", "assets/cover.png", DisplayContext::preview()),
            DisplayValue::Image {
                source: "assets/cover.png".into()
            }
        );
        assert_eq!(
            display_property_value(
                "file.embeds",
                "assets/cover.png",
                DisplayContext {
                    mode: DisplayMode::Edit
                }
            ),
            DisplayValue::Source("assets/cover.png".into())
        );
    }

    #[test]
    fn note_embeds_are_not_images() {
        assert_eq!(
            display_value("![[notes/a]]", DisplayContext::preview()),
            DisplayValue::UnderlinedUrl {
                label: "notes/a".into(),
                href: "notes/a".into()
            }
        );
        assert_eq!(
            display_value("![clip](media/clip.mp4)", DisplayContext::preview()),
            DisplayValue::UnderlinedUrl {
                label: "media/clip.mp4".into(),
                href: "media/clip.mp4".into()
            }
        );
    }

    #[test]
    fn prose_with_a_dot_is_not_a_link() {
        assert_eq!(
            display_property_value("related", "Dr. Smith", DisplayContext::preview()),
            DisplayValue::Text("Dr. Smith".into())
        );
    }

    #[test]
    fn markdown_and_wikilink_destinations_reject_host_paths() {
        for value in [
            "[x](C:/Users/me/x.md)",
            "[[C:/Users/me/x.md]]",
            "[x](\\\\server\\share\\x.md)",
        ] {
            assert_eq!(
                display_property_value("related", value, DisplayContext::preview()),
                DisplayValue::Text(value.into()),
                "{value}"
            );
        }
    }

    #[test]
    fn vault_absolute_paths_are_links_on_every_os() {
        assert_eq!(
            display_property_value("related", "/notes/a.md", DisplayContext::preview()),
            DisplayValue::UnderlinedUrl {
                label: "notes/a.md".into(),
                href: "notes/a.md".into()
            }
        );
    }

    #[test]
    fn apostrophes_in_filenames_are_preserved() {
        assert_eq!(
            display_property_value("related", "notes/John's.md", DisplayContext::preview()),
            DisplayValue::UnderlinedUrl {
                label: "notes/John's.md".into(),
                href: "notes/John's.md".into()
            }
        );
    }

    #[test]
    fn parentheses_in_image_names_are_preserved() {
        assert_eq!(
            display_value("![x](assets/file (1).png)", DisplayContext::preview()),
            DisplayValue::Image {
                source: "assets/file (1).png".into()
            }
        );
    }

    #[test]
    fn comma_in_note_names_is_kept_in_automatic_link_lists() {
        assert_eq!(
            display_property_value("file.inlinks", "notes/a, b", DisplayContext::preview()),
            DisplayValue::UnderlinedUrls {
                urls: vec!["notes/a, b".into()]
            }
        );
    }

    #[test]
    fn backslash_home_paths_are_rejected() {
        assert_eq!(
            display_property_value("cover", "~\\cover.png", DisplayContext::preview()),
            DisplayValue::Text("~\\cover.png".into())
        );
    }

    #[test]
    fn host_paths_behind_a_leading_slash_are_not_vault_links() {
        for value in [
            "/C:/Users/me/x.png",
            "/~/cover.png",
            "[x](/C:/Users/me/x.md)",
        ] {
            assert_eq!(
                display_property_value("related", value, DisplayContext::preview()),
                DisplayValue::Text(value.into()),
                "{value}"
            );
        }
    }

    #[test]
    fn host_image_paths_do_not_become_card_images() {
        for value in ["[x](C:/Users/me/x.png)", "![x](~/cover.png)"] {
            assert_eq!(
                display_value(value, DisplayContext::preview()),
                DisplayValue::Text(value.into()),
                "{value}"
            );
            assert_eq!(
                display_property_value("cover", value, DisplayContext::preview()),
                DisplayValue::Text(value.into()),
                "{value}"
            );
        }
        assert_eq!(
            display_property_value(
                "file.embeds",
                "C:/Users/me/x.png",
                DisplayContext::preview()
            ),
            DisplayValue::UnderlinedUrls {
                urls: vec!["C:/Users/me/x.png".into()]
            }
        );
    }

    #[test]
    fn vault_rooted_images_drop_the_leading_slash() {
        let image = DisplayValue::Image {
            source: "assets/cover.png".into(),
        };
        for value in ["![cover](/assets/cover.png)", "![[/assets/cover.png]]"] {
            assert_eq!(
                display_value(value, DisplayContext::preview()),
                image,
                "{value}"
            );
        }
        assert_eq!(
            display_property_value("cover", "/assets/cover.png", DisplayContext::preview()),
            image
        );
        assert_eq!(
            display_property_value(
                "file.embeds",
                "/assets/cover.png",
                DisplayContext::preview()
            ),
            image
        );
    }

    #[test]
    fn remote_image_urls_stay_links() {
        let url = "https://example.org/cover.png";
        let link = DisplayValue::UnderlinedUrl {
            label: url.into(),
            href: url.into(),
        };
        for value in [url, "![cover](https://example.org/cover.png)"] {
            assert_eq!(
                display_value(value, DisplayContext::preview()),
                link,
                "{value}"
            );
            assert_eq!(
                display_property_value("cover", value, DisplayContext::preview()),
                link,
                "{value}"
            );
        }
        assert_eq!(
            display_property_value("file.embeds", url, DisplayContext::preview()),
            DisplayValue::UnderlinedUrls {
                urls: vec![url.into()]
            }
        );
    }

    #[test]
    fn host_paths_in_file_lists_keep_valid_targets() {
        assert_eq!(
            display_property_value(
                "file.outlinks",
                "C:/Users/me/a, Note, notes/b.md",
                DisplayContext::preview()
            ),
            DisplayValue::UnderlinedUrls {
                urls: vec!["C:/Users/me/a, Note".into(), "notes/b.md".into()]
            }
        );
    }
}
