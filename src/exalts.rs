//! Items > 💎 Exaltations: every Exaltation you own from your newest /outputfile inventory - which
//! item it sits in (worn, in your Equipment collection, in a bag or the bank) or loose in your
//! Augmentation storage - with its effects from the EQL wiki.
//!
//! Exaltations are EQL's own: one effect (focus, click, worn or proc) taken off a levelled-up item
//! so it can go into another. Other EverQuest sites only know those effects as fixed parts of items,
//! so "Fishbone Earring (Exaltation)" is ONE of the Fishbone Earring's effects, not the earring.
//! In the export, an item's Exaltation sub-slots are 7 = focus, 8 = click, 9 = worn, 10 = proc (worked
//! out from a real export; slot +0, the Ornamentation, isn't an effect).

use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Exalt {
    pub name: String,
    pub id: u32,
    /// the item it's slotted into (None = loose)
    pub host: Option<String>,
    /// where that is: "Worn: Chest", "Bank 3", "Equipment collection", "Augmentation storage"...
    pub place: String,
    /// 0 worn, 1 equipment collection, 2 bags, 3 bank, 4 loose
    pub order: u8,
    /// which kind of effect it is, from the sub-slot it's in ("focus", "click", "worn", "proc")
    pub kind: Option<&'static str>,
}

/// Sub-slot number in an item -> the kind of Exaltation that goes there.
fn slot_kind(loc: &str) -> Option<&'static str> {
    match loc.rsplit_once("-Slot")?.1.trim() {
        "7" => Some("focus"),
        "8" => Some("click"),
        "9" => Some("worn"),
        "10" => Some("proc"),
        _ => None,
    }
}

fn place_name(loc: &str) -> (String, u8) {
    let l = loc.trim();
    if l.starts_with("Bank") || l.starts_with("SharedBank") {
        (l.replace("Bank", "Bank ").replace("Shared", "Shared ").replace("  ", " ").trim().to_string(), 3)
    } else if l.starts_with("General") {
        (format!("Bag slot {}", l.trim_start_matches("General").trim()), 2)
    } else if l == "Equipment" {
        ("Equipment collection".into(), 1)
    } else if l == "Augmentation" {
        ("Augmentation storage".into(), 4)
    } else if l == "Personal" || l.is_empty() {
        (l.to_string(), 2)
    } else {
        (format!("Worn: {l}"), 0)
    }
}


/// The item level an effect has to reach before it comes off as an Exaltation
/// (EQL wiki, Exaltations: focus +1, click +2, worn +3, proc +4).
/// Slots in the order the game's inventory window lists them (each once).
const SLOT_ORDER: [&str; 19] = ["Charm", "Ear", "Neck", "Head", "Face", "Shoulders", "Arms", "Back", "Wrist", "Hands", "Chest", "Waist", "Legs", "Feet", "Fingers", "Primary", "Secondary", "Range", "Ammo"];

/// An item slot number (as read from the wiki's "Slot:" line) as the picker names it.
fn slot_name(i: usize) -> &'static str {
    match i {
        0 => "Charm",
        21 => "Power source",
        _ => crate::gear::SLOTS.get(i).copied().unwrap_or(""),
    }
}

pub fn needed_level(kind: &str) -> u8 {
    match kind {
        "focus" => 1,
        "click" => 2,
        "worn" => 3,
        "proc" => 4,
        _ => 1,
    }
}

/// "Golden Efreeti Turban +5" -> ("Golden Efreeti Turban", 5); no "+N" -> level 0.
pub fn split_level(name: &str) -> (String, u8) {
    let n = name.trim();
    match n.rsplit_once(" +") {
        Some((b, l)) if !l.is_empty() && l.chars().all(|c| c.is_ascii_digit()) => (b.trim().to_string(), l.parse().unwrap_or(0)),
        _ => (n.to_string(), 0),
    }
}

/// Every levelled item in the export (name ends in "+N"), with where it is. Exaltations and their
/// sub-slots aren't included.
pub fn levelled_items(text: &str) -> Vec<(String, u8, String)> {
    let mut out = Vec::new();
    for l in text.lines().skip(1) {
        let p: Vec<&str> = l.split('\t').collect();
        if p.len() < 2 {
            continue;
        }
        let (loc, name) = (p[0].trim(), p[1].trim());
        if name == "Empty" || name.ends_with("(Exaltation)") {
            continue;
        }
        let (base, lv) = split_level(name);
        if !name.contains(" +") {
            continue;
        }
        let parent = loc.split("-Slot").next().unwrap_or(loc);
        let (place, _) = place_name(parent);
        let place = if loc.contains("-Slot") && !loc.starts_with("Equipment") { format!("{place} (in a bag)") } else { place };
        out.push((base, lv, place));
    }
    out.sort();
    out.dedup();
    out
}

/// What an effect does, as words you might search for: "spell haste", "life tap", "damage proc"...
/// Focus names follow fixed families; other effects are read from the game's spell data (EQL's own
/// client spell file), with a few name clues.
pub fn tags(kind: &str, spell: &str) -> Vec<&'static str> {
    let n = spell.to_lowercase();
    let mut t: Vec<&'static str> = Vec::new();
    let has = |w: &str| n.contains(w);
    // focus families
    if kind == "focus" {
        let fam: &[(&str, &[&'static str])] = &[
            ("spell haste", &["spell haste", "casting speed"]),
            ("affliction haste", &["dot haste", "casting speed", "damage over time"]),
            ("enhancement haste", &["buff haste", "casting speed"]),
            ("summoning haste", &["pet", "casting speed"]),
            ("burning affliction", &["dot damage", "damage over time", "spell damage"]),
            ("improved damage", &["nuke damage", "direct damage", "spell damage"]),
            ("improved vampirism", &["life tap"]),
            ("improved healing", &["healing"]),
            ("healing", &["healing"]),
            ("mana preservation", &["mana efficiency"]),
            ("affliction efficiency", &["mana efficiency", "damage over time"]),
            ("summoning efficiency", &["mana efficiency", "pet"]),
            ("reanimation efficiency", &["mana efficiency", "pet"]),
            ("enhancement efficiency", &["mana efficiency", "buff"]),
            ("extended enhancement", &["buff duration", "buff"]),
            ("extended affliction", &["dot duration", "damage over time"]),
            ("extended range", &["spell range"]),
            ("reagent conservation", &["reagents"]),
            ("resonance", &["bard instrument", "song"]),
            ("elemental foci", &["pet"]),
            ("foci", &["pet"]),
        ];
        for (w, tg) in fam {
            if has(w) {
                for x in *tg {
                    if !t.contains(x) {
                        t.push(x);
                    }
                }
            }
        }
        return t;
    }
    let mut add = |x: &'static str| {
        if !t.contains(&x) {
            t.push(x);
        }
    };
    if has("leech") || has("vampir") || has("siphon") || has("lifetap") || has("life tap") || has("drain life") || has("soul tap") {
        add("life tap");
    }
    if has("haste") {
        add("haste");
    }
    if has("cure") {
        add("cure");
    }
    if has("shrink") {
        add("size");
    }
    if has("breath") {
        add("water breathing");
    }
    if let Some(v) = crate::stackrules::db().find(spell) {
        // target type 13 is a life tap in the game's spell file
        if v.sp.t == 13 {
            add("life tap");
        }
        // hit points lost over a duration: a damage over time
        if v.sp.d > 0 && v.sp.e.iter().any(|e| e.1 == 0 && e.2 < 0) {
            add("damage over time");
        }
        for e in &v.sp.e {
            let (spa, base) = (e.1, e.2);
            match spa {
                0 | 79 if base < 0 => add("direct damage"),
                0 | 79 if base > 0 => add("healing"),
                1 => add("AC"),
                3 if base > 0 => add("run speed"),
                3 if base < 0 => add("snare"),
                4..=9 if base > 0 => add("stats"),
                4..=9 if base < 0 => add("stat debuff"),
                11 if base > 100 => add("haste"),
                11 if base > 0 && base < 100 => add("slow"),
                12 => add("invisibility"),
                14 => add("water breathing"),
                15 if base > 0 => add("mana regen"),
                21 => add("stun"),
                22 => add("charm"),
                31 => add("mez"),
                46..=50 if base > 0 => add("resists"),
                46..=50 if base < 0 => add("resist debuff"),
                55 => add("rune"),
                57 => add("levitate"),
                58 => add("illusion"),
                59 => add("damage shield"),
                89 => add("size"),
                99 => add("root"),
                _ => {}
            }
        }
    }
    // the EQL wiki's description of the spell fills in what the game data doesn't say
    if let Some((_, ws)) = crate::spelltimers::lookup(spell) {
        for x in desc_tags(&ws.desc) {
            if !t.contains(&x) {
                t.push(x);
            }
        }
    }
    if kind == "proc" && t.contains(&"direct damage") {
        t.push("damage proc");
    }
    t
}

/// What a spell does, read from its EQL wiki description.
pub fn desc_tags(desc: &str) -> Vec<&'static str> {
    let d = desc.to_lowercase();
    let mut t: Vec<&'static str> = Vec::new();
    let mut add = |x: &'static str| {
        if !t.contains(&x) {
            t.push(x);
        }
    };
    let has = |w: &str| d.contains(w);
    if has("siphon") || has("lifetap") || has("life tap") || has("drains") && has("health") || has("steal") && has("health") {
        add("life tap");
    }
    if (has("every 6 seconds") || has("over time") || has("progressively more damage") || has("each tick")) && has("damage") {
        add("damage over time");
    }
    if has("reducing the healing") || has("healing they can receive") {
        add("healing debuff");
    }
    if has("health regeneration") || has("health and mana regeneration") || has("hit point regeneration") {
        add("hp regen");
    }
    if has("mana regeneration") {
        add("mana regen");
    }
    if has("decreasing your resist") || has("lowers") && has("resist") || has("reduces") && has("resist") {
        add("resist debuff");
    } else if has("resist") && (has("increas") || has("improv") || has("raises")) {
        add("resists");
    }
    if has("attack speed") && (has("increas") || has("faster")) || has("haste") {
        add("haste");
    }
    if has("attack speed") && (has("slow") || has("decreas") || has("reduc")) {
        add("slow");
    }
    if has("damage shield") {
        add("damage shield");
    }
    if has("absorb") {
        add("rune");
    }
    if has("stun") {
        add("stun");
    }
    if has("mesmer") {
        add("mez");
    }
    if has("root") {
        add("root");
    }
    if has("movement speed") && (has("slow") || has("reduc") || has("decreas")) || has("snare") {
        add("snare");
    } else if has("movement speed") || has("run speed") {
        add("run speed");
    }
    if has("armor class") || has(" ac ") {
        add("AC");
    }
    if has("invisib") {
        add("invisibility");
    }
    if has("levitat") {
        add("levitate");
    }
    if has("breathe underwater") || has("water breathing") {
        add("water breathing");
    }
    if has("heals ") || has("restores") && has("health") {
        add("healing");
    }
    let dot = (has("every 6 seconds") || has("over time") || has("progressively more damage") || has("each tick")) && has("damage");
    if has("damage") && !dot && (has("deals") || has("causing") || has("strikes") || has("blasts")) {
        add("direct damage");
    }
    t
}

/// Does this search match? Every word you typed has to be in the name, item, effect or a tag.
pub fn matches(q: &str, hay: &[&str]) -> bool {
    let words: Vec<String> = q.split_whitespace().map(|w| w.to_lowercase()).collect();
    if words.is_empty() {
        return true;
    }
    let all = hay.join(" | ").to_lowercase();
    words.iter().all(|w| all.contains(w.as_str()))
}

/// Read an inventory export (Location, Name, ID, Count, Slots).
pub fn parse(text: &str) -> Vec<Exalt> {
    let rows: Vec<Vec<&str>> = text.lines().skip(1).map(|l| l.split('\t').collect()).filter(|p: &Vec<&str>| p.len() >= 2).collect();
    // "General 3-Slot1-Slot7" sits in "General 3-Slot1". A parent with room for more than 11 things,
    // or with ordinary items inside, is a bag or box - not gear.
    let mut at: HashMap<&str, usize> = HashMap::new();
    for (i, p) in rows.iter().enumerate() {
        at.insert(p[0].trim(), i);
    }
    let parent_of: Vec<Option<usize>> = rows.iter().map(|p| p[0].trim().rsplit_once("-Slot").and_then(|(par, _)| at.get(par).copied())).collect();
    let mut container: HashSet<usize> = HashSet::new();
    for (i, p) in rows.iter().enumerate() {
        if p.get(4).and_then(|x| x.trim().parse::<u32>().ok()).map(|n| n > 11).unwrap_or(false) {
            container.insert(i);
        }
        let n = p[1].trim();
        if let Some(pi) = parent_of[i] {
            if !n.eq_ignore_ascii_case("empty") && !n.ends_with("(Exaltation)") {
                container.insert(pi);
            }
        }
    }
    let mut out = Vec::new();
    for (i, p) in rows.iter().enumerate() {
        let name = p[1].trim();
        if !name.ends_with("(Exaltation)") {
            continue;
        }
        let id = p.get(2).and_then(|x| x.trim().parse().ok()).unwrap_or(0);
        let base_loc = p[0].split("-Slot").next().unwrap_or("");
        let (mut place, mut order) = place_name(base_loc);
        let host = match parent_of[i] {
            Some(pi) if !container.contains(&pi) => Some(rows[pi][1].trim().to_string()),
            _ => None,
        };
        if host.is_none() && order != 4 {
            place = format!("{place} (loose)");
            order = 4;
        }
        let kind = host.as_ref().and_then(|_| slot_kind(p[0]));
        out.push(Exalt { name: name.to_string(), id, host, place, order, kind });
    }
    out.sort_by(|a, b| a.order.cmp(&b.order).then(a.place.cmp(&b.place)).then(a.name.cmp(&b.name)));
    out
}

impl App {
    /// Exaltations from your newest inventory export (with the file's time).
    pub(crate) fn my_exalts(&self) -> (Vec<Exalt>, i64) {
        self.memo("exalts", 5000, |a| {
            let Some(eq) = game::find_eq_dir(&a.settings.eq_dir) else { return (Vec::new(), 0) };
            let prefix = a.gear_prefix().unwrap_or_default().to_lowercase();
            let mut files: Vec<(i64, PathBuf)> = game::find_inventory_files(&eq)
                .into_iter()
                .filter(|f| prefix.is_empty() || f.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with(&prefix)).unwrap_or(false))
                .filter_map(|f| Some((factions::secs(std::fs::metadata(&f).ok()?.modified().ok()?) as i64, f)))
                .collect();
            files.sort();
            let Some((t, f)) = files.pop() else { return (Vec::new(), 0) };
            (parse(&std::fs::read_to_string(f).unwrap_or_default()), t)
        })
    }

    /// Levelled items from the newest inventory export: (base name, level, where).
    pub(crate) fn my_levelled(&self) -> Vec<(String, u8, String)> {
        self.memo("levelled", 5000, |a| {
            let Some(eq) = game::find_eq_dir(&a.settings.eq_dir) else { return Vec::new() };
            let prefix = a.gear_prefix().unwrap_or_default().to_lowercase();
            let mut files: Vec<(i64, PathBuf)> = game::find_inventory_files(&eq)
                .into_iter()
                .filter(|f| prefix.is_empty() || f.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with(&prefix)).unwrap_or(false))
                .filter_map(|f| Some((factions::secs(std::fs::metadata(&f).ok()?.modified().ok()?) as i64, f)))
                .collect();
            files.sort();
            let Some((_, f)) = files.pop() else { return Vec::new() };
            levelled_items(&std::fs::read_to_string(f).unwrap_or_default())
        })
    }

    pub(crate) fn ui_exalts(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let (list, t) = self.my_exalts();
        ui.add_space(6.0);
        if t == 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label("No inventory export yet. Open your bank, then type /outputfile inventory in game.");
                if crate::heraldry::Icon::Copy.button(ui, "Copy /outputfile inventory").clicked() {
                    let ctx = ui.ctx().clone();
                    self.copy_command(&ctx, "/outputfile inventory");
                }
            });
            return;
        }
        let slotted = list.iter().filter(|e| e.host.is_some()).count();
        ui.label(RichText::new(format!("{} Exaltations - {} slotted into items, {} loose. From your inventory export {}. Open your bank before exporting so bank items count.", list.len(), slotted, list.len() - slotted, ago(t))).small().color(pal.weak));
        ui.add_space(4.0);
        ui.label(RichText::new("Exaltations have no level requirement of their own. They carry the class and slot limits of the item they came from, and the item they go into takes those on (EQL wiki: Exaltations).").small().color(pal.weak));
        // the source items' class and slot limits, from the wiki
        let mut want: Vec<String> = Vec::new();
        for e in &list {
            let base = e.name.trim_end_matches("(Exaltation)").trim().to_string();
            let k = base.to_lowercase();
            if !self.lookups.stats.contains_key(&k) && self.opt_ui.asked.insert(k) {
                want.push(base);
            }
        }
        // the effects of your levelled items (to show what they'll give up, and at which level)
        let levelled = self.my_levelled();
        // their classes too, for "only my classes"
        for (base, _, _) in &levelled {
            let k = base.to_lowercase();
            if !self.lookups.stats.contains_key(&k) && self.opt_ui.asked.insert(k) {
                want.push(base.clone());
            }
        }
        want.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        for chunk in want.chunks(40).rev() {
            self.lookups.queue.push_front(lookups::Job::Stats(chunk.to_vec()));
        }
        let mut want_fx: Vec<String> = Vec::new();
        for (base, _, _) in &levelled {
            let k = base.to_lowercase();
            if self.lookups.item(base).is_none() && self.opt_ui.asked.insert(format!("fx:{k}")) {
                want_fx.push(base.clone());
            }
        }
        want_fx.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        for chunk in want_fx.chunks(40) {
            self.lookups.queue.push_back(lookups::Job::ItemsFx(chunk.to_vec()));
        }

        // ---- search by effect or by what it does
        let qid = egui::Id::new("exalt_search");
        let mut q: String = ui.ctx().data(|d| d.get_temp(qid)).unwrap_or_default();
        // every effect you own (slotted, loose, or still locked in an item), with its tags
        let own_fx = |e: &Exalt, me: &App| -> Vec<(String, String)> {
            match me.lookups.item(&e.name) {
                Some(f) if !f.fx.is_empty() => {
                    let mine: Vec<&lookups::Fx> = f.fx.iter().filter(|x| e.kind.map(|k| x.kind == k).unwrap_or(true)).collect();
                    let mine = if mine.is_empty() { f.fx.iter().collect() } else { mine };
                    mine.iter().map(|x| (x.kind.clone(), tidy_fx(&x.spell))).collect()
                }
                _ => Vec::new(),
            }
        };
        let mut tag_count: std::collections::BTreeMap<&'static str, usize> = std::collections::BTreeMap::new();
        for e in &list {
            for (k, sp) in own_fx(e, self) {
                for t in tags(&k, &sp) {
                    *tag_count.entry(t).or_insert(0) += 1;
                }
            }
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("🔍").strong());
            ui.add(egui::TextEdit::singleline(&mut q).hint_text("search an effect or what it does: spell haste, life tap, burning affliction, damage proc...").desired_width(460.0));
            if !q.is_empty() && ui.small_button("✖").clicked() {
                q.clear();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("What they do:").small().color(pal.weak));
            let mut tc: Vec<(&&str, &usize)> = tag_count.iter().collect();
            tc.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            for (t, n) in tc {
                let on = q.eq_ignore_ascii_case(t);
                if ui.selectable_label(on, RichText::new(format!("{t} ({n})")).small()).clicked() {
                    q = if on { String::new() } else { t.to_string() };
                }
            }
        });
        // only what your current three classes can use
        let mine: Vec<String> = self.cur_classes();
        ui.horizontal(|ui| {
            let label = if mine.is_empty() { "Only what my classes can use (log in so the app knows your classes)".to_string() } else { format!("Only what my classes can use ({})", mine.join(" / ")) };
            if ui
                .add_enabled(!mine.is_empty(), egui::Checkbox::new(&mut self.settings.exalt_my_classes, label))
                .on_hover_text("Hides Exaltations (and locked effects) whose item none of your three classes can use. Items for ALL classes always show.")
                .changed()
            {
                self.save_settings();
            }
        });
        let only_mine = self.settings.exalt_my_classes && !mine.is_empty();
        // which slot the item goes in (from its EQL wiki page)
        let slot_pick = self.settings.exalt_slot.clone();
        let fits_slot = |me: &App, base: &str, want: &str| -> bool {
            if want.is_empty() {
                return true;
            }
            match me.lookups.stats.get(&base.to_lowercase()).filter(|s| s.found) {
                Some(st) => st.slots.iter().any(|i| slot_name(*i) == want),
                None => true,
            }
        };
        // an item's classes from its EQL wiki page; not looked up yet or for ALL = keep
        let usable = |me: &App, base: &str| -> bool {
            if !only_mine {
                return true;
            }
            match me.lookups.stats.get(&base.to_lowercase()).filter(|s| s.found) {
                Some(st) if !st.classes.is_empty() => st.classes.iter().any(|c| mine.iter().any(|m| m.eq_ignore_ascii_case(c))),
                _ => true,
            }
        };
        ui.ctx().data_mut(|d| d.insert_temp(qid, q.clone()));
        let list: Vec<Exalt> = list
            .into_iter()
            .filter(|e| {
                let fx = own_fx(e, self);
                let mut hay: Vec<String> = vec![e.name.clone(), e.host.clone().unwrap_or_default(), e.place.clone()];
                for (k, sp) in &fx {
                    hay.push(format!("{k} {sp}"));
                    hay.extend(tags(k, sp).into_iter().map(String::from));
                }
                matches(&q, &hay.iter().map(|x| x.as_str()).collect::<Vec<_>>()) && usable(self, e.name.trim_end_matches("(Exaltation)").trim())
            })
            .collect();
        // the slot picker, with how many of what's left fit each slot
        let count_for = |want: &str| list.iter().filter(|e| fits_slot(self, e.name.trim_end_matches("(Exaltation)").trim(), want)).count();
        let mut new_slot: Option<String> = None;
        ui.horizontal(|ui| {
            ui.label("Slot:");
            let shown = if slot_pick.is_empty() { format!("Any slot ({})", list.len()) } else { format!("{slot_pick} ({})", count_for(&slot_pick)) };
            egui::ComboBox::from_id_salt("exalt_slot").selected_text(shown).width(170.0).height(620.0).show_ui(ui, |ui| {
                if ui.selectable_label(slot_pick.is_empty(), format!("Any slot ({})", list.len())).clicked() {
                    new_slot = Some(String::new());
                }
                for sl in SLOT_ORDER {
                    let n = count_for(sl);
                    if ui.selectable_label(slot_pick == *sl, RichText::new(format!("{sl} ({n})")).color(if n == 0 { pal.weak } else { ui.visuals().text_color() })).clicked() {
                        new_slot = Some(sl.to_string());
                    }
                }
            })
            .response
            .on_hover_text("Only Exaltations whose item can go in this slot (from the item's EQL wiki page). Items not looked up yet still show.");
            if !slot_pick.is_empty() && ui.small_button("✖ Clear").clicked() {
                new_slot = Some(String::new());
            }
        });
        if let Some(sl) = new_slot {
            self.settings.exalt_slot = sl;
            self.save_settings();
        }
        let list: Vec<Exalt> = list.into_iter().filter(|e| fits_slot(self, e.name.trim_end_matches("(Exaltation)").trim(), &slot_pick)).collect();
        // effects still locked in your items: the item isn't at the level that frees them yet
        let mut locked: Vec<(String, u8, String, String, String, u8)> = Vec::new();
        for (base, lv, place) in &levelled {
            if !usable(self, base) || !fits_slot(self, base, &slot_pick) {
                continue;
            }
            if let Some(f) = self.lookups.item(base) {
                for x in &f.fx {
                    let need = needed_level(&x.kind);
                    if *lv < need {
                        let sp = tidy_fx(&x.spell);
                        let mut hay: Vec<String> = vec![base.clone(), place.clone(), format!("{} {sp}", x.kind)];
                        hay.extend(tags(&x.kind, &sp).into_iter().map(String::from));
                        if matches(&q, &hay.iter().map(|h| h.as_str()).collect::<Vec<_>>()) {
                            locked.push((base.clone(), *lv, place.clone(), x.kind.clone(), sp, need));
                        }
                    }
                }
            }
        }
        locked.sort_by_key(|l| (l.5 - l.1, l.0.clone()));
        if !q.trim().is_empty() {
            ui.label(RichText::new(format!("{} Exaltation{} match, and {} effect{} still locked in your items.", list.len(), if list.len() == 1 { "" } else { "s" }, locked.len(), if locked.len() == 1 { "" } else { "s" })).small().strong());
        }
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            // narrow window: classes and slots go into the name's hover
            let slim = ui.available_width() < 1150.0;
            egui::Grid::new("exalts").striped(true).num_columns(if slim { 4 } else { 6 }).spacing([14.0, 4.0]).show(ui, |ui| {
                let hdr: &[&str] = if slim { &["Exaltation", "In item", "Where", "Effects (EQL wiki)"] } else { &["Exaltation", "In item", "Where", "Classes", "Slots", "Effects (EQL wiki)"] };
                for h in hdr {
                    ui.label(RichText::new(*h).strong().small());
                }
                ui.end_row();
                for e in &list {
                    let base = e.name.trim_end_matches("(Exaltation)").trim().to_string();
                    // what it brings with it: the source item's classes and slots
                    let cs: Option<(String, String)> = self.lookups.stats.get(&base.to_lowercase()).filter(|s| s.found).map(|st| {
                        let mut slots: Vec<&str> = st.slots.iter().filter_map(|i| crate::gear::SLOTS.get(*i).copied()).collect();
                        slots.dedup();
                        let mut txt = if slots.is_empty() { "-".to_string() } else { slots.join(", ") };
                        if st.two_hand {
                            txt.push_str(" (two-handed: Primary only)");
                        }
                        (if st.classes.is_empty() { "ALL".to_string() } else { st.classes.join(" ") }, txt)
                    });
                    ui.horizontal(|ui| {
                        self.item_icon(ui, &base, 18.0);
                        let r = crate::sources::link_to(ui, RichText::new(&base).color(pal.item), format!("https://eqlwiki.com/index.php?search={}", urlencoding::encode(&base)));
                        if slim {
                            if let Some((c, sl)) = &cs {
                                r.on_hover_text(format!("Classes: {c}\nSlots: {sl}"));
                            }
                        }
                    });
                    ui.label(e.host.clone().unwrap_or_else(|| "-".into()));
                    ui.label(RichText::new(&e.place).color(if e.order == 0 { pal.good } else { ui.visuals().text_color() }));
                    if !slim {
                        match &cs {
                            Some((c, sl)) => {
                                ui.label(RichText::new(c).small());
                                ui.label(RichText::new(sl).small());
                            }
                            None => {
                                ui.label(RichText::new("...").small().color(pal.weak));
                                ui.label(RichText::new("...").small().color(pal.weak));
                            }
                        }
                    }
                    // an Exaltation is one of the source item's effects: the one its sub-slot says
                    let fx = match self.lookups.item(&e.name) {
                        Some(f) if !f.fx.is_empty() => {
                            let mine: Vec<&lookups::Fx> = f.fx.iter().filter(|x| e.kind.map(|k| x.kind == k).unwrap_or(true)).collect();
                            let mine = if mine.is_empty() { f.fx.iter().collect() } else { mine };
                            let txt = tidy_fx(&mine.iter().map(|x| format!("{} {}", x.kind, x.spell)).collect::<Vec<_>>().join(", "));
                            if e.kind.is_none() && mine.len() > 1 { format!("one of: {txt}") } else { txt }
                        }
                        Some(_) => "none listed on the wiki".into(),
                        None => "not looked up yet".into(),
                    };
                    let tg: Vec<&str> = own_fx(e, self).iter().flat_map(|(k, sp)| tags(k, sp)).fold(Vec::new(), |mut v, t| {
                        if !v.contains(&t) {
                            v.push(t);
                        }
                        v
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(fx).small().color(pal.weak));
                        if !tg.is_empty() {
                            ui.label(RichText::new(tg.join(" · ")).small().color(pal.teal));
                        }
                    });
                    ui.end_row();
                }
            });
            // ---- effects your items will give up once they're levelled enough
            ui.add_space(12.0);
            let head = format!("🔒 Not unlocked yet ({})", locked.len());
            egui::CollapsingHeader::new(RichText::new(head).strong().color(pal.amber)).id_salt("exalt_locked").default_open(locked.len() <= 15).open(if q.trim().is_empty() { None } else { Some(true) }).show(ui, |ui| {
                ui.label(
                    RichText::new("Effects in your levelled items that can't come out as Exaltations yet. An effect frees up at item level focus +1, click +2, worn +3, proc +4 (EQL wiki: Exaltations). Effects are read from each item's EQL wiki page.")
                        .small()
                        .color(pal.weak),
                );
                if levelled.iter().any(|(b, _, _)| self.lookups.item(b).is_none()) {
                    ui.label(RichText::new("Still looking some items up on the wiki...").small().color(pal.weak));
                }
                if locked.is_empty() {
                    ui.label(RichText::new(if q.trim().is_empty() { "Nothing locked - every effect in your levelled items can come out." } else { "Nothing locked matches." }).small().color(pal.good));
                    return;
                }
                egui::Grid::new("exalt_locked_g").striped(true).num_columns(5).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Item", "Where", "Effect", "Frees at", "What it does"] {
                        ui.label(RichText::new(h).strong().small());
                    }
                    ui.end_row();
                    for (base, lv, place, kind, sp, need) in &locked {
                        ui.horizontal(|ui| {
                            self.item_icon(ui, base, 18.0);
                            crate::sources::link_to(ui, RichText::new(format!("{base} +{lv}")).color(pal.item), format!("https://eqlwiki.com/index.php?search={}", urlencoding::encode(base)));
                        });
                        ui.label(RichText::new(place).small());
                        ui.label(RichText::new(format!("{kind} {sp}")).small());
                        let to_go = need - lv;
                        ui.label(RichText::new(format!("+{need} ({to_go} more level{})", if to_go == 1 { "" } else { "s" })).small().color(if to_go == 1 { pal.good } else { pal.amber }));
                        ui.label(RichText::new(tags(kind, sp).join(" · ")).small().color(pal.teal));
                        ui.end_row();
                    }
                });
            });
        });
    }
}

/// "focus Pet_Guide#Lesser_Elemental_Foci" -> "focus Lesser Elemental Foci" (wiki link targets)
fn tidy_fx(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let w = w.rsplit('#').next().unwrap_or(w);
            if w.contains('_') { w.replace('_', " ") } else { w.to_string() }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slot_names() {
        assert_eq!(slot_name(0), "Charm");
        assert_eq!(slot_name(6), "Shoulders");
        assert_eq!(slot_name(18), "Legs");
        assert_eq!(slot_name(16), "Fingers");
        for s in SLOT_ORDER {
            assert!((0..23).any(|i| slot_name(i) == s), "{s} has no slot number");
        }
    }

    #[test]
    fn where_they_are() {
        let t = "Location\tName\tID\tCount\tSlots\nChest\tPlate +1\t1\t1\t11\nChest-Slot7\tFishbone Earring (Exaltation)\t10313\t1\t11\nBank3\tStorage Trunk\t2\t1\t50\nBank3-Slot1\tTorch\t3\t1\t11\nBank3-Slot2\tRuned Cowl (Exaltation)\t10141\t1\t11\nEquipment\tBeetle Stinger +5\t7229\nAugmentation\tMinotaur Horn (Exaltation)\t13077\n";
        let v = parse(t);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].host.as_deref(), Some("Plate +1"));
        assert_eq!(v[0].place, "Worn: Chest");
        assert_eq!(v[0].kind, Some("focus"));
        assert!(v.iter().any(|e| e.name.starts_with("Runed") && e.host.is_none() && e.place == "Bank 3 (loose)"));
        assert!(v.iter().any(|e| e.name.starts_with("Minotaur") && e.place == "Augmentation storage"));
        assert_eq!(tidy_fx("click Reclaim Energy, focus Pet_Guide#Lesser_Elemental_Foci"), "click Reclaim Energy, focus Lesser Elemental Foci");
    }

    #[test]
    fn levels_and_tags() {
        assert_eq!(split_level("Golden Efreeti Turban +5"), ("Golden Efreeti Turban".into(), 5));
        assert_eq!(split_level("Torch"), ("Torch".into(), 0));
        assert_eq!((needed_level("focus"), needed_level("click"), needed_level("worn"), needed_level("proc")), (1, 2, 3, 4));
        let t = "Location\tName\tID\tCount\tSlots\nHead\tGolden Efreeti Turban +5\t4341\t1\t11\nHead-Slot7\tMane Attraction (Exaltation)\t12254\t1\t11\nGeneral3-Slot2\tLeather Whip +1\t5\t1\t11\nGeneral4\tBone Chips\t6\t3\t11\n";
        let v = levelled_items(t);
        assert_eq!(v.len(), 2);
        assert!(v.iter().any(|x| x.0 == "Leather Whip" && x.1 == 1 && x.2.contains("bag")));
        assert!(tags("focus", "Spell Haste II").contains(&"spell haste"));
        assert!(tags("focus", "Improved Vampirism III").contains(&"life tap"));
        assert!(tags("focus", "Burning Affliction II").contains(&"damage over time"));
        assert!(tags("proc", "Soul Leech").contains(&"life tap"));
        assert!(tags("proc", "Earthquake").contains(&"damage proc"));
        assert!(tags("proc", "Lifebite").contains(&"life tap"));
        assert!(tags("proc", "Disease Cloud").contains(&"damage over time"));
        // not in the game data, but the EQL wiki describes them
        assert!(tags("proc", "Sebilite Pox").contains(&"damage over time"), "{:?}", tags("proc", "Sebilite Pox"));
        assert!(tags("proc", "Soul Bond").contains(&"life tap"), "{:?}", tags("proc", "Soul Bond"));
        assert!(tags("worn", "Laceration").contains(&"healing debuff"));
        assert!(tags("worn", "Heritage of Mistmoore").contains(&"hp regen"));
        assert!(tags("click", "Rune IV").contains(&"rune"));
        assert!(matches("spell haste", &["focus Spell Haste II", "spell haste"]));
        assert!(!matches("life tap", &["focus Spell Haste II"]));
    }
}
