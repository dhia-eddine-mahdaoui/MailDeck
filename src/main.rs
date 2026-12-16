#![windows_subsystem = "windows"]
mod assets;
mod evidence;
mod import;
#[cfg(test)]
mod regression;
mod report;
mod rules;
mod structure;
use eframe::egui::*;
use import::Message;
use rules::Finding;
use std::{io::Read, path::PathBuf, sync::mpsc, time::Duration};

const TEAL: Color32 = Color32::from_rgb(36, 95, 91);
const MUTED: Color32 = Color32::from_rgb(88, 103, 104);
const RED: Color32 = Color32::from_rgb(162, 61, 53);
const GOLD: Color32 = Color32::from_rgb(151, 90, 21);
const BG: Color32 = Color32::from_rgb(244, 245, 244);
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
            msg,
            findings,
            evidence: Default::default(),
            lines,
        }
    }
    fn sample() -> Self {
        Self::new(
            "Winter dispatch  ·  Sample".into(),
            import::parse(include_bytes!("sample.html").to_vec(), false).unwrap(),
        )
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
    Clients,
    Source,
    Mime,
    Assets,
    Variants,
    Evidence,
}
struct App {
    docs: Vec<Doc>,
    active: usize,
    tab: Tab,
    mask: u8,
    selected: Option<usize>,
    jump: Option<usize>,
    scroll_pending: bool,
    query: String,
    high: bool,
    inspector: bool,
    export: bool,
    status: String,
    focus_search: bool,
    loading: Option<(usize, mpsc::Receiver<Result<Doc, String>>)>,
    diff: String,
    diff_mode: usize,
}
impl Default for App {
    fn default() -> Self {
        Self {
            docs: vec![Doc::sample()],
            active: 0,
            tab: Tab::Clients,
            mask: 63,
            selected: None,
            jump: None,
            scroll_pending: false,
            query: String::new(),
            high: false,
            inspector: true,
            export: false,
            status: "Sample loaded".into(),
            focus_search: false,
            loading: None,
            diff: String::new(),
            diff_mode: 0,
        }
    }
}
fn small(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).size(12.).color(MUTED).strong());
}
fn panel() -> Frame {
    Frame::new().fill(Color32::WHITE).inner_margin(14)
}
fn severity(f: &Finding) -> RichText {
    if f.high {
        RichText::new("HIGH").color(RED)
    } else {
        RichText::new("WARN").color(GOLD)
    }
    .size(11.)
    .strong()
}
impl App {
    fn open(&mut self, ctx: &Context, index: usize, path: Option<PathBuf>) {
        if self.loading.is_some() {
            return;
        }
        let Some(path) = path.or_else(|| {
            rfd::FileDialog::new()
                .add_filter("Newsletter", &["html", "htm", "eml"])
                .pick_file()
        }) else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.loading = Some((index, rx));
        self.status = "Reading message…".into();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Doc::open(path));
            ctx.request_repaint();
        });
    }
    fn activate(&mut self, i: usize) {
        self.active = i;
        self.selected = None;
        self.jump = None;
        self.query.clear();
    }
    fn select(&mut self, i: usize) {
        self.selected = Some(i);
        self.scroll_pending = true;
        self.jump = Some(self.docs[self.active].findings[i].line);
        self.tab = Tab::Source;
        self.inspector = true;
    }
    fn refresh_diff(&mut self) {
        self.diff.clear();
        if self.docs.len() != 2 {
            return;
        }
        let mode = self.diff_mode;
        fn part(d: &Doc, mode: usize) -> &str {
            match mode {
                1 => &d.msg.mime,
                2 => &d.msg.plain,
                3 => &d.structure,
                _ => &d.msg.html,
            }
        }
        let a = part(&self.docs[0], mode);
        let b = part(&self.docs[1], mode);
        if a == b {
            self.diff = if a.is_empty() {
                "Neither message contains this part."
            } else {
                "No differences in this part."
            }
            .into();
            return;
        }
        if a.len() + b.len() > 2_000_000 || a.lines().chain(b.lines()).take(50001).count() > 50000 {
            self.diff = "Too large for interactive diff. Inspect individual sources.".into();
            return;
        }
        self.diff = similar::TextDiff::configure()
            .timeout(Duration::from_millis(350))
            .diff_lines(a, b)
            .unified_diff()
            .header("A", "B")
            .to_string();
    }
    fn inspector(&mut self, ui: &mut Ui) {
        let doc = &self.docs[self.active];
        let hits: Vec<_> = doc
            .findings
            .iter()
            .enumerate()
            .filter(|(_, f)| f.mask & self.mask != 0 && (!self.high || f.high))
            .collect();
        ui.horizontal(|ui| {
            ui.heading(format!("Issues  {}", hits.len()));
            ui.checkbox(&mut self.high, "High only")
        });
        ui.separator();
        let mut pick = None;
        if hits.is_empty() {
            ui.label("No matching findings. Client behavior remains unverified.");
        }
        ScrollArea::vertical().show(ui, |ui| {
            for (i, f) in hits {
                ui.horizontal(|ui| {
                    ui.label(severity(f));
                    small(ui, format!("{}   /   Line {}", f.id, f.line));
                });
                if ui
                    .selectable_label(self.selected == Some(i), RichText::new(f.title).strong())
                    .clicked()
                {
                    pick = Some(i)
                }
                if self.selected == Some(i) {
                    ui.label(f.fix);
                    small(ui, report::audience(f.mask));
                }
                ui.separator();
            }
        });
        if let Some(i) = pick {
            self.select(i)
        }
    }
    fn clients(&mut self, ui: &mut Ui) {
        let d = &self.docs[self.active];
        ui.heading("Client checks");
        if d.msg.html.is_empty() {
            ui.label("This message has only plain text. Open Source to read it.");
            return;
        }
        ui.label("Static analysis only. Layout and client behavior are unverified.");
        ui.add_space(8.);
        let mut pick = None;
        ScrollArea::vertical().show(ui, |ui| {
            let visible: Vec<_> = (0..6).filter(|i| self.mask & (1 << i) != 0).collect();
            let cols = if ui.available_width() > 800. {
                3
            } else if ui.available_width() > 480. {
                2
            } else {
                1
            };
            for row in visible.chunks(cols) {
                ui.columns(cols, |uis| {
                    for (&i, col) in row.iter().zip(uis) {
                        panel()
                            .stroke(Stroke::new(1., Color32::from_gray(218)))
                            .show(col, |ui| {
                                ui.set_width(ui.available_width());
                                ui.set_min_height(167.);
                                ui.label(RichText::new(PROFILES[i].0).size(17.).strong());
                                small(ui, PROFILES[i].1);
                                ui.separator();
                                let list: Vec<_> = d
                                    .findings
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, f)| f.mask & (1 << i) != 0)
                                    .collect();
                                let n = list.iter().filter(|(_, f)| f.high).count();
                                ui.label(
                                    RichText::new(format!(
                                        "{} high    {} warnings",
                                        n,
                                        list.len() - n
                                    ))
                                    .color(if n > 0 { RED } else { TEAL })
                                    .strong(),
                                );
                                let mut sorted = list;
                                sorted.sort_by_key(|(_, f)| !f.high);
                                for (j, f) in sorted.iter().take(3) {
                                    if ui
                                        .add(
                                            Label::new(
                                                RichText::new(format!("L{}   {}", f.line, f.title))
                                                    .color(TEAL),
                                            )
                                            .truncate()
                                            .sense(Sense::click()),
                                        )
                                        .on_hover_text(f.fix)
                                        .clicked()
                                    {
                                        pick = Some(*j)
                                    }
                                }
                                for _ in sorted.len()..3 {
                                    ui.label(" ");
                                }
                                if ui.small_button("Inspect client").clicked() {
                                    self.mask = 1 << i;
                                    self.high = false;
                                    self.inspector = true;
                                }
                            });
                    }
                });
                ui.add_space(8.);
            }
            if let Some((idx, f)) = d
                .findings
                .iter()
                .enumerate()
                .find(|(_, f)| f.mask & self.mask != 0)
            {
                ui.add_space(6.);
                panel().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        small(ui, "SOURCE");
                        ui.label(severity(f));
                        ui.strong(f.title);
                        if ui.button(format!("Go to line {}", f.line)).clicked() {
                            pick = Some(idx)
                        }
                    });
                    ui.label(f.fix);
                    ui.separator();
                    for (i, &start) in d
                        .lines
                        .iter()
                        .enumerate()
                        .skip(f.line.saturating_sub(3))
                        .take(5)
                    {
                        let line =
                            &d.body()[start..d.lines.get(i + 1).copied().unwrap_or(d.body().len())];
                        let t = RichText::new(format!(
                            "{:4}    {}",
                            i + 1,
                            line.chars().take(240).collect::<String>().trim_end()
                        ))
                        .monospace();
                        ui.add(
                            Label::new(if i + 1 == f.line {
                                t.background_color(Color32::from_rgb(250, 231, 178))
                            } else {
                                t.color(MUTED)
                            })
                            .truncate(),
                        );
                    }
                });
            } else if d.msg.html.is_empty() {
                ui.label("Plain-text message. HTML checks do not apply.");
            }
        });
        if let Some(i) = pick {
            self.high = false;
            self.select(i)
        }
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
                let mut t =
                    RichText::new(format!("{:5}    {}", i + 1, line.trim_end())).monospace();
                if target == Some(i + 1) {
                    t = t.background_color(Color32::from_rgb(250, 231, 178));
                }
                ui.add(Label::new(t).extend().selectable(true));
            }
        });
    }
    fn variants(&mut self, ui: &mut Ui) {
        ui.heading("Compare messages");
        if self.docs.len() < 2 {
            ui.label("Open a second HTML or delivered EML to compare decoded content and MIME structure.");
            if ui.button("Add variant B").clicked() {
                self.open(ui.ctx(), 1, None)
            }
            return;
        }
        ui.columns(2, |cols| {
            for (i, col) in cols.iter_mut().enumerate() {
                let d = &mut self.docs[i];
                small(col, if i == 0 { "VARIANT A" } else { "VARIANT B" });
                col.text_edit_singleline(&mut d.name);
                col.label(format!(
                    "{} HTML bytes   /   {} findings",
                    d.msg.html.len(),
                    d.findings.len()
                ));
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            for (i, s) in ["HTML", "MIME", "Plain text", "Structure"]
                .iter()
                .enumerate()
            {
                if ui.selectable_value(&mut self.diff_mode, i, *s).changed() {
                    self.refresh_diff()
                }
            }
        });
        ScrollArea::both().show_rows(
            ui,
            ui.text_style_height(&TextStyle::Monospace),
            self.diff.lines().count(),
            |ui, range| {
                for line in self.diff.lines().skip(range.start).take(range.len()) {
                    let color = match line.as_bytes().first() {
                        Some(b'+') => TEAL,
                        Some(b'-') => RED,
                        _ => MUTED,
                    };
                    ui.add(Label::new(RichText::new(line).monospace().color(color)).extend());
                }
            },
        );
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some((idx, rx)) = self.loading.take() {
            match rx.try_recv() {
                Ok(Ok(doc)) => {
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
                    self.refresh_diff();
                    self.status = "Inspection complete".into();
                }
                Ok(Err(e)) => self.status = e,
                Err(mpsc::TryRecvError::Empty) => self.loading = Some((idx, rx)),
                Err(_) => self.status = "Import failed".into(),
            }
        }
        let key = |k| ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, k));
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            self.open(ctx, 0, Some(p))
        }
        if key(Key::O) {
            self.open(ctx, 0, None)
        }
        if key(Key::E) {
            self.export = true
        }
        if key(Key::F) {
            self.tab = Tab::Source;
            self.focus_search = true;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.export = false;
            self.query.clear();
        }
        if ctx.input(|i| i.key_pressed(Key::F6)) {
            self.tab = match self.tab {
                Tab::Clients => Tab::Source,
                Tab::Source => Tab::Mime,
                Tab::Mime => Tab::Assets,
                Tab::Assets => Tab::Variants,
                Tab::Variants => Tab::Evidence,
                Tab::Evidence => Tab::Clients,
            };
        }
        TopBottomPanel::top("toolbar")
            .frame(panel())
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("MailDeck").size(20.).color(TEAL).strong());
                    ui.separator();
                    if ui
                        .button("Open file")
                        .on_hover_text("Replace A  •  Ctrl+O")
                        .clicked()
                    {
                        self.open(ctx, 0, None)
                    }
                    if ui.button("Add / replace B").clicked() {
                        self.open(ctx, 1, None)
                    }
                    if ui.button("Recheck").clicked() || key(Key::R) {
                        let d = &mut self.docs[self.active];
                        d.findings = rules::check(&d.msg.html, &d.msg.cids);
                        self.status = "Rechecked in-memory source".into();
                    }
                    ui.separator();
                    for (s, t) in [
                        ("Clients", Tab::Clients),
                        ("Source", Tab::Source),
                        ("MIME", Tab::Mime),
                        ("Images", Tab::Assets),
                        ("Compare A/B", Tab::Variants),
                        ("Evidence", Tab::Evidence),
                    ] {
                        ui.selectable_value(&mut self.tab, t, s);
                    }
                    ui.separator();
                    ui.toggle_value(&mut self.inspector, "Issues");
                    if ui
                        .add(
                            Button::new(RichText::new("Export report").color(Color32::WHITE))
                                .fill(TEAL),
                        )
                        .clicked()
                    {
                        self.export = true
                    }
                });
            });
        TopBottomPanel::bottom("status")
            .frame(Frame::new().fill(TEAL).inner_margin(7))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.visuals_mut().override_text_color = Some(Color32::WHITE);
                    ui.label("Local session    /    No remote content    /    Rules v1");
                    ui.separator();
                    ui.label(&self.status);
                });
            });
        SidePanel::left("clients")
            .default_width(190.)
            .width_range(165.0..=320.)
            .frame(panel())
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    small(ui, "MESSAGES");
                    ui.add_space(4.);
                    for i in 0..self.docs.len() {
                        let text =
                            format!("{}   {}", if i == 0 { "A" } else { "B" }, self.docs[i].name);
                        if ui
                            .add(Button::selectable(i == self.active, text).truncate())
                            .clicked()
                        {
                            self.activate(i);
                        }
                    }
                    let d = &self.docs[self.active];
                    ui.add_space(4.);
                    ui.label(format!(
                        "{} bytes original\n{} bytes HTML\n{} CID  /  {} attachments",
                        d.msg.raw.len(),
                        d.msg.html.len(),
                        d.msg.cids.len(),
                        d.msg.attachments
                    ));
                    ui.add_space(12.);
                    ui.separator();
                    small(ui, "CLIENTS");
                    ui.add_space(5.);
                    for (i, p) in PROFILES.iter().enumerate() {
                        let bit = 1 << i;
                        let mut on = self.mask & bit != 0;
                        if ui.checkbox(&mut on, p.0).changed() && self.mask != bit {
                            self.mask ^= bit;
                        }
                    }
                    if ui.button("Select all").clicked() {
                        self.mask = 63
                    }
                    ui.add_space(14.);
                    ui.separator();
                    small(ui, "EVIDENCE");
                    ui.label(if d.evidence.hash().is_some() {
                        "User capture attached"
                    } else {
                        "No screenshot attached"
                    });
                    if ui.button("View evidence").clicked() {
                        self.tab = Tab::Evidence
                    }
                    ui.add_space(14.);
                    if ui
                        .add_enabled(self.loading.is_none(), Button::new("Clear session"))
                        .on_hover_text("Discard both messages and captures, then restore sample")
                        .clicked()
                    {
                        *self = Self::default();
                    }
                });
            });
        if self.inspector && self.tab != Tab::Evidence && self.tab != Tab::Variants {
            SidePanel::right("issues")
                .default_width(258.)
                .width_range(200.0..=400.)
                .frame(panel())
                .show(ctx, |ui| self.inspector(ui));
        }
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(16))
            .show(ctx, |ui| match self.tab {
                Tab::Clients => self.clients(ui),
                Tab::Source => self.source(ui),
                Tab::Assets=>{let doc=&mut self.docs[self.active]; if doc.eml{doc.assets.ui(ui,&doc.msg.raw)}else{ui.heading("Embedded images");ui.label("Open a delivered EML with embedded PNG or JPEG images. Remote URLs stay offline.");}},Tab::Mime => {
                    ui.heading("Message structure");
                    let d = &self.docs[self.active];
                    ui.label(format!("SHA-256   {}", d.msg.hash));
                    ui.separator();
                    ScrollArea::both().show(ui, |ui| {
                        ui.monospace(&d.msg.mime);
                        ui.separator();
                        ui.monospace(&d.msg.plain);
                    });
                }
                Tab::Variants => self.variants(ui),
                Tab::Evidence => self.docs[self.active].evidence.ui(ui),
            });
        if self.export {
            let mut close = false;
            Window::new("Export redacted report").collapsible(false).resizable(false).default_width(410.).show(ctx,|ui|{
 ui.label(format!("Includes all six profiles for {} message(s), findings, line numbers, byte counts and SHA-256 hashes of messages and attached captures.",self.docs.len()));
 ui.label("Excludes filenames, labels, headers, body text, URLs, capture notes and images.");
 ui.horizontal(|ui|{
 for ext in ["html","json"]{if ui.button(format!("Save {}",ext.to_uppercase())).clicked()&&let Some(path)=rfd::FileDialog::new().set_file_name(format!("MailDeck-report.{ext}")).add_filter(ext,&[ext]).save_file(){
 self.status=if std::fs::write(path,report::build(&self.docs,ext=="json")).is_ok(){"Report saved"}else{"Unable to save report"}.into();close=true;
 }}
 if ui.button("Cancel").clicked(){close=true}
 });
 });
            if close {
                self.export = false
            }
        }
    }
}
fn main() -> eframe::Result {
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
                &[36, 95, 91, 255]
            });
        }
    }
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(IconData {
                rgba,
                width: 64,
                height: 64,
            })
            .with_inner_size([1440., 900.])
            .with_min_inner_size([1024., 700.]),
        ..Default::default()
    };
    eframe::run_native(
        "MailDeck",
        opts,
        Box::new(|cc| {
            let ctx = &cc.egui_ctx;
            let mut fonts = FontDefinitions::default();
            for (family, path) in [
                (FontFamily::Proportional, r"C:\Windows\Fonts\segoeui.ttf"),
                (FontFamily::Monospace, r"C:\Windows\Fonts\consola.ttf"),
            ] {
                if let Ok(data) = std::fs::read(path) {
                    fonts
                        .font_data
                        .insert(path.into(), FontData::from_owned(data).into());
                    fonts
                        .families
                        .get_mut(&family)
                        .unwrap()
                        .insert(0, path.into());
                }
            }
            ctx.set_fonts(fonts);
            ctx.set_visuals(Visuals::light());
            ctx.style_mut(|s| {
                s.visuals.override_text_color = Some(Color32::from_rgb(32, 41, 42));
                s.visuals.selection.bg_fill = Color32::from_rgb(202, 229, 222);
                s.visuals.selection.stroke = Stroke::new(1., TEAL);
                s.visuals.widgets.inactive.weak_bg_fill = BG;
                s.spacing.item_spacing = vec2(7., 7.);
                s.spacing.button_padding = vec2(8., 6.);
                for t in [TextStyle::Body, TextStyle::Button] {
                    s.text_styles.insert(t, FontId::proportional(14.));
                }
            });
            Ok(Box::new(App::default()))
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
