//! Cascading menus: categories on the left, the items of the hovered category beside them,
//! and an optional wave preview for the item under the pointer.

use crate::ui::*;
use nih_plug::prelude::{Enum, EnumParam, ParamSetter};
use nih_plug_egui::egui::{self, Align2, Id, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

pub struct Item {
    pub label: String,
    pub id: usize,
    pub on: bool,
}

/// A category. With an empty name its items stand directly in the first column.
pub struct Group {
    pub name: String,
    pub items: Vec<Item>,
}

/// Frames of a wave (values -1..1) for an item id.
pub type Preview<'a> = &'a dyn Fn(usize) -> Option<Vec<Vec<f32>>>;

#[derive(Clone, Copy, Default)]
struct State {
    open: bool,
    group: usize,
}

const ROW: f32 = 20.0;
const PREVIEW_W: f32 = 190.0;

/// Groups `(label, category)` pairs, keeping the order in which categories first appear.
pub fn group_by<'a>(entries: impl Iterator<Item = (usize, String, &'a str)>, cur: usize) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for (id, label, cat) in entries {
        let item = Item { label, id, on: id == cur };
        match out.iter_mut().find(|g| g.name == cat) {
            Some(g) => g.items.push(item),
            None => out.push(Group { name: cat.to_string(), items: vec![item] }),
        }
    }
    out
}

/// A drop-down button that opens the cascade. Returns the id of the item that was clicked.
pub fn cat_menu(ui: &mut Ui, key: &str, rect: Rect, text: &str, fs: f32, groups: &[Group], preview: Option<Preview>) -> Option<usize> {
    let id = Id::new(("catmenu", key));
    let mut st: State = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let resp = ui.interact(rect, id.with("btn"), Sense::click());
    {
        let pa = ui.painter().with_clip_rect(rect);
        pa.rect_filled(rect, rad(4), if resp.hovered() || st.open { PANEL2() } else { shade(0.003) });
        pa.rect_stroke(rect, rad(4), Stroke::new(1.0_f32, if st.open { ACCENT() } else { LINE() }), StrokeKind::Inside);
        let max = ((rect.width() - 20.0) / (fs * 0.56)).max(3.0) as usize;
        let shown = if text.chars().count() > max { text.chars().take(max - 1).collect::<String>() + "~" } else { text.to_string() };
        pa.text(Pos2::new(rect.left() + 6.0, rect.center().y), Align2::LEFT_CENTER, shown, mono(fs), WHITE());
        let c = Pos2::new(rect.right() - 9.0, rect.center().y);
        pa.add(egui::Shape::convex_polygon(vec![c + Vec2::new(-3.5, -2.0), c + Vec2::new(3.5, -2.0), c + Vec2::new(0.0, 2.5)], DIM(), Stroke::NONE));
    }
    if resp.clicked() {
        st.open = !st.open;
        if st.open {
            // open on the category of the current item
            st.group = groups.iter().position(|g| !g.name.is_empty() && g.items.iter().any(|i| i.on)).unwrap_or(usize::MAX);
        }
    }
    let mut picked = None;
    if st.open {
        let screen = ui.ctx().screen_rect();
        let direct: Vec<&Item> = groups.iter().filter(|g| g.name.is_empty()).flat_map(|g| g.items.iter()).collect();
        let named: Vec<(usize, &Group)> = groups.iter().enumerate().filter(|(_, g)| !g.name.is_empty()).collect();
        let max_rows = ((screen.height() - 16.0) / ROW).floor().max(6.0) as usize;
        let text_w = |n: usize| (n as f32 * 7.0 + 30.0).clamp(96.0, 210.0);
        let left_w = text_w(direct.iter().map(|i| i.label.chars().count()).chain(named.iter().map(|(_, g)| g.name.chars().count() + 2)).max().unwrap_or(8));
        let left_h = (direct.len() + named.len()) as f32 * ROW + 8.0;
        let sub_size = |g: &Group| {
            let cols = g.items.len().div_ceil(max_rows).max(1);
            let w = text_w(g.items.iter().map(|i| i.label.chars().count()).max().unwrap_or(8));
            (cols, w, g.items.len().min(max_rows) as f32 * ROW + 8.0)
        };
        let widest = named.iter().map(|(_, g)| { let s = sub_size(g); s.0 as f32 * s.1 + 10.0 }).fold(0.0f32, f32::max);
        let total_w = left_w + widest + if preview.is_some() { PREVIEW_W + 4.0 } else { 0.0 };
        let x = rect.left().min(screen.right() - total_w - 4.0).max(screen.left() + 4.0);
        let y = if rect.bottom() + left_h + 2.0 <= screen.bottom() { rect.bottom() + 2.0 } else { (screen.bottom() - left_h - 4.0).max(screen.top() + 4.0) };
        let mut hit: Vec<Rect> = Vec::new();
        let mut hovered_item: Option<(usize, String)> = None;
        let panel = |ui: &mut Ui, aid: Id, r: Rect, add: &mut dyn FnMut(&mut Ui)| {
            egui::Area::new(aid).order(Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
                ui.allocate_exact_size(r.size(), Sense::click());
                ui.painter().rect_filled(r, rad(6), PANEL2());
                ui.painter().rect_stroke(r, rad(6), Stroke::new(1.0_f32, MID()), StrokeKind::Inside);
                add(ui);
            });
        };
        let row = |ui: &mut Ui, iid: Id, r: Rect, label: &str, on: bool, hot: bool, arrow: bool| {
            let resp = ui.interact(r, iid, Sense::click());
            let lit = hot || resp.hovered();
            if lit {
                ui.painter().rect_filled(r, rad(3), ACCENT());
            }
            let col = if lit { egui::Color32::BLACK } else { WHITE() };
            if on {
                ui.painter().circle_filled(Pos2::new(r.left() + 7.0, r.center().y), 2.5, col);
            }
            ui.painter().text(Pos2::new(r.left() + 14.0, r.center().y), Align2::LEFT_CENTER, label, mono(11.5), col);
            if arrow {
                ui.painter().text(Pos2::new(r.right() - 7.0, r.center().y), Align2::CENTER_CENTER, ">", mono(11.0), col);
            }
            resp
        };
        let lr = Rect::from_min_size(Pos2::new(x, y), Vec2::new(left_w, left_h));
        hit.push(lr);
        panel(ui, id.with("left"), lr, &mut |ui| {
            let mut k = 0;
            for it in &direct {
                let r = Rect::from_min_size(Pos2::new(lr.left() + 3.0, lr.top() + 4.0 + ROW * k as f32), Vec2::new(left_w - 6.0, ROW));
                let resp = row(ui, id.with(("d", it.id)), r, &it.label, it.on, false, false);
                if resp.hovered() {
                    st.group = usize::MAX;
                    hovered_item = Some((it.id, it.label.clone()));
                }
                if resp.clicked() {
                    picked = Some(it.id);
                }
                k += 1;
            }
            for (gi, g) in &named {
                let r = Rect::from_min_size(Pos2::new(lr.left() + 3.0, lr.top() + 4.0 + ROW * k as f32), Vec2::new(left_w - 6.0, ROW));
                let resp = row(ui, id.with(("g", *gi)), r, &g.name, g.items.iter().any(|i| i.on), st.group == *gi, true);
                if resp.hovered() || resp.clicked() {
                    st.group = *gi;
                }
                k += 1;
            }
        });
        let mut right_edge = lr.right();
        let mut sub_top = y;
        if let Some((gi, g)) = named.iter().find(|(i, _)| *i == st.group) {
            let (cols, cw, h) = sub_size(g);
            let row_i = direct.len() + named.iter().position(|(i, _)| i == gi).unwrap_or(0);
            sub_top = (y + ROW * row_i as f32).min(screen.bottom() - h - 4.0).max(screen.top() + 4.0);
            let sr = Rect::from_min_size(Pos2::new(lr.right() - 1.0, sub_top), Vec2::new(cols as f32 * cw + 6.0, h));
            hit.push(sr);
            right_edge = sr.right();
            panel(ui, id.with("sub"), sr, &mut |ui| {
                for (n, it) in g.items.iter().enumerate() {
                    let (c, r) = (n / max_rows, n % max_rows);
                    let rr = Rect::from_min_size(Pos2::new(sr.left() + 3.0 + cw * c as f32, sr.top() + 4.0 + ROW * r as f32), Vec2::new(cw, ROW));
                    let resp = row(ui, id.with(("i", it.id)), rr, &it.label, it.on, false, false);
                    if resp.hovered() {
                        hovered_item = Some((it.id, it.label.clone()));
                    }
                    if resp.clicked() {
                        picked = Some(it.id);
                    }
                }
            });
        }
        if let Some(pv) = preview {
            // the item under the pointer, else the current one
            let shown = hovered_item.clone().or_else(|| groups.iter().flat_map(|g| g.items.iter()).find(|i| i.on).map(|i| (i.id, i.label.clone())));
            if let Some((iid, label)) = shown {
                let cached: Option<(usize, std::sync::Arc<Vec<Vec<f32>>>)> = ui.data(|d| d.get_temp(id.with("pv")));
                let frames = match cached {
                    Some((c, f)) if c == iid => Some(f),
                    _ => pv(iid).map(|f| {
                        let f = std::sync::Arc::new(f);
                        ui.data_mut(|d| d.insert_temp(id.with("pv"), (iid, f.clone())));
                        f
                    }),
                };
                if let Some(frames) = frames {
                    let pr = Rect::from_min_size(Pos2::new(right_edge + 3.0, sub_top.min(screen.bottom() - 146.0)), Vec2::new(PREVIEW_W, 140.0));
                    hit.push(pr);
                    panel(ui, id.with("preview"), pr, &mut |ui| {
                        wave_box(ui, Rect::from_min_max(pr.min + Vec2::splat(6.0), pr.max - Vec2::new(6.0, 24.0)), &frames);
                        ui.painter().text(Pos2::new(pr.center().x, pr.bottom() - 12.0), Align2::CENTER_CENTER, &label, mono(11.5), WHITE());
                    });
                }
            }
        }
        let (clicked, press, esc) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos(), i.key_pressed(egui::Key::Escape)));
        let outside = clicked && press.is_some_and(|p| !rect.contains(p) && !hit.iter().any(|h| h.contains(p)));
        if picked.is_some() || outside || esc {
            st.open = false;
        }
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, st));
    picked
}

/// Framed wave picture: the frames of a table stacked back to front.
pub fn wave_box(ui: &Ui, r: Rect, frames: &[Vec<f32>]) {
    wave_box_clipped(ui, r, r, frames);
}

/// The same picture inside a scrolled list: drawn only where `clip` lets it.
pub fn wave_box_clipped(ui: &Ui, r: Rect, clip: Rect, frames: &[Vec<f32>]) {
    let pa = ui.painter().with_clip_rect(clip);
    pa.rect_filled(r, rad(4), egui::Color32::BLACK);
    pa.rect_stroke(r, rad(4), Stroke::new(1.0_f32, LINE()), StrokeKind::Inside);
    let n = frames.len().max(1);
    let depth = if n > 1 { r.height() * 0.38 } else { 0.0 };
    let amp = (r.height() - depth) * 0.40;
    for (k, f) in frames.iter().enumerate().rev() {
        let t = if n > 1 { k as f32 / (n - 1) as f32 } else { 0.0 };
        let base = r.bottom() - (r.height() - depth) * 0.5 - depth * t;
        let dx = r.width() * 0.14 * t;
        let w = r.width() * 0.84;
        let pts: Vec<Pos2> = f.iter().enumerate().map(|(i, v)| Pos2::new(r.left() + 4.0 + dx + w * i as f32 / (f.len().max(2) - 1) as f32, base - v * amp)).collect();
        let col = if k == 0 { ACCENT() } else { mix(shade(0.15), ACCENT(), 0.55 * (1.0 - t)) };
        pa.add(egui::Shape::line(pts, Stroke::new(if k == 0 { 1.8_f32 } else { 1.0 }, col)));
    }
}

/// A parameter chosen through the cascade; `cat` names the category of a variant ("" = top level).
pub fn enum_menu<E: Enum + PartialEq + 'static>(ui: &mut Ui, setter: &ParamSetter, p: &EnumParam<E>, key: &str, rect: Rect, fs: f32, cat: fn(&str) -> &'static str) {
    let names = E::variants();
    let cur = p.value().to_index();
    let groups = group_by(names.iter().enumerate().map(|(i, n)| (i, n.to_string(), cat(n))), cur);
    if let Some(i) = cat_menu(ui, key, rect, names[cur], fs, &groups, None) {
        set_e(setter, p, E::from_index(i));
    }
}

pub fn src_cat(n: &str) -> &'static str {
    match n {
        "-" => "",
        n if n.starts_with("Env") => "Envelopes",
        n if n.starts_with("LFO") => "LFOs",
        n if n.starts_with("Macro") => "Macros",
        n if n.ends_with(" out") => "Audio",
        "Clip lane" => "Sequencer",
        _ => "Note / MIDI",
    }
}

pub fn dst_cat(n: &str) -> &'static str {
    match n {
        "-" => "",
        n if n.starts_with("FX2") => "FX bus 2",
        n if n.starts_with("FX") => "FX bus 1",
        n if n.starts_with("Filter") || matches!(n, "Cutoff" | "Resonance" | "Drive") => "Filters",
        n if n.starts_with("Macro") => "Macros",
        n if n.starts_with("A ") => "Osc A",
        n if n.starts_with("B ") => "Osc B",
        n if n.starts_with("C ") => "Osc C",
        "Sub Level" | "Noise Level" | "Noise Pitch" => "Sub / Noise",
        _ => "Global",
    }
}

pub fn lfo_cat(n: &str) -> &'static str {
    match n {
        "Sample&Hold" | "Smooth Rnd" => "Random",
        n if n.starts_with("Chaos") => "Chaos",
        "Custom (draw)" => "",
        _ => "Shapes",
    }
}
