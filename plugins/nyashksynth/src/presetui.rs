//! The preset browser: folders on the left, a sortable list in the middle with category and tag
//! filters above it, and the selected preset's details (and saving) on the right.

use super::*;

fn txt(ui: &Ui, pos: Pos2, a: Align2, t: &str, size: f32, col: Color32) {
    ui.painter().text(pos, a, t, mono(size), col);
}

fn rc(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h))
}

/// Civil date of a file's modification time (UTC), as 2027-01-02.
fn file_date(p: &std::path::Path) -> String {
    let Some(secs) = std::fs::metadata(p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) else {
        return String::new();
    };
    // days since 1970 to year / month / day (proleptic Gregorian)
    let z = (secs.as_secs() / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

/// One text line from a preset file ("@author=..." / "@desc=...").
fn read_info(text: &str, key: &str) -> String {
    text.lines().find_map(|l| l.strip_prefix(key)).unwrap_or("").to_string()
}

struct Row {
    name: String,
    cat: String,
    user: bool,
    date: String,
    rating: u8,
    fav: bool,
    tags: Vec<String>,
}

fn field(ui: &mut Ui, r: Rect, text: &mut String, hint: &str) {
    let te = egui::TextEdit::singleline(text).font(mono(11.5)).hint_text(hint).desired_width(r.width()).margin(egui::Margin::symmetric(6, 4));
    ui.put(r, te);
}

pub fn preset_overlay(ui: &mut Ui, setter: &ParamSetter, p: &SynthParams, shared: &Shared, st: &mut Gui, area: Rect, now: f64) {
    if now - st.last_scan > 2.5 {
        st.presets = presets::list_all();
        st.last_scan = now;
    }
    let cur_name = p.preset_name.lock().map(|g| g.clone()).unwrap_or_default();
    // file dates are read with the list, not every frame
    let stamp = egui::Id::new("preset_dates");
    let dates: Arc<(f64, Vec<String>)> = match ui.data(|d| d.get_temp::<Arc<(f64, Vec<String>)>>(stamp)) {
        Some(v) if v.0 == st.last_scan && v.1.len() == st.presets.len() => v,
        _ => {
            let v = Arc::new((st.last_scan, st.presets.iter().map(|r| r.path.as_deref().map(file_date).unwrap_or_default()).collect()));
            ui.data_mut(|d| d.insert_temp(stamp, v.clone()));
            v
        }
    };
    let rows: Vec<Row> = st
        .presets
        .iter()
        .zip(dates.1.iter())
        .map(|(r, date)| {
            let (rating, tags) = st.meta.get(&r.key()).cloned().unwrap_or((0, vec![]));
            Row { name: r.name.clone(), cat: r.cat.clone(), user: r.is_user(), date: date.clone(), rating, fav: st.favs.contains(&r.key()), tags }
        })
        .collect();

    ui.painter().rect_filled(area, rad(8), shade(-0.025));
    ui.painter().rect_stroke(area, rad(8), Stroke::new(1.0_f32, MID()), StrokeKind::Inside);
    txt(ui, Pos2::new(area.left() + 16.0, area.top() + 22.0), Align2::LEFT_CENTER, "PRESETS", 13.0, WHITE());
    field(ui, rc(area.left() + 206.0, area.top() + 10.0, 420.0, 24.0), &mut st.pb.search, "search by name, category or tag...");
    let typing = ui.memory(|m| m.focused().is_some());
    if pill_tip(ui, rc(area.right() - 44.0, area.top() + 10.0, 32.0, 24.0), "x", false, "Close (Esc)") || (ui.input(|i| i.key_pressed(egui::Key::Escape)) && !typing) {
        st.overlay = Overlay::None;
        return;
    }

    let top = area.top() + 44.0;
    let bottom = area.bottom() - 10.0;
    let left = Rect::from_min_max(Pos2::new(area.left() + 10.0, top), Pos2::new(area.left() + 196.0, bottom));
    let right = Rect::from_min_max(Pos2::new(area.right() - 300.0, top), Pos2::new(area.right() - 10.0, bottom));
    let mid = Rect::from_min_max(Pos2::new(left.right() + 8.0, top), Pos2::new(right.left() - 8.0, bottom));
    for r in [left, mid, right] {
        ui.painter().rect_stroke(r, rad(4), Stroke::new(1.0_f32, LINE()), StrokeKind::Inside);
    }

    // ------------------------------------------------ folders
    let mut cats: Vec<String> = rows.iter().map(|r| r.cat.clone()).collect();
    cats.sort_by_key(|c| c.to_lowercase());
    cats.dedup();
    let count = |f: &dyn Fn(&Row) -> bool| rows.iter().filter(|r| f(r)).count();
    let mut folders: Vec<(&str, String, String, f32)> = vec![
        ("", "All presets".into(), count(&|_| true).to_string(), 0.0),
        ("*fav", "Favorites".into(), count(&|r| r.fav).to_string(), 0.0),
        ("*factory", "Factory".into(), count(&|r| !r.user).to_string(), 0.0),
        ("*user", "My presets".into(), count(&|r| r.user).to_string(), 0.0),
    ];
    let cat_keys: Vec<(String, String)> = cats.iter().map(|c| (format!("={c}"), count(&|r| &r.cat == c).to_string())).collect();
    for (c, (key, n)) in cats.iter().zip(cat_keys.iter()) {
        folders.push((key, c.clone(), n.clone(), 12.0));
    }
    let mut y = left.top() + 4.0;
    for (i, (key, label, n, indent)) in folders.iter().enumerate() {
        if i == 4 {
            txt(ui, Pos2::new(left.left() + 10.0, y + 11.0), Align2::LEFT_CENTER, "FOLDERS", 9.0, DIM());
            y += 22.0;
        }
        if y + 22.0 > left.bottom() {
            break;
        }
        let rr = rc(left.left() + 3.0, y, left.width() - 6.0, 22.0);
        let resp = ui.interact(rr, egui::Id::new(("pfolder", i)), Sense::click());
        let on = st.pb.cat == *key;
        if on || resp.hovered() {
            ui.painter().rect_filled(rr, rad(4), if on { WHITE() } else { PANEL2() });
        }
        let col = if on { Color32::BLACK } else { WHITE() };
        txt(ui, Pos2::new(rr.left() + 8.0 + indent, rr.center().y), Align2::LEFT_CENTER, label, 11.0, col);
        txt(ui, Pos2::new(rr.right() - 8.0, rr.center().y), Align2::RIGHT_CENTER, n, 9.5, if on { Color32::BLACK } else { DIM() });
        if resp.clicked() {
            st.pb.cat = key.to_string();
            st.pb.scroll = 0.0;
        }
        y += 23.0;
    }

    // ------------------------------------------------ tag chips and rating filter
    let mut tags: Vec<String> = rows.iter().flat_map(|r| r.tags.iter().cloned()).collect();
    tags.sort();
    tags.dedup();
    let mut x = mid.left() + 8.0;
    let cy = mid.top() + 6.0;
    for n in 1..=5u8 {
        let key = format!("*stars{n}");
        if pill_tip(ui, rc(x, cy, 30.0, 20.0), &format!("{n}\u{2605}"), st.pb.cat == key, "Only presets with this rating") {
            st.pb.cat = if st.pb.cat == key { String::new() } else { key };
            st.pb.scroll = 0.0;
        }
        x += 32.0;
    }
    x += 10.0;
    if tags.is_empty() {
        txt(ui, Pos2::new(x, cy + 10.0), Align2::LEFT_CENTER, "tags you add on the right appear here", 9.5, DIM());
    }
    for t in &tags {
        let w = 20.0 + 6.5 * t.chars().count() as f32;
        if x + w > mid.right() - 8.0 {
            break;
        }
        let key = format!("#{t}");
        if pill_tip(ui, rc(x, cy, w, 20.0), t, st.pb.cat == key, "Only presets with this tag") {
            st.pb.cat = if st.pb.cat == key { String::new() } else { key };
            st.pb.scroll = 0.0;
        }
        x += w + 4.0;
    }

    // ------------------------------------------------ the list
    let sort_id = egui::Id::new("preset_sort");
    let (mut col, mut desc): (u8, bool) = ui.data(|d| d.get_temp(sort_id)).unwrap_or((2, false));
    let cols = [("NAME", 0.0f32), ("LOCATION", 0.38), ("CATEGORY", 0.52), ("DATE", 0.66), ("RATING", 0.80)];
    let w = mid.width() - 40.0;
    let hy = mid.top() + 32.0;
    for (k, (title, at)) in cols.iter().enumerate() {
        let next = cols.get(k + 1).map_or(1.0, |c| c.1);
        let hr = rc(mid.left() + 8.0 + w * at, hy, w * (next - at) - 4.0, 20.0);
        let resp = ui.interact(hr, egui::Id::new(("phead", k)), Sense::click()).on_hover_text("Sort by this column");
        let on = col == k as u8;
        txt(ui, Pos2::new(hr.left() + 2.0, hr.center().y), Align2::LEFT_CENTER, &format!("{title}{}", if on { if desc { "  v" } else { "  ^" } } else { "" }), 9.5, if on || resp.hovered() { WHITE() } else { DIM() });
        if resp.clicked() {
            (col, desc) = (k as u8, if on { !desc } else { false });
            ui.data_mut(|d| d.insert_temp(sort_id, (col, desc)));
        }
    }
    ui.painter().hline(mid.left() + 4.0..=mid.right() - 4.0, hy + 22.0, Stroke::new(1.0_f32, LINE()));

    let q = st.pb.search.to_lowercase();
    let f = st.pb.cat.clone();
    let mut vis: Vec<usize> = (0..rows.len())
        .filter(|&i| {
            let r = &rows[i];
            let folder = match f.as_str() {
                "" => true,
                "*fav" => r.fav,
                "*factory" => !r.user,
                "*user" => r.user,
                _ if f.starts_with("*stars") => f[6..].parse() == Ok(r.rating),
                _ if f.starts_with('#') => r.tags.iter().any(|t| *t == f[1..]),
                _ => f.strip_prefix('=') == Some(r.cat.as_str()),
            };
            folder && (q.is_empty() || r.name.to_lowercase().contains(&q) || r.cat.to_lowercase().contains(&q) || r.tags.iter().any(|t| t.contains(&q)))
        })
        .collect();
    vis.sort_by(|&a, &b| {
        let (a, b) = (&rows[a], &rows[b]);
        let o = match col {
            0 => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            1 => a.user.cmp(&b.user),
            2 => a.cat.to_lowercase().cmp(&b.cat.to_lowercase()),
            3 => a.date.cmp(&b.date),
            _ => a.rating.cmp(&b.rating),
        };
        let o = if desc { o.reverse() } else { o };
        o.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let list = Rect::from_min_max(Pos2::new(mid.left() + 2.0, hy + 24.0), Pos2::new(mid.right() - 2.0, mid.bottom() - 2.0));
    let sel = st.presets.iter().position(|r| r.name == cur_name);
    let row_h = 23.0;
    let total = vis.len() as f32 * row_h;
    if ui.input(|i| i.pointer.hover_pos()).is_some_and(|q| list.contains(q)) {
        st.pb.scroll -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    let mut pick = None;
    let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
    if (up || down) && !typing && !vis.is_empty() {
        let np = match sel.and_then(|s| vis.iter().position(|v| *v == s)) {
            Some(at) if down => (at + 1).min(vis.len() - 1),
            Some(at) => at.saturating_sub(1),
            None => 0,
        };
        pick = Some(vis[np]);
        let ny = np as f32 * row_h;
        st.pb.scroll = st.pb.scroll.clamp(ny + row_h - list.height(), ny.max(ny + row_h - list.height()));
    }
    st.pb.scroll = st.pb.scroll.clamp(0.0, (total - list.height()).max(0.0));
    let pa = ui.painter().with_clip_rect(list);
    let (mut fav, mut rate) = (None, None);
    for (n, &i) in vis.iter().enumerate() {
        let rr = rc(list.left() + 2.0, list.top() + n as f32 * row_h - st.pb.scroll, list.width() - 10.0, row_h - 1.0);
        if rr.bottom() < list.top() || rr.top() > list.bottom() {
            continue;
        }
        let r = &rows[i];
        let resp = ui.interact(rr.intersect(list), egui::Id::new(("prow", i)), Sense::click());
        let on = sel == Some(i);
        if on || resp.hovered() {
            pa.rect_filled(rr, rad(4), if on { WHITE() } else { PANEL2() });
        }
        let (fg, dim) = if on { (Color32::BLACK, shade(0.21)) } else { (WHITE(), DIM()) };
        let cell = |at: f32, t: &str, size: f32, c: Color32| {
            pa.text(Pos2::new(mid.left() + 10.0 + w * at, rr.center().y), Align2::LEFT_CENTER, t, mono(size), c);
        };
        cell(0.0, &r.name, 11.5, fg);
        cell(0.38, if r.user { "My presets" } else { "Factory" }, 9.5, dim);
        cell(0.52, &r.cat, 9.5, dim);
        cell(0.66, if r.date.is_empty() { "built in" } else { &r.date }, 9.5, dim);
        for k in 0..5u8 {
            let sr = Rect::from_center_size(Pos2::new(mid.left() + 16.0 + w * 0.80 + 13.0 * k as f32, rr.center().y), Vec2::new(13.0, 18.0));
            let s = ui.interact(sr.intersect(list), egui::Id::new(("prate", i, k)), Sense::click());
            let filled = k < r.rating;
            pa.text(sr.center(), Align2::CENTER_CENTER, if filled { "\u{2605}" } else { "\u{2606}" }, mono(10.0), if filled { fg } else if s.hovered() { WHITE() } else { MID() });
            if s.clicked() {
                rate = Some((i, if r.rating == k + 1 { 0 } else { k + 1 }));
            }
        }
        let heart = Rect::from_center_size(Pos2::new(rr.right() - 12.0, rr.center().y), Vec2::splat(18.0));
        let h = ui.interact(heart.intersect(list), egui::Id::new(("pfav", i)), Sense::click()).on_hover_text("Favorite");
        pa.text(heart.center(), Align2::CENTER_CENTER, if r.fav { "\u{2665}" } else { "\u{2661}" }, mono(12.0), if r.fav { fg } else if h.hovered() { WHITE() } else { MID() });
        if h.clicked() {
            fav = Some(i);
        } else if resp.clicked() {
            pick = Some(i);
        }
    }
    if total > list.height() {
        let th = (list.height() / total).clamp(0.08, 1.0) * list.height();
        let ty = list.top() + (list.height() - th) * (st.pb.scroll / (total - list.height()).max(1.0));
        ui.painter().rect_filled(rc(list.right() - 5.0, ty, 3.0, th), rad(2), MID());
    }
    if vis.is_empty() {
        txt(ui, list.center(), Align2::CENTER_CENTER, "nothing here", 11.0, DIM());
    }

    // ------------------------------------------------ details and saving
    let selr = sel.and_then(|i| st.presets.get(i)).cloned();
    if let Some(r) = selr.as_ref() {
        let key = r.key();
        if st.tag_for != key {
            st.tag_for = key.clone();
            st.tag_edit = st.meta.get(&key).map(|m| m.1.join(", ")).unwrap_or_default();
            let text = r.path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
            st.save_author = read_info(&text, "@author=");
            st.save_desc = read_info(&text, "@desc=");
            st.save_name = r.name.clone();
            st.save_cat = r.cat.clone();
        }
    }
    let x = right.left() + 12.0;
    let iw = right.width() - 24.0;
    let mut y = right.top() + 14.0;
    let label = |ui: &Ui, y: f32, t: &str| txt(ui, Pos2::new(x, y), Align2::LEFT_CENTER, t, 9.0, DIM());
    for (title, text, hint) in [("PRESET NAME", &mut st.save_name, "name"), ("AUTHOR", &mut st.save_author, "who made it"), ("CATEGORY", &mut st.save_cat, "Bass, Lead, Pad..."), ("DESCRIPTION", &mut st.save_desc, "what it is for, how to play it"), ("TAGS", &mut st.tag_edit, "dark, wobble")] {
        label(ui, y, title);
        field(ui, rc(x, y + 9.0, iw, 24.0), text, hint);
        y += 48.0;
    }
    let bw = (iw - 6.0) / 2.0;
    let store_tags = |st: &mut Gui, key: String| {
        let tags: Vec<String> = st.tag_edit.split(',').map(|x| x.trim().to_lowercase()).filter(|x| !x.is_empty()).collect();
        st.meta.entry(key).or_insert((0, vec![])).1 = tags;
        presets::save_meta(&st.meta);
    };
    if pill_tip(ui, rc(x, y, bw, 26.0), "SAVE", true, "Save the current sound under this name and category") {
        match presets::save_user(p, &st.save_name, &st.save_cat) {
            Ok(path) => {
                // author and description travel inside the preset file
                let one_line = |s: &str| s.replace(['\n', '\r'], " ");
                let extra = format!("@author={}\n@desc={}\n", one_line(&st.save_author), one_line(&st.save_desc));
                let written = std::fs::OpenOptions::new().append(true).open(&path).and_then(|mut f| std::io::Write::write_all(&mut f, extra.as_bytes()));
                let name = files::clean_name(&st.save_name);
                if let Ok(mut g) = p.preset_name.lock() {
                    *g = name.clone();
                }
                let cat = files::clean_name(&st.save_cat);
                store_tags(st, format!("{}/{name}", if cat.is_empty() { "User" } else { &cat }));
                st.rescan();
                match written {
                    Ok(()) => st.say(now, format!("saved {name}")),
                    Err(e) => st.say(now, format!("saved without author / description: {e}")),
                }
            }
            Err(e) => st.say(now, format!("not saved: {e}")),
        }
    }
    if let Some(r) = selr.as_ref() {
        if pill_tip(ui, rc(x + bw + 6.0, y, bw, 26.0), "SAVE TAGS", false, "Store the tags of the selected preset (works for factory presets too)") {
            store_tags(st, r.key());
            st.say(now, "tags saved");
        }
        y += 32.0;
        if r.is_user() {
            if pill_tip(ui, rc(x, y, bw, 24.0), "DELETE", false, "Delete this preset file") {
                presets::delete_user(r);
                st.rescan();
                st.say(now, format!("deleted {}", r.name));
            }
        } else if pill_tip(ui, rc(x, y, bw, 24.0), "HIDE", false, "Factory presets live inside the plugin; this hides one from the list") {
            let mut h = presets::load_hidden();
            h.push(r.key());
            presets::save_hidden(&h);
            st.hidden_n = h.len();
            st.rescan();
        }
    }
    let nhid = st.hidden_n;
    if nhid > 0 && pill_tip(ui, rc(x + bw + 6.0, y, bw, 24.0), &format!("RESTORE {nhid}"), false, "Show all hidden factory presets again") {
        presets::save_hidden(&[]);
        st.hidden_n = 0;
        st.rescan();
    }
    let by = right.bottom() - 98.0;
    if pill_tip(ui, rc(x, by, bw, 26.0), "IMPORT PACKS", false, "Unpack every pack in the Packs folder (nothing is overwritten)") {
        match presets::import_packs() {
            Ok(n) => {
                st.rescan();
                st.say(now, format!("{n} presets imported"));
            }
            Err(e) => st.say(now, e),
        }
    }
    if pill_tip(ui, rc(x + bw + 6.0, by, bw, 26.0), "EXPORT PACK", false, "One file with all your own presets, to share") {
        match presets::export_pack("SyntiTyzer User Pack", None) {
            Ok((path, n)) => st.say(now, format!("{n} presets exported to {}", path.display())),
            Err(e) => st.say(now, e),
        }
    }
    file_btn(ui, st, rc(x, by + 30.0, bw, 26.0), "OPEN FILE...", "Load a .nyp preset from anywhere", "Open a SyntiTyzer preset", crate::pick::PRESETS, false, area.center());
    if pill_tip(ui, rc(x + bw + 6.0, by + 30.0, bw, 26.0), "OPEN FOLDER", false, "Open the preset folder in your file manager") {
        if let Some(d) = files::presets_dir() {
            files::open_folder(&d);
        }
    }
    if pill_tip(ui, rc(x, by + 60.0, iw, 26.0), "RESCAN FOLDERS", false, "Look for new files now") {
        st.rescan();
        st.say(now, "folders rescanned");
    }

    // ------------------------------------------------ what was clicked in the list
    if let Some(i) = pick {
        if let Some(r) = st.presets.get(i).cloned() {
            if let Err(e) = presets::load(setter, p, shared, &r) {
                st.say(now, e);
            }
        }
    }
    if let Some(r) = fav.and_then(|i| st.presets.get(i)) {
        let k = r.key();
        match st.favs.iter().position(|x| *x == k) {
            Some(at) => {
                st.favs.remove(at);
            }
            None => st.favs.push(k),
        }
        presets::save_favs(&st.favs);
    }
    if let Some((i, v)) = rate {
        if let Some(r) = st.presets.get(i) {
            st.meta.entry(r.key()).or_insert((0, vec![])).0 = v;
            presets::save_meta(&st.meta);
        }
    }
}
