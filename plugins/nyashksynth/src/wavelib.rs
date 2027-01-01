//! Library of generated wavetables, grouped into categories. Nothing is stored: a preset keeps
//! only `NLB1|name` and the table is rebuilt from its recipe when it is needed.

use crate::wavetable::{spectrum_of, Spec, Table, BUILTIN_FRAMES, N};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};

/// Categories in menu order.
pub const CATS: [&str; 11] = ["Analog", "PWM", "Sync", "FM", "PD", "Digital", "Harmonic", "Spectral", "Vocal", "Metallic", "Organ"];

/// How one table is made. `t` (0..1) is the position across the frames.
#[derive(Clone, Copy)]
pub enum Gen {
    /// morph between two classic shapes (0 sine, 1 triangle, 2 saw, 3 square, 4 pulse 12%, 5 half sine)
    Morph(u8, u8),
    /// pulse whose width goes from a to b
    Pwm(f64, f64),
    /// n detuned-phase copies of a shape
    Stack(u8, u32),
    /// hard sync of a shape, ratio 1..max
    Sync(u8, f64),
    /// FM: carrier ratio, modulator ratio, maximum index
    Fm(f64, f64, f64),
    /// phase distortion: 0 bend, 1 resonant saw, 2 resonant triangle, 3 double, 4 quantise
    Pd(u8, f64),
    /// wave folding of a shape
    Fold(u8, f64),
    /// bit / step reduction of a shape
    Crush(u8, f64),
    /// bitwise / chip patterns
    Chip(u8),
    /// additive: harmonics k with weight rule
    Harm(u8),
    /// a window of harmonics that slides upwards: width, step
    Window(f64, usize),
    /// comb shaped spectrum
    Comb(f64),
    /// two formants moving from vowel a to vowel b
    Vowel(u8, u8, f64),
    /// sparse inharmonic-like partial set
    Metal(u32),
    /// drawbar registration pair
    Organ(u8, u8),
}

fn shape(s: u8, x: f64) -> f64 {
    let x = x.rem_euclid(1.0);
    match s {
        0 => (TAU * x).sin(),
        1 => 1.0 - 4.0 * (((x + 0.25).rem_euclid(1.0)) - 0.5).abs(),
        2 => 1.0 - 2.0 * x,
        3 => if x < 0.5 { 1.0 } else { -1.0 },
        4 => if x < 0.125 { 1.0 } else { -1.0 },
        _ => (PI * x).sin() * 2.0 - 1.0,
    }
}

const VOWELS: [[f64; 3]; 6] = [
    [800.0, 1150.0, 2900.0], // a
    [400.0, 1600.0, 2700.0], // e
    [350.0, 2100.0, 3000.0], // i
    [450.0, 800.0, 2830.0],  // o
    [325.0, 700.0, 2530.0],  // u
    [500.0, 1400.0, 2400.0], // er
];

const DRAWS: [[f64; 9]; 8] = [
    [8.0, 8.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [8.0, 0.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 8.0],
    [8.0, 6.0, 8.0, 6.0, 0.0, 4.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 8.0, 8.0, 4.0, 4.0, 2.0, 2.0, 2.0],
    [8.0, 8.0, 8.0, 8.0, 8.0, 8.0, 8.0, 8.0, 8.0],
    [8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 6.0, 8.0],
    [0.0, 8.0, 0.0, 8.0, 0.0, 8.0, 0.0, 4.0, 0.0],
    [6.0, 8.0, 3.0, 2.0, 5.0, 2.0, 1.0, 1.0, 4.0],
];

fn hash(a: u32, b: u32) -> f64 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    x as f64 / u32::MAX as f64
}

fn time_spec(f: impl Fn(f64) -> f64) -> Spec {
    let v: Vec<f32> = (0..N).map(|i| f((i as f64 + 0.5) / N as f64) as f32).collect();
    spectrum_of(&v)
}

fn harm_spec(f: impl Fn(usize) -> f64) -> Spec {
    let mut s = vec![(0.0, 0.0); N / 2];
    for (k, v) in s.iter_mut().enumerate().skip(1) {
        v.1 = f(k);
    }
    s
}

fn frame(g: Gen, t: f64) -> Spec {
    match g {
        Gen::Morph(a, b) => time_spec(|x| shape(a, x) * (1.0 - t) + shape(b, x) * t),
        Gen::Pwm(a, b) => {
            let w = a + (b - a) * t;
            time_spec(|x| if x < w { 1.0 } else { -1.0 })
        }
        Gen::Stack(s, n) => time_spec(|x| (0..n).map(|k| shape(s, x + t * hash(k, 7) * if k == 0 { 0.0 } else { 1.0 })).sum::<f64>() / n as f64),
        Gen::Sync(s, max) => {
            let r = 1.0 + (max - 1.0) * t;
            time_spec(|x| shape(s, x * r))
        }
        Gen::Fm(c, m, idx) => time_spec(|x| (TAU * c * x + idx * t * (TAU * m * x).sin()).sin()),
        Gen::Pd(kind, amt) => {
            let a = t * amt;
            time_spec(|x| match kind {
                0 => {
                    let mid = 0.5 - 0.48 * a;
                    let y = if x < mid { 0.5 * x / mid } else { 0.5 + 0.5 * (x - mid) / (1.0 - mid) };
                    -(TAU * y).cos()
                }
                1 => (TAU * x * (1.0 + a * 14.0)).cos() * (1.0 - x) * -1.0 + (1.0 - x) * 0.5,
                2 => (TAU * x * (1.0 + a * 10.0)).sin() * (1.0 - (2.0 * x - 1.0).abs()),
                3 => (TAU * (x * 2.0).fract().powf(1.0 + a * 3.0)).sin() * if x < 0.5 { 1.0 } else { 1.0 - a },
                _ => {
                    let q = 64.0 - 60.0 * a;
                    (TAU * (x * q).floor() / q).sin()
                }
            })
        }
        Gen::Fold(s, amt) => time_spec(|x| (shape(s, x) * (1.0 + amt * t) * PI * 0.5).sin()),
        Gen::Crush(s, steps) => {
            let q = (steps * (1.0 - t)).max(0.0) + 2.0;
            time_spec(|x| (shape(s, (x * q * 2.0).floor() / (q * 2.0)) * q).round() / q)
        }
        Gen::Chip(k) => {
            let step = 1 + (t * 63.0) as u32;
            time_spec(|x| {
                let i = (x * 64.0) as u32;
                let v = match k {
                    0 => (i ^ step) & 63,
                    1 => (i & step) * 2 & 63,
                    2 => (i | step) & 63,
                    3 => (i * step) & 63,
                    4 => (i + (i >> 2) * step) & 31,
                    5 => {
                        return if (i * (step | 1)) & 16 != 0 { 1.0 } else { -1.0 };
                    }
                    _ => (hash(i / 4, (t * 15.0) as u32) * 63.0) as u32,
                };
                v as f64 / 31.5 - 1.0
            })
        }
        Gen::Harm(kind) => {
            let n = 1.0 + t * 31.0;
            let fade = |k: usize| (n + 1.0 - k as f64).clamp(0.0, 1.0);
            harm_spec(|k| {
                let kf = k as f64;
                match kind {
                    0 => fade(k) / kf,
                    1 => if k % 2 == 1 { fade((k + 1) / 2) / kf } else { 0.0 },
                    2 => if k.is_power_of_two() { fade(1 + k.trailing_zeros() as usize * 4) / kf.sqrt() } else { 0.0 },
                    3 => if [1, 2, 3, 5, 8, 13, 21, 34, 55, 89].contains(&k) { fade(k) / kf.sqrt() } else { 0.0 },
                    4 => if [1, 2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31].contains(&k) { fade(k) / kf.sqrt() } else { 0.0 },
                    5 => if k % 3 == 1 { fade(k) / kf } else { 0.0 },
                    6 => if k == 1 || (k as f64 - n).abs() < 1.0 { (1.0 - (k as f64 - n).abs()).max(if k == 1 { 1.0 } else { 0.0 }) } else { 0.0 },
                    _ => fade(k) / (kf * kf) * if k % 2 == 0 { -1.0 } else { 1.0 } * 3.0,
                }
            })
        }
        Gen::Window(w, step) => {
            let c = 1.0 + t * 40.0;
            harm_spec(|k| {
                if k % step != 0 && k != 1 {
                    return 0.0;
                }
                let d = (k as f64 - c) / w;
                (-d * d).exp() + if k == 1 { 0.5 } else { 0.0 }
            })
        }
        Gen::Comb(spacing) => harm_spec(|k| {
            let s = 1.0 + spacing * t;
            (0.5 + 0.5 * (TAU * k as f64 / (s + 1.0)).cos()).powi(3) / (k as f64).powf(0.8)
        }),
        Gen::Vowel(a, b, shift) => harm_spec(|k| {
            let f = k as f64 * 110.0;
            let mut amp = 0.0;
            for j in 0..3 {
                let fc = (VOWELS[a as usize][j] * (1.0 - t) + VOWELS[b as usize][j] * t) * shift;
                let bw = 70.0 + 40.0 * j as f64;
                let d = (f - fc) / bw;
                amp += [1.0, 0.6, 0.3][j] / (1.0 + d * d);
            }
            amp / (k as f64).powf(0.35)
        }),
        Gen::Metal(seed) => {
            let mut s = vec![(0.0, 0.0); N / 2];
            let mut k = 1.0f64;
            for j in 0..14u32 {
                let i = k.round() as usize;
                if i < N / 2 {
                    let a = (1.0 - t * hash(seed, j + 40)) / (1.0 + j as f64 * 0.3) * (0.3 + t * (j as f64 / 10.0)).min(1.0);
                    let ph = hash(seed, j + 80) * TAU;
                    s[i] = (a * ph.cos(), a * ph.sin());
                }
                k += 1.0 + hash(seed, j) * (1.5 + j as f64 * 0.6);
            }
            s
        }
        Gen::Organ(a, b) => {
            let hs = [1usize, 3, 2, 4, 6, 8, 10, 12, 16];
            let mut s = vec![(0.0, 0.0); N / 2];
            for (j, h) in hs.iter().enumerate() {
                s[*h].1 = (DRAWS[a as usize][j] * (1.0 - t) + DRAWS[b as usize][j] * t) / 8.0;
            }
            s
        }
    }
}

/// (category index, name, recipe)
pub const LIB: &[(usize, &str, Gen)] = &[
    (0, "Sine to Saw", Gen::Morph(0, 2)), (0, "Sine to Square", Gen::Morph(0, 3)), (0, "Sine to Triangle", Gen::Morph(0, 1)),
    (0, "Triangle to Saw", Gen::Morph(1, 2)), (0, "Triangle to Square", Gen::Morph(1, 3)), (0, "Saw to Square", Gen::Morph(2, 3)),
    (0, "Saw to Pulse", Gen::Morph(2, 4)), (0, "Square to Pulse", Gen::Morph(3, 4)), (0, "Half Sine to Saw", Gen::Morph(5, 2)),
    (0, "Half Sine to Square", Gen::Morph(5, 3)), (0, "Double Saw", Gen::Stack(2, 2)), (0, "Triple Saw", Gen::Stack(2, 3)),
    (0, "Saw Swarm", Gen::Stack(2, 7)), (0, "Double Square", Gen::Stack(3, 2)), (0, "Triple Triangle", Gen::Stack(1, 3)),
    (1, "PWM Classic", Gen::Pwm(0.5, 0.03)), (1, "PWM Wide", Gen::Pwm(0.1, 0.9)), (1, "PWM Narrow", Gen::Pwm(0.15, 0.01)),
    (1, "PWM Quarter", Gen::Pwm(0.25, 0.5)), (1, "PWM Third", Gen::Pwm(0.333, 0.05)), (1, "PWM Fifth", Gen::Pwm(0.2, 0.4)),
    (1, "PWM Sweep Up", Gen::Pwm(0.02, 0.5)), (1, "PWM Nasal", Gen::Pwm(0.08, 0.2)),
    (2, "Sync Saw", Gen::Sync(2, 4.0)), (2, "Sync Saw Hard", Gen::Sync(2, 12.0)), (2, "Sync Square", Gen::Sync(3, 4.0)),
    (2, "Sync Square Hard", Gen::Sync(3, 10.0)), (2, "Sync Sine", Gen::Sync(0, 5.0)), (2, "Sync Sine Hard", Gen::Sync(0, 16.0)),
    (2, "Sync Triangle", Gen::Sync(1, 6.0)), (2, "Sync Pulse", Gen::Sync(4, 5.0)), (2, "Sync Half Sine", Gen::Sync(5, 7.0)),
    (3, "FM 1 to 1", Gen::Fm(1.0, 1.0, 6.0)), (3, "FM 1 to 2", Gen::Fm(1.0, 2.0, 5.0)), (3, "FM 1 to 3", Gen::Fm(1.0, 3.0, 5.0)),
    (3, "FM 1 to 4", Gen::Fm(1.0, 4.0, 4.0)), (3, "FM 1 to 5", Gen::Fm(1.0, 5.0, 4.0)), (3, "FM 1 to 7", Gen::Fm(1.0, 7.0, 3.5)),
    (3, "FM 1 to 11", Gen::Fm(1.0, 11.0, 2.5)), (3, "FM 2 to 1", Gen::Fm(2.0, 1.0, 5.0)), (3, "FM 3 to 1", Gen::Fm(3.0, 1.0, 5.0)),
    (3, "FM 3 to 2", Gen::Fm(3.0, 2.0, 4.0)), (3, "FM 5 to 2", Gen::Fm(5.0, 2.0, 3.0)), (3, "FM Deep Bass", Gen::Fm(1.0, 1.0, 14.0)),
    (3, "FM Screamer", Gen::Fm(1.0, 2.0, 18.0)), (3, "FM Glass", Gen::Fm(1.0, 14.0, 2.0)),
    (4, "PD Bend", Gen::Pd(0, 1.0)), (4, "PD Reso Saw", Gen::Pd(1, 1.0)), (4, "PD Reso Saw Soft", Gen::Pd(1, 0.45)),
    (4, "PD Reso Triangle", Gen::Pd(2, 1.0)), (4, "PD Reso Triangle Soft", Gen::Pd(2, 0.45)), (4, "PD Double", Gen::Pd(3, 1.0)),
    (4, "PD Quantise", Gen::Pd(4, 1.0)), (4, "PD Bend Soft", Gen::Pd(0, 0.6)),
    (5, "Fold Sine", Gen::Fold(0, 5.0)), (5, "Fold Sine Extreme", Gen::Fold(0, 14.0)), (5, "Fold Triangle", Gen::Fold(1, 6.0)),
    (5, "Fold Saw", Gen::Fold(2, 5.0)), (5, "Fold Half Sine", Gen::Fold(5, 7.0)), (5, "Crush Sine", Gen::Crush(0, 24.0)),
    (5, "Crush Saw", Gen::Crush(2, 20.0)), (5, "Crush Triangle", Gen::Crush(1, 14.0)), (5, "Chip XOR", Gen::Chip(0)),
    (5, "Chip AND", Gen::Chip(1)), (5, "Chip OR", Gen::Chip(2)), (5, "Chip Multiply", Gen::Chip(3)),
    (5, "Chip Skip", Gen::Chip(4)), (5, "Chip Pulses", Gen::Chip(5)), (5, "Chip Random", Gen::Chip(6)),
    (6, "Saw Harmonics", Gen::Harm(0)), (6, "Odd Harmonics", Gen::Harm(1)), (6, "Octaves", Gen::Harm(2)),
    (6, "Fibonacci", Gen::Harm(3)), (6, "Primes", Gen::Harm(4)), (6, "Every Third", Gen::Harm(5)),
    (6, "One Partial Sweep", Gen::Harm(6)), (6, "Soft Alternating", Gen::Harm(7)),
    (7, "Window Narrow", Gen::Window(1.2, 1)), (7, "Window Medium", Gen::Window(3.0, 1)), (7, "Window Wide", Gen::Window(9.0, 1)),
    (7, "Window Octaves", Gen::Window(5.0, 2)), (7, "Window Fifths", Gen::Window(5.0, 3)), (7, "Window Sparse", Gen::Window(4.0, 5)),
    (7, "Comb Small", Gen::Comb(3.0)), (7, "Comb Medium", Gen::Comb(8.0)), (7, "Comb Large", Gen::Comb(20.0)),
    (8, "Vowel A to E", Gen::Vowel(0, 1, 1.0)), (8, "Vowel A to I", Gen::Vowel(0, 2, 1.0)), (8, "Vowel A to O", Gen::Vowel(0, 3, 1.0)),
    (8, "Vowel E to I", Gen::Vowel(1, 2, 1.0)), (8, "Vowel I to U", Gen::Vowel(2, 4, 1.0)), (8, "Vowel O to A", Gen::Vowel(3, 0, 1.0)),
    (8, "Vowel U to E", Gen::Vowel(4, 1, 1.0)), (8, "Vowel Er to A", Gen::Vowel(5, 0, 1.0)), (8, "Child A to O", Gen::Vowel(0, 3, 1.5)),
    (8, "Child I to A", Gen::Vowel(2, 0, 1.5)), (8, "Giant A to U", Gen::Vowel(0, 4, 0.65)), (8, "Giant O to E", Gen::Vowel(3, 1, 0.65)),
    (9, "Metal Plate", Gen::Metal(1)), (9, "Metal Pipe", Gen::Metal(2)), (9, "Metal Bar", Gen::Metal(3)), (9, "Bell Small", Gen::Metal(11)),
    (9, "Bell Large", Gen::Metal(23)), (9, "Gong", Gen::Metal(37)), (9, "Chime", Gen::Metal(41)), (9, "Anvil", Gen::Metal(59)),
    (9, "Glass Bowl", Gen::Metal(71)), (9, "Wire", Gen::Metal(97)),
    (10, "Organ Warm to Bright", Gen::Organ(0, 4)), (10, "Organ Jazz", Gen::Organ(1, 2)), (10, "Organ Full", Gen::Organ(2, 4)),
    (10, "Organ Reed", Gen::Organ(3, 7)), (10, "Organ Hollow", Gen::Organ(5, 6)), (10, "Organ Flute", Gen::Organ(0, 6)),
    (10, "Organ Gospel", Gen::Organ(1, 4)), (10, "Organ Theatre", Gen::Organ(7, 5)),
];

/// Category shown for one of the eight original factory tables.
pub fn factory_cat(i: usize) -> &'static str {
    CATS[[0, 1, 0, 8, 7, 3, 10, 5][i.min(7)]]
}

fn cache() -> &'static Mutex<HashMap<&'static str, Arc<Table>>> {
    static C: OnceLock<Mutex<HashMap<&'static str, Arc<Table>>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// The table called `name`, built on first use.
pub fn build(name: &str) -> Option<Arc<Table>> {
    let (_, n, g) = LIB.iter().find(|e| e.1 == name)?;
    if let Some(t) = cache().lock().ok().and_then(|c| c.get(n).cloned()) {
        return Some(t);
    }
    let specs: Vec<Spec> = (0..BUILTIN_FRAMES).map(|f| frame(*g, f as f64 / (BUILTIN_FRAMES - 1) as f64)).collect();
    let t = Arc::new(Table::from_specs_normalized(&specs));
    if let Ok(mut c) = cache().lock() {
        c.insert(n, t.clone());
    }
    Some(t)
}

/// A few frames of a table, cheap to compute, for the preview in the menu.
pub fn preview(name: &str, frames: usize, points: usize) -> Option<Vec<Vec<f32>>> {
    let (_, _, g) = LIB.iter().find(|e| e.1 == name)?;
    Some((0..frames)
        .map(|f| {
            let s = frame(*g, f as f64 / (frames.max(2) - 1) as f64);
            let w = crate::wavetable::time_of(&s);
            let peak = w.iter().fold(1e-6f32, |p, v| p.max(v.abs()));
            (0..points).map(|i| w[i * N / points] / peak).collect()
        })
        .collect())
}

/// State string of a library table.
pub fn encode(name: &str) -> String {
    format!("NLB1|{name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn over_a_hundred_distinct_audible_tables() {
        assert!(LIB.len() >= 100, "{}", LIB.len());
        let mut names: Vec<&str> = LIB.iter().map(|e| e.1).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), LIB.len());
        let mut seen: Vec<(&str, Vec<f32>)> = Vec::new();
        for (cat, name, _) in LIB {
            assert!(*cat < CATS.len());
            let p: Vec<f32> = preview(name, 5, 128).unwrap().concat();
            assert!(p.iter().all(|v| v.is_finite()), "{name}");
            assert!(p.iter().any(|v| v.abs() > 0.5), "{name} is silent");
            for (other, q) in &seen {
                let d = p.iter().zip(q).map(|(a, b)| (a - b).abs()).sum::<f32>() / p.len() as f32;
                assert!(d > 0.005, "{name} sounds the same as {other}");
            }
            seen.push((name, p));
        }
    }
}
