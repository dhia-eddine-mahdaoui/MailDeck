use html5gum::{DefaultEmitter, Token, Tokenizer};

const LIMIT: usize = 64 * 1024;

fn source(raw: &str, image: bool) -> String {
    let clean = raw
        .trim()
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .replace('\\', "/");
    let (scheme, rest) = clean.split_once(':').unwrap_or(("", &clean));
    let scheme = scheme.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "" | "http" | "https") {
        return match scheme.as_str() {
            "cid" | "data" | "mailto" | "tel" => format!("{scheme}:"),
            _ => "other".into(),
        };
    }
    if scheme.is_empty() && !rest.starts_with("//") {
        return if image && !rest.contains('@') {
            rest.into()
        } else {
            "relative".into()
        };
    }
    let rest = rest.trim_start_matches('/');
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if image {
        let prefix = if scheme.is_empty() {
            "//".into()
        } else {
            format!("{scheme}://")
        };
        format!("{prefix}{host}{path}")
    } else {
        host
    }
}

// Hide generated text, comments and URL payloads before normalizing CSS whitespace.
fn css(input: &str) -> String {
    let mut chars = input.chars().peekable();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c == '/' && chars.next_if_eq(&'*').is_some() {
            while let Some(ch) = chars.next() {
                if ch == '*' && chars.next_if_eq(&'/').is_some() {
                    break;
                }
            }
            continue;
        }
        if matches!(c, '"' | '\'') || (c == '(' && out.trim_end().ends_with("url")) {
            let end = if c == '(' { ')' } else { c };
            out.push(c);
            while let Some(ch) = chars.next() {
                if ch == '\\' {
                    chars.next();
                } else if ch == end {
                    break;
                }
            }
            out.push(end);
        } else if c.is_whitespace() {
            if !out.ends_with([' ', ':', ';', '{', '}', ',']) {
                out.push(' ');
            }
        } else {
            if matches!(c, ':' | ';' | '{' | '}' | ',') && out.ends_with(' ') {
                out.pop();
            }
            out.push(c.to_ascii_lowercase());
        }
    }
    out.trim().trim_end_matches(';').into()
}

pub fn summarize(html: &str) -> String {
    let mut out = String::new();
    append(html, &mut out, false);
    out
}

fn append(html: &str, out: &mut String, nested: bool) {
    let mut emitter = DefaultEmitter::<usize>::new_with_span();
    emitter.naively_switch_states(true);
    let mut stylesheet = false;
    let mut revealed = false;
    for token in Tokenizer::new_with_emitter(html, emitter).flatten() {
        let line = match token {
            Token::StartTag(tag) => {
                stylesheet = tag.name.0 == b"style";
                let mut line = format!("<{}", String::from_utf8_lossy(&tag.name.0));
                for (key, val) in &tag.attributes {
                    let key = String::from_utf8_lossy(&key.0);
                    let raw = String::from_utf8_lossy(&val.value.0);
                    let value = match key.as_ref() {
                        "href" => source(&raw, false),
                        "src" | "background" => source(&raw, true),
                        "style" => css(&raw),
                        "width" | "height" | "align" | "valign" | "border" | "cellpadding"
                        | "cellspacing" | "bgcolor" | "colspan" | "rowspan" | "media" | "role" => {
                            raw.split_whitespace()
                                .collect::<Vec<_>>()
                                .join(" ")
                                .to_ascii_lowercase()
                        }
                        _ => continue,
                    };
                    line.push_str(&format!(" {key}={value:?}"));
                }
                line.push('>');
                line
            }
            Token::EndTag(tag) => {
                stylesheet = false;
                format!("</{}>", String::from_utf8_lossy(&tag.name.0))
            }
            Token::String(s) if stylesheet => css(&String::from_utf8_lossy(&s.value.0)),
            Token::Comment(c) if revealed && c.value.0.eq_ignore_ascii_case(b"<![endif]") => {
                revealed = false;
                "[endif]".into()
            }
            Token::Comment(c) if !nested => {
                let comment = String::from_utf8_lossy(&c.value.0);
                let Some((condition, body)) = comment.trim().split_once("]>") else {
                    continue;
                };
                let condition = condition.to_ascii_lowercase();
                if !condition.starts_with("[if") || !condition.contains("mso") {
                    continue;
                }
                let condition = condition.split_whitespace().collect::<Vec<_>>().join(" ");
                if condition.len() > 80
                    || !condition
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "[ !()|&".contains(c))
                {
                    continue;
                }
                if out.len() + condition.len() + 12 > LIMIT {
                    out.push_str("…\n");
                    break;
                }
                out.push_str(&format!("{condition}]\n"));
                if body.trim() == "<!" || body.trim().is_empty() {
                    revealed = true;
                    continue;
                }
                append(body, out, true);
                if out.ends_with("…\n") {
                    break;
                }
                "[endif]".into()
            }
            _ => continue,
        };
        if line.is_empty() {
            continue;
        }
        if out.len() + line.len() + 5 > LIMIT {
            out.push_str("…\n");
            break;
        }
        out.push_str(&line);
        out.push('\n');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_copy_and_tracking() {
        let result = summarize(
            r#"<a href="https://secret@EXAMPLE.org/secret?q=secret">secret</a>
            <img src="//secret@cdn.example.org/logo.png?q=secret#secret" alt="secret">
            <style>p { background: URL(secret); content: 'secret' }</style>"#,
        );
        assert!(!result.contains("secret"));
        assert!(result.contains("example.org"));
        assert!(result.contains("//cdn.example.org/logo.png"));
        assert!(result.contains("p{background:url()"));
    }

    #[test]
    fn normalizes_conditional_markup() {
        let result =
            summarize("<!--[if MSO]><TABLE style='WIDTH: 600px;'>private</TABLE><![endif]-->");
        assert_eq!(
            result,
            "[if mso]\n<table style=\"width:600px\">\n</table>\n[endif]\n"
        );
        assert!(summarize(&"<br>".repeat(20000)).len() <= LIMIT);
    }
}
