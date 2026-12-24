//! Gear Loadouts: what each of your loadouts (race / class combos) wears.
//!
//! EQL keeps loadouts and the gear on them on its servers - nothing on disk says what loadout 7 wears.
//! So the app keeps its own record: every time you /outputfile inventory, the worn gear in it is saved
//! under the classes your last /who showed (each loadout is its own class combo). Swap, /who,
//! /outputfile inventory, and that loadout's gear is here from then on.
//!
//! The <Char>_<server>_LO<n>.ini files are the game's per-loadout settings: hotbars, spell sets and
//! auto-skills. They're only read here, never written.

use super::*;

/// Equipment slots in /outputfile order (EQ slot numbers 0-22). EQL calls charm and power source "Any Slot".
pub const SLOTS: [&str; 23] = [
    "Any Slot", "Ear", "Head", "Face", "Ear", "Neck", "Shoulders", "Arms", "Back", "Wrist", "Wrist", "Range", "Hands", "Primary", "Secondary", "Fingers", "Fingers", "Chest", "Legs", "Feet",
    "Waist", "Any Slot", "Ammo",
];
/// Short labels like the in-game window
const SHORT: [&str; 23] = ["Any", "Ear", "Head", "Face", "Ear", "Neck", "Shldr", "Arms", "Back", "Wrist", "Wrist", "Range", "Hands", "Pri", "Sec", "Fin", "Fin", "Chest", "Legs", "Feet", "Waist", "Any", "Ammo"];

/// The in-game layout: rows of slot numbers (row 1 is offset half a box, like the game).
const LAYOUT: [&[usize]; 4] = [&[1, 5, 3, 2, 4], &[15, 9, 7, 12, 10, 16], &[6, 17, 8, 20, 18, 19], &[13, 14, 11, 22, 0, 21]];

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Worn {
    pub slot: usize,
    pub name: String,
    pub id: u32,
    /// what's slotted into it (EQL's Exaltation slots): (name, id)
    #[serde(default)]
    pub extras: Vec<(String, u32)>,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Snap {
    pub classes: Vec<String>,
    pub race: String,
    pub level: u32,
    /// when the inventory file was written
    pub taken: i64,
    pub worn: Vec<Worn>,
    /// the loadout file (LO number) that was in use, best guess
    #[serde(default)]
    pub lo: Option<u32>,
}

impl Snap {
    pub fn key(&self) -> String {
        key_of(&self.classes)
    }
    pub fn at(&self, slot: usize) -> Option<&Worn> {
        self.worn.iter().find(|w| w.slot == slot)
    }
}

pub fn key_of(classes: &[String]) -> String {
    if classes.is_empty() {
        "unknown".into()
    } else {
        classes.join("/")
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Store {
    /// class combo ("PAL/MNK/ENC") -> its latest gear
    pub snaps: BTreeMap<String, Snap>,
    /// your own names for loadouts
    pub labels: BTreeMap<String, String>,
    /// class combo -> loadout number you set by hand
    pub lo_set: BTreeMap<String, u32>,
    /// the inventory file time we last read
    pub last_file: i64,
}

impl Store {
    fn path() -> PathBuf {
        app_dir().join("eql_gear_loadouts.json")
    }
    pub fn load() -> Self {
        std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), t);
        }
    }
    pub fn lo_of(&self, key: &str) -> Option<u32> {
        self.lo_set.get(key).copied().or_else(|| self.snaps.get(key).and_then(|s| s.lo))
    }
}

/// Worn gear from an /outputfile inventory file.
pub fn parse_worn(text: &str) -> Vec<Worn> {
    let mut out: Vec<Worn> = Vec::new();
    let mut seen = [0usize; 23];
    for l in text.lines().skip(1) {
        let p: Vec<&str> = l.trim_end_matches('\r').split('\t').collect();
        if p.len() < 3 {
            continue;
        }
        let (loc, name) = (p[0].trim(), p[1].trim());
        let id: u32 = p[2].trim().parse().unwrap_or(0);
        if let Some((top, _)) = loc.split_once("-Slot") {
            // something slotted into a worn item
            if SLOTS.contains(&top) && !name.eq_ignore_ascii_case("empty") && !name.is_empty() {
                if let Some(w) = out.last_mut() {
                    if SLOTS[w.slot] == top {
                        w.extras.push((name.to_string(), id));
                    }
                }
            }
            continue;
        }
        // the n-th "Ear" is the n-th slot called Ear
        let nth = SLOTS.iter().filter(|s| **s == loc).count();
        if nth == 0 {
            if !out.is_empty() || loc.starts_with("General") {
                // past the worn section
                if loc.starts_with("General") || loc.starts_with("Bank") {
                    break;
                }
            }
            continue;
        }
        let k = SLOTS.iter().position(|s| *s == loc).unwrap_or(0);
        let which = seen[k];
        seen[k] += 1;
        let Some(slot) = SLOTS.iter().enumerate().filter(|(_, s)| **s == loc).map(|(i, _)| i).nth(which) else { continue };
        if name.is_empty() || name.eq_ignore_ascii_case("empty") {
            continue;
        }
        out.push(Worn { slot, name: name.to_string(), id, extras: Vec::new() });
    }
    out
}

/// One of the game's loadout files.
#[derive(Clone, Default)]
pub struct LoFile {
    pub n: u32,
    pub path: PathBuf,
    pub modified: i64,
    /// spell sets: (name, gems)
    pub spell_sets: Vec<(String, usize)>,
    /// items on hotbars: (name, icon, item id)
    pub hot_items: Vec<(String, u32, u32)>,
    /// abilities / skills / combat abilities on hotbars, by name
    pub hot_other: Vec<String>,
}

pub fn read_lo(path: &Path, n: u32) -> LoFile {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
    let mut f = LoFile { n, path: path.to_path_buf(), modified, ..Default::default() };
    let mut sets: BTreeMap<u32, (String, usize, bool)> = BTreeMap::new();
    for l in text.lines() {
        let l = l.trim();
        if let Some(r) = l.strip_prefix("SpellLoadout") {
            // SpellLoadout1.name=Buffs-50 / SpellLoadout1.inuse=1 / SpellLoadout1.slot3=76
            let Some((num, rest)) = r.split_once('.') else { continue };
            let Ok(num) = num.parse::<u32>() else { continue };
            let e = sets.entry(num).or_default();
            if let Some(v) = rest.strip_prefix("name=") {
                e.0 = v.to_string();
            } else if rest == "inuse=1" {
                e.2 = true;
            } else if rest.starts_with("slot") {
                e.1 += 1;
            }
        } else if l.starts_with("Page") && l.contains("Button") {
            // Page1Button4=M-1,A624,lrW000e0001EE000,4842,,Umbral Platemail Breastplate +7
            let Some((_, v)) = l.split_once('=') else { continue };
            let p: Vec<&str> = v.split(',').collect();
            if p.len() >= 6 {
                let name = p[5..].join(",").trim().to_string();
                if let Some(icon) = p[1].strip_prefix('A').and_then(|x| x.parse::<u32>().ok()) {
                    if !name.is_empty() {
                        let id = p[3].trim().parse().unwrap_or(0);
                        if !f.hot_items.iter().any(|h| h.0 == name) {
                            f.hot_items.push((name, icon, id));
                        }
                        continue;
                    }
                }
                let label = p[4].trim();
                if !label.is_empty() && !f.hot_other.iter().any(|h| h == label) {
                    f.hot_other.push(label.to_string());
                }
            }
        }
    }
    f.spell_sets = sets.into_values().filter(|s| s.2).map(|s| (if s.0.is_empty() { "(no name)".into() } else { s.0 }, s.1)).collect();
    f
}

/// Every <Char>_<server>_LO<n>.ini in the game folder for this character.
pub fn lo_files(eq: &Path, prefix: &str) -> Vec<LoFile> {
    let pre = format!("{}_lo", prefix.to_lowercase());
    let mut v: Vec<LoFile> = std::fs::read_dir(eq)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    let num = n.strip_prefix(&pre)?.strip_suffix(".ini")?.parse::<u32>().ok()?;
                    Some(read_lo(&e.path(), num))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|f| f.n);
    v
}

/// "Umbral Platemail Helm +5" -> ("Umbral Platemail Helm", 5)
pub fn tier(name: &str) -> (String, u32) {
    character::tier_of(name)
}

#[derive(Default)]
pub struct GearUi {
    pub sel: String,
    pub cmp: String,
    pub lo: Vec<LoFile>,
    pub lo_read: Option<Instant>,
    pub checked: Option<Instant>,
}

impl App {
    /// "Aylia_freeport" - the prefix of the character's game files (from the log name).
    pub(crate) fn gear_prefix(&self) -> Option<String> {
        let mut logs = self.all_logs();
        let want = self.settings.character.to_lowercase();
        logs.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        logs.reverse();
        let log = logs.iter().find(|p| !want.is_empty() && p.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with(&format!("eqlog_{want}_"))).unwrap_or(false)).or(logs.first())?;
        let stem = log.file_stem()?.to_string_lossy().to_string();
        Some(stem.strip_prefix("eqlog_").unwrap_or(&stem).to_string())
    }

    /// Every few seconds: a new inventory file? Save the worn gear under the loadout you were on.
    pub(crate) fn gear_tick(&mut self) {
        if self.gear_ui.checked.map(|t| t.elapsed() < Duration::from_secs(8)).unwrap_or(false) || self.char_loading {
            return;
        }
        self.gear_ui.checked = Some(Instant::now());
        let Some(eq) = game::find_eq_dir(&self.settings.eq_dir) else { return };
        let Some(prefix) = self.gear_prefix() else { return };
        let inv = eq.join(format!("{prefix}-Inventory.txt"));
        let Ok(meta) = std::fs::metadata(&inv) else { return };
        let t = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
        if t <= self.gear.last_file {
            return;
        }
        let Ok(text) = std::fs::read_to_string(&inv) else { return };
        let worn = parse_worn(&text);
        self.gear.last_file = t;
        if worn.is_empty() {
            self.gear.save();
            return;
        }
        // who you were when you wrote it: your last /who before the file (a couple of minutes' slack)
        let (level, classes, race) = match self.chr.who_at(t + 120) {
            Some(w) => (w.1, w.2.clone(), w.3.clone().unwrap_or_default()),
            None => (self.chr.level.unwrap_or(0), self.chr.classes.clone(), self.chr.race.clone().unwrap_or_default()),
        };
        // the loadout file in use: the one the game saved most recently
        let lo = lo_files(&eq, &prefix).into_iter().max_by_key(|f| f.modified).map(|f| f.n);
        let snap = Snap { classes, race, level, taken: t, worn, lo };
        let key = snap.key();
        let changed = self.gear.snaps.get(&key).map(|s| s.worn != snap.worn).unwrap_or(true);
        self.gear.snaps.insert(key.clone(), snap);
        self.gear.save();
        if self.gear_ui.sel.is_empty() || changed {
            self.gear_ui.sel = key.clone();
        }
        if changed {
            self.feed_dim(&format!("Gear saved for your {key} loadout"));
        }
    }

    fn gear_lo_refresh(&mut self) {
        if self.gear_ui.lo_read.map(|t| t.elapsed() < Duration::from_secs(20)).unwrap_or(false) {
            return;
        }
        self.gear_ui.lo_read = Some(Instant::now());
        let (Some(eq), Some(prefix)) = (game::find_eq_dir(&self.settings.eq_dir), self.gear_prefix()) else { return };
        self.gear_ui.lo = lo_files(&eq, &prefix);
        // the game's own icons for items on your hotbars
        let mut g = self.icons.game.borrow_mut();
        let before = g.len();
        for f in &self.gear_ui.lo {
            for (name, icon, _) in &f.hot_items {
                g.insert(name.to_lowercase(), *icon);
                g.insert(eql_quest_finder::base_name(name).to_lowercase(), *icon);
            }
        }
        if g.len() != before {
            self.icons.by_name.borrow_mut().clear();
        }
    }

    /// One equipment box, like the in-game window.
    fn gear_box(&self, ui: &mut egui::Ui, pal: &Palette, rect: egui::Rect, slot: usize, w: Option<&Worn>, other: Option<Option<&Worn>>) -> Option<String> {
        let p = ui.painter_at(rect.expand(2.0));
        let differs = match other {
            Some(o) => o.map(|x| &x.name) != w.map(|x| &x.name),
            None => false,
        };
        p.rect_filled(rect, 4.0, Color32::from_rgb(28, 30, 36));
        p.rect_stroke(rect, 4.0, egui::Stroke::new(if differs { 2.0_f32 } else { 1.0_f32 }, if differs { pal.amber } else { Color32::from_rgb(70, 74, 84) }));
        let resp = ui.interact(rect, ui.id().with(("gearbox", slot)), egui::Sense::click());
        match w {
            Some(w) => {
                let icon = self.icon_id(&w.name);
                let mut drawn = false;
                if let Some(id) = icon {
                    if let Some(t) = self.icon_tex(ui.ctx(), id) {
                        p.image(t, rect.shrink(5.0), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        drawn = true;
                    }
                }
                if !drawn {
                    p.text(rect.center(), egui::Align2::CENTER_CENTER, &w.name.chars().take(10).collect::<String>(), egui::FontId::proportional(9.0), pal.item);
                }
                let (_, t) = tier(&w.name);
                if t > 0 {
                    p.text(rect.right_bottom() + egui::vec2(-3.0, -2.0), egui::Align2::RIGHT_BOTTOM, format!("+{t}"), egui::FontId::proportional(11.0), pal.reward);
                }
                if !w.extras.is_empty() {
                    p.circle_filled(rect.right_top() + egui::vec2(-6.0, 6.0), 3.5, pal.violet);
                }
                p.text(rect.left_top() + egui::vec2(3.0, 1.0), egui::Align2::LEFT_TOP, SHORT[slot], egui::FontId::proportional(9.0), Color32::from_gray(150));
                let resp = resp.on_hover_ui(|ui| {
                    ui.label(RichText::new(&w.name).strong().color(pal.item));
                    ui.label(RichText::new(format!("{} · item {}", SLOTS[slot], w.id)).small().color(pal.weak));
                    for (x, _) in &w.extras {
                        ui.label(RichText::new(format!("• {x}")).small().color(pal.violet));
                        if let Some(fx) = self.lookups.item(x) {
                            for f in &fx.fx {
                                ui.label(RichText::new(format!("     {}: {}", f.kind, f.spell)).small().color(pal.weak));
                            }
                        }
                    }
                    if let Some(Some(o)) = other {
                        if o.name != w.name {
                            ui.label(RichText::new(format!("The other loadout wears: {}", o.name)).small().color(pal.amber));
                        }
                    } else if let Some(None) = other {
                        ui.label(RichText::new("The other loadout has nothing here").small().color(pal.amber));
                    }
                    ui.label(RichText::new("Click: everything about it in this app · right-click: wiki and other sites").small().color(pal.weak));
                });
                let base = tier(&w.name).0;
                resp.context_menu(|ui| self.ent_menu_body(ui, &base, sources::Ent::Item, &[]));
                if resp.clicked() {
                    return Some(base);
                }
            }
            None => {
                p.text(rect.center(), egui::Align2::CENTER_CENTER, SHORT[slot], egui::FontId::proportional(11.0), Color32::from_gray(110));
                resp.on_hover_text(format!("{} - empty", SLOTS[slot]));
            }
        }
        None
    }

    /// The paper doll for one loadout.
    fn gear_doll(&mut self, ui: &mut egui::Ui, pal: &Palette, snap: &Snap, other: Option<&Snap>) {
        let cell = 52.0;
        let gap = 6.0;
        let portrait_w = 140.0;
        let w = portrait_w + gap * 2.0 + 6.0 * (cell + gap);
        let h = 4.0 * (cell + gap) + gap;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 6.0, Color32::from_rgb(18, 20, 26));
        p.rect_stroke(rect, 6.0, egui::Stroke::new(1.0_f32, Color32::from_rgb(60, 64, 74)));
        // portrait: the weapon you hold, big, with your classes under it
        let pr = egui::Rect::from_min_size(rect.min + egui::vec2(gap, gap), egui::vec2(portrait_w, 3.0 * (cell + gap) - gap));
        p.rect_filled(pr, 4.0, Color32::from_rgb(24, 26, 32));
        p.rect_stroke(pr, 4.0, egui::Stroke::new(1.0_f32, Color32::from_rgb(60, 64, 74)));
        if let Some(wpn) = snap.at(13).or(snap.at(14)) {
            if let Some(t) = self.icon_id(&wpn.name).and_then(|id| self.icon_tex(ui.ctx(), id)) {
                let s = 84.0;
                let r = egui::Rect::from_center_size(pr.center() - egui::vec2(0.0, 14.0), egui::vec2(s, s));
                p.image(t, r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        let cls: Vec<String> = snap.classes.iter().map(|c| character::class_name(c)).collect();
        p.text(pr.center_bottom() + egui::vec2(0.0, -20.0), egui::Align2::CENTER_BOTTOM, if snap.race.is_empty() { String::new() } else { snap.race.clone() }, egui::FontId::proportional(12.0), pal.reward);
        p.text(pr.center_bottom() + egui::vec2(0.0, -5.0), egui::Align2::CENTER_BOTTOM, format!("Level {}", snap.level), egui::FontId::proportional(11.0), Color32::from_gray(170));
        let _ = cls;
        let x0 = pr.right() + gap * 2.0;
        let mut clicked = None;
        for (row, slots) in LAYOUT.iter().enumerate() {
            let off = if slots.len() == 5 { (cell + gap) / 2.0 } else { 0.0 };
            for (i, slot) in slots.iter().enumerate() {
                let r = egui::Rect::from_min_size(egui::pos2(x0 + off + i as f32 * (cell + gap), rect.top() + gap + row as f32 * (cell + gap)), egui::vec2(cell, cell));
                let o = other.map(|o| o.at(*slot));
                if let Some(n) = self.gear_box(ui, pal, r, *slot, snap.at(*slot), o) {
                    clicked = Some(n);
                }
            }
        }
        // row 4 has no portrait above it: classes go there
        let cr = egui::Rect::from_min_size(egui::pos2(rect.left() + gap, rect.top() + gap + 3.0 * (cell + gap)), egui::vec2(portrait_w, cell));
        let mut y = cr.top() + 4.0;
        for c in &snap.classes {
            let n = character::class_name(c);
            p.text(egui::pos2(cr.left() + 8.0, y), egui::Align2::LEFT_TOP, format!("{} {n}", icons::class(&n)), egui::FontId::proportional(12.0), class_color(&n, pal, self.settings.night_mode));
            y += 16.0;
        }
        if let Some(n) = clicked {
            *self.ent_jump.borrow_mut() = Some(home::Jump::Search(n));
        }
    }

    pub(crate) fn ui_gear(&mut self, ui: &mut egui::Ui, pal: Palette) {
        self.gear_lo_refresh();
        let current = key_of(&self.cur_classes());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("🎽 Gear Loadouts").size(20.0).strong().color(pal.reward));
            ui.label(RichText::new(format!("{} loadout{} recorded", self.gear.snaps.len(), if self.gear.snaps.len() == 1 { "" } else { "s" })).small().color(pal.weak));
        });
        self.swap_note(ui, &pal);
        ui.label(
            RichText::new("EQL keeps loadouts on its servers, so the app records them as you go: swap loadout, type /who, then /outputfile inventory - that loadout's gear is saved here. Read only - nothing is changed in the game.")
                .small()
                .color(pal.weak),
        );
        ui.separator();
        let mut keys: Vec<String> = self.gear.snaps.keys().cloned().collect();
        keys.sort_by_key(|k| (self.gear.lo_of(k).unwrap_or(99), k.clone()));
        if self.gear_ui.sel.is_empty() || !self.gear.snaps.contains_key(&self.gear_ui.sel) {
            self.gear_ui.sel = if self.gear.snaps.contains_key(&current) { current.clone() } else { keys.first().cloned().unwrap_or_default() };
        }
        egui::SidePanel::left("gear_list").resizable(true).default_width(260.0).show_inside(ui, |ui| {
            ui.label(RichText::new("Your loadouts").strong().color(pal.amber));
            egui::ScrollArea::vertical().id_salt("gear_list_s").show(ui, |ui| {
                for k in &keys {
                    let s = &self.gear.snaps[k];
                    let lo = self.gear.lo_of(k);
                    let label = self.gear.labels.get(k).cloned().unwrap_or_default();
                    let sel = self.gear_ui.sel == *k;
                    let mut txt = format!("{}{}", lo.map(|n| format!("#{n}  ")).unwrap_or_default(), s.classes.iter().map(|c| character::class_name(c)).collect::<Vec<_>>().join(" / "));
                    if !label.is_empty() {
                        txt.push_str(&format!("  ({label})"));
                    }
                    let r = ui.selectable_label(sel, RichText::new(txt).color(if *k == current { pal.good } else { pal.item }).strong());
                    ui.label(RichText::new(format!("   lvl {} · {} items · saved {}{}", s.level, s.worn.len(), ago(s.taken), if *k == current { " · current" } else { "" })).small().color(pal.weak));
                    if r.clicked() {
                        self.gear_ui.sel = k.clone();
                    }
                }
                if keys.is_empty() {
                    ui.label(RichText::new("None yet - type /who and then /outputfile inventory in game.").color(pal.weak));
                }
                // loadout files with no gear recorded yet
                let known: Vec<u32> = keys.iter().filter_map(|k| self.gear.lo_of(k)).collect();
                let missing: Vec<u32> = self.gear_ui.lo.iter().map(|f| f.n).filter(|n| !known.contains(n)).collect();
                if !missing.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("Loadout files with no gear recorded yet: #{}", missing.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", #"))).small().color(pal.weak))
                        .on_hover_text("Swap to that loadout in game, /who, then /outputfile inventory");
                }
            });
        });
        let Some(snap) = self.gear.snaps.get(&self.gear_ui.sel).cloned() else { return };
        let key = self.gear_ui.sel.clone();
        egui::ScrollArea::vertical().id_salt("gear_main").auto_shrink([false; 2]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for c in &snap.classes {
                    let n = character::class_name(c);
                    ui.label(RichText::new(format!("{} {n}", icons::class(&n))).size(16.0).strong().color(class_color(&n, &pal, self.settings.night_mode)));
                }
                ui.label(RichText::new(format!("level {} · {}", snap.level, if snap.race.is_empty() { "race unknown".into() } else { format!("{} (from /who - an illusion shows here too)", snap.race) })).small().color(pal.weak));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Name:").small());
                let mut l = self.gear.labels.get(&key).cloned().unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut l).hint_text("e.g. Iksar tank").desired_width(150.0)).changed() {
                    if l.trim().is_empty() {
                        self.gear.labels.remove(&key);
                    } else {
                        self.gear.labels.insert(key.clone(), l);
                    }
                    self.gear.save();
                }
                ui.label(RichText::new("Loadout #").small());
                let cur = self.gear.lo_of(&key);
                egui::ComboBox::from_id_salt("gear_lo").selected_text(cur.map(|n| n.to_string()).unwrap_or_else(|| "?".into())).width(50.0).show_ui(ui, |ui| {
                    for n in 1..=20u32 {
                        if ui.selectable_label(cur == Some(n), n.to_string()).clicked() {
                            self.gear.lo_set.insert(key.clone(), n);
                            self.gear.save();
                        }
                    }
                })
                .response
                .on_hover_text("Its number in the game's Loadouts list. The app guesses from which loadout file the game saved last - fix it here if it's wrong.");
                ui.label(RichText::new("Compare with").small());
                let cmp_txt = if self.gear_ui.cmp.is_empty() { "nothing".to_string() } else { self.gear_ui.cmp.clone() };
                egui::ComboBox::from_id_salt("gear_cmp").selected_text(cmp_txt).width(150.0).show_ui(ui, |ui| {
                    if ui.selectable_label(self.gear_ui.cmp.is_empty(), "nothing").clicked() {
                        self.gear_ui.cmp.clear();
                    }
                    for k in &keys {
                        if *k != key && ui.selectable_label(self.gear_ui.cmp == *k, k).clicked() {
                            self.gear_ui.cmp = k.clone();
                        }
                    }
                });
                if ui.small_button("🗑 Remove").on_hover_text("Remove this record from the app (doesn't touch the game)").clicked() {
                    self.gear.snaps.remove(&key);
                    self.gear.save();
                    self.gear_ui.sel.clear();
                }
            });
            ui.add_space(6.0);
            let other = self.gear.snaps.get(&self.gear_ui.cmp).filter(|_| self.gear_ui.cmp != key).cloned();
            self.gear_doll(ui, &pal, &snap, other.as_ref());
            ui.label(RichText::new(format!("Saved {} from your inventory file. purple dot = something slotted in (Exaltation); +N = upgrade tier.{}", ago(snap.taken), if other.is_some() { " Gold border = different in the other loadout." } else { "" })).small().color(pal.weak));
            ui.add_space(8.0);

            // ---- upgrades you can make right now: spare copies of what you wear
            Self::card(ui, &pal, "⬆ Merge spares into what you wear", pal.good, |ui| {
                let mut any = false;
                for w in &snap.worn {
                    let (base, t) = tier(&w.name);
                    let spares: Vec<&(String, u32, String, String)> = self.inv_raw.iter().filter(|r| tier(&r.0).0.eq_ignore_ascii_case(&base) && !SLOTS.contains(&r.2.as_str())).collect();
                    if spares.is_empty() {
                        continue;
                    }
                    any = true;
                    ui.horizontal_wrapped(|ui| {
                        self.ent(ui, &base, sources::Ent::Item, RichText::new(&w.name).color(pal.item));
                        ui.label(RichText::new(format!("({}) - you have", SLOTS[w.slot])).small().color(pal.weak));
                        for r in spares {
                            let (_, st) = tier(&r.0);
                            ui.label(RichText::new(format!("+{st} in {}", Place::from_location(&r.2).label())).color(pal.good));
                        }
                        ui.label(RichText::new(format!("· a +N copy adds 2^N points; your +{t} needs {} for +{}", 1u32 << t.min(31), t + 1)).small().color(pal.weak));
                    });
                }
                if !any {
                    ui.label(RichText::new("No spare copies of your worn gear in your last inventory export.").small().color(pal.weak));
                }
            });
            ui.add_space(6.0);

            // ---- differences
            if let Some(o) = &other {
                Self::card(ui, &pal, &format!("↔ {key} vs {}", self.gear_ui.cmp), pal.amber, |ui| {
                    egui::Grid::new("gear_diff").striped(true).spacing([14.0, 3.0]).show(ui, |ui| {
                        for slot in 0..23 {
                            let (a, b) = (snap.at(slot), o.at(slot));
                            if a.map(|x| &x.name) == b.map(|x| &x.name) {
                                continue;
                            }
                            ui.label(RichText::new(SLOTS[slot]).small().color(pal.weak));
                            for x in [a, b] {
                                match x {
                                    Some(x) => {
                                        ui.horizontal(|ui| {
                                            self.ent(ui, &tier(&x.name).0, sources::Ent::Item, RichText::new(&x.name).color(pal.item));
                                        });
                                    }
                                    None => {
                                        ui.label(RichText::new("-").color(pal.weak));
                                    }
                                }
                            }
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(6.0);
            }

            // ---- the game's file for this loadout
            if let Some(f) = self.gear.lo_of(&key).and_then(|n| self.gear_ui.lo.iter().find(|f| f.n == n)).cloned() {
                Self::card(ui, &pal, &format!("⚙ Loadout #{} settings (from {})", f.n, f.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()), pal.teal, |ui| {
                    ui.label(RichText::new(format!("Saved by the game {}", ago(f.modified))).small().color(pal.weak));
                    if !f.spell_sets.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Spell sets:").strong());
                            for (n, g) in &f.spell_sets {
                                ui.label(RichText::new(format!("{n} ({g} gems)")).color(pal.quest));
                            }
                        });
                    }
                    if !f.hot_items.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Items on hotbars:").strong());
                            for (n, _, _) in &f.hot_items {
                                self.ent(ui, &tier(n).0, sources::Ent::Item, RichText::new(n).small().color(pal.item));
                            }
                        });
                    }
                    if !f.hot_other.is_empty() {
                        ui.label(RichText::new(format!("Abilities on hotbars: {}", f.hot_other.join(", "))).small().color(pal.weak));
                    }
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worn_from_export() {
        let t = "Location\tName\tID\tCount\tSlots\nAny Slot\tUmbral Platemail Breastplate +7\t4842\t1\t11\nAny Slot-Slot8\tSpiky Splintmail (Exaltation)\t177858\t1\t11\nAny Slot-Slot9\tEmpty\t0\t0\t0\nEar\tIvandyr's Hoop +5\t10082\t1\t11\nHead\tUmbral Platemail Helm +5\t4841\t1\t11\nFace\tTriumphant Mask +5\t1539\t1\t11\nEar\tEarring of Bashing +5\t1538\t1\t11\nWrist\tA\t1\t1\t1\nWrist\tB\t2\t1\t1\nAny Slot\tPower\t3\t1\t1\nAmmo\tEmpty\t0\t0\t0\nGeneral 1\tBag\t5\t1\t1\n";
        let w = parse_worn(t);
        let at = |s: usize| w.iter().find(|x| x.slot == s).map(|x| x.name.as_str());
        assert_eq!(at(0), Some("Umbral Platemail Breastplate +7"));
        assert_eq!(w[0].extras, vec![("Spiky Splintmail (Exaltation)".to_string(), 177858)]);
        assert_eq!(at(1), Some("Ivandyr's Hoop +5"));
        assert_eq!(at(4), Some("Earring of Bashing +5"));
        assert_eq!(at(9), Some("A"));
        assert_eq!(at(10), Some("B"));
        assert_eq!(at(21), Some("Power"));
        assert_eq!(at(22), None);
        assert_eq!(w.len(), 8);
    }
}
