//! Small, bounded subset of newsletter CSS. No imports or resource loading.
const MAX_BYTES: usize = 512 * 1024;
const MAX_RULES: usize = 512;

#[derive(Default)]
pub struct Rules(Vec<Rule>);

struct Rule {
    max_width: f32,
    selectors: Vec<String>,
    properties: Vec<(String, String)>,
}

impl Rules {
    pub fn parse(html: &str) -> Self {
        let mut rules = Self::default();
        let mut end = html.len().min(MAX_BYTES);
        while !html.is_char_boundary(end) {
            end -= 1;
        }
        let lower = html[..end].to_ascii_lowercase();
        let mut rest = lower.as_str();
        while let Some((_, after)) = rest.split_once("<style") {
            rest = after;
            if !rest.starts_with('>') && !rest.starts_with(char::is_whitespace) {
                continue;
            }
            let Some((_, content)) = rest.split_once('>') else {
                break;
            };
            let Some((css, tail)) = content.split_once("</style>") else {
                break;
            };
            let start = end - content.len();
            let css = &html[start..start + css.len()];
            rest = tail;
            let mut clean = String::new();
            let mut remaining = css;
            while let Some((before, comment)) = remaining.split_once("/*") {
                clean.push_str(before);
                clean.push(' ');
                remaining = comment.split_once("*/").map_or("", |(_, tail)| tail);
            }
            clean.push_str(remaining);
            let mut sheet = clean.as_str();
            while let Some((header, mut body)) = next_block(&mut sheet) {
                let Some(limit) = media_limit(&header.to_ascii_lowercase()) else {
                    continue;
                };
                while let Some((selector, declarations)) = next_block(&mut body) {
                    if rules.0.len() >= MAX_RULES {
                        return rules;
                    }
                    if declarations.contains(['{', '}']) {
                        continue;
                    }
                    let selectors: Vec<_> = selector
                        .split(',')
                        .take(16)
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && s.len() <= 128)
                        .map(str::to_owned)
                        .collect();
                    let properties: Vec<_> = declarations
                        .split(';')
                        .take(32)
                        .filter_map(|d| {
                            let (key, value) = d.split_once(':')?;
                            let key = key.trim();
                            let value = value.trim();
                            let value = match value.rsplit_once('!') {
                                Some((v, flag))
                                    if flag.trim().eq_ignore_ascii_case("important") =>
                                {
                                    v.trim_end()
                                }
                                _ => value,
                            };
                            if key.is_empty()
                                || value.is_empty()
                                || key.len() > 64
                                || value.len() > 256
                            {
                                return None;
                            }
                            Some((key.to_ascii_lowercase(), value.to_owned()))
                        })
                        .collect();
                    if !selectors.is_empty() && !properties.is_empty() {
                        rules.0.push(Rule {
                            max_width: limit,
                            selectors,
                            properties,
                        });
                    }
                }
            }
        }
        rules
    }

    /// For descendant selectors the caller includes ancestor classes in `classes`.
    pub fn declarations(&self, tag: &str, classes: &str, width: f32) -> Vec<(&str, &str)> {
        let matches = |selector: &String| {
            let mut parts = selector.split_ascii_whitespace();
            let Some(first) = parts.next() else {
                return false;
            };
            let second = parts.next();
            if parts.next().is_some() {
                return false;
            }
            if let Some(class) = first.strip_prefix('.') {
                second.is_none_or(|t| t.eq_ignore_ascii_case(tag))
                    && classes
                        .split_ascii_whitespace()
                        .any(|c| c.eq_ignore_ascii_case(class))
            } else {
                second.is_none() && first.eq_ignore_ascii_case(tag)
            }
        };
        self.0
            .iter()
            .filter(|r| width >= 0.0 && width <= r.max_width && r.selectors.iter().any(matches))
            .flat_map(|r| r.properties.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .collect()
    }
}

fn media_limit(header: &str) -> Option<f32> {
    let query = header.strip_prefix("@media")?.trim();
    let (prefix, condition) = query.split_once('(')?;
    if !matches!(
        prefix.trim(),
        "" | "only screen and" | "screen and" | "all and"
    ) {
        return None;
    }
    let (key, value) = condition.strip_suffix(')')?.split_once(':')?;
    let limit = value
        .trim()
        .strip_suffix("px")?
        .trim()
        .parse::<f32>()
        .ok()?;
    (key.trim() == "max-width" && limit.is_finite() && limit >= 0.0).then_some(limit)
}

fn next_block<'a>(input: &mut &'a str) -> Option<(&'a str, &'a str)> {
    let (header, body) = input.split_once('{')?;
    let mut depth = 1usize;
    for (i, byte) in body.bytes().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => continue,
        }
        if depth == 0 {
            *input = &body[i + 1..];
            return Some((header.rsplit(';').next()?.trim(), &body[..i]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newsletter_breakpoint() {
        let rules = Rules::parse(
            r#"<STYLE type="text/css">
            /* mobile */ @media only screen and (max-width:480px){
                .email-stack{display:block!important;WIDTH:100% !important}
                .email-cover img{width:150px!important}
                .email-pad{padding-left:18px!important}
            }</STYLE>"#,
        );
        assert_eq!(
            rules.declarations("td", "email-stack email-pad", 480.0),
            vec![
                ("display", "block"),
                ("width", "100%"),
                ("padding-left", "18px")
            ]
        );
        assert_eq!(
            rules.declarations("img", "email-cover", 375.0),
            vec![("width", "150px")]
        );
        assert!(rules.declarations("td", "email-cover", 375.0).is_empty());
        assert!(rules.declarations("td", "email-stack", 481.0).is_empty());
    }

    #[test]
    fn ignores_unrelated_and_incomplete_rules() {
        let rules = Rules::parse(
            "<style>img{width:1px}@media (min-width:2px){img{width:2px}}
            @media (max-width: 600px){img,.x{width:3px}.x{width:4px}}
            @media (max-width:500px){img{width:5px}</style>",
        );
        assert_eq!(
            rules.declarations("img", "x", 400.0),
            vec![("width", "3px"), ("width", "4px")]
        );
    }
}
