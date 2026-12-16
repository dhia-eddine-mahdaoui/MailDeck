use mail_parser::{MessageParser, MimeHeaders, PartType};
use sha2::{Digest, Sha256};
use std::fmt::Write;

const MAX_BYTES: usize = 10 * 1024 * 1024;

#[derive(Default)]
pub struct Message {
    pub html: String,
    pub plain: String,
    pub mime: String,
    pub hash: String,
    pub cids: Vec<String>,
    pub attachments: usize,
    pub raw: Vec<u8>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn archive(bytes: &[u8]) -> bool {
    const SIGNATURES: &[&[u8]] = &[
        b"PK\x03\x04",
        b"PK\x05\x06",
        b"PK\x07\x08",
        b"Rar!\x1a\x07",
        b"7z\xbc\xaf\x27\x1c",
        b"\x1f\x8b",
        b"\xfd7zXZ\0",
        b"\x28\xb5\x2f\xfd",
    ];
    SIGNATURES.iter().any(|sig| bytes.starts_with(sig))
        || (bytes.len() >= 512
            && bytes
                .get(257..263)
                .is_some_and(|v| v == b"ustar\0" || v == b"ustar "))
        || (bytes.starts_with(b"BZh") && bytes.get(4..10) == Some(b"1AY&SY"))
}

pub fn parse(bytes: Vec<u8>, eml: bool) -> Result<Message, String> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return Err("Choose a nonempty file up to 10 MiB.".into());
    }
    if archive(&bytes) {
        return Err("Archives are unsupported.".into());
    }
    let mut out = Message {
        hash: digest(&bytes),
        raw: bytes,
        ..Message::default()
    };
    if !eml {
        let html = std::str::from_utf8(&out.raw)
            .map_err(|_| "Save the HTML as UTF-8.")?
            .trim_start_matches('\u{feff}');
        if html.trim().is_empty() || html.contains('\0') {
            return Err("Expected nonempty HTML.".into());
        }
        out.html = html.to_owned();
        out.mime = format!(
            "text/html • UTF-8 • {} bytes\nSHA-256 {}",
            out.raw.len(),
            out.hash
        );
        return Ok(out);
    }

    // Bound potential header and boundary counts before building the MIME tree.
    let candidates = out
        .raw
        .split(|&b| b == b'\n')
        .filter(|line| line.starts_with(b"--") || line.iter().take(80).any(|&b| b == b':'));
    if candidates.take(32769).count() > 32768 {
        return Err("Message has too many structured lines.".into());
    }
    let mail = MessageParser::default()
        .parse(out.raw.as_slice())
        .ok_or("Could not read the EML headers.")?;
    if mail.parts.len() > 128 || mail.parts.iter().map(|p| p.headers.len()).sum::<usize>() > 512 {
        return Err("Message exceeds 128 parts or 512 headers.".into());
    }
    out.attachments = mail.attachments.len();
    writeln!(
        out.mime,
        "{} bytes • {} parts • {} attachments\nSHA-256 {}",
        out.raw.len(),
        mail.parts.len(),
        out.attachments,
        out.hash
    )
    .unwrap();
    let mut total = 0;
    for (i, part) in mail.parts.iter().enumerate() {
        let data = part.contents();
        total += data.len();
        if total > MAX_BYTES || part.is_encoding_problem {
            return Err("Decoded message exceeds 10 MiB or has invalid encoding.".into());
        }
        let kind = part
            .content_type()
            .map(|ct| {
                format!("{}/{}", ct.c_type, ct.c_subtype.as_deref().unwrap_or(""))
                    .to_ascii_lowercase()
            })
            .unwrap_or_else(|| "text/plain".into());
        let ext = part
            .attachment_name()
            .unwrap_or("")
            .trim()
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(part.body, PartType::Message(_))
            || kind.starts_with("message/")
            || matches!(ext.as_str(), "eml" | "msg" | "mbox")
        {
            return Err("Nested messages are unsupported.".into());
        }
        if archive(data)
            || matches!(
                ext.as_str(),
                "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst"
            )
            || matches!(
                kind.as_str(),
                "application/zip"
                    | "application/x-zip-compressed"
                    | "application/gzip"
                    | "application/x-gzip"
                    | "application/x-7z-compressed"
                    | "application/x-tar"
                    | "application/vnd.rar"
                    | "application/x-rar-compressed"
                    | "application/x-bzip2"
                    | "application/x-xz"
                    | "application/zstd"
            )
        {
            return Err("Archive attachments are unsupported.".into());
        }
        let headers = part
            .headers
            .iter()
            .map(|h| h.name())
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(
            out.mime,
            "\n#{} {} • {} • {} wire bytes\nHeaders: {}",
            i + 1,
            kind,
            part.content_transfer_encoding().unwrap_or("7bit"),
            part.offset_end.saturating_sub(part.offset_body),
            headers
        )
        .unwrap();
        if let Some(cid) = part.content_id() {
            let cid = cid.trim().trim_matches(['<', '>']);
            if cid.len() > 512 || cid.chars().any(char::is_control) {
                return Err("Invalid Content-ID.".into());
            }
            writeln!(out.mime, "CID: {cid}").unwrap();
            if kind.starts_with("image/") {
                out.cids.push(cid.to_owned());
            }
        }
        if !matches!(part.body, PartType::Multipart(_)) {
            writeln!(
                out.mime,
                "{} decoded bytes • SHA-256 {}",
                data.len(),
                digest(data)
            )
            .unwrap();
        }
        if part
            .content_disposition()
            .is_some_and(|d| d.is_attachment())
        {
            continue;
        }
        let id = i as mail_parser::MessagePartId;
        match &part.body {
            PartType::Html(s) if mail.html_body.contains(&id) && out.html.is_empty() => {
                out.html = s.to_string()
            }
            PartType::Text(s) if mail.text_body.contains(&id) && out.plain.is_empty() => {
                out.plain = s.to_string()
            }
            _ => {}
        }
    }
    if out.html.trim().is_empty() && out.plain.trim().is_empty() {
        return Err("No readable HTML or plain-text body.".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn related_alternative() {
        let raw = concat!(
            "Content-Type: multipart/related; boundary=a\r\n\r\n",
            "--a\r\nContent-Type: multipart/alternative; boundary=b\r\n\r\n",
            "--b\r\nContent-Type: text/plain\r\n\r\nHello\r\n",
            "--b\r\nContent-Type: text/html\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n",
            "<img src=3D'cid:icon'>\r\n--b--\r\n",
            "--a\r\nContent-Type: image/png\r\nContent-ID: <icon>\r\n",
            "Content-Transfer-Encoding: base64\r\n\r\nYWJj\r\n--a--\r\n"
        );
        let msg = parse(raw.as_bytes().to_vec(), true).unwrap();
        assert_eq!(msg.plain.trim(), "Hello");
        assert_eq!(msg.html.trim(), "<img src='cid:icon'>");
        assert_eq!(msg.cids, ["icon"]);
        assert!(msg.mime.contains(&digest(b"abc")));
    }

    #[test]
    fn limits_and_unsupported_parts() {
        assert!(parse(vec![0; MAX_BYTES + 1], false).is_err());
        assert!(parse(b"PK\x03\x04".to_vec(), false).is_err());
        for kind in ["message/rfc822", "application/zip"] {
            let raw = format!(
                "Content-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\nContent-Type: text/plain\r\n\r\nHello\r\n--x\r\nContent-Type: {kind}\r\n\r\nSubject: nested\r\n\r\nBody\r\n--x--\r\n"
            );
            assert!(parse(raw.into_bytes(), true).is_err());
        }
    }
}
