//! The lower half of the window: macros, envelope, LFO, velocity / note curves and voicing,
//! and under them the performance bar (wheels, CLIP, ARP, keyboard, portamento, OSC MAPPING).

use super::*;
use crate::params::MAP_NAMES;

fn txt(ui: &Ui, pos: Pos2, a: Align2, t: &str, size: f32, col: Color32) {
    ui.painter().text(pos, a, t, mono(size), col);
}

fn rc(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
}

/// A tick box with its name. Returns true when clicked.
fn check(ui: &mut Ui, r: Rect, label: &str, on: bool, tip: &str) -> bool {
    let resp = ui.interact(r, egui::Id::new(("chk", label, r.min.x as i32, r.min.y as i32)), Sense::click()).on_hover_text(tip);
    let b = Rect::from_center_size(Pos2::new(r.left() + 8.0, r.center().y), Vec2::splat(12.0));
    ui.painter().rect_filled(b, rad(3), if on { ACCENT() } else { shade(-0.023) });
    ui.painter().rect_stroke(b, rad(3), Stroke::new(1.0_f32, if resp.hovered() { WHITE() } else { LINE() }), StrokeKind::Inside);
    txt(ui, Pos2::new(b.right() + 7.0, r.center().y), Align2::LEFT_CENTER, label, 10.0, if on { WHITE() } else { DIM() });
    resp.clicked()
}

/// A small value box: drag up / down or use the mouse wheel. Returns the steps moved and
/// whether it was double-clicked.
fn num_box(ui: &mut Ui, id: &str, r: Rect, text: &str, tip: &str) -> (i32, bool) {
    let resp = ui.interact(r, egui::Id::new(id), Sense::click_and_drag()).on_hover_text(tip);
    let key = egui::Id::new((id, "acc"));
    let mut move_by = 0.0;
    if resp.dragged() {
        move_by -= resp.drag_delta().y / 8.0;
    }
    if resp.hovered() {
        move_by += ui.input(|i| i.smooth_scroll_delta.y) / 30.0;
    }
    let mut steps = 0;
    if move_by != 0.0 {
        let acc = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(0.0) + move_by;
        steps = acc.trunc() as i32;
        ui.data_mut(|d| d.insert_temp(key, acc.fract()));
    }
    if resp.clicked() && !resp.double_clicked() {
        if let Some(pt) = resp.interact_pointer_pos() {
            steps += if pt.y < r.center().y { 1 } else { -1 };
        }
    }
    dark_box(ui, r);
    if resp.hovered() || resp.dragged() {
        ui.painter().rect_stroke(r, rad(4), Stroke::new(1.0_f32, WHITE()), StrokeKind::Inside);
    }
    txt(ui, r.center(), Align2::CENTER_CENTER, text, 11.0, WHITE());
    (steps, resp.double_clicked())
}

/// A square that shows a response curve; drag up / down to bend it, double-click for a straight line.
fn curve_box(ui: &mut Ui, setter: &ParamSetter, prm: &FloatParam, r: Rect, id: &str, tip: &str) {
    let resp = ui.interact(r, egui::Id::new(id), Sense::click_and_drag()).on_hover_text(tip);
    if resp.drag_started() {
        setter.begin_set_parameter(prm);
    }
    if resp.dragged() {
        setter.set_parameter(prm, (prm.value() - resp.drag_delta().y / (r.height() * 0.8)).clamp(-1.0, 1.0));
    }
    if resp.drag_stopped() {
        setter.end_set_parameter(prm);
    }
    if resp.double_clicked() {
        reset(setter, prm);
    }
    dark_box(ui, r);
    let pa = ui.painter().with_clip_rect(r.shrink(1.0));
    for k in 1..4 {
        let f = k as f32 / 4.0;
        pa.vline(r.left() + r.width() * f, r.top()..=r.bottom(), Stroke::new(1.0_f32, shade(0.051)));
        pa.hline(r.left()..=r.right(), r.top() + r.height() * f, Stroke::new(1.0_f32, shade(0.051)));
    }
    let at = |x: f32| Pos2::new(r.left() + 3.0 + (r.width() - 6.0) * x, r.bottom() - 3.0 - (r.height() - 6.0) * crate::engine::shape_unit(x, prm.value()));
    pa.add(egui::Shape::line((0..=48).map(|k| at(k as f32 / 48.0)).collect(), PathStroke::new(1.8_f32, ACCENT())));
    pa.circle_filled(at(0.5), 3.5, WHITE());
}

// ------------------------------------------------------------------ left column

pub fn macros(ui: &mut Ui, setter: &ParamSetter, p: &SynthParams, st: &mut Gui, r: Rect, now: f64) {
    module_back(ui, r);
    let msrc = [ModSrc::Macro1, ModSrc::Macro2, ModSrc::Macro3, ModSrc::Macro4, ModSrc::Macro5, ModSrc::Macro6, ModSrc::Macro7, ModSrc::Macro8];
    let cw = (r.width() - 8.0) / 2.0;
    // 1-4 in the left column, 5-8 in the right one
    for (i, m) in p.macros().iter().enumerate() {
        let x = r.left() + 4.0 + cw * (i / 4) as f32;
        let y = r.top() + 5.0 + 50.0 * (i % 4) as f32;
        mdst(ModDst::from_index(ModDst::Mac1 as usize + i));
        crate::ui::bare_next();
        knob_r(ui, setter, *m, "", rc(x, y, cw, 30.0), "Macro: drag its name onto knobs, then this one knob moves them all", false, 12.0);
        let cr = rc(x + 3.0, y + 30.0, cw - 6.0, 17.0);
        if st.mac_edit.as_ref().is_some_and(|(k, _)| *k == i) {
            let mut done = false;
            if let Some((_, t)) = st.mac_edit.as_mut() {
                let te = egui::TextEdit::singleline(t).font(mono(9.5)).margin(egui::Margin::symmetric(3, 1)).char_limit(14);
                let resp = ui.put(cr, te);
                if !resp.has_focus() && !resp.lost_focus() {
                    resp.request_focus();
                }
                done = resp.lost_focus();
            }
            if done {
                if let Some((k, t)) = st.mac_edit.take() {
                    if !ui.input(|inp| inp.key_pressed(egui::Key::Escape)) {
                        crate::params::set_macro_name(p, k, &t);
                    }
                }
            }
        } else {
            let name = crate::params::macro_name(p, i);
            let resp = source_chip(ui, setter, p, st, cr, &name, msrc[i], "Macro (double-click to rename)", now);
            if resp.double_clicked() {
                st.mac_edit = Some((i, if name.starts_with("MACRO ") { String::new() } else { name }));
            }
        }
    }
    ui.painter().hline(r.left() + 6.0..=r.right() - 6.0, r.top() + 208.0, Stroke::new(1.0_f32, LINE()));
    let chips: [(&str, ModSrc, &str); 10] = [
        ("AFTER", ModSrc::Aftertouch, "Channel aftertouch"),
        ("WHEEL", ModSrc::ModWheel, "Mod wheel (CC1)"),
        ("BEND", ModSrc::Bend, "Pitch wheel"),
        ("RAND", ModSrc::Random, "Random value per note"),
        ("OSC A", ModSrc::OscA, "Output of oscillator A"),
        ("OSC B", ModSrc::OscB, "Output of oscillator B"),
        ("OSC C", ModSrc::OscC, "Output of oscillator C"),
        ("FILT 1", ModSrc::Filt1, "Output of filter 1"),
        ("FILT 2", ModSrc::Filt2, "Output of filter 2"),
        ("LANE", ModSrc::ClipLane, "Automation lane of the active clip"),
    ];
    let w = (r.width() - 12.0) / 3.0;
    for (n, (label, src, tip)) in chips.iter().enumerate() {
        let rr = rc(r.left() + 6.0 + w * (n % 3) as f32 + 1.0, r.top() + 213.0 + 23.0 * (n / 3) as f32, w - 3.0, 19.0);
        source_chip(ui, setter, p, st, rr, label, *src, tip, now);
    }
}

// ------------------------------------------------------------------ envelope

pub fn env_module(ui: &mut Ui, setter: &ParamSetter, p: &SynthParams, meters: &Meters, st: &mut Gui, r: Rect) {
    let bpm = f32::from_bits(meters.bpm.load(std::sync::atomic::Ordering::Relaxed));
    module_bg(ui, r);
    let tabs = [ModSrc::Env1, ModSrc::Env2, ModSrc::Env3, ModSrc::Env4];
    for (k, src) in tabs.iter().enumerate() {
        let tr = rc(r.left() + 6.0 + k as f32 * 61.0, r.top() + 6.0, 59.0, 24.0);
        if mod_tab_chip(ui, p, tr, &format!("ENV {}", k + 1), *src, st.env_tab == k, ACCENT(), if k == 0 { "Envelope 1: the volume of every note" } else { "Envelope" }) {
            st.env_tab = k;
        }
    }
    let i = st.env_tab.min(3);
    let envs: [&EnvParams; 4] = [&p.e1, &p.e2, &p.e3, &p.e4];
    let e = envs[i];
    if pill_tip(ui, rc(r.right() - 134.0, r.top() + 7.0, 34.0, 20.0), if e.sync.value() { "BPM" } else { "MS" }, e.sync.value(), "BPM: the envelope times follow the song tempo (note lengths). MS: free time.") {
        set_b(setter, &e.sync, !e.sync.value());
    }
    if pill_tip(ui, rc(r.right() - 96.0, r.top() + 7.0, 88.0, 20.0), "INV.LEGATO", e.relegato.value(), "Restart this envelope on every note even in Legato mode") {
        set_b(setter, &e.relegato, !e.relegato.value());
    }
    env_curve(ui, setter, e, Rect::from_min_max(Pos2::new(r.left() + 8.0, r.top() + 36.0), Pos2::new(r.right() - 8.0, r.bottom() - 112.0)), &format!("envbig{i}"));
    let ks: [(&FloatParam, &str, &str); 6] = [
        (&e.attack, "ATK", "Attack time"),
        (&e.hold, "HOLD", "Time the level is held at the top"),
        (&e.decay, "DEC", "Decay time"),
        (&e.sustain, "SUS", "Sustain level"),
        (&e.release, "REL", "Release time"),
        (&e.delay, "DELAY", "Time before the attack starts"),
    ];
    let kw = (r.width() - 16.0) / ks.len() as f32;
    for (k, (prm, lab, tip)) in ks.iter().enumerate() {
        let x = r.left() + 8.0 + kw * k as f32;
        let note = if e.sync.value() && k != 3 { crate::params::env_snap(prm.value(), bpm).1 } else { None };
        next_value_text(note);
        let val = note.map(str::to_string).unwrap_or_else(|| prm.normalized_value_to_string(prm.unmodulated_normalized_value(), true));
        txt(ui, Pos2::new(x + kw * 0.5, r.bottom() - 98.0), Align2::CENTER_CENTER, &val, 10.0, ACCENT());
        knob_r(ui, setter, *prm, lab, rc(x, r.bottom() - 82.0, kw, 76.0), tip, false, 20.0);
    }
}

// ------------------------------------------------------------------ LFO

fn anchor_button(ui: &mut Ui, r: Rect, on: bool) -> bool {
    let resp = ui.interact(r, egui::Id::new("lfo_anchor"), Sense::click()).on_hover_text("Anchor: the LFO follows the song position, so the song sounds the same from any place (overrides TRIG while playing)");
    let col = if on { ACCENT() } else if resp.hovered() { WHITE() } else { DIM() };
    dark_box(ui, r);
    if on {
        ui.painter().rect_stroke(r, rad(4), Stroke::new(1.0_f32, ACCENT()), StrokeKind::Inside);
    }
    let pa = ui.painter();
    let c = r.center();
    let s = Stroke::new(1.7_f32, col);
    pa.circle_stroke(Pos2::new(c.x, c.y - 8.0), 2.8, s);
    pa.line_segment([Pos2::new(c.x, c.y - 5.0), Pos2::new(c.x, c.y + 10.0)], s);
    pa.line_segment([Pos2::new(c.x - 5.0, c.y - 1.5), Pos2::new(c.x + 5.0, c.y - 1.5)], s);
    let arc: Vec<Pos2> = (0..=16).map(|k| { let a = std::f32::consts::PI * (0.08 + 0.84 * k as f32 / 16.0); Pos2::new(c.x + 9.5 * a.cos(), c.y + 0.5 + 9.5 * a.sin()) }).collect();
    pa.add(egui::Shape::line(arc, PathStroke::new(1.7_f32, col)));
    resp.clicked()
}

/// (straight, triplet, dotted) of every note length of the synced LFO rate.
const FAMILIES: [(Option<Div>, Option<Div>, Option<Div>); 5] = [
    (Some(Div::D32), Some(Div::D32T), None),
    (Some(Div::D16), Some(Div::D16T), Some(Div::D16D)),
    (Some(Div::D8), Some(Div::D8T), Some(Div::D8D)),
    (Some(Div::D4), Some(Div::D4T), Some(Div::D4D)),
    (Some(Div::D2), Some(Div::D2T), Some(Div::D2D)),
];

/// TRIP (kind 1) / DOT (kind 2) button: is it on, and what the rate becomes when clicked.
fn feel(d: Div, kind: usize) -> (bool, Option<Div>) {
    for (s, t, dt) in FAMILIES {
        let mine = if kind == 1 { t } else { dt };
        if mine == Some(d) {
            return (true, s);
        }
        if s == Some(d) || t == Some(d) || dt == Some(d) {
            return (false, mine);
        }
    }
    (false, None)
}

pub fn lfo_module(ui: &mut Ui, setter: &ParamSetter, p: &SynthParams, shared: &Shared, meters: &Meters, st: &mut Gui, r: Rect) {
    module_bg(ui, r);
    let tw = ((r.width() - 12.0) / 8.0 - 2.0).min(66.0);
    for k in 0..8 {
        let tr = rc(r.left() + 6.0 + k as f32 * (tw + 2.0), r.top() + 6.0, tw, 24.0);
        if mod_tab_chip(ui, p, tr, &format!("LFO {}", k + 1), lfo_src(k), st.lfo_tab == k, MODC(), "LFO") {
            st.lfo_tab = k;
        }
    }
    let i = st.lfo_tab.min(7);
    let l = &p.lfo[i];
    let (x, w) = (r.left() + 8.0, r.width() - 16.0);
    crate::menus::enum_menu(ui, setter, &l.shape, &format!("lfoshape{i}"), rc(x, r.top() + 36.0, 170.0, 22.0), 11.0, crate::menus::lfo_cat);
    if pill_tip(ui, rc(x + w - 124.0, r.top() + 36.0, 60.0, 22.0), "TRIG", l.trig.value(), "Restart the LFO on every note (off = free running, shared by all notes)") {
        set_b(setter, &l.trig, !l.trig.value());
    }
    if pill_tip(ui, rc(x + w - 60.0, r.top() + 36.0, 60.0, 22.0), "1-SHOT", l.oneshot.value(), "Play a single cycle and hold the end value (needs TRIG)") {
        set_b(setter, &l.oneshot, !l.oneshot.value());
    }
    lfo_curve(ui, p, shared, meters, st, i, Rect::from_min_max(Pos2::new(x, r.top() + 62.0), Pos2::new(x + w, r.bottom() - 90.0)));

    // one row of controls under the curve
    let y = r.bottom() - 82.0;
    let label_y = r.bottom() - 13.0;
    if anchor_button(ui, rc(x + 2.0, y + 8.0, 42.0, 38.0), l.host.value()) {
        set_b(setter, &l.host, !l.host.value());
    }
    txt(ui, Pos2::new(x + 23.0, label_y), Align2::CENTER_CENTER, "HOST", 9.5, if l.host.value() { WHITE() } else { DIM() });
    let sync = l.sync.value();
    if pill_tip(ui, rc(x + 56.0, y + 16.0, 38.0, 22.0), "BPM", sync, "Rate in note lengths of the song tempo") {
        set_b(setter, &l.sync, true);
    }
    if pill_tip(ui, rc(x + 95.0, y + 16.0, 32.0, 22.0), "HZ", !sync, "Rate in Hertz") {
        set_b(setter, &l.sync, false);
    }
    let vr = rc(x + 196.0, y + 14.0, 72.0, 26.0);
    crate::ui::bare_next();
    let val = if sync {
        knob_r(ui, setter, &l.div, "", rc(x + 134.0, y + 4.0, 56.0, 56.0), "LFO rate", false, 20.0);
        l.div.normalized_value_to_string(l.div.unmodulated_normalized_value(), true)
    } else {
        knob_r(ui, setter, &l.rate, "", rc(x + 134.0, y + 4.0, 56.0, 56.0), "LFO rate", false, 20.0);
        l.rate.normalized_value_to_string(l.rate.unmodulated_normalized_value(), true)
    };
    dark_box(ui, vr);
    txt(ui, vr.center(), Align2::CENTER_CENTER, &val, 11.0, WHITE());
    txt(ui, Pos2::new(x + 162.0, label_y), Align2::CENTER_CENTER, "RATE", 9.5, DIM());
    for (k, name, kind, tip) in [(0.0, "3", 1usize, "Triplet"), (1.0, ".", 2, "Dotted")] {
        let (on, next) = feel(l.div.value(), kind);
        let br = rc(x + 278.0 + 40.0 * k, y + 14.0, 36.0, 26.0);
        if pill_tip(ui, br, name, on && sync, tip) {
            if let (true, Some(d)) = (sync, next) {
                set_e(setter, &l.div, d);
            }
        }
        txt(ui, Pos2::new(br.center().x, label_y), Align2::CENTER_CENTER, if kind == 1 { "TRIP" } else { "DOT" }, 9.5, DIM());
    }
    let ks: [(&FloatParam, &str, &str); 4] = [
        (&l.rise, "RISE", "Fade-in time of the LFO after each note starts"),
        (&l.delay, "DELAY", "Wait this long after the note starts before the LFO begins"),
        (&l.smooth, "SMOOTH", "Smooths the LFO output"),
        (&l.phase, "PHASE", "Start phase of the LFO"),
    ];
    let kx = x + 362.0;
    let kw = (x + w - kx) / 4.0;
    for (k, (prm, lab, tip)) in ks.iter().enumerate() {
        knob_r(ui, setter, *prm, lab, rc(kx + kw * k as f32, y - 2.0, kw, 76.0), tip, false, 20.0);
    }
}

// ------------------------------------------------------------------ velocity / note curves, voicing

pub fn voicing_module(ui: &mut Ui, setter: &ParamSetter, p: &SynthParams, meters: &Meters, st: &mut Gui, r: Rect, now: f64) {
    module_back(ui, r);
    let w = (r.width() - 12.0) / 2.0;
    for (k, (n, src, tip)) in [("VELO", ModSrc::Vel, "Note velocity"), ("NOTE", ModSrc::Key, "Note pitch")].iter().enumerate() {
        let tr = rc(r.left() + 5.0 + (w + 2.0) * k as f32, r.top() + 6.0, w, 22.0);
        let resp = source_chip(ui, setter, p, st, tr, n, *src, tip, now);
        if resp.clicked() {
            st.curve_tab = k;
        }
        if st.curve_tab == k {
            ui.painter().rect_filled(rc(tr.left() + 8.0, tr.bottom() + 1.0, tr.width() - 16.0, 2.0), rad(1), ACCENT());
        }
    }
    let side = (r.width() - 16.0).min(r.height() - 140.0);
    let cr = rc(r.center().x - side * 0.5, r.top() + 36.0, side, side);
    if st.curve_tab == 0 {
        curve_box(ui, setter, &p.velo_curve, cr, "velo_curve", "How velocity becomes modulation: drag up / down to bend, double-click for a straight line");
    } else {
        curve_box(ui, setter, &p.note_curve, cr, "note_curve", "How the note pitch becomes modulation: drag up / down to bend, double-click for a straight line");
    }
    let y = cr.bottom() + 12.0;
    txt(ui, Pos2::new(r.left() + 10.0, y), Align2::LEFT_CENTER, "VOICING", 11.0, WHITE());
    ui.painter().hline(r.left() + 8.0..=r.right() - 8.0, y + 12.0, Stroke::new(1.0_f32, LINE()));
    // MONO and LEGATO are independent; together they map to the three voice modes of the engine
    let mono_on = p.vmode.value() != VoiceMode::Poly;
    let legato_on = p.vmode.value() == VoiceMode::Legato || (!mono_on && p.poly_legato.value());
    let set = |mono: bool, legato: bool| {
        set_e(setter, &p.vmode, match (mono, legato) { (false, _) => VoiceMode::Poly, (true, false) => VoiceMode::Mono, (true, true) => VoiceMode::Legato });
        set_b(setter, &p.poly_legato, legato && !mono);
    };
    if check(ui, rc(r.left() + 10.0, y + 22.0, 76.0, 20.0), "MONO", mono_on, "One voice. Off = every note has its own voice") {
        set(!mono_on, legato_on);
    }
    if check(ui, rc(r.left() + 10.0, y + 52.0, 76.0, 20.0), "LEGATO", legato_on, "Tied notes do not restart the envelopes. Works with MONO and without it") {
        set(mono_on, !legato_on);
    }
    txt(ui, Pos2::new(r.right() - 84.0, y + 32.0), Align2::LEFT_CENTER, "POLY", 10.0, DIM());
    let (d, dbl) = num_box(ui, "poly_box", rc(r.right() - 50.0, y + 21.0, 40.0, 22.0), &p.poly.value().to_string(), "Maximum number of simultaneous notes");
    if dbl {
        set_i(setter, &p.poly, p.poly.default_plain_value());
    } else if d != 0 {
        set_i(setter, &p.poly, p.poly.value() + d);
    }
    let vr = rc(r.right() - 84.0, y + 52.0, 74.0, 20.0);
    dark_box(ui, vr);
    let max = if mono_on { 1 } else { p.poly.value() };
    txt(ui, vr.center(), Align2::CENTER_CENTER, &format!("{} / {}", meters.voices(), max), 10.5, WHITE());
}

// ------------------------------------------------------------------ bottom bar

/// CLIP / ARP: power, a button that opens the editor and one little octave whose keys pick the slot.
fn slot_block(ui: &mut Ui, setter: &ParamSetter, st: &mut Gui, r: Rect, name: &str, on: &BoolParam, slot: &IntParam) {
    module_back(ui, r);
    power_btn(ui, setter, on, Pos2::new(r.left() + 13.0, r.top() + 13.0), &format!("{name} on / off"));
    if pill_tip(ui, rc(r.left() + 26.0, r.top() + 3.0, r.width() - 30.0, 20.0), name, st.tab == 4, &format!("Open / close the {name} editor")) {
        st.tab = if st.tab == 4 { 0 } else { 4 };
    }
    let k = rc(r.left() + 4.0, r.top() + 30.0, r.width() - 8.0, r.height() - 34.0);
    let ww = k.width() / 7.0;
    let white = [0, 2, 4, 5, 7, 9, 11];
    let black = [(1, 1.0f32), (3, 2.0), (6, 4.0), (8, 5.0), (10, 6.0)];
    let wr = |i: usize| rc(k.left() + ww * i as f32 + 0.5, k.top(), ww - 1.0, k.height());
    let br = |pos: f32| rc(k.left() + ww * pos - ww * 0.33, k.top(), ww * 0.66, k.height() * 0.6);
    let resp = ui.interact(k, egui::Id::new(("slots", name)), Sense::click()).on_hover_text(format!("Each key is one of the 12 {name} patterns"));
    let mut hit = None;
    if resp.clicked() {
        if let Some(pt) = resp.interact_pointer_pos() {
            hit = black.iter().find(|(_, x)| br(*x).contains(pt)).map(|(s, _)| *s).or_else(|| (0..7).find(|i| wr(*i).contains(pt)).map(|i| white[i]));
        }
    }
    if let Some(s) = hit {
        set_i(setter, slot, s as i32 + 1);
    }
    let sel = (slot.value() - 1) as usize;
    let pa = ui.painter();
    for (i, s) in white.iter().enumerate() {
        pa.rect_filled(wr(i), rad(2), if *s == sel { ACCENT() } else { shade(0.70) });
    }
    for (s, x) in black {
        pa.rect_filled(br(x), rad(2), if s == sel { ACCENT() } else { shade(-0.023) });
    }
}

pub fn bottom_bar(ui: &mut Ui, setter: &ParamSetter, p: &SynthParams, meters: &Meters, st: &mut Gui, o: Pos2) {
    let y = o.y + theme::BAR_Y;
    let h = theme::BAR_H;
    // wheels with the two bend ranges between them
    let wr = rc(o.x + 14.0, y, 136.0, h);
    module_back(ui, wr);
    let bend = f32::from_bits(meters.bend_val.load(std::sync::atomic::Ordering::Relaxed));
    let modw = f32::from_bits(meters.mod_val.load(std::sync::atomic::Ordering::Relaxed));
    wheel(ui, rc(wr.left() + 10.0, y + 8.0, 24.0, h - 16.0), "wheel_bend", bend * 0.5 + 0.5, &meters.gui_bend, Some(0.5), "Pitch wheel (follows your keyboard, springs back)");
    let (d, _) = num_box(ui, "bend_up", rc(wr.left() + 44.0, y + 16.0, 44.0, 24.0), &p.bend.value().to_string(), "Pitch-bend range up, semitones (drag)");
    if d != 0 {
        set_i(setter, &p.bend, p.bend.value() + d);
    }
    let down = if p.bend_link.value() { p.bend.value() } else { p.bend_dn.value() };
    let (d, dbl) = num_box(ui, "bend_dn", rc(wr.left() + 44.0, y + 52.0, 44.0, 24.0), &format!("-{down}"), "Pitch-bend range down, semitones (drag). Double-click = same as up");
    if dbl {
        set_b(setter, &p.bend_link, true);
    } else if d != 0 {
        set_i(setter, &p.bend_dn, down - d);
        set_b(setter, &p.bend_link, false);
    }
    wheel(ui, rc(wr.left() + 100.0, y + 8.0, 24.0, h - 16.0), "wheel_mod", modw, &meters.gui_mod, None, "Mod wheel (CC 1). Drag the WHEEL chip onto any knob to use it.");

    slot_block(ui, setter, st, rc(o.x + 156.0, y, 104.0, h), "CLIP", &p.clip_on, &p.clip_sel);
    slot_block(ui, setter, st, rc(o.x + 264.0, y, 104.0, h), "ARP", &p.arp_on, &p.arp_sel);

    // the strip over the keys
    let tr = rc(o.x + 374.0, y, 862.0, 24.0);
    module_back(ui, tr);
    let lab = |ui: &Ui, x: f32, t: &str| txt(ui, Pos2::new(tr.left() + x, tr.center().y), Align2::LEFT_CENTER, t, 9.5, DIM());
    let bx = |x: f32, w: f32| rc(tr.left() + x, tr.top() + 2.0, w, 20.0);
    lab(ui, 8.0, "TRANSPOSE");
    let t = p.kb_transpose.value();
    let (d, dbl) = num_box(ui, "tb_semi", bx(78.0, 42.0), &format!("{t:+}"), "Transpose in semitones (MIDI input and the on-screen keys)");
    if dbl {
        set_i(setter, &p.kb_transpose, 0);
    } else if d != 0 {
        set_i(setter, &p.kb_transpose, t + d);
    }
    lab(ui, 130.0, "OCT");
    let oc = p.kb_octave.value();
    let (d, dbl) = num_box(ui, "tb_oct", bx(158.0, 36.0), &format!("{oc:+}"), "Keyboard octave shift");
    if dbl {
        set_i(setter, &p.kb_octave, 0);
    } else if d != 0 {
        set_i(setter, &p.kb_octave, oc + d);
    }
    lab(ui, 208.0, "KEY");
    const KEYS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let items = KEYS.iter().enumerate().map(|(k, n)| crate::menus::Item { label: n.to_string(), id: k, on: p.key_root.value() == k as i32 }).collect();
    let groups = [crate::menus::Group { name: String::new(), items }];
    if let Some(k) = crate::menus::cat_menu(ui, "tb_key", bx(236.0, 52.0), KEYS[p.key_root.value().clamp(0, 11) as usize], 11.0, &groups, None) {
        set_i(setter, &p.key_root, k as i32);
    }
    lab(ui, 304.0, "SCALE");
    enum_combo(ui, setter, &p.key_scale, "tb_scale", bx(346.0, 150.0));
    lab(ui, 514.0, "SWING");
    let sw = p.arp_swing.value().max(p.clip_swing.value());
    let label = if sw < 0.005 { "OFF".to_string() } else { format!("{:.0}%", sw * 100.0) };
    let (d, dbl) = num_box(ui, "tb_swing", bx(558.0, 52.0), &label, "Swing of the arpeggiator and the clip (drag)");
    if dbl || d != 0 {
        let v = if dbl { 0.0 } else { (sw + d as f32 * 0.02).clamp(0.0, 1.0) };
        set_f(setter, &p.arp_swing, v);
        set_f(setter, &p.clip_swing, v);
    }
    if pill_tip(ui, bx(tr.width() - 130.0, 124.0), "OSC MAPPING", st.map_open, "Which keys and velocities play each oscillator") {
        st.map_open = !st.map_open;
    }
    keyboard(ui, p, meters, rc(tr.left() + 2.0, y + 30.0, tr.width() - 4.0, h - 32.0));

    // portamento
    let pr = rc(o.x + 1242.0, y, 202.0, h);
    module_back(ui, pr);
    if check(ui, rc(pr.left() + 14.0, y + 8.0, 80.0, 20.0), "ALWAYS", p.porta_always.value(), "Glide on every note. Off = only when you play legato (notes overlap)") {
        set_b(setter, &p.porta_always, !p.porta_always.value());
    }
    if check(ui, rc(pr.left() + 112.0, y + 8.0, 80.0, 20.0), "SCALED", p.porta_scaled.value(), "The glide time is per octave: small steps glide faster") {
        set_b(setter, &p.porta_scaled, !p.porta_scaled.value());
    }
    knob_r(ui, setter, &p.glide, "PORTA", rc(pr.left() + 28.0, y + 22.0, 64.0, 64.0), "Portamento (glide) time", false, 15.0);
    curve_box(ui, setter, &p.porta_curve, rc(pr.left() + 124.0, y + 32.0, 42.0, 42.0), "porta_curve", "Shape of the glide (drag; double-click = default)");
    txt(ui, Pos2::new(pr.left() + 145.0, y + 83.0), Align2::CENTER_CENTER, "CURVE", 9.5, DIM());
}

// ------------------------------------------------------------------ OSC MAPPING window

fn note_name(n: i32) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[(n % 12) as usize], n / 12 - 1)
}

pub fn map_window(ui: &mut Ui, setter: &ParamSetter, p: &SynthParams, meters: &Meters, st: &mut Gui, o: Pos2) {
    if !st.map_open {
        return;
    }
    const W: f32 = 1190.0;
    const H: f32 = 404.0;
    const LEFT: f32 = 136.0;
    let r = rc(o.x + (1460.0 - W) * 0.5, o.y + 250.0, W, H);
    let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
    egui::Area::new(egui::Id::new("osc_map")).order(egui::Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
        ui.allocate_rect(r, Sense::click_and_drag());
        module_back(ui, r);
        let col = palette().c[K::MAPPING];
        let pa = ui.painter().clone();
        pa.rect_filled(rc(r.left(), r.top(), W, 28.0), CornerRadius { nw: radu(6), ne: radu(6), sw: 0, se: 0 }, shade(0.085));
        pa.rect_stroke(r, rad(6), Stroke::new(1.0_f32, MID()), StrokeKind::Inside);
        txt(ui, Pos2::new(r.center().x, r.top() + 14.0), Align2::CENTER_CENTER, "OSC MAPPING", 12.0, WHITE());
        if pill_tip(ui, rc(r.right() - 30.0, r.top() + 4.0, 24.0, 20.0), "X", false, "Close (Esc)") {
            close = true;
        }
        let x0 = r.left() + LEFT;
        let bw = W - LEFT - 10.0;
        let vel = st.map_vel;
        let kw = bw / 128.0;
        let at = |n: f32| x0 + kw * n;
        let note_at = |x: f32| (((x - x0) / kw).floor() as i32).clamp(0, 127);
        txt(ui, Pos2::new(r.left() + 20.0, r.top() + 44.0), Align2::CENTER_CENTER, "FOLD", 9.5, DIM());
        txt(ui, Pos2::new(r.left() + 52.0, r.top() + 44.0), Align2::CENTER_CENTER, "WARP", 9.5, DIM());
        // the row under the pointer is shown on the piano
        let hover = ui.input(|i| i.pointer.hover_pos());
        let mut shown: Option<usize> = None;
        for (row, m) in p.map.iter().enumerate() {
            let y = r.top() + 58.0 + 40.0 * row as f32;
            let lane = rc(x0, y, bw, 34.0);
            pa.rect_filled(lane, rad(3), shade(if row % 2 == 0 { 0.012 } else { 0.028 }));
            let (lop, hip) = if vel { (&m.vlo, &m.vhi) } else { (&m.lo, &m.hi) };
            let (lo, hi) = (lop.value(), hip.value().max(lop.value()));
            if hover.is_some_and(|q| q.x > r.left() && q.x < r.right() && q.y >= y - 3.0 && q.y < y + 37.0) {
                shown = Some(row);
            }
            if check(ui, rc(r.left() + 12.0, y + 7.0, 17.0, 20.0), "", m.fold.value(), "FOLD: notes outside the key range are moved into it by octaves instead of being silent") {
                set_b(setter, &m.fold, !m.fold.value());
            }
            // the arpeggiator makes no sound of its own, so it has nothing to WARP with
            if row < 5 && check(ui, rc(r.left() + 44.0, y + 7.0, 17.0, 20.0), "", m.warp.value(), "WARP: outside its range the source is not heard, but it still works as the FM / AM / RM source of the others") {
                set_b(setter, &m.warp, !m.warp.value());
            }
            txt(ui, Pos2::new(x0 - 12.0, y + 17.0), Align2::RIGHT_CENTER, MAP_NAMES[row], 11.0, WHITE());
            let bar = Rect::from_min_max(Pos2::new(at(lo as f32), y + 10.0), Pos2::new(at(hi as f32 + 1.0), y + 24.0));
            let id = egui::Id::new(("maplane", row, vel));
            let resp = ui.interact(lane, id, Sense::click_and_drag()).on_hover_text("Click: move the nearer end here. Drag an end to resize, the middle to move. Double-click = full range");
            let near_lo = |x: f32| (x - bar.left()).abs() <= (x - bar.right()).abs();
            if resp.drag_started() {
                if let Some(pt) = ui.input(|i| i.pointer.press_origin()) {
                    let inside = pt.x > bar.left() + 14.0 && pt.x < bar.right() - 14.0;
                    // a full bar has nowhere to move: its middle resizes the nearer end
                    let part: u8 = if inside && !(lo == 0 && hi == 127) { 2 } else if near_lo(pt.x) { 0 } else { 1 };
                    ui.data_mut(|d| d.insert_temp(id, (part, note_at(pt.x) - lo)));
                }
            }
            if resp.dragged() {
                if let (Some(pt), Some((part, off))) = (resp.interact_pointer_pos(), ui.data(|d| d.get_temp::<(u8, i32)>(id))) {
                    let n = note_at(pt.x);
                    match part {
                        0 => set_i(setter, lop, n.min(hi)),
                        1 => set_i(setter, hip, n.max(lo)),
                        _ => {
                            let nl = (n - off).clamp(0, 127 - (hi - lo));
                            set_i(setter, lop, nl);
                            set_i(setter, hip, nl + hi - lo);
                        }
                    }
                }
            }
            if resp.double_clicked() {
                set_i(setter, lop, 0);
                set_i(setter, hip, 127);
            } else if resp.clicked() {
                if let Some(pt) = resp.interact_pointer_pos() {
                    let n = note_at(pt.x);
                    if near_lo(pt.x) {
                        set_i(setter, lop, n.min(hi));
                    } else {
                        set_i(setter, hip, n.max(lo));
                    }
                }
            }
            pa.rect_filled(bar, rad(3), if resp.hovered() || resp.dragged() { col } else { col.gamma_multiply(0.75) });
            for x in [bar.left() + 3.0, bar.right() - 3.0] {
                pa.line_segment([Pos2::new(x, bar.top() + 3.0), Pos2::new(x, bar.bottom() - 3.0)], Stroke::new(2.0_f32, shade(0.0)));
            }
            let s = if vel { format!("{lo} - {hi}") } else { format!("{} - {}", note_name(lo), note_name(hi)) };
            if lo != 0 || hi != 127 {
                txt(ui, Pos2::new(lane.right() - 6.0, y + 6.0), Align2::RIGHT_CENTER, &s, 9.0, WHITE());
            }
        }
        // ---- the piano (or the velocity ruler) under the bars
        let ky = r.top() + 58.0 + 40.0 * 6.0 + 6.0;
        let keys = rc(x0, ky, bw, 58.0);
        let row = shown.unwrap_or(1);
        let m = &p.map[row];
        let (lo, hi) = if vel { (m.vlo.value(), m.vhi.value()) } else { (m.lo.value(), m.hi.value()) };
        pa.rect_filled(keys, rad(3), palette().c[K::KEY_WHITE]);
        if vel {
            pa.rect_filled(Rect::from_min_max(Pos2::new(at(lo as f32), keys.top()), Pos2::new(at(hi as f32 + 1.0), keys.bottom())), rad(2), col.gamma_multiply(0.7));
            for v in [1, 16, 32, 48, 64, 80, 96, 112, 127] {
                txt(ui, Pos2::new(at(v as f32 + 0.5), keys.center().y), Align2::CENTER_CENTER, &v.to_string(), 10.0, shade(0.0));
            }
        } else {
            let black = |n: i32| matches!(n % 12, 1 | 3 | 6 | 8 | 10);
            for n in 0..128 {
                let kr = rc(at(n as f32), ky, kw, if black(n) { 36.0 } else { 58.0 });
                let inside = n >= lo && n <= hi;
                if meters.is_sounding(n as u8) {
                    pa.rect_filled(kr, rad(0), palette().c[K::KEY_DOWN]);
                } else {
                    pa.rect_filled(kr, rad(0), if black(n) { palette().c[K::KEY_BLACK] } else { palette().c[K::KEY_WHITE] });
                    if inside {
                        fade_top(&pa, kr, col, 0.85, 1.0);
                    }
                }
                if !black(n) && matches!(n % 12, 0 | 5) {
                    pa.vline(at(n as f32), ky..=keys.bottom(), Stroke::new(1.0_f32, shade(0.3)));
                }
            }
            for n in (0..128).step_by(12) {
                txt(ui, Pos2::new(at(n as f32) + 3.0, keys.bottom() + 11.0), Align2::LEFT_CENTER, &note_name(n), 9.5, DIM());
                pa.vline(at(n as f32), keys.bottom() + 2.0..=keys.bottom() + 18.0, Stroke::new(1.0_f32, LINE()));
            }
        }
        txt(ui, Pos2::new(x0 - 12.0, ky + 10.0), Align2::RIGHT_CENTER, MAP_NAMES[row], 9.5, DIM());
        if pill_tip(ui, rc(r.left() + 10.0, ky + 22.0, 54.0, 22.0), "KEY", !vel, "Edit key ranges") {
            st.map_vel = false;
        }
        if pill_tip(ui, rc(r.left() + 68.0, ky + 22.0, 54.0, 22.0), "VEL", vel, "Edit velocity ranges") {
            st.map_vel = true;
        }
        if pill_tip(ui, rc(r.left() + 10.0, ky + 50.0, 112.0, 22.0), "RESET ALL", false, "Every source on every key and velocity, FOLD and WARP off") {
            for m in &p.map {
                set_i(setter, &m.lo, 0);
                set_i(setter, &m.hi, 127);
                set_i(setter, &m.vlo, 0);
                set_i(setter, &m.vhi, 127);
                set_b(setter, &m.fold, false);
                set_b(setter, &m.warp, false);
            }
        }
    });
    if close {
        st.map_open = false;
    }
}

// ------------------------------------------------------------------ noise power, source outputs

/// NOISE on / off, with the same button as the other sources. Switching it on with nothing
/// chosen picks white noise at an audible level.
pub fn noise_power(ui: &mut Ui, setter: &ParamSetter, p: &SynthParams, c: Pos2) {
    let was = p.noise_on.value();
    let silent = p.noise_type.value() == NoiseType::None || p.noise_level.value() < 0.001;
    let clicked = crate::editor::power_btn_as(ui, c, was && !silent, "Noise on / off");
    if clicked {
        let on = !(was && !silent);
        set_b(setter, &p.noise_on, on);
        if on {
            if p.noise_type.value() == NoiseType::None {
                set_e(setter, &p.noise_type, NoiseType::White);
            }
            if p.noise_level.value() < 0.001 {
                set_f(setter, &p.noise_level, 0.25);
            }
        }
    }
}

/// The small button in a source's header and the popup it opens: through the filters
/// (with the balance between them) or straight to the output, plus the sends to the FX buses.
/// `row`: SUB, OSC A, B, C, NOISE.
pub fn out_button(ui: &mut Ui, setter: &ParamSetter, p: &SynthParams, st: &mut Gui, br: Rect, row: usize) {
    let flags: [&BoolParam; 2] = match row {
        0 => [&p.f1.fl_sub, &p.f2.fl_sub],
        1 => [&p.f1.fl_a, &p.f2.fl_a],
        2 => [&p.f1.fl_b, &p.f2.fl_b],
        3 => [&p.f1.fl_c, &p.f2.fl_c],
        _ => [&p.f1.fl_noise, &p.f2.fl_noise],
    };
    let o = &p.out[row];
    let filtered = flags[0].value() || flags[1].value();
    let open = st.out_pop == Some(row);
    if pill_tip(ui, br, if filtered { "F" } else { "M" }, open, "Output of this source: filter or main, and the sends to the FX buses") {
        st.out_pop = if open { None } else { Some(row) };
    }
    if !open {
        return;
    }
    let screen = ui.ctx().screen_rect();
    let x = (br.center().x - 80.0).clamp(screen.left() + 4.0, screen.right() - 164.0);
    let pr = rc(x, br.bottom() + 4.0, 160.0, if filtered { 186.0 } else { 112.0 });
    egui::Area::new(egui::Id::new(("outpop", row))).order(egui::Order::Foreground).fixed_pos(pr.min).show(ui.ctx(), |ui| {
        ui.allocate_rect(pr, Sense::click());
        ui.painter().rect_filled(pr, rad(6), PANEL2());
        ui.painter().rect_stroke(pr, rad(6), Stroke::new(1.0_f32, MID()), StrokeKind::Inside);
        if pill_tip(ui, rc(pr.left() + 8.0, pr.top() + 8.0, 70.0, 20.0), "FILTER", filtered, "Through the filters") && !filtered {
            set_b(setter, flags[0], true);
        }
        if pill_tip(ui, rc(pr.left() + 82.0, pr.top() + 8.0, 70.0, 20.0), "MAIN", !filtered, "Past the filters, straight to the output") && filtered {
            set_b(setter, flags[0], false);
            set_b(setter, flags[1], false);
        }
        let mut y = pr.top() + 36.0;
        if filtered {
            let bal = match (flags[0].value(), flags[1].value()) {
                (true, true) => o.bal.value(),
                (false, true) => 1.0,
                _ => 0.0,
            };
            // one knob: all the way left = filter 1 only, all the way right = filter 2 only
            let c = Pos2::new(pr.center().x, y + 28.0);
            let resp = ui.interact(Rect::from_center_size(c, Vec2::splat(48.0)), egui::Id::new(("outbal", row)), Sense::click_and_drag()).on_hover_text("Balance between filter 1 and filter 2 (drag; double-click = equal)");
            let mut to = None;
            if resp.dragged() {
                to = Some((bal - resp.drag_delta().y / 160.0 + resp.drag_delta().x / 160.0).clamp(0.0, 1.0));
            }
            if resp.double_clicked() {
                to = Some(0.5);
            }
            if let Some(v) = to {
                let (a, b) = (v < 0.995, v > 0.005);
                if flags[0].value() != a {
                    set_b(setter, flags[0], a);
                }
                if flags[1].value() != b {
                    set_b(setter, flags[1], b);
                }
                set_f(setter, &o.bal, v);
            }
            let pa = ui.painter();
            pa.circle_filled(c, 20.0, shade(0.085));
            pa.circle_stroke(c, 20.0, Stroke::new(1.0_f32, if resp.hovered() { WHITE() } else { LINE() }));
            let a = std::f32::consts::PI * (0.75 + 1.5 * bal);
            pa.line_segment([c + Vec2::new(a.cos(), a.sin()) * 6.0, c + Vec2::new(a.cos(), a.sin()) * 17.0], Stroke::new(3.0_f32, WHITE()));
            txt(ui, Pos2::new(c.x - 42.0, c.y + 10.0), Align2::CENTER_CENTER, "F1", 10.0, ACCENT());
            txt(ui, Pos2::new(c.x + 42.0, c.y + 10.0), Align2::CENTER_CENTER, "F2", 10.0, ACCENT());
            if p.fl_serial.value() && p.f1.fl_on.value() && flags[0].value() && flags[1].value() {
                txt(ui, Pos2::new(c.x, c.y + 30.0), Align2::CENTER_CENTER, "SER: 1 feeds 2", 8.5, DIM());
            }
            y += 70.0;
        }
        knob_s(ui, setter, &o.bus1, "BUS 1", cell(pr.left() + 10.0, y, 68.0), "Send straight into FX bus 1", false);
        knob_s(ui, setter, &o.bus2, "BUS 2", cell(pr.left() + 82.0, y, 68.0), "Send straight into FX bus 2", false);
    });
    let (press, at, esc) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos(), i.key_pressed(egui::Key::Escape)));
    if esc || (press && at.is_some_and(|q| !pr.contains(q) && !br.contains(q))) {
        st.out_pop = None;
    }
}
