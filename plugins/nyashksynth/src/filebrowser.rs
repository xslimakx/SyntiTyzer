//! The file panel inside the synth: browse folders, hear a sound, drag it onto an oscillator or
//! the noise module (or double-click it). It works the same on every system and in every host,
//! also where dragging from another window never reaches a plugin (Linux hosts, Wayland).

use crate::ui::*;
use nih_plug_egui::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::path::{Path, PathBuf};

const ROW: f32 = 23.0;

#[derive(Default)]
pub struct Fb {
    pub open: bool,
    /// The sound that is being dragged out of the list.
    pub drag: Option<PathBuf>,
    /// Which oscillator a double-click loads into.
    pub target: usize,
    pub audition: bool,
    pins: Vec<PathBuf>,
    dir: PathBuf,
    /// (path, is a folder) of the current folder.
    list: Vec<(PathBuf, bool)>,
    search: String,
    scroll: f32,
    sel: Option<PathBuf>,
    ready: bool,
}

pub enum FbAct {
    None,
    /// Play this file.
    Preview(PathBuf),
    StopPreview,
    /// Load this file into the target oscillator.
    Load(PathBuf),
    /// Load the file named on the clipboard.
    Paste,
}

fn name_of(p: &Path) -> String {
    p.file_name().and_then(|x| x.to_str()).map(str::to_string).unwrap_or_else(|| p.display().to_string())
}

/// Files the synth can take.
fn wanted(p: &Path) -> bool {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    crate::audio::is_audio(p) || matches!(ext.as_str(), "nyp" | "sfz" | "theme")
}

fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

/// Where plugged-in drives show up.
fn drives() -> PathBuf {
    if cfg!(target_os = "macos") {
        return PathBuf::from("/Volumes");
    }
    let user = std::env::var("USER").unwrap_or_default();
    [format!("/run/media/{user}"), format!("/media/{user}"), "/mnt".to_string()].into_iter().map(PathBuf::from).find(|p| p.is_dir()).unwrap_or_else(|| PathBuf::from("/"))
}

/// The file whose path (or file:// link) is on the clipboard right now.
pub fn clipboard_path() -> Option<PathBuf> {
    use copypasta::ClipboardProvider;
    copypasta::ClipboardContext::new().ok()?.get_contents().ok().and_then(|t| pasted_path(&t))
}

/// A path from the clipboard: a plain path or a file:// link (the first line that exists).
pub fn pasted_path(text: &str) -> Option<PathBuf> {
    text.lines().map(str::trim).find_map(|line| {
        let line = line.trim_matches(|c| c == '"' || c == '\'');
        let path = if let Some(rest) = line.strip_prefix("file://") {
            let bytes = rest.as_bytes();
            let mut out = Vec::with_capacity(bytes.len());
            let mut i = 0;
            while i < bytes.len() {
                let hex = (bytes[i] == b'%').then(|| rest.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
                match hex {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                    }
                    None => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            PathBuf::from(String::from_utf8_lossy(&out).into_owned())
        } else {
            PathBuf::from(line)
        };
        (path.is_absolute() && path.is_file()).then_some(path)
    })
}

impl Fb {
    fn cfg() -> Option<PathBuf> {
        crate::files::base_dir().map(|d| d.join("files.txt"))
    }

    fn restore(&mut self) {
        if self.ready {
            return;
        }
        self.ready = true;
        self.audition = true;
        let text = Self::cfg().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        for line in text.lines() {
            match line.split_once('=') {
                Some(("dir", v)) => self.dir = PathBuf::from(v),
                Some(("pin", v)) => self.pins.push(PathBuf::from(v)),
                Some(("audition", v)) => self.audition = v != "0",
                _ => {}
            }
        }
        if !self.dir.is_dir() {
            self.dir = home();
        }
        self.read();
    }

    fn save(&self) {
        // the development build with no audio device must not touch the user's settings in tests
        let Some(path) = Self::cfg() else { return };
        let mut t = format!("dir={}\naudition={}\n", self.dir.display(), u8::from(self.audition));
        for p in &self.pins {
            t += &format!("pin={}\n", p.display());
        }
        let _ = std::fs::write(path, t);
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.drag = None;
        if self.open {
            self.restore();
            self.read();
        }
    }

    fn read(&mut self) {
        self.list = std::fs::read_dir(&self.dir)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        let p = e.path();
                        if name_of(&p).starts_with('.') {
                            return None;
                        }
                        let dir = p.is_dir();
                        (dir || wanted(&p)).then_some((p, dir))
                    })
                    .take(5000)
                    .collect()
            })
            .unwrap_or_default();
        self.list.sort_by_cached_key(|(p, dir)| (!*dir, name_of(p).to_lowercase()));
    }

    fn go(&mut self, dir: PathBuf) {
        if !dir.is_dir() {
            return;
        }
        self.dir = dir;
        self.scroll = 0.0;
        self.search.clear();
        self.sel = None;
        self.read();
        self.save();
    }

    pub fn show(&mut self, ui: &mut Ui, rect: Rect) -> FbAct {
        let mut act = FbAct::None;
        ui.interact(rect, egui::Id::new("fb_block"), Sense::click_and_drag());
        {
            let pa = ui.painter();
            pa.rect_filled(rect, rad(8), shade(-0.020));
            pa.rect_stroke(rect, rad(8), Stroke::new(1.0_f32, ACCENT()), StrokeKind::Inside);
            pa.text(Pos2::new(rect.left() + 14.0, rect.top() + 20.0), Align2::LEFT_CENTER, "FILES", mono(12.5), WHITE());
            pa.text(Pos2::new(rect.left() + 66.0, rect.top() + 20.0), Align2::LEFT_CENTER, "drag a sound onto an oscillator", mono(9.5), DIM());
        }
        let x0 = rect.left() + 10.0;
        let w = rect.width() - 20.0;
        if pill_tip(ui, Rect::from_min_size(Pos2::new(rect.right() - 38.0, rect.top() + 8.0), Vec2::new(28.0, 24.0)), "x", false, "Close") {
            self.open = false;
            return FbAct::StopPreview;
        }
        // places
        let places: [(&str, PathBuf, &str); 4] = [
            ("HOME", home(), "Your home folder"),
            ("SOUNDS", crate::files::noises_dir().unwrap_or_else(home), "Noises / samples kept by the synth"),
            ("TABLES", crate::files::tables_dir().unwrap_or_else(home), "Your wavetables"),
            ("DRIVES", drives(), "USB sticks and other disks"),
        ];
        let bw = (w - 12.0) / 4.0;
        for (i, (label, path, tip)) in places.into_iter().enumerate() {
            let br = Rect::from_min_size(Pos2::new(x0 + (bw + 4.0) * i as f32, rect.top() + 38.0), Vec2::new(bw, 22.0));
            if pill_tip(ui, br, label, self.dir == path, tip) {
                self.go(path);
            }
        }
        let mut y = rect.top() + 66.0;
        // pinned folders
        let mut go: Option<PathBuf> = None;
        let mut unpin: Option<usize> = None;
        for (i, p) in self.pins.iter().enumerate().take(6) {
            let half = (w - 4.0) / 2.0;
            let br = Rect::from_min_size(Pos2::new(x0 + (half + 4.0) * (i % 2) as f32, y + 25.0 * (i / 2) as f32), Vec2::new(half, 21.0));
            let xr = Rect::from_min_size(Pos2::new(br.right() - 20.0, br.top()), Vec2::new(20.0, 21.0));
            let label: String = name_of(p).chars().take(16).collect();
            if pill_tip(ui, Rect::from_min_max(br.min, Pos2::new(xr.left() - 2.0, br.bottom())), &label, self.dir == *p, &p.display().to_string()) {
                go = Some(p.clone());
            }
            if pill_tip(ui, xr, "x", false, "Remove this pinned folder") {
                unpin = Some(i);
            }
        }
        y += 25.0 * self.pins.len().min(6).div_ceil(2) as f32;
        if let Some(i) = unpin {
            self.pins.remove(i);
            self.save();
        }
        // current folder
        if pill_tip(ui, Rect::from_min_size(Pos2::new(x0, y), Vec2::new(36.0, 22.0)), "UP", false, "Parent folder") {
            go = self.dir.parent().map(Path::to_path_buf);
        }
        let pinned = self.pins.contains(&self.dir);
        if pill_tip(ui, Rect::from_min_size(Pos2::new(x0 + w - 44.0, y), Vec2::new(44.0, 22.0)), "PIN", pinned, "Keep this folder as a button above") {
            if pinned {
                self.pins.retain(|p| *p != self.dir);
            } else if self.pins.len() < 6 {
                self.pins.push(self.dir.clone());
            }
            self.save();
        }
        let full = self.dir.display().to_string();
        let n = full.chars().count();
        let short = if n > 34 { format!("...{}", full.chars().skip(n - 32).collect::<String>()) } else { full };
        ui.painter().text(Pos2::new(x0 + 44.0, y + 11.0), Align2::LEFT_CENTER, short, mono(9.5), DIM());
        y += 28.0;
        ui.put(Rect::from_min_size(Pos2::new(x0, y), Vec2::new(w, 22.0)), egui::TextEdit::singleline(&mut self.search).font(mono(11.5)).hint_text("search in this folder...").desired_width(w).margin(egui::Margin::symmetric(6, 3)));
        y += 28.0;

        // the list
        let lr = Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x0 + w, rect.bottom() - 66.0));
        ui.painter().rect_filled(lr, rad(4), shade(-0.035));
        ui.painter().rect_stroke(lr, rad(4), Stroke::new(1.0_f32, LINE()), StrokeKind::Inside);
        let q = self.search.to_lowercase();
        let rows: Vec<(PathBuf, bool)> = self.list.iter().filter(|(p, _)| q.is_empty() || name_of(p).to_lowercase().contains(&q)).cloned().collect();
        if ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| lr.contains(p)) && self.drag.is_none() {
            self.scroll -= ui.input(|i| i.smooth_scroll_delta.y);
        }
        // arrows walk the sounds
        let typing = ui.memory(|m| m.focused().is_some());
        let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
        if (up || down) && !typing && !rows.is_empty() {
            let cur = self.sel.as_ref().and_then(|s| rows.iter().position(|r| r.0 == *s));
            let k = match cur {
                Some(k) if down => (k + 1).min(rows.len() - 1),
                Some(k) => k.saturating_sub(1),
                None => 0,
            };
            self.sel = Some(rows[k].0.clone());
            self.scroll = self.scroll.clamp((k as f32 + 1.0) * ROW - lr.height() + 4.0, k as f32 * ROW);
            if self.audition && !rows[k].1 && crate::audio::is_audio(&rows[k].0) {
                act = FbAct::Preview(rows[k].0.clone());
            }
        }
        self.scroll = self.scroll.clamp(0.0, (rows.len() as f32 * ROW + 4.0 - lr.height()).max(0.0));
        let pa = ui.painter().with_clip_rect(lr.shrink(1.0));
        let first = (self.scroll / ROW) as usize;
        for (k, (p, is_dir)) in rows.iter().enumerate().skip(first).take((lr.height() / ROW) as usize + 2) {
            let rr = Rect::from_min_size(Pos2::new(lr.left() + 2.0, lr.top() + 2.0 + k as f32 * ROW - self.scroll), Vec2::new(lr.width() - 8.0, ROW - 2.0));
            if !rr.intersect(lr).is_positive() {
                continue;
            }
            let resp = ui.interact(rr.intersect(lr), egui::Id::new(("fbrow", k)), Sense::click_and_drag());
            let on = self.sel.as_ref() == Some(p);
            if on || resp.hovered() {
                pa.rect_filled(rr, rad(4), if on { ACCENT() } else { PANEL2() });
            }
            let fg = if on { Color32::BLACK } else { WHITE() };
            let c = Pos2::new(rr.left() + 12.0, rr.center().y);
            if *is_dir {
                // a little folder
                pa.rect_filled(Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(12.0, 8.0)), rad(1), if on { fg } else { MID() });
                pa.rect_filled(Rect::from_min_size(c + Vec2::new(-6.0, -5.0), Vec2::new(6.0, 3.0)), rad(1), if on { fg } else { MID() });
            } else {
                // a little wave
                let pts: Vec<Pos2> = (0..=10).map(|i| c + Vec2::new(i as f32 - 5.0, -(i as f32 * 1.25).sin() * 4.0)).collect();
                pa.add(egui::Shape::line(pts, Stroke::new(1.2_f32, if on { fg } else { ACCENT() })));
            }
            let label = name_of(p);
            pa.with_clip_rect(Rect::from_min_max(rr.min, Pos2::new(rr.right() - 4.0, rr.bottom())).intersect(lr)).text(Pos2::new(rr.left() + 24.0, rr.center().y), Align2::LEFT_CENTER, label, mono(11.0), fg);
            if resp.clicked() {
                if *is_dir {
                    go = Some(p.clone());
                } else {
                    self.sel = Some(p.clone());
                    if self.audition && crate::audio::is_audio(p) {
                        act = FbAct::Preview(p.clone());
                    }
                }
            }
            if resp.double_clicked() && !*is_dir {
                act = FbAct::Load(p.clone());
            }
            if resp.drag_started() && !*is_dir {
                self.sel = Some(p.clone());
                self.drag = Some(p.clone());
            }
        }
        if rows.is_empty() {
            pa.text(lr.center(), Align2::CENTER_CENTER, "no sounds or folders here", mono(10.5), DIM());
        }
        if rows.len() as f32 * ROW + 4.0 > lr.height() {
            let total = rows.len() as f32 * ROW + 4.0;
            let track = Rect::from_min_max(Pos2::new(lr.right() - 7.0, lr.top()), lr.max);
            let th = (lr.height() * lr.height() / total).max(24.0);
            let resp = ui.interact(track, egui::Id::new("fb_scrollbar"), Sense::click_and_drag());
            if let Some(q) = resp.interact_pointer_pos() {
                self.scroll = ((q.y - track.top() - th * 0.5) / (track.height() - th).max(1.0)).clamp(0.0, 1.0) * (total - lr.height());
            }
            let ty = track.top() + (track.height() - th) * self.scroll / (total - lr.height());
            ui.painter().rect_filled(Rect::from_min_size(Pos2::new(track.left() + 1.0, ty), Vec2::new(5.0, th)), rad(2), if resp.hovered() || resp.dragged() { ACCENT() } else { MID() });
        }
        if let Some(d) = go {
            self.go(d);
        }

        // bottom: listening and the double-click target
        let by = rect.bottom() - 58.0;
        if pill_tip(ui, Rect::from_min_size(Pos2::new(x0, by), Vec2::new(84.0, 22.0)), "AUTO-PLAY", self.audition, "Play a sound when it is picked") {
            self.audition = !self.audition;
            self.save();
            if !self.audition {
                act = FbAct::StopPreview;
            }
        }
        if pill_tip(ui, Rect::from_min_size(Pos2::new(x0 + 87.0, by), Vec2::new(46.0, 22.0)), "STOP", false, "Stop the preview") {
            act = FbAct::StopPreview;
        }
        if pill_tip(ui, Rect::from_min_size(Pos2::new(x0 + 136.0, by), Vec2::new(52.0, 22.0)), "PASTE", false, "Load the file whose path you copied in your file manager") {
            act = FbAct::Paste;
        }
        ui.painter().text(Pos2::new(rect.right() - 108.0, by + 11.0), Align2::RIGHT_CENTER, "load into", mono(9.5), DIM());
        for (i, n) in ["A", "B", "C"].iter().enumerate() {
            if pill_tip(ui, Rect::from_min_size(Pos2::new(rect.right() - 102.0 + 31.0 * i as f32, by), Vec2::new(28.0, 22.0)), n, self.target == i, "Oscillator that a double-click loads into") {
                self.target = i;
            }
        }
        ui.painter().text(Pos2::new(x0, rect.bottom() - 18.0), Align2::LEFT_CENTER, "Double-click: load. PASTE: load a copied file path.", mono(9.0), DIM());
        act
    }
}
