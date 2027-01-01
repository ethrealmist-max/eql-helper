//! Zone maps from the game's own maps folder (standard EQ map .txt files) with quest pins.
//!
//! Map files: `L x1, y1, z1, x2, y2, z2, r, g, b` and `P x, y, z, r, g, b, size, label`.
//! Their x/y are the *negated* /loc axes: a /loc or /way of "Y, X, Z" sits at map (-X, -Y).

use super::*;
use eframe::egui::{Pos2, Rect, Stroke, Vec2};

/// short file name -> the zone name the game prints on "You have entered ..."
pub const ZONES: &[(&str, &str)] = &[
    ("qeynos", "South Qeynos"), ("qeynos2", "North Qeynos"), ("qrg", "Surefall Glade"), ("qeytoqrg", "Qeynos Hills"),
    ("qey2hh1", "West Karana"), ("northkarana", "North Karana"), ("southkarana", "South Karana"), ("eastkarana", "East Karana"),
    ("highpass", "Highpass Hold"), ("highkeep", "High Keep"), ("freportn", "North Freeport"), ("freportw", "West Freeport"),
    ("freporte", "East Freeport"), ("runnyeye", "Clan RunnyEye"), ("beholder", "Gorge of King Xorbb"), ("blackburrow", "Blackburrow"),
    ("paw", "Infected Paw"), ("rivervale", "Rivervale"), ("kithicor", "Kithicor Forest"), ("commons", "West Commonlands"),
    ("ecommons", "East Commonlands"), ("erudnint", "Erudin Palace"), ("erudnext", "Erudin"), ("nektulos", "Nektulos Forest"),
    ("lavastorm", "Lavastorm Mountains"), ("halas", "Halas"), ("everfrost", "Everfrost Peaks"), ("soldunga", "Solusek's Eye"),
    ("soldungb", "Nagafen's Lair"), ("misty", "Misty Thicket"), ("nro", "Northern Desert of Ro"), ("sro", "Southern Desert of Ro"),
    ("befallen", "Befallen"), ("oasis", "Oasis of Marr"), ("tox", "Toxxulia Forest"), ("hole", "The Hole"),
    ("neriaka", "Neriak Foreign Quarter"), ("neriakb", "Neriak Commons"), ("neriakc", "Neriak Third Gate"), ("najena", "Najena"),
    ("qcat", "Qeynos Catacombs"), ("innothule", "Innothule Swamp"), ("feerrott", "The Feerrott"), ("cazicthule", "Cazic-Thule"),
    ("oggok", "Oggok"), ("rathemtn", "Rathe Mountains"), ("lakerathe", "Lake Rathetear"), ("grobb", "Grobb"),
    ("gfaydark", "Greater Faydark"), ("akanon", "Ak'Anon"), ("steamfont", "Steamfont Mountains"), ("lfaydark", "Lesser Faydark"),
    ("crushbone", "Crushbone"), ("mistmoore", "Castle Mistmoore"), ("kaladima", "South Kaladim"), ("kaladimb", "North Kaladim"),
    ("felwithea", "Northern Felwithe"), ("felwitheb", "Southern Felwithe"), ("unrest", "Estate of Unrest"), ("kedge", "Kedge Keep"),
    ("guktop", "Upper Guk"), ("gukbottom", "Lower Guk"), ("butcher", "Butcherblock Mountains"), ("oot", "Ocean of Tears"),
    ("cauldron", "Dagnor's Cauldron"), ("airplane", "Plane of Sky"), ("fearplane", "Plane of Fear"), ("hateplane", "Plane of Hate"),
    ("permafrost", "Permafrost Keep"), ("kerraridge", "Kerra Isle"), ("paineel", "Paineel"), ("arena", "The Arena"),
    ("erudsxing", "Erud's Crossing"), ("soltemple", "Temple of Solusek Ro"), ("stonebrunt", "Stonebrunt Mountains"),
    ("warrens", "The Warrens"), ("nektropos", "Nektropos"), ("lakenerius", "Lake Nerius"),
    // Kunark
    ("fieldofbone", "The Field of Bone"), ("warslikswood", "Warsliks Woods"), ("droga", "Temple of Droga"),
    ("cabeast", "Cabilis"), ("swampofnohope", "Swamp of No Hope"), ("firiona", "Tomar's Terrorfields"), ("tomarsterrorfield", "Tomar's Terrorfields"), ("tomarsterrorfields", "Tomar's Terrorfields"),
    ("lakeofillomen", "Lake of Ill Omen"), ("dreadlands", "Dreadlands"), ("burningwood", "Burning Woods"), ("kaesora", "Kaesora"),
    ("sebilis", "Old Sebilis"), ("citymist", "City of Mist"), ("skyfire", "Skyfire Mountains"), ("frontiermtns", "Frontier Mountains"),
    ("overthere", "The Overthere"), ("emeraldjungle", "Emerald Jungle"), ("trakanon", "Trakanon's Teeth"),
    ("timorous", "Timorous Deep"), ("kurn", "Kurn's Tower"), ("karnor", "Karnor's Castle"), ("chardok", "Chardok"),
    ("dalnir", "Crypt of Dalnir"), ("charasis", "Howling Stones"), ("veeshan", "Veeshan's Peak"), ("nurga", "Mines of Nurga"),
    ("veksar", "Veksar"), ("newsebexp", "Sebilis (expansion)"),
];

pub fn long_name(short: &str) -> Option<&'static str> {
    ZONES.iter().find(|(s, _)| *s == short).map(|(_, l)| *l)
}

#[derive(Clone)]
#[allow(dead_code)]
pub struct MapPoint {
    pub pos: Pos2,
    pub z: f32,
    pub col: Color32,
    pub label: String,
}

#[derive(Clone)]
pub struct ZoneMap {
    pub short: String,
    pub lines: Vec<(Pos2, Pos2, f32, Color32)>,
    pub points: Vec<MapPoint>,
    pub bounds: Rect,
    pub zmin: f32,
    pub zmax: f32,
}

#[derive(Clone)]
pub struct View {
    pub zoom: f32,
    pub center: Pos2,
    pub fit: bool,
    pub labels: bool,
    pub zone_lines: bool,
    pub kinds: [bool; 4], // npc, collect, kill, spawns
    pub follow: bool,
}

impl Default for View {
    fn default() -> Self {
        View { zoom: 1.0, center: Pos2::ZERO, fit: true, labels: true, zone_lines: true, kinds: [true; 4], follow: false }
    }
}

fn nums(s: &str) -> Vec<f32> {
    s.split(',').map(|x| x.trim().parse::<f32>().unwrap_or(f32::NAN)).collect()
}

fn parse_into(text: &str, m: &mut ZoneMap) {
    for line in text.lines() {
        let line = line.trim();
        if let Some(r) = line.strip_prefix('L') {
            let v = nums(r);
            if v.len() >= 9 && v[..6].iter().all(|x| x.is_finite()) {
                let col = Color32::from_rgb(v[6] as u8, v[7] as u8, v[8] as u8);
                m.lines.push((Pos2::new(v[0], v[1]), Pos2::new(v[3], v[4]), (v[2] + v[5]) / 2.0, col));
            }
        } else if let Some(r) = line.strip_prefix('P') {
            let parts: Vec<&str> = r.splitn(8, ',').collect();
            if parts.len() >= 8 {
                let f = |i: usize| parts[i].trim().parse::<f32>().unwrap_or(0.0);
                m.points.push(MapPoint {
                    pos: Pos2::new(f(0), f(1)),
                    z: f(2),
                    col: Color32::from_rgb(f(3) as u8, f(4) as u8, f(5) as u8),
                    label: parts[7].trim().replace('_', " "),
                });
            }
        }
    }
}

/// Read base map + its numbered layers (name_1.txt, name_2.txt, ...).
pub fn load(dir: &Path, short: &str) -> Option<ZoneMap> {
    let base = std::fs::read_to_string(dir.join(format!("{short}.txt"))).ok()?;
    let mut m = ZoneMap { short: short.to_string(), lines: Vec::new(), points: Vec::new(), bounds: Rect::NOTHING, zmin: 0.0, zmax: 0.0 };
    parse_into(&base, &mut m);
    for i in 1..=3 {
        if let Ok(t) = std::fs::read_to_string(dir.join(format!("{short}_{i}.txt"))) {
            parse_into(&t, &mut m);
        }
    }
    let mut b = Rect::NOTHING;
    let (mut zmin, mut zmax) = (f32::MAX, f32::MIN);
    for (a, c, z, _) in &m.lines {
        b.extend_with(*a);
        b.extend_with(*c);
        zmin = zmin.min(*z);
        zmax = zmax.max(*z);
    }
    for p in &m.points {
        b.extend_with(p.pos);
    }
    if !b.is_positive() {
        return None;
    }
    m.bounds = b;
    m.zmin = if zmin <= zmax { zmin } else { 0.0 };
    m.zmax = if zmin <= zmax { zmax } else { 0.0 };
    Some(m)
}

/// Every map in the folder: zone name -> short file name.
pub fn scan(dir: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        let Some(stem) = n.strip_suffix(".txt") else { continue };
        if stem.contains('_') {
            continue;
        }
        if stem == "cabwest" {
            continue; // EQL: one Cabilis, cabeast has all of it
        }
        let name = long_name(stem).map(|s| s.to_string()).unwrap_or_else(|| stem.to_string());
        out.insert(name, stem.to_string());
    }
    out
}

/// /way "Y, X[, Z]" -> map position.
pub fn way_to_map(coords: &str) -> Option<(Pos2, Option<f32>)> {
    let v: Vec<f32> = coords.split(|c| c == ',' || c == ' ').filter(|s| !s.trim().is_empty()).filter_map(|s| s.trim().parse().ok()).collect();
    if v.len() < 2 {
        return None;
    }
    Some((Pos2::new(-v[1], -v[0]), v.get(2).copied()))
}

/// "Your Location is 123.45, -67.89, 3.12" (Y, X, Z)
pub fn loc_from_line(line: &str) -> Option<(f32, f32, f32)> {
    let i = line.find("Your Location is ")?;
    let v: Vec<f32> = line[i + 17..].split(',').filter_map(|s| s.trim().trim_end_matches('.').parse().ok()).collect();
    (v.len() >= 3).then(|| (v[0], v[1], v[2]))
}

#[derive(Clone)]
pub struct Pin {
    pub pos: Pos2,
    pub kind: usize, // 0 npc, 1 collect, 2 kill, 3 extra spawn, 4 ground spawn
    pub title: String,
    pub lines: Vec<String>,
    pub way: String,
    pub sure: &'static str, // known | guess | takp
    pub col: Color32,
    pub srcs: Vec<&'static str>,
    pub conflict: Option<String>,
    pub other: Option<Pos2>,
}

impl App {
    fn map_dir(&self) -> Option<PathBuf> {
        let d = PathBuf::from(self.settings.eq_dir.trim()).join("maps");
        d.is_dir().then_some(d)
    }

    pub(crate) fn map_short_for(&self, zone: &str) -> Option<String> {
        if game::same_zone(zone, "cabilis") {
            return Some("cabeast".into());
        }
        self.map_files.iter().find(|(n, s)| game::same_zone(n, zone) || game::same_zone(s, zone)).map(|(_, s)| s.clone())
    }

    /// Quest pins for a zone: NPCs to talk to / hand in, items to collect, mobs to kill.
    /// Every location is cross-checked with TAKP; TAKP fills in anything with no location.
    fn map_pins(&self, zone: &str, pal: &Palette) -> Vec<Pin> {
        let mut pins: Vec<Pin> = Vec::new();
        let place = |pins: &mut Vec<Pin>, pick: &sourcing::WayPick, kind: usize, title: String, line: String, col: Color32| {
            let Some((pos, _)) = way_to_map(&pick.coords) else { return };
            // wiki markup or a bare zone name is not a name for a pin
            let mut title = title.replace("[[", "").replace("]]", "").trim().to_string();
            if title.is_empty() || game::same_zone(&title, zone) || self.qdata.zone(&title).is_some() {
                title = line.split(" for ").next().unwrap_or("quest spot").trim_start_matches("sells ").to_string();
            }
            if let Some(p) = pins.iter_mut().find(|p| p.pos.distance(pos) < 2.0 && p.kind == kind) {
                if !p.lines.contains(&line) {
                    p.lines.push(line);
                }
                return;
            }
            let sure = match pick.level {
                0 => "known",
                1 => "takp",
                _ => "guess",
            };
            pins.push(Pin {
                pos,
                kind,
                title,
                lines: vec![line],
                way: format!("/way {}", pick.coords.trim()),
                sure,
                col,
                srcs: pick.srcs.clone(),
                conflict: pick.conflict.clone(),
                other: pick.other.as_deref().and_then(way_to_map).map(|x| x.0),
            });
            // every other TAKP spawn point of a mob, as small marks
            if kind == 2 {
                for a in &pick.alts {
                    if let Some((ap, _)) = way_to_map(a) {
                        pins.push(Pin { pos: ap, kind: 3, title: pins.last().map(|p| p.title.clone()).unwrap_or_default(), lines: vec![], way: format!("/way {a}"), sure: "takp", col, srcs: vec!["TAKP"], conflict: None, other: None });
                    }
                }
            }
        };
        let here = |z: Option<&str>| z.map(|z| game::same_zone(z, zone)).unwrap_or(false);
        for q in &self.qdata.quests {
            if !self.quest_in_scope(q) {
                continue;
            }
            for (si, s) in q.stages.iter().enumerate() {
                for (ti, st) in s.steps.iter().enumerate() {
                    if self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) {
                        continue;
                    }
                    let in_zone = here(st.zone.as_deref());
                    let qline = format!("{} - {}", q.name, s.name);
                    // NPCs you talk to / hand in to
                    if in_zone && st.kind != "collect" {
                        let name = st.npc.clone().or_else(|| st.way.as_ref().map(|w| w.0.clone())).unwrap_or_default();
                        if let Some(pick) = self.best_way(&name, Some(zone), st.way.as_ref(), st.way_note.as_deref()) {
                            let what = if st.kind == "turnin" { "hand in" } else { "talk" };
                            place(&mut pins, &pick, 0, if name.is_empty() { pick.label.clone() } else { name.clone() }, format!("{what}: {qline}"), pal.pink);
                        }
                    }
                    if st.kind != "collect" && st.targets.is_empty() {
                        continue;
                    }
                    let item = st.item.clone().unwrap_or_default();
                    let what = if item.is_empty() { qline.clone() } else { format!("{item} for {qline}") };
                    let mut placed = false;
                    for h in &st.how {
                        if !h.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(in_zone) {
                            continue;
                        }
                        match h.how.as_str() {
                            "kill" => {
                                for m in h.mobs.iter().take(4) {
                                    let given = h.way.as_ref().filter(|w| w.0.eq_ignore_ascii_case(m)).or_else(|| st.way.as_ref().filter(|w| in_zone && w.0.eq_ignore_ascii_case(m)));
                                    if let Some(pick) = self.best_way(m, Some(zone), given, None) {
                                        place(&mut pins, &pick, 2, m.clone(), what.clone(), pal.warn);
                                        placed = true;
                                    }
                                }
                            }
                            "buy" => {
                                let v = h.npc.clone().unwrap_or_default();
                                if let Some(pick) = self.best_way(&v, Some(zone), h.way.as_ref(), None) {
                                    place(&mut pins, &pick, 0, v.clone(), format!("sells {what}"), pal.amber);
                                    placed = true;
                                }
                            }
                            _ => {
                                if let Some(w) = &h.way {
                                    if let Some(pick) = self.best_way("", Some(zone), Some(w), None) {
                                        let (k, c) = if h.how == "ground" { (4, pal.good) } else { (1, pal.item) };
                                        let extra = h.detail.as_deref().map(|d| format!(" ({d})")).unwrap_or_default();
                                        place(&mut pins, &pick, k, if item.is_empty() { w.0.clone() } else { item.clone() }, format!("{}{extra} - {what}", icons::how(&h.how).1.to_lowercase()), c);
                                        placed = true;
                                    }
                                }
                            }
                        }
                    }
                    for (mob, mz) in st.kill_list() {
                        if !mz.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(in_zone) {
                            continue;
                        }
                        if let Some(pick) = self.best_way(&mob, Some(zone), None, None) {
                            place(&mut pins, &pick, 2, mob.clone(), what.clone(), pal.warn);
                            placed = true;
                        }
                    }
                    if !placed && in_zone && st.kind == "collect" {
                        let name = st.way.as_ref().map(|w| w.0.clone()).unwrap_or_default();
                        if let Some(pick) = self.best_way(&name, Some(zone), st.way.as_ref(), st.way_note.as_deref()) {
                            place(&mut pins, &pick, 1, if item.is_empty() { pick.label.clone() } else { item.clone() }, what.clone(), pal.item);
                        }
                    }
                }
            }
        }
        pins
    }
    pub(crate) fn ui_map(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let Some(dir) = self.map_dir() else {
            ui.label(RichText::new("No maps folder found. Set your EverQuest Legends folder in Settings > Setup & folders - maps are read from its 'maps' folder.").color(pal.amber));
            return;
        };
        if self.map_files.is_empty() {
            self.map_files = scan(&dir);
        }
        let zone = self.map_zone.clone().or_else(|| self.current_zone.clone());
        let mut copied: Option<String> = None;
        // ---------------- toolbar
        ui.horizontal_wrapped(|ui| {
            let mut pick = zone.clone().unwrap_or_default();
            let shown = zone.as_deref().map(|z| game::clean_zone(z)).unwrap_or_else(|| "pick a zone".into());
            egui::ComboBox::from_id_salt("map_zone").selected_text(RichText::new(format!("🗺 {shown}")).strong()).height(500.0).width(240.0).show_ui(ui, |ui| {
                if let Some(c) = &self.current_zone {
                    ui.selectable_value(&mut pick, c.clone(), RichText::new(format!("📍 {} (you)", game::clean_zone(c))).color(pal.reward));
                    ui.separator();
                }
                for n in self.map_files.keys() {
                    ui.selectable_value(&mut pick, n.clone(), n);
                }
            });
            if Some(&pick) != zone.as_ref() && !pick.is_empty() {
                self.map_zone = Some(pick);
                self.map_view.fit = true;
            }
            if self.map_zone.is_some() && self.current_zone.is_some() && crate::heraldry::small_button(ui, "📍 back to my zone").clicked() {
                self.map_zone = None;
                self.map_view.fit = true;
            }
            if ui.small_button("⛶ fit").clicked() {
                self.map_view.fit = true;
            }
            ui.separator();
            let v = &mut self.map_view;
            ui.checkbox(&mut v.kinds[0], RichText::new("💬 NPCs").color(pal.pink));
            ui.checkbox(&mut v.kinds[1], RichText::new("📦 items").color(pal.item));
            crate::heraldry::checkbox(ui, &mut v.kinds[2], RichText::new("⚔ kills").color(pal.warn));
            ui.checkbox(&mut v.kinds[3], RichText::new("all spawn points").small());
            ui.checkbox(&mut v.labels, RichText::new("map labels").small());
            ui.checkbox(&mut v.follow, RichText::new("follow me").small()).on_hover_text("Keep your last /loc in the middle");
        });
        let Some(zone) = zone else {
            ui.label(RichText::new("Pick a zone above, or start watching the log so the map follows you.").color(pal.weak));
            return;
        };
        let Some(short) = self.map_short_for(&zone) else {
            ui.label(RichText::new(format!("No map file for {zone} in {}", dir.display())).color(pal.amber));
            return;
        };
        if self.map_cache.as_ref().map(|m| m.short != short).unwrap_or(true) {
            self.map_cache = load(&dir, &short);
            self.map_view.fit = true;
        }
        let Some(m) = self.map_cache.clone() else {
            ui.label(RichText::new(format!("Couldn't read {short}.txt")).color(pal.warn));
            return;
        };
        let pins = self.map_pins(&zone, &pal);
        let me = self.my_loc.clone().filter(|(z, ..)| game::same_zone(z, &zone)).map(|(_, y, x, _)| Pos2::new(-x, -y));

        let mut pin_at: Option<(f32, f32)> = None;
        let mut del_pin: Option<usize> = None;
        // ---------------- canvas
        let avail = ui.available_size() - Vec2::new(0.0, 4.0);
        let side = 260.0_f32.min(avail.x * 0.3);
        ui.horizontal_top(|ui| {
            let (resp, painter) = ui.allocate_painter(Vec2::new(avail.x - side - 10.0, avail.y), egui::Sense::click_and_drag());
            let rect = resp.rect;
            let v = &mut self.map_view;
            if v.fit {
                v.center = m.bounds.center();
                v.zoom = (rect.width() / m.bounds.width().max(1.0)).min(rect.height() / m.bounds.height().max(1.0)) * 0.94;
                v.fit = false;
            }
            if v.follow {
                if let Some(p) = me {
                    v.center = p;
                }
            }
            if resp.dragged() {
                v.center -= resp.drag_delta() / v.zoom;
                v.follow = false;
            }
            if resp.hovered() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll != 0.0 {
                    let mouse = ui.input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
                    let before = v.center + (mouse - rect.center()) / v.zoom;
                    v.zoom = (v.zoom * (1.0 + scroll * 0.0025)).clamp(0.01, 40.0);
                    v.center = before - (mouse - rect.center()) / v.zoom;
                }
            }
            let (zoom, center) = (v.zoom, v.center);
            let to_screen = |p: Pos2| rect.center() + (p - center) * zoom;
            let bg = if self.settings.night_mode { Color32::from_rgb(18, 20, 26) } else { Color32::from_rgb(246, 243, 234) };
            painter.rect_filled(rect, 6.0, bg);
            let painter = painter.with_clip_rect(rect);
            let night = self.settings.night_mode;
            for (a, b, _, c) in &m.lines {
                let (a, b) = (to_screen(*a), to_screen(*b));
                if !rect.intersects(Rect::from_two_pos(a, b)) {
                    continue;
                }
                // dark map colours get lifted at night so walls stay visible
                let c = if night && (c.r() as u32 + c.g() as u32 + c.b() as u32) < 200 { Color32::from_rgb(150, 155, 165) } else { *c };
                painter.line_segment([a, b], Stroke::new(1.0_f32, c));
            }
            let font = egui::FontId::proportional(11.0);
            for p in &m.points {
                let s = to_screen(p.pos);
                if !rect.contains(s) {
                    continue;
                }
                let zl = p.label.starts_with("to ");
                if zl && !v.zone_lines {
                    continue;
                }
                if !zl && !v.labels {
                    continue;
                }
                painter.circle_filled(s, 2.5, p.col);
                if zoom > 0.25 || zl {
                    painter.text(s + Vec2::new(4.0, 0.0), egui::Align2::LEFT_CENTER, &p.label, font.clone(), if night { Color32::from_gray(200) } else { Color32::from_gray(60) });
                }
            }
            // pins (kills under items under NPCs)
            let mouse = resp.hover_pos();
            let mut hover: Option<&Pin> = None;
            for kind in [3usize, 2, 1, 4, 0] {
                let on = match kind {
                    3 => v.kinds[3] && v.kinds[2],
                    4 => v.kinds[1],
                    k => v.kinds[k],
                };
                if !on {
                    continue;
                }
                for p in pins.iter().filter(|p| p.kind == kind) {
                    let s = to_screen(p.pos);
                    if !rect.expand(10.0).contains(s) {
                        continue;
                    }
                    let r = if kind == 3 { 3.0 } else { 6.5 };
                    let ring = match p.sure {
                        "known" => pal.good,
                        "takp" => pal.amber,
                        _ => pal.warn,
                    };
                    match kind {
                        4 => {
                            // star for ground spawns
                            let pts: Vec<Pos2> = (0..10).map(|i| {
                                let a = std::f32::consts::PI * (i as f32) / 5.0 - std::f32::consts::FRAC_PI_2;
                                let rr = if i % 2 == 0 { r + 2.5 } else { r * 0.45 };
                                s + Vec2::new(a.cos() * rr, a.sin() * rr)
                            }).collect();
                            painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(1.5_f32, Color32::BLACK)));
                            for i in 0..5 {
                                painter.add(egui::Shape::convex_polygon(vec![s, pts[i * 2], pts[(i * 2 + 1) % 10]], p.col, Stroke::NONE));
                                painter.add(egui::Shape::convex_polygon(vec![s, pts[(i * 2 + 1) % 10], pts[(i * 2 + 2) % 10]], p.col, Stroke::NONE));
                            }
                        }
                        2 | 3 => {
                            // diamond for mobs
                            let pts = vec![s + Vec2::new(0.0, -r), s + Vec2::new(r, 0.0), s + Vec2::new(0.0, r), s + Vec2::new(-r, 0.0)];
                            painter.add(egui::Shape::convex_polygon(pts, p.col.linear_multiply(if kind == 3 { 0.6 } else { 1.0 }), Stroke::new(1.0_f32, Color32::BLACK)));
                        }
                        _ => {
                            painter.circle(s, r, p.col, Stroke::new(2.0_f32, ring));
                        }
                    }
                    if let Some(o) = p.other {
                        let os = to_screen(o);
                        painter.add(egui::Shape::dashed_line(&[s, os], Stroke::new(1.2_f32, pal.amber), 5.0, 4.0));
                        painter.circle_stroke(os, 5.0, Stroke::new(1.5_f32, pal.amber));
                        painter.text(s + Vec2::new(-14.0, -12.0), egui::Align2::CENTER_CENTER, "⚠", egui::FontId::proportional(13.0), pal.amber);
                    }
                    if kind != 3 {
                        painter.text(s + Vec2::new(8.0, -8.0), egui::Align2::LEFT_BOTTOM, &p.title, egui::FontId::proportional(12.0), p.col);
                    }
                    if mouse.map(|mp| mp.distance(s) < r + 3.0).unwrap_or(false) {
                        hover = Some(p);
                    }
                }
            }
            // your own pins
            let mut hover_mine: Option<usize> = None;
            for (i, up) in self.settings.pins.iter().enumerate().filter(|(_, p)| game::same_zone(&p.zone, &zone)) {
                let s = to_screen(Pos2::new(-up.x, -up.y));
                if !rect.expand(10.0).contains(s) {
                    continue;
                }
                painter.circle(s, 6.0, pal.violet, Stroke::new(2.0_f32, Color32::WHITE));
                painter.text(s + Vec2::new(9.0, -8.0), egui::Align2::LEFT_BOTTOM, format!("📌 {}", up.label), egui::FontId::proportional(12.0), pal.violet);
                if mouse.map(|mp| mp.distance(s) < 9.0).unwrap_or(false) {
                    hover_mine = Some(i);
                }
            }
            if resp.secondary_clicked() {
                if let Some(mp) = mouse {
                    let w = center + (mp - rect.center()) / zoom;
                    pin_at = Some((-w.y, -w.x));
                }
            }
            if let Some(i) = hover_mine {
                let up = &self.settings.pins[i];
                resp.clone().on_hover_text_at_pointer(format!("📌 {} (your pin)
/way {:.0}, {:.0}
Click to copy · manage pins in the list on the right", up.label, up.y, up.x));
                if resp.clicked() {
                    copied = Some(format!("/way {:.0}, {:.0}", up.y, up.x));
                }
            }
            if let Some(p) = me {
                let s = to_screen(p);
                painter.circle(s, 7.0, pal.accent, Stroke::new(2.5_f32, Color32::WHITE));
                painter.text(s + Vec2::new(10.0, 0.0), egui::Align2::LEFT_CENTER, "you (last /loc)", egui::FontId::proportional(12.0), pal.accent);
            }
            // cursor position as a /way
            if let Some(mp) = mouse {
                let w = center + (mp - rect.center()) / zoom;
                painter.text(rect.left_bottom() + Vec2::new(8.0, -8.0), egui::Align2::LEFT_BOTTOM, format!("/way {:.0}, {:.0}   (click to copy · right-click to add your own pin)", -w.y, -w.x), egui::FontId::monospace(12.0), pal.weak);
            }
            if let Some(p) = hover {
                let from = if p.srcs.len() > 1 { format!("{} - they agree", p.srcs.join(" + ")) } else { p.srcs.join("") };
                let mut tip = format!("{}\n{}\n{}  (from {from})\nClick to copy", p.title, p.lines.iter().take(6).cloned().collect::<Vec<_>>().join("\n"), p.way);
                if let Some(c) = &p.conflict {
                    tip.push_str(&format!("\n\n⚠ {c}\n(dashed line = the other source's spot)"));
                }
                resp.clone().on_hover_text_at_pointer(tip);
                if resp.clicked() {
                    copied = Some(p.way.clone());
                }
            } else if resp.clicked() && hover_mine.is_none() {
                if let Some(mp) = mouse {
                    let w = center + (mp - rect.center()) / zoom;
                    copied = Some(format!("/way {:.0}, {:.0}", -w.y, -w.x));
                }
            }

            // ---------------- side list
            ui.vertical(|ui| {
                ui.set_width(side);
                ui.label(RichText::new(game::clean_zone(&zone)).strong().size(15.0).color(pal.reward));
                ui.label(RichText::new(format!("{short}.txt · {} lines", m.lines.len())).small().color(pal.weak));
                if me.is_none() {
                    ui.label(RichText::new("Type /loc in game to put yourself on the map (log must be watched).").small().color(pal.weak));
                }
                ui.separator();
                egui::ScrollArea::vertical().id_salt("map_pins").show(ui, |ui| {
                    if pins.is_empty() {
                        ui.label(RichText::new("No quest locations known in this zone for your quests.").color(pal.weak));
                    }
                    let n_conf = pins.iter().filter(|p| p.conflict.is_some()).count();
                    if n_conf > 0 {
                        crate::heraldry::label(ui, RichText::new(format!("⚠ {n_conf} spot(s) where EQL wiki and TAKP disagree - dashed lines on the map. Hover a pin for both.")).small().color(pal.amber));
                        ui.add_space(4.0);
                    }
                    for kind in [0usize, 4, 1, 2] {
                        let mut list: Vec<&Pin> = pins.iter().filter(|p| p.kind == kind).collect();
                        let mut seen_t: HashSet<String> = HashSet::new();
                        list.retain(|p| seen_t.insert(p.title.to_lowercase()));
                        if list.is_empty() {
                            continue;
                        }
                        ui.label(RichText::new(["💬 NPCs", "📦 Items", "⚔ Kill", "", "✨ Ground spawns (pick up)"][kind]).strong().color(list[0].col));
                        for p in list {
                            let mut r = None;
                            ui.horizontal_wrapped(|ui| {
                                let warn = if p.conflict.is_some() { " ⚠" } else { "" };
                                r = Some(
                                    ui.add(egui::Button::new(RichText::new(format!("{}{warn}", p.title)).color(p.col)).frame(false))
                                        .on_hover_text(format!("{}\n{} - from {} - click to copy and center{}", p.lines.join("\n"), p.way, p.srcs.join(" + "), p.conflict.as_ref().map(|c| format!("\n⚠ {c}")).unwrap_or_default())),
                                );
                                sources::source_badges(ui, &p.srcs, 12.0, sourcing::src_icon);
                                let kind = if p.kind == 1 || p.kind == 4 { sources::Ent::Item } else { sources::Ent::Npc };
                                sourcing::source_icons(ui, &pal, &p.title, kind, &[]);
                            });
                            let r = r.unwrap();
                            if r.clicked() {
                                copied = Some(p.way.clone());
                                self.map_view.center = p.pos;
                                self.map_view.zoom = self.map_view.zoom.max(0.6);
                                self.map_view.follow = false;
                            }
                        }
                    }
                    let (forage, ground_nowhere) = self.zone_forage_ground(&zone);
                    if !ground_nowhere.is_empty() {
                        ui.add_space(4.0);
                        crate::heraldry::label(ui, RichText::new("✨ Ground spawns - spot not known").strong().color(pal.good));
                        for (it, why) in &ground_nowhere {
                            ui.horizontal_wrapped(|ui| {
                                self.ent(ui, it, sources::Ent::Item, RichText::new(it).color(pal.good));
                                ui.label(RichText::new(why).small().color(pal.weak));
                            });
                        }
                    }
                    if !forage.is_empty() {
                        ui.add_space(4.0);
                        ui.label(RichText::new("🌿 Forage here").strong().color(pal.reward)).on_hover_text("Use the Forage skill (or a forage ability) anywhere outdoors in this zone - no fixed spot");
                        for (it, why) in &forage {
                            ui.horizontal_wrapped(|ui| {
                                self.item_icon(ui, it, 16.0);
                                self.ent(ui, it, sources::Ent::Item, RichText::new(it).color(pal.reward));
                                ui.label(RichText::new(why).small().color(pal.weak));
                            });
                        }
                    }
                    let mine: Vec<(usize, Pin2)> = self.settings.pins.iter().enumerate().filter(|(_, p)| game::same_zone(&p.zone, &zone)).map(|(i, p)| (i, p.clone())).collect();
                    ui.add_space(4.0);
                    crate::heraldry::label(ui, RichText::new("📌 My pins").strong().color(pal.violet)).on_hover_text("Right-click anywhere on the map to add one");
                    if mine.is_empty() {
                        ui.label(RichText::new("Right-click the map to add your own marker (camp spots, hidden doors...).").small().color(pal.weak));
                    }
                    for (i, p) in &mine {
                        ui.horizontal(|ui| {
                            if ui.add(egui::Button::new(RichText::new(&p.label).color(pal.violet)).frame(false)).on_hover_text("Click to copy the /way and center").clicked() {
                                copied = Some(format!("/way {:.0}, {:.0}", p.y, p.x));
                                self.map_view.center = Pos2::new(-p.x, -p.y);
                                self.map_view.follow = false;
                            }
                            if ui.small_button("✖").on_hover_text("Remove this pin").clicked() {
                                del_pin = Some(*i);
                            }
                        });
                    }
                    ui.add_space(6.0);
                    crate::heraldry::label(ui, RichText::new("✨ star = ground spawn to pick up.\nRing: green = EQL wiki or two sources agree, amber = TAKP only (classic spawn), red = a guess.\n📖 EQL wiki  ⚒ TAKP  🌀 ZAM  📜 quest text\nDrag to move, wheel to zoom.").small().color(pal.weak));
                });
            });
        });
        if let Some(i) = del_pin {
            if i < self.settings.pins.len() {
                self.settings.pins.remove(i);
                self.save_settings();
            }
        }
        if let Some((y, x)) = pin_at {
            self.pin_draft = Some(Pin2 { zone: zone.clone(), label: String::new(), y, x });
        }
        if let Some(c) = copied {
            let ctx = ui.ctx().clone();
            self.copy_command(&ctx, &c);
        }
    }

    /// Items to forage in this zone, and ground spawns here with no known spot: (item, quest).
    pub(crate) fn zone_forage_ground(&self, zone: &str) -> (Vec<(String, String)>, Vec<(String, String)>) {
        let (mut f, mut g): (Vec<(String, String)>, Vec<(String, String)>) = (vec![], vec![]);
        for q in &self.qdata.quests {
            if !self.quest_in_scope(q) {
                continue;
            }
            for (si, s) in q.stages.iter().enumerate() {
                for (ti, st) in s.steps.iter().enumerate() {
                    if st.kind != "collect" || self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) {
                        continue;
                    }
                    let Some(item) = st.item.clone() else { continue };
                    if self.holding(&item) >= st.count.unwrap_or(1) {
                        continue;
                    }
                    for h in &st.how {
                        if !h.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(false) {
                            continue;
                        }
                        let why = format!("{} - {}", q.name, s.name);
                        let list = match h.how.as_str() {
                            "forage" => &mut f,
                            "ground" if h.way.is_none() => &mut g,
                            _ => continue,
                        };
                        if !list.iter().any(|(i, _)| i == &item) {
                            list.push((item.clone(), why));
                        }
                    }
                }
            }
        }
        (f, g)
    }

    /// "Name your pin" box after right-clicking the map.
    pub(crate) fn ui_pin_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.pin_draft.take() else { return };
        let mut keep = true;
        let mut save = false;
        egui::Window::new("📌 New map pin").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(format!("{} at /way {:.0}, {:.0}", d.zone, d.y, d.x));
            let r = ui.add(egui::TextEdit::singleline(&mut d.label).hint_text("name it, e.g. good camp spot").desired_width(260.0));
            r.request_focus();
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if ui.button(RichText::new("Save").strong()).clicked() || enter {
                    save = true;
                }
                if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    keep = false;
                }
            });
        });
        if save {
            if d.label.trim().is_empty() {
                d.label = "my pin".into();
            }
            self.settings.pins.push(d);
            self.save_settings();
        } else if keep {
            self.pin_draft = Some(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn way_and_loc() {
        let (p, z) = way_to_map("-250, 1100, 3").unwrap();
        assert_eq!((p.x, p.y, z), (-1100.0, 250.0, Some(3.0)));
        assert_eq!(loc_from_line("[Mon Dec 14 07:00:00 2026] Your Location is -250.10, 1100.00, 3.12"), Some((-250.1, 1100.0, 3.12)));
        let mut m = ZoneMap { short: "x".into(), lines: vec![], points: vec![], bounds: Rect::NOTHING, zmin: 0.0, zmax: 0.0 };
        parse_into("L 1, 2, 3, 4, 5, 6, 10, 20, 30\nP -767, 783, 0.0660, 150, 0, 200, 3, to_Lake_of_Ill_Omen", &mut m);
        assert_eq!(m.lines.len(), 1);
        assert_eq!(m.points[0].label, "to Lake of Ill Omen");
    }
}
