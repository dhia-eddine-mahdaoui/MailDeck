use super::*;
use serde_json::json;
pub fn audience(mask: u8) -> String {
    if mask == 63 {
        return "All six profiles".into();
    }
    PROFILES
        .iter()
        .enumerate()
        .filter_map(|(i, p)| (mask & (1 << i) != 0).then_some(p.0))
        .collect::<Vec<_>>()
        .join(", ")
}
const NOTICE: &str = concat!(
    "MailDeck ",
    env!("CARGO_PKG_VERSION"),
    " • Static rules v1 • Up to 100 findings per message. Layout, delivery and link health are unverified. Screenshot hashes refer to user-supplied evidence only."
);
pub fn build(docs: &[Doc], as_json: bool) -> String {
    // Only static rule strings, generated hashes and counts cross the export boundary.
    let mut data = vec![];
    let mut page = format!(
        "<!doctype html><meta charset=utf-8><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\"><title>MailDeck report</title><style>body{{max-width:940px;margin:48px auto;font:15px/1.55 Segoe UI,sans-serif;color:#20292a}}h1,h2{{color:#245f5b}}article{{padding:12px 0;border-top:1px solid #ddd}}code{{overflow-wrap:anywhere}}</style><h1>MailDeck / Inspection report</h1><p>{NOTICE}</p>"
    );
    for (i, d) in docs.iter().enumerate() {
        let label = if i == 0 { "A" } else { "B" };
        let hash = d.evidence.hash();
        let n = d.msg.html.len();
        page.push_str(&format!("<h2>Variant {label} · {n} HTML bytes</h2><code>Message SHA-256 {}<br>Capture SHA-256 {}</code><p>{} findings</p>", d.msg.hash, hash.unwrap_or("None"), d.findings.len()));
        let mut captures = vec![];
        for (i, (name, _)) in PROFILES.iter().enumerate() {
            if let Some(id) = d.evidence.hash_for(i) {
                page.push_str(&format!(
                    "<p>Imported screenshot · {name} · <code>{id}</code></p>"
                ));
                captures.push(json!({"profile":name,"sha256":id}));
            }
        }
        let mut findings = vec![];
        for f in &d.findings {
            let level = if f.high { "High" } else { "Warning" };
            let clients = audience(f.mask);
            findings.push(json!({"level":level,"rule":f.id,"line":f.line,"title":f.title,"fix":f.fix,"profiles":clients}));
            page.push_str(&format!(
                "<article><b>{level} · {} · Line {} — {}</b><br>{clients}<br>{}</article>",
                f.id,
                f.line,
                escape(f.title),
                escape(f.fix)
            ));
        }
        data.push(json!({"variant":label,"html_bytes":n,"sha256":d.msg.hash,"user_capture_sha256":hash,"imported_screenshots":captures,"findings":findings}));
    }
    if as_json {
        serde_json::to_string_pretty(&json!({"notice":NOTICE,"messages":data})).unwrap()
    } else {
        page
    }
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
#[test]
fn privacy() {
    let d = Doc::new(
        "private-filename".into(),
        import::parse(
            b"<script>secret</script><img src='https://example.invalid/secret'>".to_vec(),
            false,
        )
        .unwrap(),
    );
    for mode in [true, false] {
        let r = build(std::slice::from_ref(&d), mode);
        assert!(
            !r.contains("secret") && !r.contains("private-filename") && !r.contains("<script>")
        );
        assert!(r.contains(&d.msg.hash));
    }
}
