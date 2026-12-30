#![allow(dead_code)]
//! Ordered quest lines (Iksar class quests + all Epic 1.0s) built from the EQL wiki by
//! tools/build_quests.py, plus automatic check-offs and the generated leveling route.

use crate::checklist::{norm, Mark, Progress};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Deserialize, Clone, Debug)]
pub struct ZoneInfo {
    pub min: Option<u32>,
    pub max: Option<u32>,
    #[serde(default)]
    pub kunark: bool,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Step {
    pub kind: String, // talk | collect | turnin
    pub text: String,
    /// a must-read warning, shown in red under the step even when its details are folded
    #[serde(default)]
    pub warn: Option<String>,
    /// what the step's NPC and item wiki pages say that the quest page doesn't (see updater::page_checks)
    #[serde(default)]
    pub checks: Vec<String>,
    #[serde(default)]
    pub item: Option<String>,
    #[serde(default)]
    pub count: Option<u32>,
    #[serde(default)]
    pub zone: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub npc: Option<String>,
    #[serde(default)]
    pub reward: Option<String>,
    /// [label, "x, y[, z]", "known" | "guess"]
    #[serde(default)]
    pub way: Option<(String, String, String)>,
    /// sub-area inside a merged zone, e.g. "east side" of Cabilis
    #[serde(default)]
    pub area: Option<String>,
    /// [label, url] - eqlwiki pages first, Allakhazam as fallback
    #[serde(default)]
    pub links: Vec<(String, String)>,
    /// where the guessed waypoint came from (e.g. an Allakhazam comment)
    #[serde(default)]
    pub way_note: Option<String>,
    #[serde(default)]
    pub how: Vec<How>,
    /// mobs this step says to kill (TAKP-checked names)
    #[serde(default)]
    pub targets: Vec<Target>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Target {
    pub name: String,
    #[serde(default)]
    pub zone: Option<String>,
}

/// Classic spawn points for a mob (TAKP) - EQL may have moved them.
#[derive(Deserialize, Clone, Debug)]
pub struct Spawn {
    pub name: String,
    #[serde(default)]
    pub zone: Option<String>,
    #[serde(default)]
    pub n: usize,
    #[serde(default)]
    pub points: Vec<[f32; 3]>,
    #[serde(default)]
    pub url: String,
    /// monster level range (TAKP)
    #[serde(default)]
    pub lvl: Option<[u32; 2]>,
}

static KILL_WORDS: &[&str] = &["kill", "slay", "defeat", "fight", "hunt"];

impl Step {
    /// Everything this step has you kill: (mob, zone). Named targets first, then drop sources.
    pub fn kill_list(&self) -> Vec<(String, Option<String>)> {
        let mut v: Vec<(String, Option<String>)> = Vec::new();
        let mut add = |m: &str, z: Option<&String>| {
            if !m.trim().is_empty() && !v.iter().any(|(x, _)| x.eq_ignore_ascii_case(m)) {
                v.push((m.trim().to_string(), z.cloned().or_else(|| self.zone.clone())));
            }
        };
        for t in &self.targets {
            add(&t.name, t.zone.as_ref());
        }
        for h in &self.how {
            if h.how == "kill" {
                for m in &h.mobs {
                    add(m, h.zone.as_ref());
                }
            }
        }
        let l = self.text.to_lowercase();
        if self.targets.is_empty() && !self.how.iter().any(|h| h.how == "kill" && !h.mobs.is_empty()) && KILL_WORDS.iter().any(|w| l.contains(w)) {
            if let Some(n) = &self.npc {
                add(n, None);
            }
        }
        v
    }

    /// The step talks about killing but we couldn't name what.
    pub fn kill_unnamed(&self) -> bool {
        let l = self.text.to_lowercase();
        (KILL_WORDS.iter().any(|w| l.contains(w)) || self.how.iter().any(|h| h.how == "kill")) && self.kill_list().is_empty()
    }
    /// Every zone this step's item can be had in.
    pub fn zones(&self) -> Vec<&str> {
        let mut v: Vec<&str> = self.zone.iter().map(|z| z.as_str()).collect();
        for h in &self.how {
            if let Some(z) = &h.zone {
                if !v.iter().any(|x| eql_quest_finder::game::same_zone(x, z)) {
                    v.push(z);
                }
            }
        }
        v
    }
}

/// One way to get an item: kill / forage / buy / craft / quest
#[derive(Deserialize, Clone, Debug, Default)]
pub struct How {
    pub how: String,
    #[serde(default)]
    pub zone: Option<String>,
    #[serde(default)]
    pub mobs: Vec<String>,
    #[serde(default)]
    pub npc: Option<String>,
    #[serde(default)]
    pub way: Option<(String, String, String)>,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct FactionReq {
    pub faction: String,
    pub con: String,
    #[serde(default)]
    pub high: bool,
    #[serde(default)]
    pub text: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Stage {
    pub name: String,
    #[serde(default)]
    pub giver: Option<String>,
    #[serde(default)]
    pub reward: Option<String>,
    #[serde(default)]
    pub summary: String,
    /// how to do this stage, from the wiki's walkthrough (one line per paragraph / bullet)
    #[serde(default)]
    pub guide: String,
    pub steps: Vec<Step>,
    #[serde(default)]
    pub factions: Vec<FactionReq>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Quest {
    pub id: String,
    pub name: String,
    pub class: String,
    pub kind: String, // class | armor | epic
    pub url: String,
    #[serde(default)]
    pub giver: Option<String>,
    pub stages: Vec<Stage>,
    /// Allakhazam search for this quest (fallback link)
    #[serde(default)]
    pub zam: Option<String>,
    /// wiki's minimum / recommended level
    #[serde(default)]
    pub min_level: Option<u32>,
    /// steps in the wiki page's own checklist - to spot a quest that came out thin
    #[serde(default)]
    pub page_lines: usize,
    /// what the quest gives in the end
    #[serde(default)]
    pub rewards: Vec<String>,
    /// "before you start" notes from the wiki (warnings, fights to plan for, faction needs)
    #[serde(default)]
    pub before: Vec<String>,
    /// shown under this quest in the list (the Monk robe quests under the Monk epic)
    #[serde(default)]
    pub parent: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Data {
    pub zones: HashMap<String, ZoneInfo>,
    pub quests: Vec<Quest>,
    #[serde(default)]
    pub spawns: HashMap<String, Spawn>,
    /// TAKP "Dropped by" per item: None = not an item in classic EverQuest, [] = exists but drops nowhere
    #[serde(default)]
    pub takp_drops: HashMap<String, Option<Vec<(String, Vec<String>)>>>,
    /// classic item IDs + icons with exactly this name (TAKP): name -> [(item id, icon id)]
    #[serde(default)]
    pub item_ids: HashMap<String, Vec<(u32, u32)>>,
    /// icon per item name from the EQL wiki (lucy_img_ID) - also for EQL-only items
    #[serde(default)]
    pub wiki_icons: HashMap<String, u32>,
    /// per quest item, from the EQL wiki: the NPCs whose loot lists have it, and the quests its page names
    #[serde(default)]
    pub item_xref: HashMap<String, Xref>,
    /// quest item name -> the name EverQuest Legends uses ("An Outlander's Head" -> "Outlander's Head")
    #[serde(default)]
    pub item_names: HashMap<String, String>,
    /// Allakhazam item IDs, checked against ZAM's page title
    #[serde(default)]
    pub zam_ids: HashMap<String, u32>,
    /// TAKP vendors and quest rewards for quest items the EQL wiki gives no source for
    #[serde(default)]
    pub takp_sources: HashMap<String, TakpSrc>,
    /// every NPC's zone and locations from its EQL wiki page: name -> (zone, ["x, y[, z]", ...])
    #[serde(default)]
    pub npc_locs: HashMap<String, (String, Vec<String>)>,
    /// lowercase name (no "a"/"an") -> wiki page name, built on load
    #[serde(skip)]
    pub npc_keys: HashMap<String, String>,
    /// the EQL wiki's raid list (Category:Raid Encounters), refreshed with quest data
    #[serde(default)]
    pub raids_wikitext: Option<String>,
    /// step id -> what the sources say about it (built on load)
    #[serde(skip)]
    pub checks: HashMap<String, Vec<Check>>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Agree {
    /// EQL wiki and TAKP say the same
    Yes,
    /// they disagree
    Differ,
    /// only the EQL wiki has it (EQL-only, or not in classic EverQuest)
    WikiOnly,
    /// only TAKP / Allakhazam has it - the EQL wiki doesn't say
    OtherOnly,
}

#[derive(Clone, Debug)]
pub struct Check {
    pub what: String,
    pub agree: Agree,
    pub text: String,
}

impl Data {
    /// Spawn points for a mob, preferring the copy in `zone`.
    /// Where to find an NPC or mob: its EQL wiki location first ("known"), else TAKP's classic
    /// spawn point ("takp"). Returns (name, "x, y[, z]", source).
    pub fn npc_way(&self, name: &str, zone: Option<&str>) -> Option<(String, String, String)> {
        let key = npc_key(name);
        if let Some(page) = self.npc_keys.get(&key) {
            if let Some((wz, locs)) = self.npc_locs.get(page) {
                let zone_ok = match zone {
                    Some(z) => wz.is_empty() || eql_quest_finder::game::same_zone(wz, z),
                    None => true,
                };
                if zone_ok {
                    if let Some(l) = locs.first() {
                        return Some((page.clone(), l.clone(), "known".into()));
                    }
                }
            }
        }
        // TAKP: only a mob with a few spawn points is "at" one spot (the map shows them all)
        let sp = self.spawn_of(name, zone)?;
        if sp.points.len() > 3 {
            return None;
        }
        let p = sp.points.first()?;
        Some((sp.name.clone(), format!("{:.0}, {:.0}, {:.0}", p[0], p[1], p[2]), "takp".into()))
    }

    /// The EQL wiki zone of an NPC, if it has a page.
    pub fn npc_zone(&self, name: &str) -> Option<&str> {
        let page = self.npc_keys.get(&npc_key(name))?;
        self.npc_locs.get(page).map(|(z, _)| z.as_str()).filter(|z| !z.is_empty())
    }

    pub fn spawn_of(&self, mob: &str, zone: Option<&str>) -> Option<&Spawn> {
        let m = npc_key(mob);
        let mut any = None;
        for sp in self.spawns.values() {
            if npc_key(&sp.name) == m {
                match (zone, sp.zone.as_deref()) {
                    (Some(a), Some(b)) if eql_quest_finder::game::same_zone(a, b) => return Some(sp),
                    _ => any = any.or(Some(sp)),
                }
            }
        }
        if zone.is_none() { any } else { None }
    }
}

pub const BUILTIN: &str = include_str!("quests.json");

/// Fresh quest data from "Update quest data" (saved next to the program).
pub fn override_path() -> std::path::PathBuf {
    crate::app_dir().join("eql_quests_override.json")
}

/// When the override was made, if one is in use.
pub fn override_age() -> Option<std::time::SystemTime> {
    let p = override_path();
    let ok = std::fs::read_to_string(&p).ok().map(|t| serde_json::from_str::<Data>(&t).is_ok()).unwrap_or(false);
    if ok { std::fs::metadata(&p).and_then(|m| m.modified()).ok() } else { None }
}

pub fn load() -> Data {
    // an update saved before this version's built-in data was made is older than it: use the built-in one
    let newer = std::fs::metadata(override_path())
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64 >= crate::wiki_watch::BUILT_AT)
        .unwrap_or(false);
    let fresh = if newer { std::fs::read_to_string(override_path()).ok().and_then(|t| serde_json::from_str::<Data>(&t).ok()).filter(|d| d.quests.len() >= 10) } else { None };
    let mut d: Data = match fresh {
        Some(d) => d,
        None => serde_json::from_str(BUILTIN).expect("quests.json"),
    };
    let tag = regex::Regex::new(r"\s*\(#\d+\)").unwrap();
    for q in &mut d.quests {
        let mut known: HashMap<String, (String, String, String)> = HashMap::new();
        for s in &mut q.stages {
            s.name = eql_quest_finder::fix_cabilis(tag.replace_all(&s.name, "").trim());
            for st in &mut s.steps {
                if let Some(z) = &st.zone {
                    let (z2, area) = eql_quest_finder::merge_zone(z);
                    st.zone = Some(z2);
                    if area.is_some() {
                        st.area = area;
                    }
                }
                st.text = eql_quest_finder::fix_firiona(&eql_quest_finder::fix_cabilis(st.text.trim_start_matches([':', '*', ' '])));
                if let Some(n) = &st.note {
                    st.note = Some(eql_quest_finder::fix_firiona(n));
                }
                if let Some(i) = &st.item {
                    st.item = Some(i.trim_start_matches([':', '*', ' ']).to_string());
                }
                // names exactly as the game spells them: no drop-rate notes, "(NPC)" tags, markup or double spaces
                let tidy = |x: &str| crate::sources::clean_name(x);
                st.npc = st.npc.as_deref().map(tidy).filter(|x| !x.is_empty());
                if let Some(i) = &st.item {
                    st.item = Some(i.split_whitespace().collect::<Vec<_>>().join(" "));
                }
                if let Some(w) = &mut st.way {
                    w.0 = tidy(&w.0);
                }
                for t in &mut st.targets {
                    t.name = tidy(&t.name);
                }
                for h in &mut st.how {
                    let mut mobs: Vec<String> = Vec::new();
                    for m in h.mobs.iter().map(|m| tidy(m)) {
                        if !m.is_empty() && !mobs.iter().any(|x| x.eq_ignore_ascii_case(&m)) {
                            mobs.push(m);
                        }
                    }
                    h.mobs = mobs;
                    h.npc = h.npc.as_deref().map(tidy).filter(|x| !x.is_empty());
                    if let Some(w) = &mut h.way {
                        w.0 = tidy(&w.0);
                    }
                    if let Some(z) = &h.zone {
                        // tidy leftover wiki markup: "[[Cabilis|East Cabilis" -> "East Cabilis"
                        let z = z.replace("[[", "").replace("]]", "");
                        let z = z.rsplit('|').next().unwrap_or(&z).trim().to_string();
                        h.zone = Some(eql_quest_finder::merge_zone(&z).0);
                    }
                }
                st.note = st.note.as_deref().map(eql_quest_finder::fix_cabilis);
            }
            for st in &s.steps {
                if let (Some(n), Some(w)) = (&st.npc, &st.way) {
                    if w.2 == "known" {
                        known.insert(n.to_lowercase(), w.clone());
                    }
                }
            }
        }
        // hand-ins happen at the quest giver: reuse their waypoint
        for s in &mut q.stages {
            for st in &mut s.steps {
                if st.way.as_ref().map(|w| w.2 != "known").unwrap_or(true) && st.kind != "collect" {
                    if let Some(w) = st.npc.as_ref().and_then(|n| known.get(&n.to_lowercase())) {
                        st.way = Some(w.clone());
                        st.way_note = None;
                    }
                }
            }
        }
    }
    if !d.zones.contains_key("Cabilis") {
        if let Some(z) = d.zones.get("East Cabilis").cloned() {
            d.zones.insert("Cabilis".into(), z);
        }
    }
    d.zones.remove("East Cabilis");
    d.zones.remove("West Cabilis");
    // Firiona Vie is Tomar's Terrorfields in EQL: one zone entry under the EQL name
    if let Some(mut z) = d.zones.remove("Firiona Vie") {
        z.kunark = true;
        d.zones.entry(eql_quest_finder::TOMAR.to_string()).or_insert(z);
    }
    if let Some(z) = d.zones.get_mut(eql_quest_finder::TOMAR) {
        z.kunark = true;
    }
    for sp in d.spawns.values_mut() {
        if sp.zone.as_deref().map(eql_quest_finder::is_firiona).unwrap_or(false) {
            sp.zone = Some(eql_quest_finder::TOMAR.to_string());
        }
    }
    // steps with no source at all: say it's a combine when the text says so, else use TAKP's drop table
    let td = d.takp_drops.clone();
    let ts = d.takp_sources.clone();
    let xr = d.item_xref.clone();
    let iname = d.item_names.clone();
    for q in d.quests.iter_mut() {
        for s in q.stages.iter_mut() {
            let combine_text = s.summary.to_lowercase();
            for st in s.steps.iter_mut() {
                // a vague "quest reward" goes after a real source (forage here, drops from...)
                if st.how.len() > 1 && st.how[0].how == "quest" && st.how[0].detail.is_none() {
                    let q0 = st.how.remove(0);
                    st.how.push(q0);
                }
                if st.kind != "collect" || !st.how.is_empty() {
                    continue;
                }
                let Some(item) = st.item.clone() else { continue };
                let low = st.text.to_lowercase();
                if low.contains("combine") || (combine_text.contains("combine") && combine_text.contains(&item.to_lowercase())) {
                    st.how.push(How { how: "craft".into(), zone: None, mobs: vec![], npc: None, way: None, detail: Some("combine (see the quest text)".into()) });
                } else if let Some(x) = xr.get(iname.get(&item).unwrap_or(&item)).filter(|x| !x.npcs.is_empty()) {
                    // EverQuest Legends' own drop data: the loot lists on the EQL wiki's NPC pages
                    let mut zones: Vec<(String, Vec<String>)> = Vec::new();
                    for (npc, z) in &x.npcs {
                        let z = eql_quest_finder::merge_zone(z).0;
                        match zones.iter_mut().find(|(zz, _)| eql_quest_finder::game::same_zone(zz, &z)) {
                            Some((_, v)) => v.push(npc.clone()),
                            None => zones.push((z, vec![npc.clone()])),
                        }
                    }
                    for (z, mobs) in zones.into_iter().take(3) {
                        st.how.push(How {
                            how: "kill".into(),
                            zone: (!z.is_empty()).then_some(z),
                            mobs,
                            npc: None,
                            way: None,
                            detail: Some("from the loot lists on the EQL wiki's NPC pages".into()),
                        });
                    }
                } else if let Some(src) = ts.get(&item).filter(|_| !matches!(td.get(&item), Some(Some(v)) if !v.is_empty())) {
                    for (npc, z, give) in src.reward.iter().take(2) {
                        let (z, _) = eql_quest_finder::merge_zone(z);
                        st.how.push(How {
                            how: "quest".into(),
                            zone: Some(z),
                            mobs: vec![],
                            npc: Some(npc.clone()),
                            way: None,
                            detail: Some(format!("TAKP (classic EverQuest): {npc} gives it for {give} - check the EQL wiki, EQL may differ")),
                        });
                    }
                    for (z, sellers) in src.sold.iter().take(3) {
                        let (z, _) = eql_quest_finder::merge_zone(z);
                        st.how.push(How {
                            how: "buy".into(),
                            zone: Some(z),
                            mobs: vec![],
                            npc: sellers.first().cloned(),
                            way: None,
                            detail: Some(format!("sold by {} (TAKP, classic EverQuest)", sellers.join(", "))),
                        });
                    }
                } else if let Some(Some(drops)) = td.get(&item) {
                    for (z, mobs) in drops.iter().take(3) {
                        st.how.push(How {
                            how: "kill".into(),
                            zone: Some(z.clone()),
                            mobs: mobs.iter().take(4).map(|m| crate::sources::clean_name(m)).collect(),
                            npc: None,
                            way: None,
                            detail: Some("from TAKP (classic EverQuest) - the EQL wiki doesn't say".into()),
                        });
                    }
                }
            }
        }
    }
    apply_item_names(&mut d);
    // same-name items (Scrolls of Vok Na Zov, Broken Seals): each its own item (number, icon) under the app's name for it
    for set in &crate::game::SAME_NAME {
        for (id, n) in set.list {
            let name = set.app_name(n);
            let icon = d.wiki_icons.get(set.base).copied().unwrap_or(if set.base == "Broken Seal" { 967 } else { 860 });
            d.item_ids.insert(name.clone(), vec![(*id, icon)]);
            d.wiki_icons.insert(name, icon);
        }
    }
    fill_ways(&mut d);
    register_sources(&d);
    d.checks = cross_check(&d);
    // epics (and quests with no stated minimum): the level their first steps can be done at
    let starts: Vec<Option<u32>> = d.quests.iter().map(|q| step_levels(&d, q).first().and_then(|s| s.iter().min().copied())).collect();
    for (q, s) in d.quests.iter_mut().zip(starts) {
        if q.kind == "epic" || q.min_level.is_none() {
            q.min_level = s.or(q.min_level);
        }
    }
    d
}

/// Plane zones you can't enter before level 46 (that's why epics are "46+").
pub fn plane_gate(zone: &str) -> Option<u32> {
    let l = zone.to_lowercase();
    (l.starts_with("plane of") || l.starts_with("the plane of")).then_some(46)
}

/// About when a zone is worth going to: a few levels into its monster range.
fn zone_arrive(d: &Data, zone: &str) -> u32 {
    let z = d.zone(zone).and_then(|zi| match (zi.min, is_city(zone)) {
        (Some(min), false) => Some((min + 3).min(zi.max.unwrap_or(min + 3)).max(min)),
        _ => None,
    });
    z.unwrap_or(1).max(plane_gate(zone).unwrap_or(1))
}

/// The level each step of a quest can be done at, stage by stage:
/// - a step needs its zone (planes 46+) and, for kills, the monster's level (TAKP, easiest one
///   if any of several will do)
/// - steps in a stage can be done in any order, but a hand-in needs everything before it
/// - a stage can't start before the stage before it is finished
pub fn step_levels(d: &Data, q: &Quest) -> Vec<Vec<u32>> {
    // epics: the wiki's "46" is really the plane zones, which zone_arrive already gates
    let mut floor = if q.kind == "epic" { 1 } else { q.min_level.unwrap_or(1).max(1) };
    let mut last_zone: Option<String> = None;
    let mut out = Vec::new();
    for s in &q.stages {
        let mut lv = Vec::new();
        let mut so_far = floor;
        for st in &s.steps {
            let zone = st.zone.clone().or_else(|| last_zone.clone());
            if st.zone.is_some() {
                last_zone = st.zone.clone();
            }
            let mut l = floor.max(zone.as_deref().map(|z| zone_arrive(d, z)).unwrap_or(1));
            // the easiest of the monsters that will do
            let mob = st
                .kill_list()
                .iter()
                .filter_map(|(m, z)| d.spawn_of(m, z.as_deref().or(zone.as_deref())).and_then(|sp| sp.lvl))
                .map(|[lo, hi]| lo.max(hi.saturating_sub(3)))
                .min();
            if let Some(m) = mob {
                l = l.max(m.min(60));
            }
            if matches!(st.kind.as_str(), "turnin") {
                l = l.max(so_far);
            }
            so_far = so_far.max(l);
            lv.push(l);
        }
        floor = so_far;
        out.push(lv);
    }
    out
}

fn mob_core(s: &str) -> String {
    let c = crate::sources::clean_name(s).to_lowercase();
    // "Orc Centurion (Deathfist)", "Cazic Thule (God)": the note in brackets isn't part of the name
    let c = match c.rfind(" (") {
        Some(i) if c.ends_with(')') => c[..i].to_string(),
        _ => c,
    };
    let c = c.strip_prefix("a ").or_else(|| c.strip_prefix("an ")).or_else(|| c.strip_prefix("the ")).unwrap_or(&c).to_string();
    c.chars().filter(|c| c.is_alphanumeric()).collect()
}

fn edit_dist(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + usize::from(a[i - 1] != b[j - 1]));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Same mob, allowing for spelling slips: "Maligar's Enraged Doppleganger" = "***Maligars Enraged Doppleganger (100%)",
/// "A Sarnak adherant" = "a Sarnak adherent", "Orc Centurion (Deathfist)" = "orc centurion".
fn same_mob(a: &str, b: &str) -> bool {
    let (x, y) = (mob_core(a), mob_core(b));
    !x.is_empty() && (x == y || (x.len().min(y.len()) >= 8 && edit_dist(&x, &y) <= 2))
}

/// Compare every step with TAKP (classic EverQuest): where the NPC is, and where items drop.
pub fn cross_check(d: &Data) -> HashMap<String, Vec<Check>> {
    use eql_quest_finder::game::same_zone;
    let mut out: HashMap<String, Vec<Check>> = HashMap::new();
    let near = |coords: &str, sp: &Spawn| -> Option<f32> {
        let v: Vec<f32> = coords.split(',').filter_map(|x| x.trim().trim_start_matches('+').parse().ok()).collect();
        if v.len() < 2 {
            return None;
        }
        sp.points.iter().map(|p| ((p[0] - v[0]).powi(2) + (p[1] - v[1]).powi(2)).sqrt()).min_by(|a, b| a.total_cmp(b))
    };
    for q in &d.quests {
        let epic = q.kind == "epic";
        let caveat = if epic { " (EQL reworked the epics, so some differences are expected)" } else { "" };
        for (si, s) in q.stages.iter().enumerate() {
            for (ti, st) in s.steps.iter().enumerate() {
                let mut v: Vec<Check> = Vec::new();
                // --- the NPC you talk to / hand in to, and named kill targets
                let mut who: Vec<(String, &str)> = Vec::new();
                if let Some(n) = &st.npc {
                    who.push((n.clone(), "NPC"));
                }
                for t in &st.targets {
                    if !who.iter().any(|(w, _)| same_mob(w, &t.name)) {
                        who.push((t.name.clone(), "target"));
                    }
                }
                for (n, role) in who {
                    let zone = st.zone.as_deref();
                    match (d.spawn_of(&n, zone), d.spawn_of(&n, None)) {
                        (Some(sp), _) => {
                            let wiki_way = st.way.as_ref().filter(|w| w.2 == "known" && same_mob(&w.0, &n));
                            match wiki_way.and_then(|w| near(&w.1, sp).map(|dist| (w, dist))) {
                                Some((w, dist)) if dist > crate::sourcing::AGREE_DIST => v.push(Check {
                                    what: format!("{n} - location"),
                                    agree: Agree::Differ,
                                    text: format!(
                                        "EQL wiki: /way {} · TAKP: /way {:.0}, {:.0} ({dist:.0} apart). EQL rebuilt some zones, so the EQL wiki spot is used.",
                                        w.1, sp.points[0][0], sp.points[0][1]
                                    ),
                                }),
                                Some(_) => v.push(Check { what: format!("{n} - location"), agree: Agree::Yes, text: format!("EQL wiki and TAKP put {n} in the same spot in {}.", sp.zone.clone().unwrap_or_default()) }),
                                None => v.push(Check { what: format!("{n} - zone"), agree: Agree::Yes, text: format!("TAKP has {n} in {} too.", sp.zone.clone().unwrap_or_default()) }),
                            }
                        }
                        (None, Some(other))
                            if zone.is_some()
                                && other.zone.as_deref().map(|oz| !same_zone(oz, zone.unwrap_or("")) && !oz.contains("guide") && !oz.contains("Plane of Time")).unwrap_or(false) =>
                        {
                            v.push(Check {
                            what: format!("{n} - zone"),
                            agree: Agree::Differ,
                            text: format!("EQL wiki: {} · TAKP: {} is in {}{caveat}.", zone.unwrap_or(""), n, other.zone.clone().unwrap_or_default()),
                            })
                        }
                        _ => {
                            if role == "NPC" || role == "target" {
                                v.push(Check { what: format!("{n}"), agree: Agree::WikiOnly, text: format!("{n} isn't in classic EverQuest (TAKP) - likely EQL-only. Only the EQL wiki covers it.") });
                            }
                        }
                    }
                }
                // --- the EQL wiki's NPC pages: who has this item in their loot list
                if let (Some(item), "collect") = (&st.item, st.kind.as_str()) {
                    if let Some(x) = d.item_xref.get(item).filter(|x| !x.npcs.is_empty()) {
                        let ours: Vec<&String> = st.how.iter().filter(|h| h.how == "kill" && !h.detail.as_deref().unwrap_or("").starts_with("from the loot lists")).flat_map(|h| h.mobs.iter()).collect();
                        if !ours.is_empty() {
                            let theirs: Vec<String> = x.npcs.iter().map(|(n, z)| if z.is_empty() { n.clone() } else { format!("{n} ({z})") }).collect();
                            let common: Vec<&String> = ours.iter().copied().filter(|m| x.npcs.iter().any(|(n, _)| same_mob(n, m))).collect();
                            if !common.is_empty() {
                                v.push(Check { what: format!("{item} - EQL loot"), agree: Agree::Yes, text: format!("The EQL wiki's NPC pages agree: {} drop{} {item}.", common.iter().take(3).map(|s| s.as_str()).collect::<Vec<_>>().join(", "), if common.len() == 1 { "s" } else { "" }) });
                            } else {
                                // the NPC pages' loot lists mostly cover named mobs, so this adds a source rather than contradicting one
                                v.push(Check {
                                    what: format!("{item} - EQL loot"),
                                    agree: Agree::OtherOnly,
                                    text: format!("Also drops from (EQL wiki NPC pages): {}. The quest names {}.", theirs.iter().take(4).cloned().collect::<Vec<_>>().join(", "), ours.iter().take(3).map(|s| s.as_str()).collect::<Vec<_>>().join(", ")),
                                });
                            }
                        }
                    }
                }
                // --- where an item drops
                if let (Some(item), "collect") = (&st.item, st.kind.as_str()) {
                    // (only real zones - a stray NPC name in the zone field isn't a place to compare)
                    let wiki_kills: Vec<&How> = st.how.iter().filter(|h| h.how == "kill" && !h.detail.as_deref().unwrap_or("").starts_with("from TAKP") && h.zone.as_deref().map(|z| d.zone(z).map(|i| i.min.is_some()).unwrap_or(false) || crate::maps::ZONES.iter().any(|(_, l)| same_zone(l, z))).unwrap_or(false)).collect();
                    let wiki_other = st.how.iter().any(|h| matches!(h.how.as_str(), "buy" | "forage" | "ground" | "craft" | "quest"));
                    match d.takp_drops.get(item) {
                        None => {}
                        Some(None) => {
                            if !wiki_kills.is_empty() || wiki_other {
                                v.push(Check { what: format!("{item} - source"), agree: Agree::WikiOnly, text: format!("{item} isn't an item in classic EverQuest - EQL-only, so only the EQL wiki covers it.") });
                            }
                        }
                        Some(Some(td)) if td.is_empty() => {
                            if !wiki_kills.is_empty() {
                                v.push(Check {
                                    what: format!("{item} - drops"),
                                    agree: Agree::WikiOnly,
                                    text: format!("EQL wiki: drops in {} · TAKP: classic {item} doesn't drop from anything - EQL added this drop.", wiki_kills.iter().filter_map(|h| h.zone.clone()).collect::<Vec<_>>().join(", ")),
                                });
                            }
                        }
                        Some(Some(td)) => {
                            let mut tz: Vec<&String> = td.iter().map(|(z, _)| z).collect();
                            tz.dedup();
                            if wiki_kills.is_empty() {
                                if !wiki_other {
                                    v.push(Check {
                                        what: format!("{item} - drops"),
                                        agree: Agree::OtherOnly,
                                        text: format!("The EQL wiki doesn't say where {item} drops. TAKP (classic): {}.", td.iter().take(4).map(|(z, m)| format!("{} in {z}", m.iter().take(3).map(|x| crate::sources::clean_name(x)).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>().join("; ")),
                                    });
                                }
                            } else {
                                let shared: Vec<&&How> = wiki_kills.iter().filter(|h| tz.iter().any(|z| same_zone(z, h.zone.as_deref().unwrap_or("")))).collect();
                                if shared.is_empty() {
                                    v.push(Check {
                                        what: format!("{item} - drops"),
                                        agree: Agree::Differ,
                                        text: format!(
                                            "EQL wiki: {} · TAKP (classic): {}{caveat}.",
                                            wiki_kills.iter().filter_map(|h| h.zone.clone()).collect::<Vec<_>>().join(", "),
                                            tz.iter().take(5).map(|z| z.as_str()).collect::<Vec<_>>().join(", ")
                                        ),
                                    });
                                } else {
                                    // same zone - do they name the same mobs?
                                    let h = shared[0];
                                    let z = h.zone.clone().unwrap_or_default();
                                    let tm: Vec<String> = td.iter().filter(|(tz, _)| same_zone(tz, &z)).flat_map(|(_, m)| m.iter().map(|x| crate::sources::clean_name(x))).collect();
                                    let common: Vec<&String> = h.mobs.iter().filter(|m| tm.iter().any(|t| same_mob(t, m))).collect();
                                    if h.mobs.is_empty() || tm.is_empty() || !common.is_empty() {
                                        v.push(Check { what: format!("{item} - drops"), agree: Agree::Yes, text: format!("EQL wiki and TAKP both have {item} dropping in {z}{}.", if common.is_empty() { String::new() } else { format!(" from {}", common.iter().take(3).map(|s| s.as_str()).collect::<Vec<_>>().join(", ")) }) });
                                    } else {
                                        v.push(Check {
                                            what: format!("{item} - drops"),
                                            agree: Agree::Differ,
                                            text: format!(
                                                "Both say {z}, but different mobs. EQL wiki: {} · TAKP: {}.",
                                                h.mobs.iter().take(3).cloned().collect::<Vec<_>>().join(", "),
                                                tm.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
                                            ),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                if !v.is_empty() {
                    out.insert(step_id(&q.id, si, ti), v);
                }
            }
        }
    }
    out
}

/// (agree, differ, wiki only, other only) for a whole quest
pub fn check_counts(d: &Data, q: &Quest) -> [usize; 4] {
    let mut c = [0; 4];
    for (si, s) in q.stages.iter().enumerate() {
        for ti in 0..s.steps.len() {
            for k in d.checks.get(&step_id(&q.id, si, ti)).into_iter().flatten() {
                c[match k.agree {
                    Agree::Yes => 0,
                    Agree::Differ => 1,
                    Agree::WikiOnly => 2,
                    Agree::OtherOnly => 3,
                }] += 1;
            }
        }
    }
    c
}

/// Tell the source menus what every name is and every exact page we know for it,
/// so a click from anywhere (map, zone panel, drop rates...) opens the right page.
pub fn register_sources(d: &Data) {
    use crate::sources::{register, Ent};
    for (name, ids) in &d.item_ids {
        if let Some((id, _)) = ids.first() {
            crate::sources::register_item_id(name, *id);
        }
    }
    for (name, it) in &crate::tradeskills::data().items {
        if let Some(id) = it.id {
            crate::sources::register_item_id(name, id);
        }
    }
    for (name, id) in &d.zam_ids {
        crate::sources::register_zam_id(name, *id);
    }
    for q in &d.quests {
        for s in &q.stages {
            for st in &s.steps {
                let l = &st.links;
                if let Some(n) = &st.npc {
                    register(n, Ent::Npc, l);
                }
                if let Some(i) = &st.item {
                    register(i, Ent::Item, l);
                }
                if let Some(r) = &st.reward {
                    register(r, Ent::Item, l);
                }
                for t in &st.targets {
                    register(&t.name, Ent::Npc, l);
                }
                for h in &st.how {
                    for m in &h.mobs {
                        register(m, Ent::Npc, l);
                    }
                    if let Some(n) = &h.npc {
                        register(n, Ent::Npc, l);
                    }
                }
            }
        }
    }
    // then any other entity the links name (NPCs only mentioned in the text, rewards...) -
    // after the typed pass, so an NPC with only a wiki link isn't taken for an item
    for q in &d.quests {
        for s in &q.stages {
            for st in &s.steps {
                let l = &st.links;
                for (lab, _) in l {
                    if let Some(i) = lab.rfind(" (") {
                        let name = &lab[..i];
                        let k = crate::sources::kind_of(name).unwrap_or_else(|| {
                            let urls: Vec<String> = l.iter().filter(|(x, _)| x.starts_with(name)).map(|(_, u)| u.to_lowercase()).collect();
                            if urls.iter().any(|u| u.contains("/db/npc") || u.contains("npc.php")) { Ent::Npc } else { Ent::Item }
                        });
                        register(name, k, l);
                    }
                }
            }
        }
    }
    for sp in d.spawns.values() {
        if !sp.url.is_empty() {
            register(&sp.name, Ent::Npc, &[(format!("{} (TAKP)", sp.name), sp.url.clone())]);
        }
    }
}

/// What a step is, to find it again if steps move: kind + item / npc / reward, or its text.
pub fn step_fp(s: &Step) -> String {
    if s.item.is_some() || s.npc.is_some() || s.reward.is_some() {
        format!("{}|{}|{}|{}", s.kind, s.item.as_deref().unwrap_or(""), s.npc.as_deref().unwrap_or(""), s.reward.as_deref().unwrap_or(""))
    } else {
        format!("{}|{}", s.kind, s.text)
    }
}

pub fn step_id(q: &str, si: usize, ti: usize) -> String {
    format!("q:{q}:{si}:{ti}")
}

impl Data {
    pub fn zone(&self, z: &str) -> Option<&ZoneInfo> {
        self.zones.get(z).or_else(|| {
            let zl = z.to_lowercase();
            self.zones
                .iter()
                .find(|(k, _)| k.to_lowercase() == zl || zl.ends_with(&k.to_lowercase()) || k.to_lowercase().ends_with(&zl))
                .or_else(|| self.zones.iter().find(|(k, _)| crate::game::same_zone(k, z)))
                .map(|(_, v)| v)
        })
    }

    pub fn is_kunark(&self, z: &str) -> bool {
        let l = z.to_lowercase();
        l.contains("cabilis") || self.zone(z).map(|i| i.kunark).unwrap_or(false)
    }

    pub fn counts(&self, q: &Quest, p: &Progress) -> (usize, usize) {
        let mut d = 0;
        let mut t = 0;
        for (si, s) in q.stages.iter().enumerate() {
            for ti in 0..s.steps.len() {
                t += 1;
                if p.is_done(&step_id(&q.id, si, ti)) {
                    d += 1;
                }
            }
        }
        (d, t)
    }

    /// Check off steps from what you have (bags/bank scan + loot history):
    /// collected items tick their "collect" steps; holding a stage's reward completes that
    /// stage and every stage before it. Returns (step id, description) of new checks.
    pub fn apply_auto(&self, p: &mut Progress, have: &HashMap<String, (u32, String)>) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mark = |p: &mut Progress, id: String, why: String, desc: String, out: &mut Vec<(String, String)>| {
            let m: &mut Mark = p.marks.entry(id.clone()).or_default();
            if m.blocked {
                return;
            }
            if m.done {
                if m.auto {
                    m.why = why; // keep "in bank" / "in bags" current
                }
                return;
            }
            m.done = true;
            m.auto = true;
            m.why = why;
            out.push((id, desc));
        };
        for q in &self.quests {
            // furthest stage whose reward you hold
            let mut done_upto: Option<(usize, String)> = None;
            for (si, s) in q.stages.iter().enumerate() {
                if let Some(r) = &s.reward {
                    if have.contains_key(&norm(r)) {
                        done_upto = Some((si, r.clone()));
                    }
                }
            }
            if let Some((upto, r)) = &done_upto {
                for si in 0..=*upto {
                    for ti in 0..q.stages[si].steps.len() {
                        let desc = format!("{} - {}", q.name, q.stages[si].steps[ti].text);
                        mark(p, step_id(&q.id, si, ti), format!("you have {r}"), desc, &mut out);
                    }
                }
            }
            // collected items, consumed in order within the quest
            let mut used: HashMap<String, u32> = HashMap::new();
            for (si, s) in q.stages.iter().enumerate() {
                for (ti, st) in s.steps.iter().enumerate() {
                    if st.kind != "collect" {
                        continue;
                    }
                    let Some(item) = &st.item else { continue };
                    let n = norm(item);
                    let need = st.count.unwrap_or(1).max(1);
                    if let Some((c, w)) = have.get(&n) {
                        let u = used.entry(n.clone()).or_insert(0);
                        if *c >= *u + need {
                            *u += need;
                            mark(p, step_id(&q.id, si, ti), w.clone(), format!("{} - {}", q.name, st.text), &mut out);
                        }
                    }
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Leveling route
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct RouteStep {
    pub id: String,
    pub quest: String,
    pub quest_id: String,
    pub stage: String,
    pub kind: String,
    pub text: String,
    pub note: String,
    pub way: Option<(String, String, String)>,
    pub area: Option<String>,
    pub si: usize,
    pub links: Vec<(String, String)>,
    pub way_note: Option<String>,
    pub item: Option<String>,
    pub epic: bool,
    pub kills: Vec<(String, Option<String>)>,
    pub kill_unnamed: bool,
    pub alert: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Stop {
    pub zone: String,
    pub lo: u32,
    pub hi: u32,
    pub zone_range: Option<(u32, u32)>,
    pub errand: bool,
    /// off Kunark - a trip
    pub travel: bool,
    pub steps: Vec<RouteStep>,
}

fn is_city(z: &str) -> bool {
    let l = z.to_lowercase();
    l.contains("cabilis") && !l.contains("sewer")
}

/// Build a 1-55 route from the enabled Kunark quest lines.
/// - each step gets a level from step_levels: its zone (planes 46+), its monsters' levels, and
///   never before the stage it depends on
/// - levels are grouped in 5-level bands; per band: pick up quests in town, hunt each zone once
///   (lowest zones first), then one trip back to town for hand-ins
/// - steps whose items only drop outside Kunark go to an optional stop at the end
/// - epic steps are only added where they fall in a zone the route already visits
pub fn build_route(d: &Data, enabled: &HashSet<String>, _epics: &HashSet<String>, max_level: u32) -> Vec<Stop> {
    struct Item {
        lvl: u32,
        zone: String,
        order: usize,
        step: RouteStep,
    }
    let mk = |q: &Quest, si: usize, ti: usize, st: &Step| RouteStep {
        id: step_id(&q.id, si, ti),
        quest: q.name.clone(),
        quest_id: q.id.clone(),
        stage: q.stages[si].name.clone(),
        kind: st.kind.clone(),
        text: st.text.clone(),
        note: st.note.clone().unwrap_or_default(),
        way: st.way.clone(),
        area: st.area.clone(),
        si,
        links: st.links.clone(),
        way_note: st.way_note.clone(),
        item: st.item.clone(),
        epic: q.kind == "epic",
        kills: st.kill_list(),
        kill_unnamed: st.kill_unnamed(),
        alert: st.warn.clone(),
    };
    let mut items: Vec<Item> = Vec::new();
    let mut order = 0;
    for q in d.quests.iter().filter(|q| enabled.contains(&q.id)) {
        // each step at the level it can be done (its zone, its monsters, planes 46+, after the stage before it)
        let levels = step_levels(d, q);
        let mut last_zone: Option<String> = None;
        for (si, s) in q.stages.iter().enumerate() {
            for (ti, st) in s.steps.iter().enumerate() {
                let lvl = levels[si][ti];
                // steps without a zone happen where the quest last was (class quests: Cabilis)
                let zone = st
                    .zone
                    .clone()
                    .or_else(|| last_zone.clone())
                    .unwrap_or_else(|| if q.kind == "epic" { "Anywhere (zone not listed)".into() } else { "Cabilis".into() });
                last_zone = Some(zone.clone());
                order += 1;
                items.push(Item { lvl: lvl.min(max_level), zone, order, step: mk(q, si, ti, st) });
            }
        }
    }
    // bands of 5 levels: Cabilis pick-ups, then hunting zones (lowest first), then Cabilis hand-ins
    let mut bands: BTreeMap<u32, Vec<Item>> = BTreeMap::new();
    for it in items {
        bands.entry((it.lvl.saturating_sub(1)) / 5).or_default().push(it);
    }
    let mut stops: Vec<Stop> = Vec::new();
    for (b, mut its) in bands {
        let (lo, hi) = (b * 5 + 1, b * 5 + 5);
        its.sort_by_key(|i| i.order);
        let mut pickups: Vec<RouteStep> = Vec::new();
        let mut handins: Vec<RouteStep> = Vec::new();
        // (Kunark first, zone min level, name) -> steps
        let mut hunts: BTreeMap<(bool, u32, String), Vec<RouteStep>> = BTreeMap::new();
        for it in its {
            if is_city(&it.zone) {
                if it.step.kind == "turnin" {
                    handins.push(it.step);
                } else {
                    pickups.push(it.step);
                }
            } else {
                let zmin = d.zone(&it.zone).and_then(|z| z.min).unwrap_or(99);
                let away = !d.is_kunark(&it.zone);
                // merge spellings of the same zone into one stop
                let key = hunts
                    .keys()
                    .find(|k| eql_quest_finder::game::same_zone(&k.2, &it.zone))
                    .cloned()
                    .unwrap_or((away, zmin, it.zone.clone()));
                hunts.entry(key).or_default().push(it.step);
            }
        }
        let town = |name: &str, steps: Vec<RouteStep>| Stop { zone: name.to_string(), lo, hi, zone_range: None, errand: true, travel: false, steps };
        if !pickups.is_empty() {
            stops.push(town("Cabilis", pickups));
        }
        for ((away, _, zone), steps) in hunts {
            stops.push(Stop {
                zone_range: d.zone(&zone).and_then(|z| Some((z.min?, z.max?))),
                zone,
                lo,
                hi,
                errand: false,
                travel: away,
                steps,
            });
        }
        if !handins.is_empty() {
            stops.push(town("Cabilis", handins));
        }
    }
    stops
}

/// Every quest can be on the route now (class quests, Di'Zok rings and all epics).
pub fn route_quests(d: &Data) -> Vec<&Quest> {
    d.quests.iter().collect()
}

pub fn classes(d: &Data) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for q in &d.quests {
        if !v.contains(&q.class) {
            v.push(q.class.clone());
        }
    }
    v
}

pub fn group_by_class(d: &Data, kind_epic: bool) -> BTreeMap<String, Vec<usize>> {
    let mut m: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, q) in d.quests.iter().enumerate() {
        if (q.kind == "epic") == kind_epic {
            m.entry(q.class.clone()).or_default().push(i);
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_and_routes() {
        let d = load();
        assert!(d.quests.len() >= 20);
        assert!(!d.quests.iter().any(|q| q.name.contains("Curscale") || q.name.contains("Marauder") || q.name.contains("Sparring")));
        let enabled: HashSet<String> = route_quests(&d).iter().map(|q| q.id.clone()).collect();
        let r = build_route(&d, &enabled, &HashSet::new(), 55);
        assert!(r.len() > 10, "{}", r.len());
        // levels never go backwards
        assert!(r.windows(2).all(|w| w[0].lo <= w[1].lo || w[1].lo == 0));
        // first stop is low level
        assert!(r[0].lo <= 5);
    }

    #[test]
    fn rewards_complete_earlier_stages() {
        let d = load();
        let mut p = Progress::default();
        let mut have = HashMap::new();
        have.insert(norm("Shackle of Stone"), (1, "in bags".to_string()));
        let got = d.apply_auto(&mut p, &have);
        let q = d.quests.iter().find(|q| q.id == "mnk_shackles").unwrap();
        let stone = q.stages.iter().position(|s| s.reward.as_deref() == Some("Shackle of Stone")).unwrap();
        for si in 0..=stone {
            for ti in 0..q.stages[si].steps.len() {
                assert!(p.is_done(&step_id(&q.id, si, ti)));
            }
        }
        assert!(!p.is_done(&step_id(&q.id, stone + 1, 0)));
        assert!(!got.is_empty());
    }

    #[test]
    fn collected_items_tick() {
        let d = load();
        let mut p = Progress::default();
        let mut have = HashMap::new();
        have.insert(norm("Sarnak Hatchling Brain"), (4, "looted".to_string()));
        d.apply_auto(&mut p, &have);
        let q = d.quests.iter().find(|q| q.id == "nec_skullcaps").unwrap();
        let ti = q.stages[0].steps.iter().position(|s| s.item.as_deref() == Some("Sarnak Hatchling Brain")).unwrap();
        assert!(p.is_done(&step_id(&q.id, 0, ti)));
    }
}

#[cfg(test)]
mod audit {
    /// cargo test audit_names -- --ignored --nocapture
    #[test]
    #[ignore]
    fn audit_names() {
        let d = super::load();
        let bad = regex::Regex::new(r"[\[\]{}|<>#_*%]|\(NPC\)|\(item\)|&\w+;|\s{2,}|[:;,]$|^\W").unwrap();
        let mut all: Vec<(String, &str)> = Vec::new();
        for q in &d.quests {
            for s in &q.stages {
                for st in &s.steps {
                    st.npc.iter().for_each(|n| all.push((n.clone(), "npc")));
                    st.item.iter().for_each(|n| all.push((n.clone(), "item")));
                    st.targets.iter().for_each(|t| all.push((t.name.clone(), "target")));
                    for h in &st.how {
                        h.mobs.iter().for_each(|m| all.push((m.clone(), "mob")));
                        h.npc.iter().for_each(|m| all.push((m.clone(), "vendor")));
                    }
                }
            }
        }
        all.sort();
        all.dedup();
        let mut n_exact = [0usize; crate::sources::SOURCES.len()];
        for (n, k) in &all {
            if bad.is_match(n) {
                println!("ARTIFACT {k}: {n}");
            }
            let kind = if *k == "item" { crate::sources::Ent::Item } else { crate::sources::Ent::Npc };
            if crate::sources::guess_kind(n, &[]) != kind {
                println!("KIND? {k}: {n} -> {:?}", crate::sources::guess_kind(n, &[]));
            }
            for (i, src) in crate::sources::SOURCES.iter().enumerate() {
                if crate::sources::url_for(src, n, kind, &[]).1 {
                    n_exact[i] += 1;
                }
            }
        }
        println!("{} names; exact pages per source {:?}", all.len(), n_exact);
    }
}

#[cfg(test)]
mod audit2 {
    #[test]
    #[ignore]
    fn audit_checks() {
        let d = super::load();
        for q in &d.quests {
            println!("{:45} {:?}", q.name, super::check_counts(&d, q));
        }
        let mut n = 0;
        for v in d.checks.values() {
            for c in v {
                if c.agree == super::Agree::Differ && n < 25 {
                    n += 1;
                    println!("DIFF {}: {}", c.what, c.text);
                }
            }
        }
    }
}

/// Fewer than half the steps the wiki page lists: (steps here, lines on the page)
pub fn looks_thin(q: &Quest) -> Option<(usize, usize)> {
    let n: usize = q.stages.iter().map(|s| s.steps.len()).sum();
    (q.page_lines >= 8 && (n as f64) < q.page_lines as f64 * 0.5).then_some((n, q.page_lines))
}

#[cfg(test)]
mod level_tests {
    use super::*;
    #[test]
    fn epic_levels_per_step() {
        let d = load();
        let q = d.quests.iter().find(|q| q.id == "epic_magician").unwrap();
        let lv = step_levels(&d, q);
        // Kithicor pages aren't 46+, Plane of Sky steps are
        let first: u32 = lv.iter().flatten().copied().min().unwrap();
        assert!(first < 46, "first step at {first}");
        for (si, s) in q.stages.iter().enumerate() {
            for (ti, st) in s.steps.iter().enumerate() {
                if st.zone.as_deref() == Some("Plane of Sky") {
                    assert!(lv[si][ti] >= 46);
                }
            }
        }
        for q in d.quests.iter().filter(|q| q.kind == "epic") {
            let lv = step_levels(&d, q);
            eprintln!("{}: starts {:?}, {}", q.name, q.min_level, lv.iter().map(|s| format!("{:?}", s)).collect::<Vec<_>>().join(" "));
        }
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Xref {
    /// (npc, zone) from the loot list on each EQL wiki NPC page
    #[serde(default)]
    pub npcs: Vec<(String, String)>,
    #[serde(default)]
    pub quests: Vec<String>,
    #[serde(default)]
    pub page: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct TakpSrc {
    /// (zone, merchants)
    #[serde(default)]
    pub sold: Vec<(String, Vec<String>)>,
    /// (npc, zone, what you give)
    #[serde(default)]
    pub reward: Vec<(String, String, String)>,
}

/// "A Goblin Penkeeper" / "goblin penkeeper" / "an_goblin" -> "goblin penkeeper"
pub fn npc_key(n: &str) -> String {
    let l = n.trim().to_lowercase().replace(['’', '`'], "'").replace('_', " ");
    let l = l.strip_prefix("a ").or_else(|| l.strip_prefix("an ")).or_else(|| l.strip_prefix("the ")).unwrap_or(&l).to_string();
    l.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Give every step and every kill/drop source a /way when the EQL wiki (or else TAKP) knows where
/// that NPC or mob is. A wiki location replaces a TAKP one (EQL moved some spawns).
fn fill_ways(d: &mut Data) {
    d.npc_keys = d.npc_locs.keys().map(|k| (npc_key(k), k.clone())).collect();
    let mut steps: Vec<(usize, usize, usize)> = Vec::new();
    for (qi, q) in d.quests.iter().enumerate() {
        for (si, s) in q.stages.iter().enumerate() {
            for ti in 0..s.steps.len() {
                steps.push((qi, si, ti));
            }
        }
    }
    for (qi, si, ti) in steps {
        // a step with no zone: the NPC's zone (EQL wiki), or the one zone all its sources are in
        if d.quests[qi].stages[si].steps[ti].zone.is_none() {
            let st = &d.quests[qi].stages[si].steps[ti];
            let from_npc = st.npc.as_deref().and_then(|n| d.npc_zone(n)).map(|z| eql_quest_finder::merge_zone(z).0);
            let hz: Vec<&String> = st.how.iter().filter_map(|h| h.zone.as_ref()).collect();
            let from_how = (!hz.is_empty() && hz.iter().all(|z| eql_quest_finder::game::same_zone(z, hz[0])) && st.how.iter().all(|h| h.zone.is_some())).then(|| hz[0].clone());
            if let Some(z) = from_npc.or(from_how) {
                d.quests[qi].stages[si].steps[ti].zone = Some(z);
            }
        }
        let st = &d.quests[qi].stages[si].steps[ti];
        let zone = st.zone.clone();
        let better = |w: &Option<(String, String, String)>| w.as_ref().map(|w| w.2 != "known").unwrap_or(true);
        // the step's own way: the NPC you talk to / hand in to, else the first named target
        let mut new_way = None;
        if better(&st.way) {
            let mut who: Vec<String> = Vec::new();
            if let Some(n) = &st.npc {
                who.push(n.clone());
            }
            if let Some(w) = &st.way {
                who.push(w.0.clone());
            }
            who.extend(st.targets.iter().map(|t| t.name.clone()));
            for n in who {
                if let Some(w) = d.npc_way(&n, zone.as_deref()) {
                    if st.way.is_none() || w.2 == "known" {
                        new_way = Some(w);
                    }
                    break;
                }
            }
        }
        let mut how_ways: Vec<(usize, (String, String, String))> = Vec::new();
        for (hi, h) in st.how.iter().enumerate() {
            if !better(&h.way) {
                continue;
            }
            let hz = h.zone.clone().or(zone.clone());
            let mut cand: Vec<String> = h.mobs.clone();
            if let Some(n) = &h.npc {
                cand.insert(0, n.clone());
            }
            for m in cand {
                if let Some(w) = d.npc_way(&m, hz.as_deref()) {
                    if h.way.is_none() || w.2 == "known" {
                        how_ways.push((hi, w));
                    }
                    break;
                }
            }
        }
        let st = &mut d.quests[qi].stages[si].steps[ti];
        if let Some(w) = new_way {
            st.way = Some(w);
        }
        for (hi, w) in how_ways {
            st.how[hi].way = Some(w);
        }
    }
}

/// Use EverQuest Legends' own item names everywhere ("An Outlander's Head" is "Outlander's Head"
/// in the game), keeping every lookup that knew the old name working under the new one.
fn apply_item_names(d: &mut Data) {
    if d.item_names.is_empty() {
        return;
    }
    let names = d.item_names.clone();
    let fix = |n: &mut Option<String>| {
        if let Some(new) = n.as_ref().and_then(|x| names.get(x)) {
            *n = Some(new.clone());
        }
    };
    for q in &mut d.quests {
        for r in &mut q.rewards {
            if let Some(new) = names.get(r) {
                *r = new.clone();
            }
        }
        for s in &mut q.stages {
            fix(&mut s.reward);
            s.summary = rename_text(&names, &s.summary);
            for st in &mut s.steps {
                fix(&mut st.item);
                fix(&mut st.reward);
                st.text = rename_text(&names, &st.text);
                if let Some(n) = &st.note {
                    st.note = Some(rename_text(&names, n));
                }
            }
        }
    }
    for (old, new) in &names {
        if let Some(v) = d.item_ids.get(old).cloned() {
            d.item_ids.entry(new.clone()).or_insert(v);
        }
        if let Some(v) = d.wiki_icons.get(old).copied() {
            d.wiki_icons.entry(new.clone()).or_insert(v);
        }
        if let Some(v) = d.takp_drops.get(old).cloned() {
            d.takp_drops.entry(new.clone()).or_insert(v);
        }
        if let Some(v) = d.zam_ids.get(old).copied() {
            d.zam_ids.entry(new.clone()).or_insert(v);
        }
        if let Some(v) = d.takp_sources.get(old).cloned() {
            d.takp_sources.entry(new.clone()).or_insert(v);
        }
    }
}

/// Swap old item names in free text for the game's names - only where the game's name is the
/// shorter one ("An Outlander's Head" -> "Outlander's Head"), so "a Cracked Femur" never becomes
/// "a A Cracked Femur".
pub fn rename_text(names: &HashMap<String, String>, s: &str) -> String {
    let mut out = s.to_string();
    for (old, new) in names {
        if new.len() < old.len() && out.contains(old.as_str()) {
            out = out.replace(old.as_str(), new);
        }
    }
    out
}
