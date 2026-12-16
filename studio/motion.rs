//! MailDeck screen walkthrough and camera track.
use std::{
    f32::consts::TAU,
    io::{stdout, Write},
};
const W: usize = 1920;
const H: usize = 1080;
const BEAT: f32 = 4.3;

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
const CW: usize = 1440;
const CH: usize = 810;
type Pixel = [u8; 4];
type Key = (f32, f32, f32, f32);
fn interpolate(keys: &[Key], t: f32) -> (f32, f32, f32) {
    let mut prev = keys[0];
    for &next in &keys[1..] {
        if t <= next.0 {
            let s = smooth((t - prev.0) / (next.0 - prev.0));
            return (
                mix(prev.1, next.1, s),
                mix(prev.2, next.2, s),
                mix(prev.3, next.3, s),
            );
        }
        prev = next;
    }
    (prev.1, prev.2, prev.3)
}
const CAMERA: &[Key] = &[
    (0., 720., 405., 1.),
    (1.35, 720., 405., 1.),
    (2.55, 871., 456., 1.26),
    (3.25, 871., 456., 1.26),
    (4.15, 500., 140., 2.35),
    (4.7, 500., 140., 2.35),
    (5.65, 286., 699., 2.22),
    (6.55, 286., 699., 2.22),
    (7.68, 1247., 325., 1.78),
    (8.77, 1247., 387., 1.96),
    (9.16, 1247., 387., 1.96),
    (9.95, 334., 255., 2.04),
    (11.25, 358., 255., 2.2),
    (12.1, 313., 169., 2.15),
    (13.55, 313., 169., 2.15),
    (14.15, 292., 273., 2.58),
    (16., 292., 273., 2.58),
    (35.5, 720., 405., 1.),
    (36.65, 720., 405., 1.),
    (37.8, 513., 52., 2.48),
    (38.6, 513., 52., 2.48),
    (39.6, 720., 455., 1.2),
    (41.25, 720., 455., 1.2),
    (42.43, 720., 405., 1.),
    (43., 720., 405., 1.),
];
const MOUSE: &[Key] = &[
    (0., 324., 468., 0.),
    (0.55, 324., 468., 0.),
    (1.77, 1041., 467., 0.),
    (2.74, 1041., 467., 0.),
    (4., 508., 47., 0.),
    (4.48, 508., 47., 0.),
    (5.78, 248., 755., 0.),
    (6.55, 248., 755., 0.),
    (7.72, 1223., 173., 0.),
    (8.1, 1223., 173., 0.),
    (8.77, 1236., 446., 0.),
    (9.25, 1236., 446., 0.),
    (10.11, 442., 261., 0.),
    (11.22, 442., 261., 0.),
    (11.95, 234., 92., 0.),
    (12.75, 234., 92., 0.),
    (13.38, 365., 92., 0.),
    (13.86, 365., 92., 0.),
    (14.51, 245., 281., 0.),
    (16., 245., 281., 0.),
    (35.4, 380., 421., 0.),
    (36.04, 380., 421., 0.),
    (37.65, 517., 51., 0.),
    (38.5, 517., 51., 0.),
    (39.72, 1032., 470., 0.),
    (41., 1032., 470., 0.),
    (42.4, 1297., 705., 0.),
];
fn render(buf: &mut [Pixel], images: &[Vec<u8>], t: f32) {
    buf.fill([19, 21, 26, 255]);
    if (16.0..35.5).contains(&t) {
        return;
    }
    let frame = [4., 4.34, 5.78, 6.23, 8.77, 9.12, 12.05, 12.95, 13.72, 35.5]
        .iter()
        .filter(|&&at| t >= at)
        .count();
    let src = &images[frame];
    let (cx, cy, z) = interpolate(CAMERA, t);
    let scale = z * 1.20;
    let left = (cx - 800. / scale).clamp(0., CW as f32 - 1600. / scale);
    let top = (cy - 450. / scale).clamp(0., CH as f32 - 900. / scale);
    let xy = |v: f32, n: usize| {
        let f = v.min(n as f32 - 1.001);
        (f as usize, (f.fract() * 256.) as u32)
    };
    let xs: Vec<_> = (0..1600).map(|x| xy(left + x as f32 / scale, CW)).collect();
    for (py, row) in buf.chunks_exact_mut(W).skip(34).take(900).enumerate() {
        let (y, b) = xy(top + py as f32 / scale, CH);
        for (dst, &(x, a)) in row[160..1760].iter_mut().zip(&xs) {
            let p = (x + y * CW) * 4;
            let s = &src[p..p + CW * 4 + 8];
            for i in 0..3 {
                let q = |j: usize| s[j] as u32 * (256 - a) + s[j + 4] as u32 * a;
                dst[i] = ((q(i) * (256 - b) + q(i + CW * 4) * b) >> 16) as u8;
            }
        }
    }
    let (x, y, _) = interpolate(MOUSE, t);
    let px = (160. + (x - left) * scale) as i32;
    let py = (34. + (y - top) * scale) as i32;
    // Screen-space cursor and press indicator track the recorded input positions.
    let delay = [4.34, 6.23, 9.12, 12.05, 13.72]
        .iter()
        .map(|v| t - v)
        .filter(|s| *s >= 0.)
        .fold(2f32, f32::min);
    for j in -54..55 {
        for i in -54..55 {
            let a = px + i;
            let b = py + j;
            if !(160..1760).contains(&a) || !(34..934).contains(&b) {
                continue;
            }
            let dst = &mut buf[b as usize * W + a as usize];
            let r = ((i * i + j * j) as f32).sqrt();
            if delay < 0.42 && (r - 12. - delay * 90.).abs() < 2. {
                *dst = [255, 140, 70, 255];
            }
            let arrow = |u: i32, v: i32| {
                u >= 0
                    && v >= 0
                    && u * 5 <= v * 4
                    && v <= 35
                    && (v < 25 || u * 10 < 340 - v * 10 || (u >= v / 2 - 5 && u <= v / 2 + 2))
            };
            if arrow(i, j) {
                *dst = [255; 4]
            } else if arrow(i + 2, j) || arrow(i - 2, j) || arrow(i, j - 2) || arrow(i, j + 2) {
                *dst = [21, 23, 30, 255];
            }
        }
    }
}
fn main() {
    let arg = std::env::args().nth(1);
    if arg.as_deref() == Some("audio") {
        score::write();
        return;
    }
    let ff = std::env::var("FFMPEG").unwrap_or("ffmpeg".into());
    let mut images = vec![];
    for i in 0..11 {
        let file = if i == 10 {
            "app3".to_string()
        } else {
            format!("f{i:02}")
        };
        let data = std::process::Command::new(&ff)
            .args([
                "-v",
                "error",
                "-i",
                &format!("studio/frames/{file}.png"),
                "-pix_fmt",
                "rgba",
                "-f",
                "rawvideo",
                "-",
            ])
            .output()
            .unwrap()
            .stdout;
        assert_eq!(data.len(), CW * CH * 4);
        images.push(data)
    }
    let mut out = stdout().lock();
    let mut buf = vec![[0; 4]; W * H];
    for n in 0..43 * 48 {
        let t = n as f32 / 48.;
        render(&mut buf, &images, t);
        out.write_all(buf.as_flattened()).unwrap();
    }
}
mod score;
