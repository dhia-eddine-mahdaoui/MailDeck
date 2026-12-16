use crate::Doc;
use eframe::egui::{self, Color32, RichText, Ui};
use html5gum::{DefaultEmitter, Token, Tokenizer};
use similar::{DiffTag, TextDiff};
use std::time::Duration;

const MODES: [&str; 8] = [
    "HTML",
    "MIME",
    "Text",
    "Structure",
    "Links",
    "Images",
    "Typography",
    "Tracking",
];
const LIMIT: usize = 2_000_000;
const LARGE: &str = "Too large for interactive comparison. Inspect each source separately.";

#[derive(Default)]
struct Part {
    text: String,
    lines: Vec<usize>,
}
impl Part {
    fn add(&mut self, line: usize, value: &str) {
        self.lines.push(line);
        self.text.push_str(&value.replace(['\r', '\n'], " "));
        self.text.push('\n');
    }
    fn fonts(&mut self, line: usize, css: &str) {
        for item in css.split([';', '}']) {
            let decl = item.rsplit('{').next().unwrap_or("").trim();
            let Some((key, value)) = decl.split_once(':') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            if key.starts_with("font")
                || matches!(
                    key.as_str(),
                    "line-height"
                        | "letter-spacing"
                        | "text-transform"
                        | "text-align"
                        | "word-spacing"
                        | "color"
                        | "text-decoration"
                )
            {
                self.add(line, &format!("{key}: {}", value.trim()));
            }
        }
    }
}

fn extract(doc: &Doc, mode: usize) -> Result<Part, &'static str> {
    let raw = match mode {
        1 => &doc.msg.mime,
        2 => &doc.msg.plain,
        3 => &doc.structure,
        _ => &doc.msg.html,
    };
    if raw.len() > LIMIT {
        return Err(LARGE);
    }
    let mut out = Part::default();
    if mode < 4 {
        out.text = raw.clone();
        return Ok(out);
    }
    let mut emitter = DefaultEmitter::<usize>::new_with_span();
    emitter.naively_switch_states(true);
    let mut stylesheet = false;
    for token in Tokenizer::new_with_emitter(raw.as_str(), emitter).flatten() {
        if out.lines.len() > 50000 || out.text.len() > LIMIT {
            return Err(LARGE);
        }
        let line_at = |pos| doc.lines.partition_point(|&start| start <= pos);
        let tag = match token {
            Token::StartTag(tag) => tag,
            Token::EndTag(t) if t.name.0 == b"style" => {
                stylesheet = false;
                continue;
            }
            Token::String(s) if stylesheet && mode == 6 => {
                out.fonts(line_at(s.span.start), &String::from_utf8_lossy(&s.value.0));
                continue;
            }
            _ => continue,
        };
        let line = line_at(tag.span.start);
        let name = String::from_utf8_lossy(&tag.name.0);
        stylesheet = name == "style";
        let mut image = String::new();
        let mut tiny = 0;
        let mut src = String::new();
        for (k, v) in &tag.attributes {
            let key = String::from_utf8_lossy(&k.0);
            let val = String::from_utf8_lossy(&v.value.0);
            match (mode, key.as_ref()) {
                (4, "href") => out.add(line, &format!("{name}  {val}")),
                (5, "background" | "srcset") => out.add(line, &format!("{name} {key}={val}")),
                (5, "src" | "width" | "height" | "alt" | "style") if name == "img" => {
                    image.push_str(&format!(" {key}={val:?}"))
                }
                (6, "style") => out.fonts(line, &val),
                (6, "face" | "size" | "color") if name == "font" => {
                    out.add(line, &format!("{key}={val}"))
                }
                (7, "width" | "height") if matches!(val.trim(), "0" | "1" | "1px" | "0px") => {
                    tiny += 1
                }
                (7, "src" | "href" | "background") => {
                    if key == "src" {
                        src = val.to_string()
                    }
                    if let Some((_, query)) = val.split_once('?') {
                        out.add(
                            line,
                            &format!("{name} {key}  ?{}", query.split('#').next().unwrap_or("")),
                        );
                    }
                }
                _ => {}
            }
        }
        if mode == 5 && name == "img" {
            out.add(line, &format!("img{image}"))
        }
        if mode == 7 && name == "img" && tiny == 2 {
            out.add(line, &format!("Possible pixel  {src}"))
        }
    }
    Ok(out)
}

struct Row {
    cells: [String; 2],
    lines: [Option<usize>; 2],
}
fn compare(docs: &[Doc], mode: usize) -> Result<Vec<Row>, &'static str> {
    let [a, b] = docs else {
        return Err("Open a second message to compare.");
    };
    let parts = [extract(a, mode)?, extract(b, mode)?];
    let [a, b] = &parts;
    if a.text == b.text {
        return Err(if a.text.is_empty() {
            "Neither message contains this part."
        } else {
            "No differences in this view."
        });
    }
    if a.text.len() + b.text.len() > LIMIT
        || a.text.lines().chain(b.text.lines()).take(50001).count() > 50000
    {
        return Err(LARGE);
    }
    let diff = TextDiff::configure()
        .timeout(Duration::from_millis(350))
        .diff_lines(&a.text, &b.text);
    let slices = [diff.old_slices(), diff.new_slices()];
    let mut rows = Vec::new();
    for op in diff.ops() {
        if op.tag() == DiffTag::Equal {
            continue;
        }
        let ranges = [op.old_range(), op.new_range()];
        for offset in 0..ranges[0].len().max(ranges[1].len()) {
            let mut lines = [None; 2];
            let cells = std::array::from_fn(|side| {
                let range = &ranges[side];
                if offset >= range.len() {
                    return String::from("—");
                }
                let idx = range.start + offset;
                lines[side] = match mode {
                    0 => Some(idx + 1),
                    1..=3 => None,
                    _ => parts[side].lines.get(idx).copied(),
                };
                let n = lines[side].unwrap_or(idx + 1);
                let value = slices[side][idx];
                let end = value.floor_char_boundary(4096);
                let mut snippet = value[..end].replace('\r', "␍").replace('\n', "");
                if end < value.len() {
                    snippet.push('…')
                } else if !value.ends_with('\n') {
                    snippet.push_str("  [EOF]")
                }
                format!("{n:>4}   {snippet}")
            });
            rows.push(Row { cells, lines });
        }
    }
    Ok(rows)
}

#[derive(Default)]
pub struct Compare {
    mode: usize,
    selected: usize,
    rows: Vec<Row>,
    notice: &'static str,
    pending: bool,
}
impl Compare {
    pub fn refresh(&mut self, docs: &[Doc]) {
        self.selected = 0;
        self.pending = true;
        self.notice = "";
        self.rows = compare(docs, self.mode).unwrap_or_else(|msg| {
            self.notice = msg;
            Vec::new()
        });
    }
    pub fn ui(&mut self, ui: &mut Ui, docs: &mut [Doc]) -> Option<[Option<usize>; 2]> {
        if docs.len() != 2 {
            ui.label("Open a second message to compare.");
            return None;
        }
        ui.horizontal_wrapped(|ui| {
            for (i, label) in MODES.iter().enumerate() {
                if ui.selectable_value(&mut self.mode, i, *label).changed() {
                    self.refresh(docs)
                }
            }
            ui.separator();
            let count = self.rows.len();
            ui.add_enabled_ui(count > 0, |ui| {
                if ui.button("‹ Prev").clicked() {
                    self.selected = (self.selected + count - 1) % count;
                    self.pending = true
                }
                ui.label(
                    RichText::new(format!(
                        "{} / {count}",
                        if count == 0 { 0 } else { self.selected + 1 }
                    ))
                    .strong()
                    .color(Color32::from_rgb(209, 100, 41)),
                );
                if ui.button("Next ›").clicked() {
                    self.selected = (self.selected + 1) % count;
                    self.pending = true
                }
            });
        });
        ui.columns(2, |cols| {
            for (i, col) in cols.iter_mut().enumerate() {
                col.horizontal(|ui| {
                    ui.strong(["A", "B"][i]);
                    ui.add(
                        egui::TextEdit::singleline(&mut docs[i].name)
                            .hint_text("Provider name")
                            .desired_width(ui.available_width().min(300.)),
                    );
                });
            }
        });
        ui.separator();
        if self.mode == 7 {
            ui.small("URL queries and possible tracking pixels (0–1 px). These signals do not prove tracking.");
        }
        if self.rows.is_empty() {
            ui.label(self.notice);
            return self.pending.then(|| {
                self.pending = false;
                [None; 2]
            });
        }
        let height = ui
            .spacing()
            .interact_size
            .y
            .max(ui.text_style_height(&egui::TextStyle::Monospace) + 6.);
        let mut scroll = egui::ScrollArea::vertical().id_salt("changes");
        if self.pending {
            scroll = scroll.vertical_scroll_offset(
                (self.selected as f32 * (height + ui.spacing().item_spacing.y)
                    - ui.available_height() * 0.4)
                    .max(0.),
            )
        }
        scroll.show_rows(ui, height, self.rows.len(), |ui, range| {
            for idx in range {
                ui.columns(2, |cols| {
                    for (col, cell) in cols.iter_mut().zip(&self.rows[idx].cells) {
                        let button = egui::Button::selectable(
                            self.selected == idx,
                            RichText::new(cell).monospace(),
                        )
                        .truncate()
                        .min_size(egui::vec2(col.available_width(), height));
                        if col.add(button).on_hover_text(cell).clicked() {
                            self.selected = idx;
                            self.pending = true
                        }
                    }
                });
            }
        });
        std::mem::take(&mut self.pending).then(|| self.rows[self.selected].lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(html: &str) -> Doc {
        Doc::new(
            String::new(),
            crate::import::Message {
                html: html.into(),
                ..Default::default()
            },
        )
    }
    #[test]
    fn maps_semantic_changes() {
        let docs = [
            doc("\n<a href='a?x=1'>"),
            doc(
                "\n\n<a href='a?x=2'><img src='p' width=1 height=1><style>p{font-size:12px}</style>",
            ),
        ];
        assert_eq!(compare(&docs, 4).unwrap()[0].lines, [Some(2), Some(3)]);
        assert_eq!(compare(&docs, 5).unwrap()[0].lines, [None, Some(3)]);
        assert_eq!(compare(&docs, 6).unwrap().len(), 1);
        assert_eq!(compare(&docs, 7).unwrap().len(), 2);
    }
    #[test]
    fn aligns_insertions() {
        let docs = [doc("a\nb\n"), doc("a\nx\nb\n")];
        assert_eq!(compare(&docs, 0).unwrap()[0].lines, [None, Some(2)]);
    }
}
