//! Your own drop rates: "You have slain X!" vs "You looted Y from X's corpse".
//! Saved next to the exe; can be rebuilt from your whole log.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// "a goblin battlemaster" / "A Goblin Battlemaster" -> "goblin battlemaster"
pub fn mob_key(m: &str) -> String {
    let l = m.trim().trim_end_matches('!').trim().to_lowercase();
    let l = l.strip_prefix("a ").or_else(|| l.strip_prefix("an ")).or_else(|| l.strip_prefix("the ")).unwrap_or(&l).to_string();
    l.replace('`', "'")
}

/// "You have slain a goblin battlemaster!" -> "a goblin battlemaster"
pub fn slain(line: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\]\s*You have slain (.+?)!\s*$").unwrap());
    re.captures(line).map(|c| c[1].trim().to_string())
}

/// "You looted a Jade from a pygmy skulking brute's corpse ..." -> ("Jade", "a pygmy skulking brute")
pub fn looted_from(line: &str) -> Option<(String, String)> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)\]\s*-*\s*You (?:have )?looted (?:an? |the |\d+ )?(?P<item>.+?) from (?P<mob>.+?)'s corpse").unwrap()
    });
    let c = re.captures(line)?;
    Some((c["item"].trim().to_string(), c["mob"].trim().to_string()))
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct MobStat {
    pub name: String,
    pub kills: u32,
    /// item (base name) -> times looted from this mob
    pub drops: BTreeMap<String, u32>,
    /// zone -> kills there (same-named mobs live in several zones)
    #[serde(default)]
    pub zones: BTreeMap<String, u32>,
}

impl MobStat {
    /// Where you've killed it most.
    pub fn zone(&self) -> Option<&str> {
        self.zones.iter().max_by_key(|(_, n)| **n).map(|(z, _)| z.as_str())
    }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Stats {
    pub mobs: BTreeMap<String, MobStat>,
    /// the zone you're in (from "You have entered X.")
    #[serde(default)]
    pub zone: String,
    /// goes up with every change, so screens only redo their lists when something changed
    #[serde(skip)]
    pub rev: u64,
    #[serde(skip)]
    path: PathBuf,
}

/// "You have entered The Overthere (difficulty 2)." -> "The Overthere"
pub fn entered(line: &str) -> Option<String> {
    let z = crate::game::zone_from_line(line, "")?;
    Some(z.split(" (").next().unwrap_or(&z).trim().to_string())
}

/// Motes / Fragments of Potential and Void-Touched Potential are currency - they drop from almost everything.
pub fn is_currency(item: &str) -> bool {
    let l = item.to_lowercase();
    (l.starts_with("mote of ") || l.starts_with("fragment of ")) && l.ends_with("potential") || l.starts_with("void-touched potential")
}

/// One item across every mob you've looted it from.
#[derive(Clone)]
pub struct ItemRow {
    pub item: String,
    pub looted: u32,
    /// (mob, drops, kills, zone)
    pub mobs: Vec<(String, u32, u32, String)>,
}

impl ItemRow {
    /// Drops per kill over every mob that has dropped it.
    pub fn pooled(&self) -> (u32, u32) {
        (self.looted, self.mobs.iter().map(|m| m.2).sum())
    }
    /// The mob with the best rate you've seen with at least `min` kills (else the most-killed one).
    pub fn best(&self, min: u32) -> Option<&(String, u32, u32, String)> {
        let rate = |m: &&(String, u32, u32, String)| if m.2 == 0 { 0.0 } else { m.1 as f32 / m.2 as f32 };
        self.mobs.iter().filter(|m| m.2 >= min).max_by(|a, b| rate(a).total_cmp(&rate(b))).or_else(|| self.mobs.iter().max_by_key(|m| m.2))
    }
}

impl Stats {
    pub fn load(path: PathBuf) -> Self {
        let mut s: Stats = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        s.path = path;
        s
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string(self) {
            let _ = std::fs::write(&self.path, t);
        }
    }
    pub fn kill(&mut self, mob: &str) {
        self.rev += 1;
        let z = self.zone.clone();
        let e = self.mobs.entry(mob_key(mob)).or_insert_with(|| MobStat { name: mob.trim().to_string(), ..Default::default() });
        e.kills += 1;
        if !z.is_empty() {
            *e.zones.entry(z).or_insert(0) += 1;
        }
    }
    pub fn drop(&mut self, mob: &str, item: &str) {
        self.rev += 1;
        let e = self.mobs.entry(mob_key(mob)).or_insert_with(|| MobStat { name: mob.trim().to_string(), ..Default::default() });
        *e.drops.entry(eql_quest_finder::base_name(item)).or_insert(0) += 1;
    }
    /// Feed one log line; true if it counted something.
    pub fn line(&mut self, line: &str) -> bool {
        if line.contains("] You have entered ") {
            if let Some(z) = entered(line) {
                self.zone = z;
            }
            return false;
        }
        if let Some(m) = slain(line) {
            self.kill(&m);
            return true;
        }
        if let Some((item, mob)) = looted_from(line) {
            self.drop(&mob, &item);
            return true;
        }
        false
    }
    /// Start over from these log files (your whole history).
    pub fn rebuild(&mut self, logs: &[&Path]) -> (u32, u32) {
        self.mobs.clear();
        self.zone.clear();
        let (mut k, mut d) = (0, 0);
        for p in logs {
            let Some(text) = crate::logarchive::read_log(p) else { continue };
            for l in text.lines() {
                if slain(l).is_some() {
                    k += 1;
                } else if looted_from(l).is_some() {
                    d += 1;
                }
                self.line(l);
            }
        }
        (k, d)
    }
    /// Learn which zone your kills were in from these logs without touching your counts
    /// (for stats saved before zones were tracked). True if it changed anything.
    pub fn learn_zones(&mut self, logs: &[&Path]) -> bool {
        if self.mobs.values().any(|m| !m.zones.is_empty()) {
            return false;
        }
        let mut t = Stats::default();
        t.rebuild(logs);
        let mut changed = false;
        for (k, m) in self.mobs.iter_mut() {
            if let Some(o) = t.mobs.get(k) {
                if !o.zones.is_empty() {
                    m.zones = o.zones.clone();
                    changed = true;
                }
            }
        }
        self.zone = t.zone;
        changed
    }

    /// Every mob that has dropped this item: (mob name, drops, kills)
    pub fn for_item(&self, item: &str) -> Vec<(String, u32, u32)> {
        let key = eql_quest_finder::base_name(item).to_lowercase();
        let mut v: Vec<(String, u32, u32)> = self
            .mobs
            .values()
            .filter_map(|m| m.drops.iter().find(|(i, _)| i.to_lowercase() == key).map(|(_, n)| (m.name.clone(), *n, m.kills)))
            .collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        v
    }
    /// Every item, each with all the mobs that dropped it.
    pub fn by_item(&self) -> Vec<ItemRow> {
        let mut m: BTreeMap<String, ItemRow> = BTreeMap::new();
        for mob in self.mobs.values() {
            for (item, n) in &mob.drops {
                let r = m.entry(item.to_lowercase()).or_insert_with(|| ItemRow { item: item.clone(), looted: 0, mobs: Vec::new() });
                r.looted += n;
                r.mobs.push((mob.name.clone(), *n, mob.kills, mob.zone().unwrap_or("").to_string()));
            }
        }
        let mut v: Vec<ItemRow> = m.into_values().collect();
        for r in &mut v {
            r.mobs.sort_by(|a, b| {
                let ra = if a.2 == 0 { 0.0 } else { a.1 as f32 / a.2 as f32 };
                let rb = if b.2 == 0 { 0.0 } else { b.1 as f32 / b.2 as f32 };
                rb.total_cmp(&ra).then(b.2.cmp(&a.2))
            });
        }
        v
    }

    pub fn kills_of(&self, mob: &str) -> u32 {
        self.mobs.get(&mob_key(mob)).map(|m| m.kills).unwrap_or(0)
    }
}

/// "1 in 34 kills" (or "3 drops in 40 kills")
pub fn rate_text(drops: u32, kills: u32) -> String {
    if kills == 0 {
        return format!("{drops} looted (no kills counted)");
    }
    if drops == 0 {
        return format!("0 in {kills} kills");
    }
    let per = kills as f32 / drops as f32;
    if drops >= kills {
        return format!("every kill ({drops} in {kills})");
    }
    if drops == 1 {
        format!("1 in {kills} kills")
    } else {
        format!("about 1 in {:.0} kills ({drops} in {kills})", per.max(1.0))
    }
}

/// Short form for tables: "1 in 34", "every kill", "2 seen, 0 kills".
pub fn rate_short(drops: u32, kills: u32) -> String {
    if kills == 0 {
        return format!("{drops} looted");
    }
    // too few kills for "1 in N" to mean anything
    if kills < 10 {
        return format!("{} of {kills} kill{}", drops.min(kills), if kills == 1 { "" } else { "s" });
    }
    if drops >= kills {
        return "every kill".into();
    }
    if drops == 0 {
        return format!("0 in {kills}");
    }
    format!("1 in {:.0}", (kills as f32 / drops as f32).max(1.0))
}

/// How much to trust a rate: under 10 kills it's a guess.
pub fn confidence(drops: u32, kills: u32) -> &'static str {
    if kills < 10 || drops == 0 && kills < 30 {
        "few kills - rough"
    } else if kills < 50 || drops < 3 {
        "fair"
    } else {
        "solid"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_real_lines() {
        let mut s = Stats::default();
        s.line("[Mon Dec 14 06:09:03 2026] You have slain a goblin battlemaster!");
        s.line("[Mon Dec 14 06:09:04 2026] You have slain a goblin battlemaster!");
        s.line("[Mon Dec 14 06:09:05 2026] --You have looted a Petrified Redwood +1 from a goblin battlemaster's corpse.--");
        s.line("[x] You looted a Jade from a pygmy skulking brute's corpse and stored it in your tradeskill depot");
        let v = s.for_item("Petrified Redwood");
        assert_eq!(v, vec![("a goblin battlemaster".to_string(), 1, 2)]);
        assert_eq!(rate_text(1, 2), "1 in 2 kills");
        assert_eq!(rate_text(16, 16), "every kill (16 in 16)");
        assert_eq!(rate_text(10, 24), "about 1 in 2 kills (10 in 24)");
        assert_eq!(s.for_item("Jade")[0].1, 1);
        s.line("[Mon Dec 14 06:10:00 2026] You have entered The Overthere (difficulty 2).");
        s.line("[Mon Dec 14 06:11:00 2026] You have slain a goblin battlemaster!");
        s.line("[Mon Dec 14 06:11:01 2026] You looted a Mote of Minor Potential from a goblin battlemaster's corpse and stored it in your currency");
        assert_eq!(s.zone, "The Overthere");
        let gb = &s.mobs["goblin battlemaster"];
        assert_eq!(gb.zones.get("The Overthere"), Some(&1));
        assert!(is_currency("Mote of Minor Potential"));
        assert!(!is_currency("Bone Fragment"));
        let rows = s.by_item();
        assert_eq!(rows.iter().find(|r| r.item == "Petrified Redwood").unwrap().pooled(), (1, 3));
    }
}
