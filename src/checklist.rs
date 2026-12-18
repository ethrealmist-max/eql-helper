//! The EQL Quest Drop Checklist (Greenmist, Monk shackles + Whistling Fists, Epic 1.0,
//! Di'Zok rings), with automatic check-offs from your inventory scans and loot.

use crate::checklist_data as data;
use eql_quest_finder::base_name;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QuestLine {
    Greenmist,
    Monk,
    Epic,
    Rings,
}

impl QuestLine {
    pub const ALL: [QuestLine; 4] = [QuestLine::Greenmist, QuestLine::Monk, QuestLine::Epic, QuestLine::Rings];
    pub fn code(self) -> char {
        match self {
            QuestLine::Greenmist => 'g',
            QuestLine::Monk => 'm',
            QuestLine::Epic => 'e',
            QuestLine::Rings => 'r',
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            QuestLine::Greenmist => "Greenmist",
            QuestLine::Monk => "Monk / Whistling Fists",
            QuestLine::Epic => "Epic 1.0",
            QuestLine::Rings => "Di'Zok Rings",
        }
    }
    pub fn color(self) -> [u8; 3] {
        match self {
            QuestLine::Greenmist => [0xc7, 0x92, 0xea],
            QuestLine::Monk => [0xff, 0xcb, 0x6b],
            QuestLine::Epic => [0x7a, 0xa2, 0xf7],
            QuestLine::Rings => [0xe8, 0xb4, 0xb8],
        }
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub q: QuestLine,
    pub zone: String,
    pub continent: &'static str,
    pub tag: String,
    pub text: String,
    pub note: String,
    pub times: u32,
    pub shared: bool,
    pub id: String,
    /// (label, "/way x, y")
    pub ways: Vec<(String, String)>,
    /// items that must all be in hand; each slot lists acceptable names (normalized)
    pub wants: Vec<Vec<String>>,
    /// how many of the item this entry needs
    pub need: u32,
}

/// Same id scheme as the web checklist (djb2 over UTF-16, base 36).
fn h(s: &str) -> String {
    let mut x: i32 = 5381;
    for c in s.encode_utf16() {
        x = (x << 5).wrapping_add(x).wrapping_add(c as i32);
    }
    let mut n = x as u32 as u64;
    if n == 0 {
        return "0".into();
    }
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    while n > 0 {
        out.push(digits[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

pub fn norm(s: &str) -> String {
    base_name(&s.replace(['’', '‘', '`'], "'"))
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn re(p: &str) -> Regex {
    Regex::new(p).unwrap()
}

/// Work out which item(s) an entry is asking for. Action steps ("Turn in...", "Give...") get none.
fn wants_for(text: &str) -> (Vec<Vec<String>>, u32) {
    static VERB: OnceLock<Regex> = OnceLock::new();
    static LEAD_N: OnceLock<Regex> = OnceLock::new();
    static TRAIL_N: OnceLock<Regex> = OnceLock::new();
    static PAREN: OnceLock<Regex> = OnceLock::new();
    static SKIP_ALIAS: OnceLock<Regex> = OnceLock::new();
    let verb = VERB.get_or_init(|| re(r"^(Turn|Talk|Give|Ask|Find|Get|Buy|Combine|Clear|Complete|Trial|Forge|Charm|Show|Say|Speak|Trigger|Visit|Use|Kill|Hand|Receive|Tell|Fight|Hail|Retrieve|Collect|Accept|Repeat|Zimor|Fill|Pick|Option|Vira|Eldreth|Anson|Faelin|Telin|Xanuusus|Vilnius|Nadia|Kandin|Solomen|Lhranc|Kurron|Brother|Fiery|Zordak|Cleric|Keras|Raving|Priests|Deepwater|Herald|Brood|Final|Torch of Misty|\(No|\d[\d,]* platinum|1000pp)\b"));
    let lead = LEAD_N.get_or_init(|| re(r"^(\d+)\s*×\s*"));
    let trail = TRAIL_N.get_or_init(|| re(r"\s*×\s*(\d[\d,]*)"));
    let paren = PAREN.get_or_init(|| re(r"\s*\(([^()]*)\)\s*$"));
    let skip = SKIP_ALIAS.get_or_init(|| {
        re(r"(?i)^(\d+ of \d+|reward|forage|buy|ground spawn|option|optional|temporary|drop option|alternative|second|level|start|book|item|spawn|smithing|no drop|fi|zan)\b")
    });
    if verb.is_match(text) || text.contains('→') {
        return (Vec::new(), 0);
    }
    let mut t = text.to_string();
    let mut need = 1;
    if let Some(c) = lead.captures(&t) {
        need = c[1].parse().unwrap_or(1);
        t = lead.replace(&t, "").to_string();
    }
    if let Some(c) = trail.captures(&t) {
        need = c[1].replace(',', "").parse().unwrap_or(1);
        t = trail.replace(&t, "").to_string();
    }
    let mut alias: Option<String> = None;
    while let Some(c) = paren.captures(&t) {
        let inner = c[1].trim().to_string();
        if alias.is_none() && !inner.contains(';') && !skip.is_match(&inner) && inner.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
            alias = Some(inner.trim_start_matches("A ").to_string());
        }
        t = paren.replace(&t, "").to_string();
    }
    let t = t.trim();
    if t.is_empty() || t.contains(':') && !t.starts_with("Summoned:") && !t.starts_with("Spell:") {
        return (Vec::new(), 0);
    }
    let parts: Vec<&str> = if t.contains(" + ") {
        t.split(" + ").collect()
    } else if t.matches(", ").count() >= 2 {
        t.split(", ").collect()
    } else {
        vec![t]
    };
    let mut wants: Vec<Vec<String>> = parts.iter().map(|p| vec![norm(p)]).collect();
    if let (Some(a), 1) = (alias, wants.len()) {
        wants[0].push(norm(&a));
        if let Some(stripped) = t.strip_prefix("Summoned: ").or_else(|| t.strip_prefix("Spell: ")) {
            wants[0].push(norm(stripped));
        }
    }
    (wants, need)
}

fn parse_block(raw: &str, q: QuestLine, epic: bool, ways: &HashMap<&str, &[&str]>, conts: &HashMap<&str, &'static str>) -> Vec<Entry> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let mut p: Vec<&str> = line.split('|').collect();
        let c = if epic && !p.is_empty() { p.remove(0) } else { "" };
        if p.len() < 3 {
            continue;
        }
        let (z0, tag, tx0, note) = (p[0], p[1], p[2], p.get(3).copied().unwrap_or(""));
        let mut times = 0;
        let mut shared = false;
        let mut tx = tx0.to_string();
        if let Some(i) = tx.find(" {x") {
            times = tx[i + 3..].chars().next().and_then(|c| c.to_digit(10)).unwrap_or(0);
            let end = tx[i..].find('}').map(|e| i + e + 1).unwrap_or(tx.len());
            tx.replace_range(i..end, "");
        }
        if let Some(i) = tx.find(" {sh}") {
            shared = true;
            tx.replace_range(i..i + 5, "");
        }
        let tx = tx.trim().to_string();
        let zone = data::NORM.iter().find(|(a, _)| *a == z0).map(|(_, b)| b.to_string()).unwrap_or_else(|| z0.to_string());
        let id = format!("{}{}", q.code(), h(&format!("{c}{z0}{tag}{tx0_clean}", tx0_clean = tx)));
        let ways = ways
            .get(format!("{zone}|{tx}").as_str())
            .map(|ws| {
                ws.iter()
                    .filter_map(|w| {
                        let (l, c) = w.split_once('=')?;
                        let coords: Vec<&str> = c.trim_end_matches('!').split(',').map(|s| s.trim()).collect();
                        Some((l.to_string(), format!("/way {}", coords.join(", "))))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let (mut wants, mut need) = wants_for(&tx);
        // "Scroll IV": that exact Scroll of Vok Na Zov (they're all "Illegible Scroll" in game; the inventory tells them apart)
        if let Some(n) = tx.trim().strip_prefix("Scroll ").filter(|n| crate::game::VOK_NA_ZOV.iter().any(|(_, x)| x == n)) {
            wants = vec![vec![norm(&format!("Illegible Scroll (Vok Na Zov {n})"))]];
        }
        if times > 0 {
            need = need.max(times);
        }
        let continent = conts.get(zone.as_str()).copied().unwrap_or("Kunark");
        // Cabilis is a single zone in EQL; keep the side as a hint in the note
        let (zone, side) = eql_quest_finder::merge_zone(&zone);
        let mut note = eql_quest_finder::fix_cabilis(note);
        if let Some(sd) = side {
            note = if note.trim().is_empty() { format!("{sd} of Cabilis") } else { format!("{note} · {sd} of Cabilis") };
        }
        let continent = if zone == "Cabilis" { "Kunark" } else { continent };
        let tx = eql_quest_finder::fix_cabilis(&tx);
        out.push(Entry { q, zone, continent, tag: tag.to_string(), text: tx, note, times, shared, id, ways, wants, need });
    }
    out
}

pub fn entries() -> Vec<Entry> {
    let ways: HashMap<&str, &[&str]> = data::WAYS.iter().map(|(k, v)| (*k, *v)).collect();
    let mut conts: HashMap<&str, &'static str> = HashMap::new();
    for (_, name, zones) in data::CONTINENTS {
        for z in *zones {
            conts.insert(z, name);
        }
    }
    let mut v = parse_block(data::GREEN, QuestLine::Greenmist, false, &ways, &conts);
    v.extend(parse_block(data::MONK, QuestLine::Monk, false, &ways, &conts));
    v.extend(parse_block(data::EPIC, QuestLine::Epic, true, &ways, &conts));
    v.extend(parse_block(data::REGAL, QuestLine::Rings, false, &ways, &conts));
    v
}

pub fn continent_order(c: &str) -> usize {
    ["Kunark", "Antonica", "Faydwer", "Odus", "Luclin", "The Planes", "Supplies"].iter().position(|x| *x == c).unwrap_or(0)
}


/// What a milestone item proves you've finished.
enum Scope {
    /// the whole quest line
    All,
    /// entries of the quest line up to (and including) this position in the line
    UpTo(usize),
    /// every Epic 1.0 entry for this class
    Class(&'static str),
}

/// Final / milestone items: holding one means the steps before it are done.
/// (Greenmist Khukris and Monk Shackles are picked up automatically from their
/// "(reward ...)" entries; these are the ones that aren't listed as entries.)
const MILESTONES: &[(&str, QuestLine, Scope)] = &[
    ("Greenmist", QuestLine::Greenmist, Scope::All),
    ("Whistling Fists", QuestLine::Monk, Scope::All),
    ("Di'Zok Signet of Service", QuestLine::Rings, Scope::UpTo(2)),
    ("Regal Band of Bathezid", QuestLine::Rings, Scope::UpTo(8)),
    ("Spirit Wracked Cord", QuestLine::Rings, Scope::All),
    // Epic 1.0 weapons
    ("Singing Short Sword", QuestLine::Epic, Scope::Class("BRD")),
    ("Kerasian Axe of Ire", QuestLine::Epic, Scope::Class("BER")),
    ("Claw of the Savage Spirit", QuestLine::Epic, Scope::Class("BST")),
    ("Claws of the Savage Spirit", QuestLine::Epic, Scope::Class("BST")),
    ("Water Sprinkler of Nem Ankh", QuestLine::Epic, Scope::Class("CLR")),
    ("Nature Walkers Scimitar", QuestLine::Epic, Scope::Class("DRU")),
    ("Staff of the Serpent", QuestLine::Epic, Scope::Class("ENC")),
    ("Orb of Mastery", QuestLine::Epic, Scope::Class("MAG")),
    ("Celestial Fists", QuestLine::Epic, Scope::Class("MNK")),
    ("Scythe of the Shadowed Soul", QuestLine::Epic, Scope::Class("NEC")),
    ("Fiery Defender", QuestLine::Epic, Scope::Class("PAL")),
    ("Earthcaller", QuestLine::Epic, Scope::Class("RNG")),
    ("Swiftwind", QuestLine::Epic, Scope::Class("RNG")),
    ("Ragebringer", QuestLine::Epic, Scope::Class("ROG")),
    ("Innoruuk's Curse", QuestLine::Epic, Scope::Class("SHD")),
    ("Spear of Fate", QuestLine::Epic, Scope::Class("SHM")),
    ("Jagged Blade of War", QuestLine::Epic, Scope::Class("WAR")),
    ("Staff of the Four", QuestLine::Epic, Scope::Class("WIZ")),
];

// ---------------------------------------------------------------------------
// Progress
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Mark {
    pub done: bool,
    /// checked automatically (from bags / loot)
    #[serde(default)]
    pub auto: bool,
    /// you unchecked it by hand - don't auto-check it again
    #[serde(default)]
    pub blocked: bool,
    #[serde(default)]
    pub why: String,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Progress {
    pub marks: BTreeMap<String, Mark>,
    /// quest step id -> what that step was (step_fp) when it was ticked, so ticks follow
    /// their step when a data update inserts or splits steps
    #[serde(default)]
    pub fps: BTreeMap<String, String>,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl Progress {
    pub fn load(path: PathBuf) -> Self {
        let mut p: Progress = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        p.path = Some(path);
        p
    }

    pub fn save(&self) {
        if let (Some(p), Ok(j)) = (&self.path, serde_json::to_string(self)) {
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, j).is_ok() {
                let _ = std::fs::rename(&tmp, p);
            }
        }
    }

    /// Move quest-step ticks to where their step is now (after steps were inserted, split or reordered).
    /// Returns how many moved or were dropped.
    pub fn rekey(&mut self, d: &crate::quests::Data) -> usize {
        let legacy: BTreeMap<String, String> = serde_json::from_str(include_str!("data/step_fp_legacy.json")).unwrap_or_default();
        let cur_fp = |id: &str| -> Option<String> {
            let mut p = id.strip_prefix("q:")?.rsplitn(3, ':');
            let ti: usize = p.next()?.parse().ok()?;
            let si: usize = p.next()?.parse().ok()?;
            let q = d.quests.iter().find(|q| q.id == p.next().unwrap_or(""))?;
            q.stages.get(si)?.steps.get(ti).map(crate::quests::step_fp)
        };
        let ids: Vec<String> = self.marks.keys().filter(|k| k.starts_with("q:")).cloned().collect();
        let mut moved: Vec<(String, Option<String>)> = Vec::new();
        for id in ids {
            let now = cur_fp(&id);
            let was = self.fps.get(&id).cloned().or_else(|| legacy.get(&id).cloned());
            let Some(was) = was else { continue };
            if now.as_deref() == Some(was.as_str()) {
                continue;
            }
            // find the step it was: same quest, same stage first
            let mut parts = id.strip_prefix("q:").unwrap_or("").rsplitn(3, ':');
            let (_, si, qid) = (parts.next(), parts.next().and_then(|x| x.parse::<usize>().ok()).unwrap_or(0), parts.next().unwrap_or("").to_string());
            let mut to = None;
            if let Some(q) = d.quests.iter().find(|q| q.id == qid) {
                let order: Vec<usize> = std::iter::once(si).chain((0..q.stages.len()).filter(|x| *x != si)).collect();
                'f: for s in order {
                    let Some(st) = q.stages.get(s) else { continue };
                    for (t, step) in st.steps.iter().enumerate() {
                        let nid = crate::quests::step_id(&qid, s, t);
                        if crate::quests::step_fp(step) == was && (!self.marks.contains_key(&nid) || cur_fp(&nid).as_deref() != self.fps.get(&nid).or(legacy.get(&nid)).map(|x| x.as_str())) {
                            to = Some(nid);
                            break 'f;
                        }
                    }
                }
            }
            moved.push((id, to));
        }
        let n = moved.len();
        let mut taken: Vec<(String, Mark)> = Vec::new();
        for (from, to) in &moved {
            if let Some(m) = self.marks.remove(from) {
                if let Some(t) = to {
                    taken.push((t.clone(), m));
                }
            }
            self.fps.remove(from);
        }
        for (t, m) in taken {
            self.marks.insert(t, m);
        }
        // remember what every ticked step is now
        let ids: Vec<String> = self.marks.keys().filter(|k| k.starts_with("q:")).cloned().collect();
        self.fps.retain(|k, _| ids.contains(k));
        for id in ids {
            if let Some(f) = cur_fp(&id) {
                self.fps.insert(id, f);
            }
        }
        if n > 0 {
            self.save();
        }
        n
    }

    pub fn is_done(&self, id: &str) -> bool {
        self.marks.get(id).map(|m| m.done).unwrap_or(false)
    }

    pub fn set_manual(&mut self, id: &str, done: bool) {
        let m = self.marks.entry(id.to_string()).or_default();
        m.done = done;
        m.auto = false;
        m.blocked = !done;
        m.why.clear();
    }

    pub fn reset(&mut self) {
        self.marks.clear();
    }

    /// Check off entries whose items you have (or have looted).
    /// `have`: normalized item name -> (count, where it was seen).
    /// Returns the entries that were newly checked.
    pub fn apply_auto(&mut self, entries: &[Entry], have: &HashMap<String, (u32, String)>) -> Vec<usize> {
        // entries asking for the same single item share the count, in list order
        let mut used: HashMap<String, u32> = HashMap::new();
        let mut newly = Vec::new();
        for (i, e) in entries.iter().enumerate() {
            if e.wants.is_empty() {
                continue;
            }
            let mut ok = true;
            let mut why = String::new();
            for slot in &e.wants {
                let hit = slot.iter().find_map(|n| have.get(n).map(|(c, w)| (n.clone(), *c, w.clone())));
                match hit {
                    Some((n, c, w)) => {
                        let u = used.entry(n).or_insert(0);
                        let need = if e.wants.len() == 1 { e.need } else { 1 };
                        if c >= *u + need {
                            *u += need;
                            why = w;
                        } else {
                            ok = false;
                        }
                    }
                    None => ok = false,
                }
            }
            if !ok {
                continue;
            }
            let m = self.marks.entry(e.id.clone()).or_default();
            if m.blocked || m.done {
                continue;
            }
            m.done = true;
            m.auto = true;
            m.why = why;
            newly.push(i);
        }

        // Milestones: holding a quest's reward/final item completes the steps before it.
        let complete = |targets: Vec<usize>, item: &str, marks: &mut BTreeMap<String, Mark>, newly: &mut Vec<usize>| {
            for j in targets {
                let m = marks.entry(entries[j].id.clone()).or_default();
                if m.blocked || m.done {
                    continue;
                }
                m.done = true;
                m.auto = true;
                m.why = format!("you have {item}");
                newly.push(j);
            }
        };
        let line_of = |q: QuestLine| -> Vec<usize> { (0..entries.len()).filter(|&j| entries[j].q == q).collect() };
        for (name, q, scope) in MILESTONES {
            if !have.contains_key(&norm(name)) {
                continue;
            }
            let line = line_of(*q);
            let targets: Vec<usize> = match scope {
                Scope::All => line,
                Scope::UpTo(n) => line.into_iter().take(n + 1).collect(),
                Scope::Class(c) => line.into_iter().filter(|&j| entries[j].tag == *c).collect(),
            };
            complete(targets, name, &mut self.marks, &mut newly);
        }
        // "(reward; ...)" entries in the Greenmist and Monk chains
        for (i, e) in entries.iter().enumerate() {
            if !matches!(e.q, QuestLine::Greenmist | QuestLine::Monk) || !e.text.contains("(reward") {
                continue;
            }
            let Some(slot) = e.wants.first() else { continue };
            if let Some(n) = slot.iter().find(|n| have.contains_key(*n)) {
                let item = e.text.split(" (").next().unwrap_or(n).to_string();
                let targets: Vec<usize> = (0..=i).filter(|&j| entries[j].q == e.q).collect();
                complete(targets, &item, &mut self.marks, &mut newly);
            }
        }
        newly.sort();
        newly.dedup();
        newly
    }
}

/// Give each line a /way for every NPC or mob it names: the EQL wiki location when the wiki has one,
/// else TAKP's classic spawn point (marked "TAKP" - EQL moved some spawns).
pub fn add_known_ways(entries: &mut [Entry], qd: &crate::quests::Data) {
    use crate::quests::npc_key;
    // the game's own item names
    for e in entries.iter_mut() {
        e.text = crate::quests::rename_text(&qd.item_names, &e.text);
        e.note = crate::quests::rename_text(&qd.item_names, &e.note);
    }
    // every name we could know a spot for
    let mut names: std::collections::HashSet<String> = qd.npc_keys.keys().cloned().collect();
    names.extend(qd.spawns.values().map(|s| npc_key(&s.name)));
    let word = |c: char| c.is_alphanumeric() || c == '\'' || c == '’' || c == '-' || c == '`';
    for e in entries.iter_mut() {
        let hay = format!("{} | {}", e.text, e.note);
        let words: Vec<&str> = hay.split(|c: char| !word(c)).filter(|w| !w.is_empty()).collect();
        let mut found: Vec<String> = Vec::new();
        let mut i = 0;
        while i < words.len() {
            let mut hit = 0;
            for j in (i..words.len().min(i + 6)).rev() {
                let k = npc_key(&words[i..=j].join(" "));
                let k1 = k.strip_suffix('s').unwrap_or(&k).to_string();
                // single generic words ("Goblin") are too vague to place
                if j == i && !words[i].chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                    continue;
                }
                let key = if names.contains(&k) { Some(k) } else if names.contains(&k1) { Some(k1) } else { None };
                if let Some(k) = key {
                    if k.len() >= 5 && !found.contains(&k) {
                        found.push(k);
                    }
                    hit = j - i + 1;
                    break;
                }
            }
            i += hit.max(1);
        }
        for k in found.into_iter().take(4) {
            let Some((name, coords, src)) = qd.npc_way(&k, Some(&e.zone)) else { continue };
            if e.ways.iter().any(|w| npc_key(&w.0).starts_with(&npc_key(&name))) {
                continue;
            }
            // only a place in this line's zone is any use here
            if let Some(z) = qd.npc_zone(&name) {
                if !eql_quest_finder::game::same_zone(z, &e.zone) && src == "known" {
                    continue;
                }
            }
            let label = if src == "takp" { format!("{name} (TAKP)") } else { name };
            e.ways.push((label, format!("/way {coords}")));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_everything() {
        let e = entries();
        assert_eq!(e.len(), 443);
        assert!(e.iter().any(|x| x.q == QuestLine::Rings));
        let ids: std::collections::HashSet<_> = e.iter().map(|x| &x.id).collect();
        assert!(ids.len() > e.len() - 5, "ids mostly unique");
    }

    #[test]
    fn same_ids_as_web_checklist() {
        // djb2 as in the web page: ((x<<5)+x+c)|0 then >>>0 .toString(36)
        assert_eq!(h(""), "45h");
        assert_eq!(h("a"), "3t3a");
    }

    #[test]
    fn item_names() {
        let (w, n) = wants_for("Sarnak Whelp Head (1 of 4)");
        assert_eq!(w, vec![vec!["sarnak whelp head".to_string()]]);
        assert_eq!(n, 1);
        let (w, n) = wants_for("4× Torn Pages of Mastery");
        assert_eq!((w[0][0].as_str(), n), ("torn pages of mastery", 4));
        let (w, _) = wants_for("Frontier Fool’s Gold (Gold Nugget)");
        assert_eq!(w[0], vec!["frontier fool's gold".to_string(), "gold nugget".to_string()]);
        let (w, _) = wants_for("Envy + Woe");
        assert_eq!(w.len(), 2);
        let (w, _) = wants_for("Soul Leech, Dark Sword of Blood");
        assert_eq!(w.len(), 1);
        assert!(wants_for("Turn in Glowing Skull + Squire’s Khukri to Lord Korzin").0.is_empty());
        assert!(wants_for("Give 3 keys to an enslaved iksar").0.is_empty());
        assert!(wants_for("Kandin Firepot: Gnome Sprocket → Green Oil → Staff of Gabstik").0.is_empty());
        let (w, n) = wants_for("Batwing ×3000 (buy)");
        assert_eq!((w[0][0].as_str(), n), ("batwing", 3000));
    }

    #[test]
    fn auto_checks_in_order() {
        let e = entries();
        let mut p = Progress::default();
        let mut have = HashMap::new();
        have.insert(norm("Sarnak Whelp Head"), (3, "bags".to_string()));
        have.insert(norm("Rusty Short Sword"), (1, "bags".to_string()));
        let got = p.apply_auto(&e, &have);
        let heads: Vec<_> = got.iter().map(|&i| &e[i].text).collect();
        assert_eq!(heads.len(), 3, "{heads:?}");
        assert!(heads[0].contains("1 of 4") && heads[2].contains("3 of 4"));
        // a manual uncheck sticks
        let id = e[got[0]].id.clone();
        p.set_manual(&id, false);
        have.insert(norm("Sarnak Whelp Head"), (4, "bags".to_string()));
        let again = p.apply_auto(&e, &have);
        assert!(!p.is_done(&id));
        assert_eq!(again.len(), 1); // only the 4th
    }

    #[test]
    fn milestones_complete_quests() {
        let e = entries();
        let line = |q: QuestLine| e.iter().filter(|x| x.q == q).collect::<Vec<_>>();
        // Knave's Khukri = Greenmist #1 done, #2 not
        let mut p = Progress::default();
        let mut have = HashMap::new();
        have.insert(norm("Knave’s Khukri"), (1, "in bags".to_string()));
        p.apply_auto(&e, &have);
        let g = line(QuestLine::Greenmist);
        let k = g.iter().position(|x| x.text.starts_with("Knave")).unwrap();
        assert!(g[..=k].iter().all(|x| p.is_done(&x.id)));
        assert!(!p.is_done(&g[k + 1].id));
        // Greenmist itself = everything
        have.insert(norm("Greenmist"), (1, "in bags".to_string()));
        p.apply_auto(&e, &have);
        assert!(g.iter().all(|x| p.is_done(&x.id)));
        // Celestial Fists = all Monk epic entries, nothing for other classes
        let mut p = Progress::default();
        let mut have = HashMap::new();
        have.insert(norm("Celestial Fists"), (1, "looted".to_string()));
        p.apply_auto(&e, &have);
        let ep = line(QuestLine::Epic);
        assert!(ep.iter().filter(|x| x.tag == "MNK").all(|x| p.is_done(&x.id)));
        assert!(ep.iter().filter(|x| x.tag != "MNK").all(|x| !p.is_done(&x.id)));
        // Regal Band = first 9 ring steps
        let mut p = Progress::default();
        let mut have = HashMap::new();
        have.insert(norm("Regal Band of Bathezid"), (1, "in bags".to_string()));
        p.apply_auto(&e, &have);
        let r = line(QuestLine::Rings);
        assert!(r[..9].iter().all(|x| p.is_done(&x.id)) && !p.is_done(&r[9].id));
        // a step you unchecked by hand stays unchecked
        let mut p = Progress::default();
        p.set_manual(&g[0].id, false);
        let mut have = HashMap::new();
        have.insert(norm("Greenmist"), (1, "in bags".to_string()));
        p.apply_auto(&e, &have);
        assert!(!p.is_done(&g[0].id) && p.is_done(&g[1].id));
    }
}

#[cfg(test)]
mod rekey_tests {
    use super::*;
    #[test]
    fn ticks_follow_moved_steps() {
        let d = crate::quests::load();
        let mut p = Progress::default();
        let m = |done| Mark { done, ..Default::default() };
        // last release: monk stage 8 step 21 was the Crusader's Coffin, claw stage 6 step 3 the 4 Broken Seals, step 4 Heady Kiola
        p.marks.insert("q:mnk_shackles:8:21".into(), m(true));
        p.marks.insert("q:bst_claw:6:3".into(), m(true));
        p.marks.insert("q:bst_claw:6:4".into(), m(true));
        p.rekey(&d);
        let fp = |id: &str| {
            let v: Vec<&str> = id.split(':').collect();
            let q = d.quests.iter().find(|q| q.id == v[1]).unwrap();
            crate::quests::step_fp(&q.stages[v[2].parse::<usize>().unwrap()].steps[v[3].parse::<usize>().unwrap()])
        };
        let keys: Vec<String> = p.marks.keys().cloned().collect();
        let fps: Vec<String> = keys.iter().map(|k| fp(k)).collect();
        assert!(fps.iter().any(|f| f.contains("Crusader's Coffin")), "{keys:?} {fps:?}");
        assert!(fps.iter().any(|f| f.contains("Heady Kiola")), "{keys:?} {fps:?}");
        assert!(!fps.iter().any(|f| f.contains("Broken Seal")), "{keys:?} {fps:?}");
        assert_eq!(p.marks.len(), 2);
    }
}
