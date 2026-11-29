//! Dead-control scan (run by hand, --ignored --nocapture): every parameter is set to two different
//! values in a patch where everything is switched on; a control that changes nothing is reported.
//! Derived from host_midi.rs: the whole plugin as a host drives it: initialize, then process blocks with MIDI note events
//! from the host. Catches anything between the host's events and the sound (channel filter,
//! event loop, master, safety stage), which the engine-only tests do not cover.
use nih_plug::prelude::*;
use nyashksynth::NyashkSynth;
use std::collections::VecDeque;

struct Init;
impl InitContext<NyashkSynth> for Init {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Vst3
    }
    fn execute(&self, _task: ()) {}
    fn set_latency_samples(&self, _s: u32) {}
    fn set_current_voice_capacity(&self, _c: u32) {}
}

struct Ctx {
    tr: Transport,
    ev: VecDeque<NoteEvent<()>>,
}
impl ProcessContext<NyashkSynth> for Ctx {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Vst3
    }
    fn execute_background(&self, _t: ()) {}
    fn execute_gui(&self, _t: ()) {}
    fn transport(&self) -> &Transport {
        &self.tr
    }
    fn next_event(&mut self) -> Option<NoteEvent<()>> {
        self.ev.pop_front()
    }
    fn send_event(&mut self, _e: NoteEvent<()>) {}
    fn set_latency_samples(&self, _s: u32) {}
    fn set_current_voice_capacity(&self, _c: u32) {}
}

fn transport(fs: f32) -> Transport {
    // Transport has crate-private fields: start from all-zero (= None / false / 0) and set the public ones
    let mut t: Transport = unsafe { std::mem::zeroed() };
    t.sample_rate = fs;
    t.tempo = Some(120.0);
    t.playing = true;
    t
}

/// Renders `blocks` blocks of `bs` samples; `events(block)` gives the host events of each block.
fn run(p: &mut NyashkSynth, fs: f32, bs: usize, blocks: usize, events: impl Fn(usize) -> Vec<NoteEvent<()>>) -> Vec<f32> {
    let mut out = Vec::new();
    let (mut l, mut r) = (vec![0.0f32; bs], vec![0.0f32; bs]);
    let mut aux = AuxiliaryBuffers { inputs: &mut [], outputs: &mut [] };
    for b in 0..blocks {
        let mut buf = Buffer::default();
        unsafe {
            buf.set_slices(bs, |s| {
                s.clear();
                s.push(&mut l[..]);
                s.push(&mut r[..]);
            });
        }
        let mut ctx = Ctx { tr: transport(fs), ev: events(b).into() };
        p.process(&mut buf, &mut aux, &mut ctx);
        out.extend_from_slice(&l);
    }
    out
}

fn new_plugin(fs: f32, bs: u32) -> NyashkSynth {
    let mut p = NyashkSynth::default();
    let layout = NyashkSynth::AUDIO_IO_LAYOUTS[0];
    let cfg = BufferConfig { sample_rate: fs, min_buffer_size: None, max_buffer_size: bs, process_mode: ProcessMode::Realtime };
    assert!(p.initialize(&layout, &cfg, &mut Init));
    p.reset();
    p
}


fn set(p: &NyashkSynth, vals: &[(&str, &str)]) {
    let map = p.params().param_map();
    for (id, v) in vals {
        let (_, ptr, _) = map.iter().find(|(i, _, _)| i == id).unwrap_or_else(|| panic!("no param {id}"));
        unsafe {
            let n = ptr.string_to_normalized_value(v).unwrap_or_else(|| panic!("{id}: bad value {v}"));
            ptr.set_normalized_value(n);
        }
    }
}

fn base() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = vec![];
    let mut s = |a: &str, b: &str| v.push((a.to_string(), b.to_string()));
    for o in ["a", "b", "c"] {
        s(&format!("{o}_on"), "On");
    }
    s("b_pos", "30%");
    s("c_pos", "70%");
    s("c_tb", "Vowels");
    s("sub_on", "On");
    s("sub_lv", "40%");
    s("noi_lv", "30%");
    s("noi_ty", "Pink");
    s("fl_cut", "3000");
    s("fl_res", "30%");
    s("fl_kt", "30%");
    s("f2_fl_on", "On");
    s("f2_fl_cut", "6000");
    let srcs = ["LFO 1", "LFO 2", "LFO 3", "LFO 4", "LFO 5", "LFO 6", "LFO 7", "LFO 8", "Env 2", "Env 3", "Env 4", "Macro 1", "Macro 2", "Mod Wheel", "Aftertouch", "Velocity"];
    let dsts = ["A Position", "B Position", "Cutoff", "A Pitch", "Resonance", "C Position", "Pan", "Volume", "Filter 2 Cutoff", "B Pitch", "C Level", "A Level", "B Level", "Noise Level", "Sub Level", "Drive"];
    for k in 0..16 {
        s(&format!("ms_{}", k + 1), srcs[k]);
        s(&format!("md_{}", k + 1), dsts[k]);
        s(&format!("ma_{}", k + 1), "+30");
    }
    for b in ["", "b2_"] {
        for fx in ["hy", "ds", "fg", "ph", "ch", "dl", "cp", "rv", "eq", "ff", "bd", "ut"] {
            s(&format!("{b}{fx}_on"), "On");
        }
    }
    v
}

fn render(vals: &[(String, String)], tweak: Option<(&str, f32)>) -> Vec<f32> {
    let fs = 48000.0;
    let bs = 256usize;
    let mut p = NyashkSynth::default();
    let v: Vec<(&str, &str)> = vals.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    set(&p, &v);
    if let Some((id, n)) = tweak {
        let map = p.params().param_map();
        let (_, ptr, _) = map.iter().find(|(i, _, _)| i == id).unwrap();
        unsafe { ptr.set_normalized_value(n) };
    }
    let layout = NyashkSynth::AUDIO_IO_LAYOUTS[0];
    let cfg = BufferConfig { sample_rate: fs, min_buffer_size: None, max_buffer_size: bs as u32, process_mode: ProcessMode::Realtime };
    assert!(p.initialize(&layout, &cfg, &mut Init));
    p.reset();
    run(&mut p, fs, bs, 280, |b| match b {
        2 => [48u8, 60, 67].iter().map(|&n| NoteEvent::NoteOn { timing: 0, voice_id: None, channel: 0, note: n, velocity: 0.8 }).collect(),
        60 => vec![NoteEvent::MidiPitchBend { timing: 0, channel: 0, value: 0.8 }, NoteEvent::MidiCC { timing: 0, channel: 0, cc: 1, value: 0.7 }, NoteEvent::MidiChannelPressure { timing: 0, channel: 0, pressure: 0.6 }],
        100 => [72u8].iter().map(|&n| NoteEvent::NoteOn { timing: 7, voice_id: None, channel: 0, note: n, velocity: 0.5 }).collect(),
        150 => [48u8, 60, 67, 72].iter().map(|&n| NoteEvent::NoteOff { timing: 0, voice_id: None, channel: 0, note: n, velocity: 0.0 }).collect(),
        _ => vec![],
    })
}

#[test]
#[ignore]
fn dead_control_scan() {
    let extra: Vec<(String, String)> = std::env::var("CTX").ok().map(|c| c.split(';').filter(|x| !x.is_empty()).map(|kv| { let (a, b) = kv.split_once('=').unwrap(); (a.to_string(), b.to_string()) }).collect()).unwrap_or_default();
    let only = std::env::var("ONLY").ok();
    let mut vals = base();
    vals.extend(extra);
    let probe = NyashkSynth::default();
    let ids: Vec<String> = probe.params().param_map().iter().map(|(i, _, _)| i.clone()).collect();
    let r0 = render(&vals, None);
    let e0: f32 = r0.iter().map(|x| x * x).sum::<f32>().max(1e-12);
    for id in ids {
        if let Some(o) = &only {
            if !o.split(',').any(|pre| id.starts_with(pre)) {
                continue;
            }
        }
        let a = render(&vals, Some((&id, 0.15)));
        let b = render(&vals, Some((&id, 0.85)));
        let d: f32 = a.iter().zip(&b).map(|(x, y)| (x - y).powi(2)).sum();
        let db = 10.0 * (d / e0).max(1e-30).log10();
        if db < -100.0 {
            println!("DEAD {id}  ({db:.0} dB)");
        }
    }
}

