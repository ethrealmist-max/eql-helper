//! Faction standings from `/outputfile faction` plus live changes from the log.
//!
//! Export format (tab separated, CRLF):
//!   ID  Name  StandingValue  PointsToMax
//!   441 Legion of Cabilis 2000 0

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub struct Faction {
    #[allow(dead_code)]
    pub id: u32,
    pub name: String,
    pub value: i32,
    pub to_max: i32,
}

impl Faction {
    pub fn max(&self) -> i32 {
        self.value + self.to_max
    }
}

pub fn parse(text: &str) -> Vec<Faction> {
    let mut out = Vec::new();
    for line in text.lines() {
        let p: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
        if p.len() < 3 {
            continue;
        }
        let Ok(id) = p[0].trim().parse::<u32>() else { continue }; // skips the header
        let Ok(value) = p[2].trim().parse::<i32>() else { continue };
        let to_max = p.get(3).and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(2000 - value);
        let name = p[1].trim().to_string();
        out.push(Faction { id, name, value, to_max });
    }
    out
}

#[derive(Clone, Debug)]
pub struct FactionFile {
    pub path: PathBuf,
    pub character: String,
    pub modified: SystemTime,
}

/// `<Char>_<server>-...Faction(s).txt` (or any .txt with "faction" in its name) in the EQ folder.
pub fn find_files(dir: &Path) -> Vec<FactionFile> {
    let mut v = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return v };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let l = name.to_lowercase();
        if !l.ends_with(".txt") || !l.contains("faction") {
            continue;
        }
        let Ok(md) = e.metadata() else { continue };
        let character = name.split(['_', '-', '.']).next().unwrap_or("").to_string();
        v.push(FactionFile { path: e.path(), character, modified: md.modified().unwrap_or(SystemTime::UNIX_EPOCH) });
    }
    v.sort_by(|a, b| b.modified.cmp(&a.modified));
    v
}

/// Classic EQ consider bands. The export is your base standing; race/class/deity
/// modifiers can shift what an NPC actually shows by a little.
pub fn con(v: i32) -> (&'static str, usize) {
    match v {
        i32::MIN..=-751 => ("Scowls", 0),
        -750..=-501 => ("Threatening", 1),
        -500..=-101 => ("Dubious", 2),
        -100..=-1 => ("Apprehensive", 3),
        0..=99 => ("Indifferent", 4),
        100..=499 => ("Amiable", 5),
        500..=749 => ("Kindly", 6),
        750..=1099 => ("Warmly", 7),
        _ => ("Ally", 8),
    }
}

/// Points needed to reach the next better band (None at Ally).
pub fn to_next(v: i32) -> Option<(i32, &'static str)> {
    for (t, n) in [(-750, "Threatening"), (-500, "Dubious"), (-100, "Apprehensive"), (0, "Indifferent"), (100, "Amiable"), (500, "Kindly"), (750, "Warmly"), (1100, "Ally")] {
        if v < t {
            return Some((t - v, n));
        }
    }
    None
}

/// Standing needed for a con level. "high amiable" etc. means the upper part of the band.
pub fn threshold(con: &str, high: bool) -> i32 {
    let (lo, hi) = match con.to_lowercase().as_str() {
        "ally" => (1100, 2000),
        "warmly" => (750, 1100),
        "kindly" => (500, 750),
        "amiable" | "amiably" => (100, 500),
        "indifferent" => (0, 100),
        "apprehensive" => (-100, 0),
        "dubious" => (-500, -100),
        _ => (0, 100),
    };
    if high { lo + (hi - lo) * 3 / 5 } else { lo }
}

/// The guild faction behind each Iksar class's quests.
pub fn guild_for(class: &str) -> Option<&'static str> {
    Some(match class {
        "Monk" => "Swift Tails",
        "Necromancer" => "Brood of Kotiz",
        "Shadow Knight" => "Crusaders of Greenmist",
        "Shaman" => "Scaled Mystics",
        "Warrior" | "All Iksar" => "Legion of Cabilis",
        "Di'Zok Rings" => "Brood of Di`Zok",
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Adjusted(i32),
    Better,
    Worse,
    Maxed,
    Bottomed,
}

/// "Your faction standing with X has been adjusted by -5."
/// "Your faction standing with X got better." / "...got worse."
/// "Your faction standing with X could not possibly get any better/worse."
pub fn parse_log(line: &str) -> Option<(String, Hit)> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"Your faction standing with (?P<f>.+?) (?:has been adjusted by (?P<n>-?\d+)|(?P<g>got better|got worse)|could not possibly get any (?P<c>better|worse))\.?\s*$").unwrap()
    });
    let c = re.captures(line)?;
    let f = c.name("f")?.as_str().trim().to_string();
    let hit = if let Some(n) = c.name("n") {
        Hit::Adjusted(n.as_str().parse().ok()?)
    } else if let Some(g) = c.name("g") {
        if g.as_str().ends_with("better") { Hit::Better } else { Hit::Worse }
    } else if c.name("c")?.as_str() == "better" {
        Hit::Maxed
    } else {
        Hit::Bottomed
    };
    Some((f, hit))
}

/// Factions an Iksar cares about, with what they're for.
pub const IKSAR: &[(&str, &str)] = &[
    ("Legion of Cabilis", "Cabilis guards and the warrior guild - Warrior Pikes, Iksar armor quests"),
    ("Cabilis Residents", "Cabilis merchants and townsfolk"),
    ("Crusaders of Greenmist", "Shadow Knight guild - Greenmist / Crusader's Tests"),
    ("Brood of Kotiz", "Necromancer guild - Skullcap quests"),
    ("Swift Tails", "Monk guild - Shackles, Tynnonium, Whistling Fists"),
    ("Scaled Mystics", "Shaman guild - Shaman Skull quests"),
    ("Brood of Di`Zok", "Chardok sarnak - Di'Zok ring quests (Warmly for ring 1, Ally for ring 2)"),
    ("Sarnak Collective", "Kunark enemy"),
    ("Frogloks of Kunark", "Kunark enemy"),
];

/// What we remember between runs, per character: the last export we read and the one before it.
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Snap {
    pub file_secs: u64,
    pub values: HashMap<String, i32>,
    pub prev_secs: u64,
    pub prev: HashMap<String, i32>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Store {
    pub chars: HashMap<String, Snap>,
    #[serde(skip)]
    path: PathBuf,
}

impl Store {
    pub fn load(path: PathBuf) -> Self {
        let mut s: Store = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        s.path = path;
        s
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string(self) {
            let _ = std::fs::write(&self.path, t);
        }
    }
    /// Record a freshly read export. Returns true if it was newer than what we had.
    pub fn observe(&mut self, character: &str, secs: u64, list: &[Faction]) -> bool {
        let snap = self.chars.entry(character.to_lowercase()).or_default();
        if secs <= snap.file_secs {
            return false;
        }
        if !snap.values.is_empty() {
            snap.prev = std::mem::take(&mut snap.values);
            snap.prev_secs = snap.file_secs;
        }
        snap.values = list.iter().map(|f| (f.name.clone(), f.value)).collect();
        snap.file_secs = secs;
        true
    }
    pub fn get(&self, character: &str) -> Option<&Snap> {
        self.chars.get(&character.to_lowercase())
    }
}

pub fn secs(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_export() {
        let t = "ID\tName\tStandingValue\tPointsToMax\r\n441\tLegion of Cabilis\t2000\t0\r\n307\tSarnak Collective\t-1983\t3983\r\n";
        let v = parse(t);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].name, "Legion of Cabilis");
        assert_eq!(v[1].value, -1983);
        assert_eq!(con(2000).0, "Ally");
        assert_eq!(con(975).0, "Warmly");
        assert_eq!(con(-1983).0, "Scowls");
        assert_eq!(to_next(975), Some((125, "Ally")));
    }
    #[test]
    fn parses_log() {
        assert_eq!(parse_log("Your faction standing with Goblins of Cleaving Tooth has been adjusted by -5."), Some(("Goblins of Cleaving Tooth".into(), Hit::Adjusted(-5))));
        assert_eq!(parse_log("Your faction standing with Legion of Cabilis could not possibly get any better."), Some(("Legion of Cabilis".into(), Hit::Maxed)));
        assert_eq!(parse_log("Your faction standing with Swift Tails got better."), Some(("Swift Tails".into(), Hit::Better)));
        assert_eq!(parse_log("You say, 'hail'"), None);
    }
}
