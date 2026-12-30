//! Reading EverQuest Legends files: /outputfile inventory dumps and log files.

use regex::Regex;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

pub const DEFAULT_EQ_DIRS: &[&str] = &[
    r"C:\Users\Public\Daybreak Game Company\Installed Games\EverQuest Legends",
    r"C:\Program Files (x86)\Steam\steamapps\common\EverQuest Legends",
    r"C:\Program Files\Steam\steamapps\common\EverQuest Legends",
    r"C:\EverQuest Legends",
    r"D:\EverQuest Legends",
    r"C:\Users\Public\Daybreak Game Company\Installed Games\EverQuest",
];

const IGNORE: &[&str] = &["empty", "currency", "platinum", "gold", "silver", "copper"];

#[derive(Clone, Debug)]
pub struct InvRow {
    pub character: String,
    pub item: String,
    pub location: String,
    pub count: String,
}

pub fn find_eq_dir(given: &str) -> Option<PathBuf> {
    let g = given.trim().trim_matches('"');
    if !g.is_empty() {
        let p = PathBuf::from(g);
        return p.is_dir().then_some(p);
    }
    DEFAULT_EQ_DIRS.iter().map(PathBuf::from).find(|p| p.is_dir())
}

pub fn character_from_filename(path: &Path) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let lower = stem.to_lowercase();
    let cut = lower.find("inventory").unwrap_or(stem.len());
    let base = stem[..cut].trim_end_matches(['-', '_', ' ']);
    let name = base.split('_').next().unwrap_or(base);
    if name.is_empty() { stem.to_string() } else { name.to_string() }
}

pub fn find_inventory_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                    n.contains("inventory") && (n.ends_with(".txt") || n.ends_with(".tab"))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Handles the tab-separated /outputfile inventory format, or a plain list of names.
pub fn parse_inventory_file(path: &Path) -> Vec<InvRow> {
    let bytes = fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.trim().is_empty()).collect();
    let mut rows = Vec::new();
    if lines.is_empty() {
        return rows;
    }
    let character = character_from_filename(path);
    if lines[0].contains('\t') {
        let header: Vec<String> = lines[0].split('\t').map(|h| h.trim().to_lowercase()).collect();
        let has_header = header.iter().any(|h| h == "name");
        let header = if has_header {
            header
        } else {
            ["location", "name", "id", "count", "slots"].iter().map(|s| s.to_string()).collect()
        };
        let idx = |k: &str| header.iter().position(|h| h == k);
        let (ni, li, ci, ii) = (idx("name").unwrap_or(1), idx("location"), idx("count"), idx("id"));
        for l in &lines[if has_header { 1 } else { 0 }..] {
            let parts: Vec<&str> = l.split('\t').collect();
            let Some(name) = parts.get(ni).map(|s| s.trim()) else { continue };
            if name.is_empty() || IGNORE.contains(&name.to_lowercase().as_str()) {
                continue;
            }
            // items that share a name but are different items: tell them apart by item number
            let id: u32 = ii.and_then(|i| parts.get(i)).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
            let name = same_name_variant(name, id).unwrap_or_else(|| name.to_string());
            rows.push(InvRow {
                character: character.clone(),
                item: name,
                location: li.and_then(|i| parts.get(i)).map(|s| s.trim().to_string()).unwrap_or_default(),
                count: ci.and_then(|i| parts.get(i)).map(|s| s.trim().to_string()).unwrap_or_else(|| "1".into()),
            });
        }
    } else {
        for l in lines {
            let name = l.trim();
            if !IGNORE.contains(&name.to_lowercase().as_str()) {
                rows.push(InvRow { character: character.clone(), item: name.into(), location: String::new(), count: "1".into() });
            }
        }
    }
    rows
}

/// Folders to look in for eqlog_*.txt: the Logs folder you chose (or that folder's
/// own "Logs" subfolder), otherwise <EverQuest Legends folder>\Logs and the folder itself.
pub fn log_dirs(eq_dir: Option<&Path>, log_dir: &str) -> Vec<PathBuf> {
    let mut v = Vec::new();
    let l = log_dir.trim().trim_matches('"');
    if !l.is_empty() {
        let p = PathBuf::from(l);
        v.push(p.join("Logs"));
        v.push(p);
    }
    if let Some(d) = eq_dir {
        v.push(d.join("Logs"));
        v.push(d.to_path_buf());
    }
    v.retain(|p| p.is_dir());
    v.dedup();
    v
}

pub fn newest_logs(dirs: &[PathBuf], character: &str) -> Vec<PathBuf> {
    let ch = character.trim().to_lowercase();
    let mut logs: Vec<(SystemTime, PathBuf)> = Vec::new();
    for dir in dirs {
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.filter_map(|e| e.ok()) {
                let p = e.path();
                let Some(n) = p.file_name().and_then(|n| n.to_str()).map(|n| n.to_lowercase()) else { continue };
                let ok = n.starts_with("eqlog_") && n.ends_with(".txt") && (ch.is_empty() || n.starts_with(&format!("eqlog_{ch}_")));
                if ok && !logs.iter().any(|(_, q)| *q == p) {
                    logs.push((e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), p));
                }
            }
        }
    }
    logs.sort_by(|a, b| b.0.cmp(&a.0));
    logs.into_iter().map(|x| x.1).collect()
}

fn acquire_patterns() -> &'static [Regex] {
    static P: OnceLock<Vec<Regex>> = OnceLock::new();
    P.get_or_init(|| {
        [
            r"(?i)You (?:have )?looted (?:an? |the |\d+ )?(?P<item>.+?) from .+? and stored (?:it|them) in (?:your |the )?.+?\.?\s*-*$",
            // --You have looted a Gnoll Fang from a gnoll's corpse.--
            r"--\s*You have looted (?:an? |the |\d+ )?(?P<item>.+?)(?: from .+?)?\.\s*--",
            // EQL Store button: You have looted 3 Bone Chips from a skeleton and stored it in your Tradeskill Depot
            r"(?i)You (?:have )?looted (?:an? |the |\d+ )?(?P<item>.+?) from .+? and stored (?:it|them) in (?:your |the )?.+?\.?\s*-*$",
            // You have looted a Gnoll Fang.
            r"^You (?:have )?looted (?:an? |the |\d+ )?(?P<item>.+?)(?: from .+)?\.?$",
            // foraging: You have scrounged up Pod of Water.
            r"^You (?:have )?scrounged up (?:an? |the |\d+ )?(?P<item>.+?)\.?$",
            // You have fashioned the items together to create something new: Foo.
            r"create something new: (?P<item>.+?)\.?$",
            // Captain Tillin gives you a Bar.  /  --X has given you a Bar.--
            r"(?:has given you|gives you) (?:an? |the |\d+ )?(?P<item>[^.]+?)\.\s*-*$",
            // You receive a Baz from Someone.
            r"^You receive (?:an? |the )(?P<item>.+?) from .+\.$",
            // Loot sent straight to storage with the loot window's Store button
            // (exact EQL wording unknown - these cover the likely phrasings):
            //   You stored a Gnoll Fang in your Dragon's Hoard.
            //   --You have sent 3 Bone Chips to your Tradeskill Depot.--
            r"(?i)(?:stored|deposited|sent|placed|added|moved) (?:an? |the |\d+ )?(?P<item>.+?) (?:in|into|to) (?:your |the )?(?:personal )?(?:dragon'?s hoard|tradeskill (?:component )?depot|depot|hoard)",
            //   Gnoll Fang has been stored in your Dragon's Hoard.
            r"(?i)^-*\s*(?:an? |the |\d+ )?(?P<item>[^.]+?) (?:has|have) been (?:stored|deposited|sent|placed|added|moved) (?:in|into|to) (?:your |the )?(?:personal )?(?:dragon'?s hoard|tradeskill (?:component )?depot|depot|hoard)",
        ]
        .iter()
        .map(|p| Regex::new(p).unwrap())
        .collect()
    })
}

/// Item name from a log line, if the line means an item landed in your bags.
pub fn extract_acquired(line: &str) -> Option<String> {
    static TS: OnceLock<Regex> = OnceLock::new();
    static COIN: OnceLock<Regex> = OnceLock::new();
    let ts = TS.get_or_init(|| Regex::new(r"^\[[^\]]+\]\s*").unwrap());
    let coin = COIN.get_or_init(|| Regex::new(r"(?i)\b(platinum|gold|silver|copper)\b").unwrap());
    let body = ts.replace(line.trim(), "");
    for p in acquire_patterns() {
        if let Some(c) = p.captures(&body) {
            let item = c["item"].trim().trim_matches('-').trim().to_string();
            if !item.is_empty() && !IGNORE.contains(&item.to_lowercase().as_str()) && !coin.is_match(&item) {
                return Some(item);
            }
        }
    }
    None
}

pub fn singular_candidates(name: &str) -> Vec<String> {
    let mut out = vec![name.to_string()];
    if let Some(s) = name.strip_suffix("ies") {
        out.push(format!("{s}y"));
    }
    if let Some(s) = name.strip_suffix("es") {
        out.push(s.to_string());
    }
    if let Some(s) = name.strip_suffix('s') {
        out.push(s.to_string());
    }
    out
}

/// Follows log files from their current end; call `poll` regularly.
pub struct LogTail {
    files: Vec<(PathBuf, u64, String)>,
}

impl LogTail {
    pub fn new() -> Self {
        LogTail { files: Vec::new() }
    }

    pub fn is_following(&self, p: &Path) -> bool {
        self.files.iter().any(|f| f.0 == p)
    }

    pub fn follow(&mut self, p: PathBuf) {
        let len = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        self.files.push((p, len, String::new()));
    }

    pub fn count(&self) -> usize {
        self.files.len()
    }

    /// New complete lines since last poll, with the log file they came from.
    pub fn poll(&mut self) -> Vec<(PathBuf, String)> {
        let mut out = Vec::new();
        for (path, pos, partial) in &mut self.files {
            let Ok(meta) = fs::metadata(&*path) else { continue };
            let len = meta.len();
            if len < *pos {
                *pos = 0; // file was replaced/truncated
            }
            if len == *pos {
                continue;
            }
            let Ok(mut f) = fs::File::open(&*path) else { continue };
            if f.seek(SeekFrom::Start(*pos)).is_err() {
                continue;
            }
            let mut buf = Vec::new();
            if f.take(len - *pos).read_to_end(&mut buf).is_err() {
                continue;
            }
            *pos += buf.len() as u64;
            // (a log emptied by the archiver can get a run of zero bytes if the game writes at its old spot)
            partial.push_str(&String::from_utf8_lossy(&buf).replace('\0', ""));
            while let Some(i) = partial.find('\n') {
                let line: String = partial.drain(..=i).collect();
                out.push((path.clone(), line.trim_end_matches(['\r', '\n']).to_string()));
            }
        }
        out
    }
}

impl Default for LogTail {
    fn default() -> Self {
        Self::new()
    }
}

/// "eqlog_Bob_legends.txt" -> "Bob"
pub fn character_from_log(p: &Path) -> String {
    p.file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("eqlog_"))
        .and_then(|s| s.split('_').next())
        .unwrap_or("")
        .to_string()
}

/// A log line that mentions storage but wasn't recognized - shown in the feed
/// (with "Show all loot in feed") so the wording can be added.
pub fn mentions_storage(line: &str) -> bool {
    let l = line.to_lowercase();
    (l.contains("hoard") || l.contains("depot")) && extract_acquired(line).is_none()
}

#[cfg(test)]
mod tests {
    use super::extract_acquired as x;
    #[test]
    fn appended_zone_is_seen_once() {
        use std::io::Write;
        let path = std::env::temp_dir().join(format!("eql-tail-{}-{}.txt", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let mut file = std::fs::File::create_new(&path).unwrap();
        writeln!(file, "You have entered Freeport.").unwrap();
        let mut tail = super::LogTail::new();
        tail.follow(path.clone());
        assert!(tail.poll().is_empty());
        write!(file, "You have entered Burning ").unwrap();
        assert!(tail.poll().is_empty());
        writeln!(file, "Woods.").unwrap();
        let events = tail.poll();
        assert_eq!(events.len(), 1);
        assert_eq!(super::zone_from_line(&events[0].1, "Test").as_deref(), Some("Burning Woods"));
        assert!(tail.poll().is_empty());
        drop(file);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn firiona_is_tomar() {
        assert!(crate::game::same_zone("Firiona Vie", "Tomar's Terrorfields"));
        assert!(crate::game::same_zone("Tomar’s Terrorfields (Firiona Vie)", "firiona"));
        assert!(crate::game::same_zone("Tomar's Terrorfields (difficulty 1) (Awakened)", "Firiona Vie"));
        assert!(crate::game::same_zone("tomarsterrorfield", "Firiona Vie (Tomar’s Terrorfields)"));
        assert!(!crate::game::same_zone("Firiona Vie", "Dreadlands"));
    }

    #[test]
    fn loot_lines() {
        let t = "[Sun Dec 13 18:40:01 2026] ";
        assert_eq!(x(&format!("{t}--You have looted a Gnoll Fang from a gnoll's corpse.--")).as_deref(), Some("Gnoll Fang"));
        assert_eq!(x(&format!("{t}--You have looted a Gnoll Fang from a gnoll's corpse and stored it in your Dragon's Hoard.--")).as_deref(), Some("Gnoll Fang"));
        assert_eq!(x(&format!("{t}You stored a Gnoll Fang in your Dragon's Hoard.")).as_deref(), Some("Gnoll Fang"));
        assert_eq!(x(&format!("{t}--You have sent 3 Bone Chips to your Tradeskill Depot.--")).as_deref(), Some("Bone Chips"));
        assert_eq!(x(&format!("{t}Bone Chips has been added to your Personal Tradeskill Depot.")).as_deref(), Some("Bone Chips"));
        assert_eq!(x(&format!("{t}--Gnoll Fang +2 has been stored in your Dragon's Hoard.--")).as_deref(), Some("Gnoll Fang +2"));
        assert_eq!(x(&format!("{t}You say, 'Hail, Banker'")), None);
        assert_eq!(x(&format!("{t}You have looted 12 platinum from a corpse.")), None);
        assert_eq!(x(&format!("{t}You have scrounged up Pod of Water.")).as_deref(), Some("Pod of Water"));
        assert_eq!(x(&format!("{t}You have scrounged up a Rile's Sand Coin.")).as_deref(), Some("Rile's Sand Coin"));
    }
}

/// "…and stored it in your Tradeskill Depot." -> "Tradeskill Depot"
pub fn stored_location(line: &str) -> Option<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"(?i)\band stored (?:it|them) in (?:your |the )?(?P<loc>.+?)\.?\s*-*\s*$").unwrap());
    r.captures(line.trim())
        .map(|c| {
            c["loc"]
                .trim()
                .split_whitespace()
                .map(|w| {
                    let mut ch = w.chars();
                    match ch.next() {
                        Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|l| !l.is_empty())
}

#[cfg(test)]
mod eql_store_tests {
    use super::{extract_acquired as x, stored_location as loc};
    #[test]
    fn eql_store_wording() {
        let t = "[Sun Dec 13 18:40:01 2026] ";
        for (line, item, place) in [
            ("You have looted 3 Bone Chips from a decaying skeleton and stored it in your Tradeskill Depot", "Bone Chips", "Tradeskill Depot"),
            ("You have looted 3 Bone Chips from a decaying skeleton and stored it in your Tradeskill Depot.", "Bone Chips", "Tradeskill Depot"),
            ("--You have looted 1 Gnoll Fang from a gnoll and stored it in your Dragon's Hoard.--", "Gnoll Fang", "Dragon's Hoard"),
            ("You have looted a Gnoll Fang +2 from Fippy Darkpaw and stored it in your Dragon's Hoard.", "Gnoll Fang +2", "Dragon's Hoard"),
            ("You have looted an Ale from a gnoll brewer and stored it in your Tradeskill Depot.", "Ale", "Tradeskill Depot"),
        ] {
            assert_eq!(x(&format!("{t}{line}")).as_deref(), Some(item), "{line}");
            assert_eq!(loc(&format!("{t}{line}")).as_deref(), Some(place), "{line}");
        }
        assert_eq!(loc(&format!("{t}--You have looted a Gnoll Fang from a gnoll's corpse.--")), None);
        assert_eq!(x(&format!("{t}You have looted a Gnoll Fang from a gnoll's corpse")).as_deref(), Some("Gnoll Fang"));
    }
}

/// "You have looted 3 Bone Chips ..." -> 3 (1 when no number is given)
pub fn looted_count(line: &str) -> u32 {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"(?i)\b(?:looted|sent|stored|gives you|given you) (\d+) ").unwrap());
    r.captures(line).and_then(|c| c[1].parse().ok()).unwrap_or(1)
}

/// A sale to a merchant: (item, quantity, merchant).
/// EQ logs e.g. "You receive 3 gold 4 silver from Merchant Kalin for the Bone Chips(s)."
pub fn extract_sold(line: &str) -> Option<(String, u32, String)> {
    static TS: OnceLock<Regex> = OnceLock::new();
    static PATS: OnceLock<Vec<Regex>> = OnceLock::new();
    let ts = TS.get_or_init(|| Regex::new(r"^\[[^\]]+\]\s*").unwrap());
    let pats = PATS.get_or_init(|| {
        [
            // EQL loot window: You looted a Shattered Choppers from a pygmy's corpse and sold it for free.
            r"(?i)^-*\s*You (?:have )?looted (?:an? |the |(?P<n>\d+) )?(?P<item>.+?) from .+? and (?P<who>sold) (?:it|them) for .+$",
            // You receive 3 gold 4 silver from Merchant Kalin for the Bone Chips(s).
            r"(?i)^-*\s*You (?:receive|received|have received) .+? from (?P<who>.+?) for (?:the |your |a |an )?(?:(?P<n>\d+) )?(?P<item>.+?)(?:\s*\(s\))?\.?\s*-*$",
            // You sold 3 Bone Chips to Merchant Kalin for 4 silver.
            r"(?i)^-*\s*You (?:have )?sold (?:an? |the |(?P<n>\d+) )?(?P<item>.+?) to (?P<who>.+?)(?: for .+)?\.?\s*-*$",
        ]
        .iter()
        .map(|p| Regex::new(p).unwrap())
        .collect()
    });
    let body = ts.replace(line.trim(), "");
    for p in pats {
        if let Some(c) = p.captures(&body) {
            let item = c["item"].trim().trim_end_matches("(s)").trim().to_string();
            if item.is_empty() {
                continue;
            }
            let n = c.name("n").and_then(|m| m.as_str().parse().ok()).unwrap_or(1);
            let who = c["who"].trim();
            let who = if who.eq_ignore_ascii_case("sold") { "the loot window (auto-sell)".to_string() } else { who.to_string() };
            return Some((item, n, who));
        }
    }
    None
}

#[cfg(test)]
mod sell_tests {
    use super::{extract_acquired, extract_sold as s};
    #[test]
    fn sells() {
        let t = "[Sun Dec 13 20:01:00 2026] ";
        assert_eq!(s(&format!("{t}You receive 3 gold 4 silver from Merchant Kalin for the Bone Chips(s).")),
            Some(("Bone Chips".into(), 1, "Merchant Kalin".into())));
        assert_eq!(s(&format!("{t}You receive 1 platinum from Innkeep Gnarg for the Gnoll Fang.")).map(|x| x.0), Some("Gnoll Fang".into()));
        assert_eq!(s(&format!("{t}You receive 12 copper from a merchant for the 4 Bone Chips(s).")).map(|x| (x.0, x.1)), Some(("Bone Chips".into(), 4)));
        assert_eq!(s(&format!("{t}You sold 3 Bone Chips to Merchant Kalin for 4 silver.")).map(|x| (x.0, x.1, x.2)), Some(("Bone Chips".into(), 3, "Merchant Kalin".into())));
        // not sales
        assert_eq!(s(&format!("{t}--You have looted a Gnoll Fang from a gnoll's corpse.--")), None);
        assert_eq!(s(&format!("{t}You receive 5 platinum from the corpse.")), None);
        // a sale is not loot
        assert_eq!(extract_acquired(&format!("{t}You receive 3 gold from Merchant Kalin for the Bone Chips(s).")), None);
    }
}

#[cfg(test)]
mod real_log_tests {
    use super::{extract_acquired as x, extract_sold as sold, stored_location as loc};
    #[test]
    fn eql_real_lines() {
        let a = "[Sun Dec 13 20:09:04 2026] You looted a Jade from a pygmy skulking brute's corpse and stored it in your tradeskill depot";
        assert_eq!(x(a).as_deref(), Some("Jade"));
        assert_eq!(loc(a).as_deref(), Some("Tradeskill Depot"));
        let b = "[Sun Dec 13 20:08:50 2026] --You have looted an Iksar Scaled Gloves +1 from Grachnist the Destroyer's corpse.--";
        assert_eq!(x(b).as_deref(), Some("Iksar Scaled Gloves +1"));
        let c = "[Sun Dec 13 20:08:08 2026] You looted an Intact Pygmy Brute Choppers from a pygmy skulking brute's corpse and sold it for free.";
        assert_eq!(sold(c).map(|s| s.0), Some("Intact Pygmy Brute Choppers".to_string()));
        let d = "[Sun Dec 13 20:10:04 2026] You looted a Silver Amulet +1 from a pygmy skulking brute's corpse and sold it for 1 platinum, 7 gold, 8 silver and 6 copper.";
        assert_eq!(sold(d).map(|s| s.0), Some("Silver Amulet +1".to_string()));
        // coin from a corpse is neither loot nor a sale
        let e = "[Sun Dec 13 20:15:45 2026] You receive 1 gold from the corpse.";
        assert_eq!(x(e), None);
        assert_eq!(sold(e), None);
    }
}

// ---------------------------------------------------------------------------
// Zones
// ---------------------------------------------------------------------------

/// EQL adds a difficulty to some zone names: "Warsliks Woods 2", "Warsliks Woods (3)",
/// "Warsliks Woods - 4", short name "warslikswood_2". 1-4 are difficulties, not other zones.
/// Returns (zone name without it, difficulty).
pub fn split_difficulty(z: &str) -> (String, Option<u8>) {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)^(?P<base>.*?\S)(?:\s*[-_:]\s*|\s+|_)\(?\s*(?:difficulty|diff|tier|level|lvl|d)?\s*(?P<n>[1-4]|iv|iii|ii|i)\s*\)?$").unwrap()
    });
    let t = z.trim();
    if let Some(c) = re.captures(t) {
        let n = match c["n"].to_lowercase().as_str() {
            "1" | "i" => 1,
            "2" | "ii" => 2,
            "3" | "iii" => 3,
            _ => 4,
        };
        // "Plane of Sky I"-style roman numerals only count after a separator other than a space
        let roman = c["n"].chars().all(|ch| ch.is_alphabetic());
        let base = &c["base"];
        let balanced = base.matches('(').count() == base.matches(')').count();
        if balanced && (!roman || t.contains(['(', '-', '_'])) {
            return (c["base"].trim().to_string(), Some(n));
        }
    }
    (t.to_string(), None)
}

/// EQL difficulty tiers: 1 Awakened, 2 Adaptive, 3 Fused, 4 Refined.
pub fn tier_name(d: u8) -> Option<&'static str> {
    match d {
        1 => Some("Awakened"),
        2 => Some("Adaptive"),
        3 => Some("Fused"),
        4 => Some("Refined"),
        _ => None,
    }
}

/// The tier's name: from the zone-in text if it's there, else from the difficulty number.
pub fn zone_tier(raw: &str, diff: Option<u8>) -> Option<String> {
    let l = raw.to_lowercase();
    for t in ["Awakened", "Adaptive", "Fused", "Refined"] {
        if l.contains(&t.to_lowercase()) {
            return Some(t.to_string());
        }
    }
    diff.and_then(tier_name).map(|s| s.to_string())
}

/// Cleaned zone name and its EQL difficulty, e.g. "The Warsliks Woods 2 (Instance)." -> ("The Warsliks Woods", Some(2))
pub fn split_zone(z: &str) -> (String, Option<u8>) {
    let mut s = z.trim().trim_end_matches('.').trim().to_string();
    let mut diff = None;
    for _ in 0..3 {
        let (b, d) = split_difficulty(&s);
        if d.is_some() {
            diff = diff.or(d);
            s = b;
        }
        // drop a trailing "(...)" (instance tags, short names)
        if s.ends_with(')') {
            if let Some(i) = s.rfind('(') {
                s = s[..i].trim().to_string();
                continue;
            }
        }
        // an instance number ("The Field of Bone 58", "Temple of Droga 686") - not part of the name
        let mut cut = false;
        if let Some(i) = s.rfind(' ') {
            let tail = &s[i + 1..];
            if tail.len() >= 2 && tail.chars().all(|c| c.is_ascii_digit()) {
                s = s[..i].trim().to_string();
                cut = true;
            }
        }
        let low = s.to_lowercase();
        for suf in [" - instanced", " - instance", " instanced", " instance", " - solo", " - group", " - raid", " (solo)", " (group)", " (raid)", " solo", " group"] {
            if low.ends_with(suf) {
                s.truncate(s.len() - suf.len());
                s = s.trim().to_string();
                cut = true;
                break;
            }
        }
        if !cut && d.is_none() {
            break;
        }
    }
    let l = s.to_lowercase();
    for pre in ["an instance of ", "instance of ", "a private instance of ", "your instance of "] {
        if l.starts_with(pre) {
            s = s[pre.len()..].trim().to_string();
            break;
        }
    }
    (s, diff)
}

/// "The Warsliks Woods 2 (Instance)." -> "The Warsliks Woods"
pub fn clean_zone(z: &str) -> String {
    split_zone(z).0
}

/// Loose key so "The Warsliks Woods", "Warsliks Wood" and "Warslik's Woods" compare equal.
pub fn zone_key(z: &str) -> String {
    let l = clean_zone(z).to_lowercase();
    let l = l.strip_prefix("the ").unwrap_or(&l).to_string();
    let k: String = l.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    // EQL rebuilt Firiona Vie as Tomar's Terrorfields: one zone, either name
    // (also "Firiona Vie (Tomar's Terrorfields)" and the short name tomarsterrorfield).
    let k = if k == "firiona" || k.starts_with("firionavie") || k.starts_with("tomarsterror") || k.starts_with("tomarsterrorland") {
        "firiona".to_string()
    } else {
        k
    };
    // short and long names of the same zone
    let k = match k.as_str() {
        "eastcabilis" | "westcabilis" | "cabiliseast" | "cabiliswest" => "cabilis",
        "cryptofdalnir" | "dalnir" | "dalnircrypt" => "dalnir",
        "templeofdroga" | "droga" | "dogra" | "drogajail" | "jailofdroga" => "droga",
        "minesofnurga" | "nurga" => "nurga",
        "oldsebilis" | "sebilis" | "ruinsofsebilis" => "sebilis",
        "cityofmist" | "mist" => "cityofmist",
        "kurnstower" | "kurn" | "kurns" => "kurnstower",
        "trakanonsteeth" | "trakanon" => "trakanonsteeth",
        "veeshanspeak" | "vp" => "veeshanspeak",
        "chardokpostrevamp" | "chardok" => "chardok",
        "frontiermountain" | "frontiermountains" | "fm" => "frontiermountains",
        "lakeofillomen" | "loio" | "lakeofillomens" => "lakeofillomen",
        "swampofnohope" | "sonh" => "swampofnohope",
        "fieldofbone" | "fob" => "fieldofbone",
        "warslikswood" | "warslikswoods" | "warsliks" => "warslikswood",
        "emeraldjungle" | "ej" => "emeraldjungle",
        "overthere" | "ot" => "overthere",
        "burningwood" | "burningwoods" | "bw" => "burningwood",
        // classic long names (TAKP, Allakhazam) for the names the EQL wiki uses
        "minesofdroga" => "droga",
        "castleofmistmoore" | "castlemistmoore" | "mistmoorecastle" | "mistmoore" => "mistmoore",
        "permafrostcaverns" | "permafrostkeep" | "permafrost" => "permafrost",
        "ruinsofoldguk" | "lowerguk" | "oldguklower" | "lguk" | "lowergukruins" => "lowerguk",
        "guk" | "upperguk" | "oldgukupper" | "uguk" | "ancestralguk" => "upperguk",
        "southernplainsofkarana" | "southkarana" | "southernkarana" => "southkarana",
        "westernplainsofkarana" | "westkarana" | "westernkarana" => "westkarana",
        "northernplainsofkarana" | "northkarana" | "northernkarana" => "northkarana",
        "easternplainsofkarana" | "eastkarana" | "easternkarana" => "eastkarana",
        "neriak3rdgate" | "neriakthirdgate" | "neriakc" => "neriakthirdgate",
        "neriakcommons" | "neriak2ndgate" | "neriakb" => "neriakcommons",
        "neriakforeignquarter" | "neriaka" => "neriakforeignquarter",
        "northerndesertofro" | "northro" | "northernro" | "nro" => "northro",
        "southerndesertofro" | "southro" | "southernro" | "sro" => "southro",
        "westcommonland" | "westcommonlands" | "westerncommonlands" | "commonlands" => "westcommonlands",
        "eastcommonland" | "eastcommonlands" | "easterncommonlands" => "eastcommonlands",
        "estateofunrest" | "unrest" => "unrest",
        "lavastormmountains" | "lavastorm" => "lavastorm",
        "nektulosforest" | "nektulos" => "nektulos",
        "innothuleswamp" | "innothule" => "innothule",
        "kithicorforest" | "kithicorwoods" | "kithicor" => "kithicor",
        "rathemountains" | "mountainsofrathe" | "rathemtn" => "rathemountains",
        "everfrostpeaks" | "everfrost" => "everfrost",
        "dagnorscauldron" | "cauldron" => "cauldron",
        "highpasshold" | "highpass" => "highpass",
        "clanrunnyeye" | "runnyeye" | "liberatedcitadelofrunnyeye" => "runnyeye",
        "infectedpaw" | "lairofthesplitpaw" | "splitpawlair" | "paw" => "paw",
        "templeofsolusekro" | "soltemple" => "soltemple",
        "solusekseye" | "soldunga" => "solusekseye",
        "nagafenslair" | "soldungb" => "nagafenslair",
        "planeofhate" | "hateplane" => "planeofhate",
        "planeofsky" | "airplane" => "planeofsky",
        "planeoffear" | "fearplane" => "planeoffear",
        "oceanoftears" | "oot" => "oceanoftears",
        "gorgeofkingxorbb" | "beholder" => "beholder",
        "greaterfaydark" | "gfaydark" => "greaterfaydark",
        "lesserfaydark" | "lfaydark" => "lesserfaydark",
        "butcherblockmountains" | "butcherblock" | "butcher" => "butcherblock",
        "steamfontmountains" | "steamfont" => "steamfont",
        "toxxuliaforest" | "toxxulia" | "tox" => "toxxulia",
        "qeynoscatacombs" | "qcat" => "qcat",
        "erudscrossing" | "erudsxing" => "erudsxing",
        "kedgekeep" | "kedge" => "kedge",
        "howlingstones" | "charasis" => "charasis",
        "skyfiremountains" | "skyfire" => "skyfire",
        "timorousdeep" | "timorous" => "timorous",
        "firionavie" | "firiona" => "firiona",
        "karnorscastle" | "karnor" => "karnor",
        other => other,
    }
    .to_string();
    k.strip_suffix('s').map(|x| x.to_string()).unwrap_or(k)
}

pub fn same_zone(a: &str, b: &str) -> bool {
    let (x, y) = (zone_key(a), zone_key(b));
    !x.is_empty() && x == y
}

/// Zone from a log line: "You have entered X." or your own row of a /who
/// ("[21 SHD/BRD/BER] Aylia (Kerran)  ZONE: The Warsliks Woods (warslikswood)").
pub fn zone_from_line(line: &str, me: &str) -> Option<String> {
    let body = line.find("] ").map(|i| &line[i + 2..]).unwrap_or(line);
    let with_diff = |raw: &str| {
        let (z, d) = split_zone(raw);
        // EQL difficulty tiers: "Tomar's Terrorfields 1 (Awakened)", "... 2 (Adaptive)" ...
        let tier = zone_tier(raw, d).map(|t| format!(" ({t})")).unwrap_or_default();
        match d {
            Some(d) => format!("{z} (difficulty {d}){tier}"),
            None => format!("{z}{tier}"),
        }
    };
    if let Some(rest) = body.strip_prefix("You have entered ") {
        let z = clean_zone(rest);
        let l = z.to_lowercase();
        if z.is_empty() || l.starts_with("an area") || l.contains(" area") || l.starts_with("a ") {
            return None;
        }
        return Some(with_diff(rest));
    }
    if !me.is_empty() {
        if let Some(i) = body.find(" ZONE: ") {
            let who = body[..i].trim_start();
            // "[21 SHD/BRD/BER] Aylia (Kerran)" or " AFK [..] Aylia"
            let name_ok = who.split_whitespace().any(|w| w.eq_ignore_ascii_case(me));
            if name_ok {
                let raw = &body[i + 7..];
                // "The Warsliks Woods (warslikswood_2)": the short name can carry the difficulty too
                let mut z = with_diff(raw);
                if !z.contains("difficulty") {
                    if let (Some(a), Some(b)) = (raw.rfind('('), raw.rfind(')')) {
                        if let (_, Some(d)) = split_difficulty(&raw[a + 1..b]) {
                            let tier = zone_tier(raw, Some(d)).map(|t| format!(" ({t})")).unwrap_or_default();
                            z = format!("{} (difficulty {d}){tier}", clean_zone(raw));
                        }
                    }
                }
                if !clean_zone(&z).is_empty() {
                    return Some(z);
                }
            }
        }
    }
    None
}

/// Last zone mentioned in the end of a log (to know where you are when watching starts).
pub fn last_zone_in_log(path: &Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let me = character_from_log(path);
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(2 * 1024 * 1024))).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    text.lines().rev().find_map(|l| zone_from_line(l, &me))
}

#[cfg(test)]
mod zone_tests {
    use super::*;
    #[test]
    fn real_zone_lines() {
        assert_eq!(zone_from_line("[Sun Dec 13 21:38:27 2026] You have entered The Warsliks Woods.", "Aylia").as_deref(), Some("The Warsliks Woods"));
        assert_eq!(
            zone_from_line("[Sun Dec 13 21:39:03 2026] [21 SHD/BRD/BER] Aylia (Kerran)  ZONE: The Warsliks Woods (warslikswood)  ", "Aylia").as_deref(),
            Some("The Warsliks Woods")
        );
        assert_eq!(zone_from_line("[Sun Dec 13 21:39:03 2026] [24 WAR/RNG/DRU] Xzarzh (Iksar) <Landslide> ZONE: The Warsliks Woods (warslikswood)", "Aylia"), None);
        assert_eq!(zone_from_line("[x] You have entered Lake of Ill Omen (Instance).", "").as_deref(), Some("Lake of Ill Omen"));
        assert!(crate::game::same_zone("The Warsliks Woods", "Warsliks Wood"));
        assert!(crate::game::same_zone("Warslik's Woods", "warsliks woods"));
        assert!(crate::game::same_zone("East Cabilis", "Cabilis"));
        assert!(!crate::game::same_zone("Cabilis", "Cabilis Sewers"));
        // real EQL lines (Aylia's log, Dec 14)
        assert_eq!(zone_from_line("[Mon Dec 14 06:48:15 2026] You have entered The Oasis of Marr.", "Aylia").as_deref(), Some("The Oasis of Marr"));
        assert_eq!(
            zone_from_line("[Mon Dec 14 06:09:03 2026] You have entered Tomar's Terrorfields 1 (Awakened).", "Aylia").as_deref(),
            Some("Tomar's Terrorfields (difficulty 1) (Awakened)")
        );
        assert_eq!(
            zone_from_line("[Mon Dec 14 06:40:39 2026] You have entered The Oasis of Marr 1 (Awakened).", "Aylia").as_deref(),
            Some("The Oasis of Marr (difficulty 1) (Awakened)")
        );
        assert_eq!(split_zone("The Oasis of Marr (difficulty 1) (Awakened)"), ("The Oasis of Marr".to_string(), Some(1)));
        assert!(crate::game::same_zone("The Oasis of Marr 1 (Awakened)", "Oasis of Marr"));
        assert_eq!(zone_from_line("[x] You have entered Lake of Ill Omen 2 (Adaptive).", "").as_deref(), Some("Lake of Ill Omen (difficulty 2) (Adaptive)"));
        assert_eq!(zone_from_line("[x] You have entered Swamp of No Hope 3 (Fused).", "").as_deref(), Some("Swamp of No Hope (difficulty 3) (Fused)"));
        assert_eq!(zone_from_line("[x] You have entered The Field of Bone 58.", "").as_deref(), Some("The Field of Bone"));
        assert_eq!(zone_from_line("[x] You have entered Chardok - Solo.", "").as_deref(), Some("Chardok"));
        assert_eq!(zone_from_line("[x] You have entered Chardok - Group 12.", "").as_deref(), Some("Chardok"));
        assert_eq!(zone_from_line("[x] You have entered The Temple of Droga - Raid (Awakened).", "").as_deref(), Some("The Temple of Droga (Awakened)"));
        assert_eq!(zone_from_line("[x] You have entered The Temple of Droga 686 (Awakened).", "").as_deref(), Some("The Temple of Droga (Awakened)"));
        assert_eq!(zone_from_line("[x] You have entered Field of Bone 4 (Refined).", "").as_deref(), Some("Field of Bone (difficulty 4) (Refined)"));
        assert_eq!(zone_tier("Kurn's Tower 4", Some(4)).as_deref(), Some("Refined"));
        assert!(crate::game::same_zone("Lake of Ill Omen 3 (Fused)", "Lake of Ill Omen"));
        assert_eq!(zone_from_line("[x] Player Aylia creating instance The Oasis of Marr 29.", "Aylia"), None);
        assert!(crate::game::same_zone("Dalnir", "Crypt of Dalnir"));
        assert!(crate::game::same_zone("Droga", "The Temple of Droga"));
        assert!(crate::game::same_zone("Mines of Nurga", "Nurga"));
        assert!(!crate::game::same_zone("Droga", "Nurga"));
        // EQL difficulty suffixes are the same zone
        assert_eq!(split_zone("The Warsliks Woods 2"), ("The Warsliks Woods".to_string(), Some(2)));
        assert_eq!(split_zone("Lake of Ill Omen (3)."), ("Lake of Ill Omen".to_string(), Some(3)));
        assert_eq!(split_zone("Swamp of No Hope - 4 (Instance)"), ("Swamp of No Hope".to_string(), Some(4)));
        assert_eq!(split_zone("Kurn's Tower"), ("Kurn's Tower".to_string(), None));
        assert!(crate::game::same_zone("The Warsliks Woods 2", "Warsliks Wood"));
        assert!(crate::game::same_zone("Field of Bone 1", "The Field of Bone"));
        assert_eq!(zone_from_line("[x] You have entered The Warsliks Woods 2.", "").as_deref(), Some("The Warsliks Woods (difficulty 2) (Adaptive)"));
        assert_eq!(
            zone_from_line("[x] [21 SHD/BRD/BER] Aylia (Kerran)  ZONE: The Warsliks Woods (warslikswood_3)  ", "Aylia").as_deref(),
            Some("The Warsliks Woods (difficulty 3) (Fused)")
        );
    }
}

/// The six Scrolls of Vok Na Zov (Greenmist / Whistling Fists) and the orc Oracle Scroll are all
/// called "Illegible Scroll" in game. Their item numbers tell them apart.
pub const VOK_NA_ZOV: [(u32, &str); 6] = [(12715, "I"), (12716, "II"), (12717, "III"), (12718, "IV"), (12719, "V"), (12720, "VI")];

/// The four Broken Seals (Claw of the Spiritual Elder, tier 6) are all "Broken Seal" in game;
/// the lore text (and item number) says chipped, cracked, splintered or damaged.
pub const BROKEN_SEALS: [(u32, &str); 4] = [(48069, "Chipped"), (48070, "Cracked"), (48071, "Splintered"), (48072, "Damaged")];

/// A set of different items that share one in-game name.
pub struct SameName {
    /// the in-game name
    pub base: &'static str,
    /// put before the tag in the app's name: "Illegible Scroll (Vok Na Zov IV)", "Broken Seal (Chipped)"
    pub tag_prefix: &'static str,
    pub list: &'static [(u32, &'static str)],
    pub title: &'static str,
    pub hover: &'static str,
}

impl SameName {
    pub fn app_name(&self, tag: &str) -> String {
        format!("{} ({}{})", self.base, self.tag_prefix, tag)
    }
}

pub const SAME_NAME: [SameName; 2] = [
    SameName {
        base: "Illegible Scroll",
        tag_prefix: "Vok Na Zov ",
        list: &VOK_NA_ZOV,
        title: "📜 Scrolls of Vok Na Zov:",
        hover: "I: failed crypt raider (Kaesora)\nII, III, IV: Spectral Courier (City of Mist)\nV: a dark librarian (Mistmoore, room 19)\nVI: a dark ass`t librarian (Mistmoore, room 23)\n\nThey all look like \"Illegible Scroll\" in game; the app tells them apart by item number from /outputfile inventory. They're Lore, so you can hold only one of each.",
    },
    SameName {
        base: "Broken Seal",
        tag_prefix: "",
        list: &BROKEN_SEALS,
        title: "🔰 Broken Seals:",
        hover: "Any of the rare spawns in City of Mist can drop any of the four.\n\nThey all look like \"Broken Seal\" in game (the lore text says chipped, cracked, splintered or damaged); the app tells them apart by item number from /outputfile inventory. They're Lore, so you can hold only one of each.",
    },
];

/// The set an item belongs to, by its in-game name or the app's name for one of them.
pub fn same_name_set(name: &str) -> Option<&'static SameName> {
    let n = name.trim();
    SAME_NAME.iter().find(|s| n.len() >= s.base.len() && n[..s.base.len()].eq_ignore_ascii_case(s.base) && (n.len() == s.base.len() || n[s.base.len()..].starts_with(" (")))
}

/// The in-game name of an app name like "Broken Seal (Chipped)".
pub fn game_name(name: &str) -> String {
    match same_name_set(name) {
        Some(s) => s.base.to_string(),
        None => name.to_string(),
    }
}

pub fn same_name_variant(name: &str, id: u32) -> Option<String> {
    if id == 0 {
        return None;
    }
    let s = SAME_NAME.iter().find(|s| name.trim().eq_ignore_ascii_case(s.base))?;
    if let Some((_, n)) = s.list.iter().find(|(i, _)| *i == id) {
        return Some(s.app_name(n));
    }
    (s.base == "Illegible Scroll" && id == 13225).then(|| "Illegible Scroll (Oracle Scroll)".to_string())
}

#[cfg(test)]
mod same_name_tests {
    use super::*;
    #[test]
    fn broken_seals_by_number() {
        assert_eq!(same_name_variant("Broken Seal", 48069).as_deref(), Some("Broken Seal (Chipped)"));
        assert_eq!(same_name_variant("Broken Seal", 48071).as_deref(), Some("Broken Seal (Splintered)"));
        assert_eq!(same_name_variant("Broken Seal", 48072).as_deref(), Some("Broken Seal (Damaged)"));
        assert_eq!(same_name_variant("Illegible Scroll", 12719).as_deref(), Some("Illegible Scroll (Vok Na Zov V)"));
        assert_eq!(same_name_variant("Broken Seal", 12719), None);
        assert_eq!(game_name("Broken Seal (Cracked)"), "Broken Seal");
        assert_eq!(game_name("Illegible Scroll (Vok Na Zov II)"), "Illegible Scroll");
        assert_eq!(game_name("Broken Sealant"), "Broken Sealant");
        assert!(same_name_set("broken seal (chipped)").is_some());
    }
}
