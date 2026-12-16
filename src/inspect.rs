use super::*;

fn clients(mask: u8) -> String {
    if mask == 63 {
        return "All six profiles".into();
    }
    ORDER
        .into_iter()
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| PROFILES[i].0)
        .collect::<Vec<_>>()
        .join(", ")
}

fn excerpt(ui: &mut Ui, doc: &Doc, line: usize, context: usize) {
    let body = doc.body();
    Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .inner_margin(8)
        .corner_radius(4)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            for i in line.saturating_sub(context + 1)..(line + context).min(doc.lines.len()) {
                let raw = &body[doc.lines[i]..doc.lines.get(i + 1).copied().unwrap_or(body.len())];
                let raw = raw.trim_end();
                let end = raw.floor_char_boundary(if context == 0 { 280 } else { 600 });
                let mut text = RichText::new(format!(
                    "{:>3}  {}{}",
                    i + 1,
                    &raw[..end],
                    if end < raw.len() { "…" } else { "" }
                ))
                .monospace();
                if line == i + 1 {
                    text = text.color(ui.visuals().hyperlink_color)
                } else {
                    text = text.weak()
                }
                ui.add(Label::new(text).wrap().selectable(true));
            }
        });
}

fn css_rows(doc: &Doc) -> Vec<(usize, String)> {
    use html5gum::{DefaultEmitter, Token, Tokenizer};
    let mut emitter = DefaultEmitter::<usize>::new_with_span();
    emitter.naively_switch_states(true);
    let mut style = false;
    let mut result = vec![];
    for token in Tokenizer::new_with_emitter(doc.msg.html.as_str(), emitter).flatten() {
        let (pos, bytes) = match &token {
            Token::StartTag(tag) => {
                style = tag.name.0 == b"style";
                let Some(attr) = tag.attributes.get(b"style".as_slice()) else {
                    continue;
                };
                (tag.span.start, &attr.value.0)
            }
            Token::EndTag(_) => {
                style = false;
                continue;
            }
            Token::String(s) if style => (s.span.start, &s.value.0),
            _ => continue,
        };
        let line = doc.lines.partition_point(|&n| n <= pos);
        for (n, row) in String::from_utf8_lossy(bytes).lines().enumerate() {
            if !row.trim().is_empty() {
                result.push((if style { line + n } else { line }, row.trim().to_owned()));
                if result.len() >= 10000 {
                    return result;
                }
            }
        }
    }
    result
}

impl App {
    pub(super) fn select(&mut self, i: usize) {
        let Some(f) = self.docs[self.active].findings.get(i) else {
            return;
        };
        self.selected = Some(i);
        self.jump = Some(f.line);
        self.reveal = true;
        self.scroll_pending = true;
        self.prefs.inspector = true;
        if self.prefs.cols == 1
            && f.mask & (1 << self.client) == 0
            && let Some(i) = ORDER
                .into_iter()
                .find(|i| f.mask & self.prefs.mask & (1 << i) != 0)
        {
            self.client = i;
        }
    }

    fn matching_issues(&self) -> Vec<usize> {
        let q = self.filter.trim().to_lowercase();
        self.docs[self.active]
            .findings
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                if f.mask & self.prefs.mask == 0 || self.high && !f.high {
                    return None;
                }
                (q.is_empty()
                    || format!(
                        "{} {} {} {} {}",
                        f.id,
                        f.title,
                        f.fix,
                        f.line,
                        clients(f.mask)
                    )
                    .to_lowercase()
                    .contains(&q))
                .then_some(i)
            })
            .collect()
    }

    pub(super) fn inspector(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Comparison", "Details", "Source"].iter().enumerate() {
                ui.selectable_value(&mut self.detail, i, *name);
            }
        });
        ui.separator();
        let hits = self.matching_issues();
        let mut current = self.selected.filter(|i| hits.contains(i)).or_else(|| {
            if self.jump.is_none() {
                hits.first().copied()
            } else {
                None
            }
        });
        if self.jump.is_none()
            && let Some(idx) = current
        {
            self.selected = Some(idx);
            self.jump = Some(self.docs[self.active].findings[idx].line);
            self.scroll_pending = true;
        }
        if self.detail == 0 {
            ui.horizontal(|ui| {
                ui.label(strong(format!("Issues  {}", hits.len())));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(!hits.is_empty(), |ui| {
                        let pos = hits.iter().position(|i| Some(*i) == current);
                        let next = tool(ui, "\u{e70d}", "Next issue");
                        let prev = tool(ui, "\u{e70e}", "Previous issue");
                        if next || prev {
                            let n = hits.len();
                            let index = if next {
                                pos.map_or(0, |p| (p + 1) % n)
                            } else {
                                pos.map_or(n - 1, |p| (p + n - 1) % n)
                            };
                            current = Some(hits[index]);
                            self.select(hits[index]);
                        }
                        small(ui, format!("{} / {}", pos.map_or(0, |p| p + 1), hits.len()));
                    });
                });
            });
            ScrollArea::vertical()
                .id_salt("issue-list")
                .max_height((ui.available_height() * 0.32).clamp(64., 220.))
                .show(ui, |ui| {
                    for &i in &hits {
                        let doc = &self.docs[self.active];
                        let f = &doc.findings[i];
                        let reviewed = doc.reviewed.contains(&i);
                        let color = if reviewed {
                            GREEN
                        } else if f.high {
                            RED
                        } else {
                            GOLD
                        };
                        let r = ui
                            .add_sized(
                                [ui.available_width(), 30.],
                                Button::selectable(current == Some(i), ""),
                            )
                            .on_hover_text(format!("{} · Line {}", f.title, f.line));
                        r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, f.title));
                        let pt = r.rect.left_center();
                        ui.painter().text(
                            pt + vec2(14., 0.),
                            Align2::CENTER_CENTER,
                            if reviewed { "✓" } else { "●" },
                            FontId::proportional(13.),
                            color,
                        );
                        ui.painter()
                            .with_clip_rect(r.rect.intersect(ui.clip_rect()))
                            .text(
                                pt + vec2(29., 0.),
                                Align2::LEFT_CENTER,
                                f.title,
                                FontId::proportional(13.),
                                ui.visuals().text_color(),
                            );
                        if r.clicked() {
                            self.select(i);
                            current = Some(i)
                        }
                    }
                });
            ui.separator();
        }
        ScrollArea::vertical()
            .id_salt(("finding", self.detail, current))
            .show(ui, |ui| {
                let doc = &mut self.docs[self.active];
                let finding = current.and_then(|i| doc.findings.get(i));
                let Some(line) = finding.map(|f| f.line).or(self.jump) else {
                    ui.weak(if doc.findings.is_empty() {
                        "No issues detected by the available checks."
                    } else {
                        "No matching issues. Check the filters and enabled clients."
                    });
                    return;
                };
                if let Some(f) = finding
                    && self.detail != 2
                {
                    ui.horizontal(|ui| {
                        ui.label(
                            strong(if f.high { "High" } else { "Warning" }).color(if f.high {
                                RED
                            } else {
                                GOLD
                            }),
                        );
                        small(ui, format!("Line {}   /   {}", line, f.id));
                    });
                    ui.label(strong(f.title).size(15.));
                    small(ui, "Potentially affected clients");
                    ui.label(clients(f.mask));
                    ui.add_space(4.);
                    small(ui, "Evidence");
                    ui.label("Static source check · Client behavior unverified");
                    if f.id == "overflow" {
                        for i in ORDER {
                            if f.mask & (1 << i) != 0 && self.prefs.mask & (1 << i) != 0 {
                                small(
                                    ui,
                                    format!(
                                        "{}   /   {} px rule threshold",
                                        PROFILES[i].0, WIDTH[i]
                                    ),
                                );
                            }
                        }
                    }
                    ui.add_space(5.);
                    ui.label(strong("Suggested fix"));
                    ui.label(f.fix);
                    ui.add_space(4.);
                }
                ui.horizontal(|ui| {
                    ui.label(strong(format!("Source  ·  L{line}")));
                    if ui.link("Open source").clicked() {
                        self.jump = Some(line);
                        self.scroll_pending = true;
                        self.tab = Tab::Source;
                    }
                });
                excerpt(ui, doc, line, if self.detail == 2 { 5 } else { 0 });
                if let Some(i) = current {
                    let mut reviewed = doc.reviewed.contains(&i);
                    if ui.checkbox(&mut reviewed, "Reviewed").changed() {
                        if reviewed {
                            doc.reviewed.push(i)
                        } else {
                            doc.reviewed.retain(|&n| n != i)
                        }
                    }
                }
            });
    }

    pub(super) fn issues(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, title) in ["Issues", "HTML", "CSS", "Assets"].iter().enumerate() {
                ui.selectable_value(&mut self.dock_tab, i, *title);
            }
            if self.dock_tab == 0 {
                ui.separator();
                ui.checkbox(&mut self.high, "High only");
                ui.add(
                    TextEdit::singleline(&mut self.filter)
                        .hint_text("Filter issues or clients")
                        .desired_width(185.),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if tool(ui, "\u{e711}", "Close panel") {
                    self.prefs.dock = false
                }
            });
        });
        ui.separator();
        match self.dock_tab {
            1 => self.source(ui),
            2 => {
                let doc = &self.docs[self.active];
                let rows = doc.css.get_or_init(|| css_rows(doc));
                if rows.is_empty() {
                    ui.weak("No inline styles or style blocks.");
                    return;
                }
                if rows.len() == 10000 {
                    ui.weak("Showing the first 10,000 CSS rows.");
                }
                ScrollArea::vertical().id_salt("style-list").show_rows(
                    ui,
                    25.,
                    rows.len(),
                    |ui, range| {
                        for i in range {
                            let (line, text) = &rows[i];
                            let end = text.floor_char_boundary(4096);
                            let label = format!("L{line:<5}   {}", &text[..end]);
                            if ui
                                .add(
                                    Button::selectable(
                                        self.jump == Some(*line),
                                        RichText::new(label).monospace(),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&text[..end])
                                .clicked()
                            {
                                self.selected = None;
                                self.jump = Some(*line);
                                self.scroll_pending = true;
                                self.reveal = true;
                                self.dock_tab = 1;
                            }
                        }
                    },
                );
            }
            3 => {
                let doc = &mut self.docs[self.active];
                doc.assets.ui(ui, &doc.msg.raw);
            }
            _ => {
                let hits = self.matching_issues();
                if hits.is_empty() {
                    ui.weak("No issues match the current filters and enabled clients.");
                    return;
                }
                let width = ui.available_width();
                let cols = [0., 80., 138., width * 0.65, width - 85.];
                let header = ui.allocate_space(vec2(width, 16.)).1;
                for (idx, s) in ["Severity", "Line", "Issue", "Clients", "Review"]
                    .iter()
                    .enumerate()
                {
                    if width < 600. && idx > 2 {
                        break;
                    }
                    ui.painter().text(
                        header.left_center() + vec2(cols[idx] + 5., 0.),
                        Align2::LEFT_CENTER,
                        s,
                        FontId::proportional(12.),
                        ui.visuals().weak_text_color(),
                    );
                }
                ScrollArea::vertical().id_salt("issues-table").show_rows(
                    ui,
                    25.,
                    hits.len(),
                    |ui, range| {
                        for n in range {
                            let i = hits[n];
                            let doc = &self.docs[self.active];
                            let f = &doc.findings[i];
                            let r = ui.add_sized(
                                [ui.available_width(), 25.],
                                Button::new("").frame(false),
                            );
                            let p = ui.painter();
                            if self.selected == Some(i) || r.hovered() || r.has_focus() {
                                p.rect_filled(
                                    r.rect,
                                    2,
                                    if self.selected == Some(i) {
                                        ui.visuals().selection.bg_fill
                                    } else {
                                        ui.visuals().widgets.hovered.bg_fill
                                    },
                                );
                            }
                            let values = [
                                if f.high { "High" } else { "Warning" },
                                &f.line.to_string(),
                                f.title,
                                &clients(f.mask),
                                if doc.reviewed.contains(&i) {
                                    "Reviewed"
                                } else {
                                    "Open"
                                },
                            ];
                            for (idx, text) in
                                values
                                    .iter()
                                    .enumerate()
                                    .take(if width < 600. { 3 } else { 5 })
                            {
                                let color = if idx == 0 {
                                    if f.high {
                                        RED
                                    } else if ui.visuals().dark_mode {
                                        GOLD
                                    } else {
                                        ACCENT
                                    }
                                } else {
                                    ui.visuals().text_color()
                                };
                                let mut clip = r.rect;
                                if !(idx == 2 && width < 600.) && idx < 4 {
                                    clip.max.x = clip.min.x + cols[idx + 1]
                                }
                                p.with_clip_rect(clip.intersect(ui.clip_rect())).text(
                                    r.rect.left_center() + vec2(cols[idx] + 5., 0.),
                                    Align2::LEFT_CENTER,
                                    text,
                                    FontId::proportional(13.),
                                    color,
                                );
                            }
                            r.widget_info(|| {
                                WidgetInfo::labeled(WidgetType::Button, true, f.title)
                            });
                            if r.on_hover_text(format!("{} · {}", f.title, values[3]))
                                .clicked()
                            {
                                self.select(i)
                            }
                        }
                    },
                );
            }
        }
    }
}
