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
    zoom: Option<f32>,
}

struct Capture {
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
            texture: ctx.load_texture(&hash, image, egui::TextureOptions::LINEAR),
            hash,
        })
    }
}

impl Evidence {
    pub fn hash(&self) -> Option<&str> {
        self.capture.as_ref().map(|capture| capture.hash.as_str())
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let teal = egui::Color32::from_rgb(0, 100, 95);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Screenshot evidence")
                    .strong()
                    .color(teal),
            );
            if ui.button("Choose screenshot…").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Screenshot", &["png", "jpg", "jpeg"])
                    .pick_file()
            {
                match Capture::load(&path, ui.ctx()) {
                    Ok(capture) => {
                        self.capture = Some(capture);
                        self.zoom = None;
                        self.error = None;
                    }
                    Err(err) => self.error = Some(err),
                }
            }
            if ui
                .button("Clear")
                .on_hover_text("Remove screenshot and capture details")
                .clicked()
            {
                *self = Self::default();
            }
        });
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
                    .default_open(true)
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
                        ui.image((capture.texture.id(), native * self.zoom.unwrap_or(fit)));
                    });
            });
    }
}
