use eframe::egui::{self, Color32 as C, FontFamily, FontId, Rect, Shape, pos2, vec2};
use html5gum::{DefaultEmitter, Token, Tokenizer};

pub struct Options<'a> {
    pub width: f32,
    pub scale: f32,
    pub dark: bool,
    pub classic: bool,
    pub highlight: Option<usize>,
    pub images: &'a std::collections::HashMap<String, egui::TextureHandle>,
}

pub struct Layout(Node);
#[derive(Default)]
struct Node {
    tag: String,
    line: usize,
    text: String,
    children: Vec<Node>,
    src: String,
    margin: [f32; 4],
    pad: [f32; 4],
    size: Option<f32>,
    vw: Option<f32>,
    align: Option<f32>,
    serif: Option<bool>,
    bg: Option<C>,
    fg: Option<C>,
    radius: f32,
    width: Option<f32>,
    height: Option<f32>,
    hidden: bool,
}
fn px(s: &str) -> Option<f32> {
    s.trim()
        .trim_end_matches("px")
        .parse::<f32>()
        .ok()
        .filter(|x| x.is_finite())
        .map(|x| x.clamp(0., 1600.))
}
fn color(s: &str) -> Option<C> {
    match s.split_whitespace().next()? {
        "white" => Some(C::WHITE),
        "black" => Some(C::BLACK),
        "red" => Some(C::RED),
        x if x.starts_with('#') && x.is_ascii() => C::from_hex(x).ok(),
        _ => None,
    }
}
fn spacing(a: &mut [f32; 4], suffix: &str, value: &str) {
    if suffix.is_empty() {
        let v: Vec<_> = value
            .split_whitespace()
            .take(4)
            .map(|x| px(x).unwrap_or_default().min(200.))
            .collect();
        *a = match v.as_slice() {
            [t, r, b, l] => [*t, *r, *b, *l],
            [t, r, b] => [*t, *r, *b, *r],
            [t, r] => [*t, *r, *t, *r],
            [t] => [*t; 4],
            _ => *a,
        };
    } else if let Some(i) = ["-top", "-right", "-bottom", "-left"]
        .iter()
        .position(|x| *x == suffix)
    {
        a[i] = px(value).unwrap_or_default().min(200.);
    }
}
impl Node {
    fn style(&mut self, k: &str, v: &str) {
        match k {
            "font-family" => {
                self.serif = Some(v.contains("georgia") || v.contains("times") || v == "serif")
            }
            "font-size" => {
                self.size = px(v);
                self.vw = v.strip_suffix("vw").and_then(px);
            }
            "background" | "background-color" => self.bg = color(v),
            "color" => self.fg = color(v),
            "width" => self.width = px(v),
            "height" => self.height = px(v),
            "border-radius" => self.radius = px(v).unwrap_or_default(),
            "text-align" => {
                self.align = Some(match v {
                    "center" => 0.5,
                    "right" => 1.,
                    _ => 0.,
                })
            }
            "display" if v == "none" => self.hidden = true,
            "visibility" if v == "hidden" => self.hidden = true,
            _ if k.starts_with("padding") => spacing(&mut self.pad, &k[7..], v),
            _ if k.starts_with("margin") => spacing(&mut self.margin, &k[6..], v),
            _ => {}
        }
    }
}
fn close(stack: &mut Vec<Node>) {
    let child = stack.pop().unwrap();
    if !child.hidden {
        stack.last_mut().unwrap().children.push(child);
    }
}
impl Layout {
    pub fn parse(html: &str, plain: &str) -> Self {
        let mut stack = vec![Node::default()];
        if html.trim().is_empty() {
            for (i, s) in plain.lines().take(2000).enumerate() {
                stack[0].children.push(Node {
                    line: i + 1,
                    text: s.chars().take(2048).collect(),
                    tag: if s.is_empty() { "br" } else { "p" }.into(),
                    ..Default::default()
                });
            }
            return Self(stack.pop().unwrap());
        }
        let html = &html[..html.floor_char_boundary(html.len().min(2_000_000))];
        let lines: Vec<_> = html
            .bytes()
            .enumerate()
            .filter_map(|(i, c)| {
                (c == b'\n' || (c == b'\r' && html.as_bytes().get(i + 1) != Some(&b'\n')))
                    .then_some(i)
            })
            .collect();
        let mut emitter = DefaultEmitter::<usize>::new_with_span();
        emitter.naively_switch_states(true);
        for token in Tokenizer::new_with_emitter(html, emitter)
            .flatten()
            .take(12000)
        {
            match token {
                Token::StartTag(t) => {
                    if stack.len() > 64 {
                        break;
                    }
                    let tag = String::from_utf8_lossy(&t.name.0).into_owned();
                    let attr = |k: &str| {
                        t.attributes
                            .get(k.as_bytes())
                            .and_then(|v| std::str::from_utf8(&v.value.0).ok())
                    };
                    let mut n = Node {
                        line: 1 + lines.partition_point(|&x| x < t.span.start),
                        tag,
                        ..Default::default()
                    };
                    match n.tag.as_str() {
                        "head" | "script" | "style" | "title" | "template" | "noscript"
                        | "iframe" | "svg" => n.hidden = true,
                        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                            n.size = Some(match n.tag.as_str() {
                                "h1" => 36.,
                                "h2" => 27.,
                                _ => 19.,
                            });
                            n.margin = [16., 0., 10., 0.]
                        }
                        "p" => n.margin = [8., 0., 8., 0.],
                        "hr" => n.margin = [12., 0., 12., 0.],
                        "center" => n.align = Some(0.5),
                        "img" => {
                            n.src = attr("src").unwrap_or("").to_owned();
                            n.text = attr("alt").unwrap_or("").chars().take(120).collect()
                        }
                        _ => {}
                    }
                    n.hidden |= attr("hidden").is_some();
                    for (key, css) in [
                        ("width", "width"),
                        ("height", "height"),
                        ("bgcolor", "background"),
                        ("align", "text-align"),
                    ] {
                        if let Some(v) = attr(key) {
                            n.style(css, &v.to_ascii_lowercase())
                        }
                    }
                    for part in attr("style").unwrap_or("").to_ascii_lowercase().split(';') {
                        if let Some((k, v)) = part.split_once(':') {
                            n.style(k.trim(), v.trim_end_matches("!important").trim())
                        }
                    }
                    let void = t.self_closing
                        || matches!(
                            n.tag.as_str(),
                            "area"
                                | "base"
                                | "br"
                                | "col"
                                | "embed"
                                | "hr"
                                | "img"
                                | "input"
                                | "link"
                                | "meta"
                                | "param"
                                | "source"
                                | "track"
                                | "wbr"
                        );
                    stack.push(n);
                    if void {
                        close(&mut stack)
                    }
                }
                Token::EndTag(t) => {
                    if let Some(i) = stack
                        .iter()
                        .rposition(|n| n.tag.as_bytes() == t.name.0 && !n.tag.is_empty())
                    {
                        while stack.len() > i {
                            close(&mut stack)
                        }
                    }
                }
                Token::String(s) => {
                    let n = stack.last_mut().unwrap();
                    let v = String::from_utf8_lossy(&s.value.0);
                    let text = v.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !text.is_empty() && !n.hidden {
                        if n.line > 0 && n.children.is_empty() && n.text.is_empty() {
                            n.text = text
                        } else {
                            n.children.push(Node {
                                line: 1 + lines.partition_point(|&x| x < s.span.start),
                                text,
                                ..Default::default()
                            })
                        }
                    }
                }
                _ => {}
            }
        }
        while stack.len() > 1 {
            close(&mut stack)
        }
        Self(stack.pop().unwrap())
    }

    pub fn draw(&self, ui: &mut egui::Ui, opts: Options<'_>) -> Option<usize> {
        let start = ui.next_widget_position();
        let w = opts.width * opts.scale;
        let mut renderer = Renderer {
            p: ui.painter().clone(),
            hit: None,
            mark: None,
            mouse: ui.input(|i| i.pointer.interact_pos()),
            o: opts,
        };
        let paper = renderer.p.add(Shape::Noop);
        let h = renderer
            .paint(
                &self.0,
                start,
                w,
                Text {
                    size: 16.,
                    serif: false,
                    fg: C::from_rgb(37, 40, 44),
                    align: 0.,
                },
            )
            .max(1.);
        let rect = Rect::from_min_size(start, vec2(w, h));
        renderer
            .p
            .set(paper, Shape::rect_filled(rect, 0, renderer.tone(C::WHITE)));
        if let Some(r) = renderer.mark {
            renderer.p.rect_stroke(
                r,
                0,
                (2., C::from_rgb(245, 134, 38)),
                egui::StrokeKind::Inside,
            );
            ui.ctx()
                .data_mut(|d| d.insert_temp(ui.id().with("highlight"), r));
        }
        let response = ui.allocate_rect(rect, egui::Sense::click());
        if response.clicked() {
            renderer.hit
        } else {
            None
        }
    }
}

#[derive(Clone, Copy)]
struct Text {
    size: f32,
    serif: bool,
    fg: C,
    align: f32,
}
struct Renderer<'a> {
    p: egui::Painter,
    o: Options<'a>,
    hit: Option<usize>,
    mark: Option<Rect>,
    mouse: Option<egui::Pos2>,
}
impl Renderer<'_> {
    fn tone(&self, c: C) -> C {
        if !self.o.dark {
            return c;
        }
        let f = |x: u8| 242 - (x as f32 * 0.85) as u8;
        C::from_rgb(f(c.r()), f(c.g()), f(c.b()))
    }
    fn paint(&mut self, n: &Node, start: egui::Pos2, available: f32, parent: Text) -> f32 {
        let s = self.o.scale;
        let link = n.tag == "a";
        let button = link && n.bg.is_some();
        let classic = button && self.o.classic;
        let text = Text {
            size: n
                .vw
                .map(|x| x * self.o.width / 100.)
                .or(n.size)
                .unwrap_or(parent.size)
                .clamp(7., 88.),
            serif: n.serif.unwrap_or(parent.serif),
            align: n.align.unwrap_or(parent.align),
            fg: if classic {
                C::from_rgb(39, 92, 166)
            } else {
                n.fg.unwrap_or(parent.fg)
            },
        };
        let [mt, mr, mb, ml] = n.margin.map(|x| x * s);
        let [pt, pr, pb, pl] = if classic {
            [0.; 4]
        } else {
            n.pad.map(|x| x * s)
        };
        let room = (available - ml - mr).max(1.);
        let mut w = n.width.map_or(room, |x| (x * s).min(room)).max(1.);
        let font = FontId::new(
            text.size * s,
            if text.serif {
                FontFamily::Name("serif".into())
            } else {
                FontFamily::Proportional
            },
        );
        let image = n.tag == "img";
        let galley = (!image && !n.text.is_empty()).then(|| {
            self.p.layout(
                n.text.chars().take(8192).collect(),
                font,
                self.tone(text.fg),
                (w - pl - pr).max(1.),
            )
        });
        if button
            && n.width.is_none()
            && let Some(g) = &galley
        {
            w = w.min(g.size().x + pl + pr)
        }
        let x = start.x + ml + (room - w) * text.align;
        let top = start.y + mt;
        let mut y = top + pt;
        let inner = (w - pl - pr).max(1.);
        let bg = self.p.add(Shape::Noop);
        let previous = self.hit.take();
        if image {
            let tex = self.o.images.get(&n.src).or_else(|| {
                n.src
                    .strip_prefix("./")
                    .and_then(|name| self.o.images.get(name))
            });
            let ratio = tex
                .map(|t| {
                    let a = t.size_vec2();
                    a.y / a.x
                })
                .unwrap_or(0.4);
            let h = n
                .height
                .map_or(inner * ratio, |v| {
                    v * s * (inner / n.width.unwrap_or(inner / s).max(1.) / s).min(1.)
                })
                .clamp(1., 1200. * s);
            let r = Rect::from_min_size(pos2(x + pl, y), vec2(inner, h));
            if let Some(t) = tex {
                self.p.image(
                    t.id(),
                    r,
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    C::WHITE,
                );
            } else {
                let p = self.p.with_clip_rect(r);
                p.rect_filled(r, 0, self.tone(C::from_rgb(230, 234, 234)));
                p.text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    if n.text.is_empty() {
                        "Image unavailable"
                    } else {
                        &n.text
                    },
                    FontId::proportional(13. * s),
                    self.tone(C::from_gray(91)),
                );
            }
            y += h;
        } else if n.tag == "hr" {
            self.p.hline(
                x + pl..=x + pl + inner,
                y,
                (s, self.tone(n.bg.or(n.fg).unwrap_or(C::from_gray(200)))),
            );
            y += s;
        } else if let Some(g) = galley {
            let offset = (inner - g.size().x).max(0.) * text.align;
            let pos = pos2(x + pl + offset, y);
            y += g.size().y;
            if link && (!button || classic) {
                self.p
                    .hline(pos.x..=pos.x + g.size().x, y, (s, self.tone(text.fg)));
            }
            self.p
                .with_clip_rect(Rect::from_min_size(
                    pos2(x + pl, pos.y),
                    vec2(inner, y - pos.y),
                ))
                .galley(pos, g, self.tone(text.fg));
        }
        // The first break after text is implicit in this stacked layout.
        let mut after_text = !n.text.is_empty();
        for child in &n.children {
            if child.tag == "br" && after_text {
                after_text = false;
                continue;
            }
            after_text = !child.text.is_empty();
            y += self.paint(child, pos2(x + pl, y), inner, text);
        }
        if n.tag == "br" {
            y += s * text.size
        }
        let rect = Rect::from_min_size(pos2(x, top), vec2(w, y + pb - top));
        if let Some(c) = n.bg
            && !classic
        {
            self.p.set(
                bg,
                Shape::rect_filled(rect, (n.radius * s) as u8, self.tone(c)),
            );
        }
        if n.line > 0 && rect.height() > 0. {
            if self.o.highlight == Some(n.line) {
                self.mark = Some(rect)
            }
            if self.hit.is_none() && self.mouse.is_some_and(|m| rect.contains(m)) {
                self.hit = Some(n.line)
            }
        }
        self.hit = self.hit.or(previous);
        mt + rect.height() + mb
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inert() {
        let l = Layout::parse(
            "<style>bad</style><div style='display:none'>hidden</div>\n<p style='padding: 5px 9px;color:#123456'>A &amp; B</p>",
            "",
        );
        assert_eq!(l.0.children.len(), 1);
        let p = &l.0.children[0];
        assert_eq!(p.line, 2);
        assert_eq!(p.pad, [5., 9., 5., 9.]);
        assert_eq!(p.text, "A & B");
        assert_eq!(p.fg, Some(C::from_rgb(18, 52, 86)));
    }
    #[test]
    fn literal() {
        let l = Layout::parse("", "<script>\n\nline");
        assert_eq!(l.0.children[0].text, "<script>");
        assert_eq!(l.0.children[2].line, 3);
    }
}
