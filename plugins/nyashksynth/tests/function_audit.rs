//! Checks that every sound source and the pitch-related controls do what they say:
//! pitch bend, the noise PITCH / KEY controls and filter key tracking.
use nyashksynth::engine::{Engine, Patch};
use nyashksynth::params::{FilterType, NoiseType};
use nyashksynth::*;

const FS: f32 = 48000.0;

fn engine() -> Engine {
    let params = SynthParams::default();
    let mut patch = Patch::read(&params, FS);
    patch.osc[0].pos = 0.0; // sine
    patch.bend = 12.0;
    patch.bend_down = 12.0;
    for f in patch.fl.iter_mut() {
        f.on = false;
    }
    Engine::new(FS, patch)
}

fn render(e: &mut Engine, n: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; n];
    let mut r = vec![0.0f32; 64];
    for c in out.chunks_mut(64) {
        e.process(c, &mut r[..c.len()]);
    }
    out
}

/// Plays C4 with the pitch wheel at `bend` (-1..1) and returns 0.5 s after the attack.
fn play(setup: &dyn Fn(&mut Engine), bend: f32) -> Vec<f32> {
    let mut e = engine();
    setup(&mut e);
    e.set_bend(bend * 0.5 + 0.5);
    e.note_on(60, 0.8);
    render(&mut e, 4800);
    render(&mut e, 24000)
}

/// Pitch from the autocorrelation: the shortest lag that is nearly as good as the best one.
fn pitch(x: &[f32]) -> f32 {
    let n = 8192.min(x.len() / 2);
    let (lo, hi) = ((FS / 1000.0) as usize, (FS / 50.0) as usize);
    let ac: Vec<f32> = (0..hi).map(|lag| (0..n).map(|i| x[i] * x[i + lag]).sum::<f32>()).collect();
    let best = ac[lo..hi].iter().cloned().fold(f32::MIN, f32::max);
    let mut lag = (lo..hi).find(|&l| ac[l] >= 0.9 * best && ac[l] >= ac[l - 1] && ac[l] >= ac[l + 1]).unwrap_or(lo);
    // refine on the local peak
    while lag + 1 < hi && ac[lag + 1] > ac[lag] {
        lag += 1;
    }
    FS / lag as f32
}

/// Pitch of a near-sine from its rising zero crossings.
fn zc_pitch(x: &[f32]) -> f32 {
    let n = x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    n as f32 * FS / x.len() as f32
}

/// "Brightness": energy of the slope relative to the energy of the signal.
fn bright(x: &[f32]) -> f32 {
    let d: f32 = x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    let s: f32 = x.iter().map(|v| v * v).sum::<f32>().max(1e-12);
    d / s
}

fn osc_off(e: &mut Engine) {
    for o in e.patch.osc.iter_mut() {
        o.on = false;
    }
}

#[test]
fn pitch_bend_moves_oscillators_and_sub() {
    let cases: Vec<(&str, Box<dyn Fn(&mut Engine)>)> = vec![
        ("osc A", Box::new(|_e: &mut Engine| {})),
        (
            "sub",
            Box::new(|e: &mut Engine| {
                osc_off(e);
                e.patch.sub_on = true;
                e.patch.sub_level = 0.8;
                e.patch.sub_oct = 0;
            }),
        ),
    ];
    for (name, f) in &cases {
        let (p0, p1) = (zc_pitch(&play(f.as_ref(), 0.0)), zc_pitch(&play(f.as_ref(), -1.0)));
        assert!((p1 / p0 - 0.5).abs() < 0.03, "{name}: {p0} Hz -> {p1} Hz with an octave down");
    }
}

#[test]
fn pitch_bend_and_pitch_knob_move_every_noise_colour() {
    use NoiseType::*;
    for ty in [White, Pink, Brown, Hiss, Crackle, Blue, Violet, Dust, Vinyl, Tape, Wind, Digital] {
        let setup = |e: &mut Engine| {
            osc_off(e);
            e.patch.noise = 0.8;
            e.patch.noise_type = ty;
        };
        let b0 = bright(&play(&setup, 0.0));
        let down = bright(&play(&setup, -1.0));
        // a generated colour shifted an octave down loses its top octave
        assert!(down < 0.8 * b0, "{ty:?}: bend down {down} vs {b0}");
        let knob = |e: &mut Engine| {
            setup(e);
            e.patch.noise_pitch = -12.0;
        };
        let kb = bright(&play(&knob, 0.0));
        assert!((kb / down - 1.0).abs() < 0.25, "{ty:?}: PITCH -12 {kb} should sound like bend -12 {down}");
    }
}

#[test]
fn noise_key_tracking_follows_the_keyboard() {
    let run = |note: u8, key: bool| {
        let mut e = engine();
        osc_off(&mut e);
        e.patch.noise = 0.8;
        e.patch.noise_type = NoiseType::Pink;
        e.patch.noise_key = key;
        e.note_on(note, 0.8);
        render(&mut e, 4800);
        bright(&render(&mut e, 24000))
    };
    assert!(run(36, true) < 0.6 * run(60, true), "KEY on: low note must give darker noise");
    let (a, b) = (run(36, false), run(60, false));
    assert!((a / b - 1.0).abs() < 0.15, "KEY off: same noise on every key ({a} vs {b})");
}

#[test]
fn filter_key_tracking_follows_the_bend() {
    // a comb filter tuned by key tracking rings at the played pitch: it must bend with the note
    let setup = |e: &mut Engine| {
        osc_off(e);
        e.patch.noise = 0.8;
        e.patch.noise_type = NoiseType::White;
        let f = &mut e.patch.fl[0];
        f.on = true;
        f.ty = FilterType::CombPlus;
        f.cutoff = 261.63;
        f.keytrack = 1.0;
        f.res = 0.95;
        f.mix = 1.0;
        f.route = [true; 5];
    };
    let (p0, p1) = (pitch(&play(&setup, 0.0)), pitch(&play(&setup, -1.0)));
    assert!((p1 / p0 - 0.5).abs() < 0.05, "comb: {p0} Hz -> {p1} Hz with an octave down");
}

/// A 2 s test recording: C4 with a few harmonics, getting darker and quieter, so start / end /
/// loop settings are audible.
fn test_sample() -> std::sync::Arc<nyashksynth::sample::NSample> {
    let sr = nyashksynth::sample::SAMPLE_RATE as f32;
    let data = (0..(2.0 * sr) as usize)
        .map(|i| {
            let t = i as f32 / sr;
            let ph = std::f32::consts::TAU * 261.63 * t;
            let k = (-1.5 * t).exp();
            k * (ph.sin() + 0.5 * k * (2.0 * ph).sin() + 0.3 * k * k * (3.0 * ph).sin()) * 0.6
        })
        .collect();
    std::sync::Arc::new(nyashksynth::sample::NSample::new("test", data))
}

fn diff_db(a: &[f32], b: &[f32]) -> f32 {
    let d: f32 = a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum();
    let e: f32 = a.iter().map(|x| x * x).sum::<f32>().max(1e-12);
    10.0 * (d / e).max(1e-30).log10()
}

#[test]
fn sample_and_granular_modes_follow_pitch_and_every_control_works() {
    use nyashksynth::params::{OscMode, SampleLoop};
    let sm = test_sample();
    for mode in [OscMode::Sample, OscMode::Granular] {
        let base = {
            let sm = sm.clone();
            move |e: &mut Engine| {
                let o = &mut e.patch.osc[0];
                o.mode = mode;
                o.sample = Some(sm.clone());
                o.s_loop = SampleLoop::Loop;
                o.s_end = 1.0;
                o.g_spray = 0.0;
                o.rand = 0.0;
            }
        };
        // pitch bend: an octave down halves the pitch (granular: the grains' pitch)
        let (p0, p1) = (pitch(&play(&base, 0.0)), pitch(&play(&base, -1.0)));
        assert!((p1 / p0 - 0.5).abs() < 0.05, "{mode:?}: {p0} Hz -> {p1} Hz with an octave down");
        // each control makes an audible difference
        let checks: Vec<(&str, Box<dyn Fn(&mut nyashksynth::engine::OscP)>)> = match mode {
            OscMode::Sample => vec![
                ("start", Box::new(|o| o.s_start = 0.5)),
                ("end", Box::new(|o| o.s_end = 0.1)),
                ("loop", Box::new(|o| {
                    o.s_end = 0.1;
                    o.s_loop = SampleLoop::Off;
                })),
                ("ping-pong", Box::new(|o| {
                    o.s_end = 0.1;
                    o.s_loop = SampleLoop::PingPong;
                })),
                ("crossfade", Box::new(|o| {
                    o.s_end = 0.1;
                    o.s_xfade = 0.8;
                })),
                ("root", Box::new(|o| o.s_root = 12.0)),
            ],
            _ => vec![
                ("start", Box::new(|o| o.s_start = 0.5)),
                ("size", Box::new(|o| o.g_size = 20.0)),
                ("density", Box::new(|o| o.g_dens = 90.0)),
                ("spray", Box::new(|o| o.g_spray = 0.8)),
            ],
        };
        let ref_out = play(&base, 0.0);
        for (name, f) in checks {
            let out = play(&|e: &mut Engine| {
                base(e);
                f(&mut e.patch.osc[0]);
            }, 0.0);
            let d = diff_db(&ref_out, &out);
            assert!(d > -30.0, "{mode:?} {name}: no audible change ({d:.0} dB)");
        }
    }
}

#[test]
fn lfo_delay_and_rise_work_without_trig() {
    use nyashksynth::engine::SlotP;
    use nyashksynth::params::{ModDst, ModSrc};
    let run = |route: bool, delay: f32, rise: f32| {
        let mut e = engine();
        e.patch.lfo[0].trig = false;
        e.patch.lfo[0].rate = 6.0;
        e.patch.lfo[0].delay_s = delay;
        e.patch.lfo[0].rise_s = rise;
        if route {
            e.patch.slots[0] = SlotP { src: ModSrc::Lfo1, dst: ModDst::APitch, amount: 0.05, aux: ModSrc::None, curve: 0.0, uni: false };
        }
        e.note_on(60, 0.8);
        render(&mut e, 48000)
    };
    let plain = run(false, 0.0, 0.0);
    let vib = run(true, 0.0, 0.0);
    let delayed = run(true, 0.3, 0.3);
    // the first 0.3 s of a delayed vibrato is the plain note; later it is the full vibrato
    assert!(diff_db(&plain[..14000], &delayed[..14000]) < -60.0, "DELAY ignored without TRIG");
    assert!(diff_db(&plain[..14000], &vib[..14000]) > -20.0, "the vibrato itself is missing");
    assert!(diff_db(&plain[36000..], &delayed[36000..]) > -20.0, "delayed vibrato never arrives");
}
