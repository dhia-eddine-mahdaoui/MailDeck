use crate::{import::parse, rules::check};

fn mixed(headers: &str, body: &str) -> Vec<u8> {
    format!(
        "MIME-Version: 1.0\r\nContent-Type: multipart/mixed;\r\n boundary=\"fixture\"\r\n\r\n\
         --fixture\r\nContent-Type: text/plain\r\n\r\nVisible\r\n\
         --fixture\r\n{headers}\r\n\r\n{body}\r\n--fixture--\r\n"
    )
    .into_bytes()
}

fn has(html: &str, id: &str) -> bool {
    check(html, &[]).iter().any(|f| f.id == id)
}

#[test]
fn bom_removed_only_from_display() {
    let html = "<p>雪\u{feff}☀</p>\r\n";
    let raw = format!("\u{feff}{html}").into_bytes();
    let msg = parse(raw.clone(), false).unwrap();
    assert_eq!(msg.html, html);
    assert_eq!(msg.raw, raw);
    assert_ne!(msg.hash, parse(html.into(), false).unwrap().hash);
}

#[test]
fn rejects_unreadable_html() {
    for raw in [vec![], vec![0xff], b"a\0b".to_vec(), "\u{feff} \n".into()] {
        assert!(parse(raw, false).is_err());
    }
}

#[test]
fn archive_signatures_rejected_in_both_modes() {
    for signature in [b"PK\x05\x06".as_slice(), b"Rar!\x1a\x07", b"\x1f\x8b"] {
        for eml in [true, false] {
            assert!(
                parse(signature.to_vec(), eml)
                    .err()
                    .unwrap()
                    .contains("Archive")
            );
        }
    }
}

#[test]
fn attached_html_cannot_replace_text_body() {
    let raw = mixed(
        "Content-Type: text/html\r\nContent-Disposition: attachment; filename=note.html",
        "<script>ignored()</script>",
    );
    let msg = parse(raw, true).unwrap();
    assert_eq!(msg.plain.trim(), "Visible");
    assert!(msg.html.is_empty());
    assert_eq!(msg.attachments, 1);
}

#[test]
fn rejects_disguised_archive_after_base64_decode() {
    let raw = mixed(
        "Content-Type: application/octet-stream\r\nContent-Transfer-Encoding: base64",
        "UEsDBA==",
    );
    assert!(parse(raw, true).is_err());
}

#[test]
fn rejects_unsupported_filename_suffixes_case_insensitively() {
    for suffix in ["EmL", "MsG", "MBOX", "TaR", "Gz", "7Z", "ZsT"] {
        let headers = format!(
            "Content-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"a.b.{suffix}\""
        );
        assert!(parse(mixed(&headers, "data"), true).is_err(), "{suffix}");
    }
}

#[test]
fn quoted_printable_soft_breaks_before_rule_scan() {
    let raw = concat!(
        "Content-Type: text/html; charset=utf-8\r\n",
        "Content-Transfer-Encoding: quoted-printable\r\n\r\n",
        "<p>caf=C3=A9</p>\r\n<a href=3D\"java=\r\nscript:void(0)\">go</a>"
    );
    let msg = parse(raw.into(), true).unwrap();
    assert!(msg.html.contains("café"));
    assert!(
        check(&msg.html, &[])
            .iter()
            .any(|f| f.id == "active" && f.line == 2)
    );
}

#[test]
fn plain_text_markup_stays_plain() {
    let raw = "Content-Type: text/plain\n\n<img onerror='x()'>";
    let msg = parse(raw.into(), true).unwrap();
    assert!(msg.html.is_empty());
    assert_eq!(msg.plain.trim(), "<img onerror='x()'>");
}

#[test]
fn rejects_excessive_structured_lines() {
    let raw = "--boundary\r\n".repeat(32769);
    assert!(parse(raw.into_bytes(), true).is_err());
}

#[test]
fn hostile_links_and_placeholders() {
    for href in [
        "#",
        "../go",
        "https:///x",
        "https://x@y.invalid",
        "http://x.invalid",
        "data:,x",
    ] {
        assert!(has(&format!("<area href='{href}'>"), "link"), "{href}");
    }
    for href in ["#details", "https://example.invalid/path?q=a@b", "tel:123"] {
        assert!(!has(&format!("<a href='{href}'>go</a>"), "link"), "{href}");
    }
}

#[test]
fn active_content_in_mixed_case_and_entities() {
    for html in [
        "<IFRAME>",
        "<p onClick='x()'>",
        "<a href='JaVa&#115;cript:x()'>",
    ] {
        assert!(has(html, "active"), "{html}");
    }
}

#[test]
fn escaped_markup_and_comments_are_inert() {
    let html = "<!-- <iframe><img> -->&lt;script&gt;<p title='<img>'>ok</p>";
    assert!(check(html, &[]).iter().all(|f| f.id == "preheader"));
}

#[test]
fn mixed_line_endings_and_duplicate_findings() {
    let html = "🚲\r\n\n<p>λ</p>\r\n<img><img>\n<img>";
    let lines: Vec<_> = check(html, &[])
        .iter()
        .filter(|f| f.id == "src")
        .map(|f| f.line)
        .collect();
    assert_eq!(lines, [4, 5]);
}

#[test]
fn width_thresholds_are_strict() {
    for (width, mask) in [
        (360, 0),
        (361, 8),
        (390, 8),
        (391, 56),
        (640, 56),
        (641, 63),
    ] {
        let html = format!("<table width='{width}'>");
        let found = check(&html, &[]).into_iter().find(|f| f.id == "overflow");
        assert_eq!(found.map_or(0, |f| f.mask), mask, "{width}");
    }
}

#[test]
fn minimum_width_can_defeat_fluid_sizing() {
    assert!(has(
        "<div style='max-width:100%; min-width:700px'>",
        "overflow"
    ));
    assert!(!has(
        "<table width='900' style='max-width:350px'>",
        "overflow"
    ));
}

#[test]
fn clipping_threshold_counts_bytes() {
    let mut html = "é".repeat(51 * 1024 - 1);
    html.push('x');
    assert!(!has(&html, "gmail-clip"));
    html.push('x');
    assert!(
        check(&html, &[])
            .iter()
            .any(|f| f.id == "gmail-clip" && f.high && f.mask == 28)
    );
}

#[test]
fn conditional_outlook_fallback_suppresses_button_advice() {
    let anchor = "<a class='btn' href='#details'>Read</a>";
    assert!(has(anchor, "button"));
    let html = format!("<!--[if mso]><v:roundrect></v:roundrect><![endif]-->{anchor}");
    assert!(!has(&html, "button"));
}

#[test]
fn embedded_css_detects_layout_and_remote_assets() {
    let html = "<style>.row{DISPLAY:inline-flex!important;background:url(https://example.invalid/x)}</style>";
    assert!(has(html, "layout"));
    assert!(has(html, "remote"));
}

#[test]
fn cid_background_and_poster_resolve_independently() {
    let html = "<table background='CID:ICON'>\n<video poster='cid:missing'>";
    let findings = check(html, &["<icon>".into()]);
    let lines: Vec<_> = findings
        .iter()
        .filter(|f| f.id == "cid")
        .map(|f| f.line)
        .collect();
    assert_eq!(lines, [2]);
}
