//! Voice engine: wavetable oscillators with unison and warp, sub, noise, filter, envelopes,
//! LFOs and a modulation matrix.

use crate::arp::{Arp, ArpP};
use crate::clip::{ClipP, MAX_STEPS};
use crate::fx::BqCoef;
use crate::params::*;
use crate::sample::{LfoCurve, NSample};
use crate::wavetable::SH;
use crate::shared::Shared;
use crate::wavetable::{tables, Table};
use nih_plug::prelude::Enum;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub const VOICES: usize = 16;
/// Extra voice slots for notes that are being faded out after a new note took their place.
const TAILS: usize = 16;
/// Cross-fade time when a sounding voice is re-used (mono / legato retrigger, poly voice stealing).
const XFADE_S: f32 = 0.005;
/// Samples between filter coefficient updates while the cutoff sweeps fast.
const SWEEP_STEP: usize = 4;
/// Fade-in of a note that starts from silence (only matters for very steep attack curves).
const FADEIN_S: f32 = 0.002;
const K: usize = 16; // control-rate block
const DSTS: usize = 99;
/// Destinations per oscillator that belong to the grain controls (from `AGScan` on).
const GRAIN_DSTS: usize = 7;
const MAX_UNI: usize = 16;

// ---------------------------------------------------------------- patch snapshot

#[derive(Clone)]
pub struct OscP {
    pub on: bool,
    pub tbl: Arc<Table>,
    pub pos: f32,
    pub wmode: WarpMode,
    pub warp: f32,
    pub wmode2: WarpMode,
    pub warp2: f32,
    pub fm_src: crate::params::FmSrc,
    pub fm_src2: crate::params::FmSrc,
    pub level: f32,
    pub pan: f32,
    pub oct: i32,
    pub semi: i32,
    pub tmode: crate::params::OscTune,
    pub ratio: f32,
    pub harm: i32,
    pub fine: f32,
    pub uni: usize,
    pub detune: f32,
    pub blend: f32,
    pub umode: UniMode,
    pub spread: f32,
    pub phase: f32,
    pub rand: f32,
    pub mode: OscMode,
    pub s_start: f32,
    pub s_end: f32,
    pub s_loop: SampleLoop,
    pub s_xfade: f32,
    pub s_lstart: f32,
    pub s_lend: f32,
    pub s_slice: crate::params::SampleSlice,
    pub s_sens: f32,
    pub s_root: f32,
    pub sp_tilt: f32,
    pub sp_shift: f32,
    pub sp_eo: f32,
    pub g_size: f32,
    pub g_dens: f32,
    pub g_spray: f32,
    pub g_scan: f32,
    pub g_pitch: f32,
    pub g_prand: f32,
    pub g_width: f32,
    pub g_rev: f32,
    pub g_win: f32,
    pub g_skew: f32,
    pub g_jit: f32,
    pub sample: Option<Arc<NSample>>,
    pub multi: Option<Arc<crate::sample::MultiS>>,
}

#[derive(Clone, Copy)]
pub struct EnvP {
    pub delay_n: f32,
    pub a_inc: f32,
    pub hold_n: f32,
    pub d_coef: f32,
    pub s: f32,
    pub r_coef: f32,
    pub ka: f32,
    pub kd: f32,
    pub kr: f32,
    pub relegato: bool,
}

#[derive(Clone, Copy)]
pub struct SlotP {
    pub src: ModSrc,
    pub dst: ModDst,
    pub amount: f32,
    pub aux: ModSrc,
    pub curve: f32,
    pub uni: bool,
}

impl SlotP {
    /// A bypassed slot behaves like an empty one.
    pub fn into_enabled(mut self, on: bool) -> Self {
        if !on {
            self.src = ModSrc::None;
        }
        self
    }
}

#[derive(Clone)]
pub struct LfoP {
    pub shape: LfoShape,
    pub rate: f32,
    pub sync: bool,
    pub div: Div,
    pub trig: bool,
    pub rise_s: f32,
    pub smooth: f32,
    pub delay_s: f32,
    pub oneshot: bool,
    pub phase0: f32,
    pub host: bool,
}

/// Settings of one filter.
#[derive(Clone, Copy)]
pub struct FilP {
    pub on: bool,
    pub ty: FilterType,
    pub cutoff: f32,
    pub res: f32,
    pub drive: f32,
    pub keytrack: f32,
    pub mix: f32,
    /// A, B, C, sub, noise
    pub route: [bool; 5],
    pub cb: [CbP; CBANDS],
}

impl FilP {
    pub fn read(f: &FilterParams) -> FilP {
        FilP {
            on: f.fl_on.value(),
            ty: f.fl_type.value(),
            cutoff: f.cutoff.value(),
            res: f.res.value(),
            drive: f.drive.value(),
            keytrack: f.keytrack.value(),
            mix: f.fl_mix.value(),
            route: [f.fl_a.value(), f.fl_b.value(), f.fl_c.value(), f.fl_sub.value(), f.fl_noise.value()],
            cb: std::array::from_fn(|i| CbP { on: f.cb[i].on.value(), kind: f.cb[i].kind.value(), freq: f.cb[i].freq.value(), gain: f.cb[i].gain.value(), q: f.cb[i].q.value() }),
        }
    }
}

#[derive(Clone, Copy)]
pub struct CbP {
    pub on: bool,
    pub kind: BandKind,
    pub freq: f32,
    pub gain: f32,
    pub q: f32,
}

/// Biquad of one custom-filter point (`shift` = frequency ratio from modulation / key tracking).
pub fn cband_coef(b: &CbP, shift: f32, fs: f32) -> BqCoef {
    cband_coef_m(b, shift, 0.0, 1.0, fs)
}

/// Point-filter band with modulation: frequency shift (ratio), gain offset (dB) and Q multiplier.
pub fn cband_coef_m(b: &CbP, shift: f32, dgain: f32, qmul: f32, fs: f32) -> BqCoef {
    let f = (b.freq * shift).clamp(20.0, 0.45 * fs);
    let g = (b.gain + dgain).clamp(-30.0, 30.0);
    let q = (b.q * qmul).clamp(0.1, 30.0);
    match b.kind {
        BandKind::Bell => BqCoef::peaking(f, q, g, fs),
        BandKind::LowShelf => BqCoef::low_shelf(f, g, fs),
        BandKind::HighShelf => BqCoef::high_shelf(f, g, fs),
        BandKind::HighPass => BqCoef::highpass(f, q.max(0.3) * 0.7071, fs),
        BandKind::LowPass => BqCoef::lowpass(f, q.max(0.3) * 0.7071, fs),
        BandKind::Notch => BqCoef::notch(f, q, fs),
        BandKind::BandPass => BqCoef::bandpass(f, q, fs),
    }
}

#[derive(Clone)]
pub struct Patch {
    pub osc: [OscP; 3],
    pub quality: crate::params::OscQuality,
    pub sub_on: bool,
    pub sub_wave: SubWave,
    pub sub_oct: i32,
    pub sub_level: f32,
    pub sub_pan: f32,
    pub noise: f32,
    pub noise_type: NoiseType,
    pub noise_pan: f32,
    pub noise_pitch: f32,
    pub noise_key: bool,
    pub noise_loop: bool,
    pub noise_phase: f32,
    pub noise_rand: f32,
    pub sample: Option<Arc<NSample>>,
    pub fl: [FilP; 2],
    pub fl_serial: bool,
    pub env: [EnvP; NENV],
    pub lfo: [LfoP; NLFO],
    pub lfo_curve: [Option<Arc<LfoCurve>>; NLFO],
    pub slots: [SlotP; MOD_SLOTS],
    pub arp: ArpP,
    pub clip: ClipP,
    pub macros: [f32; NMAC],
    pub vmode: VoiceMode,
    pub poly_legato: bool,
    /// (low key, high key, low velocity, high velocity, fold, warp) per MAP row
    pub map: [(u8, u8, u8, u8, bool, bool); 6],
    pub bend_down: f32,
    pub porta_always: bool,
    pub porta_scaled: bool,
    pub porta_curve: f32,
    pub velo_curve: f32,
    /// per source (A, B, C, SUB, NOISE as in the routing): filter balance and the bus sends
    pub bal: [f32; 5],
    pub send: [[f32; 2]; 5],
    pub note_curve: f32,
    pub glide_ms: f32,
    pub bend: f32,
    pub poly: usize,
    pub tune: f32,
    pub scale: crate::params::ScaleType,
    pub scale_root: i32,
    pub a4: f32,
    pub tun: [f32; 12],
    pub tun_root: i32,
    pub vel_curve: f32,
}

fn osc_read(o: &OscParams, tbl: Arc<Table>, sample: Option<Arc<NSample>>, multi: Option<Arc<crate::sample::MultiS>>) -> OscP {
    OscP {
        mode: o.mode.value(),
        s_start: o.s_start.value(),
        s_end: o.s_end.value(),
        s_loop: o.s_loop.value(),
        s_xfade: o.s_xfade.value(),
        s_lstart: o.s_lstart.value(),
        s_lend: o.s_lend.value(),
        s_slice: o.s_slice.value(),
        s_sens: o.s_sens.value(),
        s_root: o.s_root.value() as f32,
        sp_tilt: o.sp_tilt.value(),
        sp_shift: o.sp_shift.value(),
        sp_eo: o.sp_eo.value(),
        g_size: o.g_size.value(),
        g_dens: o.g_dens.value(),
        g_spray: o.g_spray.value(),
        g_scan: o.g_scan.value(),
        g_pitch: o.g_pitch.value(),
        g_prand: o.g_prand.value(),
        g_width: o.g_width.value(),
        g_rev: o.g_rev.value(),
        g_win: o.g_win.value(),
        g_skew: o.g_skew.value(),
        g_jit: o.g_jit.value(),
        sample,
        multi,
        on: o.on.value(),
        tbl,
        pos: o.pos.value(),
        wmode: o.warp_mode.value(),
        warp: o.warp.value(),
        wmode2: o.warp2_mode.value(),
        warp2: o.warp2.value(),
        fm_src: o.fm_src.value(),
        fm_src2: o.fm_src2.value(),
        level: o.level.value(),
        pan: o.pan.value(),
        oct: o.oct.value(),
        semi: o.semi.value(),
        tmode: o.tune_mode.value(),
        ratio: o.ratio.value(),
        harm: o.harm.value(),
        fine: o.fine.value(),
        uni: o.uni.value().clamp(1, MAX_UNI as i32) as usize,
        detune: o.detune.value(),
        blend: o.blend.value(),
        umode: o.uni_mode.value(),
        spread: o.spread.value(),
        phase: o.phase.value(),
        rand: o.rand.value(),
    }
}

fn env_read(e: &EnvParams, fs: f32, bpm: Option<f32>) -> EnvP {
    // in BPM mode every time is the nearest note length at the song tempo
    let time = |p: &nih_plug::prelude::FloatParam| -> f32 { match bpm.filter(|_| e.sync.value()) {
        Some(bpm) => crate::params::env_snap(p.value(), bpm).0,
        None => p.value(),
    } };
    let ms = |v: f32| if v <= 0.6 { 0.0 } else { v * 0.001 * fs };
    let a = (time(&e.attack) * 0.001 * fs).max(0.0015 * fs); // >= 1.5 ms: no click on note start
    let d = (time(&e.decay) * 0.001 / 4.6 * fs).max(1.0);
    let r = (time(&e.release) * 0.001 / 4.6 * fs).max(0.006 / 4.6 * fs); // >= 6 ms: no click on note end
    let k = |c: f32| 2f32.powf(c * 2.0);
    EnvP { delay_n: ms(time(&e.delay)), a_inc: 1.0 / a, hold_n: ms(time(&e.hold)), d_coef: (-1.0 / d).exp(), s: e.sustain.value(), r_coef: (-1.0 / r).exp(), ka: k(e.atk_curve.value()), kd: k(e.dec_curve.value()), kr: k(e.rel_curve.value()), relegato: e.relegato.value() }
}

fn lfo_read(l: &LfoParams) -> LfoP {
    let rise = l.rise.value();
    LfoP { shape: l.shape.value(), rate: l.rate.value(), sync: l.sync.value(), div: l.div.value(), trig: l.trig.value(), rise_s: if rise <= 0.6 { 0.0 } else { rise * 0.001 }, smooth: l.smooth.value(), delay_s: { let d = l.delay.value(); if d <= 0.6 { 0.0 } else { d * 0.001 } }, oneshot: l.oneshot.value(), phase0: l.phase.value(), host: l.host.value() }
}

impl Patch {
    /// Re-read the envelopes that follow the tempo (BPM mode).
    pub fn sync_envs(&mut self, p: &SynthParams, fs: f32, bpm: f32) {
        for (i, e) in [&p.e1, &p.e2, &p.e3, &p.e4].into_iter().enumerate() {
            if e.sync.value() {
                self.env[i] = env_read(e, fs, Some(bpm));
            }
        }
    }

    /// Snapshot using only the built-in wavetables (tests / offline tools).
    pub fn read(p: &SynthParams, fs: f32) -> Patch {
        Self::read_with(p, fs, None, None)
    }

    /// Snapshot with the user data in `shared`. If a slot is busy the previous patch's value is kept.
    /// True when dropping this patch would free a table, sample or curve (it holds the last
    /// reference): such a patch is handed to the GUI to drop instead of the audio thread.
    pub fn holds_last_refs(&self) -> bool {
        self.osc.iter().any(|o| Arc::strong_count(&o.tbl) == 1 || o.sample.as_ref().is_some_and(|x| Arc::strong_count(x) == 1) || o.multi.as_ref().is_some_and(|x| Arc::strong_count(x) == 1))
            || self.sample.as_ref().is_some_and(|x| Arc::strong_count(x) == 1)
            || self.lfo_curve.iter().any(|c| c.as_ref().is_some_and(|x| Arc::strong_count(x) == 1))
    }

    pub fn read_with(p: &SynthParams, fs: f32, shared: Option<&Shared>, prev: Option<&Patch>) -> Patch {
        let pick = |o: usize, idx: usize| -> Arc<Table> {
            let builtin = || tables().t[idx.min(tables().t.len() - 1)].clone();
            match shared.map(|s| s.waves[o].try_get()) {
                Some(Some(Some(t))) => t,
                Some(Some(None)) | None => builtin(),
                Some(None) => prev.map(|pp| pp.osc[o].tbl.clone()).unwrap_or_else(builtin),
            }
        };
        let pick_s = |o: usize| -> Option<Arc<NSample>> {
            match shared.map(|s| s.smp[o].try_get()) {
                Some(Some(x)) => x,
                Some(None) => prev.and_then(|pp| pp.osc[o].sample.clone()),
                None => None,
            }
        };
        let pick_m = |o: usize| -> Option<Arc<crate::sample::MultiS>> {
            match shared.map(|s| s.ms[o].try_get()) {
                Some(Some(x)) => x,
                Some(None) => prev.and_then(|pp| pp.osc[o].multi.clone()),
                None => None,
            }
        };
        let sample = match shared.map(|s| s.noise.try_get()) {
            Some(Some(x)) => x,
            Some(None) => prev.and_then(|pp| pp.sample.clone()),
            None => None,
        };
        let lfo_curve: [Option<Arc<LfoCurve>>; NLFO] = std::array::from_fn(|i| match shared.map(|s| s.lfo[i].try_get()) {
            Some(Some(x)) => x,
            Some(None) => prev.and_then(|pp| pp.lfo_curve[i].clone()),
            None => None,
        });
        Patch {
            osc: [osc_read(&p.a, pick(0, p.a.table.value().to_index()), pick_s(0), pick_m(0)), osc_read(&p.b, pick(1, p.b.table.value().to_index()), pick_s(1), pick_m(1)), osc_read(&p.c, pick(2, p.c.table.value().to_index()), pick_s(2), pick_m(2))],
            quality: p.quality.value(),
            sub_on: p.sub_on.value(),
            sub_wave: p.sub_wave.value(),
            sub_oct: p.sub_oct.value(),
            sub_level: p.sub_level.value(),
            sub_pan: p.sub_pan.value(),
            noise: p.noise_level.value(),
            noise_type: if p.noise_on.value() { p.noise_type.value() } else { NoiseType::None },
            noise_pan: p.noise_pan.value(),
            noise_pitch: p.noise_pitch.value(),
            noise_key: p.noise_key.value(),
            noise_loop: p.noise_loop.value(),
            noise_phase: p.noise_phase.value(),
            noise_rand: p.noise_rand.value(),
            sample,
            fl: [FilP::read(&p.f1), FilP::read(&p.f2)],
            fl_serial: p.fl_serial.value(),
            env: [env_read(&p.e1, fs, None), env_read(&p.e2, fs, None), env_read(&p.e3, fs, None), env_read(&p.e4, fs, None)],
            lfo: std::array::from_fn(|i| lfo_read(&p.lfo[i])),
            lfo_curve,
            slots: std::array::from_fn(|i| SlotP { src: p.slot[i].src.value(), dst: p.slot[i].dst.value(), amount: p.slot[i].amount.value(), aux: p.slot[i].aux.value(), curve: p.slot[i].curve.value(), uni: p.slot[i].uni.value() }.into_enabled(p.slot[i].on.value())),
            clip: {
                let sel = (p.clip_sel.value().clamp(1, 12) - 1) as usize;
                match p.clips.try_lock() {
                    Ok(g) => {
                        let mut c = crate::clip::ClipP::from_clip(p.clip_on.value(), p.clip_div.value().beats(), &crate::clip::Clip::decode(g.split('#').nth(sel).unwrap_or("")));
                        c.swing = p.clip_swing.value();
                        c.sync = p.clip_sync.value();
                        c
                    }
                    Err(_) => {
                        let mut c = prev.map(|pp| pp.clip).unwrap_or_default();
                        c.on = p.clip_on.value();
                        c.swing = p.clip_swing.value();
                        c.sync = p.clip_sync.value();
                        c
                    }
                }
            },
            arp: {
                let (pat, plen) = match p.arp_pat.try_lock() {
                    Ok(g) => crate::arp::parse_pattern(g.split('#').nth((p.arp_sel.value().clamp(1, 12) - 1) as usize).unwrap_or("")),
                    Err(_) => prev.map(|pp| (pp.arp.pat, pp.arp.plen)).unwrap_or_else(crate::arp::default_pattern),
                };
                ArpP { pat, plen, on: p.arp_on.value(), mode: p.arp_mode.value(), beats: p.arp_div.value().beats(), octs: p.arp_oct.value().clamp(1, 4) as usize, gate: p.arp_gate.value(), swing: p.arp_swing.value(), hold: p.arp_hold.value() }
            },
            macros: p.macros().map(|m| m.value()),
            vmode: p.vmode.value(),
            poly_legato: p.poly_legato.value(),
            map: std::array::from_fn(|i| { let m = &p.map[i]; (m.lo.value() as u8, m.hi.value() as u8, m.vlo.value() as u8, m.vhi.value() as u8, m.fold.value(), m.warp.value()) }),
            bend_down: if p.bend_link.value() { p.bend.value() } else { p.bend_dn.value() } as f32,
            porta_always: p.porta_always.value(),
            porta_scaled: p.porta_scaled.value(),
            porta_curve: p.porta_curve.value(),
            velo_curve: p.velo_curve.value(),
            // params are ordered SUB, A, B, C, NOISE
            bal: [1, 2, 3, 0, 4].map(|k| p.out[k].bal.value()),
            send: [1, 2, 3, 0, 4].map(|k| [p.out[k].bus1.value(), p.out[k].bus2.value()]),
            note_curve: p.note_curve.value(),
            glide_ms: p.glide.value(),
            bend: p.bend.value() as f32,
            poly: p.poly.value().clamp(1, VOICES as i32) as usize,
            tune: p.tune.value(),
            scale: p.key_scale.value(),
            scale_root: p.key_root.value(),
            a4: p.a4.value(),
            tun: p.tuning.value().cents(),
            tun_root: p.tun_root.value(),
            vel_curve: p.vel_curve.value(),
        }
    }
}

// ---------------------------------------------------------------- helpers

/// One sample of a generated noise colour (everything but the sample file).
fn gen_noise(ty: NoiseType, v: &mut Voice) -> f32 {
    v.rnd ^= v.rnd << 13;
    v.rnd ^= v.rnd >> 17;
    v.rnd ^= v.rnd << 5;
    let w = (v.rnd as f32 / u32::MAX as f32) * 2.0 - 1.0;
    match ty {
        NoiseType::White => w,
        NoiseType::Pink => {
            v.nz[0] = 0.99886 * v.nz[0] + w * 0.055_517_9;
            v.nz[1] = 0.99332 * v.nz[1] + w * 0.075_075_9;
            v.nz[2] = 0.96900 * v.nz[2] + w * 0.153_852;
            (v.nz[0] + v.nz[1] + v.nz[2] + w * 0.1848) * 0.45
        }
        NoiseType::Brown => {
            v.nz[3] = (v.nz[3] + 0.02 * w) / 1.02;
            v.nz[3] * 6.0
        }
        NoiseType::Hiss => {
            v.nz[4] += 0.35 * (w - v.nz[4]);
            (w - v.nz[4]) * 0.9
        }
        NoiseType::Crackle => {
            if (w.abs() * 0.5 + 0.5) > 0.9997 {
                v.nz[5] = w.signum() * (0.4 + 0.6 * w.abs());
            } else {
                v.nz[5] *= 0.55;
            }
            v.nz[5] * 1.6
        }
        NoiseType::Blue => {
            let d = w - v.nz[6];
            v.nz[6] = w;
            d * 0.7
        }
        NoiseType::Violet => {
            let d1 = w - v.nz[6];
            v.nz[6] = w;
            let d2 = d1 - v.nz[7];
            v.nz[7] = d1;
            d2 * 0.4
        }
        NoiseType::Dust => {
            if (w.abs() * 0.5 + 0.5) > 0.9985 {
                w.signum() * (0.3 + 0.7 * hash01(v.rnd >> 3))
            } else {
                0.0
            }
        }
        NoiseType::Vinyl => {
            if (w.abs() * 0.5 + 0.5) > 0.9992 {
                v.nz[5] = w.signum() * (0.3 + 0.7 * w.abs());
            } else {
                v.nz[5] *= 0.6;
            }
            v.nz[3] = (v.nz[3] + 0.02 * w) / 1.02;
            v.nz[4] += 0.35 * (w - v.nz[4]);
            v.nz[5] * 1.2 + v.nz[3] * 1.4 + (w - v.nz[4]) * 0.08
        }
        NoiseType::Tape => {
            v.nz[4] += 0.5 * (w - v.nz[4]); // low-pass ~ 8 kHz
            v.nz[8] += 0.08 * (v.nz[4] - v.nz[8]); // slow part, subtracted -> band-pass
            (v.nz[4] - v.nz[8]) * 1.1
        }
        NoiseType::Wind => {
            // slow random gusts through a low-pass
            if v.rnd & 0xFFF == 0 {
                v.nz[9] = hash01(v.rnd >> 5);
            }
            // state may be left over from another noise type after a live switch: keep it in range
            v.nz[9] = v.nz[9].clamp(0.0, 1.0);
            v.nz[8] = (v.nz[8] + 0.0004 * (v.nz[9] - v.nz[8])).clamp(0.0, 1.0);
            v.nz[3] = ((v.nz[3] + 0.02 * w) / 1.02).clamp(-4.0, 4.0);
            v.nz[4] += (0.01 + 0.08 * v.nz[8]) * (v.nz[3] * 6.0 - v.nz[4]);
            v.nz[4] = v.nz[4].clamp(-30.0, 30.0);
            v.nz[4] * (0.5 + 1.5 * v.nz[8])
        }
        NoiseType::Digital => {
            v.nz[6] += 1.0;
            if v.nz[6] >= 6.0 {
                v.nz[6] = 0.0;
                v.nz[7] = w;
            }
            v.nz[7]
        }
        NoiseType::None => 0.0,
        NoiseType::Sample => 0.0,
    }
}

#[inline]
fn hash01(x: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA6B;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

const CHAOS_N: usize = 4096;

/// One cycle of a chaotic attractor (x variable, normalised), made loopable with a short cross-fade.
fn chaos_lut(kind: usize) -> &'static [f32; CHAOS_N] {
    use std::sync::OnceLock;
    static L: OnceLock<[Box<[f32; CHAOS_N]>; 2]> = OnceLock::new();
    let l = L.get_or_init(|| {
        let mk = |kind: usize| -> Box<[f32; CHAOS_N]> {
            let n = CHAOS_N + 512;
            let mut raw = vec![0.0f64; n];
            let (mut x, mut y, mut z) = if kind == 0 { (1.0f64, 1.0, 1.0) } else { (0.1f64, 0.0, 0.0) };
            let (dt, stride) = if kind == 0 { (0.004f64, 2usize) } else { (0.02f64, 1usize) };
            let step = |x: &mut f64, y: &mut f64, z: &mut f64| {
                let (dx, dy, dz) = if kind == 0 {
                    (10.0 * (*y - *x), *x * (28.0 - *z) - *y, *x * *y - 8.0 / 3.0 * *z)
                } else {
                    (-*y - *z, *x + 0.2 * *y, 0.2 + *z * (*x - 5.7))
                };
                *x += dx * dt;
                *y += dy * dt;
                *z += dz * dt;
            };
            for _ in 0..4000 {
                step(&mut x, &mut y, &mut z);
            }
            for r in raw.iter_mut() {
                for _ in 0..stride {
                    step(&mut x, &mut y, &mut z);
                }
                *r = x;
            }
            let mean = raw.iter().sum::<f64>() / n as f64;
            let mx = raw.iter().map(|v| (v - mean).abs()).fold(1e-9, f64::max);
            let mut out = Box::new([0.0f32; CHAOS_N]);
            for i in 0..CHAOS_N {
                let a = (raw[i] - mean) / mx;
                out[i] = if i < 512 {
                    // the head blends in the samples that would follow the end: the loop is seamless
                    let t = i as f64 / 512.0;
                    let b = (raw[CHAOS_N + i] - mean) / mx;
                    (a * t + b * (1.0 - t)) as f32
                } else {
                    a as f32
                };
            }
            out
        };
        [mk(0), mk(1)]
    });
    &l[kind]
}

fn chaos_eval(kind: usize, f: f32, seed: u32) -> f32 {
    let l = chaos_lut(kind);
    let off = (seed & 0x3FF) as usize * 3;
    let x = f * CHAOS_N as f32;
    let i = x as usize;
    let fr = x - i as f32;
    let a = l[(i + off) % CHAOS_N];
    let b = l[(i + 1 + off) % CHAOS_N];
    a + (b - a) * fr
}

pub fn lfo_eval(shape: LfoShape, ph: f64, seed: u32) -> f32 {
    lfo_eval_c(shape, ph, seed, None)
}

pub fn lfo_eval_c(shape: LfoShape, ph: f64, seed: u32, curve: Option<&LfoCurve>) -> f32 {
    let c = ph.floor();
    let f = (ph - c) as f32;
    let ci = c as i64 as u32;
    match shape {
        LfoShape::Sine => (TAU * f).sin(),
        LfoShape::Tri => {
            if f < 0.25 {
                4.0 * f
            } else if f < 0.75 {
                2.0 - 4.0 * f
            } else {
                4.0 * f - 4.0
            }
        }
        LfoShape::SawUp => 2.0 * f - 1.0,
        LfoShape::SawDown => 1.0 - 2.0 * f,
        LfoShape::Square => {
            if f < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoShape::Sh => hash01(ci ^ seed) * 2.0 - 1.0,
        LfoShape::Smooth => {
            let a = hash01(ci ^ seed) * 2.0 - 1.0;
            let b = hash01(ci.wrapping_add(1) ^ seed) * 2.0 - 1.0;
            let s = f * f * (3.0 - 2.0 * f);
            a + (b - a) * s
        }
        LfoShape::Custom => match curve {
            Some(cv) => cv.eval(f),
            None => (TAU * f).sin(),
        },
        LfoShape::TriSoft => {
            let t = if f < 0.25 {
                4.0 * f
            } else if f < 0.75 {
                2.0 - 4.0 * f
            } else {
                4.0 * f - 4.0
            };
            (t * std::f32::consts::FRAC_PI_2).sin()
        }
        LfoShape::Stairs => ((f * 6.0).floor() / 2.5 - 1.0).clamp(-1.0, 1.0),
        LfoShape::Lorenz => chaos_eval(0, f, seed),
        LfoShape::Rossler => chaos_eval(1, f, seed),
    }
}

/// Phase warp shared with the GUI. `p` and the result are in 0..1.
pub fn warp_phase(mode: WarpMode, amt: f32, p: f32, fm: f32) -> f32 {
    let p = if p.is_finite() { p.clamp(0.0, 1.0) } else { 0.0 };
    let fm = if fm.is_finite() { fm.clamp(-8.0, 8.0) } else { 0.0 };
    let r = match mode {
        WarpMode::Off | WarpMode::Am | WarpMode::Rm | WarpMode::SelfAm | WarpMode::SelfRm | WarpMode::Flip | WarpMode::Fold | WarpMode::Clip => p,
        WarpMode::BendPlus => p.powf(1.0 + amt * 3.0),
        WarpMode::BendMinus => 1.0 - (1.0 - p).powf(1.0 + amt * 3.0),
        WarpMode::BendBoth => {
            let e = 1.0 + amt * 3.0;
            if p < 0.5 {
                0.5 * (2.0 * p).powf(e)
            } else {
                1.0 - 0.5 * (2.0 * (1.0 - p)).powf(e)
            }
        }
        WarpMode::Pwm => {
            let w = 0.5 - 0.45 * amt;
            if p < w {
                0.5 * p / w
            } else {
                0.5 + 0.5 * (p - w) / (1.0 - w)
            }
        }
        WarpMode::Sync => {
            let x = p * (1.0 + amt * 7.0);
            x - x.floor()
        }
        WarpMode::Mirror => {
            let t = if p < 0.5 { 2.0 * p } else { 2.0 - 2.0 * p };
            p + (t - p) * amt
        }
        WarpMode::Quantize => {
            if amt < 0.01 {
                p
            } else {
                let steps = 3.0 + 253.0 * (1.0 - amt).powi(3);
                (p * steps).floor() / steps
            }
        }
        WarpMode::Fm | WarpMode::SelfFm => {
            let x = p + amt * fm * 3.0;
            x - x.floor()
        }
        WarpMode::SineBend => p + amt * 0.13 * (TAU * p).sin(),
        WarpMode::Pinch => {
            let e = 1.0 + amt * 3.0;
            if p < 0.5 {
                0.5 * (2.0 * p).powf(1.0 / e)
            } else {
                1.0 - 0.5 * (2.0 * (1.0 - p)).powf(1.0 / e)
            }
        }
        WarpMode::Ripple => p + amt * 0.035 * (TAU * 5.0 * p).sin(),
        WarpMode::Twist => {
            let x = p + amt * 0.5 * (TAU * p).sin() * (TAU * p).sin().abs();
            x - x.floor()
        }
        WarpMode::Asym => {
            if p < 0.5 {
                p
            } else {
                0.5 + 0.5 * (2.0 * (p - 0.5)).powf(1.0 + amt * 3.0)
            }
        }
    };
    if r.is_finite() {
        r.clamp(0.0, 0.999_999)
    } else {
        0.0
    }
}

/// Warps that act on the amplitude of the wave (after the table lookup).
#[inline]
fn amp_warp(mode: WarpMode, amt: f32, smp: f32, w: f32, fm: f32, own: f32) -> f32 {
    match mode {
        WarpMode::Am => smp * (1.0 - amt + amt * (0.5 + 0.5 * fm)),
        WarpMode::Rm => smp * (1.0 - amt + amt * fm),
        WarpMode::SelfAm => smp * (1.0 - amt + amt * (0.5 + 0.5 * own)),
        WarpMode::SelfRm => smp * (1.0 - amt + amt * own),
        WarpMode::Flip => {
            if w < amt * 0.5 {
                -smp
            } else {
                smp
            }
        }
        WarpMode::Fold => {
            let y = smp * (1.0 + amt * 5.0);
            1.0 - (((y + 1.0).rem_euclid(4.0)) - 2.0).abs()
        }
        WarpMode::Clip => (smp * (1.0 + amt * 7.0)).clamp(-1.0, 1.0),
        _ => smp,
    }
}

/// How much the warp raises the highest frequency content (for choosing the mip level).
fn warp_bandwidth(mode: WarpMode, amt: f32) -> f32 {
    match mode {
        WarpMode::Sync => 1.0 + amt * 7.0,
        WarpMode::BendPlus | WarpMode::BendMinus | WarpMode::BendBoth | WarpMode::Asym => 1.0 + amt * 2.0,
        WarpMode::Pwm => 1.0 + amt * 4.0,
        WarpMode::Fm => 1.0 + amt * 3.0,
        WarpMode::Mirror | WarpMode::SineBend => 1.0 + amt,
        WarpMode::Quantize => 1.0 + amt * 2.0,
        WarpMode::Am | WarpMode::Rm => 1.0 + amt * 2.0,
        WarpMode::SelfFm => 1.0 + amt * 3.0,
        WarpMode::SelfAm | WarpMode::SelfRm => 1.0 + amt * 2.0,
        WarpMode::Pinch | WarpMode::Twist | WarpMode::Ripple => 1.0 + amt * 3.0,
        WarpMode::Flip => 1.0 + amt * 2.0,
        WarpMode::Fold | WarpMode::Clip => 1.0 + amt * 4.0,
        WarpMode::Off => 1.0,
    }
}

#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

fn sub_wave(w: SubWave, ph: f32, dt: f32) -> f32 {
    match w {
        SubWave::Sine => (TAU * ph).sin(),
        SubWave::Tri => {
            if ph < 0.25 {
                4.0 * ph
            } else if ph < 0.75 {
                2.0 - 4.0 * ph
            } else {
                4.0 * ph - 4.0
            }
        }
        SubWave::Saw => 2.0 * ph - 1.0 - poly_blep(ph, dt),
        SubWave::Square => {
            let mut s = if ph < 0.5 { 1.0 } else { -1.0 };
            s += poly_blep(ph, dt);
            s -= poly_blep((ph + 0.5).fract(), dt);
            s
        }
    }
}

// ---------------------------------------------------------------- envelope

#[derive(Clone, Copy, Default)]
struct Env {
    stage: u8, // 0 idle, 1 attack, 2 decay, 3 sustain, 4 release, 5 delay, 6 hold
    lvl: f32,  // internal level (exponential segments)
    out: f32,  // shaped output
    cnt: f32,
    rl0: f32,
    ro0: f32,
}

impl Env {
    fn start(&mut self, p: &EnvP) {
        self.cnt = 0.0;
        // keep the audible level on retrigger (no click): move it into attack space
        self.lvl = if p.ka == 1.0 { self.out } else { self.out.max(0.0).powf(1.0 / p.ka) };
        self.stage = if p.delay_n > 0.0 { 5 } else { 1 };
    }

    fn begin_release(&mut self) {
        if self.stage != 0 {
            self.rl0 = self.lvl.max(1e-6);
            self.ro0 = self.out;
            self.stage = 4;
        }
    }

    #[inline]
    fn tick(&mut self, p: &EnvP) -> f32 {
        match self.stage {
            5 => {
                self.cnt += 1.0;
                if self.cnt >= p.delay_n {
                    self.stage = 1;
                }
            }
            1 => {
                self.lvl += p.a_inc;
                if self.lvl >= 1.0 {
                    self.lvl = 1.0;
                    self.cnt = 0.0;
                    self.stage = if p.hold_n > 0.0 { 6 } else { 2 };
                }
                self.out = if p.ka == 1.0 { self.lvl } else { self.lvl.powf(p.ka) };
            }
            6 => {
                self.cnt += 1.0;
                self.out = 1.0;
                if self.cnt >= p.hold_n {
                    self.stage = 2;
                }
            }
            2 => {
                self.lvl = p.s + (self.lvl - p.s) * p.d_coef;
                if (self.lvl - p.s).abs() < 1e-4 {
                    self.lvl = p.s;
                    self.stage = 3;
                }
                self.out = if p.kd == 1.0 || p.s >= 1.0 { self.lvl } else { p.s + (1.0 - p.s) * ((self.lvl - p.s) / (1.0 - p.s)).clamp(0.0, 1.0).powf(p.kd) };
            }
            3 => {
                self.lvl = p.s;
                self.out = p.s;
            }
            4 => {
                self.lvl *= p.r_coef;
                let u = (self.lvl / self.rl0).clamp(0.0, 1.0);
                self.out = self.ro0 * if p.kr == 1.0 { u } else { u.powf(p.kr) };
                // end on the audible level: with a steep (log) release curve the internal level
                // is long past 1e-5 while the output is still at a few percent
                if self.out < 1e-5 || self.lvl < 1e-30 {
                    self.lvl = 0.0;
                    self.out = 0.0;
                    self.stage = 0;
                }
            }
            _ => {}
        }
        self.out
    }
}

// ---------------------------------------------------------------- voice

/// Filter memory of one voice.
#[derive(Clone)]
struct Fst {
    svf: [[[f32; 2]; 2]; 2], // channel, stage, (ic1eq, ic2eq)
    op: [f32; 2],            // one-pole
    lad: [[f32; 4]; 2],      // ladder
    pha: [[f32; 12]; 2],     // phaser all-pass states
    phy: [f32; 2],           // phaser feedback
    frm: [[[f32; 2]; 3]; 2], // formant bandpasses
    cus: [[[f32; 2]; CBANDS]; 2], // custom points (TDF2)
    comb: [Vec<f32>; 2],
    cw: usize,
}

impl Fst {
    fn new(comb_len: usize) -> Self {
        Self { svf: [[[0.0; 2]; 2]; 2], op: [0.0; 2], lad: [[0.0; 4]; 2], pha: [[0.0; 12]; 2], phy: [0.0; 2], frm: [[[0.0; 2]; 3]; 2], cus: [[[0.0; 2]; CBANDS]; 2], comb: [vec![0.0; comb_len], vec![0.0; comb_len]], cw: 0 }
    }
    fn clear(&mut self) {
        self.svf = [[[0.0; 2]; 2]; 2];
        self.op = [0.0; 2];
        self.lad = [[0.0; 4]; 2];
        self.pha = [[0.0; 12]; 2];
        self.phy = [0.0; 2];
        self.frm = [[[0.0; 2]; 3]; 2];
        self.cus = [[[0.0; 2]; CBANDS]; 2];
        for c in self.comb.iter_mut() {
            c.iter_mut().for_each(|v| *v = 0.0);
        }
    }
}

/// Stereo ring buffer + FIR for the decimation of an oversampled oscillator.
#[derive(Clone)]
struct OsDec {
    buf: [[f32; DEC_MAX]; 2],
    pos: usize,
}

const DEC_MAX: usize = 128;

impl OsDec {
    fn new() -> Self {
        Self { buf: [[0.0; DEC_MAX]; 2], pos: 0 }
    }
    #[inline]
    fn push(&mut self, l: f32, r: f32) {
        self.pos = (self.pos + 1) & (DEC_MAX - 1);
        self.buf[0][self.pos] = l;
        self.buf[1][self.pos] = r;
    }
    /// FIR output (linear phase low-pass just under the base Nyquist).
    #[inline]
    fn out(&self, taps: &[f32]) -> [f32; 2] {
        let (mut l, mut r) = (0.0f32, 0.0f32);
        for (k, t) in taps.iter().enumerate() {
            let i = (self.pos.wrapping_sub(k)) & (DEC_MAX - 1);
            l += t * self.buf[0][i];
            r += t * self.buf[1][i];
        }
        [l, r]
    }
}

/// Kaiser-windowed sinc half-band style filter for 2x / 4x / 8x decimation (length 16 * K, DC gain 1).
fn dec_taps(k: usize) -> &'static [f32] {
    use std::sync::OnceLock;
    static T: OnceLock<[Vec<f32>; 3]> = OnceLock::new();
    let t = T.get_or_init(|| {
        let mk = |k: usize| -> Vec<f32> {
            let n = 16 * k;
            let fc = 0.455 / k as f64; // cycles per oversampled sample: pass up to ~0.455 fs
            let beta = 9.0f64;
            let i0 = |x: f64| -> f64 {
                let (mut s, mut t) = (1.0f64, 1.0f64);
                for m in 1..40 {
                    t *= (x / (2.0 * m as f64)).powi(2);
                    s += t;
                }
                s
            };
            let mid = (n as f64 - 1.0) / 2.0;
            let mut h: Vec<f64> = (0..n)
                .map(|i| {
                    let x = i as f64 - mid;
                    let sinc = if x.abs() < 1e-9 { 2.0 * fc } else { (2.0 * std::f64::consts::PI * fc * x).sin() / (std::f64::consts::PI * x) };
                    let w = i0(beta * (1.0 - (x / (mid + 0.5)).powi(2)).max(0.0).sqrt()) / i0(beta);
                    sinc * w
                })
                .collect();
            let sum: f64 = h.iter().sum();
            h.iter_mut().for_each(|v| *v /= sum);
            h.iter().map(|v| *v as f32).collect()
        };
        [mk(2), mk(4), mk(8)]
    });
    match k {
        2 => &t[0],
        4 => &t[1],
        _ => &t[2],
    }
}

#[derive(Clone)]
struct Voice {
    active: bool,
    key_down: bool,
    note: u8,
    vel: f32,
    order: u64,
    freq: f32,
    tfreq: f32,
    /// OSC MAPPING: sources silenced for this note (bit = MAP row) and their octave folding in semitones
    muted: u8,
    /// muted sources that still run as FM / AM / RM modulators (WARP), same bits
    modonly: u8,
    fold: [f32; 5],
    /// portamento: time factor (SCALED) and the curved glide's start, target and progress
    gscale: f32,
    gfrom: f32,
    gto: f32,
    gpos: f32,
    t: f32,
    env: [Env; NENV],
    ph: [[f32; MAX_UNI]; 3],
    sp: [[f64; MAX_UNI]; 3],
    grains: [[Grain; GN]; 3],
    gtimer: [f32; 3],
    /// how far SCAN has moved the grain position, in sample frames
    gscan: [f64; 3],
    /// JITTER: the random length of the current gap between two grains
    ggap: [f32; 3],
    gcount: [u32; 3],
    /// macro values with their own modulation applied
    mac: [f32; NMAC],
    /// slice mode: the part of the sample this note plays
    slice: [Option<(f32, f32)>; 3],
    sdir: [[f32; MAX_UNI]; 3],
    sph: [[f32; SH]; 3],
    msel: [Option<Arc<NSample>>; 3],
    mroot: [f32; 3],
    sub_ph: f32,
    rnd: u32,
    seed: u32,
    rnd_val: f32,
    prev: [f32; 3],
    /// last modulator value of every oscillator (pre-level), at the end of the previous sample
    mlast: [f32; 3],
    fmn: u32,
    /// anti-alias decimators of the oversampled oscillators
    dec: [OsDec; 3],
    fprev: [f32; 2],
    nz: [f32; 10],
    /// pitched noise: read position between the last two generated values
    nzph: f32,
    nzv: [f32; 2],
    nph: f32,
    nplaying: bool,
    lfo_s: [f32; NLFO],
    chaos: [crate::chaos::Chaos; NLFO],
    last_lfo: [f32; NLFO],
    fl: [Fst; 2],
    /// fade-in gain position of a new note (0..1, smoothstep), per-sample step `fade_inc`
    fade: f32,
    fade_inc: f32,
    /// output gain of the previous control block, to ramp between blocks
    lvg: f32,
    /// a voice that was taken over by a new note: it keeps playing and fades out (`tail` 1 -> 0)
    tail: f32,
}

impl Voice {
    fn new(comb_len: usize) -> Self {
        Self {
            active: false,
            key_down: false,
            note: 0,
            vel: 0.0,
            order: 0,
            muted: 0,
            modonly: 0,
            fold: [0.0; 5],
            gscale: 1.0,
            gfrom: 0.0,
            gto: 0.0,
            gpos: 1.0,
            freq: 440.0,
            tfreq: 440.0,
            t: 0.0,
            env: [Env::default(); NENV],
            ph: [[0.0; MAX_UNI]; 3],
            sp: [[0.0; MAX_UNI]; 3],
            grains: [[Grain::default(); GN]; 3],
            gtimer: [0.0; 3],
            gscan: [0.0; 3],
            ggap: [1.0; 3],
            gcount: [0; 3],
            mac: [0.0; NMAC],
            slice: [None; 3],
            sdir: [[1.0; MAX_UNI]; 3],
            sph: [[0.0; SH]; 3],
            msel: [None, None, None],
            mroot: [0.0; 3],
            sub_ph: 0.0,
            rnd: 1,
            seed: 1,
            rnd_val: 0.0,
            prev: [0.0; 3],
            mlast: [0.0; 3],
            fmn: 0x1234_5679,
            dec: [OsDec::new(), OsDec::new(), OsDec::new()],
            fprev: [0.0; 2],
            fade: 1.0,
            fade_inc: 0.0,
            lvg: -1.0,
            tail: 0.0,
            nz: [0.0; 10],
            nzph: 0.0,
            nzv: [0.0; 2],
            nph: 0.0,
            nplaying: false,
            lfo_s: [0.0; NLFO],
            chaos: [crate::chaos::Chaos::idle(); NLFO],
            last_lfo: [0.0; NLFO],
            fl: [Fst::new(comb_len), Fst::new(comb_len)],
        }
    }
}

struct Ctx {
    fs: f32,
    bend: f32,
    modwheel: f32,
    aftertouch: f32,
    glfo: [f32; NLFO],
    bpm: f32,
    glide_coef: f32,
    tune: f32,
    lane: f32,
}

fn midi_freq(p: &Patch, n: f32) -> f32 {
    let deg = ((n.round() as i32 - p.tun_root).rem_euclid(12)) as usize;
    p.a4 * 2f32.powf((n - 69.0) / 12.0 + p.tun[deg] / 1200.0)
}

/// Grains per voice and oscillator in Granular mode.
pub const GN: usize = 48;

/// Display state of one oscillator: (position 0..1, window level) of every grain slot, and the read head.
#[derive(Clone, Copy)]
pub struct OscView {
    pub grains: [(f32, f32); GN],
    pub head: Option<f32>,
}

impl Default for OscView {
    fn default() -> Self {
        Self { grains: [(0.0, 0.0); GN], head: None }
    }
}

#[derive(Clone, Copy, Default)]
struct Grain {
    /// read position in the sample (f64: long samples need the precision)
    pos: f64,
    age: f32,
    len: f32,
    /// negative = the grain plays backwards
    inc: f32,
    gl: f32,
    gr: f32,
    /// unison voice this grain belongs to
    uni: u8,
}

/// Grain window at phase `ph` (0..1). `amount` 1 is a soft Hann bell, lower values flatten the top
/// and shorten the fades; `skew` moves the peak towards the start (-1) or the end (+1).
#[inline]
pub fn grain_window(ph: f32, amount: f32, skew: f32) -> f32 {
    let x = if skew.abs() > 0.001 {
        let peak = 0.5 + 0.47 * skew.clamp(-1.0, 1.0);
        if ph < peak { ph / peak * 0.5 } else { 0.5 + (ph - peak) / (1.0 - peak) * 0.5 }
    } else {
        ph
    };
    let edge = 0.5 * (0.08 + 0.92 * amount.clamp(0.0, 1.0));
    let d = x.min(1.0 - x).max(0.0);
    if d >= edge {
        1.0
    } else {
        0.5 - 0.5 * (std::f32::consts::PI * d / edge).cos()
    }
}

/// xorshift step, returns 0..1
#[inline]
fn grain_rnd(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    *s as f32 / u32::MAX as f32
}

#[derive(Clone, Copy)]
struct OscRun {
    on: bool,
    mip: usize,
    pos: f32,
    f0: usize,
    ff: f32,
    wmode: WarpMode,
    warp: f32,
    wmode2: WarpMode,
    warp2: f32,
    smp: bool,
    grn: bool,
    spec: bool,
    kn: usize,
    sa: [f32; SH],
    sb: [f32; SH],
    sdk: [f32; SH],
    g_len: f32,
    g_rate: f32,
    g_spray: f32,
    g_pos: f32,
    g_norm: f32,
    g_scan: f32,
    g_pitch: f32,
    g_prand: f32,
    g_width: f32,
    g_rev: f32,
    g_win: f32,
    g_skew: f32,
    g_jit: f32,
    s0: f32,
    s1: f32,
    sloop: SampleLoop,
    sxf: f32,
    /// loop points inside s0..s1
    l0: f32,
    l1: f32,
    n: usize,
    inc: [f32; MAX_UNI],
    gl: [f32; MAX_UNI],
    gr: [f32; MAX_UNI],
    /// unison weights without level / pan: the signal this oscillator offers as a modulator
    mg: [f32; MAX_UNI],
}

impl OscRun {
    fn off() -> Self {
        Self { on: false, mip: 0, pos: 0.0, f0: 0, ff: 0.0, wmode: WarpMode::Off, warp: 0.0, wmode2: WarpMode::Off, warp2: 0.0, smp: false, grn: false, spec: false, kn: 0, sa: [0.0; SH], sb: [0.0; SH], sdk: [0.0; SH], g_len: 1.0, g_rate: 0.0, g_spray: 0.0, g_pos: 0.0, g_norm: 1.0, g_scan: 0.0, g_pitch: 0.0, g_prand: 0.0, g_width: 0.0, g_rev: 0.0, g_win: 1.0, g_skew: 0.0, g_jit: 0.0, s0: 0.0, s1: 1.0, sloop: SampleLoop::Loop, sxf: 0.0, l0: 0.0, l1: 1.0, n: 1, inc: [0.0; MAX_UNI], gl: [0.0; MAX_UNI], gr: [0.0; MAX_UNI], mg: [0.0; MAX_UNI] }
    }
}

/// Unison voice offset in -1..1 for voice `j` of `n`.
fn uni_offset(mode: UniMode, j: usize, n: usize, seed: u32) -> f32 {
    if n == 1 {
        return 0.0;
    }
    let lin = j as f32 / (n - 1) as f32 * 2.0 - 1.0;
    match mode {
        UniMode::Linear => lin,
        UniMode::Super => lin.signum() * lin.abs().powf(0.6),
        UniMode::Random => hash01(seed.wrapping_add(j as u32 * 7919)) * 2.0 - 1.0,
        UniMode::Stack => lin * 0.15,
        // Exp: voices bunch near the centre, outer ones fly far; Inv: bunched at the edges
        UniMode::Exp => lin.signum() * lin.abs().powi(2),
        UniMode::Inv => lin.signum() * (1.0 - (1.0 - lin.abs()).powi(2)),
    }
}

const STACK_ST: [f32; 16] = [0.0, 12.0, -12.0, 7.0, 19.0, 24.0, -24.0, 5.0, 17.0, 3.0, 15.0, 10.0, -5.0, 31.0, 28.0, -7.0];

/// Everything the filter needs for one control block.
struct FilRun {
    co: Fc,
    drive: f32,
    mix: f32,
    gd: f32,
    dcomp: f32,
}

struct Fc {
    ty: FilterType,
    k1: f32,
    k2: f32,
    a: [f32; 3],
    b: [f32; 3],
    c: [f32; 3],
    kc: f32,
    g1: f32,
    gl: f32,
    kl: f32,
    gain: f32,
    comb_d: f32,
    comb_g: f32,
    pa: [f32; 12],
    pn: usize,
    pfb: f32,
    form: [([f32; 3], f32, f32); 3], // (a1,a2,a3), k, weight
    cn: usize,
    cc: [BqCoef; CBANDS],
}

fn svf_coefs(g: f32, k: f32) -> [f32; 3] {
    let a1 = 1.0 / (1.0 + g * (g + k));
    [a1, g * a1, g * g * a1]
}

fn filter_coefs(ty: FilterType, fc: f32, res: f32, fs: f32, comb_len: usize) -> Fc {
    let g = (PI * fc / fs).tan();
    let k1 = 0.05 + 1.95 * (1.0 - res).powi(2);
    let k2 = k1.max(0.9);
    let mut f = Fc {
        ty,
        k1,
        k2,
        a: svf_coefs(g, k1),
        b: svf_coefs(g, k2),
        c: [0.0; 3],
        kc: 1.2,
        g1: 1.0 - (-TAU * fc / fs).exp(),
        gl: 0.0,
        kl: 0.0,
        gain: 1.0,
        comb_d: 2.0,
        comb_g: 0.0,
        pa: [0.0; 12],
        pn: 6,
        pfb: 0.0,
        form: [([0.0; 3], 0.0, 0.0); 3],
        cn: 0,
        cc: [BqCoef::FLAT; CBANDS],
    };
    match ty {
        FilterType::Ladder => {
            f.gl = (1.0 - (-PI * fc / fs).exp()).min(0.45);
            f.kl = res * 3.95;
        }
        FilterType::Lp18 => {
            f.gl = (1.0 - (-PI * fc / fs).exp()).min(0.45);
            // three poles self-oscillate at a loop gain of 8
            f.kl = res * 7.6;
        }
        FilterType::Acid => {
            f.gl = (1.0 - (-PI * fc / fs).exp()).min(0.45);
            f.kl = res * 4.4;
            // high-pass in the feedback: resonance eats less bass than in a plain ladder (the
            // squelchy 303 character)
            f.g1 = 1.0 - (-TAU * 180.0 / fs).exp();
        }
        FilterType::Ms20 => {
            // light damping: the resonance is held in check by the saturating integrators
            let k = 2.0 * (1.0 - res).powf(1.5) + 0.02;
            f.kc = k;
            f.c = svf_coefs(g, k);
        }
        FilterType::CombDist => {
            f.comb_d = (fs / fc.max(30.0)).clamp(2.0, (comb_len - 3) as f32);
            f.comb_g = res.min(0.99) * 0.99;
        }
        FilterType::Peak => {
            f.kc = 1.1;
            f.c = svf_coefs(g, f.kc);
            f.gain = 10f32.powf(res * 18.0 / 20.0);
        }
        FilterType::LowShelf | FilterType::HighShelf => {
            f.kc = 1.4;
            f.c = svf_coefs(g, f.kc);
            f.gain = 10f32.powf(res * 18.0 / 20.0);
        }
        FilterType::CombPlus | FilterType::CombMinus => {
            f.comb_d = (fs / fc.max(30.0)).clamp(2.0, (comb_len - 3) as f32);
            let sgn = if ty == FilterType::CombPlus { 1.0 } else { -1.0 };
            f.comb_g = sgn * res.min(0.97) * 0.97;
        }
        FilterType::PhaserF => {
            f.pn = 6;
            for i in 0..6 {
                let fi = (fc * 2f32.powf((i as f32 - 2.5) * 0.3)).clamp(20.0, 0.45 * fs);
                let t = (PI * fi / fs).tan();
                f.pa[i] = (t - 1.0) / (t + 1.0);
            }
            f.pfb = res * 0.9;
        }
        FilterType::Custom => {}
        FilterType::Formant => {
            const V: [[f32; 3]; 5] = [[800.0, 1200.0, 2500.0], [400.0, 2000.0, 2600.0], [300.0, 2300.0, 3000.0], [500.0, 900.0, 2500.0], [350.0, 600.0, 2400.0]];
            let t = ((fc / 20.0).ln() / 1000f32.ln()).clamp(0.0, 0.9999) * 4.0;
            let i = t as usize;
            let fr = t - i as f32;
            let kq = 0.06 + (1.0 - res) * 0.5;
            let w = [1.0, 0.6, 0.35];
            for j in 0..3 {
                let fj = (V[i][j] + (V[i + 1][j] - V[i][j]) * fr).min(0.45 * fs);
                f.form[j] = (svf_coefs((PI * fj / fs).tan(), kq), kq, w[j]);
            }
        }
        _ => {}
    }
    f
}

#[inline]
fn svf_tick(st: &mut [f32; 2], x: f32, c: &[f32; 3]) -> (f32, f32, f32) {
    // returns (v1 = band-ish, v2 = low)
    let v3 = x - st[1];
    let v1 = c[0] * st[0] + c[1] * v3;
    let v2 = st[1] + c[1] * st[0] + c[2] * v3;
    st[0] = 2.0 * v1 - st[0];
    st[1] = 2.0 * v2 - st[1];
    (v1, v2, 0.0)
}

#[inline]
fn run_filter(f: &Fc, st: &mut Fst, ch: usize, x: f32) -> f32 {
    match f.ty {
        FilterType::Lp12 | FilterType::Lp24 | FilterType::Hp12 | FilterType::Hp24 | FilterType::Band | FilterType::Notch => {
            let (band, low, _) = svf_tick(&mut st.svf[ch][0], x, &f.a);
            let high = x - f.k1 * band - low;
            let mut y = match f.ty {
                FilterType::Lp12 | FilterType::Lp24 => low,
                FilterType::Hp12 | FilterType::Hp24 => high,
                FilterType::Band => band * f.k1,
                _ => low + high,
            };
            if matches!(f.ty, FilterType::Lp24 | FilterType::Hp24) {
                let (w1, w2, _) = svf_tick(&mut st.svf[ch][1], y, &f.b);
                y = if f.ty == FilterType::Lp24 { w2 } else { y - f.k2 * w1 - w2 };
            }
            y
        }
        FilterType::Lp6 => {
            st.op[ch] += f.g1 * (x - st.op[ch]);
            st.op[ch]
        }
        FilterType::Hp6 => {
            st.op[ch] += f.g1 * (x - st.op[ch]);
            x - st.op[ch]
        }
        FilterType::Lp18 => {
            let l = &mut st.lad[ch];
            let mut out = 0.0;
            for _ in 0..2 {
                let inp = (x - f.kl * l[2]).tanh();
                let mut u = inp;
                for s in 0..3 {
                    l[s] += f.gl * (u - l[s]);
                    u = l[s];
                }
                out = l[2];
            }
            out * (1.0 + f.kl * 0.5)
        }
        FilterType::Acid => {
            let l = &mut st.lad[ch];
            let mut out = 0.0;
            for _ in 0..2 {
                // feedback through a one-pole high-pass (state in `op`)
                st.op[ch] += f.g1 * (l[3] - st.op[ch]);
                let fb = l[3] - st.op[ch];
                // asymmetric input stage
                let v = x * 1.4 - f.kl * fb;
                let inp = if v > 0.0 { v.tanh() } else { (v * 0.8).tanh() * 1.25 };
                let mut u = inp;
                for s in 0..4 {
                    l[s] += f.gl * (u - l[s]);
                    u = l[s];
                }
                out = l[3];
            }
            out * (1.0 + f.kl * 0.2)
        }
        FilterType::Ms20 => {
            let s0 = &mut st.svf[ch][0];
            let (_, low, _) = svf_tick(s0, x, &f.c);
            // saturating integrators: loud, screaming but bounded resonance
            s0[0] = 1.6 * (s0[0] / 1.6).tanh();
            s0[1] = 1.6 * (s0[1] / 1.6).tanh();
            low
        }
        FilterType::Band24 => {
            let (b1, _, _) = svf_tick(&mut st.svf[ch][0], x, &f.a);
            let (b2, _, _) = svf_tick(&mut st.svf[ch][1], b1 * f.k1, &f.a);
            b2 * f.k1
        }
        FilterType::CombDist => {
            let n = st.comb[ch].len();
            let rp = st.cw as f32 - f.comb_d;
            let rp = if rp < 0.0 { rp + n as f32 } else { rp };
            let i = rp as usize % n;
            let fr = rp - rp.floor();
            let d = st.comb[ch][i] + (st.comb[ch][(i + 1) % n] - st.comb[ch][i]) * fr;
            // the repeats are driven into saturation: a growling, metallic comb
            let y = x + f.comb_g * (1.8 * d).tanh() * 0.75;
            st.comb[ch][st.cw] = y.clamp(-4.0, 4.0);
            y * 0.6
        }
        FilterType::Ladder => {
            let l = &mut st.lad[ch];
            let mut out = 0.0;
            for _ in 0..2 {
                let inp = (x * 1.2 - f.kl * l[3]).tanh();
                let mut u = inp;
                for s in 0..4 {
                    l[s] += f.gl * (u.tanh() - l[s].tanh());
                    u = l[s];
                }
                out = l[3];
            }
            out * (1.0 + f.kl * 0.3)
        }
        FilterType::Peak => {
            let (band, _, _) = svf_tick(&mut st.svf[ch][0], x, &f.c);
            x + (f.gain - 1.0) * f.kc * band
        }
        FilterType::LowShelf => {
            let (_, low, _) = svf_tick(&mut st.svf[ch][0], x, &f.c);
            x + (f.gain - 1.0) * low
        }
        FilterType::HighShelf => {
            let (band, low, _) = svf_tick(&mut st.svf[ch][0], x, &f.c);
            let high = x - f.kc * band - low;
            x + (f.gain - 1.0) * high
        }
        FilterType::CombPlus | FilterType::CombMinus => {
            let n = st.comb[ch].len();
            let rp = st.cw as f32 - f.comb_d;
            let rp = if rp < 0.0 { rp + n as f32 } else { rp };
            let i = rp as usize % n;
            let fr = rp - rp.floor();
            let d = st.comb[ch][i] + (st.comb[ch][(i + 1) % n] - st.comb[ch][i]) * fr;
            let y = x + f.comb_g * d;
            st.comb[ch][st.cw] = y;
            y / (1.0 + f.comb_g.abs() * 0.6)
        }
        FilterType::PhaserF => {
            let mut s = x + f.pfb * st.phy[ch];
            for i in 0..f.pn {
                let z = st.pha[ch][i];
                let v = s - f.pa[i] * z;
                let y = f.pa[i] * v + z;
                st.pha[ch][i] = v;
                s = y;
            }
            st.phy[ch] = s;
            (x + s) * 0.5
        }
        FilterType::Custom => {
            let mut y = x;
            for i in 0..f.cn {
                let c = &f.cc[i];
                let s = &mut st.cus[ch][i];
                let o = c.b0 * y + s[0];
                s[0] = c.b1 * y - c.a1 * o + s[1];
                s[1] = c.b2 * y - c.a2 * o;
                y = o;
            }
            y.clamp(-16.0, 16.0)
        }
        FilterType::Formant => {
            let mut y = 0.0;
            for j in 0..3 {
                let (c, k, w) = (&f.form[j].0, f.form[j].1, f.form[j].2);
                let (band, _, _) = svf_tick(&mut st.frm[ch][j], x, c);
                y += band * k * w * 3.0;
            }
            y
        }
    }
}

/// Bipolar sources are mapped to 0..1 when a slot is unipolar or used as scaler.
pub fn src_bipolar(s: ModSrc) -> bool {
    matches!(s, ModSrc::Lfo1 | ModSrc::Lfo2 | ModSrc::Lfo3 | ModSrc::Lfo4 | ModSrc::Lfo5 | ModSrc::Lfo6 | ModSrc::Lfo7 | ModSrc::Lfo8 | ModSrc::Random | ModSrc::Key | ModSrc::Bend | ModSrc::OscA | ModSrc::OscB | ModSrc::OscC | ModSrc::ClipLane | ModSrc::Filt1 | ModSrc::Filt2)
}

/// Value of one matrix slot (curve, polarity, amount and aux scaling applied).
#[inline]
/// Sources that move every sample (the envelopes), as opposed to the per-block ones.
fn env_src(s: ModSrc) -> bool {
    matches!(s, ModSrc::Env1 | ModSrc::Env2 | ModSrc::Env3 | ModSrc::Env4)
}

/// Index of the macro a matrix slot modulates, if it modulates one.
fn macro_dst(sl: &SlotP) -> Option<usize> {
    let k = (sl.dst as usize).checked_sub(ModDst::Mac1 as usize)?;
    (k < NMAC && sl.src != ModSrc::None && sl.amount != 0.0).then_some(k)
}

pub fn slot_value(sl: &SlotP, src: impl Fn(ModSrc) -> f32) -> f32 {
    let mut x = src(sl.src);
    if sl.uni && src_bipolar(sl.src) {
        x = 0.5 + 0.5 * x;
    }
    if sl.curve != 0.0 {
        x = x.signum() * x.abs().powf(2f32.powf(sl.curve * 2.0));
    }
    let mut val = x * sl.amount;
    if sl.aux != ModSrc::None {
        let a = src(sl.aux);
        val *= if src_bipolar(sl.aux) { 0.5 + 0.5 * a } else { a };
    }
    val
}

/// 4-point Hermite interpolation of a sample buffer at fractional position `pos`.
#[inline]
fn hermite_read(d: &[f32], pos: f64) -> f32 {
    let n = d.len();
    let i = pos as usize;
    let f = (pos - i as f64) as f32;
    let g = |k: isize| d[((i as isize + k).clamp(0, n as isize - 1)) as usize];
    let (ym, y0, y1, y2) = (g(-1), g(0), g(1), g(2));
    let c1 = 0.5 * (y1 - ym);
    let c2 = ym - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - ym) + 1.5 * (y0 - y1);
    ((c3 * f + c2) * f + c1) * f + y0
}

/// Is a note inside a MAP row, and by how many semitones it is folded into it.
fn map_note(m: (u8, u8, u8, u8, bool, bool), note: u8, vel: f32) -> (bool, f32) {
    let (lo, hi, vlo, vhi, fold, _) = m;
    let v = (vel * 127.0).round() as u8;
    if v < vlo || v > vhi {
        return (false, 0.0);
    }
    if note >= lo && note <= hi {
        return (true, 0.0);
    }
    if !fold {
        return (false, 0.0);
    }
    let mut n = note as i32;
    while n < lo as i32 {
        n += 12;
    }
    while n > hi as i32 {
        n -= 12;
    }
    if n < lo as i32 {
        return (false, 0.0); // the range is narrower than an octave and misses this pitch class
    }
    (true, (n - note as i32) as f32)
}

/// The VELO curve: 0 = straight, positive = rises early.
pub fn shape_unit(x: f32, curve: f32) -> f32 {
    if curve == 0.0 {
        x
    } else {
        x.clamp(0.0, 1.0).powf(2f32.powf(-curve * 3.0))
    }
}

fn apply_map(p: &Patch, v: &mut Voice) {
    v.muted = 0;
    v.modonly = 0;
    for row in 0..5 {
        let (on, fold) = map_note(p.map[row], v.note, v.vel);
        if !on {
            v.muted |= 1 << row;
            if p.map[row].5 {
                v.modonly |= 1 << row;
            }
        }
        v.fold[row] = fold;
    }
}

fn chaos_kind(sh: LfoShape) -> Option<i8> {
    match sh {
        LfoShape::Lorenz => Some(0),
        LfoShape::Rossler => Some(1),
        _ => None,
    }
}

fn render_voice(p: &Patch, v: &mut Voice, c: &Ctx, out_l: &mut [f32], out_r: &mut [f32], sends: &mut [[f32; K]; 4]) {
    let m = out_l.len();
    let fs = c.fs;
    let tail_inc = 1.0 / (XFADE_S * fs);
    // glide
    if p.porta_curve != 0.0 && p.glide_ms > 0.6 {
        // a curved glide runs for a set time from where it started to the target
        if v.gto != v.tfreq {
            v.gfrom = v.freq;
            v.gto = v.tfreq;
            v.gpos = 0.0;
        }
        v.gpos = (v.gpos + m as f32 / (fs * p.glide_ms * 0.001 * v.gscale)).min(1.0);
        v.freq = if v.gpos >= 1.0 || v.gfrom <= 0.0 { v.tfreq } else { v.gfrom * (v.tfreq / v.gfrom).powf(shape_unit(v.gpos, p.porta_curve)) };
    } else if v.gscale != 1.0 {
        v.freq += (v.tfreq - v.freq) * (1.0 - (1.0 - c.glide_coef).powf(1.0 / v.gscale));
    } else {
        v.freq += (v.tfreq - v.freq) * c.glide_coef;
    }
    v.t += m as f32 / fs;
    // the pitch that sounds, in semitones from C4: glide, master tune and tuning included
    let key_st = 12.0 * (v.freq * c.tune / (p.a4 * 0.594_603_6)).max(1e-6).log2();
    // what follows the keyboard (filter key tracking) also follows the pitch wheel
    let track_st = key_st + c.bend;

    // ---- modulation sources
    let mut lfo = [0.0f32; NLFO];
    for i in 0..NLFO {
        let raw = if p.lfo[i].trig && !p.lfo[i].host {
            let lp = &p.lfo[i];
            let rate = if lp.sync { c.bpm.max(20.0) / 60.0 / lp.div.beats() } else { lp.rate };
            if v.t < lp.delay_s {
                0.0
            } else {
                let t = v.t - lp.delay_s;
                let mut ph = t as f64 * rate as f64;
                if lp.oneshot {
                    ph = ph.min(0.9999);
                }
                let x = if let Some(k) = chaos_kind(lp.shape) {
                    let ch = &mut v.chaos[i];
                    ch.ensure(k, v.seed.wrapping_add(i as u32 * 131));
                    if !lp.oneshot || ch.cyc < 1.0 {
                        ch.advance(rate as f64 * m as f64 / fs as f64);
                    }
                    ch.out()
                } else {
                    lfo_eval_c(lp.shape, ph + lp.phase0 as f64, v.seed, p.lfo_curve[i].as_deref())
                };
                if lp.rise_s > 0.0 {
                    x * (t / lp.rise_s).min(1.0)
                } else {
                    x
                }
            }
        } else {
            // free-running: the shared LFO, but DELAY and RISE still fade it in for each new note
            // (a delayed vibrato works without TRIG as well)
            let lp = &p.lfo[i];
            if v.t < lp.delay_s {
                0.0
            } else if lp.rise_s > 0.0 {
                c.glfo[i] * ((v.t - lp.delay_s) / lp.rise_s).min(1.0)
            } else {
                c.glfo[i]
            }
        };
        let sm = p.lfo[i].smooth;
        // free-running LFOs are already smoothed once in process_inner (c.glfo)
        lfo[i] = if sm > 0.001 && p.lfo[i].trig {
            let alpha = (1.0 - sm).powi(3) + 0.0008;
            v.lfo_s[i] += (raw - v.lfo_s[i]) * alpha.min(1.0);
            v.lfo_s[i]
        } else {
            v.lfo_s[i] = raw;
            raw
        };
    }
    v.last_lfo = lfo;
    let src_with = |s: ModSrc, v: &Voice, mac: &[f32; NMAC]| -> f32 {
        match s {
            ModSrc::None => 0.0,
            ModSrc::Env2 => v.env[1].out,
            ModSrc::Env3 => v.env[2].out,
            ModSrc::Lfo1 => lfo[0],
            ModSrc::Lfo2 => lfo[1],
            ModSrc::Lfo3 => lfo[2],
            ModSrc::Lfo4 => lfo[3],
            ModSrc::Lfo5 => lfo[4],
            ModSrc::Lfo6 => lfo[5],
            ModSrc::Lfo7 => lfo[6],
            ModSrc::Lfo8 => lfo[7],
            ModSrc::Env4 => v.env[3].out,
            ModSrc::Macro5 => mac[4],
            ModSrc::Macro6 => mac[5],
            ModSrc::Macro7 => mac[6],
            ModSrc::Macro8 => mac[7],
            ModSrc::Vel => shape_unit(v.vel, p.velo_curve),
            ModSrc::Key => shape_unit(((v.note as f32 - 60.0) / 60.0).clamp(-1.0, 1.0) * 0.5 + 0.5, p.note_curve) * 2.0 - 1.0,
            ModSrc::ModWheel => c.modwheel,
            ModSrc::Aftertouch => c.aftertouch,
            ModSrc::Random => v.rnd_val,
            ModSrc::Macro1 => mac[0],
            ModSrc::Macro2 => mac[1],
            ModSrc::Macro3 => mac[2],
            ModSrc::Macro4 => mac[3],
            ModSrc::Env1 => v.env[0].out,
            ModSrc::Bend => (c.bend / p.bend.max(1.0)).clamp(-1.0, 1.0),
            ModSrc::OscA => v.prev[0].clamp(-1.0, 1.0),
            ModSrc::OscB => v.prev[1].clamp(-1.0, 1.0),
            ModSrc::OscC => v.prev[2].clamp(-1.0, 1.0),
            ModSrc::ClipLane => c.lane,
            ModSrc::Filt1 => v.fprev[0].clamp(-1.0, 1.0),
            ModSrc::Filt2 => v.fprev[1].clamp(-1.0, 1.0),
        }
    };
    // first the slots that move a macro (they see the knobs as set), then everything else
    let mut mac = p.macros;
    for sl in p.slots.iter() {
        if let Some(k) = macro_dst(sl) {
            mac[k] = (mac[k] + slot_value(sl, |s| src_with(s, v, &p.macros))).clamp(0.0, 1.0);
        }
    }
    v.mac = mac;
    let src = |s: ModSrc, v: &Voice| src_with(s, v, &mac);
    let mut md = [0.0f32; DSTS];
    for sl in p.slots.iter() {
        if sl.src != ModSrc::None && sl.dst != ModDst::None && sl.amount != 0.0 {
            md[sl.dst as usize] += slot_value(sl, |s| src(s, v));
        }
    }

    // ---- oversampling: only wavetable oscillators with an active warp need it (FM, sync, fold ...)
    let mut os_needed = false;
    let mut os_heavy = false;
    for op in p.osc.iter() {
        if op.on && op.mode == OscMode::Wavetable && (op.wmode != WarpMode::Off || op.wmode2 != WarpMode::Off) {
            os_needed = true;
            let fmish = |m: WarpMode| matches!(m, WarpMode::Fm | WarpMode::SelfFm | WarpMode::Sync | WarpMode::Am | WarpMode::Rm | WarpMode::SelfAm | WarpMode::SelfRm);
            if fmish(op.wmode) || fmish(op.wmode2) {
                os_heavy = true;
            }
        }
    }
    use crate::params::OscQuality as Oq;
    let kos: usize = match p.quality {
        Oq::X1 => 1,
        Oq::X2 => if os_needed { 2 } else { 1 },
        Oq::X4 => if os_needed { 4 } else { 1 },
        Oq::X8 => if os_needed { 8 } else { 1 },
        Oq::Auto => if !os_needed { 1 } else if os_heavy { 4 } else { 2 },
    };
    // ---- oscillators set-up
    let mut run = [OscRun::off(), OscRun::off(), OscRun::off()];
    for o in 0..3 {
        let op = &p.osc[o];
        if !op.on || v.muted & !v.modonly & (2 << o) != 0 {
            continue;
        }
        let (pos_i, lvl_i, pit_i, wrp_i, pan_i, bl_i) = [(1, 3, 5, 7, 17, 19), (2, 4, 6, 8, 18, 20), (37, 38, 39, 40, 41, 42)][o];
        let tune_st = match op.tmode {
            crate::params::OscTune::Semitone => op.semi as f32,
            crate::params::OscTune::Harmonic => 12.0 * (op.harm.max(1) as f32).log2(),
            crate::params::OscTune::Ratio => 12.0 * op.ratio.max(0.01).log2(),
            crate::params::OscTune::Step => p.scale.step_offset(v.note, p.scale_root, op.semi) as f32,
        };
        let semis = (op.oct * 12) as f32 + tune_st + op.fine * 0.01 + md[pit_i] * 24.0 + c.bend + v.fold[o + 1];
        let base = v.freq * c.tune * 2f32.powf(semis / 12.0);
        let r = &mut run[o];
        r.on = true;
        let smp_len = if op.mode == OscMode::Multisample { v.msel[o].as_ref().map_or(0, |x| x.data.len()) } else if op.mode == OscMode::Sample || op.mode == OscMode::Granular { op.sample.as_ref().map_or(0, |x| x.data.len()) } else { 0 };
        if op.mode == OscMode::Granular && smp_len >= 16 {
            r.grn = true;
            let len = smp_len as f32;
            r.g_pos = (op.s_start + md[pos_i]).clamp(0.0, 1.0) * len;
            r.g_len = ((op.g_size + md[wrp_i] * 400.0).clamp(5.0, 500.0) * 0.001 * fs).max(32.0);
            let dens = (op.g_dens * (1.0 + md[[23, 24, 43][o]] * 4.0)).clamp(1.0, 256.0);
            r.g_rate = dens / fs;
            let gm = ModDst::AGScan as usize + o * GRAIN_DSTS;
            r.g_spray = (op.g_spray + md[gm + 1]).clamp(0.0, 1.0);
            r.g_scan = (op.g_scan + md[gm] * 2.0).clamp(-2.0, 2.0);
            r.g_pitch = (op.g_pitch + md[gm + 2] * 24.0).clamp(-24.0, 24.0);
            r.g_win = (op.g_win + md[gm + 3]).clamp(0.0, 1.0);
            r.g_skew = (op.g_skew + md[gm + 4]).clamp(-1.0, 1.0);
            r.g_prand = (op.g_prand + md[gm + 5]).clamp(0.0, 1.0);
            r.g_width = (op.g_width + md[gm + 6]).clamp(0.0, 1.0);
            r.g_rev = op.g_rev;
            r.g_jit = op.g_jit;
            let overlap = (dens * r.g_len / fs).max(1.0);
            // other window shapes carry more or less energy than the bell: keep the level
            let (w, k) = (r.g_win, r.g_skew);
            let energy = if w < 0.999 { (0..32).map(|i| grain_window((i as f32 + 0.5) / 32.0, w, k).powi(2)).sum::<f32>() / 32.0 } else { 0.375 };
            // unison voices share the grains, so each one carries the gain of its whole share
            r.g_norm = 1.0 / overlap.sqrt() * (0.375 / energy.max(0.05)).sqrt() * (op.uni.max(1) as f32).sqrt();
            r.n = 1;
        } else if op.mode == OscMode::Sample || op.mode == OscMode::Multisample {
            if smp_len < 16 {
                r.on = false;
                continue;
            }
            r.smp = true;
            let len = smp_len as f32;
            let slice = if op.mode == OscMode::Sample { v.slice[o] } else { None };
            let (a, b) = match slice {
                Some((from, to)) => (from * len, to * len),
                None => ((op.s_start + md[pos_i]).clamp(0.0, 1.0) * len, (op.s_end + md[wrp_i]).clamp(0.0, 1.0) * len),
            };
            r.s0 = a.min(len - 9.0);
            r.s1 = b.max(r.s0 + 8.0).min(len - 1.0);
            r.sloop = op.s_loop;
            // a slice loops as a whole; otherwise the loop points apply (kept inside start..end)
            let lm = ModDst::ALStart as usize + o * 2;
            let (la, lb) = if slice.is_some() { (r.s0, r.s1) } else { ((op.s_lstart + md[lm]).clamp(0.0, 1.0) * len, (op.s_lend + md[lm + 1]).clamp(0.0, 1.0) * len) };
            r.l0 = la.max(r.s0).min(r.s1 - 8.0);
            r.l1 = lb.min(r.s1).max(r.l0 + 8.0);
            r.sxf = (op.s_xfade + md[[23, 24, 43][o]]).clamp(0.0, 1.0) * 0.5 * (r.l1 - r.l0);
        }
        r.pos = (op.pos + md[pos_i]).clamp(0.0, 1.0);
        let (f0, ff) = op.tbl.frames_at(r.pos);
        r.f0 = f0;
        r.ff = ff;
        r.wmode = op.wmode;
        r.warp = (op.warp + md[wrp_i]).clamp(0.0, 1.0);
        r.wmode2 = op.wmode2;
        r.warp2 = (op.warp2 + md[[23, 24, 43][o]]).clamp(0.0, 1.0);
        let spectral = op.mode == OscMode::Spectral;
        let n = if spectral { 1 } else { op.uni };
        r.n = n;
        let det = (op.detune + md[12]).clamp(0.0, 1.0);
        let cents_max = det.powf(1.5) * 100.0;
        let level = (op.level + md[lvl_i]).clamp(0.0, 1.0);
        let pan = (op.pan + md[13] + md[pan_i]).clamp(-1.0, 1.0);
        let blend = (op.blend + md[bl_i]).clamp(0.0, 1.0);
        let (pl, pr) = ((1.0 - pan.max(0.0)), (1.0 + pan.min(0.0)));
        let mut wsum = 0.0;
        let mut ws = [0.0f32; MAX_UNI];
        let mut fmax = base;
        for j in 0..n {
            let off = uni_offset(op.umode, j, n, v.seed);
            let mut f = base * 2f32.powf(off * cents_max / 1200.0);
            if op.umode == UniMode::Stack {
                f = base * 2f32.powf((STACK_ST[j % 16] + off * cents_max / 100.0) / 12.0);
            }
            fmax = fmax.max(f);
            r.inc[j] = if r.smp || r.grn { (f / 261.6256 * 2f32.powf(-(op.s_root + v.mroot[o]) / 12.0) * crate::sample::SAMPLE_RATE as f32 / fs).clamp(0.0, 16.0) } else { (f / fs).clamp(0.0, 0.49) };
            let lin = if n == 1 { 0.0 } else { j as f32 / (n - 1) as f32 * 2.0 - 1.0 };
            let w = 1.0 - (1.0 - blend) * 0.75 * lin.abs();
            ws[j] = w;
            wsum += w * w;
            let ang = (1.0 + lin * op.spread) * 0.25 * PI;
            r.gl[j] = ang.cos() * std::f32::consts::SQRT_2 * pl;
            r.gr[j] = ang.sin() * std::f32::consts::SQRT_2 * pr;
        }
        let norm = level / wsum.sqrt().max(1e-3);
        // wide unison keeps its average level; one voice stays at unity
        let mnorm = 1.0 / wsum.sqrt().max(1e-3);
        for j in 0..n {
            let g = ws[j] * norm;
            r.gl[j] *= g;
            r.gr[j] *= g;
            r.mg[j] = ws[j] * mnorm;
        }
        if spectral {
            r.spec = true;
            let (mut a, mut b) = ([0.0f32; SH], [0.0f32; SH]);
            op.tbl.spectral_at(r.f0, r.ff, &mut a, &mut b);
            let inc0 = r.inc[0];
            let tilt = op.sp_tilt.clamp(-1.0, 1.0);
            let shift = op.sp_shift.clamp(0.0, 1.0);
            let eo = op.sp_eo.clamp(-1.0, 1.0);
            let (mut p0, mut p1) = (0.0f32, 0.0f32);
            let mut kn = 0usize;
            for k in 0..SH {
                let kf = (k + 1) as f32;
                let keff = kf * (1.0 + shift * 0.03 * (kf - 1.0));
                let dk = inc0 * keff;
                p0 += a[k] * a[k] + b[k] * b[k];
                if dk >= 0.45 {
                    r.sa[k] = 0.0;
                    r.sb[k] = 0.0;
                    r.sdk[k] = dk;
                    continue;
                }
                let odd = k % 2 == 0;
                let g = kf.powf(tilt * 1.2) * if odd { 1.0 + eo.min(0.0) } else { 1.0 - eo.max(0.0) };
                let g = g.max(0.0);
                r.sa[k] = a[k] * g;
                r.sb[k] = b[k] * g;
                r.sdk[k] = dk;
                p1 += r.sa[k] * r.sa[k] + r.sb[k] * r.sb[k];
                kn = k + 1;
            }
            r.kn = kn;
            // keep the loudness when the spectrum is reshaped
            let gain = if p1 > 1e-12 { (p0 / p1).sqrt().clamp(0.0, 8.0) } else { 0.0 };
            for k in 0..kn {
                r.sa[k] *= gain;
                r.sb[k] *= gain;
            }
        }
        if !r.smp && !r.grn && !r.spec {
            r.mip = op.tbl.mip_for(fmax * warp_bandwidth(r.wmode, r.warp) * warp_bandwidth(r.wmode2, r.warp2), fs * kos as f32);
        }
    }

    // ---- sub / noise / filter set-up
    let sub_level = if v.muted & 1 != 0 { 0.0 } else { (p.sub_level + md[15]).clamp(0.0, 1.0) };
    let noise_level = if p.noise_type == NoiseType::None || v.muted & 16 != 0 { 0.0 } else { (p.noise + md[16]).clamp(0.0, 1.0) };
    let sub_inc = v.freq * c.tune * 2f32.powf((p.sub_oct * 12) as f32 / 12.0 + (c.bend + v.fold[0]) / 12.0) / fs;
    let sub_inc = sub_inc.clamp(0.0, 0.49);
    let comb_len = v.fl[0].comb[0].len();
    let mut fcs: [Option<FilRun>; 2] = [None, None];
    // an envelope on the cutoff (a filter "snap") would move in 16-sample stair steps and buzz:
    // such cutoffs are worked out again every few samples from the envelopes' current values
    let mut sweep: [Option<(f32, f32, f32)>; 2] = [None, None]; // (cutoff without the slots, res, last md)
    for fi in 0..2 {
        let fp = &p.fl[fi];
        if !fp.on {
            continue;
        }
        let (i_cut, i_res, i_drv, i_mix) = if fi == 0 { (9, 10, 11, 22) } else { (44, 45, 46, 47) };
        let drive = (fp.drive + md[i_drv]).clamp(0.0, 1.0);
        let res = (fp.res + md[i_res]).clamp(0.0, 1.0);
        let mix = (fp.mix + md[i_mix]).clamp(0.0, 1.0);
        let shift = 2f32.powf(md[i_cut] * 6.0 + fp.keytrack * track_st / 12.0);
        let fc = (fp.cutoff * shift).clamp(20.0, (0.45 * fs).min(20000.0));
        if fp.ty != FilterType::Custom && m > SWEEP_STEP && p.slots.iter().any(|sl| sl.dst as usize == i_cut && sl.amount != 0.0 && (env_src(sl.src) || env_src(sl.aux))) {
            sweep[fi] = Some((fp.cutoff * 2f32.powf(fp.keytrack * track_st / 12.0), res, md[i_cut]));
        }
        let mut co = filter_coefs(fp.ty, fc, res, fs, comb_len);
        if fp.ty == FilterType::Custom {
            let (i_pg, i_pq) = if fi == 0 { (60, 61) } else { (62, 63) };
            let (dg, qm) = (md[i_pg] * 24.0, 2f32.powf(md[i_pq] * 3.0));
            for b in fp.cb.iter().filter(|b| b.on) {
                co.cc[co.cn] = cband_coef_m(b, shift, dg, qm, fs);
                co.cn += 1;
            }
        }
        let gd = 1.0 + drive * 8.0;
        fcs[fi] = Some(FilRun { co, drive, mix, gd, dcomp: gd.sqrt() });
    }
    let vol = (1.0 + md[14]).clamp(0.0, 2.0);
    let vg = (0.25 + 0.75 * v.vel) * vol;
    // the volume destination moves per block too: ramp it across the block
    let vg0 = if v.lvg >= 0.0 { v.lvg } else { vg };
    v.lvg = vg;
    let vg_step = (vg - vg0) / m as f32;
    let sub_pan = (p.sub_pan + md[13]).clamp(-1.0, 1.0);
    let (sub_l, sub_r) = (1.0 - sub_pan.max(0.0), 1.0 + sub_pan.min(0.0));
    // noise pitch: PITCH knob + matrix + pitch bend (+ the played pitch with KEY, glide and
    // tuning included); a sample file plays at that rate, the generated colours run that much faster
    let nz_st = p.noise_pitch + md[21] * 24.0 + c.bend + if p.noise_key { key_st } else { 0.0 };
    let nz_rate = if p.noise_type == NoiseType::Sample {
        2f32.powf(nz_st / 12.0) * crate::sample::SAMPLE_RATE as f32 / fs
    } else {
        2f32.powf(nz_st.clamp(-96.0, 48.0) / 12.0)
    };

    // spectral oscillators: one rotating phasor per partial, re-seeded from exact phases every block
    let mut rc = [[0.0f32; SH]; 3];
    let mut rs_ = [[0.0f32; SH]; 3];
    let mut cc = [[0.0f32; SH]; 3];
    let mut cs = [[0.0f32; SH]; 3];
    for o in 0..3 {
        let r = &run[o];
        if r.on && r.spec {
            for k in 0..r.kn {
                let (sn, cn) = (std::f32::consts::TAU * v.sph[o][k]).sin_cos();
                cs[o][k] = sn;
                cc[o][k] = cn;
                let (sd, cd) = (std::f32::consts::TAU * r.sdk[k]).sin_cos();
                rs_[o][k] = sd;
                rc[o][k] = cd;
                v.sph[o][k] = (v.sph[o][k] + m as f32 * r.sdk[k]).fract();
            }
        }
    }
    // ---- FM routing and oversampling set-up for the wavetable oscillators
    #[derive(Clone, Copy, PartialEq)]
    enum FmSel {
        None,
        Osc(usize),
        Sub,
        Noise,
    }
    let is_wt = [0, 1, 2].map(|o| run[o].on && !run[o].spec && !run[o].grn && !run[o].smp);
    // every warp slot has its own FM / AM / RM source (FM from B on slot 1 and AM from C on slot 2 work together)
    let mut fm_sel = [[FmSel::None; 2]; 3];
    for o in 0..3 {
        use crate::params::FmSrc;
        for (k, src) in [p.osc[o].fm_src, p.osc[o].fm_src2].into_iter().enumerate() {
            let s = match src {
                FmSrc::Auto => FmSel::Osc([1, 0, 1][o]),
                FmSrc::A => FmSel::Osc(0),
                FmSrc::B => FmSel::Osc(1),
                FmSrc::C => FmSel::Osc(2),
                FmSrc::Sub => FmSel::Sub,
                FmSrc::Noise => FmSel::Noise,
            };
            fm_sel[o][k] = if s == FmSel::Osc(o) { FmSel::None } else { s };
        }
    }
    // a modulator is rendered before the oscillator it modulates (no one-sample delay), when the routing allows it
    let mut order = [0usize; 3];
    {
        let mut done = [false; 3];
        let mut n = 0;
        for _ in 0..3 {
            for o in 0..3 {
                let dep_open = fm_sel[o].iter().any(|s| matches!(s, FmSel::Osc(i) if is_wt[*i] && !done[*i]));
                if !done[o] && !dep_open {
                    order[n] = o;
                    n += 1;
                    done[o] = true;
                }
            }
        }
        for o in 0..3 {
            if !done[o] {
                order[n] = o;
                n += 1;
            }
        }
    }
    // a source muted by OSC MAPPING modulates only when WARP is set for it
    let gone = v.muted & !v.modonly;
    let need_sub_fm = (0..3).any(|o| is_wt[o] && fm_sel[o].contains(&FmSel::Sub) && p.sub_on && gone & 1 == 0);
    let need_nz_fm = (0..3).any(|o| is_wt[o] && fm_sel[o].contains(&FmSel::Noise) && gone & 16 == 0);
    let inc_k = 1.0 / kos as f32;
    let taps: &[f32] = if kos > 1 { dec_taps(kos) } else { &[] };
    let cubic = p.quality != Oq::X1;
    for s in 0..m {
        // oscillators
        let mut sig = [[0.0f32; 2]; 3]; // [osc][ch]
        let mut msig = [0.0f32; 3]; // what each oscillator offers as a modulator (before level / pan)
        for o in 0..3 {
            let r = &run[o];
            if !r.on {
                continue;
            }
            if r.spec {
                let mut x = 0.0f32;
                for k in 0..r.kn {
                    let (c, sn) = (cc[o][k], cs[o][k]);
                    x += r.sa[k] * c + r.sb[k] * sn;
                    cc[o][k] = c * rc[o][k] - sn * rs_[o][k];
                    cs[o][k] = sn * rc[o][k] + c * rs_[o][k];
                }
                v.ph[o][0] = (v.ph[o][0] + r.inc[0]).fract();
                sig[o] = [x * r.gl[0], x * r.gr[0]];
                msig[o] = (x * r.mg[0]).clamp(-1.0, 1.0);
                continue;
            }
            if r.grn {
                let hold = v.msel[o].clone();
                let data = match &hold {
                    Some(a) if p.osc[o].mode == OscMode::Multisample => &a.data,
                    _ => &p.osc[o].sample.as_ref().unwrap().data,
                };
                let n = data.len() as f32;
                v.gtimer[o] += r.g_rate;
                // the SCAN playhead moves at `g_scan` times the speed of the recording
                v.gscan[o] = (v.gscan[o] + (r.g_scan * crate::sample::SAMPLE_RATE as f32 / fs) as f64).rem_euclid(n as f64);
                while v.gtimer[o] >= v.ggap[o] {
                    v.gtimer[o] -= v.ggap[o];
                    let rn = grain_rnd(&mut v.rnd) * 2.0 - 1.0;
                    if let Some(g) = v.grains[o].iter_mut().find(|g| g.len <= 0.0) {
                        let base = r.g_pos as f64 + v.gscan[o] + (rn * r.g_spray * 0.5 * n) as f64;
                        g.pos = base.rem_euclid((n - 2.0) as f64);
                        g.age = 0.0;
                        g.len = r.g_len;
                        // extra random numbers are drawn only for the controls that are in use
                        v.gcount[o] = v.gcount[o].wrapping_add(1);
                        let j = v.gcount[o] as usize % r.n.max(1);
                        g.uni = j as u8;
                        let mut st = r.g_pitch;
                        if r.g_prand > 0.0 {
                            st += (grain_rnd(&mut v.rnd) * 2.0 - 1.0) * r.g_prand * 12.0;
                        }
                        g.inc = if st == 0.0 { r.inc[j] } else { (r.inc[j] * 2f32.powf(st / 12.0)).min(16.0) };
                        if r.g_rev > 0.0 && grain_rnd(&mut v.rnd) < r.g_rev {
                            g.inc = -g.inc;
                        }
                        (g.gl, g.gr) = (1.0, 1.0);
                        if r.g_width > 0.0 {
                            let ang = (1.0 + (grain_rnd(&mut v.rnd) * 2.0 - 1.0) * r.g_width) * 0.25 * std::f32::consts::PI;
                            (g.gl, g.gr) = (ang.cos() * std::f32::consts::SQRT_2, ang.sin() * std::f32::consts::SQRT_2);
                        }
                    }
                    v.ggap[o] = if r.g_jit > 0.0 { 1.0 + (grain_rnd(&mut v.rnd) * 2.0 - 1.0) * r.g_jit * 0.9 } else { 1.0 };
                }
                let (mut al, mut ar, mut am) = (0.0f32, 0.0f32, 0.0f32);
                let wrap = (n - 2.0) as f64;
                for g in v.grains[o].iter_mut() {
                    if g.len <= 0.0 {
                        continue;
                    }
                    let win = grain_window(g.age / g.len, r.g_win, r.g_skew);
                    let i = g.pos as usize;
                    let f = (g.pos - i as f64) as f32;
                    let a = data[i.min(data.len() - 1)];
                    let b = data[(i + 1).min(data.len() - 1)];
                    let x = (a + (b - a) * f) * win;
                    // level and pan are read live, so their modulation stays smooth
                    let j = g.uni as usize;
                    al += x * g.gl * r.gl[j];
                    ar += x * g.gr * r.gr[j];
                    am += x * r.mg[j];
                    g.pos += g.inc as f64;
                    if g.pos >= (n - 1.0) as f64 {
                        g.pos -= wrap;
                    } else if g.pos < 0.0 {
                        g.pos += wrap;
                    }
                    g.age += 1.0;
                    if g.age >= g.len {
                        g.len = 0.0;
                    }
                }
                sig[o] = [al * r.g_norm, ar * r.g_norm];
                msig[o] = (am * r.g_norm).clamp(-1.0, 1.0);
                continue;
            }
            if r.smp {
                let hold = v.msel[o].clone();
                let data = match &hold {
                    Some(a) if p.osc[o].mode == OscMode::Multisample => &a.data,
                    _ => &p.osc[o].sample.as_ref().unwrap().data,
                };
                let (mut l, mut rr, mut mm) = (0.0, 0.0, 0.0f32);
                for j in 0..r.n {
                    let mut pos = v.sp[o][j];
                    let mut dir = v.sdir[o][j];
                    pos += (r.inc[j] * dir) as f64;
                    let (end, ls, le) = (r.s1 as f64, r.l0 as f64, r.l1 as f64);
                    let sxf = r.sxf as f64;
                    match r.sloop {
                        SampleLoop::Off => {
                            if pos >= end {
                                pos = end;
                                dir = 0.0;
                            }
                        }
                        SampleLoop::Loop => {
                            if pos >= le {
                                // the crossfade has already played the first `sxf` of the loop
                                let back = ls + if r.sxf > 1.0 { sxf } else { 0.0 };
                                pos = back + (pos - le) % (le - back).max(1.0);
                            }
                        }
                        SampleLoop::PingPong => {
                            if pos >= le {
                                pos = (2.0 * le - pos).max(ls);
                                dir = -1.0;
                            } else if pos <= ls && dir < 0.0 {
                                pos = (2.0 * ls - pos).min(le);
                                dir = 1.0;
                            }
                        }
                    }
                    v.sp[o][j] = pos;
                    v.sdir[o][j] = dir;
                    let mut smp = if dir == 0.0 { 0.0 } else { hermite_read(data, pos) };
                    if r.sloop == SampleLoop::Loop && r.sxf > 1.0 && dir != 0.0 {
                        let xs = le - sxf;
                        if pos > xs {
                            let g = (((pos - xs) as f32) / r.sxf).clamp(0.0, 1.0);
                            smp = smp * (1.0 - g).sqrt() + hermite_read(data, ls + (pos - xs)) * g.sqrt();
                        }
                    }
                    l += smp * r.gl[j];
                    rr += smp * r.gr[j];
                    mm += smp * r.mg[j];
                }
                sig[o] = [l, rr];
                msig[o] = mm.clamp(-1.0, 1.0);
                continue;
            }
            // wavetable oscillators are rendered below (they may run oversampled)
        }
        {
            let mut cm = [0.0f32; 3];
            for o in 0..3 {
                cm[o] = if is_wt[o] { v.mlast[o] } else { msig[o] };
            }
            let sph0 = v.sub_ph;
            let mut wt_out = [[0.0f32; 2]; 3];
            for u in 0..kos {
                let subv = if need_sub_fm { sub_wave(p.sub_wave, (sph0 + sub_inc * (u + 1) as f32 * inc_k).fract(), (sub_inc * inc_k).min(0.45)) * 0.9 } else { 0.0 };
                let nzv = if need_nz_fm {
                    v.fmn ^= v.fmn << 13;
                    v.fmn ^= v.fmn >> 17;
                    v.fmn ^= v.fmn << 5;
                    (v.fmn as f32 / u32::MAX as f32) * 2.0 - 1.0
                } else {
                    0.0
                };
                for &o in order.iter() {
                    if !is_wt[o] {
                        continue;
                    }
                    let r = &run[o];
                    let t = &p.osc[o].tbl;
                    let pick = |s: FmSel| match s {
                        FmSel::Osc(i) => cm[i],
                        FmSel::Sub => subv,
                        FmSel::Noise => nzv,
                        FmSel::None => 0.0,
                    };
                    let fm1 = pick(fm_sel[o][0]);
                    let fm2 = pick(fm_sel[o][1]);
                    let own = cm[o];
                    let (mut l, mut rr, mut mm) = (0.0f32, 0.0f32, 0.0f32);
                    for j in 0..r.n {
                        let ph = &mut v.ph[o][j];
                        *ph += r.inc[j] * inc_k;
                        if *ph >= 1.0 {
                            *ph -= 1.0;
                        }
                        let mut w = *ph;
                        if r.wmode != WarpMode::Off {
                            w = warp_phase(r.wmode, r.warp, w, if r.wmode == WarpMode::SelfFm { own } else { fm1 });
                        }
                        if r.wmode2 != WarpMode::Off {
                            w = warp_phase(r.wmode2, r.warp2, w, if r.wmode2 == WarpMode::SelfFm { own } else { fm2 });
                        }
                        let mut smp = if cubic { t.sample_fr_cubic(r.mip, r.f0, r.ff, w) } else { t.sample_fr(r.mip, r.f0, r.ff, w) };
                        if r.wmode != WarpMode::Off {
                            smp = amp_warp(r.wmode, r.warp, smp, *ph, fm1, own);
                        }
                        if r.wmode2 != WarpMode::Off {
                            smp = amp_warp(r.wmode2, r.warp2, smp, *ph, fm2, own);
                        }
                        l += smp * r.gl[j];
                        rr += smp * r.gr[j];
                        mm += smp * r.mg[j];
                    }
                    cm[o] = mm.clamp(-1.0, 1.0);
                    if kos > 1 {
                        v.dec[o].push(l, rr);
                    } else {
                        wt_out[o] = [l, rr];
                    }
                }
            }
            for o in 0..3 {
                if is_wt[o] {
                    sig[o] = if kos > 1 { v.dec[o].out(taps) } else { wt_out[o] };
                    v.mlast[o] = cm[o];
                }
            }
        }
        // WARP: heard by the oscillators it modulates, not by the listener
        for o in 0..3 {
            if v.muted & (2 << o) != 0 {
                sig[o] = [0.0; 2];
            }
        }
        v.prev = [(sig[0][0] + sig[0][1]) * 0.5, (sig[1][0] + sig[1][1]) * 0.5, (sig[2][0] + sig[2][1]) * 0.5];

        // sub + noise
        let mut sub = [0.0f32; 2];
        if p.sub_on && sub_level > 0.0 {
            v.sub_ph += sub_inc;
            if v.sub_ph >= 1.0 {
                v.sub_ph -= 1.0;
            }
            let x = sub_wave(p.sub_wave, v.sub_ph, sub_inc.min(0.45)) * sub_level;
            sub = [x * sub_l, x * sub_r];
        }
        let mut noise = [0.0f32; 2];
        if noise_level > 0.0 {
            let x = if p.noise_type == NoiseType::Sample {
                if let Some(sm) = p.sample.as_ref().filter(|_| v.nplaying) {
                    let len = sm.data.len() as f32;
                    let i = v.nph as usize;
                    let fr = v.nph - i as f32;
                    let a = sm.data[i.min(sm.data.len() - 1)];
                    let b = sm.data[(i + 1).min(sm.data.len() - 1)];
                    let out = a + (b - a) * fr;
                    v.nph += nz_rate;
                    if v.nph >= len {
                        if p.noise_loop {
                            v.nph -= len;
                        } else {
                            v.nplaying = false;
                        }
                    }
                    out * 1.4
                } else {
                    0.0
                }
            } else if (nz_rate - 1.0).abs() < 1e-4 {
                gen_noise(p.noise_type, v)
            } else {
                // pitched noise: the generator runs at `nz_rate` times the sample rate and is read
                // back with interpolation, so bend, key tracking and the PITCH knob move it up/down
                v.nzph += nz_rate;
                let mut steps = 0;
                while v.nzph >= 1.0 && steps < 16 {
                    v.nzph -= 1.0;
                    v.nzv = [v.nzv[1], gen_noise(p.noise_type, v)];
                    steps += 1;
                }
                v.nzph = v.nzph.min(1.0);
                v.nzv[0] + (v.nzv[1] - v.nzv[0]) * v.nzph
            };
            let nz = x * noise_level * 0.5;
            let pan = (p.noise_pan + md[13]).clamp(-1.0, 1.0);
            noise = [nz * (1.0 - pan.max(0.0)), nz * (1.0 + pan.min(0.0))];
        }

        // routing: every source goes to filter 1, filter 2 or straight to the output
        let mut ro = [[0.0f32; 2]; 2];
        let mut dr = [0.0f32; 2];
        let mut sd = [0.0f32; 4];
        for ch in 0..2 {
            let srcs = [sig[0][ch], sig[1][ch], sig[2][ch], sub[ch], noise[ch]];
            for (i, x) in srcs.iter().enumerate() {
                let to1 = fcs[0].is_some() && p.fl[0].route[i];
                let to2 = fcs[1].is_some() && p.fl[1].route[i] && (!p.fl_serial || fcs[0].is_none());
                // a source in both filters is split by its balance
                let (g1, g2) = if to1 && to2 { (1.0 - p.bal[i], p.bal[i]) } else { (1.0, 1.0) };
                if to1 {
                    ro[0][ch] += *x * g1;
                }
                if to2 {
                    ro[1][ch] += *x * g2;
                }
                sd[ch] += *x * p.send[i][0];
                sd[2 + ch] += *x * p.send[i][1];
                if !to1 && !to2 {
                    dr[ch] += *x;
                }
            }
        }

        // filters (parallel, or filter 1 feeding filter 2)
        if s > 0 && s % SWEEP_STEP == 0 {
            for fi in 0..2 {
                let Some((base, res, last)) = sweep[fi] else { continue };
                let i_cut = if fi == 0 { 9 } else { 44 };
                let mut mc = 0.0;
                for sl in p.slots.iter() {
                    if sl.dst as usize == i_cut && sl.src != ModSrc::None && sl.amount != 0.0 {
                        mc += slot_value(sl, |x| src(x, v));
                    }
                }
                if (mc - last).abs() * 6.0 > 0.01 {
                    if let Some(fr) = fcs[fi].as_mut() {
                        let fc = (base * 2f32.powf(mc * 6.0)).clamp(20.0, (0.45 * fs).min(20000.0));
                        fr.co = filter_coefs(p.fl[fi].ty, fc, res, fs, comb_len);
                        sweep[fi] = Some((base, res, mc));
                    }
                }
            }
        }
        let mut f = [0.0f32; 2];
        for fi in 0..2 {
            let Some(fr) = &fcs[fi] else { continue };
            let mut facc = 0.0f32;
            for ch in 0..2 {
                let x0 = if fi == 1 && p.fl_serial && fcs[0].is_some() { f[ch] } else { ro[fi][ch] };
                let x = x0 * (1.0 - fr.drive) + fr.drive * (fr.gd * x0).tanh() / fr.dcomp;
                let mut y = run_filter(&fr.co, &mut v.fl[fi], ch, x);
                if !y.is_finite() {
                    v.fl[fi].clear();
                    y = 0.0;
                }
                let out = y * fr.mix + x0 * (1.0 - fr.mix);
                facc += out * 0.5;
                if fi == 1 && p.fl_serial && fcs[0].is_some() {
                    f[ch] = out;
                } else {
                    f[ch] += out;
                }
            }
            v.fprev[fi] = facc;
            v.fl[fi].cw += 1;
            if v.fl[fi].cw >= comb_len {
                v.fl[fi].cw = 0;
            }
        }

        let amp = v.env[0].tick(&p.env[0]);
        v.env[1].tick(&p.env[1]);
        v.env[2].tick(&p.env[2]);
        v.env[3].tick(&p.env[3]);
        let ga = amp * (vg0 + vg_step * (s + 1) as f32);
        if v.fade < 1.0 {
            v.fade = (v.fade + v.fade_inc).min(1.0);
        }
        let mut fg = v.fade * v.fade * (3.0 - 2.0 * v.fade);
        if v.tail != 0.0 {
            // the outgoing note of a take-over: the exact complement of the new note's fade-in;
            // once faded it stays silent (-1) until the slot is used again
            if v.tail > 0.0 {
                v.tail -= tail_inc;
            }
            if v.tail <= 0.0 {
                v.tail = -1.0;
                v.active = false;
                fg = 0.0;
            } else {
                fg *= v.tail * v.tail * (3.0 - 2.0 * v.tail);
            }
        }
        let ol = (f[0] + dr[0]) * ga * fg;
        let or = (f[1] + dr[1]) * ga * fg;
        out_l[s] += ol;
        out_r[s] += or;
        for k in 0..4 {
            sends[k][s] += sd[k] * ga * fg;
        }
    }
    if v.env[0].stage == 0 {
        v.active = false;
    }
}

// ---------------------------------------------------------------- engine

pub struct Engine {
    fs: f32,
    comb_len: usize,
    voices: Vec<Voice>,
    pub patch: Patch,
    glfo_ph: [f64; NLFO],
    glfo_s: [f32; NLFO],
    gchaos: [crate::chaos::Chaos; NLFO],
    glfo_out: [f32; NLFO],
    bend_norm: f32,
    modwheel: f32,
    aftertouch: f32,
    sustain: bool,
    sustained: Vec<u8>,
    /// keys that are physically held right now (independent of voice mode / arp)
    /// the key the arpeggiator got for each pressed key (differs with FOLD)
    arp_as: [u8; 128],
    down: [bool; 128],
    stack: Vec<u8>,
    last_freq: f32,
    last_note: u8,
    last_vel: f32,
    pub bpm: f32,
    /// host transport position in beats at the current event (if the host tells)
    pub host_beat: Option<f64>,
    /// song position in beats at the start of the segment being rendered, only while the transport runs
    pub song_beat: Option<f64>,
    /// 1-based step the clip sequencer is on (0 = idle), for the play-head
    pub clip_pos: usize,
    clip_lane_t: f32,
    clip_lane_s: f32,
    /// MIDI out: arp/clip notes as (offset in the current segment, on, note, velocity)
    pub midi_out: bool,
    dc_x: [f32; 2],
    dc_y: [f32; 2],
    pub out_ev: Vec<(u32, bool, u8, f32)>,
    pub(crate) seg_off: usize,
    /// what the sources send straight into the FX buses during the last `process`: bus 1 L, R, bus 2 L, R
    pub send: [Vec<f32>; 4],
    counter: u64,
    rng: u32,
    arp: Arp,
    clip_held: Vec<(u8, f32)>,
    clip_timer: f64,
    clip_step: usize,
    clip_act: Vec<(u8, f64)>,
}

impl Engine {
    pub fn new(fs: f32, patch: Patch) -> Self {
        let comb_len = (fs / 20.0) as usize + 8;
        Self {
            fs,
            comb_len,
            voices: vec![Voice::new(comb_len); VOICES + TAILS],
            patch,
            glfo_ph: [0.0; NLFO],
            glfo_s: [0.0; NLFO],
            gchaos: [crate::chaos::Chaos::idle(); NLFO],
            glfo_out: [0.0; NLFO],
            bend_norm: 0.0,
            modwheel: 0.0,
            aftertouch: 0.0,
            sustain: false,
            sustained: Vec::with_capacity(256),
            arp_as: std::array::from_fn(|i| i as u8),
            down: [false; 128],
            stack: Vec::with_capacity(256),
            last_freq: 0.0,
            last_note: 60,
            last_vel: 0.8,
            bpm: 120.0,
            host_beat: None,
            song_beat: None,
            clip_pos: 0,
            clip_lane_t: 0.0,
            midi_out: false,
            dc_x: [0.0; 2],
            dc_y: [0.0; 2],
            out_ev: Vec::with_capacity(512),
            seg_off: 0,
            send: std::array::from_fn(|_| Vec::with_capacity(8192)),
            clip_lane_s: 0.0,
            counter: 0,
            rng: 0x1234_5678,
            arp: Arp::new(),
            clip_held: Vec::with_capacity(64),
            clip_timer: f64::INFINITY,
            clip_step: 0,
            clip_act: Vec::with_capacity(64),
        }
    }

    pub fn set_fs(&mut self, fs: f32) {
        self.fs = fs;
    }

    pub fn reset(&mut self) {
        for v in self.voices.iter_mut() {
            v.active = false;
            v.key_down = false;
            v.env = [Env::default(); NENV];
            v.fl[0].clear();
            v.fl[1].clear();
        }
        self.stack.clear();
        self.sustained.clear();
        self.sustain = false;
        self.clip_stop();
        self.arp_stop();
        self.down = [false; 128];
        self.out_ev.clear();
    }

    /// `norm` 0..1 with 0.5 as centre (as delivered by the host).
    /// Current pitch-wheel (-1..1) and mod-wheel (0..1) positions, for the GUI wheels.
    pub fn wheels(&self) -> (f32, f32) {
        (self.bend_norm, self.modwheel)
    }
    pub fn set_bend(&mut self, norm: f32) {
        self.bend_norm = (norm * 2.0 - 1.0).clamp(-1.0, 1.0);
    }
    pub fn set_modwheel(&mut self, v: f32) {
        self.modwheel = v;
    }
    pub fn set_aftertouch(&mut self, v: f32) {
        self.aftertouch = v;
    }

    /// Sustain pedal (CC 64).
    pub fn set_sustain(&mut self, on: bool) {
        if on == self.sustain {
            return;
        }
        self.sustain = on;
        if !on {
            let mut list = std::mem::take(&mut self.sustained);
            for n in list.drain(..) {
                self.real_note_off(n);
            }
            self.sustained = list;
        }
    }

    pub fn reset_controllers(&mut self) {
        self.bend_norm = 0.0;
        self.modwheel = 0.0;
        self.aftertouch = 0.0;
        self.set_sustain(false);
    }

    /// CC 120: silence everything immediately.
    pub fn sound_off(&mut self) {
        for v in self.voices.iter_mut() {
            v.active = false;
            v.key_down = false;
            v.env = [Env::default(); NENV];
        }
        self.stack.clear();
        self.sustained.clear();
        self.clip_stop();
        self.arp_stop();
        self.down = [false; 128];
    }

    fn rand01(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng as f32 / u32::MAX as f32
    }

    fn trigger(&mut self, idx: usize, note: u8, vel: f32) {
        let tfreq = midi_freq(&self.patch, note as f32);
        let overlapping = self.voices.iter().take(VOICES).any(|v| v.active && v.key_down) || self.stack.len() > 1;
        let glide = self.patch.glide_ms > 0.6 && self.last_freq > 0.0 && (self.patch.porta_always || overlapping);
        let start = if glide { self.last_freq } else { tfreq };
        let r1 = self.rand01();
        let r2 = self.rand01();
        let r3 = self.rand01();
        let mut phases = [0.0f32; 3 * MAX_UNI];
        for p in phases.iter_mut() {
            *p = self.rand01();
        }
        let order = {
            self.counter += 1;
            self.counter
        };
        let fs = self.fs;
        let was_sounding = self.voices[idx].active;
        // Mono / Legato: one voice plays a line, so its sound can simply carry on
        let mono = self.patch.vmode != VoiceMode::Poly;
        // a note that has only just started (several keys in the same instant, a fast run) is
        // simply replaced: it is still almost silent, and its predecessor is still fading out
        let in_place = was_sounding && self.voices[idx].fade < 0.25;
        if was_sounding && !in_place {
            // the old note keeps playing in a spare slot and fades out while the new one fades in,
            // so nothing is cut off mid-wave
            let t = (VOICES..self.voices.len())
                .find(|&k| !self.voices[k].active)
                .unwrap_or_else(|| (VOICES..self.voices.len()).min_by(|&a, &b| self.voices[a].tail.total_cmp(&self.voices[b].tail)).unwrap_or(VOICES));
            self.voices.swap(idx, t);
            let (lo, hi) = self.voices.split_at_mut(VOICES);
            let (new, old) = (&mut lo[idx], &mut hi[t - VOICES]);
            old.key_down = false;
            old.tail = 1.0;
            // the new note starts from the level the old one had (the envelopes carry on)
            new.env = old.env;
            if mono {
                // one voice playing a line: carry the oscillator, filter and noise state over, so
                // the two sides of the cross-fade are the same sound and it is inaudible
                new.ph = old.ph;
                new.sph = old.sph;
                new.sdir = old.sdir;
                new.sub_ph = old.sub_ph;
                new.prev = old.prev;
                new.mlast = old.mlast;
                new.dec = old.dec.clone();
                new.fprev = old.fprev;
                new.nz = old.nz;
                new.nzph = old.nzph;
                new.nzv = old.nzv;
                new.fl[0].clone_from(&old.fl[0]);
                new.fl[1].clone_from(&old.fl[1]);
                new.lfo_s = old.lfo_s;
                new.lvg = old.lvg;
            } else {
                new.lvg = -1.0;
                new.fl[0].clear();
                new.fl[1].clear();
                new.dec = [OsDec::new(), OsDec::new(), OsDec::new()];
                new.mlast = [0.0; 3];
            }
            new.fade = 0.0;
            new.fade_inc = 1.0 / (XFADE_S * fs);
        }
        let patch = &self.patch;
        let v = &mut self.voices[idx];
        // keep the oscillators running only where that is the same sound: free-running phase
        // (random start) on wave oscillators; samples and grains always start again
        let keep_phase = |o: usize| mono && was_sounding && patch.osc[o].rand > 0.0 && matches!(patch.osc[o].mode, OscMode::Wavetable | OscMode::Spectral);
        if !was_sounding {
            // a very steep (log) attack curve jumps on its first sample: a 2 ms fade-in hides it
            if patch.env[0].ka < 1.0 {
                v.fade = 0.0;
                v.fade_inc = 1.0 / (FADEIN_S * fs);
            } else {
                v.fade = 1.0;
            }
        }
        v.tail = 0.0;
        if !was_sounding {
            v.lvg = -1.0;
        }
        v.active = true;
        v.key_down = true;
        v.note = note;
        v.vel = vel;
        v.order = order;
        v.tfreq = tfreq;
        v.freq = start;
        v.gfrom = start;
        v.gto = tfreq;
        v.gpos = 0.0;
        v.gscale = if patch.porta_scaled && start > 0.0 { (tfreq / start).log2().abs().max(0.05) } else { 1.0 };
        apply_map(patch, v);
        v.t = 0.0;
        v.rnd = ((r1 * 4_000_000_000.0) as u32) | 1;
        v.seed = v.rnd;
        v.rnd_val = r2 * 2.0 - 1.0;
        for o in 0..3 {
            // multisample: choose the recording for this key
            match (&patch.osc[o].multi, patch.osc[o].mode) {
                (Some(m), OscMode::Multisample) => {
                    if let Some(rg) = m.pick(note, (vel * 127.0).round() as u8) {
                        v.msel[o] = Some(rg.smp.clone());
                        v.mroot[o] = rg.root as f32 - 60.0;
                    } else {
                        v.msel[o] = None;
                        v.mroot[o] = 0.0;
                    }
                }
                _ => {
                    v.msel[o] = None;
                    v.mroot[o] = 0.0;
                }
            }
            v.slice[o] = None;
            let op = &patch.osc[o];
            if let (Some(sm), OscMode::Sample) = (&op.sample, op.mode) {
                if op.s_slice != crate::params::SampleSlice::Off {
                    let k = (note as i32 - 60).rem_euclid(128) as usize;
                    let n = crate::sample::slice_bounds(&sm.onsets, op.s_slice.grid(), op.s_sens, op.s_start, op.s_end.max(op.s_start), 0).2;
                    // keys below C3 count backwards from the last slice
                    let k = if note >= 60 { k } else { (note as i32 - 60).rem_euclid(n as i32) as usize };
                    let (from, to, _) = crate::sample::slice_bounds(&sm.onsets, op.s_slice.grid(), op.s_sens, op.s_start, op.s_end.max(op.s_start), k);
                    v.slice[o] = Some((from, to));
                    v.mroot[o] = note as f32 - 60.0;
                }
            }
            if keep_phase(o) {
                continue;
            }
            for j in 0..MAX_UNI {
                v.ph[o][j] = (patch.osc[o].phase + patch.osc[o].rand * phases[o * MAX_UNI + j]).fract();
                v.sdir[o][j] = 1.0;
                if j == 0 {
                    for k in 0..SH {
                        v.sph[o][k] = ((k + 1) as f32 * v.ph[o][0]).fract();
                    }
                }
                v.sp[o][j] = match (&patch.osc[o].sample, patch.osc[o].mode) {
                    (Some(sm), OscMode::Sample) => (sm.data.len() as f32 * v.slice[o].map_or(patch.osc[o].s_start, |x| x.0)) as f64,
                    _ => match (&v.msel[o], patch.osc[o].mode) {
                        (Some(sm), OscMode::Multisample) => (sm.data.len() as f32 * patch.osc[o].s_start) as f64,
                        _ => 0.0,
                    },
                };
            }
        }
        if !(mono && was_sounding) {
            v.sub_ph = 0.0;
        }
        v.grains = [[Grain::default(); GN]; 3];
        v.gtimer = [0.0; 3];
        v.gscan = [0.0; 3];
        v.ggap = [1.0; 3];
        v.gcount = [0; 3];
        for (i, e) in v.env.iter_mut().enumerate() {
            if !was_sounding {
                *e = Env::default();
            }
            e.start(&patch.env[i]);
        }
        if !was_sounding {
            v.fl[0].clear();
            v.fl[1].clear();
            v.dec = [OsDec::new(), OsDec::new(), OsDec::new()];
            v.mlast = [0.0; 3];
        }
        if !(mono && was_sounding) {
            v.nz = [0.0; 10];
            v.nzph = 0.0;
            v.nzv = [0.0; 2];
            v.lfo_s = [0.0; NLFO];
        }
        v.chaos = [crate::chaos::Chaos::idle(); NLFO];
        if let Some(sm) = patch.sample.as_ref() {
            v.nph = ((patch.noise_phase + patch.noise_rand * r3).fract() * sm.data.len() as f32).min(sm.data.len() as f32 - 1.0);
            v.nplaying = true;
        } else {
            v.nplaying = false;
        }
        self.last_freq = tfreq;
        self.last_note = note;
        self.last_vel = vel;
    }

    // ---- note routing: sustain pedal -> arpeggiator -> voices

    pub fn note_on(&mut self, note: u8, vel: f32) {
        let vel = vel.clamp(0.0, 1.0).powf(2f32.powf(-self.patch.vel_curve * 1.5));
        if (note as usize) < 128 {
            self.down[note as usize] = true;
        }
        if let Some(i) = self.sustained.iter().position(|n| *n == note) {
            // re-pressed while the pedal held it: let the old one go first
            self.sustained.swap_remove(i);
            self.real_note_off(note);
        }
        if self.patch.clip.on {
            self.clip_held.retain(|(n, _)| *n != note);
            self.clip_held.push((note, vel));
            if self.clip_timer.is_infinite() {
                let c = self.patch.clip;
                match self.host_beat {
                    Some(hb) if c.sync && hb.is_finite() => {
                        // start on the host's step grid, so the clip lines up with the song
                        let cb = (c.beats as f64).max(1e-3);
                        let k = (hb / cb - 1e-6).ceil().max(0.0);
                        self.clip_timer = (k * cb - hb).max(0.0) * 60.0 / (self.bpm.max(20.0) as f64) * self.fs as f64;
                        self.clip_step = k as usize;
                    }
                    _ => {
                        self.clip_timer = 0.0;
                        self.clip_step = 0;
                    }
                }
            }
        } else if self.patch.arp.on && map_note(self.patch.map[5], note, vel).0 {
            let hold = self.patch.arp.hold;
            // FOLD: the arpeggiator gets the note moved into its key range
            let folded = (note as i32 + map_note(self.patch.map[5], note, vel).1 as i32).clamp(0, 127) as u8;
            self.arp_as[note as usize & 127] = folded;
            self.arp.press(folded, vel, hold);
        } else {
            self.voice_note_on(note, vel);
        }
    }

    pub fn note_off(&mut self, note: u8) {
        if (note as usize) < 128 {
            self.down[note as usize] = false;
        }
        if self.sustain {
            if !self.sustained.contains(&note) && self.sustained.len() < 250 {
                self.sustained.push(note);
            }
            return;
        }
        self.real_note_off(note);
    }

    fn real_note_off(&mut self, note: u8) {
        if self.patch.clip.on || !self.clip_held.is_empty() {
            self.clip_held.retain(|(n, _)| *n != note);
            if self.clip_held.is_empty() {
                self.clip_stop();
            }
            return;
        }
        if self.patch.arp.on {
            let hold = self.patch.arp.hold;
            self.arp.release(self.arp_as[note as usize & 127], hold);
            if !self.arp.playing.contains(&note) {
                self.voice_note_off(note);
            }
        } else {
            self.voice_note_off(note);
        }
    }

    /// Note produced by the arpeggiator / clip sequencer: also reported for MIDI out.
    fn gen_on(&mut self, note: u8, vel: f32) {
        if self.midi_out && self.out_ev.len() < 512 {
            self.out_ev.push((self.seg_off as u32, true, note, vel));
        }
        self.voice_note_on(note, vel);
    }

    fn gen_off(&mut self, note: u8) {
        if self.midi_out && self.out_ev.len() < 512 {
            self.out_ev.push((self.seg_off as u32, false, note, 0.0));
        }
        self.voice_note_off(note);
    }

    fn voice_note_on(&mut self, note: u8, vel: f32) {
        if self.patch.vmode != VoiceMode::Poly {
            self.stack.retain(|n| *n != note);
            if self.stack.len() < 250 {
                self.stack.push(note);
            }
            let held = self.voices[0].active && self.voices[0].key_down;
            if self.patch.vmode == VoiceMode::Legato && held {
                self.voices[0].tfreq = midi_freq(&self.patch, note as f32);
                self.voices[0].note = note;
                apply_map(&self.patch, &mut self.voices[0]);
                for i in 0..NENV {
                    if self.patch.env[i].relegato {
                        let ep = self.patch.env[i];
                        self.voices[0].env[i].start(&ep);
                    }
                }
                self.last_freq = self.voices[0].tfreq;
                self.last_note = note;
            } else {
                self.trigger(0, note, vel);
            }
            return;
        }
        let max = self.patch.poly.clamp(1, VOICES);
        let vs = &self.voices[..max];
        let idx = vs
            .iter()
            .position(|v| !v.active)
            .or_else(|| vs.iter().enumerate().filter(|(_, v)| !v.key_down).min_by_key(|(_, v)| v.order).map(|(i, _)| i))
            .unwrap_or_else(|| vs.iter().enumerate().min_by_key(|(_, v)| v.order).map(|(i, _)| i).unwrap_or(0));
        let tied = if self.patch.poly_legato {
            self.voices[..max].iter().filter(|v| v.active && v.key_down).max_by_key(|v| v.order).map(|v| v.env)
        } else {
            None
        };
        self.trigger(idx, note, vel);
        if let Some(env) = tied {
            self.voices[idx].env = env;
            for i in 0..NENV {
                if self.patch.env[i].relegato {
                    let ep = self.patch.env[i];
                    self.voices[idx].env[i].start(&ep);
                }
            }
        }
    }

    fn voice_note_off(&mut self, note: u8) {
        if self.patch.vmode != VoiceMode::Poly {
            self.stack.retain(|n| *n != note);
            if let Some(&top) = self.stack.last() {
                if self.patch.vmode == VoiceMode::Mono && self.voices[0].note != top {
                    // Mono: going back to a key that is still held plays it again (envelopes restart, pitch glides);
                    // Legato just changes the pitch of the sounding note
                    let vel = self.last_vel;
                    self.trigger(0, top, vel);
                } else {
                    self.voices[0].tfreq = midi_freq(&self.patch, top as f32);
                    self.voices[0].note = top;
                    self.last_freq = self.voices[0].tfreq;
                }
            } else {
                Self::release(&mut self.voices[0]);
            }
            return;
        }
        for v in self.voices.iter_mut() {
            if v.active && v.key_down && v.note == note {
                Self::release(v);
            }
        }
    }

    fn release(v: &mut Voice) {
        v.key_down = false;
        for e in v.env.iter_mut() {
            e.begin_release();
        }
    }

    pub fn all_notes_off(&mut self) {
        self.down = [false; 128];
        self.stack.clear();
        self.sustained.clear();
        self.clip_stop();
        self.arp_stop();
        for v in self.voices.iter_mut() {
            if v.active {
                Self::release(v);
            }
        }
    }

    /// Bit mask of the notes that are currently held down (sounding).
    pub fn note_mask(&self) -> u128 {
        let mut m = 0u128;
        for v in self.voices.iter() {
            if v.active && v.key_down && v.note < 128 {
                m |= 1u128 << v.note;
            }
        }
        m
    }

    /// What the display of each oscillator shows: the grains and the read head of the newest note.
    pub fn osc_view(&self) -> [OscView; 3] {
        let mut out = [OscView::default(); 3];
        let Some(v) = self.voices.iter().filter(|v| v.active && v.tail == 0.0).max_by_key(|v| v.order) else { return out };
        for (o, view) in out.iter_mut().enumerate() {
            let op = &self.patch.osc[o];
            if !op.on {
                continue;
            }
            let data = match op.mode {
                OscMode::Sample | OscMode::Granular => op.sample.as_ref().map(|s| &s.data),
                OscMode::Multisample => v.msel[o].as_ref().map(|s| &s.data),
                _ => None,
            };
            let Some(len) = data.map(|d| d.len()).filter(|l| *l >= 16) else { continue };
            if op.mode == OscMode::Granular {
                for (dot, g) in view.grains.iter_mut().zip(v.grains[o].iter()) {
                    if g.len > 0.0 {
                        *dot = ((g.pos / len as f64) as f32, grain_window(g.age / g.len, op.g_win, op.g_skew));
                    }
                }
                if op.g_scan != 0.0 {
                    view.head = Some((op.s_start as f64 + v.gscan[o] / len as f64).rem_euclid(1.0) as f32);
                }
            } else if v.sdir[o][0] != 0.0 {
                view.head = Some((v.sp[o][0] / len as f64) as f32);
            }
        }
        out
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active && v.tail == 0.0).count()
    }

    // ---- arpeggiator

    fn clip_stop(&mut self) {
        let mut act = std::mem::take(&mut self.clip_act);
        for (n, _) in act.drain(..) {
            self.gen_off(n);
        }
        self.clip_act = act;
        self.clip_held.clear();
        self.clip_timer = f64::INFINITY;
        self.clip_step = 0;
        self.clip_pos = 0;
        self.clip_lane_t = 0.0;
    }

    fn clip_fire(&mut self) {
        let c = self.patch.clip;
        let Some(&(root, kvel)) = self.clip_held.last() else {
            self.clip_timer = f64::INFINITY;
            return;
        };
        let step_len = ((self.fs as f64) * 60.0 / (self.bpm.max(20.0) as f64) * c.beats as f64).max(16.0);
        let st = self.clip_step % c.steps.clamp(1, MAX_STEPS);
        for k in 0..c.n {
            let nt = c.notes[k];
            if nt.start as usize != st {
                continue;
            }
            let note = (root as i32 + nt.pitch as i32).clamp(0, 127) as u8;
            if let Some(i) = self.clip_act.iter().position(|(n, _)| *n == note) {
                self.clip_act.swap_remove(i);
                self.gen_off(note);
            }
            if self.clip_act.len() < 120 {
                self.gen_on(note, (nt.vel as f32 / 100.0 * kvel.max(0.3)).clamp(0.02, 1.0));
                self.clip_act.push((note, (nt.len as f64 * step_len * 0.97).max(8.0)));
            }
        }
        self.clip_pos = st + 1;
        self.clip_lane_t = if c.has_lane { c.lane[st] as f32 / 100.0 } else { 0.0 };
        let sw = c.swing as f64 * 0.5;
        let gap = if st % 2 == 0 { step_len * (1.0 + sw) } else { step_len * (1.0 - sw) };
        self.clip_step = self.clip_step.wrapping_add(1);
        self.clip_timer += gap.max(8.0);
    }

    fn process_clip(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        let mut i = 0;
        while i < n {
            self.seg_off = i;
            if self.clip_timer <= 0.0 {
                self.clip_fire();
            }
            let mut j = 0;
            while j < self.clip_act.len() {
                if self.clip_act[j].1 <= 0.0 {
                    let (nt, _) = self.clip_act.swap_remove(j);
                    self.gen_off(nt);
                } else {
                    j += 1;
                }
            }
            let mut m = n - i;
            if self.clip_timer.is_finite() {
                m = m.min(self.clip_timer.ceil().max(1.0) as usize);
            }
            for (_, rem) in self.clip_act.iter() {
                m = m.min(rem.ceil().max(1.0) as usize);
            }
            self.process_inner(&mut l[i..i + m], &mut r[i..i + m]);
            if self.clip_timer.is_finite() {
                self.clip_timer -= m as f64;
            }
            for (_, rem) in self.clip_act.iter_mut() {
                *rem -= m as f64;
            }
            i += m;
        }
    }

    fn arp_stop(&mut self) {
        let mut pl = std::mem::take(&mut self.arp.playing);
        for n in pl.drain(..) {
            self.gen_off(n);
        }
        self.arp.playing = pl;
        self.arp.clear();
    }

    fn arp_gate_off(&mut self) {
        let mut pl = std::mem::take(&mut self.arp.playing);
        for n in pl.drain(..) {
            self.gen_off(n);
        }
        self.arp.playing = pl;
        self.arp.gate = f64::INFINITY;
    }

    fn arp_fire(&mut self) {
        self.arp_gate_off();
        let ap = self.patch.arp;
        self.arp.advance(&ap);
        if self.arp.out.is_empty() && !self.arp.rested {
            self.arp.timer = f64::INFINITY;
            return;
        }
        let out = std::mem::take(&mut self.arp.out);
        for &(n, v) in out.iter() {
            self.gen_on(n, v);
            self.arp.playing.push(n);
        }
        self.arp.out = out;
        let step = (self.fs as f64) * 60.0 / (self.bpm.max(20.0) as f64) * ap.beats as f64;
        let sw = ap.swing as f64 * 0.5;
        let len = if self.arp.odd { step * (1.0 - sw) } else { step * (1.0 + sw) };
        self.arp.odd = !self.arp.odd;
        self.arp.timer += len.max(8.0);
        self.arp.gate = len * (ap.gate as f64).clamp(0.05, 1.0);
    }

    /// For the GUI: per LFO `[picture x, picture y, phase 0..1]` (x/y only for the chaos shapes).
    pub fn lfo_view(&self) -> [[f32; 3]; NLFO] {
        let mut o = [[0.0f32; 3]; NLFO];
        let newest = self.voices.iter().filter(|v| v.active).max_by_key(|v| v.order);
        for i in 0..NLFO {
            let lp = &self.patch.lfo[i];
            let rate = if lp.sync { self.bpm.max(20.0) / 60.0 / lp.div.beats() } else { lp.rate } as f64;
            let (ch, ph) = match newest {
                Some(v) if lp.trig => (&v.chaos[i], ((v.t - lp.delay_s).max(0.0) as f64 * rate + lp.phase0 as f64).rem_euclid(1.0)),
                _ => (&self.gchaos[i], (self.glfo_ph[i] + lp.phase0 as f64).rem_euclid(1.0)),
            };
            let (x, y) = if chaos_kind(lp.shape).is_some() && ch.kind >= 0 { ch.xy() } else { (0.0, 0.0) };
            o[i] = [x, y, ph as f32];
        }
        o
    }

    /// Current value of every modulation source (index = `ModSrc` index) for the GUI.
    /// Per-voice sources come from the most recently started sounding voice.
    pub fn live_sources(&self) -> [f32; N_SRC] {
        let mut o = [0.0f32; N_SRC];
        let newest = self.voices.iter().filter(|v| v.active).max_by_key(|v| v.order);
        let (e1, e2, e3, e4, lf, vel, key, rnd) = match newest {
            Some(v) => (v.env[0].out, v.env[1].out, v.env[2].out, v.env[3].out, v.last_lfo, v.vel, ((v.note as f32 - 60.0) / 60.0).clamp(-1.0, 1.0), v.rnd_val),
            None => (0.0, 0.0, 0.0, 0.0, self.glfo_out, self.last_vel, ((self.last_note as f32 - 60.0) / 60.0).clamp(-1.0, 1.0), 0.0),
        };
        o[ModSrc::Env1 as usize] = e1;
        o[ModSrc::Env2 as usize] = e2;
        o[ModSrc::Env3 as usize] = e3;
        o[ModSrc::Env4 as usize] = e4;
        for i in 0..NLFO {
            o[lfo_src(i) as usize] = if self.patch.lfo[i].trig { lf[i] } else { self.glfo_out[i] };
        }
        o[ModSrc::Vel as usize] = vel;
        o[ModSrc::Key as usize] = key;
        o[ModSrc::ModWheel as usize] = self.modwheel;
        o[ModSrc::Aftertouch as usize] = self.aftertouch;
        o[ModSrc::Random as usize] = rnd;
        for i in 0..NMAC {
            o[mac_src(i) as usize] = newest.map_or(self.patch.macros[i], |v| v.mac[i]);
        }
        o[ModSrc::Bend as usize] = self.bend_norm;
        o[ModSrc::ClipLane as usize] = self.clip_lane_s;
        if let Some(v) = newest {
            o[ModSrc::OscA as usize] = v.prev[0].clamp(-1.0, 1.0);
            o[ModSrc::OscB as usize] = v.prev[1].clamp(-1.0, 1.0);
            o[ModSrc::OscC as usize] = v.prev[2].clamp(-1.0, 1.0);
            o[ModSrc::Filt1 as usize] = v.fprev[0].clamp(-1.0, 1.0);
            o[ModSrc::Filt2 as usize] = v.fprev[1].clamp(-1.0, 1.0);
        }
        o
    }

    /// Global values of the modulation matrix for the effect section (None when unused).
    pub fn fx_mod(&self) -> Option<[f32; 12]> {
        self.fx_mod_bus(25)
    }

    /// Same for FX bus 2.
    pub fn fx_mod2(&self) -> Option<[f32; 12]> {
        self.fx_mod_bus(48)
    }

    fn fx_mod_bus(&self, base: usize) -> Option<[f32; 12]> {
        let mut m = [0.0f32; 12];
        let mut any = false;
        let src_with = |s: ModSrc, mac: &[f32; NMAC]| -> f32 {
            match s {
                ModSrc::Lfo1 => self.glfo_out[0],
                ModSrc::Lfo2 => self.glfo_out[1],
                ModSrc::Lfo3 => self.glfo_out[2],
                ModSrc::Lfo4 => self.glfo_out[3],
                ModSrc::Lfo5 => self.glfo_out[4],
                ModSrc::Lfo6 => self.glfo_out[5],
                ModSrc::Lfo7 => self.glfo_out[6],
                ModSrc::Lfo8 => self.glfo_out[7],
                ModSrc::Macro5 => mac[4],
                ModSrc::Macro6 => mac[5],
                ModSrc::Macro7 => mac[6],
                ModSrc::Macro8 => mac[7],
                ModSrc::Vel => self.last_vel,
                ModSrc::Key => ((self.last_note as f32 - 60.0) / 60.0).clamp(-1.0, 1.0),
                ModSrc::ModWheel => self.modwheel,
                ModSrc::Aftertouch => self.aftertouch,
                ModSrc::Macro1 => mac[0],
                ModSrc::Macro2 => mac[1],
                ModSrc::Macro3 => mac[2],
                ModSrc::Macro4 => mac[3],
                ModSrc::Bend => self.bend_norm,
                ModSrc::ClipLane => self.clip_lane_s,
                _ => 0.0,
            }
        };
        let mut mac = self.patch.macros;
        for sl in self.patch.slots.iter() {
            if let Some(k) = macro_dst(sl) {
                mac[k] = (mac[k] + slot_value(sl, |s| src_with(s, &self.patch.macros))).clamp(0.0, 1.0);
            }
        }
        let src = |s: ModSrc| src_with(s, &mac);
        for sl in self.patch.slots.iter() {
            let d = sl.dst as usize;
            if sl.src != ModSrc::None && sl.amount != 0.0 && (base..base + 12).contains(&d) {
                m[d - base] += slot_value(sl, src);
                any = true;
            }
        }
        if any {
            Some(m)
        } else {
            None
        }
    }

    /// Adds the synth output to the buffers.
    /// Safety net: a voice that is held but whose key is no longer down (and not held by the pedal or
    /// the arpeggiator) is released. Heals every way a note-off could get lost, e.g. a voice-mode,
    /// arp or voice-count change (preset switch) while keys are held.
    fn reconcile_notes(&mut self) {
        let down = self.down;
        let sus = &self.sustained;
        self.stack.retain(|n| down.get(*n as usize).copied().unwrap_or(false) || sus.contains(n));
        let arp_on = self.patch.arp.on;
        for v in self.voices.iter_mut() {
            if !(v.active && v.key_down) {
                continue;
            }
            let n = v.note;
            let legit = down.get(n as usize).copied().unwrap_or(false)
                || sus.contains(&n)
                || self.clip_act.iter().any(|(c, _)| *c == n)
                || (arp_on && (self.arp.playing.contains(&n) || self.arp.held.iter().any(|(h, _)| *h == n)));
            if !legit {
                Self::release(v);
            }
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.seg_off = 0;
        for b in self.send.iter_mut() {
            b.clear();
            b.resize(l.len(), 0.0);
        }
        if !self.patch.arp.hold {
            self.arp.unlatch();
        }
        self.reconcile_notes();
        if !self.patch.clip.on && !self.clip_held.is_empty() {
            self.clip_stop();
        }
        if self.patch.clip.on {
            self.process_clip(l, r);
            return;
        }
        if !self.patch.arp.on {
            if !self.arp.idle() || !self.arp.held.is_empty() {
                self.arp_stop();
            }
            self.process_inner(l, r);
            return;
        }
        let n = l.len();
        let mut i = 0;
        while i < n {
            self.seg_off = i;
            if self.arp.timer <= 0.0 {
                self.arp_fire();
            }
            if self.arp.gate <= 0.0 {
                self.arp_gate_off();
            }
            let mut m = n - i;
            if self.arp.timer.is_finite() {
                m = m.min(self.arp.timer.ceil().max(1.0) as usize);
            }
            if self.arp.gate.is_finite() {
                m = m.min(self.arp.gate.ceil().max(1.0) as usize);
            }
            self.process_inner(&mut l[i..i + m], &mut r[i..i + m]);
            if self.arp.timer.is_finite() {
                self.arp.timer -= m as f64;
            }
            if self.arp.gate.is_finite() {
                self.arp.gate -= m as f64;
            }
            i += m;
        }
    }

    fn process_inner(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        // where this piece starts in the song; the next piece starts where it ends
        let song = self.song_beat;
        self.song_beat = song.map(|b| b + n as f64 * self.bpm.max(20.0) as f64 / 60.0 / self.fs as f64);
        let mut i = 0;
        let fs = self.fs;
        let _ = self.comb_len;
        while i < n {
            let m = (n - i).min(K);
            let mut glfo = [0.0f32; NLFO];
            for k in 0..NLFO {
                let lp = &self.patch.lfo[k];
                let rate = if lp.sync { self.bpm.max(20.0) / 60.0 / lp.div.beats() } else { lp.rate } as f64;
                self.glfo_ph[k] += rate * m as f64 / fs as f64;
                // HOST: while the transport runs the phase is read from the song position
                if let (true, Some(beat)) = (lp.host, song) {
                    let beat = beat + i as f64 * self.bpm.max(20.0) as f64 / 60.0 / fs as f64;
                    self.glfo_ph[k] = if lp.sync { beat / lp.div.beats() as f64 } else { beat * 60.0 / self.bpm.max(20.0) as f64 * rate };
                }
                if self.glfo_ph[k] > 1.0e6 {
                    self.glfo_ph[k] -= 1.0e6;
                }
                let raw = if let Some(ck) = chaos_kind(lp.shape) {
                    let ch = &mut self.gchaos[k];
                    ch.ensure(ck, 0x51ED_u32 + k as u32 * 977);
                    ch.advance(rate * m as f64 / fs as f64);
                    ch.out()
                } else {
                    lfo_eval_c(lp.shape, self.glfo_ph[k] + lp.phase0 as f64, 0x51ED_u32 + k as u32 * 977, self.patch.lfo_curve[k].as_deref())
                };
                glfo[k] = if lp.smooth > 0.001 {
                    let alpha = ((1.0 - lp.smooth).powi(3) + 0.0008).min(1.0);
                    self.glfo_s[k] += (raw - self.glfo_s[k]) * alpha;
                    self.glfo_s[k]
                } else {
                    self.glfo_s[k] = raw;
                    raw
                };
            }
            self.glfo_out = glfo;
            let tau = (self.patch.glide_ms * 0.001 / 3.0).max(1e-4);
            // with glide off a legato pitch change still takes ~1 ms, so the wave bends instead of kinking
            let tau = if self.patch.glide_ms <= 0.6 { 0.0004 } else { tau };
            let glide_coef = 1.0 - (-(m as f32) / (fs * tau)).exp();
            self.clip_lane_s += (self.clip_lane_t - self.clip_lane_s) * (1.0 - (-(m as f32) / (fs * 0.008)).exp());
            let ctx = Ctx { lane: self.clip_lane_s, fs, bend: self.bend_norm * if self.bend_norm < 0.0 { self.patch.bend_down } else { self.patch.bend }, modwheel: self.modwheel, aftertouch: self.aftertouch, glfo, bpm: self.bpm, glide_coef, tune: 2f32.powf(self.patch.tune / 1200.0) };
            let mut sends = [[0.0f32; K]; 4];
            for v in self.voices.iter_mut() {
                if v.active {
                    render_voice(&self.patch, v, &ctx, &mut l[i..i + m], &mut r[i..i + m], &mut sends);
                }
            }
            for (k, out) in self.send.iter_mut().enumerate() {
                if let Some(dst) = out.get_mut(self.seg_off + i..self.seg_off + i + m) {
                    dst.copy_from_slice(&sends[k][..m]);
                }
            }
            // DC blocker (5 Hz high-pass): pulse waves, shaping and distortion can leave an offset that
            // would eat headroom and click on note changes
            let rc = 1.0 - std::f32::consts::TAU * 5.0 / fs;
            for s in i..i + m {
                let (xl, xr) = (if l[s].is_finite() { l[s] } else { 0.0 }, if r[s].is_finite() { r[s] } else { 0.0 });
                let yl = xl - self.dc_x[0] + rc * self.dc_y[0];
                let yr = xr - self.dc_x[1] + rc * self.dc_y[1];
                self.dc_x = [xl, xr];
                self.dc_y = [yl, yr];
                l[s] = yl;
                r[s] = yr;
            }
            i += m;
        }
    }
}

#[cfg(test)]
mod uni_tests {
    use super::*;
    #[test]
    fn unison_modes_are_bounded_and_ordered() {
        for m in [UniMode::Linear, UniMode::Super, UniMode::Exp, UniMode::Inv] {
            for n in 2..=16 {
                let v: Vec<f32> = (0..n).map(|j| uni_offset(m, j, n, 1)).collect();
                assert!(v.iter().all(|x| x.abs() <= 1.0 + 1e-6), "{m:?}");
                assert!(v.windows(2).all(|w| w[0] <= w[1] + 1e-6), "{m:?} not monotonic");
                assert!((v[0] + v[n - 1]).abs() < 1e-5, "{m:?} not symmetric");
            }
        }
        // Exp keeps the inner voices closer to the centre than Linear, Inv pushes them out
        let (l, e, i) = (uni_offset(UniMode::Linear, 3, 8, 0), uni_offset(UniMode::Exp, 3, 8, 0), uni_offset(UniMode::Inv, 3, 8, 0));
        assert!(e.abs() < l.abs() && i.abs() > l.abs());
    }
}

#[cfg(test)]
mod click_tests {
    use super::*;
    use crate::SynthParams;
    use nih_plug::prelude::*;

    fn engine(vals: &[(&str, f32)]) -> Engine {
        let fs = 48000.0;
        let p = SynthParams::default();
        let map = p.param_map();
        for (id, v) in vals {
            let (_, ptr, _) = map.iter().find(|(i, _, _)| i == id).unwrap_or_else(|| panic!("no param {id}"));
            unsafe { ptr.set_normalized_value(ptr.preview_normalized(*v)) };
        }
        Engine::new(fs, Patch::read(&p, fs))
    }

    /// Plays `ev` = (sample, note, on) and returns the left channel.
    fn play(e: &mut Engine, ev: &[(usize, u8, bool)], len: usize) -> Vec<f32> {
        let mut out = vec![0.0f32; len];
        let mut pos = 0;
        let mut k = 0;
        while pos < len {
            while k < ev.len() && ev[k].0 <= pos {
                if ev[k].2 {
                    e.note_on(ev[k].1, 0.8);
                } else {
                    e.note_off(ev[k].1);
                }
                k += 1;
            }
            let end = ev.get(k).map_or(len, |x| x.0.min(len)).max(pos + 1).min(pos + 64).min(len);
            let mut r = vec![0.0f32; end - pos];
            e.process(&mut out[pos..end], &mut r);
            pos = end;
        }
        out
    }

    /// Largest jump of the slope (second difference) in `x[a..b]`.
    fn kink(x: &[f32], a: usize, b: usize) -> f32 {
        (a.max(2)..b).map(|i| (x[i] - 2.0 * x[i - 1] + x[i - 2]).abs()).fold(0.0, f32::max)
    }

    /// The second difference around each event stays at the level of the steady note.
    fn assert_smooth(x: &[f32], at: &[usize], what: &str) {
        for &t in at {
            // the steadier of the notes before and after (a higher note bends more per sample)
            let steady = kink(x, t - 1500, t - 60).max(kink(x, t + 2500, t + 6000)).max(1e-4);
            let k = kink(x, t - 50, t + 1500);
            assert!(k < 2.5 * steady, "{what}: click at {t}: {k} vs steady {steady}");
        }
    }

    const SINE: [(&str, f32); 3] = [("a_pos", 0.0), ("e1_r", 300.0), ("fl_on", 0.0)];

    #[test]
    fn mono_and_legato_note_changes_do_not_click() {
        for vm in [1.0, 2.0] {
            for rn in [0.0, 1.0] {
                for gl in [0.0, 50.0] {
                    let mut v = SINE.to_vec();
                    v.extend([("vm", vm), ("a_rn", rn), ("gl", gl), ("sub_on", 1.0), ("sub_lv", 0.5)]);
                    let mut e = engine(&v);
                    // detached (release still sounding), overlapping, same key again, chord at once
                    let ev = [(100, 60, true), (9000, 60, false), (10000, 67, true), (18000, 64, true), (19000, 67, false), (27000, 64, false), (27500, 64, true), (36000, 48, true), (36000, 55, true), (36000, 72, true)];
                    let x = play(&mut e, &ev, 46000);
                    // Legato without glide bends the pitch of the running wave within about a
                    // millisecond: the slope changes there by design, so only the re-attacks are checked
                    let at: &[usize] = if vm == 2.0 && gl == 0.0 { &[10000, 27500] } else { &[10000, 18000, 19000, 27500, 36000] };
                    assert_smooth(&x, at, &format!("vm {vm} rand {rn} glide {gl}"));
                }
            }
        }
    }

    #[test]
    fn stolen_poly_voices_fade_out() {
        let mut v = SINE.to_vec();
        v.extend([("pc", 2.0), ("e1_r", 2000.0)]);
        let mut e = engine(&v);
        let ev = [(100, 60, true), (3000, 64, true), (12000, 67, true), (12000, 60, false), (20000, 72, true), (20000, 76, true)];
        let x = play(&mut e, &ev, 30000);
        assert_smooth(&x, &[12000, 20000], "voice stealing");
    }

    #[test]
    fn log_release_curve_ends_without_a_step() {
        let mut v = SINE.to_vec();
        v.extend([("e1_r", 60.0), ("e1_rc", -1.0), ("e1_ac", -1.0)]);
        let mut e = engine(&v);
        let x = play(&mut e, &[(100, 69, true), (8000, 69, false)], 48000);
        let steady = kink(&x, 2000, 6000);
        // after the note: no sample-to-sample jump bigger than the note's own steepest slope change
        let tail = kink(&x, 8000, 48000);
        assert!(tail < 1.15 * steady, "release end: {tail} vs {steady}");
        assert!(x[40000..].iter().all(|v| v.abs() < 1e-4));
        // the onset of a log attack is faded in
        assert!(kink(&x, 100, 400) < 2.5 * steady, "log attack onset");
    }

    #[test]
    fn fast_filter_envelope_does_not_buzz() {
        // a 1 ms filter envelope sweeping 3.6 octaves: rendered in the normal 16-sample control
        // blocks it has to stay close to the same sound computed with a fresh cutoff every sample
        let v = [("a_pos", 0.5), ("a_rn", 0.0), ("fl_cut", 300.0), ("fl_res", 0.5), ("e2_a", 1.0), ("e2_d", 120.0), ("e2_s", 0.0), ("ms_1", 1.0), ("md_1", 9.0), ("ma_1", 0.6)];
        let mut e = engine(&v);
        let x = play(&mut e, &[(0, 48, true)], 4000);
        let mut e2 = engine(&v);
        let mut y = vec![0.0f32; 4000];
        e2.note_on(48, 0.8);
        for i in 0..4000 {
            let mut r = [0.0f32];
            e2.process(&mut y[i..i + 1], &mut r);
        }
        let err: f32 = (0..1500).map(|i| (x[i] - y[i]).powi(2)).sum();
        let sig: f32 = (0..1500).map(|i| y[i].powi(2)).sum();
        let db = 10.0 * (err / sig).log10();
        // (16-sample stair steps: about -34 dB)
        assert!(db < -38.0, "zipper: {db:.1} dB from the smooth sweep");
    }
}
