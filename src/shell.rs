use super::*;
impl App {
    fn fullscreen(&mut self, ctx: &Context) {
        self.fullscreen = !self.fullscreen;
        if self.fullscreen && !matches!(self.tab, Tab::Variants | Tab::Clients) {
            self.tab = Tab::Clients;
        }
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
    }
    fn reset(&mut self) {
        if self.inbox.online() {
            self.tab = Tab::Inbox;
            self.status = "Delete the temporary inbox before clearing this session".into();
            return;
        }
        if self.loading.is_none()
            && confirm(
                "Clear session?",
                "Discard the open newsletters, reviews, captures and recent list?",
            )
        {
            let prefs = self.prefs;
            let fullscreen = self.fullscreen;
            *self = Self {
                prefs,
                fullscreen,
                ..Self::default()
            };
        }
    }
    fn check(&mut self) {
        let d = &mut self.docs[self.active];
        d.findings = rules::check(&d.msg.html, &d.msg.cids);
        self.status = "Checks complete".into();
    }
    fn find(&mut self) {
        self.tab = Tab::Source;
        self.focus_search = true;
    }
    fn toggle_issues(&mut self) {
        if self.tab == Tab::Clients {
            self.prefs.dock = !self.prefs.dock
        } else {
            self.tab = Tab::Clients;
            self.prefs.dock = true
        }
        self.dock_tab = 0;
    }
    fn compare_action(&mut self) {
        self.tab = if self.tab == Tab::Variants {
            Tab::Clients
        } else {
            Tab::Variants
        };
    }
    fn menu(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        macro_rules! act {
            ($u:expr,$name:expr,$code:expr) => {
                if $u.button($name).clicked() {
                    $u.close();
                    $code;
                }
            };
        }
        MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                act!(
                    ui,
                    "Import newsletter…      Ctrl+O",
                    self.open(&ctx, 0, None)
                );
                act!(ui, "Temporary inbox      Ctrl+M", self.tab = Tab::Inbox);
                act!(ui, "Import second send…", self.open(&ctx, 1, None));
                act!(ui, "Screenshot evidence…", self.tab = Tab::Evidence);
                ui.separator();
                act!(ui, "Export report…             Ctrl+E", self.export = true);
                act!(ui, "Clear session…", self.reset());
                act!(
                    ui,
                    "Exit",
                    if self.inbox.online() {
                        self.tab = Tab::Inbox;
                        self.inbox.request_exit(&ctx);
                    } else {
                        ctx.send_viewport_cmd(ViewportCommand::Close)
                    }
                );
            });
            ui.menu_button("Edit", |ui| {
                act!(ui, "Find in source…    Ctrl+F", self.find());
                act!(
                    ui,
                    "Copy decoded source",
                    ctx.copy_text(self.docs[self.active].body().to_owned())
                );
                act!(
                    ui,
                    "Copy message SHA-256",
                    ctx.copy_text(self.docs[self.active].msg.hash.clone())
                );
            });
            ui.menu_button("View", |ui| {
                ui.checkbox(&mut self.prefs.left, "Project explorer    Ctrl+B");
                ui.checkbox(&mut self.prefs.inspector, "Inspector              Ctrl+I");
                act!(ui, "Issues panel          Ctrl+J", self.toggle_issues());
                act!(ui, "Full screen             F11", self.fullscreen(&ctx));
                ui.separator();
                for (name, tab) in [
                    ("Automatic previews", Tab::Clients),
                    ("Source layout", Tab::Layout),
                    ("HTML source", Tab::Source),
                    ("MIME", Tab::Mime),
                    ("Embedded images", Tab::Assets),
                    ("Screenshots", Tab::Evidence),
                ] {
                    act!(ui, name, self.tab = tab);
                }
                ui.checkbox(&mut self.captures_only, "Captures only");
                if !self.captures_only || self.tab == Tab::Layout {
                    self.image_toggle(ui);
                }
                ui.checkbox(&mut self.prefs.dark, "Dark interface");
            });
            ui.menu_button("Compare", |ui| {
                act!(ui, "Clients & devices", self.tab = Tab::Clients);
                act!(ui, "Sending providers", self.tab = Tab::Variants);
                act!(
                    ui,
                    "Screenshot overlay / difference",
                    self.tab = Tab::Overlay
                );
                if ui
                    .selectable_label(self.tab == Tab::Layout, "Source layout")
                    .on_hover_text("Inspect HTML locally without a client profile")
                    .clicked()
                {
                    self.tab = if self.tab == Tab::Layout {
                        Tab::Clients
                    } else {
                        Tab::Layout
                    };
                }
                ui.checkbox(&mut self.prefs.sync, "Synchronize scroll");
                ui.checkbox(&mut self.prefs.night, "Dark source layout");
            });
            ui.menu_button("Tools", |ui| {
                act!(ui, "Recheck message    Ctrl+R", self.check());
                act!(ui, "Select clients…", self.settings = Some(3));
                act!(ui, "Settings…", self.settings = Some(0));
            });
            ui.menu_button("Help", |ui| {
                act!(ui, "Keyboard shortcuts", self.settings = Some(6));
                act!(ui, "Preview limitations", self.about = true);
            });
        });
    }
    fn toolbar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let wide = ui.available_width() > 1200.;
        ui.spacing_mut().interact_size.y = 28.;
        ui.horizontal(|ui| {
            if tool(ui, "\u{e700}", "Toggle project explorer   Ctrl+B") {
                self.prefs.left = !self.prefs.left
            }
            ComboBox::from_id_salt("project")
                .width(if wide { 211. } else { 142. })
                .truncate()
                .selected_text(strong(&self.docs[self.active].name))
                .show_ui(ui, |ui| {
                    for i in 0..self.docs.len() {
                        if ui
                            .selectable_label(i == self.active, &self.docs[i].name)
                            .clicked()
                        {
                            self.activate(i);
                            self.tab = Tab::Clients;
                        }
                    }
                    if ui.button("Import…").clicked() {
                        self.open(&ctx, 0, None)
                    }
                });
            ui.separator();
            if ui
                .add(
                    Button::new(strong("Import…").color(Color32::WHITE))
                        .fill(ACCENT)
                        .min_size(vec2(77., 28.)),
                )
                .on_hover_text("Open HTML or EML   Ctrl+O")
                .clicked()
            {
                self.open(&ctx, 0, None)
            }
            ui.menu_button(icon("\u{e70d}"), |ui| {
                if ui.button("Temporary inbox…").clicked() {
                    ui.close();
                    self.tab = Tab::Inbox;
                }
                if ui.button("HTML / EML — A").clicked() {
                    ui.close();
                    self.open(&ctx, 0, None)
                }
                if ui.button("HTML / EML — B").clicked() {
                    ui.close();
                    self.open(&ctx, 1, None)
                }
                if ui
                    .button("Attach local images…")
                    .on_hover_text(
                        "Select PNG / JPEG files matching the image filenames in this newsletter",
                    )
                    .clicked()
                {
                    ui.close();
                    self.attach_images(&ctx)
                }
                if ui.button("PNG / JPEG evidence").clicked() {
                    ui.close();
                    self.tab = Tab::Evidence
                }
            });
            if ui
                .selectable_label(self.tab == Tab::Variants, strong("Compare"))
                .on_hover_text("Compare two sends")
                .clicked()
            {
                self.compare_action()
            }
            let issues = self.docs[self.active].findings.len();
            if ui
                .add(Button::new(
                    strong(format!("Issues  ({issues})")).color(if self.prefs.dark {
                        ORANGE
                    } else {
                        ACCENT
                    }),
                ))
                .on_hover_text("Toggle issue table   Ctrl+J")
                .clicked()
            {
                self.toggle_issues()
            }
            ui.separator();
            if tool(ui, "\u{e738}", "Zoom out") {
                self.step_zoom(-1.)
            }
            let z = self.prefs.zoom;
            ComboBox::from_id_salt("zoom")
                .width(75.)
                .selected_text(if z == 0. {
                    "Fit".to_owned()
                } else {
                    format!("{:.0}%", z * 100.)
                })
                .show_ui(ui, |ui| {
                    for (s, v) in [
                        ("Fit width", 0.),
                        ("25%", 0.25),
                        ("50%", 0.5),
                        ("75%", 0.75),
                        ("100%  ·  actual", 1.),
                        ("125%", 1.25),
                        ("150%", 1.5),
                        ("200%", 2.),
                    ] {
                        ui.selectable_value(&mut self.prefs.zoom, v, s);
                    }
                });
            if tool(ui, "\u{e710}", "Zoom in") {
                self.step_zoom(1.)
            }
            ui.separator();
            for (n, g, h) in [
                (1, "\u{e8a7}", "Single preview"),
                (0, "\u{e8a9}", "Side by side"),
                (2, "\u{e80a}", "Two-column grid"),
            ] {
                if ui
                    .selectable_label(self.prefs.cols == n && self.tab == Tab::Clients, icon(g))
                    .on_hover_text(h)
                    .clicked()
                {
                    self.prefs.cols = n;
                    self.tab = Tab::Clients;
                }
            }
            ui.menu_button(format!("{} clients", self.prefs.mask.count_ones()), |ui| {
                if self.prefs.cols == 1 || self.tab == Tab::Variants {
                    ui.label(strong("Preview profile"));
                    for i in ORDER {
                        if ui
                            .selectable_value(&mut self.client, i, PROFILES[i].0)
                            .clicked()
                        {
                            self.prefs.mask |= 1 << i;
                            ui.close();
                        }
                    }
                    ui.separator();
                }
                self.client_choices(ui)
            });
            if wide
                && ui
                    .selectable_label(self.tab == Tab::Layout, "Source layout")
                    .on_hover_text("Inspect HTML locally without a client profile")
                    .clicked()
            {
                self.tab = if self.tab == Tab::Layout {
                    Tab::Clients
                } else {
                    Tab::Layout
                };
            }
            if wide && tool(ui, "\u{e740}", "Full screen    F11") {
                self.fullscreen(&ctx)
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tool(ui, "\u{e713}", "Settings") {
                    self.settings = Some(0)
                }
                if tool(ui, "\u{e8a0}", "Toggle inspector   Ctrl+I") {
                    self.prefs.inspector = !self.prefs.inspector;
                }
                if (!self.captures_only || self.tab == Tab::Layout) && ui.available_width() > 110. {
                    self.image_toggle(ui);
                }
                if ui.available_width() > 105. {
                    let online = self.docs.iter().any(|d| d.remote.enabled);
                    ui.label(if online && !self.inbox.online() {
                        "Online"
                    } else {
                        self.inbox.status()
                    });
                    ui.colored_label(if online { ACCENT } else { GREEN }, "●");
                }
            });
        });
    }
    fn network_status(&self) -> String {
        let online = self.docs.iter().any(|d| d.remote.enabled);
        let service = if online && !self.inbox.online() {
            "Online"
        } else {
            self.inbox.status()
        };
        format!("{service}  ·  {}", self.docs[self.active].remote.status())
    }
    fn image_toggle(&mut self, ui: &mut Ui) {
        let doc = &mut self.docs[self.active];
        if doc.remote.enabled && !doc.remote.failures.is_empty() {
            ui.menu_button(
                RichText::new(format!("{} failed", doc.remote.failures.len())).color(GOLD),
                |ui| {
                    ui.set_width(370.);
                    ui.strong("Remote image failures");
                    ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                        for (url, reason) in &doc.remote.failures {
                            let path = url.split(['?', '#']).next().unwrap_or_default();
                            ui.separator();
                            ui.strong(reason);
                            ui.label(path);
                            if ui
                                .small_button("Copy image URL")
                                .on_hover_text("The complete URL may contain tracking parameters.")
                                .clicked()
                            {
                                ui.ctx().copy_text(url.clone())
                            }
                        }
                    });
                    if ui
                        .add_enabled(!doc.remote.pending(), Button::new("Retry failed images"))
                        .clicked()
                    {
                        doc.browser = Default::default();
                        doc.remote.show(doc.layout.image_urls(), ui.ctx());
                        ui.close();
                    }
                },
            );
        }
        let mut show = doc.remote.enabled;
        if !ui
            .checkbox(&mut show, "Show images")
            .on_hover_text("Load linked images for this newsletter. Image hosts can record opens.")
            .changed()
        {
            return;
        }
        if !show {
            doc.browser = Default::default();
            doc.remote.hide();
            return;
        }
        let urls = doc.layout.image_urls();
        if urls.is_empty() {
            self.status =
                "No linked HTTPS images found. Local images already display automatically.".into();
            return;
        }
        if doc.remote.consented
            || confirm(
                "Go online to show images?",
                &format!(
                    "This newsletter will no longer be offline. MailDeck will request up to {} images from external servers. They can see your IP address and may record that you opened the email.\n\nAllow for this newsletter until you close it?",
                    urls.len()
                ),
            )
        {
            doc.browser = Default::default();
            doc.remote.show(urls, ui.ctx());
        }
    }
    fn step_zoom(&mut self, dir: f32) {
        let current = if self.prefs.zoom == 0. {
            self.sync_fit
        } else {
            self.prefs.zoom
        };
        self.prefs.zoom = ((current * 10.).round() + dir).clamp(2.5, 30.) / 10.;
    }
    pub(super) fn explorer(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(strong("Project"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if tool(ui, "\u{e710}", "Import another send") {
                        self.open(ui.ctx(), 1, None)
                    }
                });
            });
            ui.add_space(3.);
            if row(ui, "\u{e896}", &self.inbox.label(), self.tab == Tab::Inbox) {
                self.tab = Tab::Inbox;
            }
            CollapsingHeader::new(strong("Newsletters"))
                .default_open(true)
                .show(ui, |ui| {
                    for i in 0..self.docs.len() {
                        if row(
                            ui,
                            "\u{e715}",
                            &self.docs[i].name,
                            i == self.active && self.tab == Tab::Source,
                        ) {
                            self.activate(i);
                            self.tab = Tab::Clients;
                        }
                    }
                });
            CollapsingHeader::new(strong("Comparisons"))
                .default_open(true)
                .show(ui, |ui| {
                    for (glyph, title, t) in [
                        ("\u{e8ab}", "Providers", Tab::Variants),
                        ("\u{e772}", "Clients & devices", Tab::Clients),
                        ("\u{e91b}", "Pixel difference", Tab::Overlay),
                    ] {
                        if row(ui, glyph, title, self.tab == t) {
                            self.tab = t;
                        }
                    }
                });
            ui.separator();
            for (glyph, title, t) in [
                ("\u{e943}", "Source", Tab::Source),
                ("\u{e8a5}", "MIME structure", Tab::Mime),
                ("\u{eb9f}", "Embedded images", Tab::Assets),
                ("\u{e722}", "Screenshots", Tab::Evidence),
            ] {
                if row(ui, glyph, title, self.tab == t) {
                    self.tab = t;
                }
            }
            if row(ui, "\u{e898}", "Exports", self.export) {
                self.export = true
            }
            ui.add_space(8.);
            ui.separator();
            CollapsingHeader::new(strong("Recent"))
                .default_open(true)
                .show(ui, |ui| {
                    if self.recent.is_empty() {
                        small(ui, "No imports this session");
                    }
                    for p in self.recent.clone() {
                        if row(
                            ui,
                            "\u{e8e5}",
                            &p.file_name().unwrap_or_default().to_string_lossy(),
                            false,
                        ) {
                            self.open(ui.ctx(), 0, Some(p));
                        }
                    }
                });
        });
    }
    pub(super) fn shell(&mut self, ctx: &Context) {
        if self.prefs.mask & (1 << self.client) == 0 {
            self.client = self.prefs.mask.trailing_zeros() as usize
        }
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
            if matches!(
                p.extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .as_str(),
                "jpg" | "jpeg" | "png"
            ) {
                self.docs[self.active].evidence.select_profile(self.client);
                self.docs[self.active].evidence.load_file(&p, ctx);
                self.tab = Tab::Evidence;
            } else {
                self.open(ctx, usize::from(self.tab == Tab::Variants), Some(p))
            }
        }
        let key = |k| ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, k));
        if key(Key::M) {
            self.tab = Tab::Inbox;
        }
        if key(Key::O) {
            self.open(ctx, 0, None)
        }
        if key(Key::E) {
            self.export = true
        }
        if key(Key::F) {
            self.find()
        }
        if key(Key::B) {
            self.prefs.left = !self.prefs.left
        }
        if key(Key::I) {
            self.prefs.inspector = !self.prefs.inspector
        }
        if key(Key::J) {
            self.toggle_issues()
        }
        if key(Key::R) {
            self.check()
        }
        if ctx.input(|i| i.key_pressed(Key::F11)) {
            self.fullscreen(ctx)
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.fullscreen {
                self.fullscreen(ctx)
            }
            self.settings = None;
            self.about = false;
            self.export = false;
        }
        if ctx.input(|i| i.key_pressed(Key::F6)) {
            self.tab = match self.tab {
                Tab::Clients => Tab::Source,
                Tab::Source => Tab::Mime,
                Tab::Mime => Tab::Assets,
                Tab::Assets => Tab::Variants,
                Tab::Variants => Tab::Evidence,
                Tab::Evidence => Tab::Inbox,
                _ => Tab::Clients,
            };
        }
        if self.fullscreen {
            return;
        }
        let fill = ctx.style().visuals.panel_fill;
        TopBottomPanel::top("menu")
            .frame(
                Frame::new()
                    .inner_margin(Margin::symmetric(9, 1))
                    .fill(fill),
            )
            .show(ctx, |ui| self.menu(ui));
        TopBottomPanel::top("toolbar")
            .frame(
                Frame::new()
                    .inner_margin(Margin::symmetric(9, 7))
                    .fill(fill),
            )
            .show(ctx, |ui| self.toolbar(ui));
        TopBottomPanel::bottom("status")
            .frame(
                Frame::new()
                    .inner_margin(Margin::symmetric(12, 4))
                    .fill(fill),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let n = match self.tab {
                        Tab::Clients => self.visible().len(),
                        Tab::Variants if self.docs.len() == 2 => 2,
                        _ => 0,
                    };
                    ui.label(if n == 1 {
                        "1 preview".to_owned()
                    } else {
                        format!("{n} previews")
                    });
                    ui.separator();
                    let count = self.docs[self.active].findings.len();
                    ui.label(if count == 1 {
                        "1 issue".to_string()
                    } else {
                        format!("{count} issues")
                    });
                    ui.separator();
                    if self.loading.is_some() {
                        ui.spinner();
                    }
                    let same=self.tab==Tab::Clients && !self.captures_only && self.prefs.cols!=1 && self.prefs.mask&6==6 && self.docs[self.active].evidence.texture_for(1).is_none() && self.docs[self.active].evidence.texture_for(2).is_none() && self.docs[self.active].browser.identical();
                    if same {ui.label("Desktop browser layouts match").on_hover_text("The two local renderings contain identical pixels. This does not verify either client.");ui.separator();}
                    ui.add(Label::new(&self.status).truncate())
                        .on_hover_text(&self.status);
                    if let Some(line) = self.jump {
                        ui.separator();
                        ui.label(format!("Line {line}"));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        small(ui, self.network_status());
                        ui.separator();
                        small(
                            ui,
                            if self.prefs.sync {
                                "Scroll linked"
                            } else {
                                "Independent scrolling"
                            },
                        );
                        ui.separator();
                        small(
                            ui,
                            if self.tab == Tab::Layout {
                                "Source layout"
                            } else {
                                PROFILES[self.client].0
                            },
                        );
                    });
                });
            });
        self.settings_ui(ctx);
        Window::new("About MailDeck").open(&mut self.about).default_width(390.).show(ctx, |ui| {
            ui.label(concat!("MailDeck ",env!("CARGO_PKG_VERSION"),"   /   Newsletter QA"));
            ui.separator();
            ui.label("Browser previews use local Chromium with selected CSS rules. Only captures show actual client output. View → Captures only hides all browser previews.");
            ui.label("Imported screenshots are supplied by you. They are not independently verified.");
        });
    }
}
