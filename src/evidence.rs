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
    fn load(path: &Path, ctx: &egui::Context) -> Result<Self, String> {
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
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(w);
        limits.max_image_height = Some(h);
        limits.max_alloc = Some(192 * 1024 * 1024);
        let mut decoder = reader();
        decoder.limits(limits);
        let pixels = decoder.decode().map_err(invalid)?.into_rgba8();
        let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &pixels);
        let hash = format!("{:x}", Sha256::digest(&bytes));
        Ok(Self {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            rgba: (pixels.as_raw().len() <= DIFF_LIMIT * 4).then(|| pixels.into_raw()),
            texture: ctx.load_texture(&hash, image, egui::TextureOptions::LINEAR),
            hash,
        })
    }
}

impl Evidence {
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

    pub fn load_file(&mut self, path: &Path, ctx: &egui::Context) {
        self.error = None;
        if self.capture.is_some() {
            self.pending = Some(Pending::Replace(path.to_owned()));
        } else {
            self.pending = None;
            self.install(path, ctx);
        }
    }

    fn install(&mut self, path: &Path, ctx: &egui::Context) {
        match Capture::load(path, ctx) {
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

    pub fn ui(&mut self, ui: &mut egui::Ui) {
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
                self.load_file(&path, ui.ctx());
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
                    ui.label("Remove the screenshot and all capture details?");
                    "Clear all"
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
                        Pending::Replace(path) => self.install(&path, ui.ctx()),
                    }
                } else {
                    self.pending = Some(action);
                }
            });
        }
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.small("Local PNG or JPEG, up to 24 MiB and 16 MP. Details stay in this session.");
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
                                    cell.add(edit.desired_width(f32::INFINITY))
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

fn unmatched(a: &Evidence, b: &Evidence) -> Vec<&'static str> {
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
    opacity: Option<u8>,
    diff: Option<Diff>,
}

impl Overlay {
    pub fn ui(&mut self, ui: &mut egui::Ui, a: &Evidence, b: &Evidence) {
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
        if !missing.is_empty() {
            ui.label(format!(
                "Fill in matching capture details on both sides for {}.",
                missing.join(", ")
            ));
            return;
        }
        ui.small("Conditions match the entered details. Check alignment and content before interpreting differences.");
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
        assert_eq!(unmatched(&a, &b).len(), 7);
        for i in [1, 3, 4, 5, 6, 7, 8] {
            a.details[i] = "Same".into();
            b.details[i] = " same ".into();
        }
        b.details[0] = "Other build".into();
        assert!(unmatched(&a, &b).is_empty());
        b.details[4] = "Dark".into();
        assert_eq!(unmatched(&a, &b), ["Theme"]);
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
        let mut e = Evidence {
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
        e.load_file(Path::new(""), &ctx);
        assert!(e.error.is_none());
        let Some(Pending::Replace(path)) = e.pending.take() else {
            panic!()
        };
        e.install(&path, &ctx);
        assert!(e.error.is_some());
        assert_eq!(e.label(), "Original client");
        assert_eq!(e.capture.unwrap().name, "original");
    }
}
