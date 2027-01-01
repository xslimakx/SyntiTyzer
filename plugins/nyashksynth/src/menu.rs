//! The main menu (the button left of the preset name): presets, editing, files, the window.

use super::*;

const HOME: &str = "https://github.com/xslimakx/SyntiTyzer";
const W: f32 = 178.0;

#[derive(Clone, Copy)]
enum Act {
    Init,
    Open,
    Revert,
    SaveStart,
    Random,
    Hybrid,
    ResetLfo,
    ResetRoutes,
    Copy(usize, usize),
    Folder,
    Rescan,
    Import,
    Export,
    SaveMidi,
    LoadMidi,
    Theme,
    Layout,
    Manual,
    Updates,
}

/// Load the preset with this name; a user preset wins over a factory one.
fn load_named(setter: &ParamSetter, p: &SynthParams, shared: &Shared, st: &mut Gui, name: &str) -> Option<Result<(), String>> {
    st.presets = presets::list_all();
    let pick = st.presets.iter().find(|q| q.name == name && q.factory.is_none()).or_else(|| st.presets.iter().find(|q| q.name == name)).cloned();
    pick.map(|r| presets::load(setter, p, shared, &r))
}

fn run(a: Act, setter: &ParamSetter, p: &SynthParams, shared: &Shared, st: &mut Gui, o: Pos2, now: f64) {
    let current = p.preset_name.lock().map(|g| g.clone()).unwrap_or_default();
    let said: Option<String> = match a {
        Act::Init => {
            // the user's own start sound, when one was saved
            st.presets = presets::list_all();
            let own = st.presets.iter().find(|q| q.name == "Start sound" && q.factory.is_none()).cloned();
            let pick = own.or_else(|| st.presets.iter().find(|q| q.name == "Init").cloned());
            pick.and_then(|r| presets::load(setter, p, shared, &r).err())
        }
        Act::Open => {
            st.pick = Some((crate::pick::open("Open a preset file", crate::pick::PRESETS, false), PickFor::At(o + Vec2::new(700.0, 400.0))));
            None
        }
        Act::Revert => match load_named(setter, p, shared, st, &current) {
            Some(Ok(())) => Some(format!("{current}: back to the saved version")),
            Some(Err(e)) => Some(e),
            None => Some("this sound is not saved yet".to_string()),
        },
        Act::SaveStart => Some(match presets::save_user(p, "Start sound", "Init") {
            Ok(_) => "saved: NEW SOUND now starts from this".to_string(),
            Err(e) => e,
        }),
        Act::Random => {
            randomize(setter, p, shared, (now * 1000.0) as u64 ^ 0x9E37_79B9_7F4A_7C15);
            Some("random sound".to_string())
        }
        Act::Hybrid => {
            st.presets = presets::list_all();
            let pool: Vec<presets::PresetRef> = st.presets.iter().filter(|q| q.name != current && q.name != "Init").cloned().collect();
            let seed = (now * 1000.0) as u64 ^ 0xA076_1D64_78BD_642F;
            pool.get((seed >> 7) as usize % pool.len().max(1)).map(|pick| match presets::hybridize(setter, p, shared, pick, seed) {
                Ok(()) => format!("hybrid with {}", pick.name),
                Err(e) => e,
            })
        }
        Act::ResetRoutes | Act::ResetLfo => {
            for s in p.slot.iter() {
                let from_lfo = (0..8).any(|k| s.src.value() == lfo_src(k));
                if matches!(a, Act::ResetRoutes) || from_lfo {
                    set_e(setter, &s.src, ModSrc::None);
                    set_e(setter, &s.dst, ModDst::None);
                    reset(setter, &s.amount);
                }
            }
            if matches!(a, Act::ResetLfo) {
                for (i, l) in p.lfo.iter().enumerate() {
                    for (_, ptr, _) in l.param_map() {
                        unsafe {
                            setter.raw_context.raw_begin_set_parameter(ptr);
                            setter.raw_context.raw_set_parameter_normalized(ptr, ptr.default_normalized_value());
                            setter.raw_context.raw_end_set_parameter(ptr);
                        }
                    }
                    if let Ok(mut g) = l.draw.lock() {
                        g.clear();
                    }
                    shared.lfo[i].set(None);
                }
                Some("LFOs and their routes reset".to_string())
            } else {
                Some("all modulation routes removed".to_string())
            }
        }
        Act::Copy(f, t) => {
            copy_osc(setter, p, shared, f, t);
            Some(format!("OSC {} copied to OSC {}", OSC_NAMES[f], OSC_NAMES[t]))
        }
        Act::Folder => {
            if let Some(d) = crate::files::presets_dir() {
                crate::files::open_folder(&d);
            }
            None
        }
        Act::Rescan => {
            st.presets = presets::list_all();
            st.rescan();
            Some(format!("{} presets found", st.presets.len()))
        }
        Act::Import => Some(match presets::import_packs() {
            Ok(n) => {
                st.presets = presets::list_all();
                format!("{n} presets imported from the Packs folder")
            }
            Err(e) => e,
        }),
        Act::Export => Some(match presets::export_pack("My presets", None) {
            Ok((path, n)) => format!("{n} presets packed into {}", path.display()),
            Err(e) => e,
        }),
        Act::SaveMidi => {
            st.pick = Some((crate::pick::save("Save the MIDI map", "midi-map.nymidi", "nymidi"), PickFor::SaveMidi));
            None
        }
        Act::LoadMidi => {
            st.pick = Some((crate::pick::open("Load a MIDI map", ("MIDI maps", &["nymidi"]), false), PickFor::LoadMidi));
            None
        }
        Act::Theme => {
            st.tab = 5;
            st.set_page = 1;
            st.themes = theme::list();
            None
        }
        Act::Layout => {
            st.layout_edit = !st.layout_edit;
            st.tab = 0;
            None
        }
        Act::Manual => {
            crate::files::open_url(&format!("{HOME}/blob/main/docs/MANUAL.md"));
            None
        }
        Act::Updates => {
            crate::files::open_url(&format!("{HOME}/releases"));
            None
        }
    };
    if let Some(s) = said {
        st.say(now, s);
    }
}

pub fn main_menu(ui: &mut Ui, setter: &ParamSetter, p: &SynthParams, shared: &Shared, st: &mut Gui, o: Pos2, now: f64) {
    if !st.menu_open {
        return;
    }
    let cols: [(&str, Vec<(String, Act, &str)>); 4] = [
        ("SOUND", vec![
            ("New sound".into(), Act::Init, "Start from scratch (or from your own start sound)"),
            ("Open file...".into(), Act::Open, "Load a .nyp preset from anywhere"),
            ("Back to saved".into(), Act::Revert, "Drop the changes since this preset was loaded"),
            ("Use as start sound".into(), Act::SaveStart, "NEW SOUND will start from the current sound"),
            ("Random".into(), Act::Random, "Make a new random sound"),
            ("Mix with another".into(), Act::Hybrid, "Blend the current sound with a random preset"),
        ]),
        ("EDIT", {
            let mut v: Vec<(String, Act, &str)> = vec![
                ("Reset LFOs".into(), Act::ResetLfo, "All LFOs back to default, their routes removed"),
                ("Remove all routes".into(), Act::ResetRoutes, "Empty the modulation matrix"),
            ];
            for (f, t) in [(0usize, 1usize), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)] {
                v.push((format!("Copy OSC {} to {}", OSC_NAMES[f], OSC_NAMES[t]), Act::Copy(f, t), "Copy every setting of one oscillator onto another"));
            }
            v
        }),
        ("FILES", vec![
            ("Presets folder".into(), Act::Folder, "Open it in the file manager"),
            ("Rescan folders".into(), Act::Rescan, "Look for new presets, wavetables and noises"),
            ("Import packs".into(), Act::Import, "Unpack every pack in the Packs folder"),
            ("Pack my presets".into(), Act::Export, "One file with all your presets, to share"),
            ("Save MIDI map...".into(), Act::SaveMidi, "Your knob-to-controller bindings as a file"),
            ("Load MIDI map...".into(), Act::LoadMidi, "Bring back saved bindings"),
        ]),
        ("WINDOW", vec![
            ("Theme and colours".into(), Act::Theme, "Colours, pictures, roundness; save and share themes"),
            (if st.layout_edit { "Done moving" } else { "Move modules" }.into(), Act::Layout, "Drag modules of the OSC page to swap them"),
            ("Manual".into(), Act::Manual, "Opens in your browser"),
            ("Look for updates".into(), Act::Updates, "Opens the releases page in your browser"),
        ]),
    ];
    let rows = cols.iter().map(|c| c.1.len()).max().unwrap_or(0) as f32;
    let r = Rect::from_min_size(Pos2::new(o.x + 506.0, o.y + 44.0), Vec2::new(W * 4.0 + 16.0, rows * 24.0 + 58.0));
    let mut act = None;
    egui::Area::new(egui::Id::new("mainmenu")).order(egui::Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
        ui.allocate_rect(r, Sense::click());
        let pa = ui.painter().clone();
        pa.rect_filled(r, rad(7), PANEL2());
        pa.rect_stroke(r, rad(7), Stroke::new(1.0_f32, MID()), StrokeKind::Inside);
        for (c, (title, items)) in cols.iter().enumerate() {
            let x = r.left() + 8.0 + W * c as f32;
            pa.text(Pos2::new(x + 8.0, r.top() + 16.0), Align2::LEFT_CENTER, *title, mono(9.5), ACCENT());
            for (k, (label, a, tip)) in items.iter().enumerate() {
                let br = Rect::from_min_size(Pos2::new(x, r.top() + 28.0 + 24.0 * k as f32), Vec2::new(W - 6.0, 22.0));
                let resp = ui.interact(br, egui::Id::new(("menuitem", c, k)), Sense::click()).on_hover_text(*tip);
                if resp.hovered() {
                    pa.rect_filled(br, rad(4), shade(0.085));
                }
                pa.text(Pos2::new(br.left() + 8.0, br.center().y), Align2::LEFT_CENTER, label, mono(10.5), WHITE());
                if resp.clicked() {
                    act = Some(*a);
                }
            }
        }
        pa.text(Pos2::new(r.left() + 16.0, r.bottom() - 13.0), Align2::LEFT_CENTER, format!("SyntiTyzer {}", env!("CARGO_PKG_VERSION")), mono(9.0), DIM());
    });
    if let Some(a) = act {
        st.menu_open = false;
        run(a, setter, p, shared, st, o, now);
    }
    let (press, at, esc) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos(), i.key_pressed(egui::Key::Escape)));
    let button = Rect::from_min_size(Pos2::new(o.x + 484.0, o.y + 14.0), Vec2::new(60.0, 26.0));
    if esc || (press && at.is_some_and(|q| !r.contains(q) && !button.contains(q))) {
        st.menu_open = false;
    }
}
