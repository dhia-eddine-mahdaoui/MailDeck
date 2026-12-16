use html5gum::{DefaultEmitter, StartTag, Token, Tokenizer};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct Finding {
    pub line: usize,
    pub high: bool,
    pub id: &'static str,
    pub title: &'static str,
    pub fix: &'static str,
    pub mask: u8,
}

const ALL: u8 = 0b111111;
const CLASSIC: u8 = 1;
const GMAIL: u8 = 0b011100;
const LIMIT: usize = 100;

fn attr<'a>(tag: &'a StartTag<usize>, key: &str) -> Option<&'a str> {
    std::str::from_utf8(&tag.attributes.get(key.as_bytes())?.value.0).ok()
}

fn css<'a>(style: &'a str, key: &str) -> Option<&'a str> {
    style.split(';').rev().find_map(|part| {
        let (name, value) = part.split_once(':')?;
        (name.trim() == key).then(|| value.trim().trim_end_matches("!important").trim())
    })
}

fn pixels(value: &str) -> Option<f64> {
    let value = value.trim();
    value.strip_suffix("px").unwrap_or(value).parse().ok()
}

fn overflow(tag: &StartTag<usize>, style: &str) -> u8 {
    let mut width = css(style, "width")
        .or_else(|| attr(tag, "width"))
        .and_then(pixels)
        .unwrap_or_default();
    if let Some(max) = css(style, "max-width") {
        if max == "100%" {
            width = 0.0;
        } else if let Some(limit) = pixels(max) {
            width = width.min(limit);
        }
    }
    width = width.max(css(style, "min-width").and_then(pixels).unwrap_or_default());
    [640, 640, 640, 360, 390, 390]
        .iter()
        .enumerate()
        .fold(0, |mask, (i, viewport)| {
            mask | (u8::from(width > f64::from(*viewport)) << i)
        })
}

fn cid(s: &str) -> String {
    s.trim().trim_matches(['<', '>']).to_ascii_lowercase()
}

pub fn check(html: &str, cids: &[String]) -> Vec<Finding> {
    if html.is_empty() {
        return vec![];
    }
    let known: HashSet<_> = cids
        .iter()
        .map(|s| cid(s.trim_start_matches("cid:")))
        .collect();
    let mut high = Vec::new();
    let mut low = Vec::new();
    let mut report = |line, urgent, id, title, fix, mask| {
        let list: &mut Vec<Finding> = if urgent { &mut high } else { &mut low };
        if list.len() < LIMIT
            && !list
                .iter()
                .any(|f| f.line == line && f.id == id && f.mask == mask)
        {
            list.push(Finding {
                line,
                high: urgent,
                id,
                title,
                fix,
                mask,
            });
        }
    };
    if html.len() >= 102 * 1024 {
        report(
            1,
            true,
            "gmail-clip",
            "Gmail may clip this message",
            "Keep the delivered HTML below roughly 102 KB, including tracking markup.",
            GMAIL,
        );
    }
    let mut emitter = DefaultEmitter::<usize>::new_with_span();
    emitter.naively_switch_states(true);
    let mut preview = false;
    let mut line = 1;
    let mut offset = 0;
    let mut stylesheet = false;
    let mut vml = false;
    let mut button = None;
    for token in Tokenizer::new_with_emitter(html, emitter).flatten() {
        let (pos, tag, style) = match token {
            Token::StartTag(t) => {
                stylesheet = t.name.0 == b"style";
                let style = attr(&t, "style").unwrap_or_default().to_ascii_lowercase();
                (t.span.start, Some(t), style)
            }
            Token::EndTag(t) if t.name.0 == b"style" => {
                stylesheet = false;
                continue;
            }
            Token::String(s) if stylesheet => (
                s.span.start,
                None,
                String::from_utf8_lossy(&s.value.0).to_ascii_lowercase(),
            ),
            Token::Comment(c) => {
                let comment = String::from_utf8_lossy(&c.value.0).to_ascii_lowercase();
                vml |= comment.contains("mso") && comment.contains("<v:roundrect");
                continue;
            }
            _ => continue,
        };
        let end = pos.clamp(offset, html.len());
        let bytes = &html.as_bytes()[offset..end];
        line += bytes
            .iter()
            .enumerate()
            .filter(|&(i, &b)| {
                b == b'\n' || (b == b'\r' && html.as_bytes().get(offset + i + 1) != Some(&b'\n'))
            })
            .count();
        offset = end;
        if style.split([';', '{', '}']).any(|part| {
            matches!(
                css(part, "display"),
                Some("flex" | "inline-flex" | "grid" | "inline-grid")
            )
        }) {
            report(
                line,
                true,
                "layout",
                "Classic Outlook ignores flex and grid",
                "Provide a presentation table for essential columns and spacing.",
                CLASSIC,
            );
        }
        if style.contains("gradient(")
            || style.contains("text-shadow:")
            || style.contains("box-shadow:")
        {
            report(
                line,
                true,
                "outlook-effects",
                "Outlook may lose a gradient or shadow",
                "Check text contrast without the effect. Use a solid background on a table cell behind the caption or include the fade in the artwork.",
                3,
            );
        }
        if tag
            .as_ref()
            .is_some_and(|t| matches!(t.name.0.as_slice(), b"a" | b"div" | b"span"))
            && style.contains("background")
            && style.contains("url(")
        {
            report(
                line,
                true,
                "outlook-overlay",
                "A separate background layer can disappear",
                "If this layer darkens an image, merge the fade into the artwork or put the live caption on a solid table cell. Check the Outlook fallback test.",
                3,
            );
        }
        if style.contains("url(")
            && (style.contains("https://")
                || style.contains("http://")
                || style.split("url(").skip(1).any(|s| {
                    s.trim_start()
                        .trim_start_matches(['\'', '"'])
                        .starts_with("//")
                }))
        {
            report(
                line,
                false,
                "remote",
                "CSS loads an external asset",
                "Set a fallback color and keep essential text readable when images are blocked.",
                ALL,
            );
        }
        let Some(t) = tag else { continue };
        let name = t.name.0.as_slice();
        let get = |key| attr(&t, key).unwrap_or_default().trim();
        let class = get("class").to_ascii_lowercase();
        preview |= class.contains("preheader")
            || class.contains("preview-text")
            || get("id").to_ascii_lowercase().contains("preheader")
            || (css(&style, "display") == Some("none")
                && css(&style, "max-height").and_then(pixels) == Some(0.0));
        vml |= name == b"v:roundrect";
        let mask = overflow(&t, &style);
        if mask != 0 {
            report(
                line,
                true,
                "overflow",
                "Fixed width exceeds the reading pane",
                "Use a fluid width with a pixel max-width and remove oversized minimum widths.",
                mask,
            );
        }
        if name == b"img" {
            if attr(&t, "alt").is_none() {
                report(
                    line,
                    false,
                    "alt",
                    "Image has no alt attribute",
                    "Describe its purpose or use empty alt text for a decorative image.",
                    ALL,
                );
            }
            if get("width").is_empty() || get("height").is_empty() {
                report(
                    line,
                    false,
                    "dimensions",
                    "Image dimensions are incomplete",
                    "Set width and height attributes in pixels to reserve space before loading.",
                    ALL,
                );
            }
            if get("src").is_empty() {
                report(
                    line,
                    true,
                    "src",
                    "Image source is missing",
                    "Supply an HTTPS URL or an attached image reference.",
                    ALL,
                );
            }
        }
        for url in [get("src"), get("background"), get("poster")].map(str::to_ascii_lowercase) {
            if let Some(id) = url.strip_prefix("cid:") {
                if !known.contains(&cid(id)) {
                    report(
                        line,
                        true,
                        "cid",
                        "Embedded image attachment is missing",
                        "Match the cid reference to a Content-ID in the message attachments.",
                        ALL,
                    );
                }
            } else if url.starts_with("https://")
                || url.starts_with("http://")
                || url.starts_with("//")
            {
                report(
                    line,
                    false,
                    "remote",
                    "External asset may be blocked",
                    "Provide a text fallback and check the message with remote images disabled.",
                    ALL,
                );
            }
        }
        let href = get("href").to_ascii_lowercase();
        if name == b"a" || name == b"area" {
            if href == "#"
                || !(href.starts_with("https://")
                    || href.starts_with("mailto:")
                    || href.starts_with("tel:")
                    || href.starts_with('#'))
                || href.strip_prefix("https://").is_some_and(|s| {
                    let host = s.split(['/', '?', '#']).next().unwrap_or_default();
                    host.is_empty() || host.contains('@') || host.chars().any(char::is_whitespace)
                })
            {
                report(
                    line,
                    true,
                    "link",
                    "Check this link destination",
                    "Replace placeholders, relative or insecure links with verified absolute HTTPS URLs.",
                    ALL,
                );
            }
            if class.contains("btn")
                || class.contains("button")
                || get("role") == "button"
                || (style.contains("padding") && style.contains("background"))
            {
                button.get_or_insert(line);
            }
        }
        if matches!(
            name,
            b"script" | b"iframe" | b"object" | b"embed" | b"form" | b"button"
        ) || t.attributes.keys().any(|key| key.0.starts_with(b"on"))
            || href.starts_with("javascript:")
        {
            report(
                line,
                true,
                "active",
                "Mail clients can strip interactive content",
                "Move the interaction to a hosted page and link to it with a standard anchor.",
                ALL,
            );
        }
    }
    if let Some(n) = button.filter(|_| !vml) {
        report(
            n,
            false,
            "button",
            "Check button rendering in Classic Outlook",
            "Use a table cell with padding or add an Outlook VML fallback for rounded buttons.",
            CLASSIC,
        );
    }
    if !preview {
        report(
            1,
            false,
            "preheader",
            "No dedicated preheader detected",
            "Check the inbox preview and add a short summary before the main content if needed.",
            ALL,
        );
    }
    high.extend(low.into_iter().take(LIMIT - high.len()));
    high
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_and_source() {
        let items = check(
            "é\r\n<!-- <img> -->\r\n<table width='380'>\n<div style='DISPLAY: grid'>",
            &[],
        );
        assert!(
            items
                .iter()
                .any(|f| f.id == "overflow" && f.line == 3 && f.mask == 8)
        );
        assert!(
            items
                .iter()
                .any(|f| f.id == "layout" && f.line == 4 && f.mask == CLASSIC)
        );
        assert!(!items.iter().any(|f| f.id == "alt"));
    }

    #[test]
    fn responsive_embedded_image() {
        let html = "<img alt='' src='cid:logo' width='600' height='90' style='max-width:100%'>";
        assert!(
            check(html, &["<logo>".into()])
                .iter()
                .all(|f| f.id == "preheader")
        );
        assert!(check(html, &[]).iter().any(|f| f.id == "cid"));
    }

    #[test]
    fn prioritize_late_errors() {
        let html = "<img src='https://example.org/a'>\n".repeat(120) + "<script></script>";
        let items = check(&html, &[]);
        assert_eq!(items.len(), LIMIT);
        assert_eq!(items[0].id, "active");
    }
}
