//! MailDeck / Signal. All dimensions are in a 1920 by 1080 film gate.
use std::{
    collections::HashMap,
    f32::consts::TAU,
    fs,
    io::{stdout, Write},
};
const W: usize = 1920;
const H: usize = 1080;
const BEAT: f32 = 4.3;
const N: usize = 40000;
fn sat(t: f32) -> f32 {
    t.clamp(0., 1.)
}
fn smooth(x: f32) -> f32 {
    let t = sat(x);
    t * t * (3. - 2. * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn hash(mut a: u32) -> u32 {
    a ^= a >> 16;
    a = a.wrapping_mul(0x7feb352d);
    a ^= a >> 15;
    a = a.wrapping_mul(0x846ca68b);
    a ^ (a >> 16)
}
fn rnd(i: u32) -> f32 {
    hash(i) as f32 / 4294967296.
}
#[derive(Clone, Copy, Default)]
struct P {
    x: f32,
    y: f32,
    z: f32,
}
fn pt(x: f32, y: f32, z: f32) -> P {
    P { x, y, z }
}
fn blend(a: P, b: P, t: f32) -> P {
    pt(mix(a.x, b.x, t), mix(a.y, b.y, t), mix(a.z, b.z, t))
}
#[derive(Clone, Copy)]
struct Star {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    shapes: [P; 10],
    light: [f32; 10],
}
fn make(i: usize) -> Star {
    let j = i as u32 * 29;
    let (a, b, c, d, e) = (rnd(j + 1), rnd(j + 2), rnd(j + 3), rnd(j + 4), rnd(j + 5));
    let x = a * 2. - 1.;
    let y = b * 2. - 1.;
    let z = c * 2. - 1.;
    let mut star = Star {
        a,
        b,
        c,
        d,
        e,
        shapes: [P::default(); 10],
        light: [0.; 10],
    };
    for k in 0..10 {
        let mut l = 0.34;
        let p = match k {
            0 => {
                // Folded envelope. Density is concentrated along the four folds and rim.
                let mut u = x;
                let mut v = y;
                if e < 0.24 {
                    v = 0.18 - x.abs() * 1.16 + z * 0.026;
                    l = 1.45;
                } else if e < 0.34 {
                    v = 0.04 + x.abs() * 0.96 + z * 0.018;
                    l = 0.9;
                } else if e < 0.48 {
                    if c > 0.6 {
                        u = x.signum() * (1. - d * 0.014)
                    } else {
                        v = y.signum() * (1. - d * 0.019)
                    }
                    l = 1.;
                }
                let fold = 0.18 - u.abs() * 1.16;
                let h = if v < fold {
                    (1. + v) * 93.
                } else {
                    (1. - u.abs()) * 35.
                };
                pt(u * 396., v * 241., h + z * 15.)
            }
            3 => {
                // Three extruded strokes forming the closing tag.
                let s = if e < 0.36 {
                    -1.
                } else if e < 0.72 {
                    1.
                } else {
                    0.
                };
                let thick = if d < 0.38 { x.signum() } else { x };
                l = if d < 0.38 { 0.79 } else { 0.44 };
                if s == 0. {
                    pt(-y * 98. + thick * 34., y * 242., z * 55.)
                } else {
                    pt(s * (374. - y.abs() * 192.) + thick * 44., y * 187., z * 55.)
                }
            }
            6 => {
                // A braided signal path with two intertwined filaments.
                let angle = TAU * (a * 1.65 + if b < 0.5 { 0. } else { 0.5 });
                let r = 190. * (a * 3.14159).sin() + z * 32.;
                l = 0.43 + 0.45 * d;
                pt(
                    611. * x + 14. * y,
                    angle.cos() * r + (d - 0.5) * 24.,
                    angle.sin() * r,
                )
            }
            9 => {
                // Trace the exact 64 x 64 icon predicate used by the desktop executable.
                let mut q = j + 7;
                loop {
                    let u = rnd(q) * 46. + 9.;
                    let v = rnd(q + 1) * 34. + 15.;
                    q = q.wrapping_add(841027);
                    let (ux, vy) = (u as i32, v as i32);
                    let seam = (vy - 35 + (ux - 32).abs() * 3 / 4).abs() < 3;
                    if !(13..51).contains(&ux) || !(19..45).contains(&vy) || seam {
                        l = 0.54;
                        break pt((u - 32.) * 11., (v - 32.) * 11., z * 33.);
                    }
                }
            }
            _ => {
                // Diffuse wings framing the live software and typography.
                let wave = (x * 3.2 + k as f32).sin();
                l = 0.11 + 0.32 * d * d;
                pt(
                    x * 1470.,
                    y.signum() * (455. + 260. * b.fract() + z * 80.) + wave * 89.,
                    c * 820. - 450.,
                )
            }
        };
        star.shapes[k] = p;
        star.light[k] = l;
    }
    star
}
struct Texture {
    w: usize,
    h: usize,
    data: Vec<u8>,
}
type Library = HashMap<String, Texture>;
fn load() -> Library {
    let mut lib = Library::new();
    for entry in fs::read_dir("target/motion").unwrap().flatten() {
        let path = entry.path();
        if path.extension().is_some() || !path.is_file() {
            continue;
        }
        let bytes = fs::read(&path).unwrap();
        let n = bytes.iter().position(|c| *c == 10).unwrap();
        let mut wh = std::str::from_utf8(&bytes[..n])
            .unwrap()
            .split_whitespace()
            .map(|v| v.parse::<usize>().unwrap());
        let (w, h) = (wh.next().unwrap(), wh.next().unwrap());
        assert_eq!(bytes.len(), w * h * 4 + n + 1);
        lib.insert(
            path.file_name().unwrap().to_str().unwrap().into(),
            Texture {
                w,
                h,
                data: bytes[n + 1..].to_vec(),
            },
        );
    }
    lib
}
struct Frame<'a> {
    buf: Vec<[u8; 4]>,
    lib: &'a Library,
}
impl Frame<'_> {
    #[inline(always)]
    fn dot(&mut self, x: i32, y: i32, size: f32, bright: f32, blue: f32) {
        if x < 0 || x >= W as i32 || y < 0 || y >= H as i32 {
            return;
        }
        let dst = &mut self.buf[y as usize * W + x as usize];
        let val = size * bright;
        dst[0] = dst[0].saturating_add((val * (1. - blue * 0.84)) as u8);
        dst[1] = dst[1].saturating_add((val * (0.98 - blue * 0.58)) as u8);
        dst[2] = dst[2].saturating_add((val * (0.96 + blue * 0.6)) as u8);
    }
    fn glow(&mut self, x: f32, y: f32, r: f32, v: f32, b: f32) {
        let n = r.ceil() as i32;
        for dy in -n..=n {
            for dx in -n..=n {
                let xx = x.floor() as i32 + dx;
                let yy = y.floor() as i32 + dy;
                let f = 1. - ((xx as f32 - x).powi(2) + (yy as f32 - y).powi(2)) / (r * r);
                if f > 0. {
                    self.dot(xx, yy, f * f, v, b)
                }
            }
        }
    }
    fn card(
        &mut self,
        name: &str,
        cx: f32,
        cy: f32,
        width: f32,
        turn: f32,
        alpha: f32,
        crop: (f32, f32),
        wipe: f32,
    ) {
        if alpha <= 0. {
            return;
        }
        let tex = &self.lib[name];
        let w = tex.w as f32;
        let h = tex.h as f32;
        let hh = if crop.1 > 0. { crop.1 } else { h };
        let ratio = w / width;
        for px in ((cx - width * 0.55).max(0.) as usize)..(((cx + width * 0.55) as usize).min(W)) {
            let dx = px as f32 - cx;
            let inv = ratio / (turn.cos() - dx * turn.sin() / 1850.);
            let u = dx * inv + w * 0.5;
            if u < 0. || u >= w - 1. {
                continue;
            }
            let reveal = smooth((wipe * 1.18 - u / w) / 0.18) * alpha;
            if reveal < 0.001 {
                continue;
            }
            let half = hh * 0.5 / inv;
            let xx = u as usize;
            let tx = u.fract();
            for py in ((cy - half).max(0.) as usize)..(((cy + half) as usize).min(H)) {
                let v = (py as f32 - cy) * inv + hh * 0.5 + crop.0;
                if v < 0. || v >= h - 1. {
                    continue;
                }
                let ty = v.fract();
                let index = ((v as usize) * tex.w + xx) * 4;
                let s = &tex.data[index..index + tex.w * 4 + 8];
                let sample = |m: usize| {
                    mix(
                        mix(s[m] as f32, s[m + 4] as f32, tx),
                        mix(s[m + tex.w * 4] as f32, s[m + tex.w * 4 + 4] as f32, tx),
                        ty,
                    )
                };
                let a = 1. - sample(3) * reveal / 255.;
                let dest = &mut self.buf[py * W + px];
                for m in 0..3 {
                    dest[m] = (dest[m] as f32 * a + sample(m) * reveal) as u8;
                }
            }
        }
    }
    fn text(&mut self, name: &str, x: f32, y: f32, size: f32, alpha: f32, wipe: f32) {
        let w = self.lib[name].w as f32 * 0.5 * size;
        self.card(
            name,
            x,
            y + 32. * (1. - alpha),
            w,
            0.,
            alpha,
            (0., 0.),
            wipe,
        );
    }
    fn render(&mut self, t: f32, stars: &[Star], sky: &[[u8; 4]]) {
        let k = ((t / BEAT) as usize).min(9);
        let u = t / BEAT - k as f32;
        let beat = t / BEAT;
        let phase = u - 0.5;
        let inout = |shift: f32| {
            smooth((u - 0.08 - shift) / 0.16)
                * if k == 9 {
                    1.
                } else {
                    smooth((0.945 - u) / 0.13)
                }
        };
        let vis = inout(0.);
        let idx = (t * 48.) as u32;
        self.buf.copy_from_slice(sky);
        for (i, chunk) in self.buf.chunks_exact_mut(8).enumerate() {
            let n = hash(i as u32 + idx * 99189);
            for (q, pixel) in chunk.iter_mut().enumerate() {
                let d = ((n >> (4 * q)) & 3) as u8;
                for ch in &mut pixel[..3] {
                    *ch = *ch + d;
                }
            }
        }
        for s in &stars[..1800] {
            let par = 0.1 + s.d * s.d;
            let x = (s.a * 2300. + t * 8. * par + 90. * par * beat.sin()) % 2300. - 190.;
            let y = (s.b * 1400. + t * 5. * par) % 1400. - 150.;
            let r = if s.e > 0.981 {
                6. + s.a * 16.
            } else {
                0.8 + 1.5 * s.d
            };
            self.glow(
                x,
                y,
                r,
                if r > 4. { 7. } else { (12. + 54. * s.c) * par },
                s.b,
            );
        }
        let current = (beat - 0.5).floor() as i32;
        let start = current.max(0) as usize;
        let end = ((current + 1) as usize).min(9);
        let m = if current >= 9 {
            0.
        } else {
            (beat - 0.5).fract()
        };
        let trans = if current < 0 {
            1.
        } else {
            smooth((m - 0.268) / 0.464)
        };
        let pulse = (trans * std::f32::consts::PI).sin().max(0.);
        let intro = 1. - smooth(t / 1.29);
        let settle = 1. - smooth(beat - 9.05);
        let yaw = settle * 0.27 * (beat * 2.75).cos() + pulse * 0.31 + intro * 0.58;
        let (sy, cy) = yaw.sin_cos();
        let (sx, cx) = (settle * 0.13 * (beat * 4.).sin() + 0.36 * intro).sin_cos();
        let camera = 1740. + settle * 125. * (beat * 3.7).cos() - pulse * 408. - intro * 1210.;
        for s in stars {
            let (a, b, c, d, e) = (s.a, s.b, s.c, s.d, s.e);
            let f = if current < 0 {
                1.
            } else {
                smooth((m - 0.279 - 0.135 * (a - 0.5) - 0.10 * (d - 0.5)) / 0.441)
            };
            let amp = 4. * f * (1. - f);
            let p = blend(s.shapes[start], s.shapes[end], f);
            let spin = TAU * (a * 1.22 + c * 0.17 + (trans + current as f32) * 0.82) + t * 0.63;
            let (sn, cs) = spin.sin_cos();
            let r = 75. + 175. * b + 43. * (d * 42. + t).sin();
            let direction = if start % 2 == 0 { 1. } else { -1. };
            let path = pt(
                direction * (a * 2. - 1.) * 1430. + direction * (trans - 0.5) * 1840.,
                sn * r + 245. * (a * 4. + trans * 3.2 + start as f32 * 1.7).sin(),
                cs * r + d * d * d * 780.,
            );
            let mut h = blend(p, path, amp);
            let signal = smooth(1. - (beat - 6.5).abs() * 2.);
            let wave = 3.5 + signal * 30.;
            h.y += wave * sn + intro * 98.;
            h.z += cs * wave;
            h.x += 3. * sn + intro * 260.;
            let x = cy * h.x + sy * h.z;
            let z = cy * h.z - sy * h.x;
            let y = h.y * cx - z * sx;
            let depth = camera - z * cx - h.y * sx;
            if depth < 120. {
                continue;
            }
            let proj = 1720. / depth;
            let vx = 960. + x * proj + 24. * (t * 1.1).sin() * (1. - smooth(beat - 8.75));
            let vy = 416. + y * proj + amp * 112. + -34. * smooth(beat - 8.75);
            if !(-40. ..1960.).contains(&vx) || !(-40. ..1120.).contains(&vy) {
                continue;
            }
            let tint = |n| {
                if (n == 0 && e < 0.24) || (n == 3 && e > 0.72) || (n == 6 && b < 0.5) || d < 0.21 {
                    1.
                } else {
                    0.03
                }
            };
            let blue = mix(tint(start), tint(end), f);
            let base = mix(s.light[start], s.light[end], f);
            let bright = (base
                * (1.
                    - 0.96
                        * signal
                        * smooth((660. - (vx - 960.).abs()) / 145.)
                        * smooth((207. - (vy - 410.).abs()) / 105.))
                + amp * 0.84)
                * (0.52 + 0.54 * c + 0.16 * sn)
                * 204.;
            let blur = ((proj - 1.24).max(0.) * 2.7).min(14.);
            let radius = 1.07 + 0.69 * b + blur;
            let lum = bright / (1. + blur * blur * 0.61);
            self.glow(vx, vy, radius, lum, blue);
            if amp > 0.25 {
                for l in 1..4 {
                    let q = l as f32 * amp * proj;
                    self.glow(
                        vx - direction * q * 2.4,
                        vy - q * cs * 1.4,
                        radius,
                        lum * 0.17,
                        blue,
                    );
                }
            }
            if d > 0.967 {
                self.glow(vx, vy, radius * 3.4, lum * 0.095, blue);
            }
        }
        self.content(k, u, phase, vis, inout);
    }
    fn content(&mut self, k: usize, u: f32, phase: f32, vis: f32, inout: impl Fn(f32) -> f32) {
        let ease = smooth((u - 0.08) / 0.22);
        let wipe = smooth((u - 0.04) / 0.18);
        let size = 1. + phase * 0.066 * (if k == 9 { 1. - smooth(u * 2.) } else { 1. });
        let turn = 0.12 * phase + 0.33 * (1. - ease);
        let offset = 85. * (1. - ease);
        match k {
            1 | 5 => {
                self.card(
                    if k == 1 { "app0" } else { "app2" },
                    960. + offset,
                    453.,
                    1380. * size,
                    turn,
                    vis,
                    (0., 0.),
                    wipe,
                );
                if k == 5 {
                    self.text("fix", 960., 1000., 1., inout(0.19), 1.);
                }
            }
            2 | 8 => {
                for side in 0..2 {
                    let x = if side == 0 { 521. } else { 1399. };
                    let n = if k == 2 {
                        ["gmail_web0", "outlook_fallback0"]
                    } else {
                        ["outlook_fallback0", "outlook_fallback1"]
                    };
                    let v = inout(side as f32 * 0.046);
                    self.card(
                        n[side],
                        x + offset,
                        433.,
                        832. * size,
                        turn * (1. - 2. * side as f32),
                        v,
                        (77. + phase * 8., 291.),
                        wipe,
                    );
                    self.text(
                        &format!("label{}", side + if k == 2 { 0 } else { 2 }),
                        x,
                        175.,
                        1.,
                        v,
                        1.,
                    );
                }
                if k == 2 {
                    self.text("reason", 960., 883., 1., inout(0.19), 1.);
                }
            }
            4 => {
                self.text("filename", 960., 182., 1., vis, 1.);
                self.text("ink", 960., 337., size, vis, 1.);
                let replace = smooth((u - 0.42) / 0.08);
                self.text("old", 960., 454., size, vis * (1. - replace), 1.);
                self.text("css", 960., 559., size, vis * (1. - replace), 1.);
                self.text(
                    "new",
                    960.,
                    467.,
                    size,
                    vis * replace,
                    sat((u - 0.48) * 4.4),
                );
            }
            6 => {
                self.text("prompt", 960., 904., 0.94, vis, 1.);
                self.text("ask", 960., 365., size, vis, wipe);
                self.text("ask2", 960., 453., size, vis, smooth((u - 0.25) / 0.26));
            }
            7 => {
                self.text("tools", 960., 187., 1., vis, 1.);
                let change = smooth((u - 0.47) / 0.095);
                for i in 0..2 {
                    let y = 359. + i as f32 * 156.;
                    self.text(&format!("tool{}", i + 1), 610., y, size, vis, 1.);
                    self.text(
                        &format!("res{}", i + 1),
                        1269.,
                        y - 32. * change,
                        size,
                        vis * (1. - change),
                        wipe,
                    );
                    self.text(
                        &format!("res{}", i + 3),
                        1269.,
                        y + 35. * (1. - change),
                        size,
                        vis * change,
                        1.,
                    );
                }
            }
            _ => {}
        }
        let y = match k {
            2 | 8 => 764.,
            1 | 5 => 915.,
            9 => 715.,
            6 => 804.,
            _ => 816.,
        };
        let title = inout(if k == 0 { 0.11 } else { 0.05 });
        self.text(
            &format!("t{k}"),
            960.,
            y,
            size * (0.94 + 0.06 * ease),
            title,
            1.,
        );
        if k == 9 {
            self.text("sub", 960., 849., 1., inout(0.13), 1.);
        }
    }
}
fn main() {
    let arg = std::env::args().nth(1);
    if arg.as_deref() == Some("audio") {
        score::write();
        return;
    }
    let lib = load();
    let stars: Vec<_> = (0..N).map(make).collect();
    let sky: Vec<_> = (0..W * H)
        .map(|i| {
            let x = (i % W) as f32 / 960. - 1.;
            let y = (i / W) as f32 / 540. - 0.77;
            let halo = (-3.4 * (x * x + y * y)).exp();
            [
                5 + (4. * halo) as u8,
                5 + (6. * halo) as u8,
                7 + (14. * halo) as u8,
                255,
            ]
        })
        .collect();
    let mut frame = Frame {
        buf: sky.clone(),
        lib: &lib,
    };
    let mut out = stdout().lock();
    let times = if let Some(t) = arg {
        vec![t.parse().unwrap()]
    } else {
        (0..43 * 48).map(|i| i as f32 / 48.).collect()
    };
    for (i, t) in times.into_iter().enumerate() {
        if i % 240 == 0 && i != 0 {
            eprintln!("{}s rendered", i / 48);
        }
        frame.render(t, &stars, &sky);
        out.write_all(frame.buf.as_flattened()).unwrap();
    }
}
mod score;
