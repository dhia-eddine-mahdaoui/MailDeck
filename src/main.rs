#![windows_subsystem = "windows"]
mod assets;
mod browser;
mod clients;
mod evidence;
mod import;
mod inbox;
mod mailtm;
mod mcp;
#[cfg(test)]
mod regression;
mod remote;
mod report;
mod rules;
mod structure;
use eframe::egui::*;
use import::Message;
use rules::Finding;
use std::{io::Read, path::PathBuf, sync::mpsc};

mod compare;
mod design;
mod inspect;
mod layout;
mod preferences;
mod responsive;
mod shaping;
mod shell;
mod workspace;
use design::*;
use preferences::Prefs;
use std::collections::HashMap;
const WIDTH: [usize; 6] = [640, 640, 640, 360, 390, 390];
const ORDER: [usize; 6] = [2, 0, 3, 5, 1, 4];
const PROFILES: [(&str, &str); 6] = [
    ("Classic Outlook", "Windows   /   640 px"),
    ("New Outlook", "Windows   /   640 px"),
    ("Gmail web", "Windows   /   640 px"),
    ("Gmail Android", "Android   /   360 px"),
    ("Gmail iOS", "iOS   /   390 px"),
    ("Apple Mail", "iOS   /   390 px"),
];

struct Doc {
    name: String,
    msg: Message,
    layout: layout::Layout,
    sample: bool,
    outlook_file: Option<tempfile::TempPath>,
    browser: browser::Preview,
    local: browser::Sources,
    remote: remote::Images,
    textures: Option<HashMap<String, TextureHandle>>,
    path: Option<PathBuf>,
    reviewed: Vec<usize>,
    css: std::sync::OnceLock<Vec<(usize, String)>>,
    assets: assets::Assets,
    eml: bool,
    structure: String,
    findings: Vec<Finding>,
    evidence: evidence::Evidence,
    lines: Vec<usize>,
}
impl Doc {
    fn new(name: String, msg: Message) -> Self {
        let findings = rules::check(&msg.html, &msg.cids);
        let body = if msg.html.is_empty() {
            &msg.plain
        } else {
            &msg.html
        };
        let lines = std::iter::once(0)
            .chain(body.bytes().enumerate().filter_map(|(n, b)| {
                (b == b'\n' || (b == b'\r' && body.as_bytes().get(n + 1) != Some(&b'\n')))
                    .then_some(n + 1)
            }))
            .collect();
        Self {
            name,
            assets: Default::default(),
            eml: false,
            structure: structure::summarize(&msg.html),
            layout: layout::Layout::parse(&msg.html, &msg.plain),
            sample: false,
            outlook_file: None,
            browser: Default::default(),
            local: Default::default(),
            remote: Default::default(),
            textures: None,
            path: None,
            reviewed: vec![],
            css: Default::default(),
            msg,
            findings,
            evidence: Default::default(),
            lines,
        }
    }
    fn sample() -> Self {
        let mut d = Self::new(
            "Form & Field — Spring Drop".into(),
            import::parse(include_bytes!("sample.html").to_vec(), false).unwrap(),
        );
        d.sample = true;
        d
    }
    fn open(path: PathBuf) -> Result<Self, String> {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(&*ext, "html" | "htm" | "eml") {
            return Err("Choose an HTML or EML file.".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .and_then(|f| f.take(10 * 1024 * 1024 + 1).read_to_end(&mut bytes))
            .map_err(|_| "Cannot read file.")?;
        let msg = import::parse(bytes, ext == "eml")?;
        let mut doc = Self::new(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            msg,
        );
        doc.path = Some(path);
        doc.eml = ext == "eml";
        Ok(doc)
    }
    fn body(&self) -> &str {
        if self.msg.html.is_empty() {
            &self.msg.plain
        } else {
            &self.msg.html
        }
    }
}
#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Inbox,
    Clients,
    Layout,
    Source,
    Mime,
    Assets,
    Variants,
    Evidence,
    Overlay,
}
struct App {
    inbox: inbox::Inbox,
    docs: Vec<Doc>,
    active: usize,
    tab: Tab,
    prefs: Prefs,
    selected: Option<usize>,
    jump: Option<usize>,
    scroll_pending: bool,
    query: String,
    high: bool,
    client: usize,
    detail: usize,
    settings: Option<usize>,
    fullscreen: bool,
    recent: Vec<PathBuf>,
    filter: String,
    dock_tab: usize,
    overlay: evidence::Overlay,
    compare: compare::Compare,
    difflines: [Option<usize>; 2],
    sync_fit: f32,
    sync_pos: f32,
    sync_next: bool,
    reveal: bool,
    captures_only: bool,
    picker: Option<clients::Picker>,
    next_file: Option<PathBuf>,
    about: bool,
    applied: Option<bool>,
    export: bool,
    status: String,
    focus_search: bool,
    loading: Option<(usize, mpsc::Receiver<Result<Doc, String>>)>,
}
impl Default for App {
    fn default() -> Self {
        Self {
            inbox: Default::default(),
            docs: vec![Doc::sample()],
            active: 0,
            tab: Tab::Clients,
            prefs: Prefs::load(),
            selected: None,
            jump: None,
            scroll_pending: false,
            query: String::new(),
            high: false,
            client: 2,
            detail: 0,
            settings: None,
            fullscreen: false,
            recent: vec![],
            filter: String::new(),
            dock_tab: 0,
            overlay: Default::default(),
            compare: Default::default(),
            difflines: [None, None],
            sync_fit: 0.5,
            sync_pos: 0.,
            sync_next: false,
            reveal: false,
            captures_only: false,
            picker: None,
            next_file: None,
            about: false,
            applied: None,
            export: false,
            status: "Sample loaded".into(),
            focus_search: false,
            loading: None,
        }
    }
}
impl App {
    fn open(&mut self, ctx: &Context, index: usize, path: Option<PathBuf>) {
        if self.loading.is_some() || self.inbox.reading() {
            return;
        }
        let Some(path) = path.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Newsletter", &["html", "htm", "eml"])
                .pick_file()
        }) else {
            return;
        };
        if let Some(doc) = self.docs.get(index)
            && (!doc.sample || doc.evidence.has_any() || !doc.reviewed.is_empty())
            && !confirm(
                "Replace newsletter?",
                "This discards the current message, its reviews and screenshot. Continue?",
            )
        {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.loading = Some((index, rx));
        self.status = "Reading message…".into();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Doc::open(path));
            ctx.request_repaint();
        });
    }
    fn install_doc(&mut self, idx: usize, doc: Doc) {
        if idx == self.docs.len() {
            self.docs.push(doc)
        } else {
            self.docs[idx] = doc
        }
        self.activate(idx);
        self.tab = if idx == 1 {
            Tab::Variants
        } else {
            Tab::Clients
        };
        if let Some(p) = self.docs[idx].path.clone() {
            self.recent.retain(|v| v != &p);
            self.recent.insert(0, p);
            self.recent.truncate(8);
        }
        self.compare.refresh(&self.docs);
        self.overlay = Default::default();
        self.picker = None;
        self.difflines = [None, None];
        self.sync_pos = 0.;
        self.sync_next = true;
        self.status = "Inspection complete".into();
    }
    fn activate(&mut self, i: usize) {
        self.active = i;
        self.selected = None;
        self.jump = None;
        self.query.clear();
        self.detail = 0;
        self.high = false;
        self.filter.clear();
    }
    fn source(&mut self, ui: &mut Ui) {
        let doc = &self.docs[self.active];
        ui.horizontal(|ui| {
            ui.heading(if doc.msg.html.is_empty() {
                "Plain text"
            } else {
                "Decoded HTML"
            });
            small(ui, "READ ONLY");
            let edit = ui.add(
                TextEdit::singleline(&mut self.query)
                    .hint_text("Find text")
                    .desired_width(145.),
            );
            if self.focus_search {
                edit.request_focus();
                self.focus_search = false;
            }
            if (ui.button("Next").clicked()
                || edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                && !self.query.is_empty()
            {
                let start = self.jump.unwrap_or(0).min(doc.lines.len());
                let body = doc.body();
                let offset = doc.lines.get(start).copied().unwrap_or(body.len());
                if let Some(pos) = body[offset..]
                    .find(&self.query)
                    .map(|n| n + offset)
                    .or_else(|| body.find(&self.query))
                {
                    self.scroll_pending = true;
                    self.jump = Some(doc.lines.partition_point(|p| *p <= pos));
                    self.selected = None;
                    self.status = "Match found".into()
                } else {
                    self.status = "No matches".into()
                }
            }
        });
        ui.separator();
        let height = ui.text_style_height(&TextStyle::Monospace);
        let mut scroll = ScrollArea::both()
            .id_salt(("source", self.active))
            .auto_shrink([false, false]);
        let target = self.jump;
        if let Some(line) = target
            && self.scroll_pending
        {
            self.scroll_pending = false;
            scroll = scroll.vertical_scroll_offset(
                (line.saturating_sub(5) as f32) * (height + ui.spacing().item_spacing.y),
            );
        }
        scroll.show_rows(ui, height, doc.lines.len(), |ui, range| {
            let body = doc.body();
            for i in range {
                let line = &body[doc.lines[i]..doc.lines.get(i + 1).copied().unwrap_or(body.len())];
                let end = line.floor_char_boundary(16384);
                let suffix = if end < line.len() {
                    " … [long line truncated · Edit > Copy decoded source for full text]"
                } else {
                    ""
                };
                let mut t = RichText::new(format!(
                    "{:5}    {}{}",
                    i + 1,
                    line[..end].trim_end(),
                    suffix
                ))
                .monospace();
                if target == Some(i + 1) {
                    t = t.background_color(ui.visuals().selection.bg_fill);
                }
                ui.add(Label::new(t).extend().selectable(true));
            }
        });
    }
}
impl eframe::App for App {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.prefs.save();
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.inbox_events(ctx);
        for doc in &mut self.docs {
            doc.remote.poll(ctx);
        }
        if let Some((idx, rx)) = self.loading.take() {
            match rx.try_recv() {
                Ok(Ok(doc)) => {
                    self.install_doc(idx, doc);
                    if idx == 0
                        && let Some(second) = self.next_file.take()
                    {
                        self.open(ctx, 1, Some(second));
                    }
                }
                Ok(Err(e)) => {
                    self.next_file = None;
                    self.status = e;
                }
                Err(mpsc::TryRecvError::Empty) => self.loading = Some((idx, rx)),
                Err(_) => self.status = "Import failed".into(),
            }
        }
        if self.applied != Some(self.prefs.dark) {
            ctx.set_style(design::style(self.prefs.dark));
            self.applied = Some(self.prefs.dark);
        }
        self.shell(ctx);
        self.panels(ctx);
        if let Some(picker) = &mut self.picker
            && !picker.show(ctx, &mut self.docs)
        {
            self.picker = None;
        }
        if self.export {
            let mut close = false;
            Window::new("Export redacted report").collapsible(false).resizable(false).default_width(410.).show(ctx, |ui| {
                ui.label(format!("Includes all six profiles for {} message(s), findings, line numbers, byte counts and SHA-256 hashes of messages and attached captures.", self.docs.len()));
                ui.label("Excludes filenames, labels, headers, body text, URLs, capture notes and images.");
                ui.horizontal(|ui| {
                    for ext in ["html", "json"] {
                        if ui.button(format!("Save {}", ext.to_uppercase())).clicked()
                            && let Some(path) = rfd::FileDialog::new().set_file_name(format!("MailDeck-report.{ext}")).add_filter(ext, &[ext]).save_file()
                        {
                            self.status = if std::fs::write(path, report::build(&self.docs, ext == "json")).is_ok() { "Report saved" } else { "Unable to save report" }.into();
                            close = true;
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        close = true
                    }
                });
            });
            if close {
                self.export = false
            }
        }
    }
}
fn main() -> eframe::Result {
    if std::env::args_os().nth(1).is_some_and(|arg| arg == "--mcp") {
        if mcp::serve(std::io::stdin().lock(), std::io::stdout().lock()).is_err() {
            std::process::exit(1)
        }
        return Ok(());
    }
    let mut rgba = Vec::new();
    for y in 0i32..64 {
        for x in 0i32..64 {
            let edge = (9..55).contains(&x)
                && (15..49).contains(&y)
                && (!(13..=50).contains(&x)
                    || !(19..=44).contains(&y)
                    || (y - 35 + (x - 32).abs() * 3 / 4).abs() < 3);
            rgba.extend_from_slice(if edge {
                &[255, 255, 255, 255]
            } else {
                &[184, 82, 32, 255]
            });
        }
    }
    let opts = eframe::NativeOptions {
        // Preserve original channel values in 100% client captures.
        dithering: false,
        viewport: ViewportBuilder::default()
            .with_icon(IconData {
                rgba,
                width: 64,
                height: 64,
            })
            .with_inner_size([1660., 960.])
            .with_min_inner_size([1024., 700.]),
        ..Default::default()
    };
    eframe::run_native(
        "MailDeck — Newsletter QA",
        opts,
        Box::new(|cc| {
            let ctx = &cc.egui_ctx;
            design::fonts(ctx);
            let mut app = App::default();
            if let Some(p) = std::env::args_os().nth(1) {
                if p == "--review" {
                    let args: Vec<_> = std::env::args_os().skip(2).collect();
                    let result = (|| -> Result<Doc, String> {
                        let [file, gmail, ga, outlook, oa] = args.as_slice() else {
                            return Err("Expected an EML, Gmail image and region, then Outlook image and region.".into());
                        };
                        let mut doc = Doc::open(file.into())?;
                        doc.evidence.import_region(
                            2,
                            gmail.as_ref(),
                            &ga.to_string_lossy(),
                            ctx,
                        )?;
                        doc.evidence.import_region(
                            1,
                            outlook.as_ref(),
                            &oa.to_string_lossy(),
                            ctx,
                        )?;
                        doc.evidence.select_profile(2);
                        Ok(doc)
                    })();
                    match result {
                        Ok(doc) => {
                            app.install_doc(0, doc);
                            app.captures_only = true;
                            app.prefs.mask = 6;
                            app.prefs.cols = 0;
                            app.status = "Imported Gmail and Outlook regions".into();
                        }
                        Err(error) => app.status = error,
                    }
                    return Ok(Box::new(app));
                }
                if p == "--inbox" {
                    app.tab = Tab::Inbox;
                    return Ok(Box::new(app));
                }
                app.next_file = std::env::args_os().nth(2).map(PathBuf::from);
                app.open(ctx, 0, Some(p.into()));
            }
            Ok(Box::new(app))
        }),
    )
}
#[test]
fn source_consistency() {
    assert!(rules::check("", &[]).is_empty());
    let html = "<p>one</p>\r<img src='x'>\r\n<div style=\"background:url('//example.invalid/a')\">";
    let d = Doc::new(
        String::new(),
        import::parse(html.as_bytes().to_vec(), false).unwrap(),
    );
    assert_eq!(d.lines.len(), 3);
    assert!(d.findings.iter().any(|f| f.id == "alt" && f.line == 2));
    assert!(d.findings.iter().any(|f| f.id == "remote" && f.line == 3));
}

#[cfg(test)]
mod ui_tests;
