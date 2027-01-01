//! Gear optimizer: for the classes you're on, the best item you own for each slot, from everything in
//! your /outputfile inventory (worn, bags, bank and your Equipment collection).
//!
//! Item stats come from each item's EQL wiki page (its statsblock), looked up in the background 40 pages
//! at a time and saved. Tiers (+1..+10) are applied the way the wiki's Item Upgrade System page says:
//! +10% per tier, rounded down, at least +1 per tier; weapon damage +5% per tier; delay never changes.
//! Augments / Exaltations aren't counted. The score is your own stat weights - change them to fit.

use super::*;
use regex::Regex;
use std::sync::OnceLock;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ItemStats {
    /// export slot numbers it fits (see gear::SLOTS)
    pub slots: Vec<usize>,
    pub stats: BTreeMap<String, i32>,
    /// class abbreviations; empty = ALL
    pub classes: Vec<String>,
    pub dmg: i32,
    pub delay: i32,
    pub two_hand: bool,
    pub lore: bool,
    /// the page exists and has a statsblock
    pub found: bool,
    pub t: i64,
}

/// Stats that count, in display order.
pub const STATS: &[&str] = &[
    "AC", "HP", "MANA", "END", "STR", "STA", "AGI", "DEX", "WIS", "INT", "CHA", "ATK", "Haste", "HP Regen", "Mana Regen", "SV FIRE", "SV COLD", "SV MAGIC", "SV POISON", "SV DISEASE",
];

fn slot_numbers(word: &str) -> &'static [usize] {
    match word {
        "CHARM" => &[0],
        "EAR" => &[1, 4],
        "HEAD" => &[2],
        "FACE" => &[3],
        "NECK" => &[5],
        "SHOULDERS" | "SHOULDER" => &[6],
        "ARMS" => &[7],
        "BACK" => &[8],
        "WRIST" => &[9, 10],
        "RANGE" => &[11],
        "HANDS" => &[12],
        "PRIMARY" => &[13],
        "SECONDARY" => &[14],
        "FINGERS" | "FINGER" => &[15, 16],
        "CHEST" => &[17],
        "LEGS" => &[18],
        "FEET" => &[19],
        "WAIST" => &[20],
        "POWERSOURCE" => &[21],
        "AMMO" => &[22],
        _ => &[],
    }
}

fn stat_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)\b(AC|HP Regen|Mana Regen|HP|MANA|Mana|END(?:URANCE)?|STR|STA|AGI|DEX|WIS|INT|CHA|ATK|Attack|Haste|SV FIRE|SV COLD|SV MAGIC|SV POISON|SV DISEASE)\s*:\s*\+?(-?\d+)").unwrap())
}

fn canon(k: &str) -> String {
    let u = k.to_uppercase();
    match u.as_str() {
        "ATTACK" => "ATK".into(),
        "ENDURANCE" => "END".into(),
        "HASTE" => "Haste".into(),
        "HP REGEN" => "HP Regen".into(),
        "MANA REGEN" => "Mana Regen".into(),
        _ => u,
    }
}

/// An item page's statsblock -> stats. None when the page has no statsblock (not gear, or no page).
pub fn parse_stats(w: &str) -> Option<ItemStats> {
    let sb = hints::field(w, "statsblock")?;
    let mut s = ItemStats { found: true, ..Default::default() };
    for line in sb.split("<br>").flat_map(|l| l.lines()) {
        let line = hints::plain(line);
        let l = line.trim();
        if let Some(sl) = l.strip_prefix("Slot:") {
            for w in sl.split_whitespace() {
                for n in slot_numbers(&w.to_uppercase()) {
                    if !s.slots.contains(n) {
                        s.slots.push(*n);
                    }
                }
            }
            continue;
        }
        if let Some(c) = l.strip_prefix("Class:") {
            let c: Vec<String> = c.split_whitespace().map(|x| x.to_uppercase()).collect();
            if !c.iter().any(|x| x == "ALL") {
                s.classes = c;
            }
            continue;
        }
        if l.starts_with("Race:") || l.starts_with("Effect:") || l.starts_with("Focus") {
            continue;
        }
        let low = l.to_lowercase();
        if low.contains("lore") && (low.contains("lore item") || low.contains("lore equipped")) {
            s.lore = true;
        }
        if let Some(sk) = l.strip_prefix("Skill:") {
            s.two_hand = sk.trim_start().starts_with("2H");
            if let Some(d) = sk.split("Atk Delay:").nth(1) {
                s.delay = d.trim().split_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(0);
            }
            continue;
        }
        if let Some(d) = l.strip_prefix("DMG:") {
            s.dmg = d.trim().split_whitespace().next().and_then(|x| x.trim_start_matches('+').parse().ok()).unwrap_or(0);
            continue;
        }
        if l.starts_with("WT:") || l.starts_with("Size:") || l.starts_with("Charges") {
            continue;
        }
        for c in stat_re().captures_iter(l) {
            let k = canon(&c[1]);
            let v: i32 = c[2].parse().unwrap_or(0);
            *s.stats.entry(k).or_insert(0) += v;
        }
    }
    if s.slots.is_empty() {
        s.found = false;
    }
    Some(s)
}

/// A stat at a tier: +10% a tier rounded down, at least +1 a tier (wiki: Item Upgrade System).
pub fn at_tier(base: i32, tier: u32) -> i32 {
    if base <= 0 || tier == 0 {
        return base;
    }
    let pct = (base as f64 * (1.0 + tier as f64 / 10.0)).floor() as i32;
    pct.max(base + tier as i32)
}

/// Weapon damage: +5% a tier.
pub fn dmg_at_tier(base: i32, tier: u32) -> i32 {
    if base <= 0 {
        return base;
    }
    (base as f64 * (1.0 + tier as f64 * 0.05)).floor() as i32
}

pub fn presets() -> Vec<(&'static str, &'static str, Vec<(&'static str, f32)>)> {
    let res = |w: f32| vec![("SV FIRE", w), ("SV COLD", w), ("SV MAGIC", w), ("SV POISON", w), ("SV DISEASE", w)];
    let mut tank = vec![("AC", 3.0), ("HP", 1.0), ("STA", 1.0), ("STR", 0.5), ("AGI", 0.6), ("DEX", 0.4), ("ATK", 0.5), ("Haste", 3.0), ("HP Regen", 2.0), ("END", 0.3), ("ratio", 20.0)];
    tank.extend(res(0.3));
    let mut melee = vec![("AC", 1.0), ("HP", 0.6), ("STA", 0.5), ("STR", 1.0), ("DEX", 1.0), ("AGI", 0.5), ("ATK", 1.5), ("Haste", 6.0), ("END", 0.3), ("ratio", 60.0)];
    melee.extend(res(0.1));
    let mut caster = vec![("AC", 0.4), ("HP", 0.6), ("MANA", 1.0), ("STA", 0.4), ("INT", 1.0), ("WIS", 1.0), ("Mana Regen", 4.0), ("ratio", 0.0)];
    caster.extend(res(0.2));
    let mut hybrid = vec![("AC", 1.5), ("HP", 0.8), ("MANA", 0.5), ("STA", 0.8), ("STR", 0.6), ("DEX", 0.6), ("AGI", 0.4), ("INT", 0.5), ("WIS", 0.5), ("ATK", 0.8), ("Haste", 4.0), ("HP Regen", 1.0), ("Mana Regen", 2.0), ("END", 0.3), ("ratio", 30.0)];
    hybrid.extend(res(0.2));
    vec![
        ("🛡 Tank", "AC, HP, stamina, resists and haste first", tank),
        ("⚔ Melee damage", "Attack, strength, dexterity, haste and weapon ratio", melee),
        ("🔮 Caster / healer", "Mana, INT, WIS and mana regen", caster),
        ("⚖ Hybrid", "A bit of everything (default)", hybrid),
    ]
}

pub fn default_weights() -> BTreeMap<String, f32> {
    presets().into_iter().nth(3).map(|p| p.2.into_iter().map(|(k, v)| (k.to_string(), v)).collect()).unwrap_or_default()
}

/// One item you own.
#[derive(Clone, Debug)]
pub struct Owned {
    pub name: String,
    pub base: String,
    pub tier: u32,
    pub place: String,
    /// worn in this slot now
    pub worn: Option<usize>,
    /// Exaltations slotted into it (they come out and go into another item in EQL)
    pub extras: Vec<String>,
}

/// Everything you own that might be gear, from the inventory export.
pub fn owned(text: &str) -> Vec<Owned> {
    let mut out = Vec::new();
    for w in gear::parse_worn(text) {
        let (base, tier) = gear::tier(&w.name);
        out.push(Owned { name: w.name.clone(), base, tier, place: format!("worn ({})", gear::SLOTS[w.slot]), worn: Some(w.slot), extras: w.extras.iter().map(|e| e.0.clone()).collect() });
    }
    for l in text.lines().skip(1) {
        let p: Vec<&str> = l.trim_end_matches('\r').split('\t').collect();
        if p.len() < 2 {
            continue;
        }
        let (loc, name) = (p[0].trim(), p[1].trim());
        if name.is_empty() || name.eq_ignore_ascii_case("empty") || name.contains("(Exaltation)") {
            continue;
        }
        let top = loc.split("-Slot").next().unwrap_or(loc);
        let place = if top == "Equipment" {
            "Equipment collection".to_string()
        } else if top.starts_with("General") {
            format!("bags ({top})")
        } else if top.starts_with("Bank") || top.starts_with("SharedBank") {
            format!("bank ({top})")
        } else {
            continue;
        };
        let (base, tier) = gear::tier(name);
        out.push(Owned { name: name.to_string(), base, tier, place, worn: None, extras: vec![] });
    }
    out
}

pub fn usable(st: &ItemStats, classes: &[String]) -> bool {
    st.classes.is_empty() || classes.iter().any(|c| st.classes.iter().any(|x| x.eq_ignore_ascii_case(c)))
}

pub fn score(st: &ItemStats, tier: u32, w: &BTreeMap<String, f32>) -> f32 {
    let mut s = 0.0;
    for (k, v) in &st.stats {
        let v = if k == "Haste" { *v } else { at_tier(*v, tier) };
        s += v as f32 * w.get(k).copied().unwrap_or(0.0);
    }
    if st.dmg > 0 && st.delay > 0 {
        s += dmg_at_tier(st.dmg, tier) as f32 / st.delay as f32 * w.get("ratio").copied().unwrap_or(0.0);
    }
    s
}

fn fits(st: &ItemStats, slot: usize) -> bool {
    // EQL's two "Any Slot"s take any piece of gear
    st.slots.contains(&slot) || ((slot == 0 || slot == 21) && !st.slots.is_empty())
}

/// Greedy fill, slot by slot, never using an item twice (or a lore item in two slots).
/// `forced` puts one item in one slot first.
fn assign(items: &[(Owned, ItemStats)], scored: &[(usize, f32)], forced: Option<(usize, usize)>) -> Vec<(usize, Option<usize>)> {
    let mut used: HashSet<usize> = HashSet::new();
    let mut lore_used: HashSet<String> = HashSet::new();
    let mut taken: BTreeMap<usize, Option<usize>> = BTreeMap::new();
    let take = |i: usize, used: &mut HashSet<usize>, lore_used: &mut HashSet<String>| {
        used.insert(i);
        if items[i].1.lore {
            lore_used.insert(items[i].0.base.to_lowercase());
        }
    };
    if let Some((slot, i)) = forced {
        taken.insert(slot, Some(i));
        take(i, &mut used, &mut lore_used);
        if slot == 13 && items[i].1.two_hand {
            taken.insert(14, None);
        }
    }
    let pick = |slot: usize, used: &HashSet<usize>, lore_used: &HashSet<String>, filter: &dyn Fn(&ItemStats) -> bool| -> Option<(usize, f32)> {
        scored
            .iter()
            .filter(|(i, _)| !used.contains(i))
            .filter(|(i, _)| fits(&items[*i].1, slot) && filter(&items[*i].1))
            .filter(|(i, _)| !(items[*i].1.lore && lore_used.contains(&items[*i].0.base.to_lowercase())))
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .copied()
    };
    // weapons first: the best two-hander, or the best one-hander + best secondary
    if !taken.contains_key(&13) && !taken.contains_key(&14) {
        let two = pick(13, &used, &lore_used, &|s| s.two_hand);
        let one = pick(13, &used, &lore_used, &|s| !s.two_hand);
        let one_sec = one.and_then(|(i, _)| {
            let (mut u, mut l) = (used.clone(), lore_used.clone());
            take(i, &mut u, &mut l);
            pick(14, &u, &l, &|s| !s.two_hand)
        });
        let one_total = one.map(|x| x.1).unwrap_or(0.0) + one_sec.map(|x| x.1).unwrap_or(0.0);
        let (pri, sec) = match two {
            Some(t) if t.1 > one_total => (Some(t), None),
            _ => (one, one_sec),
        };
        for (slot, p) in [(13usize, pri), (14usize, sec)] {
            if let Some((i, _)) = p {
                take(i, &mut used, &mut lore_used);
            }
            taken.insert(slot, p.map(|x| x.0));
        }
    } else if !taken.contains_key(&14) {
        let p = pick(14, &used, &lore_used, &|s| !s.two_hand);
        if let Some((i, _)) = p {
            take(i, &mut used, &mut lore_used);
        }
        taken.insert(14, p.map(|x| x.0));
    }
    // the "Any Slot"s last, so they get what's left over
    let order: Vec<usize> = (1..gear::SLOTS.len()).filter(|s| *s != 21).chain([0, 21]).collect();
    for slot in order {
        if taken.contains_key(&slot) {
            continue;
        }
        let p = pick(slot, &used, &lore_used, &|_| true);
        if let Some((i, _)) = p {
            take(i, &mut used, &mut lore_used);
        }
        taken.insert(slot, p.map(|x| x.0));
    }
    taken.into_iter().collect()
}

/// The pick for each slot: (slot, item index in `items`). Worn haste doesn't stack - only your
/// fastest haste item counts - so haste is left out of the item scores and the one haste item
/// worth its slot is added afterwards.
pub fn best_set(items: &[(Owned, ItemStats)], classes: &[String], w: &BTreeMap<String, f32>) -> Vec<(usize, Option<usize>)> {
    let mut w0 = w.clone();
    w0.insert("Haste".into(), 0.0);
    let ok: Vec<usize> = items.iter().enumerate().filter(|(_, (_, st))| st.found && usable(st, classes)).map(|(i, _)| i).collect();
    let scored: Vec<(usize, f32)> = ok.iter().map(|i| (*i, score(&items[*i].1, items[*i].0.tier, &w0))).collect();
    let total = |set: &[(usize, Option<usize>)]| -> f32 { set.iter().filter_map(|(_, i)| *i).map(|i| score(&items[i].1, items[i].0.tier, &w0)).sum() };
    let mut best = assign(items, &scored, None);
    let hw = w.get("Haste").copied().unwrap_or(0.0);
    if hw > 0.0 {
        let mut best_t = total(&best) + set_haste(items, &best) as f32 * hw;
        for &h in ok.iter().filter(|i| items[**i].1.stats.get("Haste").copied().unwrap_or(0) > 0) {
            let slots: Vec<usize> = (0..gear::SLOTS.len()).filter(|s| fits(&items[h].1, *s)).collect();
            for slot in slots {
                let set = assign(items, &scored, Some((slot, h)));
                let t = total(&set) + set_haste(items, &set) as f32 * hw;
                if t > best_t + 0.01 {
                    best_t = t;
                    best = set;
                }
            }
        }
    }
    best
}

/// The haste a set gives: its fastest item.
pub fn set_haste(items: &[(Owned, ItemStats)], set: &[(usize, Option<usize>)]) -> i32 {
    set.iter().filter_map(|(_, i)| *i).map(|i| items[i].1.stats.get("Haste").copied().unwrap_or(0)).max().unwrap_or(0)
}

/// A set's score: items without haste, plus the set's haste once.
pub fn set_score(items: &[(Owned, ItemStats)], set: &[(usize, Option<usize>)], w: &BTreeMap<String, f32>) -> f32 {
    let mut w0 = w.clone();
    w0.insert("Haste".into(), 0.0);
    set.iter().filter_map(|(_, i)| *i).map(|i| score(&items[i].1, items[i].0.tier, &w0)).sum::<f32>() + set_haste(items, set) as f32 * w.get("Haste").copied().unwrap_or(0.0)
}

#[derive(Default)]
pub struct OptUi {
    pub show_weights: bool,
    /// names asked for (so they aren't queued again)
    pub asked: HashSet<String>,
    pub file_t: i64,
    pub owned: Vec<Owned>,
    /// the loadout being looked at ("SHD/BRD/BER"); None = the one you're on
    pub for_key: Option<String>,
}

impl App {
    fn opt_inventory(&mut self) {
        let (Some(eq), Some(prefix)) = (game::find_eq_dir(&self.settings.eq_dir), self.gear_prefix()) else { return };
        let inv = eq.join(format!("{prefix}-Inventory.txt"));
        let t = std::fs::metadata(&inv).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
        if t == self.opt_ui.file_t {
            return;
        }
        self.opt_ui.file_t = t;
        self.opt_ui.owned = std::fs::read_to_string(&inv).map(|s| owned(&s)).unwrap_or_default();
        // ask the wiki about anything new, 40 pages a request
        let mut want: Vec<String> = Vec::new();
        for o in &self.opt_ui.owned {
            let k = o.base.to_lowercase();
            if !self.lookups.stats.contains_key(&k) && self.opt_ui.asked.insert(k) {
                want.push(o.base.clone());
            }
        }
        want.sort();
        want.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        // ahead of everything else queued: you're looking at this screen
        for chunk in want.chunks(40).rev() {
            self.lookups.queue.push_front(lookups::Job::Stats(chunk.to_vec()));
        }
        if !want.is_empty() {
            self.lookups.next = None;
        }
    }

    /// Loadouts you've used: from gear snapshots, experience records and /who.
    fn opt_loadouts(&self) -> Vec<String> {
        let mut v: Vec<String> = self.gear.snaps.keys().filter(|k| *k != "unknown").cloned().collect();
        for k in self.chr.xp_by.keys().cloned().chain(self.chr.whos.iter().map(|w| w.2.join("/"))) {
            if !k.is_empty() && !v.contains(&k) {
                v.push(k);
            }
        }
        v.sort();
        v
    }

    /// Your items with "worn" set for the chosen loadout: what its last snapshot wore.
    fn opt_owned_for(&self, key: &str) -> Vec<Owned> {
        let cur = self.cur_classes().join("/");
        if key == cur {
            return self.opt_ui.owned.clone();
        }
        let mut v: Vec<Owned> = self.opt_ui.owned.iter().cloned().map(|mut o| {
            o.worn = None;
            o.extras.clear();
            o
        }).collect();
        if let Some(snap) = self.gear.snaps.get(key) {
            for w in &snap.worn {
                let ex: Vec<String> = w.extras.iter().map(|e| e.0.clone()).collect();
                if let Some(o) = v.iter_mut().find(|o| o.worn.is_none() && o.name == w.name) {
                    o.worn = Some(w.slot);
                    o.extras = ex;
                } else {
                    let (base, tier) = gear::tier(&w.name);
                    v.push(Owned { name: w.name.clone(), base, tier, place: format!("worn by {key}"), worn: Some(w.slot), extras: ex });
                }
            }
        }
        v
    }

    pub(crate) fn ui_optimizer(&mut self, ui: &mut egui::Ui, pal: Palette) {
        self.opt_inventory();
        let cur_key = self.cur_classes().join("/");
        let key = self.opt_ui.for_key.clone().filter(|k| *k != cur_key).unwrap_or(cur_key.clone());
        let classes: Vec<String> = if key.is_empty() { vec![] } else { key.split('/').map(|c| c.to_string()).collect() };
        if self.settings.opt_weights.is_empty() {
            self.settings.opt_weights = default_weights();
        }
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new("⚖ Gear optimizer").size(20.0).strong().color(pal.reward));
            if classes.is_empty() {
                ui.label(RichText::new("type /who in game so the app knows your classes").small().color(pal.weak));
            } else {
                ui.label(RichText::new("best gear you own for").small().color(pal.weak));
                let mut pick = key.clone();
                egui::ComboBox::from_id_salt("opt_for").selected_text(if key == cur_key { format!("{key} (on now)") } else { key.clone() }).show_ui(ui, |ui| {
                    for k in self.opt_loadouts() {
                        let label = if k == cur_key { format!("{k} (on now)") } else if self.gear.snaps.contains_key(&k) { k.clone() } else { format!("{k} (gear not recorded)") };
                        ui.selectable_value(&mut pick, k, label);
                    }
                });
                if pick != key {
                    self.opt_ui.for_key = if pick == cur_key { None } else { Some(pick) };
                }
            }
            if ui.small_button(if self.opt_ui.show_weights { "⚙ hide stat weights" } else { "⚙ stat weights" }).clicked() {
                self.opt_ui.show_weights = !self.opt_ui.show_weights;
            }
        });
        self.swap_note(ui, &pal);
        ui.label(
            RichText::new("From everything in your last /outputfile inventory (worn, bags, bank and your Equipment collection) and each item's stats on the EQL wiki, with its tier (+1 to +10) added the wiki's way. Exaltations aren't in the score - they come out of items in EQL, so the table shows which to move when you change an item. Pick another loadout to plan its gear (\"wearing now\" is its last recorded gear). The score is just your stat weights - change them to fit how you play.")
                .small()
                .color(pal.weak),
        );
        if self.opt_ui.owned.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new("No inventory file yet - type /outputfile inventory in game.").color(pal.warn));
            return;
        }
        if self.opt_ui.show_weights {
            group_box(ui, &pal, "Stat weights (points per 1 of the stat)", pal.amber, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (name, tip, w) in presets() {
                        if ui.button(name).on_hover_text(tip).clicked() {
                            self.settings.opt_weights = w.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
                            self.save_settings();
                        }
                    }
                });
                let mut changed = false;
                ui.horizontal_wrapped(|ui| {
                    for k in STATS.iter().chain(["ratio"].iter()) {
                        let v = self.settings.opt_weights.entry(k.to_string()).or_insert(0.0);
                        ui.label(RichText::new(if *k == "ratio" { "Weapon ratio" } else { k }).small());
                        changed |= ui.add(egui::DragValue::new(v).speed(0.05).range(0.0..=100.0).max_decimals(2)).changed();
                        ui.add_space(6.0);
                    }
                });
                ui.label(RichText::new("Weapon ratio = damage / delay x the weight. Haste counts per 1%.").small().color(pal.weak));
                if changed {
                    self.save_settings();
                }
            });
        }
        let total = {
            let mut b: Vec<String> = self.opt_ui.owned.iter().map(|o| o.base.to_lowercase()).collect();
            b.sort();
            b.dedup();
            b
        };
        let known = total.iter().filter(|k| self.lookups.stats.contains_key(*k)).count();
        if known < total.len() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(format!("Looking up item stats on the wiki: {known} of {} items...", total.len())).small().color(pal.amber));
            });
        }
        let owned_view = self.opt_owned_for(&key);
        let items: Vec<(Owned, ItemStats)> = owned_view.iter().filter_map(|o| self.lookups.stats.get(&o.base.to_lowercase()).map(|s| (o.clone(), s.clone()))).collect();
        let w = self.settings.opt_weights.clone();
        let best = best_set(&items, &classes, &w);
        // what you wear now, per slot
        let worn_idx: HashMap<usize, usize> = items.iter().enumerate().filter_map(|(i, (o, _))| o.worn.map(|s| (s, i))).collect();
        let mut rows: Vec<(usize, Option<usize>, Option<usize>)> = Vec::new();
        for (slot, b) in &best {
            rows.push((*slot, worn_idx.get(slot).copied(), *b));
        }
        let now_set: Vec<(usize, Option<usize>)> = rows.iter().map(|r| (r.0, r.1)).collect();
        let now_total = set_score(&items, &now_set, &w);
        let best_total = set_score(&items, &best, &w);
        let (now_h, best_h) = (set_haste(&items, &now_set), set_haste(&items, &best));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Now: {now_total:.0}")).strong());
            ui.label(RichText::new("->").color(pal.weak));
            ui.label(RichText::new(format!("Best you own: {best_total:.0}")).strong().color(pal.good));
            ui.label(RichText::new(format!("haste {now_h}% -> {best_h}% (only your fastest haste item counts)")).small().color(pal.weak));
            let up = rows.iter().filter(|(_, c, b)| b.is_some() && c != b && b.map(|i| items[i].0.name.clone()) != c.map(|i| items[i].0.name.clone())).count();
            ui.label(RichText::new(if up == 0 { "you're already wearing the best you have".to_string() } else { format!("{up} slot{} could be better", if up == 1 { "" } else { "s" }) }).small().color(if up == 0 { pal.good } else { pal.amber }));
        });
        ui.separator();
        egui::ScrollArea::vertical().id_salt("opt").auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("opt_grid").num_columns(5).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
                ui.label(RichText::new("Slot").small().strong());
                ui.label(RichText::new("Wearing now").small().strong());
                ui.label(RichText::new("Best you own").small().strong());
                ui.label(RichText::new("Where it is").small().strong());
                ui.label(RichText::new("💠 Exaltations").small().strong()).on_hover_text("What's slotted into the item you wear now. Exaltations come out in EQL, so move them into the new item.");
                ui.end_row();
                let mut w0 = w.clone();
                w0.insert("Haste".into(), 0.0);
                for (slot, cur, b) in rows {
                    let sc = |i: usize| score(&items[i].1, items[i].0.tier, &w0);
                    ui.label(RichText::new(gear::SLOTS[slot]).color(pal.weak));
                    match cur {
                        Some(i) => {
                            let r = ui.label(format!("{}  ({:.0})", items[i].0.name, sc(i)));
                            r.on_hover_text(stat_text(&items[i].1, items[i].0.tier));
                        }
                        None => {
                            let worn_name = owned_view.iter().find(|o| o.worn == Some(slot)).map(|o| o.name.clone());
                            let looking = owned_view.iter().find(|o| o.worn == Some(slot)).map(|o| !self.lookups.stats.contains_key(&o.base.to_lowercase())).unwrap_or(false);
                            ui.label(RichText::new(worn_name.map(|n| format!("{n}  ({})", if looking { "looking up..." } else { "no wiki stats" })).unwrap_or_else(|| "-".into())).color(pal.weak));
                        }
                    }
                    let same = match (cur, b) {
                        (Some(c), Some(b)) => items[c].0.name == items[b].0.name,
                        (None, None) => true,
                        _ => false,
                    };
                    match b {
                        Some(i) if !same => {
                            let gain = sc(i) - cur.map(sc).unwrap_or(0.0);
                            let r = ui.label(RichText::new(format!("{}  ({:.0}, {gain:+.0})", items[i].0.name, sc(i))).strong().color(pal.good));
                            r.on_hover_text(stat_text(&items[i].1, items[i].0.tier));
                            ui.label(RichText::new(&items[i].0.place).small().color(pal.teal));
                        }
                        Some(_) => {
                            crate::heraldry::label(ui, RichText::new("✔ already the best").small().color(pal.good));
                            ui.label("");
                        }
                        None => {
                            ui.label(RichText::new("-").color(pal.weak));
                            ui.label("");
                        }
                    }
                    // Exaltations on the item worn there now, and whether they need moving
                    let ex = owned_view.iter().find(|o| o.worn == Some(slot)).map(|o| o.extras.clone()).unwrap_or_default();
                    if ex.is_empty() {
                        ui.label("");
                    } else {
                        let names: Vec<String> = ex.iter().map(|e| e.trim_end_matches(" (Exaltation)").to_string()).collect();
                        let fx: Vec<String> = ex.iter().filter_map(|e| self.lookups.item_fx(e)).collect();
                        let txt = if same || b.is_none() { names.join(", ") } else { format!("move {} to the new item", names.join(", ")) };
                        let r = ui.label(RichText::new(txt).small().color(if same || b.is_none() { pal.violet } else { pal.amber }));
                        if !fx.is_empty() {
                            r.on_hover_text(fx.join("\n"));
                        }
                    }
                    ui.end_row();
                }
            });
            let unknown: Vec<&Owned> = owned_view.iter().filter(|o| self.lookups.stats.get(&o.base.to_lowercase()).map(|s| !s.found).unwrap_or(false) && o.worn.is_some()).collect();
            if !unknown.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new(format!("No wiki stats for: {}", unknown.iter().map(|o| o.name.as_str()).collect::<Vec<_>>().join(", "))).small().color(pal.weak));
            }
        });
    }
}

fn stat_text(st: &ItemStats, tier: u32) -> String {
    let mut parts: Vec<String> = Vec::new();
    for k in STATS {
        if let Some(v) = st.stats.get(*k) {
            let v = if *k == "Haste" { *v } else { at_tier(*v, tier) };
            parts.push(format!("{k} {}{v}{}", if v > 0 { "+" } else { "" }, if *k == "Haste" { "%" } else { "" }));
        }
    }
    if st.dmg > 0 {
        parts.push(format!("DMG {} / delay {}", dmg_at_tier(st.dmg, tier), st.delay));
    }
    let cls = if st.classes.is_empty() { "ALL".to_string() } else { st.classes.join(" ") };
    format!("{}\nClasses: {cls}{}{}", parts.join(", "), if tier > 0 { format!("\nTier +{tier} included") } else { String::new() }, if st.lore { "\nLore" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_statsblocks_and_tiers() {
        let w = "{{Itempage\n|itemname = Earthshaker\n|statsblock     = \nAttunable, Lore Equipped, Placeable<br>\nSlot: PRIMARY<br>\nSkill: 2H Slashing  Atk Delay: 70<br>\nDMG: 37<br>\nSTR: +6  STA: +6  DEX: -5<br>\nEffect: [[Earthquake|<span class='itemeff'>Earthquake</span>]] (Combat) at Level 45<br>\nSize: GIANT  WT: 16.0<br>\nClass: WAR PAL RNG SHD BER<br>\nRace: ALL<br>\n|merchant_value = 33p\n}}";
        let s = parse_stats(w).unwrap();
        assert_eq!(s.slots, vec![13]);
        assert!(s.two_hand && s.lore);
        assert_eq!((s.dmg, s.delay), (37, 70));
        assert_eq!(s.stats.get("STR"), Some(&6));
        assert_eq!(s.stats.get("DEX"), Some(&-5));
        assert_eq!(s.classes, vec!["WAR", "PAL", "RNG", "SHD", "BER"]);
        let e = parse_stats("|statsblock = \nSlot: EAR<br>\nAC: 6<br>\nINT: +6  WIS: +6  HP: +6<br>\nSV FIRE: +5  SV COLD: +5<br>\nClass: ALL<br>\n|x = 1").unwrap();
        assert_eq!(e.slots, vec![1, 4]);
        assert_eq!(e.stats.get("SV FIRE"), Some(&5));
        assert!(e.classes.is_empty());
        // wiki example: AC 30 at tier 1 = 33, tier 2 = 36; a small stat still gets +1 a tier
        assert_eq!(at_tier(30, 1), 33);
        assert_eq!(at_tier(30, 2), 36);
        assert_eq!(at_tier(3, 1), 4);
        assert_eq!(at_tier(6, 5), 11);
    }

    #[test]
    fn picks_a_set() {
        let mk = |n: &str, t: u32, slots: Vec<usize>, ac: i32, two: bool| {
            let mut st = ItemStats { slots, found: true, two_hand: two, ..Default::default() };
            st.stats.insert("AC".into(), ac);
            (Owned { name: n.into(), base: n.into(), tier: t, place: "bank".into(), worn: None, extras: vec![] }, st)
        };
        let items = vec![mk("Ring A", 0, vec![15, 16], 5, false), mk("Ring B", 3, vec![15, 16], 5, false), mk("Big Sword", 0, vec![13], 40, true), mk("Dagger", 0, vec![13, 14], 10, false), mk("Shield", 0, vec![14], 15, false)];
        let w: BTreeMap<String, f32> = [("AC".to_string(), 1.0)].into_iter().collect();
        let b = best_set(&items, &[], &w);
        let at = |s: usize| b.iter().find(|x| x.0 == s).and_then(|x| x.1).map(|i| items[i].0.name.clone());
        assert_eq!(at(15), Some("Ring B".into()));
        assert_eq!(at(16), Some("Ring A".into()));
        assert_eq!(at(13), Some("Big Sword".into()));
        assert_eq!(at(14), None);
    }
}

#[cfg(test)]
mod live {
    use super::*;
    /// The real inventory: look up every item's stats and print the best set for SHD/BRD/BER.
    #[test]
    #[ignore]
    fn live_optimizer() {
        let text = std::fs::read_to_string("/mnt/user-data/uploads/Everquest Legends/Aylia_freeport-Inventory.txt").unwrap();
        let own = owned(&text);
        let mut names: Vec<String> = own.iter().map(|o| o.base.clone()).collect();
        names.sort();
        names.dedup();
        println!("{} items, {} unique", own.len(), names.len());
        let mut stats: HashMap<String, ItemStats> = HashMap::new();
        for chunk in names.chunks(40) {
            let d = lookups::run_for_test(lookups::Job::Stats(chunk.to_vec()));
            for (n, s) in d {
                stats.insert(n.to_lowercase(), s);
            }
        }
        let found = stats.values().filter(|s| s.found).count();
        println!("{found} with gear stats");
        let items: Vec<(Owned, ItemStats)> = own.iter().filter_map(|o| stats.get(&o.base.to_lowercase()).map(|s| (o.clone(), s.clone()))).collect();
        let cls: Vec<String> = ["SHD", "BRD", "BER"].iter().map(|s| s.to_string()).collect();
        let w = default_weights();
        for (slot, b) in best_set(&items, &cls, &w) {
            let now = items.iter().find(|(o, _)| o.worn == Some(slot)).map(|(o, s)| format!("{} ({:.0})", o.name, score(s, o.tier, &w))).unwrap_or("-".into());
            let best = b.map(|i| format!("{} ({:.0}) in {}", items[i].0.name, score(&items[i].1, items[i].0.tier, &w), items[i].0.place)).unwrap_or("-".into());
            println!("{:10} now {now:45} best {best}", gear::SLOTS[slot]);
        }
    }
}
