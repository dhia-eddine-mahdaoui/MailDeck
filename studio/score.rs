//! One uninterrupted stereo score for the final edit.
use std::{
    f32::consts::TAU,
    io::{BufWriter, Write},
};
fn sat(t: f32) -> f32 {
    t.clamp(0., 1.)
}
fn smooth(x: f32) -> f32 {
    let t = sat(x);
    t * t * (3. - 2. * t)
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
const SR: usize = 48000;
type Track = Vec<[f32; 2]>;
fn hz(note: f32) -> f32 {
    440. * 2f32.powf((note - 69.) / 12.)
}
fn voice(buf: &mut Track, start: f32, len: f32, pan: f32, mut synth: impl FnMut(f32, u32) -> f32) {
    let n = (SR as f32 * start) as usize;
    for (i, lr) in buf
        .iter_mut()
        .skip(n)
        .take((SR as f32 * len) as usize)
        .enumerate()
    {
        let t = i as f32 / SR as f32;
        let v = synth(t, i as u32) * smooth((len - t) / 0.045);
        lr[0] += v * (1. - pan).sqrt();
        lr[1] += v * (1. + pan).sqrt();
    }
}
fn bell(out: &mut Track, t: f32, m: f32, g: f32, pan: f32) {
    let w = TAU * hz(m);
    voice(out, t, 3.5, pan, |u, _| {
        let ph = w * u;
        g * smooth(u / 0.014)
            * (-1.9 * u).exp()
            * ((ph + 0.37 * (ph * 2.002).sin() * (-7. * u).exp()).sin()
                + 0.22 * (ph * 2.003).sin()
                + 0.1 * (ph * 4.01).sin() * (-12. * u).exp())
    });
}
fn click(out: &mut Track, t: f32, g: f32, id: u32) {
    let w = TAU * (1040. + rnd(id) * 980.);
    voice(out, t, 0.09, 0.78 * (rnd(id + 300) - 0.5), |u, i| {
        let grit = rnd(i + 10021 * id) * 2. - 1.;
        g * smooth(u / 0.00065)
            * (-114. * u).exp()
            * (grit * 0.7 + (u * w).sin() + 0.45 * (u * w * 0.42).sin())
    });
}
// Short, damped key impacts. Leave gaps between clusters of letters.
fn key(out: &mut Track, t: f32, id: u32) {
    let pitch = TAU * (327. + rnd(id) * 65.);
    let mut low = 0.;
    voice(out, t, 0.041, (rnd(id + 85) - 0.5) * 0.49, |u, n| {
        let noise = 2. * rnd(id * 11239 + n) - 1.;
        low += (noise - low) * 0.42;
        let tap =
            0.31 * (pitch * u).sin() + 0.17 * (pitch * 2.6 * u).sin() + 0.85 * low + 0.23 * noise;
        0.074 * smooth(u / 0.0004) * (-187. * u).exp() * tap
    });
}
fn main() {
    let args: Vec<usize> = std::env::args()
        .skip(1)
        .map(|a| a.parse().unwrap())
        .collect();
    let time = |i: usize| args[i] as f32 / 48.;
    let seconds = time(0);
    let mut out = vec![[0f32; 2]; args[0] * 1000];
    let (enter, click_offset, exit) = (time(1), time(2), time(3));
    let (terminal, type_offset, summary) = (time(4), time(5), time(6));
    let (retest, check_offset, logo) = (time(7), time(8), time(9));
    let starts = [
        0.,
        4.3,
        8.6,
        12.9,
        enter,
        enter + 4.3,
        enter + 8.6,
        exit,
        exit + 4.3,
        exit + 8.6,
        terminal,
        terminal + 4.3,
        terminal + 8.6,
        terminal + 12.9,
        terminal + 17.2,
        summary,
        retest,
        retest + 4.3,
        logo,
        logo + 4.3,
        seconds,
    ];
    let progression = [0, 1, 2, 3, 4, 5, 6, 4, 5, 6, 1, 2, 3, 4, 5, 7, 2, 3, 8, 9];
    // Dmaj9, Bm11, open fifths and a suspended resolution.
    let chords = [
        [38, 57, 61, 64, 66],
        [35, 54, 57, 62, 64],
        [31, 50, 57, 59, 66],
        [33, 52, 57, 59, 62],
        [35, 54, 57, 61, 62],
        [31, 50, 57, 59, 66],
        [38, 52, 57, 61, 66],
        [33, 52, 55, 59, 62],
        [31, 54, 57, 59, 62],
        [38, 50, 57, 61, 66],
    ];
    let motif = [76, 74, 69, 73, 71, 78, 76, 71, 74, 81];
    for (bar, &k) in progression.iter().enumerate() {
        let chord = &chords[k];
        let at = starts[bar];
        let span = starts[bar + 1] - at;
        let screen = matches!(bar,4..=6|10..=14|16..=17);
        let gain = if screen { 0.72 } else { 1.0 };
        for (j, m) in chord.iter().enumerate() {
            for side in [-1., 1.] {
                let w = TAU * hz(*m as f32 + 0.046 * side);
                let g = gain * if j == 0 { 0.067 } else { 0.031 };
                let drift = 0.4 + j as f32 * 0.24;
                voice(&mut out, at, span + 1.8, side * 0.63, |t, _| {
                    let ph = t * w + 0.37 * (t * drift).sin();
                    let env = smooth(t / 1.8) * smooth((span + 1.8 - t) / 1.8);
                    env * g * (ph.sin() + 0.19 * (2. * ph).sin() + 0.035 * (ph * 3.).sin())
                });
            }
        }
        bell(&mut out, at + 0.97, motif[k] as f32, 0.046 * gain, 0.36);
        if !screen && k != 9 {
            bell(&mut out, at + 2.045, chord[2] as f32 + 12., 0.031, -0.48);
            bell(&mut out, at + 2.5825, chord[4] as f32 + 12., 0.02, 0.61);
        }
        // Soft sub impulse and an airy stereo sweep at each camera flight.
        voice(&mut out, at + 0.30, 1.62, 0., |t, _| {
            0.071
                * gain
                * smooth(t / 0.043)
                * (-3.2 * t).exp()
                * (TAU * (48. * t + 3.6 * (1. - (-16. * t).exp()))).sin()
        });
        if bar > 0 && !matches!(bar, 5 | 6 | 11..=14 | 17) {
            for ch in 0..2 {
                let dir = if matches!(bar, 4 | 7 | 16 | 18) {
                    -1.
                } else {
                    1.
                };
                let pan = if ch == 0 { -0.72 * dir } else { 0.72 * dir };
                let peak = at
                    + match bar {
                        4 | 10 | 16 => -0.3125,
                        7 | 15 | 18 => 0.3125,
                        _ => 0.,
                    };
                let mut slow = 0.;
                let mut fast = 0.;
                voice(
                    &mut out,
                    peak - 1.105 + ch as f32 * 0.21,
                    2.3,
                    pan,
                    |t, i| {
                        let x = t - 1.;
                        let air = (-10. * x * x).exp();
                        let n = rnd(i + (ch + k * 17) as u32 * 59091) * 2. - 1.;
                        fast += (n - fast) * (0.036 + air * 0.26);
                        slow += (n - slow) * 0.019;
                        0.093 * air * (fast - slow)
                            + 0.014 * air * (TAU * (212. * t - 38. * t * t)).sin()
                    },
                );
            }
        }
    }
    // Music reflections are printed before Foley so clicks have no delayed repeats.
    // Four asymmetric reflection taps with gentle cross-channel feedback.
    for (tap, g) in [
        (0.123, 0.089),
        (0.267, 0.13),
        (0.404, 0.111),
        (0.5375, 0.15),
    ] {
        let delay = (tap * SR as f32) as usize;
        for i in delay..out.len() {
            let prev = out[i - delay];
            out[i][0] += prev[1] * g;
            out[i][1] += prev[0] * g;
        }
    }
    let frame = |offset: f32, t: f32| offset + (48. * t).ceil() / 48.;
    for (i, t) in [4.34, 6.23, 9.12, 12.05, 13.72].iter().enumerate() {
        click(&mut out, frame(click_offset, *t), 0.15, i as u32 + 1);
    }
    click(&mut out, frame(click_offset, 12.95), 0.061, 61);
    for i in 0..15 {
        key(&mut out, exit + 2.09 + 0.057 * i as f32, i + 31);
    }
    let prompt =
        "Use MailDeck to find why the showtime disappears.Fix a copy, then retest both profiles.";
    for (i, c) in prompt.chars().enumerate() {
        if c != ' ' && (i % 3 == 0 || i % 7 == 1) {
            key(
                &mut out,
                frame(type_offset, 16.23 + 0.031 * (i + 1) as f32),
                i as u32 + 100,
            );
        }
    }
    for (i, t) in [
        19.33, 19.92, 20.94, 22.04, 23.39, 25.45, 25.88, 26.57, 27.26, 28.33, 30.34, 31.52, 32.58,
    ]
    .iter()
    .enumerate()
    {
        click(
            &mut out,
            frame(type_offset, *t),
            if i == 0 { 0.12 } else { 0.075 },
            i as u32 + 210,
        );
    }
    for (t, m) in [
        (type_offset + 28.33, 76.),
        (type_offset + 32.93, 78.),
        (check_offset + 37.8, 81.),
        (logo + 5.28, 86.),
    ] {
        bell(&mut out, t, m, 0.041, -0.25);
    }
    let mut w = BufWriter::new(std::io::stdout().lock());
    for (i, lr) in out.into_iter().enumerate() {
        let t = i as f32 / SR as f32;
        let env = smooth((seconds - t) / 1.45) * smooth(t / 0.095);
        for a in lr {
            w.write_all(&(a * env * 1.32).tanh().to_le_bytes()).unwrap();
        }
    }
}
