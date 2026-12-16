//! Local OpenType shaping and bidirectional layout for complex scripts.
use cosmic_text::{
    Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight,
};
use eframe::egui::{self, Color32, Rect, TextureHandle, Vec2, vec2};
use std::{cell::RefCell, collections::HashMap};

thread_local! {
 static ENGINE: RefCell<(FontSystem,SwashCache)>=RefCell::new((FontSystem::new(),SwashCache::new()));
}
#[derive(Default)]
pub struct Cache {
    runs: HashMap<egui::Id, Run>,
    pixels: usize,
}
#[derive(Clone)]
pub struct Run {
    pub size: Vec2,
    texture: Option<TextureHandle>,
}
impl Run {
    pub fn draw(&self, p: &egui::Painter, pos: egui::Pos2, color: Color32) {
        if let Some(t) = &self.texture {
            p.image(
                t.id(),
                Rect::from_min_size(pos, self.size),
                Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                color,
            );
        }
    }
}
pub struct Style {
    pub size: f32,
    pub line: f32,
    pub width: f32,
    pub bold: bool,
    pub align: f32,
    pub rtl: bool,
    pub clamp: usize,
}
pub fn rtl(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).is_some_and(
        |c| matches!(c,'\u{590}'..='\u{8ff}'|'\u{fb1d}'..='\u{fdff}'|'\u{fe70}'..='\u{fefc}'),
    )
}
impl Cache {
    pub fn shape(&mut self, p: &egui::Painter, value: &str, s: Style) -> Run {
        let pp = p.ctx().pixels_per_point();
        let width = (s.width * pp).round().clamp(1., 4096.) as usize;
        let size = (s.size * pp).clamp(6., 240.);
        let height = (size * s.line).max(1.);
        let id = egui::Id::new((
            value,
            width,
            size.to_bits(),
            height.to_bits(),
            s.bold,
            s.align.to_bits(),
            s.rtl,
            s.clamp,
            pp.to_bits(),
        ));
        if let Some(run) = self.runs.get(&id) {
            return run.clone();
        }
        let run = ENGINE.with_borrow_mut(|(fonts, cache)| {
            let mut buf = Buffer::new(fonts, Metrics::new(size, height));
            let cap = (4_194_304 / width).min(4096);
            buf.set_size(fonts, Some(width as f32), Some(cap as f32));
            let attrs = Attrs::new()
                .family(Family::Name("Tahoma"))
                .weight(if s.bold { Weight::BOLD } else { Weight::NORMAL });
            let content = if s.rtl {
                format!("\u{200f}{value}")
            } else {
                value.to_owned()
            };
            buf.set_text(fonts, &content, &attrs, Shaping::Advanced);
            let align = if s.align == 0.5 {
                Align::Center
            } else if s.align == 1. {
                Align::Right
            } else {
                Align::Left
            };
            for l in &mut buf.lines {
                l.set_align(Some(align));
            }
            buf.shape_until_scroll(fonts, false);
            let mut used = 1f32;
            let mut bottom = height;
            for run in buf.layout_runs().take(s.clamp) {
                used = used.max(run.line_w);
                bottom = run.line_top + run.line_height;
            }
            let w = (used.ceil() as usize + 2).min(width);
            let h = (bottom.ceil() as usize).clamp(1, cap);
            let shift = ((width - w) as f32 * s.align).round() as i32;
            let size = vec2(w as f32, h as f32) / pp;
            if self.pixels + w * h > 12_000_000 || self.runs.len() > 2048 {
                self.runs.clear();
                self.pixels = 0;
            }
            let mut pixels = vec![Color32::TRANSPARENT; w * h];
            buf.draw(fonts, cache, Color::rgb(255, 255, 255), |x, y, _, _, c| {
                let x = x - shift;
                if x >= 0 && x < w as i32 && y >= 0 && y < h as i32 {
                    let cell = &mut pixels[y as usize * w + x as usize];
                    *cell = Color32::from_white_alpha(cell.a().max(c.a()));
                }
            });
            self.pixels += w * h;
            let texture = p.ctx().load_texture(
                "Shaped text",
                egui::ColorImage::new([w, h], pixels),
                egui::TextureOptions::LINEAR,
            );
            Run {
                size,
                texture: Some(texture),
            }
        });
        self.runs.insert(id, run.clone());
        run
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arabic_joins_and_preserves_mixed_direction() {
        assert!(rtl("06 تشرين الثاني 2026"));
        let mut f = FontSystem::new();
        let mut b = Buffer::new(&mut f, Metrics::new(19., 26.));
        b.set_text(
            &mut f,
            "السّلام 2026",
            &Attrs::new().family(Family::Name("Tahoma")),
            Shaping::Advanced,
        );
        let r = b.layout_runs().next().unwrap();
        assert!(r.rtl && r.glyphs.iter().all(|g| g.glyph_id != 0));
        assert!(r.glyphs.iter().any(|g| g.level.is_ltr()));
        assert!(r.glyphs.iter().any(|g| g.level.is_rtl()));
    }
}
