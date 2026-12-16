use super::*;
impl Doc {
    pub(super) fn hydrate(&mut self, ctx: &Context) {
        if self.textures.is_some() {
            return;
        }
        let mut images = HashMap::new();
        if self.sample {
            self.local.insert(
                "chair.jpg".into(),
                include_bytes!("chair.jpg").as_slice().into(),
            );
            let pixels = image::load_from_memory(include_bytes!("chair.jpg"))
                .unwrap()
                .into_rgba8();
            let im = ColorImage::from_rgba_unmultiplied(
                [pixels.width() as usize, pixels.height() as usize],
                pixels.as_raw(),
            );
            images.insert(
                "chair.jpg".into(),
                ctx.load_texture("Oak chair", im, TextureOptions::LINEAR),
            );
        } else if self.eml {
            images = assets::textures(&mut self.local, ctx, &self.msg.raw)
        }
        self.textures = Some(images);
    }
}
impl App {
    pub(super) fn attach_images(&mut self, ctx: &Context) {
        let Some(files) = rfd::FileDialog::new()
            .add_filter("Newsletter images", &["jpg", "png", "jpeg"])
            .pick_files()
        else {
            return;
        };
        let doc = &mut self.docs[self.active];
        doc.hydrate(ctx);
        let map = doc.textures.as_mut().unwrap();
        let mut count = 0;
        let mut error = "";
        for path in files.into_iter().take(24) {
            match assets::local(ctx, &path) {
                Ok((key, t, bytes)) => {
                    if map
                        .values()
                        .map(|v| v.size()[0] * v.size()[1])
                        .sum::<usize>()
                        + t.size()[0] * t.size()[1]
                        > 12_000_000
                        || map.len() >= 48
                    {
                        error = "Image budget reached";
                        break;
                    }
                    if map.contains_key(&key)
                        && !confirm(
                            "Replace local image?",
                            "Replace the session copy of the image with this filename?",
                        )
                    {
                        continue;
                    }
                    doc.local.insert(key.clone(), bytes);
                    doc.browser = Default::default();
                    map.insert(key, t);
                    count += 1;
                }
                Err(e) => error = e,
            }
        }
        self.status = format!("{count} local image(s) added by filename. {error}");
        if self.tab != Tab::Variants {
            self.tab = Tab::Clients
        }
    }

    pub(super) fn panels(&mut self, ctx: &Context) {
        let compare = self.tab == Tab::Variants && self.docs.len() == 2;
        let chrome = !self.fullscreen;
        let frame = || {
            Frame::new()
                .inner_margin(10)
                .fill(ctx.style().visuals.panel_fill)
        };
        if chrome && self.prefs.left {
            let r = SidePanel::left("explorer")
                .default_width(self.prefs.left_w)
                .width_range(155.0..=320.)
                .frame(frame())
                .show(ctx, |ui| self.explorer(ui));
            self.prefs.left_w = r.response.rect.width();
        }
        if chrome
            && self.prefs.inspector
            && matches!(self.tab, Tab::Clients | Tab::Source | Tab::Layout)
        {
            let r = SidePanel::right("inspector")
                .default_width(self.prefs.right_w)
                .width_range(250.0..=460.)
                .frame(frame())
                .show(ctx, |ui| self.inspector(ui));
            self.prefs.right_w = r.response.rect.width();
        }
        if chrome && (compare || matches!(self.tab, Tab::Clients | Tab::Layout) && self.prefs.dock)
        {
            let r = TopBottomPanel::bottom("dock")
                .resizable(true)
                .default_height(self.prefs.dock_h)
                .height_range(110.0..=ctx.available_rect().height() * 0.65)
                .frame(frame())
                .show(ctx, |ui| {
                    if compare {
                        if let Some(lines) = self.compare.ui(ui, &mut self.docs) {
                            self.difflines = lines;
                            self.reveal = true;
                        }
                    } else {
                        self.issues(ui)
                    }
                });
            self.prefs.dock_h = r.response.rect.height();
        }
        let canvas = matches!(self.tab, Tab::Clients | Tab::Variants | Tab::Layout);
        CentralPanel::default().frame(if canvas { Frame::new().fill(if self.prefs.dark { Color32::from_rgb(52, 54, 56) } else { Color32::from_gray(221) }).inner_margin(7) } else { frame() }).show(ctx, |ui| match self.tab {
            Tab::Inbox=>self.inbox_ui(ui),
            Tab::Clients | Tab::Layout => self.canvas(ui, false),
            Tab::Variants if compare => self.canvas(ui, true),
            Tab::Variants => {
                ui.vertical_centered(|ui| {
                    ui.add_space(70.);
                    ui.heading("Compare two sends");
                    ui.label("Import a second HTML or EML to compare it with the current newsletter.");
                    if ui.button("Import second message…").clicked() {
                        self.open(ctx, 1, None)
                    }
                });
            }
            Tab::Overlay => {
                let two=self.docs.len()==2;
                let i=if two{self.client}else{2};
                let j=if two{i}else{1};
                let k=usize::from(two);
                let captures=if two {self.docs.iter().all(|d|d.evidence.texture().is_some())}
                else {self.docs[0].evidence.texture_for(i).is_some()&&self.docs[0].evidence.texture_for(j).is_some()};
                if !captures && !self.captures_only && browser::profile(i).is_some() {
                    for (doc,index) in [(0,i),(k,j)] {
                        self.docs[doc].hydrate(ui.ctx());
                        self.docs[doc].prepare(index,ui.ctx());
                    }
                    self.overlay.browser(ui,&self.docs[0].browser,i,&self.docs[k].browser,j);
                }else if two{
                    self.overlay.ui(ui, &self.docs[0].evidence, &self.docs[1].evidence)
                } else {
                    self.overlay.clients(ui,&self.docs[0].evidence);
                }
            }
            Tab::Source => self.source(ui),
            Tab::Assets => {
                let doc = &mut self.docs[self.active];
                if doc.eml {
                    doc.assets.ui(ui, &doc.msg.raw)
                } else {
                    ui.label("Embedded images are available for EML messages with PNG or JPEG Content-ID parts.");
                }
            }
            Tab::Mime => {
                let d = &self.docs[self.active];
                ui.heading("Message structure");
                ui.label(format!("{} bytes   /   {} attachments   /   {} Content-IDs", d.msg.raw.len(), d.msg.attachments, d.msg.cids.len()));
                ui.monospace(&d.msg.hash);
                ui.separator();
                ScrollArea::both().show(ui, |ui| {
                    ui.monospace(&d.msg.mime);
                    ui.separator();
                    ui.monospace(&d.msg.plain);
                });
            }
            Tab::Evidence => {
 let e=&mut self.docs[self.active].evidence;
 e.ui(ui);
 self.client=e.profile();
 if e.texture().is_some(){self.prefs.mask|=1<<self.client;}
 },
        });
    }
    pub(super) fn visible(&self) -> Vec<usize> {
        if self.prefs.cols == 1 {
            return vec![self.client];
        }
        ORDER
            .into_iter()
            .filter(|i| self.prefs.mask & (1 << i) != 0)
            .collect()
    }
    fn canvas(&mut self, ui: &mut Ui, compare: bool) {
        let source = self.tab == Tab::Layout;
        let clients = if source {
            vec![self.client]
        } else if compare {
            vec![self.client; 2]
        } else {
            self.visible()
        };
        let n = clients.len();
        let cols = if compare || self.prefs.cols == 0 {
            n
        } else {
            self.prefs.cols.min(n)
        };
        let rows = n.div_ceil(cols);
        let available = ui.available_size();
        let width = ((available.x + 6.) / cols as f32 - 6.).max(225.);
        let height = ((available.y + 6.) / rows as f32 - 6.).max(106.);
        let sync = self.sync_next;
        self.sync_next = false;
        let pos = self.sync_pos;
        let reveal = self.reveal;
        self.reveal = false;
        let canvas = ScrollArea::both().id_salt("canvas");
        canvas.show(ui, |ui| {
            let origin = ui.cursor().min;
            for (index, i) in clients.into_iter().enumerate() {
                let doc = if compare { index } else { self.active };
                let area = Rect::from_min_size(
                    origin
                        + vec2(
                            (index % cols) as f32 * (width + 6.),
                            (index / cols) as f32 * (height + 6.),
                        ),
                    vec2(width, height),
                );
                ui.scope_builder(
                    UiBuilder::new().id_salt(("pane", doc, i)).max_rect(area),
                    |ui| {
                        ui.set_clip_rect(ui.clip_rect().intersect(area));
                        let d = &mut self.docs[doc];
                        let evidence=d.evidence.texture_for(i).filter(|_|!source).cloned();
                        let captured=evidence.is_some();
                        let profile=browser::profile(i).filter(|_|!captured && !source && !self.captures_only);
                        if source || profile.is_some(){d.hydrate(ui.ctx());}
                        if profile.is_some(){d.prepare(i,ui.ctx());}
                        let texture=evidence;
                        let page=profile.and_then(|_|d.browser.page(i));
                        let missing=!source&&!captured&&profile.is_none();
                        let title=if source{"Source layout".to_owned()}else if compare{format!("{} / {}",if doc==0{"A"}else{"B"},d.name)}else{profile.unwrap_or(PROFILES[i].0).to_owned()};
                        let detail=if missing{"Window or screenshot required".to_owned()}
                        else if let Some(mode)=profile{
                            if compare {format!("{} · {} px",mode,WIDTH[i])}
                            else if i==1 && page.is_some() {format!("{} · 640 px · Fades off",d.browser.note(i))}else{format!("{} · {} px",d.browser.note(i),WIDTH[i])}
                        }else if let Some(t)=&texture{format!("{} · {} × {} px",PROFILES[i].0,t.size()[0],t.size()[1])}
                        else{format!("Local HTML · 640 px · {}",if self.prefs.night{"Dark"}else{"Light"})};
                        let p = ui.painter().clone();
                        p.rect_filled(
                            area,
                            3,
                            if self.prefs.night && source {
                                Color32::from_gray(31)
                            } else {
                                PAPER
                            },
                        );
                        let header = Rect::from_min_size(area.min, vec2(width, 62.));
                        p.rect_filled(header, 3, Color32::from_rgb(240, 239, 237));
                        p.hline(
                            header.x_range(),
                            header.bottom(),
                            (1., Color32::from_gray(195)),
                        );
                        let origin = header.min;
                        ui.scope_builder(
                            UiBuilder::new().max_rect(Rect::from_min_size(
                                origin + vec2(10., 17.),
                                vec2(23., 24.),
                            )),
                            |ui| {
                                if !(source || i==5 && profile.is_some()) {
                                    logo(ui, i)
                                } else {
                                    ui.label(icon("\u{eb9f}").color(INK));
                                }
                            },
                        );
                        let tx = origin + vec2(40., 17.);
                        let label = if profile.is_some() {"Browser"} else if missing {
                            "No capture"
                        } else if captured && d.evidence.is_crop(i) {
                            "Window crop"
                        } else if captured {
                            "Imported"
                        } else {
                            "Local"
                        };
                        let right = header.right() - 9.;
                        let badge = p.text(
                            pos2(right, tx.y),
                            Align2::RIGHT_CENTER,
                            label,
                            FontId::proportional(11.),
                            MUTED,
                        );
                        p.rect_stroke(
                            badge.expand2(vec2(4., 2.)),
                            2,
                            (1., Color32::from_gray(191)),
                            StrokeKind::Outside,
                        );
                        let clip =
                            Rect::from_min_max(origin, pos2(badge.left() - 6., origin.y + 32.))
                                .intersect(ui.clip_rect());
                        p.with_clip_rect(clip).text(
                            tx,
                            Align2::LEFT_CENTER,
                            &title,
                            FontId::new(13., family("semibold")),
                            INK,
                        );
                        p.with_clip_rect(
                            Rect::from_min_max(origin, pos2(right - 22., header.bottom()))
                                .intersect(ui.clip_rect()),
                        )
                        .text(
                            tx + vec2(0., 23.),
                            Align2::LEFT_CENTER,
                            detail,
                            FontId::proportional(12.),
                            MUTED,
                        );
                        let click = ui
                            .interact(
                                Rect::from_min_max(origin, pos2(right - 26., header.bottom())),
                                ui.id().with("focus"),
                                Sense::click(),
                            )
                            .on_hover_text(format!(
                                "{title}\nSelect preview · Double-click to inspect alone\n{}",
                                if missing {
                                    "Attach a screenshot from this client."
                                } else if captured {
                                    "User-supplied screenshot. Origin unverified."
                                } else if profile.is_some() {"Local Chromium rendering. Gmail applies selected CSS restrictions. New Outlook fallback tests loss of gradients, shadows and secondary backgrounds over table artwork. Actual client behavior may differ."}else{"Simplified source layout."}
                            ));
                        click.context_menu(|ui| {
                            if ui.button("Copy source").clicked() {
                                ui.ctx().copy_text(d.body().to_owned());
                                ui.close();
                            }
                            if ui.button("Inspect alone").clicked() {
                                self.client = i;
                                self.active = doc;
                                self.jump = None;
                                self.selected = None;
                                self.tab = Tab::Clients;
                                self.prefs.cols = 1;
                                ui.close();
                            }
                        });
                        if click.clicked() {
                            self.client = i;
                        }
                        if click.double_clicked() && !compare {
                            self.client = i;
                            self.prefs.cols = if self.prefs.cols == 1 { 0 } else { 1 };
                        }
                        if self.client == i && !compare {
                            p.hline(header.x_range(), header.bottom(), (2., ACCENT));
                        }
                        ui.scope_builder(
                            UiBuilder::new().max_rect(Rect::from_min_size(
                                pos2(right - 22., origin.y + 29.),
                                vec2(25., 25.),
                            )),
                            |ui| {
                                ui.spacing_mut().button_padding = vec2(4., 2.);
                                ui.visuals_mut().widgets.inactive.weak_bg_fill =
                                    Color32::TRANSPARENT;
                                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                                ui.menu_button(icon("\u{e712}").color(MUTED), |ui| {
                                    if ui.button("Inspect alone").clicked() {
                                        self.client = i;
                                        self.prefs.cols = 1;
                                        self.tab = Tab::Clients;
                                        self.active = doc;
                                        self.selected = None;
                                        self.jump = None;
                                        ui.close();
                                    }
                                    if ui.button("Show all selected").clicked() {
                                        self.prefs.cols = 0;
                                        self.tab = Tab::Clients;
                                        ui.close();
                                    }
                                    if ui.button("View source").clicked() {
                                        self.active = doc;
                                        self.selected = None;
                                        self.jump = None;
                                        self.tab = Tab::Source;
                                        ui.close();
                                    }
                                    if ui.button("Screenshot evidence…").clicked() {
                                        self.active = doc;
                                        self.selected = None;
                                        self.jump = None;
                                        d.evidence.select_profile(i);
                                        self.client = i;
                                        self.tab = Tab::Evidence;
                                        ui.close();
                                    }
                                    if profile.is_some() && ui.button("Render again").clicked(){d.browser.retry(i);ui.close();}
                                    if profile.is_some() && i<=2{d.handoff(ui,i,&mut self.status);}
                                    if !source && i <= 2 && ui.button("Capture window…").clicked()
                                    {
                                        self.picker = Some(clients::Picker::new(doc, i));
                                        ui.close();
                                    }
                                    ui.checkbox(&mut self.prefs.sync, "Sync scroll");
                                    if source {
                                        ui.checkbox(&mut self.prefs.night, "Dark source layout");
                                    }
                                });
                            },
                        );
                        let inner = Rect::from_min_max(
                            pos2(area.left() + 2., header.bottom() + 2.),
                            area.max - vec2(2., 2.),
                        );
                        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
                            ui.set_clip_rect(inner.intersect(ui.clip_rect()));
                            if profile.is_some() && page.is_none(){
                                ui.vertical_centered(|ui|{
                                    ui.add_space(40.);
                                    let note=if d.remote.pending(){d.remote.status()}else{d.browser.note(i).into()};
                                    ui.label(RichText::new(note).color(INK));
                                    if d.browser.failed(i){if ui.button("Retry").clicked(){d.browser.retry(i)}}else{ui.spinner();}
                                });
                                return;
                            }
                            if missing {
                                ui.vertical_centered(|ui| {
                                    ui.add_space(32.);
                                    ui.label(
                                        RichText::new(format!(
                                            "No screenshot for {}",
                                            PROFILES[i].0
                                        ))
                                        .color(INK),
                                    );
                                    ui.add_space(6.);
                                    d.handoff(ui, i, &mut self.status);
                                    if i <= 2 {
                                        ui.add_space(6.);
                                        if ui.button("Capture window…").clicked() {
                                            self.picker = Some(clients::Picker::new(doc, i));
                                        }
                                        ui.add_space(6.);
                                    }
                                    if ui.button("Attach screenshot…").clicked() {
                                        self.active = doc;
                                        self.selected = None;
                                        self.jump = None;
                                        d.evidence.select_profile(i);
                                        self.client = i;
                                        self.tab = Tab::Evidence;
                                    }
                                });
                                return;
                            }
                            let density=if captured{ui.ctx().pixels_per_point()}else{1.};
                            let viewport=texture.as_ref().map_or(if source{640.}else{WIDTH[i] as f32},|t|t.size_vec2().x/density);
                            let fit = (inner.width() / viewport).min(1.);
                            let scale = if self.prefs.zoom == 0. {
                                fit
                            } else {
                                self.prefs.zoom
                            };
                            let spare = (inner.width() - viewport * scale).max(0.) * 0.5;
                            if spare > 0.5 {
                                ui.painter().rect_filled(
                                    inner,
                                    0,
                                    if self.prefs.dark {
                                        Color32::from_gray(69)
                                    } else {
                                        Color32::from_gray(201)
                                    },
                                );
                            }
                            if i == self.client {
                                self.sync_fit = fit;
                            }
                            let mut scroll = ScrollArea::both()
                                .auto_shrink([false, false])
                                .id_salt("document");
                            let max_id = ui.id().with("max");
                            if sync
                                && self.prefs.sync
                                && !reveal
                                && !ui.rect_contains_pointer(inner)
                            {
                                scroll = scroll.vertical_scroll_offset(
                                    pos * ui.data(|d| d.get_temp::<f32>(max_id)).unwrap_or(0.),
                                );
                            }
                            let out = scroll.show(ui, |ui| {
                                let rect = Rect::from_min_size(
                                    ui.cursor().min + vec2(spare, 0.),
                                    vec2(viewport * scale, inner.height()),
                                );
                                ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                                    if let Some(page)=page{page.draw(ui,scale);return None;}
                                    if let Some(t) = texture {
                                        ui.add(
                                            Image::new((
                                                t.id(),
                                                t.size_vec2() * scale / density,
                                            ))
                                            .fit_to_exact_size(
                                                t.size_vec2() * scale / density,
                                            ),
                                        );
                                        return None;
                                    }
                                    let highlight = if compare {
                                        self.difflines[doc]
                                    } else if self.selected.is_none_or(|j| {
                                        d.findings.get(j).map_or(0, |f| f.mask) & (1 << i) != 0
                                    }) {
                                        self.jump
                                    } else {
                                        None
                                    };
                                    let id = ui.id().with("highlight");
                                    ui.data_mut(|d| d.remove::<Rect>(id));
                                    let clicked = d.layout.draw(
                                        ui,
                                        layout::Options {
                                            width: viewport,
                                            scale,
                                            dark: self.prefs.night,
                                            classic: false,
                                            highlight,
                                            images: d.textures.as_ref().unwrap(),
                                            remote: d.remote.visible(),
                                        },
                                    );
                                    if reveal && let Some(r) = ui.data(|d| d.get_temp::<Rect>(id)) {
                                        ui.scroll_to_rect(r, Some(Align::Center));
                                    }
                                    clicked
                                })
                                .inner
                            });
                            let max = (out.content_size.y - out.inner_rect.height()).max(0.);
                            ui.data_mut(|d| d.insert_temp(max_id, max));
                            if self.prefs.sync && max > 0. && ui.rect_contains_pointer(inner) {
                                let next = (out.state.offset.y / max).clamp(0., 1.);
                                if (next - self.sync_pos).abs() > 0.0005 && !sync {
                                    self.sync_pos = next;
                                    self.sync_next = true;
                                    ui.ctx().request_repaint();
                                }
                            }
                            if let Some(line) = out.inner {
                                self.client = i;
                                self.active = doc;
                                self.jump = Some(line);
                                self.scroll_pending = true;
                                self.selected = d
                                    .findings
                                    .iter()
                                    .position(|f| f.line == line && f.mask & (1 << i) != 0);
                                self.detail = 1;
                                self.prefs.inspector = true;
                            }
                        });
                    },
                );
            }
            ui.allocate_rect(
                Rect::from_min_size(origin, vec2((width + 6.) * cols as f32 - 6., height)),
                Sense::hover(),
            );
        });
    }
}
