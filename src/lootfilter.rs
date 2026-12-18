//! Your loot filter: userdata/LF_<Name>_<server>.ini
//!
//!   #ITEM_ID^FILTER_ID^ICON_ID^ITEM_NAME
//!   27540^4^551^Sarialiyn's Lute
//!
//! EQL doesn't document the filter numbers. From matching a real log against the file:
//!   4 = auto-sell (119 of 121 loots were "...and sold it for")
//!   1 = loot and store (always went to the tradeskill depot / currency)
//!   3 = keep (always kept)
//!   2 = never looted in the log - most likely "never loot / leave on corpse"

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    Store,
    Never,
    Keep,
    Sell,
    Other(u8),
}

impl Rule {
    pub fn from_id(n: u8) -> Rule {
        match n {
            1 => Rule::Store,
            2 => Rule::Never,
            3 => Rule::Keep,
            4 => Rule::Sell,
            x => Rule::Other(x),
        }
    }
    pub fn label(self) -> String {
        match self {
            Rule::Store => "loot & store".into(),
            Rule::Never => "never loot (probably)".into(),
            Rule::Keep => "keep".into(),
            Rule::Sell => "auto-sell".into(),
            Rule::Other(x) => format!("filter #{x}"),
        }
    }
    /// Would this rule cost you a quest item?
    pub fn loses_item(self) -> bool {
        matches!(self, Rule::Sell | Rule::Never)
    }
}

/// One line of a loot filter file, exactly as the game wrote it.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: u32,
    pub filter: u8,
    pub icon: u32,
    pub name: String,
}

/// Name for the merge file we write (never picked up as your own filter).
pub const MERGE_NAME: &str = "QuestItems";

pub fn entries(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.trim_end_matches('\r').split('^').collect();
            if p.len() < 4 {
                return None;
            }
            Some(Entry { id: p[0].trim().parse().ok()?, filter: p[1].trim().parse().ok()?, icon: p[2].trim().parse().ok()?, name: p[3].trim().to_string() })
        })
        .collect()
}

/// The file the game reads: same header and \r\n line ends as its own.
pub fn render(lines: &[Entry]) -> String {
    let mut s = String::from("#ITEM_ID^FILTER_ID^ICON_ID^ITEM_NAME\r\n");
    for e in lines {
        s.push_str(&format!("{}^{}^{}^{}\r\n", e.id, e.filter, e.icon, e.name));
    }
    s
}

/// "LF_Aylia_freeport.ini" -> "freeport"
pub fn server_of(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().to_string();
    stem.rsplit_once('_').map(|(_, s)| s.to_string()).filter(|s| !s.is_empty())
}

#[derive(Default, Clone)]
pub struct Filters {
    /// normalized base name (no +N) -> [(exact name in the file, rule)]
    pub by_item: HashMap<String, Vec<(String, Rule)>>,
    /// every line of the file (id, filter, icon, name)
    pub entries: Vec<Entry>,
    pub path: Option<PathBuf>,
    pub modified: u64,
}

impl Filters {
    pub fn parse(text: &str) -> HashMap<String, Vec<(String, Rule)>> {
        let mut m: HashMap<String, Vec<(String, Rule)>> = HashMap::new();
        for line in text.lines() {
            let p: Vec<&str> = line.trim_end_matches('\r').split('^').collect();
            if p.len() < 4 || !p[0].trim().chars().all(|c| c.is_ascii_digit()) || p[0].trim().is_empty() {
                continue;
            }
            let Ok(id) = p[1].trim().parse::<u8>() else { continue };
            let name = p[3].trim().to_string();
            let key = crate::checklist::norm(&eql_quest_finder::base_name(&name));
            // the six "Illegible Scroll"s are different items: also file each under its own name
            if let Some(v) = p[0].trim().parse::<u32>().ok().and_then(|iid| crate::game::same_name_variant(&name, iid)) {
                m.entry(crate::checklist::norm(&v)).or_default().push((v, Rule::from_id(id)));
            }
            m.entry(key).or_default().push((name, Rule::from_id(id)));
        }
        m
    }

    /// The rules that would lose this item (any tier), e.g. [("Iksar Head +2", Sell)].
    pub fn risky(&self, item: &str) -> Vec<(String, Rule)> {
        let key = crate::checklist::norm(&eql_quest_finder::base_name(item));
        self.by_item.get(&key).map(|v| v.iter().filter(|(_, r)| r.loses_item()).cloned().collect()).unwrap_or_default()
    }

    pub fn rule(&self, item: &str) -> Option<Rule> {
        let key = crate::checklist::norm(&eql_quest_finder::base_name(item));
        self.by_item.get(&key).and_then(|v| v.first().map(|x| x.1))
    }
}

/// LF_*.ini files in <EQ>/userdata, newest first: (path, character, modified secs)
pub fn find_files(eq_dir: &Path) -> Vec<(PathBuf, String, u64)> {
    let mut v = Vec::new();
    let Ok(rd) = std::fs::read_dir(eq_dir.join("userdata")) else { return v };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let l = name.to_lowercase();
        if !l.starts_with("lf_") || !l.ends_with(".ini") || l.starts_with(&format!("lf_{}_", MERGE_NAME.to_lowercase())) {
            continue;
        }
        let character = name[3..].split(['_', '.']).next().unwrap_or("").to_string();
        let m = e.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
        v.push((e.path(), character, crate::factions::secs(m)));
    }
    v.sort_by(|a, b| b.2.cmp(&a.2));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_real_lines() {
        let t = "#ITEM_ID^FILTER_ID^ICON_ID^ITEM_NAME\r\n27540^4^551^Sarialiyn's Lute\r\n1016^2^678^Small Cloth Shirt +1\r\n13041^1^782^Spider Silk\r\n";
        let f = Filters { by_item: Filters::parse(t), ..Default::default() };
        assert_eq!(f.rule("Sarialiyn's Lute"), Some(Rule::Sell));
        assert_eq!(f.risky("Small Cloth Shirt").len(), 1);
        assert_eq!(f.rule("Spider Silk"), Some(Rule::Store));
        assert!(f.risky("Spider Silk").is_empty());
        let e = entries(t);
        assert_eq!(e.len(), 3);
        assert_eq!(e[0], Entry { id: 27540, filter: 4, icon: 551, name: "Sarialiyn's Lute".into() });
        assert_eq!(render(&e[..1]), "#ITEM_ID^FILTER_ID^ICON_ID^ITEM_NAME\r\n27540^4^551^Sarialiyn's Lute\r\n");
        assert_eq!(server_of(Path::new("C:/x/LF_Aylia_freeport.ini")).as_deref(), Some("freeport"));
    }
}
