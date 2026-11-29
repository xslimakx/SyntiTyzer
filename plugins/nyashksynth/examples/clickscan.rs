//! Renders factory presets through a set of playing situations and writes the audio + the event
//! times, for the click analysis (tools, not shipped):
//! `cargo run --release --example clickscan -- OUTDIR [preset name|ALL] [nofx] [mode=poly|mono|legato]`
use nih_plug::prelude::*;
use nyashksynth::engine::{Engine, Patch};
use nyashksynth::fx::FxRack;
use nyashksynth::presets::PRESETS;
use nyashksynth::shared::Shared;
use nyashksynth::*;
use std::io::Write;

/// (time s, note, on, velocity)
fn script() -> Vec<(f32, u8, bool, f32)> {
    let mut ev = vec![];
    let mut t = 0.2f32;
    // 1 legato line, overlapping 30 ms, steps and leaps
    let line = [60u8, 62, 64, 65, 67, 72, 60, 67, 64, 69];
    for (i, &n) in line.iter().enumerate() {
        ev.push((t, n, true, 0.8));
        let next = t + 0.32;
        ev.push((next + 0.03, n, false, 0.0));
        if i + 1 < line.len() {
            t = next;
        }
    }
    t += 1.2;
    // 2 detached notes, short gaps (the release still sounding)
    for (i, &n) in [60u8, 64, 67, 64, 60, 62, 65, 69].iter().enumerate() {
        ev.push((t, n, true, 0.6 + 0.05 * (i % 4) as f32));
        ev.push((t + 0.22, n, false, 0.0));
        t += 0.28;
    }
    t += 1.2;
    // 3 the same note repeated fast
    for _ in 0..8 {
        ev.push((t, 64, true, 0.8));
        ev.push((t + 0.09, 64, false, 0.0));
        t += 0.12;
    }
    t += 1.2;
    // 4 chords that change (poly), then more notes than voices (stealing)
    for ch in [[48u8, 55, 60, 64], [50, 57, 62, 65], [52, 59, 64, 67], [53, 60, 65, 69]] {
        for &n in &ch {
            ev.push((t, n, true, 0.7));
            ev.push((t + 0.45, n, false, 0.0));
        }
        t += 0.5;
    }
    t += 0.5;
    for k in 0..40u8 {
        let n = 48 + (k * 7) % 24;
        ev.push((t, n, true, 0.7));
        ev.push((t + 0.6, n, false, 0.0));
        t += 0.05;
    }
    t += 2.5;
    ev.push((t, 0, false, -1.0)); // end marker
    ev.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(a.2.cmp(&b.2)));
    ev
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = a[1].clone();
    let which = a.get(2).cloned().unwrap_or("ALL".into());
    let nofx = a.iter().any(|x| x == "nofx");
    let mode: Option<f32> = a.iter().find_map(|x| x.strip_prefix("mode=")).map(|m| match m {
        "poly" => 0.0,
        "mono" => 1.0,
        _ => 2.0,
    });
    let fs = 48000.0f32;
    std::fs::create_dir_all(&out).unwrap();
    let ev = match a.iter().find_map(|x| x.strip_prefix("hold=")) {
        Some(n) => vec![(0.1, n.parse().unwrap(), true, 0.8), (2.1, n.parse().unwrap(), false, 0.0), (2.6, 0, false, -1.0)],
        None => script(),
    };
    let mut evf = std::fs::File::create(format!("{out}/events.txt")).unwrap();
    for e in &ev {
        writeln!(evf, "{} {} {}", e.0, e.1, e.2 as u8).unwrap();
    }
    for pr in PRESETS.iter().filter(|p| which == "ALL" || p.name == which) {
        let p = SynthParams::default();
        let map = p.param_map();
        for (id, v) in pr.values {
            if let Some((_, ptr, _)) = map.iter().find(|(i, _, _)| i == id) {
                unsafe { ptr.set_normalized_value(ptr.preview_normalized(*v)) };
            }
        }
        if let Some(m) = mode {
            if let Some((_, ptr, _)) = map.iter().find(|(i, _, _)| i == "vm") {
                unsafe { ptr.set_normalized_value(ptr.preview_normalized(m)) };
            }
        }
        let sh = Shared::new();
        sh.sync_from_params(&p);
        let patch = Patch::read_with(&p, fs, Some(&sh), None);
        let mut eng = Engine::new(fs, patch);
        let c1 = chain_from_params(&p, 0, 120.0);
        let c2 = chain_from_params(&p, 1, 120.0);
        let mut rack = FxRack::new(fs);
        let (route, split, split2, lvl2) = (p.fx_route.value(), p.fx_split.value(), p.fx_split2.value(), p.fx2_level.value());
        let end = ev.last().unwrap().0;
        let n = (end * fs) as usize;
        let mut buf = vec![0.0f32; n * 2];
        let blk = 64usize;
        let (mut l, mut r) = (vec![0.0f32; blk], vec![0.0f32; blk]);
        let mut ei = 0;
        let mut pos = 0usize;
        while pos < n {
            // events land on the sample: split the block there
            let next_ev = ev.get(ei).map(|e| (e.0 * fs) as usize).unwrap_or(usize::MAX);
            let len = blk.min(n - pos).min(if next_ev > pos { next_ev - pos } else { blk });
            while let Some(e) = ev.get(ei) {
                if (e.0 * fs) as usize <= pos {
                    if e.3 >= 0.0 {
                        if e.2 {
                            eng.note_on(e.1, e.3);
                        } else {
                            eng.note_off(e.1);
                        }
                    }
                    ei += 1;
                } else {
                    break;
                }
            }
            let len = len.max(1);
            l[..len].fill(0.0);
            r[..len].fill(0.0);
            eng.process(&mut l[..len], &mut r[..len]);
            if !nofx {
                rack.process(&c1, &c2, route, split, split2, lvl2, &mut l[..len], &mut r[..len]);
            }
            for i in 0..len {
                buf[(pos + i) * 2] = l[i];
                buf[(pos + i) * 2 + 1] = r[i];
            }
            pos += len;
        }
        let fname = pr.name.replace(['/', ' '], "_");
        let bytes: Vec<u8> = buf.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(format!("{out}/{fname}.f32"), bytes).unwrap();
        println!("{}\t{}", pr.name, pr.cat);
    }
}
