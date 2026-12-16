//! Display policy for links and images inside Base properties and note content.

/// The surface on which a property value is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayMode {
    Preview,
    Edit,
    ContentEdit,
}

/// Context that controls whether an image link may become an image element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayContext {
    pub mode: DisplayMode,
    pub card: bool,
    pub open_file: bool,
}

impl DisplayContext {
    pub const fn preview() -> Self {
        Self {
            mode: DisplayMode::Preview,
            card: false,
            open_file: false,
        }
    }

    pub const fn preview_card() -> Self {
        Self {
            mode: DisplayMode::Preview,
            card: true,
            open_file: false,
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

/// Resolve one property/content value using the shared display rules.
///
/// Preview renders links as underlined URL-style values. Edit surfaces retain
/// the original backlink, wikilink, or full URL syntax. Images are rendered
/// only in cards or when the linked file itself is open.
pub fn display_value(value: &str, context: DisplayContext) -> DisplayValue {
    let Some(target) = parse_link(value) else {
        return DisplayValue::Text(value.to_owned());
    };

    if matches!(context.mode, DisplayMode::Edit | DisplayMode::ContentEdit) {
        return DisplayValue::Source(value.to_owned());
    }

    if target.is_image && (context.card || context.open_file) {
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
        let urls = value
            .split(", ")
            .filter(|item| !item.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        if !urls.is_empty() {
            return DisplayValue::UnderlinedUrls { urls };
        }
    }

    if is_link_like_property(&lowered) {
        if let Some(target) = parse_link(value).or_else(|| parse_relative_link(value)) {
            if matches!(context.mode, DisplayMode::Edit | DisplayMode::ContentEdit) {
                return DisplayValue::Source(value.to_owned());
            }
            if target.is_image && (context.card || context.open_file) {
                return DisplayValue::Image {
                    source: target.href,
                };
            }
            return DisplayValue::UnderlinedUrl {
                label: target.href.clone(),
                href: target.href,
            };
        }
    }
    display_value(value, context)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LinkTarget {
    href: String,
    is_image: bool,
}

fn parse_link(value: &str) -> Option<LinkTarget> {
    let trimmed = value.trim();
    if trimmed.starts_with("[[") && trimmed.ends_with("]]") {
        let inner = &trimmed[2..trimmed.len() - 2];
        let href = inner.split('|').next()?.split('#').next()?.trim();
        return (!href.is_empty()).then(|| LinkTarget {
            href: href.to_owned(),
            is_image: is_image_path(href),
        });
    }
    if trimmed.starts_with("![") && trimmed.contains("](") && trimmed.ends_with(')') {
        let href = trimmed.split("](").nth(1)?.trim_end_matches(')');
        return (!href.is_empty()).then(|| LinkTarget {
            href: href.to_owned(),
            is_image: is_image_path(href),
        });
    }
    if is_url(trimmed) {
        return Some(LinkTarget {
            href: trimmed.to_owned(),
            is_image: is_image_path(trimmed),
        });
    }
    None
}

fn parse_relative_link(value: &str) -> Option<LinkTarget> {
    let value = value.trim();
    let path = std::path::Path::new(value);
    if value.is_empty()
        || value.contains(char::is_whitespace)
        || path.is_absolute()
        || (!value.contains('/') && path.extension().is_none())
    {
        return None;
    }
    Some(LinkTarget {
        href: value.to_owned(),
        is_image: is_image_path(value),
    })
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

fn is_image_path(value: &str) -> bool {
    let path = value.split(['?', '#']).next().unwrap_or(value);
    ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif"]
        .iter()
        .any(|extension| {
            path.to_ascii_lowercase()
                .ends_with(&format!(".{extension}"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn edit_surfaces_preserve_wikilink_source() {
        for mode in [DisplayMode::Edit, DisplayMode::ContentEdit] {
            assert_eq!(
                display_value(
                    "[[notes/a|A]]",
                    DisplayContext {
                        mode,
                        card: false,
                        open_file: false,
                    }
                ),
                DisplayValue::Source("[[notes/a|A]]".into())
            );
        }
    }

    #[test]
    fn images_are_not_rendered_outside_cards_or_open_file() {
        assert_eq!(
            display_value("[[assets/cover.png]]", DisplayContext::preview()),
            DisplayValue::UnderlinedUrl {
                label: "assets/cover.png".into(),
                href: "assets/cover.png".into(),
            }
        );
        assert_eq!(
            display_value("[[assets/cover.png]]", DisplayContext::preview_card()),
            DisplayValue::Image {
                source: "assets/cover.png".into(),
            }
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
}
