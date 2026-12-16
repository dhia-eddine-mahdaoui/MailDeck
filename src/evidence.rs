use eframe::egui;
use image::{ImageFormat, ImageReader};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

const FIELDS: [&str; 10] = [
    "Client and build",
    "Operating system",
    "Capture date",
    "Viewport (px)",
    "Theme",
    "Account type",
    "Client zoom (%)",
    "Display DPI",
    "Image loading state",
    "Notes",
];

#[derive(Default)]
pub struct Evidence {
    slots: [Slot; crate::PROFILES.len()],
    selected: usize,
}

const DOCUMENT_PIXELS: usize = 24_000_000;

#[derive(Default)]
struct Slot {
    capture: Option<Capture>,
    details: [String; FIELDS.len()],
    error: Option<String>,
    pending: Option<Pending>,
    zoom: Option<f32>,
}

enum Pending {
    Clear,
    Replace(std::path::PathBuf),
}

const DIFF_LIMIT: usize = 4_000_000;

struct Capture {
    rgba: Option<Vec<u8>>,
    name: String,
    hash: String,
    texture: egui::TextureHandle,
}

impl Capture {
    fn decode(
        path: &Path,
        ctx: &egui::Context,
        remaining: usize,
    ) -> Result<(image::RgbaImage, String), String> {
        const MAX_BYTES: u64 = 24 * 1024 * 1024;
        let mut bytes = Vec::new();
        File::open(path)
            .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|err| format!("Could not read screenshot. {err}"))?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("Choose a screenshot up to 24 MiB.".into());
        }
        let format = match image::guess_format(&bytes) {
            Ok(f @ (ImageFormat::Png | ImageFormat::Jpeg)) => f,
            _ => return Err("Choose a PNG or JPEG screenshot.".into()),
        };
        let reader = || ImageReader::with_format(Cursor::new(&bytes), format);
        let invalid = |_| "Could not decode this screenshot within the memory limit.".to_owned();
        let (w, h) = reader().into_dimensions().map_err(invalid)?;
        let max_side = ctx.input(|i| i.max_texture_side).min(8192) as u32;
        if w == 0 || h == 0 || w.max(h) > max_side || u64::from(w) * u64::from(h) > 16_000_000 {
            return Err(format!(
                "Choose an image up to 16 megapixels and {max_side} px per side."
            ));
        }
        if w as usize * h as usize > remaining {
            return Err(
                "This document allows 24 MP across all screenshots. Choose a smaller image.".into(),
            );
        }
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(w);
        limits.max_image_height = Some(h);
        limits.max_alloc = Some(192 * 1024 * 1024);
        let mut decoder = reader();
        decoder.limits(limits);
        let pixels = decoder.decode().map_err(invalid)?.into_rgba8();
        Ok((pixels, format!("{:x}", Sha256::digest(&bytes))))
    }
    fn load(path: &Path, ctx: &egui::Context, remaining: usize) -> Result<Self, String> {
        let (pixels, hash) = Self::decode(path, ctx, remaining)?;
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [pixels.width() as usize, pixels.height() as usize],
            &pixels,
        );
        Ok(Self {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            rgba: (pixels.as_raw().len() <= DIFF_LIMIT * 4).then(|| pixels.into_raw()),
            texture: ctx.load_texture(&hash, image, egui::TextureOptions::NEAREST),
            hash,
        })
    }
}

impl Evidence {
    pub fn import_region(
        &mut self,
        i: usize,
        path: &Path,
        region: &str,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        let (pixels, _) = Capture::decode(path, ctx, DOCUMENT_PIXELS)?;
        let invalid = "Expected a screenshot region x,y,width,height within the image.";
        let parts: Vec<_> = region
            .split(',')
            .map(str::parse::<u32>)
            .collect::<Result<_, _>>()
            .map_err(|_| invalid)?;
        let [x, y, w, h]: [u32; 4] = parts.try_into().map_err(|_| invalid)?;
        if w == 0
            || h == 0
            || x.checked_add(w).is_none_or(|v| v > pixels.width())
            || y.checked_add(h).is_none_or(|v| v > pixels.height())
        {
            return Err(invalid.into());
        }
        self.install_crop(
            i,
            image::imageops::crop_imm(&pixels, x, y, w, h).to_image(),
            ctx,
        )?;
        self.slots[i].details[1].clear();
        self.slots[i].capture.as_mut().unwrap().name = "Imported region".into();
        Ok(())
    }
    pub fn install_crop(
        &mut self,
        i: usize,
        pixels: image::RgbaImage,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        self.select_profile(i);
        let size = [pixels.width() as usize, pixels.height() as usize];
        if size[0] * size[1] > self.remaining() {
            return Err("This document allows 24 MP across all screenshots.".into());
        }
        let image = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
        let mut digest = Sha256::new();
        digest.update(pixels.width().to_le_bytes());
        digest.update(pixels.height().to_le_bytes());
        digest.update(pixels.as_raw());
        let hash = format!("{:x}", digest.finalize());
        let capture = Capture {
            name: "Window crop".into(),
            rgba: (pixels.as_raw().len() <= DIFF_LIMIT * 4).then(|| pixels.into_raw()),
            texture: ctx.load_texture(&hash, image, egui::TextureOptions::NEAREST),
            hash,
        };
        let mut slot = Slot {
            capture: Some(capture),
            ..Default::default()
        };
        slot.details[0] = crate::PROFILES[i].0.to_owned();
        slot.details[1] = "Windows".into();
        self.slots[i] = slot;
        Ok(())
    }
    pub fn is_crop(&self, i: usize) -> bool {
        self.slots[i]
            .capture
            .as_ref()
            .is_some_and(|c| c.name == "Window crop")
    }

    pub fn select_profile(&mut self, i: usize) {
        if i < self.slots.len() && self.selected != i {
            self.slots[self.selected].pending = None;
            self.selected = i;
        }
    }

    pub fn profile(&self) -> usize {
        self.selected
    }

    fn active(&self) -> &Slot {
        &self.slots[self.selected]
    }

    pub fn has_any(&self) -> bool {
        self.slots
            .iter()
            .any(|s| s.capture.is_some() || s.details.iter().any(|d| !d.is_empty()))
    }

    pub fn texture_for(&self, i: usize) -> Option<&egui::TextureHandle> {
        self.slots.get(i)?.texture()
    }

    pub fn hash_for(&self, i: usize) -> Option<&str> {
        self.slots.get(i)?.hash()
    }

    #[cfg(test)]
    pub fn label_for(&self, i: usize) -> String {
        self.slots
            .get(i)
            .map_or_else(|| "Unspecified client".into(), Slot::label)
    }

    pub fn hash(&self) -> Option<&str> {
        self.hash_for(self.selected)
    }
    pub fn texture(&self) -> Option<&egui::TextureHandle> {
        self.texture_for(self.selected)
    }
    #[cfg(test)]
    pub fn label(&self) -> String {
        self.label_for(self.selected)
    }

    fn remaining(&self) -> usize {
        let used: usize = self
            .slots
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.selected)
            .filter_map(|(_, slot)| slot.texture())
            .map(|tex| tex.size().iter().product::<usize>())
            .sum();
        DOCUMENT_PIXELS.saturating_sub(used)
    }

    pub fn load_file(&mut self, path: &Path, ctx: &egui::Context) {
        let remaining = self.remaining();
        self.slots[self.selected].load_file(path, ctx, remaining);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_label("Client profile")
            .selected_text(crate::PROFILES[self.selected].0)
            .show_ui(ui, |ui| {
                for (i, (name, _)) in crate::PROFILES.iter().enumerate() {
                    let suffix = if self.texture_for(i).is_some() {
                        " · imported"
                    } else {
                        ""
                    };
                    if ui
                        .selectable_label(i == self.selected, format!("{name}{suffix}"))
                        .clicked()
                    {
                        self.select_profile(i);
                    }
                }
            });
        let remaining = self.remaining();
        ui.push_id(("capture", self.selected), |ui| {
            self.slots[self.selected].ui(ui, remaining)
        });
    }
}

impl Slot {
    pub fn hash(&self) -> Option<&str> {
        self.capture.as_ref().map(|capture| capture.hash.as_str())
    }

    pub fn texture(&self) -> Option<&egui::TextureHandle> {
        self.capture.as_ref().map(|c| &c.texture)
    }

    pub fn label(&self) -> String {
        match self.details[0].trim() {
            "" => "Unspecified client".into(),
            client => client.to_owned(),
        }
    }

    pub fn load_file(&mut self, path: &Path, ctx: &egui::Context, remaining: usize) {
        self.error = None;
        if self.capture.is_some() {
            self.pending = Some(Pending::Replace(path.to_owned()));
        } else {
            self.pending = None;
            self.install(path, ctx, remaining);
        }
    }

    fn install(&mut self, path: &Path, ctx: &egui::Context, remaining: usize) {
        match Capture::load(path, ctx, remaining) {
            Ok(capture) => {
                if self.capture.is_some() {
                    self.details = Default::default();
                }
                self.capture = Some(capture);
                self.zoom = None;
                self.error = None;
            }
            Err(err) => self.error = Some(err),
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, remaining: usize) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Screenshot");
            let choose = if self.capture.is_some() {
                "Replace…"
            } else {
                "Choose file…"
            };
            if ui.button(choose).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Screenshot", &["png", "jpg", "jpeg"])
                    .pick_file()
            {
                self.load_file(&path, ui.ctx(), remaining);
            }
            let populated = self.capture.is_some() || self.details.iter().any(|s| !s.is_empty());
            if ui
                .add_enabled(populated, egui::Button::new("Clear"))
                .clicked()
            {
                self.pending = Some(Pending::Clear);
            }
        });
        if let Some(action) = self.pending.take() {
            let confirm = match &action {
                Pending::Clear => {
                    ui.label("Remove the screenshot and details for this profile?");
                    "Clear profile"
                }
                Pending::Replace(path) => {
                    ui.label(format!(
                        "Replace the screenshot with {} and reset capture details?",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ));
                    "Replace"
                }
            };
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    return;
                }
                if ui.button(confirm).clicked() {
                    match action {
                        Pending::Clear => *self = Self::default(),
                        Pending::Replace(path) => self.install(&path, ui.ctx(), remaining),
                    }
                } else {
                    self.pending = Some(action);
                }
            });
        }
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.small("Local PNG or JPEG, up to 24 MiB and 16 MP. 24 MP total per document. Screenshots and details stay in this session.");
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("evidence")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(capture) = &self.capture {
                    let [w, h] = capture.texture.size();
                    ui.label(format!("{}  ·  {w} × {h} px", capture.name));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Copy SHA-256").clicked() {
                            ui.ctx().copy_text(capture.hash.clone());
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&capture.hash).small().monospace(),
                            )
                            .wrap(),
                        );
                    });
                }
                ui.add_space(6.0);
                egui::CollapsingHeader::new("Capture details")
                    .default_open(self.capture.is_none())
                    .show(ui, |ui| {
                        let columns = if ui.available_width() >= 500.0 { 2 } else { 1 };
                        for (row, chunk) in self.details.chunks_mut(columns).enumerate() {
                            ui.columns(columns, |cells| {
                                for (col, value) in chunk.iter_mut().enumerate() {
                                    let cell = &mut cells[col];
                                    let index = row * columns + col;
                                    let label = cell.label(FIELDS[index]);
                                    let edit = if index == FIELDS.len() - 1 {
                                        egui::TextEdit::multiline(value).desired_rows(2)
                                    } else {
                                        egui::TextEdit::singleline(value)
                                    };
                                    cell.add(edit.char_limit(8192).desired_width(f32::INFINITY))
                                        .labelled_by(label.id);
                                }
                            });
                        }
                    });
                let Some(capture) = &self.capture else { return };
                ui.separator();
                let native = capture.texture.size_vec2() / ui.ctx().pixels_per_point();
                let fit = ui.available_width().max(1.0) / native.x;
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(self.zoom.is_none(), "Fit width")
                        .clicked()
                    {
                        self.zoom = None;
                    }
                    if ui.button("−").clicked() {
                        self.zoom = Some((self.zoom.unwrap_or(fit) / 1.25).max(0.01));
                    }
                    if ui.button("+").clicked() {
                        self.zoom = Some((self.zoom.unwrap_or(fit) * 1.25).min(8.0));
                    }
                    if ui.button("Actual pixels").clicked() {
                        self.zoom = Some(1.0);
                    }
                    ui.label(format!("{:.0}%", self.zoom.unwrap_or(fit) * 100.0));
                });
                egui::ScrollArea::horizontal()
                    .id_salt("screenshot")
                    .show(ui, |ui| {
                        ui.add(
                            egui::Image::new(&capture.texture)
                                .fit_to_exact_size(native * self.zoom.unwrap_or(fit)),
                        );
                    });
            });
    }
}

fn unmatched(a: &Slot, b: &Slot) -> Vec<&'static str> {
    [1, 3, 4, 5, 6, 7, 8]
        .into_iter()
        .filter_map(|i| {
            let left = a.details[i].trim();
            let right = b.details[i].trim();
            (left.is_empty() || !left.eq_ignore_ascii_case(right)).then_some(FIELDS[i])
        })
        .collect()
}

fn difference(a: &[u8], b: &[u8]) -> (Vec<egui::Color32>, usize) {
    let mut changed = 0;
    let pixels = a
        .chunks_exact(4)
        .zip(b.chunks_exact(4))
        .map(|(x, y)| {
            let delta = x
                .iter()
                .zip(y)
                .map(|(&v, &w)| v.abs_diff(w))
                .max()
                .unwrap_or(0);
            changed += usize::from(delta != 0);
            egui::Color32::from_gray(delta)
        })
        .collect();
    (pixels, changed)
}

struct Diff {
    sources: [egui::TextureId; 2],
    texture: egui::TextureHandle,
    changed: usize,
}

#[derive(Default)]
pub struct Overlay {
    layout_diff: Option<([egui::TextureId; 2], crate::browser::Page, usize)>,
    opacity: Option<u8>,
    diff: Option<Diff>,
}

impl Overlay {
    pub fn ui(&mut self, ui: &mut egui::Ui, a: &Evidence, b: &Evidence) {
        self.compare(ui, a.active(), b.active(), false);
    }
    pub fn browser(
        &mut self,
        ui: &mut egui::Ui,
        a: &crate::browser::Preview,
        i: usize,
        b: &crate::browser::Preview,
        j: usize,
    ) {
        ui.heading("Automatic layout comparison");
        ui.label("Local Chromium · top-left alignment · no mail client captures");
        let (Some(left), Some(right)) = (a.page(i), b.page(j)) else {
            ui.label(format!("A · {}     B · {}", a.note(i), b.note(j)));
            return;
        };
        let (Some(x), Some(y)) = (a.rgba(i), b.rgba(j)) else {
            ui.label("Comparison unavailable for clipped layouts.");
            return;
        };
        let ids = [left.id(), right.id()];
        let [w, h] = left.size();
        let [w2, h2] = right.size();
        ui.label(format!(
            "A · {} · {w} × {h}     B · {} · {w2} × {h2}",
            crate::browser::profile(i).unwrap_or_default(),
            crate::browser::profile(j).unwrap_or_default()
        ));
        if w != w2 {
            ui.label("Select matching viewport widths.");
            return;
        }
        if self.layout_diff.as_ref().is_none_or(|d| d.0 != ids) {
            let (mut pixels, mut changed) = difference(x, y);
            let extra = w * h.abs_diff(h2);
            changed += extra;
            pixels.resize(w * h.max(h2), egui::Color32::from_rgb(235, 125, 35));
            let page =
                crate::browser::Page::upload(ui.ctx(), w, &pixels, egui::TextureOptions::NEAREST);
            self.layout_diff = Some((ids, page, changed));
        }
        if let Some((_, page, changed)) = &self.layout_diff {
            ui.strong(format!("{changed} of {} pixels differ", w * h.max(h2)));
            if *changed == 0 {
                ui.label("Both local layouts match. Actual clients may still differ.");
                return;
            }
            ui.label(
                "Black pixels match. Brighter pixels differ more. Orange indicates extra height.",
            );
            egui::ScrollArea::both().show(ui, |ui| {
                page.draw(ui, 1. / ui.ctx().pixels_per_point());
            });
        }
    }
    pub fn clients(&mut self, ui: &mut egui::Ui, doc: &Evidence) {
        ui.heading("Gmail web and New Outlook");
        ui.label("A · Gmail web      B · New Outlook");
        self.compare(ui, &doc.slots[2], &doc.slots[1], true);
    }
    fn compare(&mut self, ui: &mut egui::Ui, a: &Slot, b: &Slot, same_send: bool) {
        let (Some(left), Some(right)) = (&a.capture, &b.capture) else {
            self.diff = None;
            ui.label("Add a screenshot to each side to compare captures.");
            return;
        };
        let sources = [left.texture.id(), right.texture.id()];
        if self.diff.as_ref().is_some_and(|d| d.sources != sources) {
            self.diff = None;
        }
        for (side, evidence, capture) in [("A", a, left), ("B", b, right)] {
            let [w, h] = capture.texture.size();
            ui.label(format!(
                "{side} · {} · {} · {w} × {h} px · SHA-256 {}…",
                evidence.label(),
                capture.name,
                &capture.hash[..12]
            ))
            .on_hover_text(&capture.hash);
        }
        let size = left.texture.size();
        if size != right.texture.size() {
            ui.label("Comparison requires identical screenshot dimensions.");
            return;
        }
        let missing = unmatched(a, b);
        if !same_send && !missing.is_empty() {
            ui.label(format!(
                "Fill in matching capture details on both sides for {}.",
                missing.join(", ")
            ));
            return;
        }
        if same_send {
            ui.small("Raw pixel comparison. Different zoom, crop position, color profiles or fonts may affect results. Capture conditions are unverified.");
        } else {
            ui.small("Conditions match the entered details. Check alignment and content before interpreting differences.");
        }
        let opacity = self.opacity.get_or_insert(50);
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(self.diff.is_none(), "Overlay")
                .clicked()
            {
                self.diff = None;
            }
            if let (Some(x), Some(y)) = (&left.rgba, &right.rgba) {
                if ui
                    .selectable_label(self.diff.is_some(), "Pixel difference")
                    .clicked()
                    && self.diff.is_none()
                {
                    let (pixels, changed) = difference(x, y);
                    let texture = ui.ctx().load_texture(
                        "Screenshot difference",
                        egui::ColorImage::new(size, pixels),
                        egui::TextureOptions::NEAREST,
                    );
                    self.diff = Some(Diff {
                        sources,
                        texture,
                        changed,
                    });
                }
            } else {
                ui.small("Pixel difference supports up to 4 MP.");
            }
            if self.diff.is_none() {
                ui.add(
                    egui::Slider::new(opacity, 0..=100)
                        .suffix("%")
                        .text("B over A"),
                );
            }
        });
        if let Some(diff) = &self.diff {
            ui.small(format!("{} of {} pixels changed · Black means identical. Brightness shows the largest RGBA channel difference.", diff.changed, size[0] * size[1]));
        }
        let native = left.texture.size_vec2() / ui.ctx().pixels_per_point();
        let scale = (ui.available_width() / native.x)
            .min(ui.available_height() / native.y)
            .clamp(0.0, 1.0);
        let (rect, _) = ui.allocate_exact_size(native * scale, egui::Sense::hover());
        let draw = |id, alpha| {
            ui.painter().image(
                id,
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                egui::Color32::from_white_alpha(alpha),
            )
        };
        if let Some(diff) = &self.diff {
            draw(diff.texture.id(), 255);
        } else {
            draw(sources[0], 255);
            draw(sources[1], (u16::from(*opacity) * 255 / 100) as u8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditions_require_explicit_values_but_allow_different_clients() {
        let mut a = Evidence::default();
        let mut b = Evidence::default();
        assert_eq!(a.label(), "Unspecified client");
        assert_eq!(unmatched(a.active(), b.active()).len(), 7);
        for i in [1, 3, 4, 5, 6, 7, 8] {
            a.slots[a.selected].details[i] = "Same".into();
            b.slots[b.selected].details[i] = " same ".into();
        }
        b.slots[b.selected].details[0] = "Other build".into();
        assert!(unmatched(a.active(), b.active()).is_empty());
        b.slots[b.selected].details[4] = "Dark".into();
        assert_eq!(unmatched(a.active(), b.active()), ["Theme"]);
    }

    #[test]
    fn switching_preserves_captures_and_reclaims_replacement_budget() {
        let ctx = egui::Context::default();
        let mut e = Evidence::default();
        assert!(!e.has_any());
        for i in 0..crate::PROFILES.len() {
            e.select_profile(i);
            assert_eq!(e.profile(), i);
            assert!(e.texture().is_none());
            assert_eq!(e.remaining(), DOCUMENT_PIXELS - 4 * i);
            e.slots[i].details[0] = format!("Build {i}");
            e.slots[i].capture = Some(Capture {
                name: "test".into(),
                hash: format!("{i:064x}"),
                rgba: None,
                texture: ctx.load_texture(
                    "test",
                    egui::ColorImage::filled([2, 2], egui::Color32::BLACK),
                    Default::default(),
                ),
            });
            assert_eq!(e.remaining(), DOCUMENT_PIXELS - 4 * i);
            e.slots[i].pending = Some(Pending::Clear);
        }
        e.select_profile(0);
        assert!(e.has_any());
        assert!(e.active().pending.is_none());
        assert_eq!(e.label(), "Build 0");
        assert_eq!(e.hash(), e.hash_for(0));
        assert_ne!(e.hash(), e.hash_for(1));
        e.slots[0] = Slot::default();
        assert!(e.texture().is_none());
        assert!(e.texture_for(1).is_some());
        assert_eq!(e.label_for(1), "Build 1");
    }

    #[test]
    fn difference_counts_pixels_once_and_includes_alpha() {
        let (pixels, n) = difference(&[0; 12], &[0, 0, 0, 0, 3, 8, 4, 0, 0, 0, 0, 255]);
        assert_eq!(n, 2);
        assert_eq!(
            pixels,
            [
                egui::Color32::BLACK,
                egui::Color32::from_gray(8),
                egui::Color32::WHITE
            ]
        );
    }

    #[test]
    fn replacing_requires_confirmation_and_failed_load_preserves_details() {
        let ctx = egui::Context::default();
        let mut e = Slot {
            capture: Some(Capture {
                name: "original".into(),
                hash: "0".repeat(64),
                rgba: None,
                texture: ctx.load_texture(
                    "test",
                    egui::ColorImage::filled([1, 1], egui::Color32::BLACK),
                    Default::default(),
                ),
            }),
            ..Default::default()
        };
        e.details[0] = "Original client".into();
        e.load_file(Path::new(""), &ctx, DOCUMENT_PIXELS);
        assert!(e.error.is_none());
        let Some(Pending::Replace(path)) = e.pending.take() else {
            panic!()
        };
        e.install(&path, &ctx, DOCUMENT_PIXELS);
        assert!(e.error.is_some());
        assert_eq!(e.label(), "Original client");
        assert_eq!(e.capture.unwrap().name, "original");
    }
}
