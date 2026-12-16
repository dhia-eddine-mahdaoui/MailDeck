//! Original stereo score and sound design, synthesized without samples.
use super::{rnd, smooth, BEAT, TAU};
use std::{
    fs::File,
    io::{BufWriter, Write},
};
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
pub fn write() {
    let mut out = vec![[0f32; 2]; 43 * SR];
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
    for (k, chord) in chords.iter().enumerate() {
        let at = k as f32 * BEAT;
        for (j, m) in chord.iter().enumerate() {
            for side in [-1., 1.] {
                let w = TAU * hz(*m as f32 + 0.046 * side);
                let g = if j == 0 { 0.067 } else { 0.031 };
                let drift = 0.4 + j as f32 * 0.24;
                voice(&mut out, at, 6.1, side * 0.63, |t, _| {
                    let ph = t * w + 0.37 * (t * drift).sin();
                    let env = smooth(t / 1.38) * smooth((6.1 - t) / 2.8);
                    env * g * (ph.sin() + 0.19 * (2. * ph).sin() + 0.035 * (ph * 3.).sin())
                });
            }
        }
        bell(&mut out, at + 0.97, motif[k] as f32, 0.053, 0.36);
        if k != 9 {
            bell(&mut out, at + 2.045, chord[2] as f32 + 12., 0.031, -0.48);
            bell(&mut out, at + 2.5825, chord[4] as f32 + 12., 0.02, 0.61);
        }
        // Soft sub impulse and an airy stereo sweep at each camera flight.
        voice(&mut out, at + 0.30, 1.62, 0., |t, _| {
            0.098
                * smooth(t / 0.043)
                * (-3.2 * t).exp()
                * (TAU * (48. * t + 3.6 * (1. - (-16. * t).exp()))).sin()
        });
        if k > 0 {
            for ch in 0..2 {
                let pan = if (k + ch) % 2 == 0 { -0.82 } else { 0.82 };
                let mut slow = 0.;
                let mut fast = 0.;
                voice(&mut out, at - 1.03 + ch as f32 * 0.155, 2.3, pan, |t, i| {
                    let x = t - 1.;
                    let air = (-5.6 * x * x).exp();
                    let n = rnd(i + (ch + k * 17) as u32 * 59091) * 2. - 1.;
                    fast += (n - fast) * (0.036 + air * 0.26);
                    slow += (n - slow) * 0.019;
                    0.123 * air * (fast - slow)
                        + 0.014 * air * (TAU * (212. * t - 38. * t * t)).sin()
                });
            }
        }
    }
    for i in 0..50 {
        click(
            &mut out,
            16.65 + 0.052 * i as f32 + 0.012 * rnd(i),
            0.026 + 0.028 * rnd(i + 50),
            i + 31,
        );
    }
    for t in [
        4.34, 6.23, 9.12, 12.05, 13.72, 19.5, 21.3, 24.8, 28.6, 31.5, 35.5, 37.75,
    ] {
        click(&mut out, t, 0.14, (t * 100.) as u32);
    }
    for t in [9.12, 21.3, 28.6, 32.6, 35.5, 38.25] {
        bell(&mut out, t, 86., 0.023, -0.3);
    }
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
    let mut w = BufWriter::new(File::create("target/action/sound.raw").unwrap());
    for (i, lr) in out.into_iter().enumerate() {
        let t = i as f32 / SR as f32;
        let env = smooth((43. - t) / 1.3) * smooth(t / 0.095);
        for a in lr {
            w.write_all(&(a * env).to_le_bytes()).unwrap();
        }
    }
}
