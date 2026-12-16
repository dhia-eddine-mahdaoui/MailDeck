use eframe::egui;
use image::{ImageFormat, ImageReader, Limits};
use mail_parser::{MessageParser, MimeHeaders};
use std::io::Cursor;

const MAX_BYTES: usize = 10 * 1024 * 1024;
const MAX_PIXELS: u64 = 4_194_304;

struct Asset {
    label: String,
    bytes: Vec<u8>,
    format: ImageFormat,
}

fn collect(raw: &[u8]) -> Vec<Asset> {
    let mut assets = Vec::new();
    if raw.len() > MAX_BYTES {
        return assets;
    }
    let Some(mail) = MessageParser::default().parse(raw) else {
        return assets;
    };
    let mut remaining = MAX_BYTES;
    for (index, part) in mail.parts.iter().take(128).enumerate() {
        let Some(cid) = part.content_id() else {
            continue;
        };
        let cid = cid.trim().trim_matches(['<', '>']);
        if cid.is_empty()
            || cid.len() > 512
            || cid.chars().any(char::is_control)
            || part.is_encoding_problem
            || part.contents().len() > remaining
        {
            continue;
        }
        let Some(ct) = part.content_type() else {
            continue;
        };
        if !ct.c_type.eq_ignore_ascii_case("image") {
            continue;
        }
        let format = match ct
            .c_subtype
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "png" => ImageFormat::Png,
            "jpeg" => ImageFormat::Jpeg,
            _ => continue,
        };
        remaining -= part.contents().len();
        assets.push(Asset {
            label: format!("#{}  cid:{cid}", index + 1),
            bytes: part.contents().to_vec(),
            format,
        });
    }
    assets
}

pub fn remote(bytes: Vec<u8>) -> Result<egui::ColorImage, &'static str> {
    let format = image::guess_format(&bytes).map_err(|_| "Response is not a recognized image")?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Gif | ImageFormat::WebP
    ) {
        return Err("Unsupported format. Use PNG, JPEG, GIF or WebP");
    }
    decode_sized(
        &Asset {
            label: String::new(),
            bytes,
            format,
        },
        true,
    )
}

fn decode(asset: &Asset) -> Result<egui::ColorImage, &'static str> {
    decode_sized(asset, false)
}

fn decode_sized(asset: &Asset, thumbnail: bool) -> Result<egui::ColorImage, &'static str> {
    let invalid = "Invalid image or decoder memory limit exceeded.";
    let mut limits = Limits::default();
    let side = if thumbnail { 8192 } else { 4096 };
    limits.max_image_width = Some(side);
    limits.max_image_height = Some(side);
    limits.max_alloc = Some(64 * 1024 * 1024);
    let reader = || {
        let mut reader = ImageReader::with_format(Cursor::new(&asset.bytes), asset.format);
        reader.limits(limits.clone());
        reader
    };
    let (w, h) = reader().into_dimensions().map_err(|_| invalid)?;
    let pixels = u64::from(w) * u64::from(h);
    let max = if thumbnail { 16_000_000 } else { MAX_PIXELS };
    if w == 0 || h == 0 || pixels > max {
        return Err(if thumbnail {
            "Image exceeds 16 MP or 8192 px per side"
        } else {
            "Preview limited to 4 megapixels and 4096 pixels per side."
        });
    }
    let image = reader().decode().map_err(|_| invalid)?;
    let rgba = if pixels > MAX_PIXELS || (thumbnail && w.max(h) > 4096) {
        image.thumbnail(2048, 2048)
    } else {
        image
    }
    .into_rgba8();
    let (w, h) = rgba.dimensions();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        rgba.as_raw(),
    ))
}

#[derive(Default)]
pub struct Assets {
    items: Option<Vec<Asset>>,
    selected: usize,
    preview: Option<Result<egui::TextureHandle, &'static str>>,
    zoom: Option<f32>,
}

impl Assets {
    pub fn ui(&mut self, ui: &mut egui::Ui, raw: &[u8]) {
        let items = self.items.get_or_insert_with(|| collect(raw));
        if items.is_empty() {
            ui.weak("No embedded PNG or JPEG images with a Content-ID.");
            return;
        }
        let previous = self.selected;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("Image {} of {}", self.selected + 1, items.len()));
            egui::ComboBox::from_id_salt("cid_images")
                .width(ui.available_width().clamp(100.0, 360.0))
                .truncate()
                .show_index(ui, &mut self.selected, items.len(), |i| &items[i].label);
        });
        if previous != self.selected {
            self.preview = None;
            self.zoom = None;
        }
        let asset = &items[self.selected];
        let preview = self.preview.get_or_insert_with(|| {
            decode(asset).map(|pixels| {
                ui.ctx()
                    .load_texture("Embedded image", pixels, egui::TextureOptions::LINEAR)
            })
        });
        match preview {
            Err(error) => {
                ui.label(*error);
            }
            Ok(texture) => {
                let size = texture.size_vec2();
                let fit = (ui.available_width() / size.x).clamp(0.01, 1.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} × {} px", size.x, size.y));
                    if ui
                        .selectable_label(self.zoom.is_none(), "Fit width")
                        .clicked()
                    {
                        self.zoom = None;
                    }
                    if ui.button("100%").clicked() {
                        self.zoom = Some(1.0);
                    }
                    let mut zoom = self.zoom.unwrap_or(fit);
                    if ui
                        .add(
                            egui::Slider::new(&mut zoom, 0.01..=4.0)
                                .logarithmic(true)
                                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                        )
                        .changed()
                    {
                        self.zoom = Some(zoom);
                    }
                });
                egui::ScrollArea::both()
                    .id_salt(("cid_preview", self.selected))
                    .max_height(560.0)
                    .show(ui, |ui| {
                        ui.image((texture.id(), size * self.zoom.unwrap_or(fit)));
                    });
            }
        }
    }
}

pub fn textures(
    sources: &mut crate::browser::Sources,
    ctx: &egui::Context,
    raw: &[u8],
) -> std::collections::HashMap<String, egui::TextureHandle> {
    let mut result = std::collections::HashMap::new();
    let mut remaining = 8_000_000;
    for asset in collect(raw).into_iter().take(24) {
        if let Some((_, cid)) = asset.label.split_once("  ")
            && let Ok(image) = decode(&asset)
            && image.pixels.len() <= remaining
        {
            remaining -= image.pixels.len();
            sources.insert(cid.to_owned(), asset.bytes.into());
            result.insert(
                cid.to_owned(),
                ctx.load_texture("Embedded image", image, egui::TextureOptions::LINEAR),
            );
        }
    }
    result
}

pub fn local(
    ctx: &egui::Context,
    path: &std::path::Path,
) -> Result<(String, egui::TextureHandle, std::sync::Arc<[u8]>), &'static str> {
    use std::io::Read;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid filename")?;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| "Could not read image")?;
    if bytes.len() > MAX_BYTES {
        return Err("Image exceeds 10 MiB");
    }
    let format = match image::guess_format(&bytes) {
        Ok(f @ (ImageFormat::Png | ImageFormat::Jpeg)) => f,
        _ => return Err("Choose a PNG or JPEG image"),
    };
    let asset = Asset {
        label: name.into(),
        format,
        bytes,
    };
    let image = decode(&asset)?;
    Ok((
        name.into(),
        ctx.load_texture("Local image", image, egui::TextureOptions::LINEAR),
        asset.bytes.into(),
    ))
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_cid_and_supported_type() {
        assert!(collect(b"Content-Type: image/png\r\n\r\nx").is_empty());
        assert!(collect(b"Content-Type: image/svg+xml\r\nContent-ID: <a>\r\n\r\nx").is_empty());
        let items =
            collect(b"Content-Type: image/jpeg\r\nContent-ID: <a>\r\n\r\nhttps://example.invalid/");
        assert_eq!(items.len(), 1);
        assert!(decode(&items[0]).is_err());
    }

    #[test]
    fn decodes_inline_png() {
        let mut raw = b"Content-Type: image/png\r\nContent-ID: <pixel>\r\n\r\n".to_vec();
        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(2, 3)
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        raw.extend(png.into_inner());
        assert_eq!(decode(&collect(&raw)[0]).unwrap().size, [2, 3]);
    }
}
