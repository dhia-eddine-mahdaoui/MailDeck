//! Isolated browser layout. Never feed raw MIME HTML or sender URLs to the browser.
use super::*;
use base64::prelude::*;
use html5gum::{DefaultEmitter, Token, Tokenizer};
use std::{
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub type Sources = HashMap<String, Arc<[u8]>>;
const MAX_HTML: usize = 48 * 1024 * 1024;
const HEIGHT: u32 = 8192;
const ERROR: &str = "Browser render failed. Check free space and Edge installation.";
pub fn profile(i: usize) -> Option<&'static str> {
    match i {
        1 => Some("New Outlook · fallback test"),
        2 => Some("Gmail web · CSS subset"),
        3 => Some("Gmail mobile · CSS subset"),
        4 => Some("Gmail mobile · CSS subset"),
        5 => Some("Mobile web · no WebKit"),
        _ => None,
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn split_layers(value: &str) -> Vec<&str> {
    let mut depth = 0usize;
    let mut quote = None;
    value
        .split(|c| {
            if let Some(q) = quote {
                if c == q {
                    quote = None
                }
                return false;
            }
            match c {
                '\'' | '"' => quote = Some(c),
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => return true,
                _ => {}
            }
            false
        })
        .collect()
}
struct Resources<'a> {
    outlook: bool,
    sources: &'a Sources,
    budget: usize,
}
impl Resources<'_> {
    fn data(&mut self, key: &str) -> Option<String> {
        let file = key.split(['?', '#']).next()?.rsplit('/').next()?;
        let bytes = self.sources.get(key).or_else(|| self.sources.get(file))?;
        self.budget = self.budget.checked_sub(bytes.len())?;
        let kind = match image::guess_format(bytes).ok()? {
            image::ImageFormat::Png => "png",
            image::ImageFormat::Jpeg => "jpeg",
            image::ImageFormat::Gif => "gif",
            image::ImageFormat::WebP => "webp",
            _ => return None,
        };
        Some(format!(
            "data:image/{kind};base64,{}",
            BASE64_STANDARD.encode(bytes)
        ))
    }
    fn declarations(&mut self, s: &str, gmail: bool, overlay: bool) -> String {
        let mut out = String::new();
        for field in s.split(';') {
            let Some((k, v)) = field.split_once(':') else {
                continue;
            };
            let k = k.trim().to_ascii_lowercase();
            let v = v.trim();
            let low = v.to_ascii_lowercase();
            if k.is_empty()
                || !k.bytes().all(|c| c.is_ascii_lowercase() || c == b'-')
                || low.contains(['<', '>', '@', '{', '}', '\\'])
                || low.contains("image-set(")
                || low.contains("data:")
            {
                continue;
            }
            // Strip a gradient layer without discarding the separate background photo.
            let layers;
            let v = if self.outlook && low.contains("gradient(") && low.contains("url(") {
                layers = split_layers(v)
                    .into_iter()
                    .filter(|part| !part.to_ascii_lowercase().contains("gradient("))
                    .collect::<Vec<_>>()
                    .join(",");
                layers.as_str()
            } else {
                v
            };
            let low = v.to_ascii_lowercase();
            if self.outlook
                && (matches!(k.as_str(), "text-shadow" | "box-shadow")
                    || (matches!(k.as_str(), "background" | "background-image")
                        && (low.contains("gradient(") || (overlay && low.contains("url(")))))
            {
                continue;
            }
            if gmail
                && (matches!(
                    k.as_str(),
                    "position"
                        | "top"
                        | "right"
                        | "bottom"
                        | "left"
                        | "z-index"
                        | "justify-content"
                        | "align-items"
                        | "gap"
                        | "background-attachment"
                        | "box-shadow"
                        | "color-scheme"
                        | "list-style-image"
                        | "transform"
                        | "transition"
                ) || k.starts_with("flex")
                    || k.starts_with("grid")
                    || k.starts_with("--")
                    || ((k.starts_with("margin") || k == "text-indent") && low.contains('-')))
            {
                continue;
            }
            if k.starts_with("animation") || k.starts_with("transition") {
                continue;
            }
            if let Some(start) = low.find("url(") {
                if !matches!(k.as_str(), "background" | "background-image") {
                    continue;
                }
                let Some((raw, end)) = v[start + 4..].split_once(')') else {
                    continue;
                };
                if end.to_ascii_lowercase().contains("url(") {
                    continue;
                }
                let Some(data) = self.data(raw.trim().trim_matches(['\'', '"'])) else {
                    continue;
                };
                out.push_str(&format!("{k}:{}url('{data}'){end};", &v[..start]));
            } else {
                out.push_str(&format!("{k}:{v};"))
            }
        }
        out
    }
    fn sheet(&mut self, mut s: &str, gmail: bool, depth: u8) -> String {
        if depth > 4 {
            return String::new();
        }
        let mut out = String::new();
        while let Some((head, tail)) = s.split_once('{') {
            let mut n = 1;
            let Some(end) = tail.bytes().position(|b| {
                match b {
                    b'{' => n += 1,
                    b'}' => n -= 1,
                    _ => {}
                }
                n == 0
            }) else {
                break;
            };
            let body = &tail[..end];
            s = &tail[end + 1..];
            let key = head.rsplit(';').next().unwrap_or("").trim();
            let low = key.to_ascii_lowercase();
            if key.is_empty() || key.contains(['<', '>', '\\']) || low.contains("url(") {
                continue;
            }
            let rules = if low.starts_with("@media") {
                if gmail && low.contains("prefers-color-scheme") {
                    continue;
                }
                self.sheet(body, gmail, depth + 1)
            } else {
                if key.contains('@') || (gmail && key.contains([':', '['])) {
                    continue;
                }
                self.declarations(body, gmail, false)
            };
            if !rules.is_empty() {
                out.push_str(key);
                out.push('{');
                out.push_str(&rules);
                out.push('}')
            }
        }
        out
    }
}

fn document(html: &str, sources: &Sources, profile: usize) -> Result<String, &'static str> {
    let gmail = matches!(profile, 2..=4);
    let mut cells: Vec<bool> = Vec::new();
    if html.len() > 2_000_000 {
        return Err("HTML exceeds the 2 MB browser limit.");
    }
    let mut assets = Resources {
        outlook: profile == 1,
        sources,
        budget: 28 * 1024 * 1024,
    };
    let mut out = String::from(
        r#"<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'none'; base-uri 'none'; form-action 'none'"><style>body{margin:0;background:white}html{scrollbar-width:none}</style>"#,
    );
    let mut emitter = DefaultEmitter::<usize>::new_with_span();
    emitter.naively_switch_states(true);
    let mut skip = String::new();
    let mut style = None;
    let mut head = false;
    let mut used = 0usize;
    const TAGS: &str = "html head body p div span a img table tbody thead tfoot tr td th colgroup col caption h1 h2 h3 h4 h5 h6 strong b i em font u br hr small big center ul ol li pre code blockquote sup sub s del ins address section article main header footer aside nav figure figcaption bdi bdo wbr dl dt dd abbr";
    for (idx, tok) in Tokenizer::new_with_emitter(html, emitter)
        .flatten()
        .enumerate()
    {
        if idx > 40000 || out.len() > MAX_HTML {
            return Err("Newsletter too large for browser preview.");
        }
        match tok {
            Token::StartTag(t) if skip.is_empty() && style.is_none() => {
                let name = String::from_utf8_lossy(&t.name.0);
                if matches!(
                    name.as_ref(),
                    "script"
                        | "title"
                        | "iframe"
                        | "noscript"
                        | "template"
                        | "svg"
                        | "object"
                        | "textarea"
                        | "math"
                ) {
                    if !t.self_closing {
                        skip = name.into_owned()
                    }
                    continue;
                }
                if name == "head" {
                    head = true
                }
                if name == "body" {
                    head = false
                }
                if name == "style" {
                    style = Some(String::new());
                    continue;
                }
                if !TAGS.split_whitespace().any(|tag| tag == name) {
                    continue;
                }
                if matches!(name.as_ref(), "td" | "th") {
                    let background = t.attributes.contains_key("background".as_bytes())
                        || t.attributes.get("style".as_bytes()).is_some_and(|v| {
                            let css = String::from_utf8_lossy(&v.value.0).to_ascii_lowercase();
                            css.contains("background") && css.contains("url(")
                        });
                    cells.push(background);
                }
                let overlay =
                    matches!(name.as_ref(), "a" | "div" | "span") && cells.last() == Some(&true);
                out.push('<');
                out.push_str(&name);
                if name == "a" && t.attributes.contains_key("href".as_bytes()) {
                    out.push_str(" href=\"#\"")
                }
                for (k, v) in &t.attributes {
                    let k = String::from_utf8_lossy(&k.0);
                    let v = String::from_utf8_lossy(&v.value.0);
                    let value = match k.as_ref() {
                        "style" => assets.declarations(&v, gmail, overlay),
                        "src" if name == "img" => assets.data(&v).unwrap_or_default(),
                        "background" => assets.data(&v).unwrap_or_default(),
                        "class" | "id" | "width" | "height" | "align" | "valign" | "bgcolor"
                        | "border" | "cellspacing" | "cellpadding" | "rowspan" | "colspan"
                        | "color" | "size" | "face" | "lang" | "dir" | "hidden" | "alt"
                        | "nowrap" | "role" | "start" | "type" => v.into_owned(),
                        _ => continue,
                    };
                    if value.is_empty() && matches!(k.as_ref(), "src" | "background") {
                        continue;
                    }
                    out.push_str(&format!(" {k}=\"{}\"", escape(&value)));
                }
                out.push('>');
            }
            Token::EndTag(t) => {
                let name = String::from_utf8_lossy(&t.name.0);
                if !skip.is_empty() {
                    if skip == name {
                        skip.clear()
                    }
                    continue;
                }
                if name == "style" {
                    if let Some(css) = style.take()
                        && (!gmail || head)
                    {
                        used += css.chars().count();
                        if !gmail || used <= 16384 {
                            out.push_str("<style>");
                            out.push_str(&assets.sheet(&css, gmail, 0));
                            out.push_str("</style>")
                        }
                    }
                    continue;
                }
                if matches!(name.as_ref(), "td" | "th") {
                    cells.pop();
                }
                if name == "head" {
                    head = false
                }
                if !matches!(name.as_ref(), "html" | "body")
                    && TAGS.split_whitespace().any(|tag| tag == name)
                {
                    out.push_str(&format!("</{name}>"))
                }
            }
            Token::String(t) if skip.is_empty() => {
                let text = String::from_utf8_lossy(&t.value.0);
                if let Some(css) = &mut style {
                    css.push_str(&text)
                } else {
                    out.push_str(&escape(&text))
                }
            }
            _ => {}
        }
    }
    // A two-colour end marker lets us trim only browser padding, including on white mail.
    out.push_str(r#"<div style="all:initial!important;clear:both!important;display:block!important;height:2px!important;margin:0!important;background:linear-gradient(#12ed67 50%,#d107f9 50%)!important"></div>"#);
    Ok(out)
}

static PROCESS: Mutex<()> = Mutex::new(());
pub fn preview(html: &str, i: usize) -> Result<(image::RgbaImage, bool), &'static str> {
    render(&document(html, &Sources::new(), i)?, WIDTH[i] as u32)
}

fn engine() -> Option<PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .flat_map(|p| {
            [
                "Microsoft/Edge/Application/msedge.exe",
                "Google/Chrome/Application/chrome.exe",
            ]
            .map(|x| p.join(x))
        })
        .find(|p| p.is_file())
}
fn render(html: &str, width: u32) -> Result<(image::RgbaImage, bool), &'static str> {
    let bin = engine().ok_or("Install Microsoft Edge or Chrome for automatic layout.")?;
    let dir = tempfile::Builder::new()
        .prefix("maildeck-layout-")
        .tempdir()
        .map_err(|_| ERROR)?;
    let input = dir.path().join("page.html");
    // Chromium may clamp the outer window to a desktop minimum. A sandboxed
    // frame supplies the exact CSS viewport for media queries at phone widths.
    std::fs::write(dir.path().join("message.html"), html).map_err(|_| ERROR)?;
    let wrapper = format!(
        r#"<!doctype html><meta charset="utf-8"><body style="margin:0;overflow:hidden"><iframe sandbox="allow-same-origin" width="{width}" height="{HEIGHT}" style="border:0;display:block" src="message.html"></iframe>"#
    );
    std::fs::write(&input, wrapper).map_err(|_| ERROR)?;
    let output = dir.path().join("layout.png");
    let mut cmd = Command::new(bin);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .args([
            "--headless",
            "--disable-gpu",
            "--run-all-compositor-stages-before-draw",
            "--disable-features=PaintHolding,BackForwardCache",
            "--disable-threaded-animation",
            "--disable-threaded-scrolling",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-networking",
            "--disable-sync",
            "--disable-extensions",
            "--disable-component-update",
            "--disable-breakpad",
            "--disable-quic",
            "--no-proxy-server",
            "--host-resolver-rules=MAP * ~NOTFOUND",
            "--hide-scrollbars",
            "--virtual-time-budget=5000",
            "--force-device-scale-factor=1",
            "--disk-cache-size=1048576",
        ])
        .arg(format!(
            "--user-data-dir={}",
            dir.path().join("profile").display()
        ))
        .arg(format!("--window-size={width},{HEIGHT}"))
        .arg(format!("--screenshot={}", output.display()))
        .arg(
            url::Url::from_file_path(&input)
                .map_err(|_| ERROR)?
                .as_str(),
        )
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .stdin(Stdio::null())
        .spawn()
        .map_err(|_| ERROR)?;
    let start = Instant::now();
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            if !status.success() {
                return Err(ERROR);
            }
            break;
        }
        if start.elapsed() > Duration::from_secs(25) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Browser timed out. Retry this preview.");
        }
        std::thread::sleep(Duration::from_millis(60))
    }
    let pixels = image::open(output).map_err(|_| ERROR)?.into_rgba8();
    if pixels.dimensions() != (width, HEIGHT) {
        return Err("Browser returned unexpected viewport dimensions.");
    }
    let end = (0..HEIGHT - 1).rev().find(|y| {
        pixels.get_pixel(width / 2, *y).0[..3] == [18, 237, 103]
            && pixels.get_pixel(width / 2, *y + 1).0[..3] == [209, 7, 249]
    });
    if end == Some(0) {
        return Err("No visible HTML. Inspect the source or text part.");
    }
    if end.is_none() && pixels.pixels().all(|px| px.0 == [255, 255, 255, 255]) {
        return Err("Empty browser output. Retry this preview.");
    }
    let h = end.unwrap_or(HEIGHT);
    let mut bytes = pixels.into_raw();
    bytes.truncate((width * h * 4) as usize);
    Ok((
        image::RgbaImage::from_raw(width, h, bytes).ok_or(ERROR)?,
        end.is_none(),
    ))
}

#[derive(Clone)]
pub struct Page(Vec<TextureHandle>);
impl Page {
    pub fn upload(ctx: &Context, w: usize, pixels: &[Color32], filter: TextureOptions) -> Self {
        let rows = ctx.input(|i| i.max_texture_side).min(2048);
        Self(
            pixels
                .chunks(w * rows)
                .map(|chunk| {
                    ctx.load_texture(
                        "Layout tile",
                        ColorImage::new([w, chunk.len() / w], chunk.to_vec()),
                        filter,
                    )
                })
                .collect(),
        )
    }
    pub fn id(&self) -> TextureId {
        self.0[0].id()
    }
    pub fn size(&self) -> [usize; 2] {
        [
            self.0[0].size()[0],
            self.0.iter().map(|t| t.size()[1]).sum(),
        ]
    }
    pub fn draw(&self, ui: &mut Ui, scale: f32) {
        let [w, h] = self.size();
        let (rect, _) = ui.allocate_exact_size(vec2(w as f32, h as f32) * scale, Sense::hover());
        let mut top = rect.top();
        for t in &self.0 {
            let bottom = top + t.size_vec2().y * scale;
            let area = Rect::from_min_max(pos2(rect.left(), top), pos2(rect.right(), bottom));
            if ui.is_rect_visible(area) {
                ui.painter().image(
                    t.id(),
                    area,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
            top = bottom;
        }
    }
}
type ResultPage = Result<(image::RgbaImage, bool), &'static str>;
#[derive(Default)]
enum State {
    #[default]
    Idle,
    Rendering(mpsc::Receiver<ResultPage>),
    Ready(Page, bool),
    Failed(&'static str),
}
#[derive(Default)]
pub struct Preview {
    pages: [State; 6],
    pixels: [Option<Vec<u8>>; 6],
    lifetime: Arc<()>,
    same: bool,
}
impl Preview {
    pub fn retry(&mut self, i: usize) {
        if i == 1 || i == 2 {
            self.same = false;
        }
        self.pixels[i] = None;
        self.pages[i] = State::Idle
    }
    pub fn page(&self, i: usize) -> Option<Page> {
        if let State::Ready(t, _) = &self.pages[i] {
            Some(t.clone())
        } else {
            None
        }
    }
    pub fn rgba(&self, i: usize) -> Option<&[u8]> {
        self.pixels[i].as_deref()
    }
    pub fn identical(&self) -> bool {
        self.same
    }
    pub fn note(&self, i: usize) -> &'static str {
        match &self.pages[i] {
            State::Ready(_, true) => "Height limit · may be clipped",
            State::Ready(_, false) => "Local Chromium",
            State::Failed(error) => error,
            _ => "Rendering HTML…",
        }
    }
    pub fn failed(&self, i: usize) -> bool {
        matches!(self.pages[i], State::Failed(_))
    }
}
impl Doc {
    pub fn prepare(&mut self, i: usize, ctx: &Context) {
        if self.remote.pending() {
            return;
        }
        let state = &mut self.browser.pages[i];
        if let State::Rendering(rx) = state {
            *state = match rx.try_recv() {
                Ok(Ok((image, cut))) => {
                    let size = [image.width() as usize, image.height() as usize];
                    {
                        let pixels = ColorImage::from_rgba_unmultiplied(size, &image);
                        let texture =
                            Page::upload(ctx, size[0], &pixels.pixels, TextureOptions::LINEAR);
                        if !cut {
                            self.browser.pixels[i] = Some(image.into_raw());
                            if i == 1 || i == 2 {
                                self.browser.same =
                                    self.browser.pixels[1] == self.browser.pixels[2];
                                ctx.request_repaint();
                            }
                        }
                        State::Ready(texture, cut)
                    }
                }
                Ok(Err(e)) => State::Failed(e),
                Err(mpsc::TryRecvError::Disconnected) => State::Failed(ERROR),
                Err(mpsc::TryRecvError::Empty) => return,
            };
        }
        if !matches!(state, State::Idle) {
            return;
        }
        #[cfg(test)]
        if !std::thread::current()
            .name()
            .is_some_and(|n| n.contains("live_browser"))
        {
            return;
        }
        let html = if self.msg.html.is_empty() {
            format!(
                "<pre style='white-space:pre-wrap'>{}</pre>",
                escape(&self.msg.plain)
            )
        } else {
            self.msg.html.clone()
        };
        let mut assets = self.local.clone();
        if self.remote.enabled {
            assets.extend(self.remote.sources.clone())
        }
        let (tx, rx) = mpsc::channel();
        *state = State::Rendering(rx);
        let lifetime = Arc::downgrade(&self.browser.lifetime);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _lock = PROCESS.lock().unwrap_or_else(|e| e.into_inner());
            if lifetime.upgrade().is_none() {
                return;
            }
            let result =
                document(&html, &assets, i).and_then(|page| render(&page, WIDTH[i] as u32));
            if tx.send(result).is_ok() {
                ctx.request_repaint()
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_active_content_and_limits_styles() {
        let html = r#"<html><head><style>@font-face{src:url(https://test.invalid/font)}.a{display:inline-block;position:absolute}@media screen and (max-width:480px){.a{width:100%}}</style></head><body onload="bad()"><script>bad()</script><meta http-equiv="refresh" content="0;url=https://test.invalid"><iframe src="bad"></iframe><a href="https://test.invalid">ok</a><img src="https://test.invalid/x"><div style="background-image:url(https://test.invalid/image)"></div><style>.bad{color:red}</style></body></html>"#;
        let page = document(html, &Sources::new(), 2).unwrap();
        for value in [
            "test.invalid",
            "bad()",
            "iframe",
            "onload",
            "position:absolute",
            "@font-face",
            ".bad",
            "refresh",
        ] {
            assert!(!page.contains(value), "{value}")
        }
        assert!(page.contains("display:inline-block") && page.contains("width:100%"));
        assert!(
            document(html, &Sources::new(), 1)
                .unwrap()
                .contains("position:absolute")
        );
    }
    #[test]
    fn outlook_fallback_preserves_primary_art_and_flat_button_colors() {
        let mut assets = Sources::new();
        assets.insert(
            "art.jpg".into(),
            include_bytes!("chair.jpg").as_slice().into(),
        );
        assets.insert(
            "shade.png".into(),
            include_bytes!("chair.jpg").as_slice().into(),
        );
        let html = r#"<table><tr><td background="art.jpg"><a style="display:block;background-image:url(shade.png);color:white;text-shadow:0 0 2px black">Title</a></td></tr></table><div style="background-color:#111;background-image:linear-gradient(transparent,black)">Title</div>"#;
        let gmail = document(html, &assets, 2).unwrap();
        let outlook = document(html, &assets, 1).unwrap();
        assert_eq!(gmail.matches("data:image/jpeg").count(), 2);
        assert_eq!(outlook.matches("data:image/jpeg").count(), 1);
        assert!(gmail.contains("linear-gradient(transparent,black)"));
        // The end-of-document measurement stripe has its own gradient.
        assert!(
            !outlook.contains("linear-gradient(transparent,black)")
                && !outlook.contains("text-shadow")
        );
        let layered=document("<div style='background-image:linear-gradient(transparent,rgba(0,0,0,.8)),url(art.jpg)'>Title</div>",&assets,1).unwrap();
        assert!(layered.contains("data:image/jpeg") && !layered.contains("rgba(0,0,0,.8)"));
        assert!(outlook.contains("background-color:#111") && outlook.contains("color:white"));
    }
    #[test]
    fn cid_replaces_only_known_images() {
        let mut assets = Sources::new();
        assets.insert(
            "cid:abc".into(),
            include_bytes!("chair.jpg").as_slice().into(),
        );
        let page = document(
            "<img src='cid:abc'><img src='file:///not-opened.jpg'>",
            &assets,
            2,
        )
        .unwrap();
        assert!(page.contains("data:image/jpeg;base64,") && !page.contains("file:"));
    }
    #[test]
    #[ignore = "Requires local Chromium"]
    fn live_browser_outlook_overlay() {
        let html = r#"<table width="640" cellpadding="0" cellspacing="0"><tr><td background="art.jpg" style="background-size:cover"><a style="display:block;height:240px;background-image:linear-gradient(transparent 35%, black);color:white">Headline</a></td></tr></table>"#;
        let mut sources = Sources::new();
        sources.insert(
            "art.jpg".into(),
            include_bytes!("chair.jpg").as_slice().into(),
        );
        let (gmail, gcut) = render(&document(html, &sources, 2).unwrap(), 640).unwrap();
        let (outlook, ocut) = render(&document(html, &sources, 1).unwrap(), 640).unwrap();
        assert!(!gcut && !ocut);
        assert_eq!(gmail.dimensions(), outlook.dimensions());
        assert_eq!(gmail.get_pixel(320, 25), outlook.get_pixel(320, 25));
        assert!(gmail.get_pixel(320, 235)[0] < 20 && outlook.get_pixel(320, 235)[0] > 40);
    }
    #[test]
    #[ignore = "Requires local Chromium"]
    fn live_browser() {
        let html = r#"<html dir="rtl"><head><style>body{margin:0}.row{background:#48455e;height:228px;width:600px;margin:auto;text-align:center}.item{display:inline-block;background:red;width:28px;height:28px;padding:4px}@media only screen and (max-width:480px){.row{width:100%;height:100px}}</style></head><body><div class="row"><a class="item"></a><a class="item"></a><a class="item"></a><a class="item"></a><a class="item"></a></div></body></html>"#;
        let page = document(html, &Sources::new(), 2).unwrap();
        for (w, h) in [(640, 228), (360, 100)] {
            let (pixels, cut) = render(&page, w).unwrap();
            println!("{:?} cut={cut}", pixels.dimensions());
            assert!(!cut);
            assert_eq!(pixels.height(), h);
            assert_eq!(
                pixels
                    .rows()
                    .next()
                    .unwrap()
                    .filter(|px| px.0[..3] == [255, 0, 0])
                    .count(),
                180
            );
        }
    }
}
