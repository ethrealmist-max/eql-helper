//! In-app "Update quest data": a Rust port of tools/build_quests.py.
//!
//! Pulls the quest pages fresh from the EQL wiki (MediaWiki API), rebuilds every quest the same
//! way the bundled data was built, then carries over the classic-EQ extras (TAKP / Allakhazam
//! links, spawn points, kill targets) from the bundled copy - those sources don't change.
//! The result is saved next to the program as eql_quests_override.json and used from then on.

use crate::checklist_data;
use eql_quest_finder::Fetch;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap, HashSet};

const API: &str = "https://eqlwiki.com/api.php?";

/// The quests and the wiki page each comes from (the epics are added on top). Read from
/// src/data/quest_pages.json - or the newer copy from GitHub, fetched when you update quest data.
pub fn quest_list() -> Vec<(String, String, String, String, String)> {
    let text = remote_text("quest_pages").unwrap_or_else(|| include_str!("data/quest_pages.json").to_string());
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let list: Vec<(String, String, String, String, String)> = v["quests"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|q| Some((q["id"].as_str()?.to_string(), q["name"].as_str()?.to_string(), q["class"].as_str()?.to_string(), q["kind"].as_str()?.to_string(), q["page"].as_str()?.to_string())))
        .collect();
    if list.len() < 5 {
        // a broken download: use the copy built into the app
        let v: Value = serde_json::from_str(include_str!("data/quest_pages.json")).unwrap_or(Value::Null);
        return v["quests"].as_array().into_iter().flatten().filter_map(|q| Some((q["id"].as_str()?.to_string(), q["name"].as_str()?.to_string(), q["class"].as_str()?.to_string(), q["kind"].as_str()?.to_string(), q["page"].as_str()?.to_string()))).collect();
    }
    list
}

/// Extra settings per quest in quest_pages.json: "parent" (shown under that quest, e.g. the Monk
/// robe quests under the Monk epic) and "until" (keep stages up to the one whose name has this).
pub fn quest_meta() -> HashMap<String, (Option<String>, Option<String>)> {
    quest_meta_full().into_iter().filter(|(_, m)| m.0.is_some() || m.1.is_some()).map(|(k, m)| (k, (m.0, m.1))).collect()
}

/// (parent, until, layout) for every quest in quest_pages.json.
pub fn quest_meta_full() -> HashMap<String, (Option<String>, Option<String>, Option<String>)> {
    let text = remote_text("quest_pages").unwrap_or_else(|| include_str!("data/quest_pages.json").to_string());
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    v["quests"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|q| {
            let g = |k: &str| q[k].as_str().map(|s| s.to_string());
            Some((q["id"].as_str()?.to_string(), (g("parent"), g("until"), g("layout"))))
        })
        .collect()
}

/// Apply "parent" and "until" from quest_pages.json.
fn apply_meta(quests: &mut [Value], log: &mut Vec<String>) {
    for (id, (parent, until)) in quest_meta() {
        let Some(q) = quests.iter_mut().find(|q| q["id"] == id.as_str()) else { continue };
        if let Some(p) = parent {
            q["parent"] = json!(p);
        }
        if let Some(u) = until {
            let ul = u.to_lowercase();
            if let Some(stages) = q["stages"].as_array_mut() {
                if let Some(i) = stages.iter().position(|s| s["name"].as_str().unwrap_or("").to_lowercase().contains(&ul) || s["reward"].as_str().unwrap_or("").to_lowercase() == ul) {
                    let cut = stages.len() - i - 1;
                    stages.truncate(i + 1);
                    if cut > 0 {
                        log.push(format!("{}: stopped at {u} ({cut} later stage(s) not needed)", q["name"].as_str().unwrap_or("")));
                    }
                }
            }
        }
    }
}

/// Newer copies of the hand-checked quest files, fetched from GitHub at the start of an update
/// (name -> text). Empty when GitHub couldn't be reached: the copies built into the app are used.
static REMOTE: std::sync::Mutex<Option<HashMap<String, String>>> = std::sync::Mutex::new(None);

fn remote_text(name: &str) -> Option<String> {
    REMOTE.lock().ok()?.as_ref()?.get(name).cloned()
}

/// Fetch the newest quest list and hand-checked fixes from the app's GitHub repository.
/// Returns a line for the update log.
pub fn fetch_remote(http: &dyn Fetch) -> String {
    let base = format!("https://raw.githubusercontent.com/{}/main/src/data", crate::selfupdate::REPO);
    let mut got = HashMap::new();
    for name in ["quest_pages", "quest_fixes"] {
        if let Ok(t) = http.get(&format!("{base}/{name}.json")) {
            // only keep it if it's sound JSON of the right shape
            let ok = serde_json::from_str::<Value>(&t).map(|v| if name == "quest_pages" { v["quests"].as_array().map(|a| a.len() >= 5).unwrap_or(false) } else { v["fixes"].is_array() }).unwrap_or(false);
            if ok {
                got.insert(name.to_string(), t);
            }
        }
    }
    let n = got.len();
    if let Ok(mut r) = REMOTE.lock() {
        *r = Some(got);
    }
    if n == 2 {
        "Quest list and hand-checked fixes: the newest from GitHub.".into()
    } else {
        "Quest list and hand-checked fixes: couldn't reach GitHub, used the copies built into the app.".into()
    }
}
const EPICS: &[&str] = &[
    "Bard", "Beastlord", "Berserker", "Cleric", "Druid", "Enchanter", "Magician", "Monk", "Necromancer", "Paladin", "Ranger", "Rogue", "Shadow Knight", "Shaman", "Warrior", "Wizard",
];
const ZONE_ABBR: &[(&str, &str)] = &[
    ("loio", "Lake of Ill Omen"), ("sonh", "Swamp of No Hope"), ("fob", "Field of Bone"), ("ej", "The Emerald Jungle"),
    ("ot", "The Overthere"), ("fm", "Frontier Mountains"), ("ww", "Warsliks Woods"), ("kc", "Karnor's Castle"),
    ("com", "City of Mist"), ("tt", "Trakanon's Teeth"), ("dl", "Dreadlands"), ("bw", "Burning Woods"),
    ("pof", "Plane of Fear"), ("poh", "Plane of Hate"), ("pos", "Plane of Sky"), ("ec", "East Commonlands"),
    ("wc", "West Commonlands"), ("nk", "North Karana"), ("sk", "South Karana"), ("lgk", "Lower Guk"), ("ugk", "Upper Guk"),
];
const KUNARK: &[&str] = &[
    "East Cabilis", "West Cabilis", "Cabilis", "Lake of Ill Omen", "Field of Bone", "Swamp of No Hope", "Warsliks Woods", "Kurn's Tower",
    "Kaesora", "Firiona Vie", "Tomar's Terrorfields", "The Overthere", "Overthere", "Timorous Deep", "Burning Woods", "Frontier Mountains", "Dreadlands",
    "Karnor's Castle", "Chardok", "City of Mist", "Crypt of Dalnir", "Dalnir", "Emerald Jungle", "Trakanon's Teeth", "Old Sebilis",
    "Sebilis", "Skyfire Mountains", "Howling Stones", "Charasis", "Droga", "Temple of Droga", "Mines of Nurga", "Lake Rathetear",
    "Veeshan's Peak", "The Hole", "Veksar", "Nurga",
];
const REMOVED_PAGES: &[&str] = &["Dreadscale Armor", "Sparring Armor", "Cursed Wafers Quest", "Scaled Mystic Armor Quests", "Curscale Armor Quest", "Marauder Armor"];
const GUILD_FACTION: &[(&str, &str)] = &[
    ("Monk", "Swift Tails"), ("Necromancer", "Brood of Kotiz"), ("Shadow Knight", "Crusaders of Greenmist"), ("Shaman", "Scaled Mystics"),
    ("Warrior", "Legion of Cabilis"), ("All Iksar", "Legion of Cabilis"), ("Di'Zok Rings", "Brood of Di`Zok"),
];
const NUMWORD: &[(&str, u64)] = &[
    ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("seven", 7), ("eight", 8), ("nine", 9), ("ten", 10), ("twelve", 12),
    ("2", 2), ("3", 3), ("4", 4), ("5", 5), ("6", 6), ("8", 8), ("10", 10),
];

fn re(p: &str) -> Regex {
    Regex::new(p).unwrap_or_else(|e| panic!("bad regex {p}: {e}"))
}

struct R {
    bullet: Regex,
    bold_line: Regex,
    bold_start: Regex,
    act_turnin: Regex,
    act_collect: Regex,
    ground_txt: Regex,
    loc_tpl: Regex,
    respawn: Regex,
    recv_link: Regex,
    recv_text: Regex,
    get_link: Regex,
    get_text: Regex,
    located: Regex,
    bold_note: Regex,
    skip_head: Regex,
    link: Regex,
    trans: Regex,
    head_m: Regex,
    head_1: Regex,
    coord: Regex,
    freq: Regex,
    hail: Regex,
    turnin_to: Regex,
    /// the first NPC who speaks in a stage (": Arch Duke Xog says, ...") gives it
    speaker: Regex,
    sub_before: Regex,
    sub_after: Regex,
    sub_list: Regex,
    sub_list_after: Regex,
    sub_not: Regex,
    block_end: Regex,
    fac_word: Regex,
    rewards_head: Regex,
    container: Regex,
    overview: Regex,
}

impl R {
    fn new() -> R {
        R {
            bullet: re(r"^([*:#]+)\s*(.*)$"),
            bold_line: re(r"^'''\s*(.+?)\s*'''\s*$"),
            bold_start: re(r"^'''(.+?)'''"),
            act_turnin: re(r"(?i)\b(give|hand(?:\s*in)?|turn\s*in)\b"),
            act_collect: re(r"(?i)\b(loot|kill|forage|buy|combine|procure|collect|obtain|craft|fish|purchase|pick up|pickup|ground ?spawn)\b"),
            ground_txt: re(r"(?i)ground ?spawn|pick(?:\s*|-)up|on the ground|spawns? on (?:a|the) (?:table|floor|shelf|ledge|ground)"),
            loc_tpl: re(r"\{\{Loc\|(?P<lz>[^|}]*)\|\s*\(?\s*([+-]?\d+(?:\.\d+)?)\s*,\s*([+-]?\d+(?:\.\d+)?)(?:\s*,\s*([+-]?\d+(?:\.\d+)?))?"),
            respawn: re(r"(?i)respawn(?:s| time)?[:\s]+(?:is\s+|every\s+|of\s+|about\s+)*([\d.]+\s*(?:-\s*[\d.]+\s*)?(?:hours?|hrs?|minutes?|mins?|days?))|(?:spawns?|up) (?:once )?every ([\d.]+\s*(?:hours?|hrs?|minutes?|mins?))"),
            recv_link: re(r"(?i)\b(?:receive|recieve|for)[:\s]+(?:an? |the )?\[\[([^\]|]+)"),
            recv_text: re(r"\b[Rr]ece?i?e?ve[:\s]+(?:an? |the )?([A-Z][\w'`\- ]+?)(?:\s+and\b|\s*[(.,;]|$)"),
            get_link: re(r"(?i)\b(?:loot|procure|obtain|forage|buy|purchase|collect|pick up|pickup)\s+(?:an? |the |\d+x? )?\[\[([^\]|]+)"),
            get_text: re(r"\b(?:[Ll]oot|[Pp]rocure|[Oo]btain|[Ff]orage|[Bb]uy|[Cc]ollect|[Pp]ick up)\s+(?:an? |the |\d+x? )?([A-Z][\w'`\- ]+?)(?:\s+(?:from|in|and|off)\b|\s*[(.,;]|$)"),
            located: re(r"(?:\[\[)?([A-Z][\w'` ]{2,40}?)(?:\]\])?\s+(?:is\s+)?(?:located|found|standing|stands|spawns)\s+(?:at|near)\s+\(?\s*([+-]?\d+(?:\.\d+)?)\s*,\s*([+-]?\d+(?:\.\d+)?)(?:\s*,\s*([+-]?\d+(?:\.\d+)?))?"),
            bold_note: re(r"\s*\('''.*?'''\)"),
            skip_head: re(r"(?i)^(rewards?|notes?|related quests?|reference links|see also|experience|exp gain|faction|summary|tips|trivia|history|lore|dialogue|credits|external links|gallery|comments?|checkbox|requirements?|prerequisites?|quest item drops by zone|iksar necromancer|subsequent pikes)$"),
            link: re(r"\[\[\s*([^\]|#]+?)\s*(?:#[^\]|]*)?(?:\|([^\]]*))?\]\]"),
            trans: re(r"\{\{\s*:\s*([^}|]+?)\s*\}\}"),
            // MediaWiki heading; the closing ='s must match the opening (checked in code - no backreferences here)
            head_m: re(r"(?m)^(={2,4})\s*(.+?)\s*(={2,4})\s*$"),
            head_1: re(r"^(={2,4})\s*(.+?)\s*(={2,4})\s*$"),
            coord: re(r"\(?\s*(?:loc\s*|about\s*|at\s*|near\s*)?([+-]?\d{2,5}(?:\.\d+)?)\s*,\s*([+-]?\d{2,5}(?:\.\d+)?)(?:\s*,\s*([+-]?\d{1,5}(?:\.\d+)?))?\s*\)?"),
            freq: re(r"(?i)\b(?P<hi>high(?:er)?\s+|low\s+)?(?P<con>ally|warmly|kindly|amiabl[ey]|indifferent|apprehensive|dubious)\b(?:\s+(?:\[\[)?faction|\s+or\s+(?:higher|better))"),
            hail: re(r"You say,?\s*'Hail,?\s+(?:\[\[)?([A-Z][^'\]\n|]{2,40}?)(?:\]\])?\s*'"),
            speaker: re(r"(?m)^:+\s*(?:\[\[)?([A-Z][\w'` ]{2,40}?)(?:\]\])?\s+(?:says|appears|becomes|looks|smiles|nods|grins|stares|whispers|growls|hisses|chuckles|laughs|exclaims|glares)\b"),
            turnin_to: re(r"(?i)(?:turn(?:ed)? in|hand(?:ed)? in|give)\b[^\n]{0,160}?\bto\s+(?:an?\s+|the\s+)?\[\[([^\]|]+)"),
            sub_before: re(r"(complete|completing|completed|finish|finishing|perform|performing|do|doing|requires?|required|after|complete quest for|bring back the|obtain the|following quests[^\n]*\n\*)\s*(?:the|your|a)?\s*(?:'+)?$"),
            sub_after: re(r"^\s*(?:'+)?\s*(quest ?line|questline|sub-?quest|\(see (?:details|that quest|the quest))"),
            sub_list: re(r"^\s*[*:]+\s*(?:'+)?\s*$"),
            sub_list_after: re(r"^\s*(?:'+)?\s*to (?:obtain|get|receive)\b"),
            sub_not: re(r"faction|you can also|alternative|optional|instead|through the|if you (?:didn't|did not|are not|aren't|lost|don't|do not)|lost your|replace"),
            block_end: re(r"\n\s*\|\s*[a-z_]+\s*=|\n\}\}"),
            fac_word: re(r"(?i)cabilis|greenmist|kotiz|swift|mystic|residents|guard|faction|order|circle|brood|legion|clan|council|knights|tribe"),
            rewards_head: re(r"(?i)^rewards?$"),
            container: re(r"(?i)^(walkthrough|checklist|details|quest|the quest|steps|quest details|summary|[\w' ]+ (?:checklist|list))$"),
            overview: re(r"(?i)^(checklist|walkthrough|summary|details|quest details|overview)$"),
        }
    }

    /// COORD with Python's (?<![\w/]) look-behind.
    fn coords<'a>(&self, s: &'a str) -> Vec<regex::Captures<'a>> {
        let mut out = Vec::new();
        let mut pos = 0;
        while pos <= s.len() {
            let Some(c) = self.coord.captures_at(s, pos) else { break };
            let m = c.get(0).unwrap();
            let prev = s[..m.start()].chars().next_back();
            if prev.map(|ch| ch.is_alphanumeric() || ch == '_' || ch == '/').unwrap_or(false) {
                pos = next_char(s, m.start());
                continue;
            }
            pos = if m.end() > m.start() { m.end() } else { next_char(s, m.end()) };
            out.push(c);
        }
        out
    }
    fn coord1<'a>(&self, s: &'a str) -> Option<regex::Captures<'a>> {
        // first match only (cheap path)
        let mut pos = 0;
        while pos <= s.len() {
            let c = self.coord.captures_at(s, pos)?;
            let m = c.get(0).unwrap();
            let prev = s[..m.start()].chars().next_back();
            if prev.map(|ch| ch.is_alphanumeric() || ch == '_' || ch == '/').unwrap_or(false) {
                pos = next_char(s, m.start());
                continue;
            }
            return Some(c);
        }
        None
    }
    /// HEAD.finditer with matching ='s on both sides: (start, end, level, raw name)
    fn heads<'a>(&self, content: &'a str) -> Vec<(usize, usize, usize, &'a str)> {
        self.head_m
            .captures_iter(content)
            .filter(|c| c[1].len() == c[3].len())
            .map(|c| {
                let m = c.get(0).unwrap();
                (m.start(), m.end(), c[1].len(), c.get(2).unwrap().as_str())
            })
            .collect()
    }
    fn head_line<'a>(&self, line: &'a str) -> Option<(usize, &'a str)> {
        let c = self.head_1.captures(line)?;
        (c[1].len() == c[3].len()).then(|| (c[1].len(), c.get(2).unwrap().as_str()))
    }
}

fn next_char(s: &str, i: usize) -> usize {
    let mut j = i + 1;
    while j < s.len() && !s.is_char_boundary(j) {
        j += 1;
    }
    j
}
fn floor_b(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}
fn sl(s: &str, a: usize, b: usize) -> &str {
    let a = floor_b(s, a);
    let b = floor_b(s, b).max(a);
    &s[a..b]
}
fn take(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
fn groups_join(c: &regex::Captures, from: usize, to: usize, strip_plus: bool) -> String {
    (from..=to)
        .filter_map(|i| c.get(i).map(|m| m.as_str()))
        .filter(|x| !x.is_empty())
        .map(|x| if strip_plus { x.trim_start_matches('+') } else { x })
        .collect::<Vec<_>>()
        .join(", ")
}
fn fnum(c: &regex::Captures, i: usize) -> f64 {
    c.get(i).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0)
}

pub fn zone_norm(z: &str) -> String {
    let k: String = z.to_lowercase().chars().filter(|c| c.is_ascii_lowercase()).collect();
    let k = k.strip_prefix("the").map(|s| s.to_string()).unwrap_or(k);
    k.strip_suffix('s').map(|s| s.to_string()).unwrap_or(k)
}

pub struct Page {
    pub content: String,
    pub cats: Vec<String>,
}

struct Ctx<'a> {
    r: R,
    lp: HashMap<String, Page>,
    zones: HashMap<String, Value>,
    http: &'a dyn Fetch,
}

fn strip_with(r: &R, s: &str) -> String {
    let _ = r;
    static RES: std::sync::OnceLock<[Regex; 5]> = std::sync::OnceLock::new();
    let res = RES.get_or_init(|| [re(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]"), re(r"\{\{[^{}]*\}\}"), re(r"<[^>]+>"), re(r"'{2,}"), re(r"\s+")]);
    let s = res[0].replace_all(s, "$1");
    let s = res[1].replace_all(&s, "");
    let s = res[2].replace_all(&s, "");
    let s = res[3].replace_all(&s, "");
    res[4].replace_all(&s, " ").trim().to_string()
}

pub fn clean_link(t: &str) -> Option<String> {
    let t = t.trim().replace('_', " ");
    if t.is_empty() {
        return None;
    }
    let first = t.split(' ').next().unwrap_or("");
    if first.contains(':') {
        let pre = t.split(':').next().unwrap_or("").to_lowercase();
        if ["file", "image", "category", "skill", "template"].contains(&pre.as_str()) {
            return None;
        }
    }
    let mut c = t.chars();
    let f = c.next()?;
    Some(f.to_uppercase().collect::<String>() + c.as_str())
}

/// Fetch wiki pages (50 per call, following redirects). title -> page
pub fn fetch_pages(http: &dyn Fetch, titles: &[String], progress: &dyn Fn(String)) -> Result<HashMap<String, Page>, String> {
    let mut out = HashMap::new();
    let mut uniq: Vec<String> = Vec::new();
    for t in titles {
        if !t.is_empty() && !uniq.contains(t) {
            uniq.push(t.clone());
        }
    }
    for (ci, chunk) in uniq.chunks(50).enumerate() {
        progress(format!("eqlwiki: pages {}-{} of {}", ci * 50 + 1, ci * 50 + chunk.len(), uniq.len()));
        let mut pages: HashMap<String, (String, Vec<String>, bool)> = HashMap::new();
        let mut redir: HashMap<String, String> = HashMap::new();
        let mut cont: Vec<(String, String)> = Vec::new();
        loop {
            let mut q = format!(
                "{API}action=query&titles={}&redirects=1&prop=revisions%7Ccategories&rvprop=content&rvslots=main&cllimit=max&format=json&formatversion=2",
                urlencoding::encode(&chunk.join("|"))
            );
            for (k, v) in &cont {
                q.push_str(&format!("&{}={}", urlencoding::encode(k), urlencoding::encode(v)));
            }
            let mut body = Err(String::new());
            for attempt in 0..4u64 {
                body = http.get(&q);
                if body.is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs(2 * (attempt + 1)));
            }
            let j: Value = serde_json::from_str(&body?).map_err(|e| format!("eqlwiki answer unreadable: {e}"))?;
            let qq = &j["query"];
            for k in ["normalized", "redirects"] {
                for r in qq[k].as_array().into_iter().flatten() {
                    if let (Some(f), Some(t)) = (r["from"].as_str(), r["to"].as_str()) {
                        redir.insert(f.to_string(), t.to_string());
                    }
                }
            }
            for p in qq["pages"].as_array().into_iter().flatten() {
                let title = p["title"].as_str().unwrap_or("").to_string();
                let cur = pages.entry(title).or_insert((String::new(), Vec::new(), p.get("missing").is_some()));
                if let Some(c) = p["revisions"][0]["slots"]["main"]["content"].as_str() {
                    cur.0 = c.to_string();
                }
                for c in p["categories"].as_array().into_iter().flatten() {
                    if let Some(t) = c["title"].as_str() {
                        cur.1.push(t.split_once(':').map(|x| x.1).unwrap_or(t).to_string());
                    }
                }
            }
            match j.get("continue").and_then(|c| c.as_object()) {
                Some(c) => cont = c.iter().map(|(k, v)| (k.clone(), v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string()))).collect(),
                None => break,
            }
        }
        for t in chunk {
            let mut f = t.clone();
            for _ in 0..3 {
                if let Some(x) = redir.get(&f) {
                    f = x.clone();
                }
            }
            if let Some((c, cats, missing)) = pages.get(&f) {
                if !missing {
                    out.insert(t.clone(), Page { content: c.clone(), cats: cats.clone() });
                }
            }
        }
    }
    Ok(out)
}

impl<'a> Ctx<'a> {
    fn strip(&self, s: &str) -> String {
        strip_with(&self.r, s)
    }
    fn links_in(&self, s: &str) -> Vec<String> {
        self.r.link.captures_iter(s).filter_map(|c| clean_link(&c[1])).collect()
    }
    fn kind(&self, t: &str) -> Option<&'static str> {
        let p = self.lp.get(t)?;
        let has = |c: &str| p.cats.iter().any(|x| x == c);
        let low = p.content.to_lowercase();
        if has("Zones") {
            return Some("zone");
        }
        if has("NPCs") || has("Named Mobs") || low.contains("{{namedmobpage") || low.contains("{{npc") {
            return Some("npc");
        }
        if has("Items") || has("Quest Items") || low.contains("{{itempage") {
            return Some("item");
        }
        if has("Quests") {
            return Some("quest");
        }
        None
    }
    fn npc_loc(&self, t: &str) -> Option<String> {
        static RES: std::sync::OnceLock<[Regex; 2]> = std::sync::OnceLock::new();
        let res = RES.get_or_init(|| {
            [
                re(r"\|\s*location\s*=\s*(?:\d+(?:\.\d+)?\s*%\s*@\s*)?\(?\s*([+-]?\d+(?:\.\d+)?)\s*,\s*([+-]?\d+(?:\.\d+)?)(?:\s*,\s*([+-]?\d+(?:\.\d+)?))?"),
                re(r"/way\s+([+-]?\d+(?:\.\d+)?)\s*,?\s*([+-]?\d+(?:\.\d+)?)(?:\s*,?\s*([+-]?\d+(?:\.\d+)?))?"),
            ]
        });
        let p = self.lp.get(t)?;
        for r in res.iter() {
            if let Some(c) = r.captures(&p.content) {
                return Some(groups_join(&c, 1, 3, false));
            }
        }
        None
    }
    fn npc_zone(&self, t: &str) -> Option<String> {
        static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let r = RE.get_or_init(|| re(r"\|\s*zone\s*=\s*(.+)"));
        let p = self.lp.get(t)?;
        let c = r.captures(&p.content)?;
        let ls: Vec<String> = self.r.link.captures_iter(&c[1]).filter_map(|x| clean_link(x.get(2).map(|m| m.as_str()).unwrap_or(&x[1]))).collect();
        if let Some(l) = ls.into_iter().next() {
            return Some(l);
        }
        let s = self.strip(&c[1]);
        (!s.is_empty()).then_some(s)
    }
    fn block(&self, t: &str, key: &str) -> String {
        let Some(p) = self.lp.get(t) else { return String::new() };
        block_of(&self.r, &p.content, key).unwrap_or_default()
    }
    fn item_drops(&self, t: &str) -> Vec<(String, Vec<String>)> {
        let Some(p) = self.lp.get(t) else { return vec![] };
        let Some(b) = block_of(&self.r, &p.content, "dropsfrom") else { return vec![] };
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for line in b.lines() {
            let s = line.trim();
            if s.is_empty() {
                continue;
            }
            let links = self.links_in(s);
            // "* [[Thena Lonnes]]" with no zone line above it: the NPC's own page says where
            if let Some(first) = links.first().filter(|l| self.kind(l) == Some("npc") && (out.is_empty() || !s.starts_with('*') || out.last().map(|o| o.0.is_empty()).unwrap_or(false))) {
                let z = self.npc_zone(first).unwrap_or_default();
                match out.iter_mut().find(|o| o.0 == z) {
                    Some(o) => o.1.extend(links.clone()),
                    None => out.push((z, links.clone())),
                }
                continue;
            }
            if s.starts_with('*') && !out.is_empty() {
                out.last_mut().unwrap().1.extend(links);
            } else if !links.is_empty() {
                let zname = self.r.link.captures(s).and_then(|d| clean_link(d.get(2).map(|m| m.as_str()).unwrap_or(&d[1]))).unwrap_or_else(|| links[0].clone());
                out.push((zname, vec![]));
            }
        }
        out
    }
    fn zone_of_text(&self, t: &str) -> Option<String> {
        self.r.link.captures_iter(t).filter_map(|x| clean_link(&x[1])).find(|c| self.kind(c) == Some("zone"))
    }
    fn item_ground(&self, t: &str) -> (Vec<Option<String>>, Option<String>, Option<String>) {
        let Some(p) = self.lp.get(t) else { return (vec![], None, None) };
        let mut zs: Vec<Option<String>> = Vec::new();
        static GS: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let gs = GS.get_or_init(|| re(r"(?i)ground ?spawn"));
        if let Some(b) = block_of(&self.r, &p.content, "dropsfrom") {
            let mut cur: Option<String> = None;
            for line in b.lines() {
                let st = line.trim();
                let links = self.links_in(st);
                if !st.starts_with('*') && !links.is_empty() {
                    cur = self.r.link.captures(st).and_then(|d| clean_link(d.get(2).map(|m| m.as_str()).unwrap_or(&d[1])));
                } else if st.starts_with('*') && gs.is_match(st) && cur.is_some() {
                    zs.push(cur.clone());
                }
            }
        }
        let notes = self.block(t, "notes");
        let mut loc = None;
        if !zs.is_empty() || gs.is_match(&notes) {
            let tm = self.r.loc_tpl.captures(&notes);
            let stripped = self.strip(&notes);
            let nums: Vec<String> = match &tm {
                Some(c) => (2..=4).filter_map(|i| c.get(i).map(|m| m.as_str().trim().to_string())).collect(),
                None => self.r.coord1(&stripped).map(|c| (1..=3).filter_map(|i| c.get(i).map(|m| m.as_str().trim().to_string())).collect()).unwrap_or_default(),
            };
            if nums.len() >= 2 && nums[0].parse::<f64>().map(|v| v.abs() > 1.0).unwrap_or(false) && nums[1].parse::<f64>().map(|v| v.abs() > 1.0).unwrap_or(false) {
                loc = Some(nums.join(", "));
            }
            if zs.is_empty() {
                zs = self.item_drops(t).into_iter().take(1).map(|(z, _)| Some(z)).collect();
            }
            if zs.is_empty() {
                let lz = tm.as_ref().and_then(|c| c.name("lz")).map(|m| m.as_str().trim().to_string()).filter(|s| !s.is_empty());
                zs = vec![lz.or_else(|| self.zone_of_text(&notes))];
            }
        }
        let st = self.strip(&notes);
        let respawn = self.r.respawn.captures(&st).and_then(|c| c.get(1).or(c.get(2)).map(|m| m.as_str().trim().to_string()));
        (zs, loc, respawn)
    }
    fn zone_kunark(&self, z: &str) -> bool {
        self.zones.get(z).and_then(|v| v["kunark"].as_bool()).unwrap_or(false)
    }
    fn item_how(&self, t: &str, prefer: &[String]) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        let (gzones, gloc, gresp) = self.item_ground(t);
        for gz in &gzones {
            let mut g = json!({"how": "ground", "zone": gz, "detail": gresp.as_ref().map(|r| format!("respawns {r}"))});
            if let Some(l) = &gloc {
                g["way"] = json!([t, l, "known"]);
            }
            out.push(g);
        }
        let gz_names: Vec<&str> = gzones.iter().filter_map(|z| z.as_deref()).collect();
        let mut drops: Vec<(String, Vec<String>)> = self.item_drops(t).into_iter().filter(|d| !d.1.is_empty() || !gz_names.contains(&d.0.as_str())).collect();
        drops.sort_by_key(|d| (!prefer.contains(&d.0), !self.zone_kunark(&d.0)));
        for (z, ms) in drops.iter().take(4) {
            let mut way = Value::Null;
            for mob in ms.iter().take(6) {
                if let Some(l) = self.npc_loc(mob) {
                    way = json!([mob, l, "known"]);
                    break;
                }
            }
            out.push(json!({"how": "kill", "zone": z, "mobs": ms.iter().take(4).collect::<Vec<_>>(), "way": way}));
        }
        for x in self.r.link.captures_iter(&self.block(t, "foraged")) {
            if let Some(z) = clean_link(&x[1]) {
                out.push(json!({"how": "forage", "zone": z}));
            }
        }
        static ROW: std::sync::OnceLock<[Regex; 3]> = std::sync::OnceLock::new();
        let rr = ROW.get_or_init(|| {
            [
                re(r"\{\{ItemWhereRow\s*\|([^|]*)\|([^|]*)\|[^|]*\|([^}]*)\}\}"),
                re(r"([+-]?\d+(?:\.\d+)?)\s*,\s*([+-]?\d+(?:\.\d+)?)"),
                re(r"\[\[([^\]|]+)\]\]\s*(\(Trivial:[^)]*\))?"),
            ]
        });
        let mut seen: HashSet<(String, String)> = HashSet::new();
        // [[Page|Label]] inside a row would split it on the wrong "|": keep just the page name
        static PIPE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let soldby = PIPE.get_or_init(|| re(r"\[\[([^\]|]*)\|[^\]]*\]\]")).replace_all(&self.block(t, "soldby"), "[[$1]]").to_string();
        let link_or = |s: &str| -> String {
            let inner = self.r.link.captures(s).map(|c| c[1].to_string()).unwrap_or_else(|| s.to_string());
            clean_link(&inner).unwrap_or_else(|| self.strip(s).trim().to_string())
        };
        for row in rr[0].captures_iter(&soldby) {
            let z = link_or(&row[1]);
            let npc = link_or(&row[2]);
            let c = rr[1].captures(&row[3]);
            if !seen.insert((z.clone(), npc.clone())) {
                continue;
            }
            let way = c.map(|c| json!([npc, format!("{}, {}", &c[1], &c[2]), "known"])).unwrap_or(Value::Null);
            out.push(json!({"how": "buy", "zone": z, "npc": npc, "way": way}));
        }
        let nbuy = out.iter().filter(|o| o["how"] == "buy").count();
        if nbuy > 3 {
            let mut buys: Vec<Value> = out.iter().filter(|o| o["how"] == "buy").cloned().collect();
            buys.sort_by_key(|o| {
                let z = o["zone"].as_str().unwrap_or("");
                !self.zone_kunark(z) && !z.contains("Cabilis")
            });
            out.retain(|o| o["how"] != "buy");
            out.extend(buys.into_iter().take(3));
        }
        let pc = self.block(t, "playercrafted");
        if let Some(m) = rr[2].captures(&pc) {
            static PART: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
            let part = PART.get_or_init(|| re(r"\d+ x \[\[([^\]|]+)"));
            let parts: Vec<String> = part.captures_iter(&pc).filter_map(|x| clean_link(&x[1])).collect();
            let mut d = format!("{} {}", &m[1], m.get(2).map(|x| x.as_str()).unwrap_or("")).trim().to_string();
            if !parts.is_empty() {
                d.push_str(&format!(" - {}", parts.join(", ")));
            }
            out.push(json!({"how": "craft", "detail": d}));
        }
        out
    }

    fn faction_reqs(&self, body: &str, cls: &str, kind_q: &str) -> Vec<Value> {
        let rank = ["dubious", "apprehensive", "indifferent", "amiable", "kindly", "warmly", "ally"];
        let mut out: Vec<(String, String, bool, String)> = Vec::new();
        static BAD: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let bad = BAD.get_or_init(|| re(r"(?i)got (better|worse)|lower|reduce"));
        for m in self.r.freq.captures_iter(body) {
            let s0 = m.get(0).unwrap();
            let a = body[..s0.start()].rfind('.').map(|i| i as i64).unwrap_or(-1).max(body[..s0.start()].rfind('\n').map(|i| i as i64).unwrap_or(-1)) + 1;
            let ends: Vec<usize> = [body[s0.end()..].find('.'), body[s0.end()..].find('\n')].into_iter().flatten().map(|i| i + s0.end()).collect();
            let e = ends.into_iter().min().unwrap_or(body.len());
            let sent = &body[a as usize..e];
            if bad.is_match(sent) {
                continue;
            }
            let fl: Vec<String> = self.links_in(sent).into_iter().filter(|f| f.to_lowercase() != "faction").collect();
            let mut fac = fl.into_iter().find(|f| self.r.fac_word.is_match(f));
            if fac.is_none() && kind_q != "epic" {
                fac = GUILD_FACTION.iter().find(|(c, _)| *c == cls).map(|(_, f)| f.to_string());
            }
            let Some(fac) = fac else { continue };
            let mut con = m["con"].to_lowercase();
            if con.starts_with("amiabl") {
                con = "amiable".into();
            }
            let hi = m.name("hi").map(|h| h.as_str().to_lowercase().starts_with("high")).unwrap_or(false);
            let key = fac.to_lowercase().replace('`', "'");
            let text = take(self.strip(sent).trim_matches(|c| " '*:".contains(c)), 200);
            let entry = (fac, con.clone(), hi, text);
            match out.iter().position(|(f, ..)| f.to_lowercase().replace('`', "'") == key) {
                None => out.push(entry),
                Some(i) => {
                    let ri = |c: &str| rank.iter().position(|x| *x == c).unwrap_or(0);
                    if ri(&con) > ri(&out[i].1) {
                        out[i] = entry;
                    }
                }
            }
        }
        out.into_iter().map(|(f, c, h, t)| json!({"faction": f, "con": c, "high": h, "text": t})).collect()
    }
}

fn block_of(r: &R, content: &str, key: &str) -> Option<String> {
    let start = Regex::new(&format!(r"\|\s*{}\s*=", regex::escape(key))).ok()?;
    let m = start.find(content)?;
    let end = r.block_end.find_at(content, m.end())?;
    Some(content[m.end()..end.start()].to_string())
}

/// Ordered string map (Python dict semantics for the page's known NPC spots).
#[derive(Default)]
struct OMap(Vec<(String, Value)>);
impl OMap {
    fn set(&mut self, k: String, v: Value) {
        match self.0.iter_mut().find(|(x, _)| *x == k) {
            Some(e) => e.1 = v,
            None => self.0.push((k, v)),
        }
    }
}

impl<'a> Ctx<'a> {
    fn checklist_stages(&self, content: &str) -> Vec<Value> {
        let r = &self.r;
        static RES: std::sync::OnceLock<[Regex; 8]> = std::sync::OnceLock::new();
        let x = RES.get_or_init(|| {
            [
                re(r"Start Zone:\s*'*\s*\n\|\s*(.+)"),
                re(r"(?i)stage|checklist|step|part|trial|tier"),
                re(r"(?i)^(rewards?|checklist|quest details?|dialog)"),
                re(r"^\(?\s*([+-]?\d+(?:\.\d+)?)\s*,\s*([+-]?\d+(?:\.\d+)?)(?:\s*,\s*([+-]?\d+(?:\.\d+)?))?\s*\)?$"),
                re(r"^([A-Za-z' ]{2,30}):\s*(.*)$"),
                re(r"\b(?:Find|Hail|Talk to|Locate)\s+([A-Z][\w'`]+(?:\s+[A-Z][\w'`]+){0,3})"),
                re(r"(?i)^(give|hand|find|hail|say|kill|talk|return)\b"),
                re(r"(?i)\b(him|her|them)\b"),
            ]
        });
        let faction_re = Regex::new(r"(?i)\bfaction\b").unwrap();
        let item_tail = Regex::new(r"\s*\((?:item|Item)\)$").unwrap();
        let count_re = Regex::new(r"(\d+)\s*x\s").unwrap();
        let start_zone = x[0].captures(content).and_then(|m| {
            self.zone_of_text(&m[1]).or_else(|| {
                let s = self.strip(&m[1]);
                (!s.is_empty()).then_some(s)
            })
        });
        let mut stages: Vec<Value> = Vec::new();
        let mut bodies: Vec<String> = Vec::new();
        let mut zone = start_zone;
        let mut in_list = false;
        let mut ways = OMap::default();
        let mut pending: Option<String> = None;
        let mut last_way: Option<Value> = None;
        let mut known_zone: HashMap<String, String> = HashMap::new();
        for z in self.zones.keys().map(|s| s.as_str()).chain(KUNARK.iter().copied()).chain(ZONE_ABBR.iter().map(|(_, l)| *l)) {
            known_zone.insert(zone_norm(z), z.to_string());
        }
        for lm in r.located.captures_iter(content) {
            let nm = self.strip(&lm[1]).trim().to_string();
            ways.set(nm.to_lowercase(), json!([nm, groups_join(&lm, 2, 4, true), "known"]));
        }
        let new_stage = |stages: &mut Vec<Value>, bodies: &mut Vec<String>, name: &str| {
            let n = self.strip(name).trim_matches(|c| " :-—'".contains(c)).to_string();
            stages.push(json!({"name": n, "giver": null, "reward": null, "summary": "", "steps": []}));
            bodies.push(String::new());
        };
        for raw in content.lines() {
            let line = raw.trim_end();
            if line.contains("{{CheckboxList") {
                in_list = true;
                continue;
            }
            if line.trim().starts_with("{{End") {
                in_list = false;
                continue;
            }
            if let Some((lvl, name)) = r.head_line(line) {
                pending = None;
                if lvl == 2 && !x[1].is_match(name) {
                    in_list = false;
                    continue;
                }
                let cz = clean_link(name).unwrap_or_else(|| name.to_string());
                if self.kind(&cz) == Some("zone") || self.zones.contains_key(&cz) {
                    zone = Some(cz);
                } else if !r.skip_head.is_match(name) && !x[2].is_match(name) {
                    new_stage(&mut stages, &mut bodies, name);
                }
                continue;
            }
            if !in_list {
                continue;
            }
            if let Some(bt) = r.bold_line.captures(line.trim()) {
                new_stage(&mut stages, &mut bodies, &bt[1]);
                continue;
            }
            let Some(b) = r.bullet.captures(line.trim()) else {
                if let Some(cm0) = x[3].captures(line.trim()) {
                    pending = Some(groups_join(&cm0, 1, 3, true));
                }
                continue;
            };
            let depth = b[1].len();
            let text = b[2].trim().to_string();
            if text.is_empty() {
                continue;
            }
            let mut plain = self.strip(&text).trim().to_string();
            if depth == 1 && plain.ends_with(':') && plain.chars().count() < 60 {
                let n = plain[..plain.len() - 1].to_string();
                new_stage(&mut stages, &mut bodies, &n);
                continue;
            }
            if stages.is_empty() {
                new_stage(&mut stages, &mut bodies, "Steps");
            }
            let ci = stages.len() - 1;
            bodies[ci].push('\n');
            bodies[ci].push_str(&text);
            if depth >= 3 && !sub_action().is_match(&plain) {
                if let Some(last) = stages[ci]["steps"].as_array_mut().and_then(|v| v.last_mut()) {
                    let old = last["note"].as_str().unwrap_or("").to_string();
                    let n = format!("{} · {}", old, take(&plain, 160));
                    last["note"] = json!(n.trim_matches(|c| c == ' ' || c == '·'));
                    continue;
                }
            }
            let mut szone: Option<String> = None;
            if let Some(pm) = x[4].captures(&plain.clone()) {
                let k = pm[1].trim().to_string();
                let rest = pm[2].to_string();
                if let Some((_, l)) = ZONE_ABBR.iter().find(|(a, _)| *a == k.to_lowercase()) {
                    szone = Some(l.to_string());
                    plain = rest;
                } else if self.kind(&k) == Some("zone") || self.zones.contains_key(&k) {
                    szone = Some(k);
                    plain = rest;
                } else if let Some(z) = known_zone.get(&zone_norm(&k)) {
                    szone = Some(z.clone());
                    plain = rest;
                }
            }
            if szone.is_some() {
                zone = szone.clone();
            }
            let mut szone = szone.or_else(|| self.zone_of_text(&text)).or_else(|| zone.clone());
            let links = self.links_in(&text);
            let npcs: Vec<String> = links.iter().filter(|l| self.kind(l) == Some("npc")).cloned().collect();
            let items: Vec<String> = links.iter().filter(|l| self.kind(l) == Some("item")).cloned().collect();
            let coords = r.coord1(&plain);
            let title = r.bold_start.captures(&text);
            let label = npcs.first().cloned().or_else(|| title.as_ref().map(|t| self.strip(&t[1]))).or_else(|| szone.clone()).unwrap_or_else(|| "here".into());
            let mut way: Option<Value> = None;
            if let Some(c) = coords.as_ref().filter(|c| fnum(c, 1).abs() > 5.0 && fnum(c, 2).abs() > 5.0) {
                let w = json!([label, groups_join(c, 1, 3, false), "known"]);
                if Some(&label) != szone.as_ref() {
                    ways.set(label.to_lowercase(), w.clone());
                }
                way = Some(w);
            } else if let Some(n0) = npcs.first() {
                if let Some(l) = self.npc_loc(n0) {
                    way = Some(json!([n0, l, "known"]));
                }
            }
            if way.is_none() && pending.is_some() && !(title.is_some() && npcs.is_empty()) {
                let nm = npcs.first().cloned().unwrap_or_else(|| x[5].captures(&plain).map(|f| f[1].to_string()).unwrap_or_else(|| label.clone()));
                let w = json!([nm, pending.take().unwrap(), "known"]);
                ways.set(nm.to_lowercase(), w.clone());
                if nm.contains(' ') {
                    ways.set(nm.split_whitespace().last().unwrap_or("").to_lowercase(), w.clone());
                }
                way = Some(w);
            }
            if way.is_none() {
                let pl = plain.to_lowercase();
                for (nm, w) in &ways.0 {
                    if nm.chars().count() > 4 && pl.contains(nm.as_str()) {
                        way = Some(w.clone());
                        break;
                    }
                }
                if way.is_none() && last_way.is_some() && depth >= 2 && x[6].is_match(&plain) && x[7].is_match(&plain) {
                    way = last_way.clone();
                }
            }
            if let Some(w) = &way {
                if w[0].as_str() != szone.as_deref() {
                    last_way = Some(w.clone());
                }
            }
            let mut k_ = if r.act_turnin.is_match(&plain) { "turnin" } else if r.act_collect.is_match(&plain) { "collect" } else { "talk" };
            let mut reward = r.recv_link.captures(&text).and_then(|c| clean_link(&c[1]));
            if reward.is_none() {
                reward = r.recv_text.captures(&plain).map(|c| c[1].trim().to_string());
            }
            let mut item = match r.get_link.captures(&text) {
                Some(c) => clean_link(&c[1]),
                None => r.get_text.captures(&plain).map(|c| c[1].trim().to_string()),
            };
            if item.as_ref().map(|i| faction_re.is_match(i)).unwrap_or(false) {
                item = None;
                k_ = "talk";
            }
            if k_ == "collect" && item.is_none() && !items.is_empty() {
                item = items.last().cloned();
            }
            if k_ == "collect" && item.is_none() {
                k_ = "talk";
            }
            // "Chilled Tundra Root from Everfrost." under "Forage the following four items:"
            let mut from_zone: Option<String> = None;
            if k_ != "turnin" {
                if let Some(c) = from_zone_re().captures(&plain).filter(|c| k_ == "talk" || item.as_deref().map(|i| i.eq_ignore_ascii_case(c[1].trim())).unwrap_or(false)) {
                    item = Some(c[1].trim().to_string());
                    k_ = "collect";
                    from_zone = Some(c[2].trim().to_string());
                    szone = from_zone.clone();
                }
            }
            if depth >= 2 && plain.ends_with(':') && plain.chars().count() < 80 && item.is_none() {
                continue; // "Forage the following four items:" introduces the lines below
            }
            if k_ == "turnin" {
                if let Some(rw) = &reward {
                    stages[ci]["reward"] = json!(item_tail.replace(rw, "").to_string());
                }
            }
            let mut st = json!({
                "kind": k_, "text": take(&r.bold_note.replace_all(&plain, ""), 220), "zone": szone, "way": way,
                "npc": if !npcs.is_empty() && k_ != "collect" { json!(npcs[0]) } else { Value::Null }, "note": ""
            });
            if let Some(it) = item {
                let it = item_tail.replace(&it, "").to_string();
                st["item"] = json!(it);
                st["count"] = json!(count_re.captures(&plain).and_then(|c| c[1].parse::<u64>().ok()).unwrap_or(1));
                let mut how = self.item_how(&it, &szone.iter().cloned().collect::<Vec<_>>());
                if let Some(fz) = &from_zone {
                    let mut start = bodies[ci].len().saturating_sub(600);
                    while !bodies[ci].is_char_boundary(start) {
                        start += 1;
                    }
                    let tail = &bodies[ci][start..];
                    let foraged = tail.to_lowercase().contains("forag");
                    how.retain(|h| h["zone"].as_str() != Some(fz.as_str()));
                    how.insert(0, json!({"how": if foraged { "forage" } else { "kill" }, "zone": fz}));
                }
                if r.ground_txt.is_match(&plain) && !how.iter().any(|h| h["how"] == "ground") {
                    let mut g = json!({"how": "ground", "zone": szone});
                    if let Some(w) = &st["way"].as_array() {
                        g["way"] = json!(w);
                    }
                    how.insert(0, g);
                }
                st["how"] = json!(how);
            }
            if let Some(rw) = reward {
                st["reward"] = json!(rw);
            }
            stages[ci]["steps"].as_array_mut().unwrap().push(st);
        }
        let mut out = Vec::new();
        for (mut stg, body) in stages.into_iter().zip(bodies) {
            if stg["steps"].as_array().map(|v| v.is_empty()).unwrap_or(true) {
                continue;
            }
            stg["summary"] = json!(take(&self.strip(&body), 240));
            stg["factions"] = json!([]);
            stg["__body"] = json!(body);
            out.push(stg);
        }
        out
    }
}

fn sections<'b>(r: &R, content: &'b str) -> (&'b str, Vec<(usize, String, &'b str)>) {
    let heads = r.heads(content);
    let intro = heads.first().map(|h| &content[..h.0]).unwrap_or(content);
    let mut secs = Vec::new();
    for (i, (_, e, lvl, name)) in heads.iter().enumerate() {
        let end = heads.get(i + 1).map(|h| h.0).unwrap_or(content.len());
        secs.push((*lvl, strip_with(r, name), &content[*e..end]));
    }
    (intro, secs)
}

/// Everything the build produced, plus a short log.
pub struct Built {
    pub json: Value,
    pub log: Vec<String>,
}

pub fn build(http: &dyn Fetch, progress: &dyn Fn(String)) -> Result<Built, String> {
    let mut log = Vec::new();
    let r = R::new();
    let mut quests_def: Vec<(String, String, String, String, String)> = quest_list();
    for c in EPICS {
        quests_def.push((format!("epic_{}", c.to_lowercase().replace(' ', "_")), format!("{c} Epic 1.0"), c.to_string(), "epic".into(), format!("{c} Epic Quest")));
    }
    let own_pages: HashSet<String> = quests_def.iter().map(|q| q.4.clone()).chain(REMOVED_PAGES.iter().map(|s| s.to_string())).collect();
    progress("eqlwiki: quest pages...".into());
    let qpages = fetch_pages(http, &quests_def.iter().map(|q| q.4.clone()).collect::<Vec<_>>(), progress)?;
    if qpages.len() < quests_def.len() / 2 {
        return Err(format!("eqlwiki only returned {} of {} quest pages - not replacing your data", qpages.len(), quests_def.len()));
    }
    let mut linked: BTreeSet<String> = BTreeSet::new();
    for p in qpages.values() {
        for c in r.link.captures_iter(&p.content) {
            if let Some(t) = clean_link(&c[1]) {
                linked.insert(t);
            }
        }
        for c in r.trans.captures_iter(&p.content) {
            if let Some(t) = clean_link(&c[1]) {
                linked.insert(t);
            }
        }
    }
    progress(format!("eqlwiki: {} linked pages...", linked.len()));
    let mut lp = fetch_pages(http, &linked.into_iter().collect::<Vec<_>>(), progress)?;
    let mut sub_links: BTreeSet<String> = BTreeSet::new();
    for pg in lp.values() {
        if pg.cats.iter().any(|c| c == "Quests") || pg.content.contains("questTopTable") {
            for c in r.link.captures_iter(&pg.content) {
                if let Some(t) = clean_link(&c[1]) {
                    if !lp.contains_key(&t) {
                        sub_links.insert(t);
                    }
                }
            }
        }
    }
    if !sub_links.is_empty() {
        progress(format!("eqlwiki: {} pages linked from sub-quests...", sub_links.len()));
        lp.extend(fetch_pages(http, &sub_links.into_iter().collect::<Vec<_>>(), progress)?);
    }
    let mut cx = Ctx { r, lp, zones: HashMap::new(), http };
    // zone level ranges
    let mut zones_needed: BTreeSet<String> = BTreeSet::new();
    let item_titles: Vec<String> = cx.lp.keys().filter(|t| cx.kind(t) == Some("item")).cloned().collect();
    for t in &item_titles {
        for (z, _) in cx.item_drops(t) {
            zones_needed.insert(z);
        }
    }
    for t in cx.lp.keys() {
        match cx.kind(t) {
            Some("zone") => {
                zones_needed.insert(t.clone());
            }
            Some("npc") => {
                if let Some(z) = cx.npc_zone(t) {
                    zones_needed.insert(z);
                }
            }
            _ => {}
        }
    }
    progress(format!("eqlwiki: {} zone pages...", zones_needed.len()));
    let zp = fetch_pages(cx.http, &zones_needed.iter().cloned().collect::<Vec<_>>(), progress)?;
    let lvl_re = re(r"Level of Monsters:\s*'*\s*\n\|\s*(\d+)\s*[-–]\s*(\d+)");
    for z in &zones_needed {
        let p = zp.get(z);
        let (mut lo, mut hi) = (Value::Null, Value::Null);
        if let Some(c) = p.and_then(|p| lvl_re.captures(&p.content)) {
            lo = json!(c[1].parse::<u64>().unwrap_or(0));
            hi = json!(c[2].parse::<u64>().unwrap_or(0));
        }
        let kun = KUNARK.contains(&z.as_str()) || p.map(|p| p.cats.iter().any(|c| c == "Kunark Era") && p.cats.iter().any(|c| c == "Zones")).unwrap_or(false);
        cx.zones.insert(z.clone(), json!({"min": lo, "max": hi, "kunark": kun}));
    }
    let mut extra: BTreeSet<String> = BTreeSet::new();
    for t in &item_titles {
        for (_, ms) in cx.item_drops(t) {
            extra.extend(ms.into_iter().take(6).filter(|m| !cx.lp.contains_key(m)));
        }
    }
    if !extra.is_empty() {
        progress(format!("eqlwiki: {} mob pages...", extra.len()));
        let more = fetch_pages(cx.http, &extra.into_iter().collect::<Vec<_>>(), progress)?;
        cx.lp.extend(more);
    }
    progress("Rebuilding quests...".into());
    let mut npc_titles: Vec<String> = cx.lp.keys().filter(|t| cx.kind(t) == Some("npc") && t.chars().count() >= 8 && t.contains(' ')).cloned().collect();
    npc_titles.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
    // same-name pages differing only in case: the later one (sorted, like the Python dict) wins
    let mut npc_sorted: Vec<&String> = cx.lp.keys().filter(|t| cx.kind(t) == Some("npc")).collect();
    npc_sorted.sort();
    let npc_lower: HashMap<String, String> = npc_sorted.into_iter().map(|t| (t.to_lowercase(), t.clone())).collect();
    let r = &cx.r;
    let giver_re = re(r"Quest Giver:\s*'*\s*\n\|\s*(.+)");
    let paren_re = re(r"\s*\(.*?\)\s*");
    let word_paren = re(r"\(([A-Za-z]+)\)");
    let armor_re = re(r"(?i)\b(gauntlets|boots|vambraces|bracers?|greaves|mask|helm|breastplate|cloak|leggings|tunic|cap|sleeves|gloves|belt|skullcap|shield)\b");
    let reward_before = re(r"reward|receive|for your|you get|you will get|gives you|hand you|become|in return");
    let dropped_re = re(r"(?i)\b(drops?|loot(?:s|ed)?|receive|obtain|get|find)\s+(?:an?\s+|the\s+|\d+x?\s+)?$");
    let item_tail = re(r"\s*\((?:item|Item)\)$");
    let item_tail2 = re(r"\s*\((?:item|Item|quest item|Quest Item)\)$");
    let colon_line = re(r"(?m)^[:;].*$");
    let minlvl = re(r"(?:Minimum|Recommended) Level:\s*'*\s*\n\|\s*(\d+)");
    let mut quests: Vec<Value> = Vec::new();
    let mut folded: Vec<String> = Vec::new();
    let layouts = quest_meta_full();
    for (qid, name, cls, kind_q, page) in &quests_def {
        let Some(p) = qpages.get(page) else {
            log.push(format!("missing page: {page}"));
            continue;
        };
        let content = p.content.as_str();
        let (intro, secs) = sections(r, content);
        let mut giver: Option<String> = giver_re.captures(content).map(|m| cx.links_in(&m[1]).into_iter().next().unwrap_or_else(|| cx.strip(&m[1]))).filter(|s| !s.is_empty());
        if giver.is_none() {
            giver = cx.links_in(intro).into_iter().find(|t| cx.kind(t) == Some("npc"));
        }
        let mut rewards: Vec<String> = Vec::new();
        for (_, hname, body) in &secs {
            if r.rewards_head.is_match(hname) {
                // rewards the wiki greys out as not in the game ("NOT Classic - Gates of Discord") don't count
                let body: String = body.split('\n').filter(|l| !l.contains("grayout") && !l.contains("NOT Classic")).collect::<Vec<_>>().join("\n");
                let body = body.as_str();
                let mut ms: Vec<(usize, String)> = r.trans.captures_iter(body).map(|c| (0usize, c[1].to_string())).collect();
                ms.extend(r.link.captures_iter(body).map(|c| (1usize, c[1].to_string())));
                for (_, t) in ms {
                    if let Some(t) = clean_link(&t) {
                        if cx.kind(&t) == Some("item") && !rewards.contains(&t) {
                            rewards.push(t);
                        }
                    }
                }
            }
        }
        // pages written as "turn these in to NPC" + item bullets (opt-in in quest_pages.json)
        if layouts.get(qid).and_then(|m| m.2.as_deref()) == Some("list") {
            let stages = cx.list_stages(content);
            if !stages.is_empty() {
                let nsteps: usize = stages.iter().map(|s| s["steps"].as_array().map(|v| v.len()).unwrap_or(0)).sum();
                log.push(format!("{name}: {} stages, {nsteps} steps (turn-in lists)", stages.len()));
                let min_level = minlvl.captures(content).and_then(|c| c[1].parse::<u64>().ok()).or(Some(1));
                quests.push(json!({"id": qid, "name": name, "class": cls, "kind": kind_q, "min_level": min_level, "page_lines": nsteps,
                    "url": format!("https://eqlwiki.com/{}", urlencoding::encode(&page.replace(' ', "_"))),
                    "giver": giver, "rewards": rewards, "stages": stages, "layout": "list"}));
                continue;
            }
        }
        // the wiki's standard epic layout: checklist stages, any-time items, walkthrough guides
        if let Some((stages, before)) = cx.std_stages(content, cls, kind_q) {
            let nsteps: usize = stages.iter().map(|s| s["steps"].as_array().map(|v| v.len()).unwrap_or(0)).sum();
            log.push(format!("{name}: {} stages, {nsteps} steps (standard layout)", stages.len()));
            let min_level = minlvl.captures(content).and_then(|c| c[1].parse::<u64>().ok()).or(if kind_q == "epic" { None } else { Some(1) });
            quests.push(json!({"id": qid, "name": name, "class": cls, "kind": kind_q, "min_level": min_level, "page_lines": nsteps,
                "url": format!("https://eqlwiki.com/{}", urlencoding::encode(&page.replace(' ', "_"))),
                "giver": giver, "rewards": rewards, "before": before, "stages": stages, "layout": "standard"}));
            continue;
        }
        let mut stage_secs: Vec<(String, String)> = Vec::new();
        let first_lvl = secs.first().map(|s| s.0).unwrap_or(0);
        for (lvl, hname, body) in &secs {
            if r.skip_head.is_match(hname) {
                continue;
            }
            if kind_q != "epic" && clean_link(hname).map(|c| cx.kind(&c) == Some("zone")).unwrap_or(false) {
                continue;
            }
            if r.container.is_match(hname) && !stage_secs.is_empty() && *lvl > first_lvl {
                let l = stage_secs.last_mut().unwrap();
                l.1.push('\n');
                l.1.push_str(body);
                continue;
            }
            stage_secs.push((hname.clone(), body.to_string()));
        }
        // fold linked sub-quests ("Complete [[Visceral Dagger]] quest line")
        let mut expanded = Vec::new();
        for (hname, body) in &stage_secs {
            let mut extra = String::new();
            for x in r.link.captures_iter(body) {
                let Some(sub) = clean_link(&x[1]) else { continue };
                if &sub == page || cx.kind(&sub) != Some("quest") || !cx.lp.contains_key(&sub) || own_pages.contains(&sub) {
                    continue;
                }
                let m0 = x.get(0).unwrap();
                let before = sl(body, m0.start().saturating_sub(60), m0.start()).to_lowercase();
                let before = before.trim_end();
                let after = sl(body, m0.end(), m0.end() + 25).to_lowercase();
                let line_s = body[..m0.start()].rfind('\n').map(|i| i + 1).unwrap_or(0);
                let sentence = sl(body, line_s, m0.end() + 80).to_lowercase();
                let as_list = r.sub_list.is_match(&body[line_s..m0.start()]) && r.sub_list_after.is_match(&after);
                if !(r.sub_before.is_match(before) || r.sub_after.is_match(&after) || as_list) || r.sub_not.is_match(&sentence) {
                    continue;
                }
                let (_, ssecs) = sections(r, &cx.lp[&sub].content);
                let sub_body: Vec<&str> = ssecs.iter().filter(|(_, n, _)| !r.rewards_head.is_match(n)).map(|(_, _, b)| *b).collect();
                extra.push_str(&format!("\n<!--SUBQUEST-->\n'''{sub}'''\n{}", sub_body.join("\n")));
                folded.push(format!("{name} / {hname} <- {sub}"));
            }
            expanded.push((hname.clone(), format!("{body}{extra}")));
        }
        let mut stage_secs = expanded;
        if stage_secs.is_empty() {
            stage_secs = vec![("Quest".into(), intro.to_string())];
        }
        let nsec = stage_secs.len();
        let mut stages: Vec<Value> = Vec::new();
        let mut quest_seen: HashSet<String> = HashSet::new();
        for (si, (hname, body)) in stage_secs.iter().enumerate() {
            let links: Vec<(usize, String)> = r.link.captures_iter(body).filter_map(|x| clean_link(&x[1]).map(|t| (x.get(0).unwrap().start(), t))).collect();
            let trans: Vec<(usize, Option<String>)> = r.trans.captures_iter(body).map(|x| (x.get(0).unwrap().start(), clean_link(&x[1]))).collect();
            let own_end = body.find("<!--SUBQUEST-->").unwrap_or(body.len());
            let mut npcs: Vec<String> = links.iter().filter(|(p_, t)| cx.kind(t) == Some("npc") && *p_ < own_end).map(|(_, t)| t.clone()).collect();
            if npcs.is_empty() {
                let own_plain = &body[..own_end];
                let mut hits: Vec<(usize, String)> = npc_titles.iter().filter_map(|t| own_plain.find(t.as_str()).map(|i| (i, t.clone()))).collect();
                hits.sort();
                npcs = hits.into_iter().map(|(_, t)| t).collect();
            }
            if npcs.is_empty() {
                npcs = links.iter().filter(|(_, t)| cx.kind(t) == Some("npc")).map(|(_, t)| t.clone()).collect();
            }
            let own_txt = &body[..own_end];
            let mut st_giver: Option<String> = None;
            for (pi, pat) in [&r.hail, &r.speaker, &r.turnin_to].into_iter().enumerate() {
                if let Some(hm) = pat.captures(own_txt) {
                    let cand = clean_link(&hm[1]).unwrap_or_else(|| hm[1].to_string());
                    let cand = cand.trim_matches(|c| " ,.'\"".contains(c)).to_string();
                    let mut real = npc_lower.get(&cand.to_lowercase()).cloned();
                    if pi == 1 && real.is_none() {
                        // a known NPC spelled slightly differently ("Heirophant Oxyn"), else a proper name only
                        let lc = cand.to_lowercase();
                        real = npc_lower.iter().map(|(k, v)| (name_ratio(&lc, k), v)).filter(|(r, _)| *r >= 0.88).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, v)| v.clone());
                        if real.is_none() && (cand.split_whitespace().count() > 4 || !cand.split_whitespace().all(|w| w.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) || ["of", "the", "de", "von"].contains(&w))) {
                            continue;
                        }
                    }
                    if real.is_some() || (cand.chars().count() > 3 && cand.chars().next().map(|c| c.is_uppercase()).unwrap_or(false)) {
                        st_giver = Some(real.unwrap_or(cand));
                        break;
                    }
                }
            }
            if st_giver.is_none() {
                for t in &npcs {
                    let z = cx.npc_zone(t).unwrap_or_default();
                    if cx.npc_loc(t).is_some() && (z.contains("Cabilis") || kind_q == "epic" || Some(t) == giver.as_ref()) {
                        st_giver = Some(t.clone());
                        break;
                    }
                }
            }
            if st_giver.is_none() && !npcs.is_empty() && kind_q != "epic" {
                st_giver = Some(npcs[0].clone());
            }
            let st_giver = st_giver.or_else(|| giver.clone());
            // reward for this stage
            let mut reward: Option<String> = None;
            let hn = paren_re.replace_all(hname, " ").trim().to_lowercase();
            for rw in &rewards {
                if hname.to_lowercase().contains(&rw.to_lowercase()) || (!hn.is_empty() && rw.to_lowercase().contains(&hn)) {
                    reward = Some(rw.clone());
                    break;
                }
            }
            if reward.is_none() {
                if let Some(pm) = word_paren.captures(hname) {
                    let w = pm[1].to_lowercase();
                    let wr = Regex::new(&format!(r"\b{}\b", regex::escape(&w))).unwrap();
                    reward = rewards.iter().find(|rw| wr.is_match(&rw.to_lowercase())).cloned();
                }
            }
            if reward.is_none() {
                if let Some(c) = clean_link(hname).filter(|c| cx.kind(c) == Some("item")) {
                    reward = Some(c);
                }
            }
            if reward.is_none() && kind_q == "armor" && armor_re.is_match(hname) && hname.split_whitespace().count() >= 2 {
                reward = Some(hname.trim().to_string());
            }
            if reward.is_none() {
                for (_, t) in &trans {
                    if let Some(t) = t {
                        if cx.kind(t) == Some("item") {
                            reward = Some(t.clone());
                        }
                    }
                }
            }
            if reward.is_none() {
                for (pos, t) in &links {
                    if cx.kind(t) != Some("item") {
                        continue;
                    }
                    let before = sl(body, pos.saturating_sub(80), *pos).to_lowercase();
                    if reward_before.is_match(&before) {
                        reward = Some(t.clone());
                    }
                }
            }
            if reward.is_none() && rewards.len() == nsec {
                reward = rewards.get(si).cloned();
            }
            if reward.is_none() {
                for rw in &rewards {
                    if links.iter().any(|(_, t)| t == rw) {
                        reward = Some(rw.clone());
                    }
                }
            }
            // steps
            let mut steps: Vec<Value> = Vec::new();
            let mut seen: HashSet<String> = HashSet::new();
            if let Some(g) = &st_giver {
                let loc = cx.npc_loc(g);
                steps.push(json!({"kind": "talk", "text": format!("Talk to {g}"), "npc": g, "zone": cx.npc_zone(g),
                    "way": loc.map(|l| json!([g, l, "known"])).unwrap_or(Value::Null)}));
            }
            let mentioned_zones: Vec<String> = links.iter().filter(|(_, z)| cx.kind(z) == Some("zone")).map(|(_, z)| z.clone()).collect();
            for (pos, t) in &links {
                let before_txt = sl(body, pos.saturating_sub(40), *pos);
                let dropped_here = dropped_re.is_match(before_txt);
                let ls0 = body[..*pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
                let le0 = body[*pos..].find('\n').map(|i| i + pos).unwrap_or(body.len());
                let line0 = &body[ls0..le0];
                // "* [[Radiant Meteorite]] (foraged in [[Burning Woods]])" - a list of items to get
                let bullet_item = matches!(cx.kind(t), None | Some("item")) && bullet_pre().is_match(&body[ls0..*pos]) && line_how_re().is_match(line0);
                let is_item = cx.kind(t) == Some("item") || (cx.kind(t).is_none() && dropped_here) || bullet_item;
                if !is_item || Some(t) == reward.as_ref() || seen.contains(t) || (kind_q == "epic" && quest_seen.contains(t)) {
                    continue;
                }
                seen.insert(t.clone());
                quest_seen.insert(t.clone());
                let before_words = cx.strip(sl(body, pos.saturating_sub(40), *pos)).to_lowercase();
                let count = before_words.split_whitespace().last().and_then(|w| NUMWORD.iter().find(|(k, _)| *k == w).map(|(_, n)| *n)).unwrap_or(1);
                let drops = cx.item_drops(t);
                let (mut zone, mut mobs): (Option<String>, Vec<String>) = (None, vec![]);
                for (z, ms) in &drops {
                    if mentioned_zones.contains(z) {
                        zone = Some(z.clone());
                        mobs = ms.clone();
                        break;
                    }
                }
                if zone.is_none() && !drops.is_empty() {
                    let kd: Vec<&(String, Vec<String>)> = if kind_q != "epic" { drops.iter().filter(|d| cx.zone_kunark(&d.0)).collect() } else { vec![] };
                    let d = kd.first().copied().unwrap_or(&drops[0]);
                    zone = Some(d.0.clone());
                    mobs = d.1.clone();
                }
                if zone.is_none() && dropped_here {
                    zone = links.iter().filter(|(p_, z)| p_ < pos && cx.kind(z) == Some("zone")).map(|(_, z)| z.clone()).last();
                }
                let mut way: Option<Value> = None;
                for mob in mobs.iter().take(4) {
                    if let Some(l) = cx.npc_loc(mob) {
                        way = Some(json!([mob, l, "known"]));
                        break;
                    }
                }
                if way.is_none() {
                    let ls = body[..*pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
                    let le = body[*pos..].find('\n').map(|i| i + pos).unwrap_or(body.len());
                    let mut cm = r.coord1(sl(body, *pos, le.min(pos + 400))).map(|c| (fnum(&c, 1), fnum(&c, 2), groups_join(&c, 1, 3, false)));
                    if dropped_here {
                        let seg = sl(body, ls.max(pos.saturating_sub(300)), *pos);
                        cm = r.coords(seg).last().map(|c| (fnum(c, 1), fnum(c, 2), groups_join(c, 1, 3, false)));
                    }
                    if let Some((a, b, j)) = cm {
                        if a.abs() > 9.0 && b.abs() > 9.0 {
                            way = Some(json!([mobs.first().cloned().unwrap_or_else(|| t.clone()), j, "guess"]));
                        }
                    }
                }
                let src = mobs.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
                let note = match (&zone, src.is_empty()) {
                    (Some(z), false) => format!("{src} in {z}"),
                    (Some(z), true) => z.clone(),
                    (None, _) => "source not listed on the wiki".into(),
                };
                let game_name = item_tail2.replace(t, "").to_string();
                let mut how = cx.item_how(t, &mentioned_zones);
                let ls_ = body[..*pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
                let le_ = body[*pos..].find('\n').map(|i| i + pos).unwrap_or(body.len());
                let line_txt = &body[ls_..le_];
                if r.ground_txt.is_match(line_txt) && !how.iter().any(|h| h["how"] == "ground") {
                    let gz = cx.zone_of_text(line_txt).or_else(|| zone.clone()).or_else(|| how.first().and_then(|h| h["zone"].as_str().map(|s| s.to_string())));
                    how.insert(0, json!({"how": "ground", "zone": gz}));
                }
                for h in how.iter_mut() {
                    if h["how"] == "ground" && h["zone"].is_null() {
                        h["zone"] = json!(cx.zone_of_text(line_txt).or_else(|| zone.clone()));
                    }
                }
                let mut note = note;
                if bullet_item || line_how_re().is_match(line_txt) {
                    let lh = line_hows(line_txt);
                    if !lh.is_empty() {
                        let rest: Vec<Value> = how.into_iter().filter(|h| !lh.iter().any(|x| x["how"] == h["how"] && x["zone"] == h["zone"])).collect();
                        if let Some(z) = lh[0]["zone"].as_str() {
                            zone = Some(z.to_string());
                            if note == "source not listed on the wiki" {
                                note = z.to_string();
                            }
                        }
                        how = lh.into_iter().chain(rest).collect();
                    }
                }
                // "combine them in the forge to create [[The Visceral Dagger]]": made here, in a special container
                if !how.iter().any(|h| h["how"] == "craft") {
                    let prev: Vec<String> = links.iter().filter(|(p_, z)| p_ < pos && cx.kind(z) == Some("zone")).map(|(_, z)| z.clone()).collect();
                    if let Some(cr) = combine_how(body, *pos, &prev, r) {
                        if zone.is_none() {
                            zone = cr["zone"].as_str().map(|s| s.to_string());
                        }
                        if note == "source not listed on the wiki" {
                            note = cr["detail"].as_str().unwrap_or("").to_string();
                        }
                        how.insert(0, cr);
                    }
                }
                if zone.is_none() {
                    zone = how.iter().find_map(|h| h["zone"].as_str().map(|s| s.to_string()));
                }
                if way.is_none() {
                    way = how.iter().find(|h| !h["way"].is_null() && h["zone"].as_str() == zone.as_deref()).map(|h| h["way"].clone());
                }
                let text = if count > 1 { format!("{game_name} ×{count}") } else { game_name.clone() };
                steps.push(json!({"kind": "collect", "text": text, "item": game_name, "count": count, "zone": zone, "note": note, "way": way, "how": how}));
            }
            // things you combine come after what goes into them
            if let Some(first_c) = steps.iter().position(|x| x["kind"] == "collect") {
                let coll: Vec<Value> = steps.split_off(first_c);
                let is_made = |x: &Value| x["how"].as_array().map(|a| a.iter().any(|h| h["how"] == "craft")).unwrap_or(false) || made_re().is_match(x["text"].as_str().unwrap_or(""));
                let (made, plain): (Vec<Value>, Vec<Value>) = coll.into_iter().partition(|x| is_made(x));
                steps.extend(plain);
                steps.extend(made);
            }
            let reward = reward.map(|rw| item_tail.replace(&rw, "").to_string());
            if let Some(g) = &st_giver {
                if reward.is_some() || steps.len() > 1 {
                    steps.push(json!({"kind": "turnin", "text": format!("Hand in to {g}{}", reward.as_ref().map(|x| format!(" → {x}")).unwrap_or_default()),
                        "npc": g, "zone": cx.npc_zone(g), "reward": reward, "way": null}));
                }
            }
            let summary = take(&cx.strip(&colon_line.replace_all(body, "")), 240);
            stages.push(json!({"name": hname, "giver": st_giver, "reward": reward, "summary": summary, "steps": steps, "factions": cx.faction_reqs(body, cls, kind_q)}));
        }
        // drop empty stages, and overview sections ("Checklist", "Walkthrough"...) when real stages exist
        let tidy = |stages: &mut Vec<Value>| {
            stages.retain(|s| s["steps"].as_array().map(|v| !v.is_empty()).unwrap_or(false));
            if stages.iter().filter(|s| !r.overview.is_match(s["name"].as_str().unwrap_or(""))).count() >= 2 {
                stages.retain(|s| !r.overview.is_match(s["name"].as_str().unwrap_or("")));
            }
        };
        // compare what each version would really show (the line version can lose its "Checklist" section to tidy)
        tidy(&mut stages);
        let mut checklist_steps = 0usize;
        if content.contains("{{CheckboxList}}") {
            let mut cl = cx.checklist_stages(content);
            for stg in cl.iter_mut() {
                let txt = format!(
                    "{}\n{}",
                    stg["summary"].as_str().unwrap_or(""),
                    stg["steps"].as_array().map(|v| v.iter().map(|x| x["text"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default()
                );
                stg["factions"] = json!(cx.faction_reqs(&txt, cls, kind_q));
                stg.as_object_mut().unwrap().remove("__body");
            }
            let n = |v: &Vec<Value>| v.iter().map(|x| x["steps"].as_array().map(|a| a.len()).unwrap_or(0)).sum::<usize>() as f64;
            tidy(&mut cl);
            let (n_cl, n_ln) = (n(&cl), n(&stages));
            if std::env::var("EQL_DEBUG").is_ok() {
                eprintln!("DEBUG {name}: checklist {n_cl} vs line {n_ln}");
            }
            checklist_steps = n_cl as usize;
            // class quests are built from their prose sections (sub-quests folded in), so they keep those
            let better = match kind_q.as_str() {
                "ring" => n_cl >= 0.65 * n_ln,
                "epic" => n_cl > n_ln,
                _ => false,
            };
            if better {
                stages = cl;
            }
        }
        tidy(&mut stages);
        let min_level = minlvl.captures(content).and_then(|c| c[1].parse::<u64>().ok()).or(if kind_q == "epic" { None } else { Some(1) });
        let nsteps: usize = stages.iter().map(|s| s["steps"].as_array().map(|v| v.len()).unwrap_or(0)).sum();
        log.push(format!("{name}: {} stages, {nsteps} steps", stages.len()));
        // how many steps the page's own checklist has - to spot a build that came out thin
        let bullets = checklist_steps;
        if bullets >= 8 && (nsteps as f64) < bullets as f64 * 0.5 {
            log.push(format!("⚠ {name}: only {nsteps} steps, but the page's checklist has {bullets} - check the wiki page"));
        }
        quests.push(json!({"id": qid, "name": name, "class": cls, "kind": kind_q, "min_level": min_level, "page_lines": bullets,
            "url": format!("https://eqlwiki.com/{}", urlencoding::encode(&page.replace(' ', "_"))),
            "giver": giver, "rewards": rewards, "stages": stages}));
    }
    // merge zone spellings
    let mut names: HashMap<String, Vec<String>> = HashMap::new();
    for q in &quests {
        for st in q["stages"].as_array().into_iter().flatten() {
            for x in st["steps"].as_array().into_iter().flatten() {
                if let Some(z) = x["zone"].as_str() {
                    names.entry(zone_norm(z)).or_default().push(z.to_string());
                }
            }
        }
    }
    let mut canon: HashMap<String, String> = HashMap::new();
    for vs in names.values() {
        let set: BTreeSet<&String> = vs.iter().collect();
        let withlvl: Vec<&String> = set.iter().copied().filter(|v| cx.zones.get(*v).map(|z| !z["min"].is_null()).unwrap_or(false)).collect();
        let pool: Vec<&String> = if withlvl.is_empty() { set.iter().copied().collect() } else { withlvl };
        let best = pool.iter().max_by_key(|v| (vs.iter().filter(|x| *x == **v).count(), v.len())).map(|s| s.to_string()).unwrap_or_default();
        for v in set {
            canon.insert(v.clone(), best.clone());
        }
    }
    for q in quests.iter_mut() {
        for st in q["stages"].as_array_mut().into_iter().flatten() {
            for x in st["steps"].as_array_mut().into_iter().flatten() {
                if let Some(z) = x["zone"].as_str().map(|s| s.to_string()) {
                    let c = canon.get(&z).cloned().unwrap_or(z);
                    if let Some(n) = x["note"].as_str().map(|s| s.to_string()) {
                        if n.contains(" in ") {
                            let tail = n.rsplit(" in ").next().unwrap_or("").to_string();
                            x["note"] = json!(n.replacen(&format!(" in {tail}"), &format!(" in {c}"), 1));
                        }
                    }
                    let z2 = c.replace("[[", "").replace("]]", "");
                    let z2 = if z2.contains('|') { z2.rsplit('|').next().unwrap_or("").trim().to_string() } else { z2.trim().to_string() };
                    x["zone"] = json!(z2);
                }
            }
        }
    }
    monk_extra_stages(&cx, &mut quests, &mut log);
    apply_meta(&mut quests, &mut log);
    let mut rewarded: HashMap<String, String> = HashMap::new();
    for q in &quests {
        for st in q["stages"].as_array().into_iter().flatten() {
            if let Some(rw) = st["reward"].as_str() {
                rewarded.entry(rw.to_lowercase()).or_insert_with(|| format!("reward for {} ({})", st["name"].as_str().unwrap_or(""), q["name"].as_str().unwrap_or("")));
            }
        }
    }
    for q in quests.iter_mut() {
        for st in q["stages"].as_array_mut().into_iter().flatten() {
            for x in st["steps"].as_array_mut().into_iter().flatten() {
                for h in x["how"].as_array_mut().into_iter().flatten() {
                    if let Some(z) = h["zone"].as_str().map(|s| s.to_string()) {
                        h["zone"] = json!(canon.get(&z).cloned().unwrap_or(z));
                    }
                }
                let item = x["item"].as_str().unwrap_or("").to_lowercase();
                if let Some(rw) = rewarded.get(&item) {
                    if x["kind"] == "collect" {
                        if !x["how"].is_array() {
                            x["how"] = json!([]);
                        }
                        x["how"].as_array_mut().unwrap().insert(0, json!({"how": "quest", "detail": rw}));
                    }
                }
            }
        }
    }
    for f in folded {
        log.push(format!("folded sub-quest: {f}"));
    }
    // icon per item page (lucy_img_ID) - for loot filter merge files
    let lucy = re(r"\|\s*lucy_img_ID\s*=\s*(\d+)");
    let mut wiki_icons = Map::new();
    for (t, p) in &cx.lp {
        if let Some(c) = lucy.captures(&p.content) {
            if let Ok(n) = c[1].parse::<u64>() {
                wiki_icons.insert(t.clone(), json!(n));
            }
        }
    }
    let n_fixed = if std::env::var("EQL_NO_FIXES").is_ok() { 0 } else { apply_fixes(&mut quests) };
    if n_fixed > 0 {
        progress(format!("Applied {n_fixed} hand-checked correction(s)"));
    }
    // one step deeper: what the NPC and item pages themselves say
    let report = cx.page_checks(&mut quests);
    if !report.is_empty() {
        log.push(format!("Page checks: {} thing(s) the NPC and item pages say that the quest pages don't:", report.len()));
        log.extend(report.into_iter().map(|r| format!("  check: {r}")));
    }
    let zones: Map<String, Value> = cx.zones.into_iter().collect();
    // the raid list for the lockout tracker
    let raids = fetch_pages(http, &["Category:Raid Encounters".to_string()], progress).ok().and_then(|mut m| m.remove("Category:Raid Encounters")).map(|p| p.content);
    Ok(Built { json: json!({"zones": zones, "quests": quests, "wiki_icons": wiki_icons, "raids_wikitext": raids}), log })
}

/// Tynnonium (#7) and Whistling Fists stages for the Monk Shackle quest, from the built-in checklist.
fn monk_extra_stages(cx: &Ctx, quests: &mut [Value], log: &mut Vec<String>) {
    let Some(q) = quests.iter_mut().find(|q| q["id"] == "mnk_shackles") else { return };
    let fix = |t: &str| t.replace(['’', '‘'], "'").replace('→', "->").trim().to_string();
    let nm_re = re(r"(?:Talk to|Tell|Charm|to|->|fight)\s+((?:[A-Z][\w'`]+\s?){1,4})");
    let drop_re = re(r"(?:Drops|Reward:|Receive)\s+((?:Mark|Shackle|Flayed|Ancient|Faintly|Resonant|Second)[\w' ]+?)(?:[.;,]|$)");
    let trial = re(r"(?i)^trial");
    let talk_name = re(r"^[A-Z][\w'` ]+ \(");
    let turnin = re(r"(?i)^(give|.*turn in|.*return|.*->)");
    let not_turnin = re(r"(?i)^(buy|talk|tell)");
    let talkish = re(r"(?i)^(talk|tell|charm|trial|combine)");
    let opt = re(r"\s*\((?:optional)\)");
    let buy = re(r"(?i)^buy (?:an? |the )?");
    let defs = [("#7 Tynnonium", "Shackle Quest No. 7 (Tynnonium)", "Shackle of Tynnonium"), ("Whistling Fists", "Whistling Fists", "Whistling Fists")];
    let mut built: Vec<Value> = defs
        .iter()
        .map(|(_, n, rw)| json!({"name": n, "giver": null, "reward": rw, "factions": [], "steps": [], "summary": "From your EQL Quest Drop Checklist (eqlwiki + Allakhazam). Classic-EQ details may differ in EQL."}))
        .collect();
    for line in checklist_data::MONK.lines() {
        let p: Vec<&str> = line.split('|').collect();
        if p.len() < 3 {
            continue;
        }
        let Some(bi) = defs.iter().position(|d| d.0 == p[1]) else { continue };
        let zone = fix(p[0]);
        let raw = p[2];
        let note = if p.len() > 3 { fix(p[3]) } else { String::new() };
        let text = fix(&raw.replace(" {sh}", ""));
        if text.contains("(reward") {
            continue;
        }
        let low = text.to_lowercase();
        let mut way: Option<Value> = None;
        let key = format!("{}|{}", p[0], raw);
        if let Some((_, ws)) = checklist_data::WAYS.iter().find(|(k, _)| *k == key) {
            if let Some(w) = ws.iter().find(|w| w.contains('=')) {
                let (lab, co) = w.split_once('=').unwrap();
                way = Some(json!([lab.trim(), co.trim().trim_end_matches('!'), "guess"]));
            }
        }
        if way.is_none() {
            let both = format!("{text} {note}");
            if let Some(c) = cx.r.coord1(&both) {
                if fnum(&c, 1).abs() > 9.0 && fnum(&c, 2).abs() > 9.0 {
                    way = Some(json!([zone, groups_join(&c, 1, 3, false), "guess"]));
                }
            }
        }
        let mut npc = nm_re.captures(&text).map(|c| c[1].trim().to_string());
        let starts_bad = ["Give", "Talk", "Tell", "Charm", "Buy", "Combine", "Trial", "Hand", "Return"].iter().any(|w| text.starts_with(w));
        let (kind, item): (&str, Option<String>) = if let (Some(d), true) = (drop_re.captures(&note), trial.is_match(&text)) {
            ("collect", Some(d[1].trim().to_string()))
        } else if !starts_bad && talk_name.is_match(&text) {
            npc = text.split(" (").next().map(|s| s.to_string());
            ("talk", None)
        } else if turnin.is_match(&text) && !not_turnin.is_match(&text) {
            ("turnin", None)
        } else if talkish.is_match(&text) {
            ("talk", None)
        } else if low.starts_with("buy ") {
            ("collect", Some(buy.replace(&text, "").to_string()))
        } else {
            ("collect", Some(opt.replace_all(&text, "").trim().to_string()))
        };
        let mut st = json!({"kind": kind, "text": text, "zone": zone, "note": note, "way": way, "npc": if kind != "collect" { json!(npc) } else { Value::Null }});
        if way.is_some() {
            st["way_note"] = json!("From your EQL Quest Drop Checklist");
        }
        if let Some(it) = item {
            st["item"] = json!(it);
            st["count"] = json!(1);
            let mut how = if cx.lp.contains_key(&it) { cx.item_how(&it, &[zone.clone()]) } else { vec![] };
            if low.starts_with("buy ") {
                how.insert(0, json!({"how": "buy", "zone": zone, "detail": note}));
            }
            st["how"] = json!(how);
        }
        built[bi]["steps"].as_array_mut().unwrap().push(st);
    }
    let stages = q["stages"].as_array_mut().unwrap();
    for b in built {
        if b["steps"].as_array().map(|v| !v.is_empty()).unwrap_or(false) && !stages.iter().any(|s| s["name"] == b["name"]) {
            log.push(format!("added {}: {} steps", b["name"].as_str().unwrap_or(""), b["steps"].as_array().map(|v| v.len()).unwrap_or(0)));
            stages.push(b);
        }
    }
}

/// Carry the classic-EQ extras (TAKP / Allakhazam) over from the bundled data.
pub fn merge_extras(new: &mut Value, old: &Value) -> usize {
    let mut kept = 0;
    let key = |x: &Value| -> String {
        format!(
            "{}|{}",
            x["kind"].as_str().unwrap_or(""),
            x["item"].as_str().or(x["npc"].as_str()).unwrap_or(x["text"].as_str().unwrap_or("")).to_lowercase()
        )
    };
    for q in new["quests"].as_array_mut().into_iter().flatten() {
        let Some(oq) = old["quests"].as_array().and_then(|v| v.iter().find(|o| o["id"] == q["id"])) else { continue };
        if q["zam"].is_null() && !oq["zam"].is_null() {
            q["zam"] = oq["zam"].clone();
        }
        // pages in the wiki's standard / list layouts are complete: carry over only links and TAKP spawn spots,
        // not the zones, notes and sources of the older hand-written steps
        let fresh = q["layout"].as_str().map(|l| l == "standard" || l == "list").unwrap_or(false);
        let old_steps: Vec<(&str, &Value)> = oq["stages"].as_array().into_iter().flatten().flat_map(|s| s["steps"].as_array().into_iter().flatten().map(move |x| (s["name"].as_str().unwrap_or(""), x))).collect();
        for s in q["stages"].as_array_mut().into_iter().flatten() {
            let sname = s["name"].as_str().unwrap_or("").to_string();
            for x in s["steps"].as_array_mut().into_iter().flatten() {
                let k = key(x);
                let o = old_steps.iter().find(|(n, o)| *n == sname && key(o) == k).or_else(|| old_steps.iter().find(|(_, o)| key(o) == k)).map(|(_, o)| *o);
                let Some(o) = o else { continue };
                kept += 1;
                if fresh {
                    for f in ["links", "targets"] {
                        if x.get(f).map(|v| v.is_null()).unwrap_or(true) && !o[f].is_null() {
                            x[f] = o[f].clone();
                        }
                    }
                    if x["way"].is_null() && o["way"][2] == "takp" {
                        x["way"] = o["way"].clone();
                    }
                    continue;
                }
                for f in ["links", "targets", "src"] {
                    if x.get(f).map(|v| v.is_null()).unwrap_or(true) && !o[f].is_null() {
                        x[f] = o[f].clone();
                    }
                }
                if x["way"].is_null() && !o["way"].is_null() {
                    x["way"] = o["way"].clone();
                    if !o["way_note"].is_null() {
                        x["way_note"] = o["way_note"].clone();
                    }
                }
                if x["zone"].is_null() && !o["zone"].is_null() {
                    x["zone"] = o["zone"].clone();
                    if !o["note"].is_null() {
                        x["note"] = o["note"].clone();
                    }
                }
                let empty_how = x["how"].as_array().map(|v| v.is_empty()).unwrap_or(true);
                if empty_how && o["how"].as_array().map(|v| !v.is_empty()).unwrap_or(false) {
                    x["how"] = o["how"].clone();
                } else if let Some(hs) = x["how"].as_array_mut() {
                    for h in hs.iter_mut() {
                        let oh = o["how"].as_array().and_then(|v| v.iter().find(|oh| oh["how"] == h["how"] && oh["zone"] == h["zone"]));
                        if let Some(oh) = oh {
                            for f in ["mobs", "way"] {
                                let missing = h.get(f).map(|v| v.is_null() || v.as_array().map(|a| a.is_empty()).unwrap_or(false)).unwrap_or(true);
                                if missing && !oh[f].is_null() {
                                    h[f] = oh[f].clone();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if !old["spawns"].is_null() {
        new["spawns"] = old["spawns"].clone();
    }
    if new["item_xref"].is_null() && !old["item_xref"].is_null() {
        new["item_xref"] = old["item_xref"].clone();
    }
    if new["item_names"].is_null() && !old["item_names"].is_null() {
        new["item_names"] = old["item_names"].clone();
    }
    if new["zam_ids"].is_null() && !old["zam_ids"].is_null() {
        new["zam_ids"] = old["zam_ids"].clone();
    }
    if new["takp_sources"].is_null() && !old["takp_sources"].is_null() {
        new["takp_sources"] = old["takp_sources"].clone();
    }
    if new["npc_locs"].is_null() && !old["npc_locs"].is_null() {
        new["npc_locs"] = old["npc_locs"].clone();
    }
    if !old["takp_drops"].is_null() {
        new["takp_drops"] = old["takp_drops"].clone();
    }
    if new["raids_wikitext"].is_null() && !old["raids_wikitext"].is_null() {
        new["raids_wikitext"] = old["raids_wikitext"].clone();
    }
    if !old["item_ids"].is_null() {
        new["item_ids"] = old["item_ids"].clone();
    }
    // fresh wiki icons win; keep old ones for anything the new build didn't see
    if let Some(oi) = old["wiki_icons"].as_object() {
        if !new["wiki_icons"].is_object() {
            new["wiki_icons"] = json!({});
        }
        let ni = new["wiki_icons"].as_object_mut().unwrap();
        for (k, v) in oi {
            ni.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    // (takp_drops keeps its nulls: they mean "not an item in classic EverQuest")
    drop_nulls(&mut new["quests"]);
    drop_nulls(&mut new["zones"]);
    if let (Some(nz), Some(oz)) = (new["zones"].as_object_mut(), old["zones"].as_object()) {
        for (k, v) in oz {
            nz.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    kept
}

/// Remove `"key": null` everywhere (the app reads missing lists as empty, but not null ones).
pub fn drop_nulls(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.retain(|_, x| !x.is_null());
            for x in m.values_mut() {
                drop_nulls(x);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(drop_nulls),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn helpers() {
        let r = R::new();
        assert_eq!(clean_link("file:x.png"), None);
        assert_eq!(clean_link("lord_qyzar").as_deref(), Some("Lord qyzar"));
        assert_eq!(strip_with(&r, "Talk to [[Lord Qyzar|Qyzar]] '''now''' {{x}}"), "Talk to Qyzar now");
        // look-behind: "x12, 34" is not a coordinate, "(120, -340)" is
        assert!(r.coord1("ax12, 34").is_none());
        let c = r.coord1("at (120, -340, 5)").unwrap();
        assert_eq!(groups_join(&c, 1, 3, false), "120, -340, 5");
        let h = r.heads("intro\n== Stage One ==\nbody\n=== Sub ===\nmore\n== Bad ===\n");
        assert_eq!(h.len(), 2);
        assert_eq!(block_of(&r, "{{itempage\n|dropsfrom=\n[[Zone]]\n*[[Mob]]\n|soldby=x\n}}", "dropsfrom").as_deref(), Some("\n[[Zone]]\n*[[Mob]]"));
        assert_eq!(zone_norm("The Warsliks Woods"), "warslikswood");
    }
}

// ---------------------------------------------------------------------------
// TAKP (allaclone.takproject.net): spawn points for every quest NPC and mob - the second source
// ---------------------------------------------------------------------------

const TAKP: &str = "https://allaclone.takproject.net";

fn tnorm(s: &str) -> String {
    s.to_lowercase().replace('_', " ").replace('`', "'").chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// Same zone key as tools/takp_enrich.py (spawn table keys are "name@zkey").
pub fn takp_zkey(z: &str) -> String {
    let k: String = z.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let k = k.strip_prefix("the").map(|s| s.to_string()).unwrap_or(k);
    let k = match k.as_str() {
        "eastcabilis" | "westcabilis" | "cabiliseast" | "cabiliswest" => "cabilis".to_string(),
        "cryptofdalnir" => "dalnir".into(),
        "templeofdroga" => "droga".into(),
        "minesofnurga" => "nurga".into(),
        "oldsebilis" | "ruinsofsebilis" => "sebilis".into(),
        "warslikswoods" => "warslikswood".into(),
        "frontiermountain" => "frontiermountains".into(),
        _ => k,
    };
    k.strip_suffix('s').map(|s| s.to_string()).unwrap_or(k)
}

fn takp_ids(http: &dyn Fetch, name: &str) -> Vec<String> {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let r = RE.get_or_init(|| re(r"npc\.php\?id=(\d+)>([^<]+)<"));
    let Ok(b) = http.get(&format!("{TAKP}/advnpcs.php?iname={}&isearch=Search", urlencoding::encode(name))) else { return vec![] };
    r.captures_iter(&b).filter(|c| tnorm(&html_escape::decode_html_entities(&c[2])) == tnorm(name)).map(|c| c[1].to_string()).collect()
}

/// Monster level range from a TAKP npc page ("Level: 42-44").
fn takp_level(b: &str) -> Option<[u32; 2]> {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let c = RE.get_or_init(|| re(r"Level:\s*(\d+)(?:\s*-\s*(\d+))?")).captures(b)?;
    let a: u32 = c[1].parse().ok()?;
    Some([a, c.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(a)])
}

fn takp_spawns(http: &dyn Fetch, id: &str) -> (Option<String>, Vec<[f64; 3]>) {
    static RES: std::sync::OnceLock<[Regex; 2]> = std::sync::OnceLock::new();
    let r = RES.get_or_init(|| [re(r#"zone\.php\?name=[^'"]+['"]>([^<]+)<"#), re(r"\(\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*\)")]);
    let Ok(b) = http.get(&format!("{TAKP}/npc.php?id={id}")) else { return (None, vec![]) };
    let Some(i) = b.find("This NPC spawns in") else { return (None, vec![]) };
    let j = b[i..].find("Consider faction").map(|j| i + j).unwrap_or((i + 20000).min(b.len()));
    let sec = sl(&b, i, j);
    let zone = r[0].captures(sec).map(|c| {
        let z = html_escape::decode_html_entities(&c[1]).trim().to_string();
        match z.as_str() {
            "Cabilis East" => "East Cabilis".to_string(),
            "Cabilis West" => "West Cabilis".to_string(),
            _ => z,
        }
    });
    let pts = r[1].captures_iter(sec).filter_map(|c| Some([c[1].parse().ok()?, c[2].parse().ok()?, c[3].parse().ok()?])).collect();
    (zone, pts)
}

/// Look up TAKP spawn points for every quest NPC / mob that doesn't have them yet.
pub fn takp_fill(http: &dyn Fetch, data: &mut Value, progress: &dyn Fn(String), limit: usize) -> usize {
    let mut pairs: BTreeSet<(String, String)> = BTreeSet::new();
    for q in data["quests"].as_array().into_iter().flatten() {
        for s in q["stages"].as_array().into_iter().flatten() {
            for x in s["steps"].as_array().into_iter().flatten() {
                let zone = x["zone"].as_str().unwrap_or("").to_string();
                if let Some(n) = x["npc"].as_str() {
                    pairs.insert((n.to_string(), zone.clone()));
                }
                for t in x["targets"].as_array().into_iter().flatten() {
                    if let Some(n) = t["name"].as_str() {
                        pairs.insert((n.to_string(), t["zone"].as_str().unwrap_or(&zone).to_string()));
                    }
                }
                for h in x["how"].as_array().into_iter().flatten() {
                    let hz = h["zone"].as_str().unwrap_or("").to_string();
                    for m in h["mobs"].as_array().into_iter().flatten().take(4) {
                        if let Some(m) = m.as_str() {
                            pairs.insert((m.to_string(), hz.clone()));
                        }
                    }
                    if let Some(n) = h["npc"].as_str() {
                        pairs.insert((n.to_string(), hz.clone()));
                    }
                }
            }
        }
    }
    if !data["spawns"].is_object() {
        data["spawns"] = json!({});
    }
    let have: HashSet<String> = data["spawns"].as_object().unwrap().keys().cloned().collect();
    // names we already have (in that zone, or anywhere when the step has no zone)
    let todo: Vec<(String, String)> = pairs
        .into_iter()
        .filter(|(n, z)| n.trim().len() > 2 && !have.contains(&format!("{}@{}", n.to_lowercase(), takp_zkey(z))))
        .filter(|(n, z)| !(z.is_empty() && have.iter().any(|k| k.starts_with(&format!("{}@", n.to_lowercase())))))
        .take(limit)
        .collect();
    if todo.is_empty() {
        return 0;
    }
    progress(format!("TAKP: looking up {} NPCs / mobs...", todo.len()));
    let found: std::sync::Mutex<Vec<(String, Value)>> = std::sync::Mutex::new(Vec::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..4 {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let Some((name, zone)) = todo.get(i) else { break };
                let ids = takp_ids(http, name);
                let mut best: Option<(String, Option<String>, Vec<[f64; 3]>)> = None;
                for id in ids.iter().take(8) {
                    let (z, pts) = takp_spawns(http, id);
                    let in_zone = !zone.is_empty() && z.as_deref().map(|z| takp_zkey(z) == takp_zkey(zone)).unwrap_or(false);
                    if best.is_none() || in_zone {
                        best = Some((id.clone(), z, pts));
                    }
                    if in_zone {
                        break;
                    }
                }
                if let Some((id, z, pts)) = best {
                    let zz = z.clone().unwrap_or_else(|| zone.clone());
                    let key = format!("{}@{}", name.to_lowercase(), takp_zkey(&zz));
                    let mut v = json!({"name": name, "zone": z.or(Some(zone.clone())), "n": pts.len(), "points": pts.iter().take(60).collect::<Vec<_>>(), "url": format!("{TAKP}/npc.php?id={id}")});
                    if let Some(l) = http.get(&format!("{TAKP}/npc.php?id={id}")).ok().and_then(|b| takp_level(&b)) {
                        v["lvl"] = json!(l);
                    }
                    found.lock().unwrap().push((key, v));
                }
            });
        }
    });
    let found = found.into_inner().unwrap();
    let n = found.len();
    let sp = data["spawns"].as_object_mut().unwrap();
    for (k, v) in found {
        sp.entry(k).or_insert(v);
    }
    n
}

fn takp_item_drops(http: &dyn Fetch, name: &str) -> Option<Vec<(String, Vec<String>)>> {
    static RES: std::sync::OnceLock<[Regex; 2]> = std::sync::OnceLock::new();
    let r = RES.get_or_init(|| [re(r"item\.php\?id=(\d+)'[^>]*>([^<]+)<"), re(r#"(zone|npc)\.php\?(?:name|id)=[^'"]+['"]>([^<]+)<"#)]);
    let b = http.get(&format!("{TAKP}/items.php?iname={}&isearch=Search", urlencoding::encode(name))).ok()?;
    let ids: Vec<String> = r[0].captures_iter(&b).filter(|c| tnorm(&html_escape::decode_html_entities(&c[2])) == tnorm(name)).map(|c| c[1].to_string()).collect();
    if ids.is_empty() {
        return None;
    }
    let mut best: Vec<(String, Vec<String>)> = Vec::new();
    for id in ids.iter().take(6) {
        let Ok(p) = http.get(&format!("{TAKP}/item.php?id={id}")) else { continue };
        let Some(i) = p.find("Dropped by") else { continue };
        let ends = ["Handed in", "Sold by", "Reward", "<footer"].iter().filter_map(|m| p[i..].find(m).map(|j| i + j)).filter(|j| *j > i).min().unwrap_or(p.len());
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for c in r[1].captures_iter(sl(&p, i, ends)) {
            let n = html_escape::decode_html_entities(&c[2]).trim().to_string();
            if &c[1] == "zone" {
                out.push((n, vec![]));
            } else if let Some(l) = out.last_mut() {
                if !l.1.contains(&n) && l.1.len() < 8 {
                    l.1.push(n);
                }
            }
        }
        if out.iter().map(|x| x.1.len()).sum::<usize>() > best.iter().map(|x| x.1.len()).sum::<usize>() {
            best = out;
        }
    }
    Some(best)
}

/// TAKP drop tables for quest items that don't have one yet (for the cross-check).
pub fn takp_fill_drops(http: &dyn Fetch, data: &mut Value, progress: &dyn Fn(String), limit: usize) -> usize {
    if !data["takp_drops"].is_object() {
        data["takp_drops"] = json!({});
    }
    let have: HashSet<String> = data["takp_drops"].as_object().unwrap().keys().cloned().collect();
    let mut todo: BTreeSet<String> = BTreeSet::new();
    for q in data["quests"].as_array().into_iter().flatten() {
        for s in q["stages"].as_array().into_iter().flatten() {
            for x in s["steps"].as_array().into_iter().flatten() {
                if let Some(i) = x["item"].as_str() {
                    if !have.contains(i) {
                        todo.insert(i.to_string());
                    }
                }
            }
        }
    }
    let todo: Vec<String> = todo.into_iter().take(limit).collect();
    if todo.is_empty() {
        return 0;
    }
    progress(format!("TAKP: drop tables for {} items...", todo.len()));
    let found: std::sync::Mutex<Vec<(String, Value)>> = std::sync::Mutex::new(Vec::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..4 {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let Some(name) = todo.get(i) else { break };
                let v = match takp_item_drops(http, name) {
                    Some(d) => json!(d.into_iter().map(|(z, m)| json!([z, m])).collect::<Vec<_>>()),
                    None => Value::Null,
                };
                found.lock().unwrap().push((name.clone(), v));
            });
        }
    });
    let found = found.into_inner().unwrap();
    let n = found.len();
    let td = data["takp_drops"].as_object_mut().unwrap();
    for (k, v) in found {
        td.insert(k, v);
    }
    n
}

#[cfg(test)]
mod cleric {
    use super::*;
    struct NoNet;
    impl Fetch for NoNet {
        fn get(&self, _: &str) -> Result<String, String> {
            Err("offline".into())
        }
    }
    #[test]
    #[ignore]
    fn cleric_checklist() {
        let j: Value = serde_json::from_str(&std::fs::read_to_string("/tmp/cleric.json").unwrap()).unwrap();
        let c = j["query"]["pages"][0]["revisions"][0]["slots"]["main"]["content"].as_str().unwrap().to_string();
        let cx = Ctx { r: R::new(), lp: HashMap::new(), zones: HashMap::new(), http: &NoNet };
        let st = cx.checklist_stages(&c);
        for s in &st {
            println!("{} {}", s["name"], s["steps"].as_array().unwrap().len());
        }
        let (_, secs) = sections(&cx.r, &c);
        for (l, n, b) in &secs {
            println!("SEC {l} {n} {}", b.len());
        }
    }
}

/// Every classic item ID + icon with exactly this name (TAKP item search), for loot filter merge files.
fn takp_item_ids(http: &dyn Fetch, name: &str) -> Vec<(u64, u64)> {
    static RES: std::sync::OnceLock<[Regex; 4]> = std::sync::OnceLock::new();
    let r = RES.get_or_init(|| {
        [
            re(r"(?s)item_(\d+)\.(?:gif|png).{0,400}?item\.php\?id=(\d+)'[^>]*>([^<]+)<"),
            re(r"<title>TAKP AllaClone :: ([^<]+)"),
            re(r"item_(\d+)\.(?:gif|png)"),
            re(r"[?&]id=(\d+)"),
        ]
    });
    let Ok(b) = http.get(&format!("{TAKP}/items.php?iname={}&isearch=Search", urlencoding::encode(name))) else { return vec![] };
    // a single match jumps straight to the item page
    if let Some(t) = r[1].captures(&b) {
        if tnorm(&html_escape::decode_html_entities(t[1].trim())) == tnorm(name) {
            if let (Some(ic), Some(id)) = (r[2].captures(&b), r[3].captures(&b)) {
                return vec![(id[1].parse().unwrap_or(0), ic[1].parse().unwrap_or(0))];
            }
        }
    }
    let mut out = Vec::new();
    for c in r[0].captures_iter(&b) {
        if tnorm(&html_escape::decode_html_entities(&c[3])) == tnorm(name) {
            let v = (c[2].parse().unwrap_or(0), c[1].parse().unwrap_or(0));
            if !out.contains(&v) {
                out.push(v);
            }
        }
    }
    out
}

pub fn takp_fill_ids(http: &dyn Fetch, data: &mut Value, progress: &dyn Fn(String), limit: usize) -> usize {
    if !data["item_ids"].is_object() {
        data["item_ids"] = json!({});
    }
    let have: HashSet<String> = data["item_ids"].as_object().unwrap().keys().cloned().collect();
    // items known not to exist in classic EverQuest have nothing to find
    let not_classic: HashSet<String> = data["takp_drops"].as_object().map(|m| m.iter().filter(|(_, v)| v.is_null()).map(|(k, _)| k.clone()).collect()).unwrap_or_default();
    let mut todo: BTreeSet<String> = BTreeSet::new();
    for q in data["quests"].as_array().into_iter().flatten() {
        for s in q["stages"].as_array().into_iter().flatten() {
            for x in s["steps"].as_array().into_iter().flatten() {
                if let Some(i) = x["item"].as_str() {
                    if !have.contains(i) && !not_classic.contains(i) {
                        todo.insert(i.to_string());
                    }
                }
            }
        }
    }
    let todo: Vec<String> = todo.into_iter().take(limit).collect();
    if todo.is_empty() {
        return 0;
    }
    progress(format!("TAKP: item IDs for {} items...", todo.len()));
    let found: std::sync::Mutex<Vec<(String, Vec<(u64, u64)>)>> = std::sync::Mutex::new(Vec::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..4 {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let Some(name) = todo.get(i) else { break };
                let ids = takp_item_ids(http, name);
                if !ids.is_empty() {
                    found.lock().unwrap().push((name.clone(), ids));
                }
            });
        }
    });
    let found = found.into_inner().unwrap();
    let n = found.len();
    let m = data["item_ids"].as_object_mut().unwrap();
    for (k, v) in found {
        m.insert(k, json!(v.into_iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>()));
    }
    n
}


fn bullet_pre() -> &'static Regex {
    static R: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| Regex::new(r"^\s*[*:#]+\s*'*$").unwrap())
}

fn line_how_re() -> &'static Regex {
    static R: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)\bforag|\bdropped by\b|\bdrops? from\b|\blooted from\b|\bsold by\b|\bbought from\b|\bbuy (?:it )?from\b").unwrap())
}

fn made_re() -> &'static Regex {
    static R: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)^(full|filled)\b|\bfilled\b").unwrap())
}

/// Ways to get an item written right on its bullet (same as tools/build_quests.py line_hows).
pub(crate) fn line_hows(line: &str) -> Vec<Value> {
    static R: std::sync::OnceLock<[Regex; 4]> = std::sync::OnceLock::new();
    let r = R.get_or_init(|| {
        [
            Regex::new(r"(?i)foraged?\s+(?:in|at|from)\s+(?:the\s+)?\[\[([^\]|]+)(?:\|[^\]]*)?\]\]").unwrap(),
            Regex::new(r"(?i)(?:dropped by|drops? from|looted from)\s+(?:an?\s+|the\s+)?\[\[([^\]|]+)(?:\|[^\]]*)?\]\](?:[^\[]{0,40}?\bin\s+(?:the\s+)?\[\[([^\]|]+)(?:\|[^\]]*)?\]\])?").unwrap(),
            Regex::new(r"(?i)(?:sold by|bought from|buy (?:it )?from)\s+(?:an?\s+|the\s+)?\[\[([^\]|]+)(?:\|[^\]]*)?\]\](?:[^\[]{0,40}?\bin\s+(?:the\s+)?\[\[([^\]|]+)(?:\|[^\]]*)?\]\])?").unwrap(),
            Regex::new(r"(?i)foraged?\s+in\s+(?:the\s+)?([A-Z][\w' ]+?)(?:[).,]|$)").unwrap(),
        ]
    });
    let mut out = Vec::new();
    for c in r[0].captures_iter(line) {
        out.push(json!({"how": "forage", "zone": c[1].trim()}));
    }
    for c in r[1].captures_iter(line) {
        out.push(json!({"how": "kill", "mobs": [c[1].trim()], "zone": c.get(2).map(|m| m.as_str().trim().to_string())}));
    }
    for c in r[2].captures_iter(line) {
        out.push(json!({"how": "buy", "npc": c[1].trim(), "zone": c.get(2).map(|m| m.as_str().trim().to_string())}));
    }
    if out.is_empty() && line.to_lowercase().contains("forag") {
        static L: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let unlink = L.get_or_init(|| Regex::new(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]").unwrap());
        let plain = unlink.replace_all(line, "$1");
        let z = r[3].captures(&plain).map(|c| c[1].trim().to_string());
        out.push(json!({"how": "forage", "zone": z}));
    }
    out
}

#[cfg(test)]
mod line_how_tests {
    #[test]
    fn bullets() {
        let v = super::line_hows(":* [[Radiant Meteorite]] (foraged in [[Burning Woods]])");
        assert_eq!(v[0]["how"], "forage");
        assert_eq!(v[0]["zone"], "Burning Woods");
        let v = super::line_hows(":* [[Jade Magma]] dropped by [[a burynai miner]] in [[Frontier Mountains]]");
        assert_eq!(v[0]["mobs"][0], "a burynai miner");
        assert_eq!(v[0]["zone"], "Frontier Mountains");
        let v = super::line_hows(":* [[Plains Pebble]] (foraged in the Karana plains)");
        assert_eq!(v[0]["zone"], "Karana plains");
    }
}


/// {"how": "craft", ...} when the text right before an item says to combine something into it
/// (same as tools/build_quests.py combine_how).
fn combine_how(body: &str, pos: usize, prev_zones: &[String], r: &R) -> Option<Value> {
    static C: std::sync::OnceLock<(Regex, Regex, Regex)> = std::sync::OnceLock::new();
    let (cont_re, make_re, forge_re) = C.get_or_init(|| {
        (
            Regex::new(r"(?i)\[\[([^\]|]*(?:forge|oven|kiln|wheel|loom|kit|box|altar|cauldron|brew|barrel|sack|satchel|pouch|bag|chest|mold|anvil|table)[^\]|]*)(?:\|[^\]]*)?\]\]").unwrap(),
            Regex::new(r"(?i)\b(combin\w*|forge[ds]?|craft\w*)\b[^\n]{0,120}?\b(create|make|form|produce|craft|get|receive|yield)s?\b[^\n\[]{0,30}$").unwrap(),
            Regex::new(r"(?i)\bforge\b").unwrap(),
        )
    });
    let ls = body[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let before = &body[ls..pos];
    if !make_re.is_match(before) {
        return None;
    }
    let mut start = ls;
    for _ in 0..4 {
        if start == 0 {
            break;
        }
        start = body[..start.saturating_sub(1)].rfind('\n').map(|i| i + 1).unwrap_or(0);
    }
    let ctx = &body[start..pos];
    let mut detail = "combine the items above".to_string();
    let mut way = Value::Null;
    if let Some(c) = cont_re.captures_iter(ctx).last() {
        let m = c.get(0).unwrap();
        let cname = c[1].trim().to_string();
        detail = format!("combine the items above in the {cname}");
        let cl_s = ctx[..m.start()].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let cl_e = ctx[m.end()..].find('\n').map(|i| i + m.end()).unwrap_or(ctx.len());
        if let Some(cm) = r.coord1(&ctx[cl_s..cl_e]) {
            if fnum(&cm, 1).abs() > 9.0 {
                way = json!([cname, groups_join(&cm, 1, 3, false), "known"]);
            }
        }
    } else if forge_re.is_match(before) {
        detail = "combine the items above in the forge".into();
    }
    let mut h = json!({"how": "craft", "zone": prev_zones.last(), "detail": detail});
    if !way.is_null() {
        h["way"] = way;
    }
    Some(h)
}


/// Hand-checked corrections (src/data/quest_fixes.json, same as tools/build_quests.py apply_fixes).
pub(crate) fn apply_fixes(quests: &mut [Value]) -> usize {
    let text = remote_text("quest_fixes").unwrap_or_else(|| include_str!("data/quest_fixes.json").to_string());
    let Ok(fx) = serde_json::from_str::<Value>(&text) else { return 0 };
    let mut n = 0;
    for f in fx["fixes"].as_array().into_iter().flatten() {
        let Some(q) = quests.iter_mut().find(|q| q["id"] == f["quest"]) else { continue };
        // must-read warnings on steps (matched by text, item or reward) - these apply to every layout
        if let Some(ws) = f["warns"].as_array() {
            for w in ws {
                let m = w["match"].as_str().unwrap_or("").to_lowercase();
                if m.is_empty() {
                    continue;
                }
                for st in q["stages"].as_array_mut().into_iter().flatten() {
                    for x in st["steps"].as_array_mut().into_iter().flatten() {
                        let hit = x["text"].as_str().map(|t| t.to_lowercase().contains(&m)).unwrap_or(false);
                        if hit {
                            if let Some(t) = w["warn"].as_str() {
                                x["warn"] = json!(t);
                            }
                            if let Some(t) = w["note"].as_str() {
                                x["note"] = json!(t);
                            }
                            n += 1;
                        }
                    }
                }
            }
            if f.get("stage").is_none() && f.get("stages").is_none() {
                continue;
            }
        }
        // a page in the wiki's standard epic layout is complete and current: the hand-written
        // versions (made when the wiki pages were thin) would only put old steps back
        if q["layout"] == "standard" && (f.get("stages").is_some() || f.get("stage").is_some()) {
            continue;
        }
        // stages the wiki splits off that a hand-checked stage already covers
        if let Some(drop) = f["drop_stages"].as_array() {
            let names: Vec<String> = drop.iter().filter_map(|d| d.as_str().map(|s| s.to_lowercase())).collect();
            if let Some(st) = q["stages"].as_array_mut() {
                let before = st.len();
                st.retain(|s| !names.contains(&s["name"].as_str().unwrap_or("").to_lowercase()));
                if st.len() != before {
                    n += 1;
                }
            }
            if f.get("stage").is_none() {
                continue;
            }
        }
        if let Some(rw) = f["rewards"].as_array() {
            // the quest's reward list, hand-checked
            q["rewards"] = json!(rw);
            if f.get("stages").is_none() && f.get("stage").is_none() {
                n += 1;
                continue;
            }
        }
        if let Some(all) = f["stages"].as_array() {
            // the whole quest, hand-checked
            let mut v = all.clone();
            for s in v.iter_mut() {
                if s.get("factions").is_none() {
                    s["factions"] = json!([]);
                }
                if s.get("summary").is_none() {
                    s["summary"] = json!("");
                }
                for st in s["steps"].as_array_mut().into_iter().flatten() {
                    if let Some(o) = st.as_object_mut() {
                        o.entry("way").or_insert(Value::Null);
                        o.entry("src").or_insert(json!("fix"));
                    }
                }
            }
            q["stages"] = json!(v);
            n += 1;
            continue;
        }
        let want = f["stage"].as_str().unwrap_or("").to_lowercase();
        let Some(stg) = q["stages"].as_array_mut().and_then(|v| v.iter_mut().find(|s| s["name"].as_str().unwrap_or("").to_lowercase().contains(&want))) else { continue };
        if let Some(set) = f["set_stage"].as_object() {
            for k in ["name", "giver", "reward", "summary", "guide"] {
                if let Some(v) = set.get(k) {
                    stg[k] = v.clone();
                }
            }
        }
        if let Some(new_steps) = f["steps"].as_array() {
            let mut v = new_steps.clone();
            for st in v.iter_mut() {
                if let Some(o) = st.as_object_mut() {
                    o.entry("way").or_insert(Value::Null);
                    o.entry("src").or_insert(json!("fix"));
                }
            }
            stg["steps"] = json!(v);
        }
        let Some(steps) = stg["steps"].as_array_mut() else { continue };
        for op in f.get("ops").and_then(|o| o.as_array()).into_iter().flatten() {
            if let Some(m) = op["match"].as_str() {
                if let Some(st) = steps.iter_mut().find(|st| st["item"].as_str() == Some(m) || st["text"].as_str().unwrap_or("").starts_with(m)) {
                    if let (Some(o), Some(set)) = (st.as_object_mut(), op["set"].as_object()) {
                        for (k, v) in set {
                            o.insert(k.clone(), v.clone());
                        }
                    }
                }
                continue;
            }
            let mut st = op["step"].clone();
            if steps.iter().any(|x| x["text"] == st["text"]) {
                continue;
            }
            if let Some(o) = st.as_object_mut() {
                o.entry("way").or_insert(Value::Null);
                o.entry("src").or_insert(json!("fix"));
            }
            let after = op["after"].as_str().unwrap_or("^");
            if after == "^" {
                steps.insert(0, st);
                continue;
            }
            let i = steps.iter().position(|x| x["text"].as_str().unwrap_or("").starts_with(after) || x["item"].as_str() == Some(after));
            let at = match i {
                Some(i) => i + 1,
                None => steps.len().saturating_sub(1),
            };
            steps.insert(at, st);
        }
        n += 1;
    }
    n
}


/// Similarity 0..1 like Python's difflib ratio (2 * matches / total), from the edit distance.
fn name_ratio(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    // edit distance where swapping two letters counts once ("Heirophant" / "Hierophant")
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=m {
        d[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    let d = d[n][m] as f64;
    1.0 - d / (a.len().max(b.len()) as f64)
}


/// A deeper checklist bullet that's an action of its own (same as SUB_ACTION in tools/build_quests.py).
fn sub_action() -> &'static Regex {
    static R: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)^(give|hand|kill|slay|loot|forage|speak|talk|hail|say|tell|ask|combine|buy|purchase|spawn|bring|return|turn in|travel|go to|find|collect|fish|pick up|summon|charm|acquire|obtain|craft|make)\b|^[A-Z][\w'` ]+ (?:from|in) [A-Z]").unwrap())
}


fn from_zone_re() -> &'static Regex {
    static R: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| Regex::new(r"^([A-Z][\w'` ]{2,40}?) from (?:the )?([A-Z][\w' ]{2,40}?)\.?$").unwrap())
}

// ---------------------------------------------------------------------------------------------
// The EQL wiki's standard epic layout (all 16 epics since late December 2026):
//   == Faction Requirements ==  a table: Who (Stage N) || [Faction ||] You need || How
//   == Items You Can Get Any Time ==  a table of <li data-eql-persist="anytime-..."> items
//   == Before You Start ==  warnings and a "Fights to plan for" table
//   == Checklist ==  '''Stage N: Name''' then <li data-eql-persist="step-..."> lines
//   == Walkthrough ==  === Stage N: Name === prose with {{Loc|Zone|x, y}}
//   == Full Dialogue ==  (not used)
// ---------------------------------------------------------------------------------------------

/// One level-2 section's body (up to the next level-2 heading).
fn h2_body<'b>(content: &'b str, name: &str) -> Option<&'b str> {
    let head = Regex::new(&format!(r"(?mi)^==\s*{}\s*==\s*$", regex::escape(name))).ok()?;
    let m = head.find(content)?;
    let rest = &content[m.end()..];
    let next = Regex::new(r"(?m)^==[^=].*==\s*$").ok()?;
    Some(match next.find(rest) {
        Some(n) => &rest[..n.start()],
        None => rest,
    })
}

/// "Stage 3: Fist of Fire" -> (3, "Fist of Fire")
fn stage_no(s: &str) -> Option<(usize, String)> {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let r = RE.get_or_init(|| re(r"(?i)^\s*stage\s+(\d+)\s*[:.\-–—]?\s*(.*?)\s*$"));
    let c = r.captures(s)?;
    Some((c[1].parse().ok()?, c[2].trim().to_string()))
}

/// Wiki table rows ("|-" separated) as lists of cells.
fn table_rows(t: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let Some(start) = t.find("{|") else { return rows };
    let end = t[start..].find("\n|}").map(|e| start + e).unwrap_or(t.len());
    for chunk in t[start..end].split("\n|-").skip(1) {
        let mut cells: Vec<String> = Vec::new();
        for line in chunk.lines() {
            let l = line.trim();
            if l.starts_with('!') || l.starts_with("{|") {
                cells.clear();
                break;
            }
            if let Some(rest) = l.strip_prefix('|') {
                for c in rest.split("||") {
                    cells.push(c.trim().to_string());
                }
            } else if !l.is_empty() {
                if let Some(last) = cells.last_mut() {
                    last.push(' ');
                    last.push_str(l);
                }
            }
        }
        if !cells.is_empty() {
            rows.push(cells);
        }
    }
    rows
}

impl<'a> Ctx<'a> {
    /// {{Loc|Zone|x, y|...}} -> "(x, y)" so it survives stripping.
    fn locs_plain(&self, s: &str) -> String {
        static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let r = RE.get_or_init(|| re(r"\{\{Loc\|[^|}]*\|\s*([^|}]*?)\s*(?:\|[^}]*)?\}\}"));
        r.replace_all(s, "($1)").to_string()
    }

    /// Wiki text to plain lines: bullets and numbered lines kept as "• ", paragraphs as their own line.
    fn plain_lines(&self, body: &str) -> Vec<String> {
        let body = self.locs_plain(body);
        let mut out: Vec<String> = Vec::new();
        let mut in_table = false;
        let mut row: Vec<String> = Vec::new();
        for line in body.lines() {
            let l = line.trim();
            if l.starts_with("{|") {
                in_table = true;
                continue;
            }
            if in_table {
                if l.starts_with("|}") {
                    in_table = false;
                    if !row.is_empty() {
                        out.push(format!("• {}", row.join(" · ")));
                        row.clear();
                    }
                } else if l.starts_with("|-") {
                    if !row.is_empty() {
                        out.push(format!("• {}", row.join(" · ")));
                        row.clear();
                    }
                } else if let Some(rest) = l.strip_prefix('|') {
                    row.extend(rest.split("||").map(|c| self.strip(c)).filter(|c| !c.is_empty()));
                }
                continue;
            }
            if l.is_empty() || l.starts_with("{{CheckboxList") || l.starts_with("{{End") || l.starts_with("[[File:") || l.starts_with("[[Category:") {
                continue;
            }
            let (bullet, text) = match l.chars().next() {
                Some('*') | Some('#') => (true, l.trim_start_matches(|c| c == '*' || c == '#' || c == ':').trim()),
                Some(':') => (false, l.trim_start_matches(':').trim()),
                _ => (false, l),
            };
            let t = self.strip(text);
            if t.is_empty() {
                continue;
            }
            out.push(if bullet { format!("• {t}") } else { t });
        }
        out
    }

    /// The quest built from the standard epic layout, or None if the page doesn't use it.
    /// Returns (stages, "before you start" lines).
    fn std_stages(&self, content: &str, cls: &str, kind_q: &str) -> Option<(Vec<Value>, Vec<String>)> {
        static RES: std::sync::OnceLock<[Regex; 6]> = std::sync::OnceLock::new();
        let x = RES.get_or_init(|| {
            [
                re(r#"<li[^>]*data-eql-persist="([^"]*)"[^>]*>(.*?)</li>"#),
                re(r"^'''\s*(.+?)\s*'''\s*$"),
                re(r"(?i)\breceiv(?:e|es|ing)\s+(?:back\s+)?(?:the\s+|an?\s+|your\s+)?(?:'''\s*)?\[\[([^\]|#]+)"),
                re(r"(?i)^\s*(give|hand|turn|return|bring|show)\b"),
                re(r"(?i)^\s*(say|hail|ask|talk|tell|speak)\b"),
                re(r"(\d+)\s*(?:x\s*)?(?:'''\s*)?\[\[([^\]|#]+)"),
            ]
        });
        let checklist = h2_body(content, "Checklist")?;
        if !checklist.contains("data-eql-persist=\"step-") {
            return None;
        }
        // NPC -> spot, from the walkthrough's {{Loc}}s (the NPC linked before it on the same line)
        // every NPC named in the walkthrough, so a line that only writes "Mad Kaiaren" in bold still counts
        let walk = h2_body(content, "Walkthrough").unwrap_or("");
        let mut walk_npcs: Vec<String> = self.links_in(content).into_iter().filter(|t| self.kind(t) == Some("npc")).collect();
        walk_npcs.sort_by_key(|n| std::cmp::Reverse(n.len()));
        walk_npcs.dedup();
        let mut spots: Vec<(String, String, String)> = Vec::new(); // (npc, loc, the line, lowercased)
        for line in walk.lines() {
            for lm in self.r.loc_tpl.captures_iter(line) {
                let at = lm.get(0).unwrap().start();
                let npcs: Vec<String> = self.links_in(&line[..at]).into_iter().filter(|t| self.kind(t) == Some("npc")).collect();
                let plain = self.strip(line).to_lowercase();
                let who = npcs.last().cloned().or_else(|| self.links_in(line).into_iter().find(|t| self.kind(t) == Some("npc"))).or_else(|| {
                    let before = self.strip(&line[..at]).to_lowercase();
                    walk_npcs.iter().find(|n| before.contains(&n.to_lowercase())).cloned()
                });
                if let Some(w) = who {
                    spots.push((w, groups_join(&lm, 2, 4, true), plain));
                }
            }
        }
        // the spot for an NPC; with two spots ("mad" and "sane" Kaiaren) the one whose line shares the most words with the step
        let spot_for = |n: &str, step_text: &str| -> Option<String> {
            let c: Vec<&(String, String, String)> = spots.iter().filter(|s| s.0 == n).collect();
            if c.len() <= 1 {
                return c.first().map(|s| s.1.clone());
            }
            let nl = n.to_lowercase();
            let has = |line: &str, w: &str| line.split(|ch: char| !ch.is_alphanumeric()).any(|x| x == w);
            const COMMON: [&str; 24] = ["the", "and", "him", "her", "you", "your", "with", "then", "for", "from", "give", "gives", "receive", "only", "his", "its", "this", "that", "they", "them", "into", "back", "get", "has"];
            let words: Vec<String> = step_text.to_lowercase().split(|ch: char| !ch.is_alphanumeric()).filter(|w| w.len() >= 3 && !nl.contains(*w) && !COMMON.contains(w)).map(|w| w.to_string()).collect();
            // only the words that tell the spots apart count ("sane" vs "mad"): a word in every line says nothing
            let telling: Vec<&String> = words.iter().filter(|w| c.iter().any(|s| !has(&s.2, w))).collect();
            let mut best: Option<(usize, &(String, String, String))> = None;
            for s in &c {
                let score = telling.iter().filter(|w| has(&s.2, w)).count();
                if best.map(|b| score > b.0).unwrap_or(true) {
                    best = Some((score, *s));
                }
            }
            best.map(|b| b.1 .1.clone())
        };
        // walkthrough text per stage number
        let mut guide: HashMap<usize, Vec<String>> = HashMap::new();
        let mut extra_guide: Vec<(String, Vec<String>)> = Vec::new();
        {
            let head3 = re(r"(?m)^===\s*(.+?)\s*===\s*$");
            let heads: Vec<(usize, usize, String)> = head3.captures_iter(walk).map(|c| (c.get(0).unwrap().start(), c.get(0).unwrap().end(), c[1].to_string())).collect();
            for (i, (_, e, name)) in heads.iter().enumerate() {
                let end = heads.get(i + 1).map(|h| h.0).unwrap_or(walk.len());
                let lines = self.plain_lines(&walk[*e..end]);
                match stage_no(name) {
                    Some((n, _)) => guide.entry(n).or_default().extend(lines),
                    None => extra_guide.push((self.strip(name), lines)),
                }
            }
        }
        let npc_spot_for = |n: &str, t: &str| -> Value {
            match spot_for(n, t).or_else(|| self.npc_loc(n)) {
                Some(l) => json!([n, l, "known"]),
                None => Value::Null,
            }
        };
        let npc_spot = |n: &str| -> Value { npc_spot_for(n, "") };
        let link_kind = |s: &str, k: &str| -> Vec<String> { self.links_in(s).into_iter().filter(|t| self.kind(t) == Some(k)).collect() };
        let mut stages: Vec<Value> = Vec::new();
        // 1. items you can get any time
        if let Some(any) = h2_body(content, "Items You Can Get Any Time") {
            let mut steps: Vec<Value> = Vec::new();
            for cells in table_rows(any) {
                let Some(li) = x[0].captures(&cells[0]) else { continue };
                let raw = li[2].to_string();
                let who = cells.get(1).cloned().unwrap_or_default();
                let all_items: Vec<String> = self.links_in(&raw);
                if all_items.is_empty() {
                    // "The six report pages": nothing to link, still a thing to get
                    let zone = self.links_in(cells.get(2).map(|s| s.as_str()).unwrap_or("")).into_iter().next();
                    let st_no = cells.get(3).map(|c| self.strip(c)).unwrap_or_default();
                    steps.push(json!({"kind": "talk", "text": format!("Get {}{}", self.strip(&raw).to_lowercase().trim_start_matches("get ").to_string(), zone.as_ref().map(|z| format!(" in {z}")).unwrap_or_default()), "zone": zone,
                        "note": if st_no.is_empty() { Value::Null } else { json!(format!("Needed for stage {st_no}")) }}));
                    continue;
                }
                for item in all_items {
                let zcell = cells.get(2).cloned().unwrap_or_default();
                let st_no = cells.get(3).map(|c| self.strip(c)).unwrap_or_default();
                let mobs: Vec<String> = link_kind(&who, "npc");
                let zone = self.links_in(&zcell).into_iter().next().or_else(|| mobs.first().and_then(|m| self.npc_zone(m)));
                let who_t = self.strip(&who);
                let z_t = self.strip(&zcell);
                let mut how: Vec<Value> = Vec::new();
                let lw = who_t.to_lowercase();
                if lw.starts_with("forag") {
                    how.push(json!({"how": "forage", "zone": zone}));
                } else if lw.contains("on the ground") || lw.contains("ground spawn") {
                    how.push(json!({"how": "ground", "zone": zone, "detail": who_t}));
                } else if lw.contains("bought") || lw.starts_with("buy") || lw.contains("vendor") || lw.contains("merchant") {
                    how.push(json!({"how": "buy", "zone": zone, "npc": mobs.first(), "way": mobs.first().map(|m| npc_spot(m)).unwrap_or(Value::Null)}));
                } else if !mobs.is_empty() {
                    let way = mobs.iter().map(|m| npc_spot(m)).find(|w| !w.is_null()).unwrap_or(Value::Null);
                    how.push(json!({"how": "kill", "zone": zone, "mobs": mobs.iter().take(4).collect::<Vec<_>>(), "way": way}));
                }
                for h in self.item_how(&item, &zone.iter().cloned().collect::<Vec<_>>()) {
                    let dup = how.iter().any(|o| o["how"] == h["how"] && o["zone"] == h["zone"]);
                    if !dup {
                        how.push(h);
                    }
                }
                let count = x[5].captures(&raw).filter(|c| clean_link(&c[2]).as_deref() == Some(item.as_str())).and_then(|c| c[1].parse::<u64>().ok()).unwrap_or(1);
                // one step per item; the qualifier after it ("(Fi)") stays with it
                let mut text = if self.links_in(&raw).len() > 1 { item.clone() } else { self.strip(&raw) };
                if !who_t.is_empty() && who_t != "-" {
                    text.push_str(&format!(" - {who_t}"));
                }
                if !z_t.is_empty() {
                    text.push_str(&format!(" in {z_t}"));
                }
                steps.push(json!({"kind": "collect", "text": text, "item": item, "count": count, "zone": zone,
                    "note": if st_no.is_empty() { Value::Null } else { json!(format!("Needed for stage {st_no}")) },
                    "how": how}));
                }
            }
            if !steps.is_empty() {
                stages.push(json!({"name": "Items you can get any time", "giver": null, "reward": null, "summary": "",
                    "guide": "You don't need to be on a step of the quest to get these, so gather them whenever you like.", "steps": steps, "factions": []}));
            }
        }
        // 2. the checklist, stage by stage
        let first_real = stages.len();
        let mut cur: Option<usize> = None;
        for line in checklist.lines() {
            let l = line.trim();
            if let Some(b) = x[1].captures(l) {
                let (no, name) = match stage_no(&b[1]) {
                    Some((n, nm)) => (Some(n), if nm.is_empty() { format!("Stage {n}") } else { nm }),
                    None => (None, self.strip(&b[1])),
                };
                stages.push(json!({"name": name, "giver": null, "reward": null, "summary": "", "guide": "", "steps": [], "factions": [], "__no": no}));
                cur = Some(stages.len() - 1);
                continue;
            }
            for li in x[0].captures_iter(l) {
                let raw = li[2].to_string();
                let si = match cur {
                    Some(i) => i,
                    None => {
                        stages.push(json!({"name": "Steps", "giver": null, "reward": null, "summary": "", "guide": "", "steps": [], "factions": [], "__no": null}));
                        cur = Some(stages.len() - 1);
                        stages.len() - 1
                    }
                };
                let text = self.strip(&raw);
                let npcs = link_kind(&raw, "npc");
                let zones = link_kind(&raw, "zone");
                let reward = x[2].captures(&raw).and_then(|c| clean_link(&c[1])).filter(|t| self.kind(t) != Some("npc"));
                static GIVE: std::sync::OnceLock<[Regex; 2]> = std::sync::OnceLock::new();
                let give = GIVE.get_or_init(|| [re(r"(?i)\bgive\b"), re(r"(?i)^\s*(kill|loot|combine|forage)\b")]);
                let mut step = if x[3].is_match(&text) || (give[0].is_match(&text) && !npcs.is_empty() && !give[1].is_match(&text)) {
                    // "Give A and B to NPC in Zone and receive C"
                    let to = raw.find(" to ").unwrap_or(raw.len());
                    let npc = link_kind(&raw[to..], "npc").into_iter().next().or_else(|| npcs.first().cloned());
                    json!({"kind": "turnin", "text": text, "npc": npc, "reward": reward})
                } else if x[4].is_match(&text) {
                    json!({"kind": "talk", "text": text, "npc": npcs.first(), "reward": reward})
                } else {
                    // kill / loot / combine / forage ...: the item is the bold one, else the last item named
                    static BOLD: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
                    let bold = BOLD.get_or_init(|| re(r"'''\s*\[\[([^\]|#]+)"));
                    let items = link_kind(&raw, "item");
                    let item = bold.captures(&raw).and_then(|c| clean_link(&c[1])).filter(|t| self.kind(t) == Some("item")).or_else(|| reward.clone()).or_else(|| items.last().cloned());
                    match item {
                        Some(it) => {
                            let lt = text.to_lowercase();
                            let mut how: Vec<Value> = Vec::new();
                            if lt.starts_with("combine") || lt.contains(" combine ") {
                                how.push(json!({"how": "craft", "detail": text.clone()}));
                            } else if !npcs.is_empty() {
                                let zone = zones.first().cloned().or_else(|| npcs.iter().find_map(|m| self.npc_zone(m)));
                                let way = npcs.iter().map(|m| npc_spot(m)).find(|w| !w.is_null()).unwrap_or(Value::Null);
                                how.push(json!({"how": "kill", "zone": zone, "mobs": npcs.iter().take(4).collect::<Vec<_>>(), "way": way}));
                            }
                            let count = x[5].captures(&raw).filter(|c| clean_link(&c[2]).as_deref() == Some(it.as_str())).and_then(|c| c[1].parse::<u64>().ok()).unwrap_or(1);
                            json!({"kind": "collect", "text": text, "item": it, "count": count, "how": how})
                        }
                        None => json!({"kind": "talk", "text": text, "npc": npcs.first()}),
                    }
                };
                // where
                let npc = step["npc"].as_str().map(|s| s.to_string());
                let zone = zones.first().cloned().or_else(|| npc.as_deref().and_then(|n| self.npc_zone(n))).or_else(|| step["how"][0]["zone"].as_str().map(|s| s.to_string()));
                step["zone"] = json!(zone);
                if let Some(n) = &npc {
                    let w = npc_spot_for(n, &text);
                    if !w.is_null() {
                        step["way"] = w;
                    }
                } else if !step["how"][0]["way"].is_null() {
                    step["way"] = step["how"][0]["way"].clone();
                }
                if step["reward"].is_null() {
                    step.as_object_mut().unwrap().remove("reward");
                }
                if step["npc"].is_null() {
                    step.as_object_mut().unwrap().remove("npc");
                }
                stages[si]["steps"].as_array_mut().unwrap().push(step);
            }
        }
        // stage rewards (the last thing received), guides, and drop empty stages
        for st in stages.iter_mut().skip(first_real) {
            let steps = st["steps"].as_array().cloned().unwrap_or_default();
            // what the stage ends with: the last step's item or reward, else the last reward in it
            let last = steps.last();
            let rw = last
                .and_then(|s| if s["kind"] == "collect" { s["item"].as_str() } else { s["reward"].as_str() })
                .map(|x| x.to_string())
                .or_else(|| steps.iter().rev().find_map(|s| s["reward"].as_str().map(|x| x.to_string())));
            st["reward"] = json!(rw);
            if let Some(n) = st["__no"].as_u64() {
                if let Some(g) = guide.get(&(n as usize)) {
                    st["guide"] = json!(g.join("\n"));
                }
            }
        }
        stages.retain(|s| s["steps"].as_array().map(|a| !a.is_empty()).unwrap_or(false));
        // anything in the walkthrough that isn't a stage ("If Something Doesn't Drop") goes on the last stage
        if let Some(last) = stages.last_mut() {
            for (name, lines) in &extra_guide {
                if lines.is_empty() {
                    continue;
                }
                let g = last["guide"].as_str().unwrap_or("").to_string();
                last["guide"] = json!(format!("{g}{}{name}:\n{}", if g.is_empty() { "" } else { "\n\n" }, lines.join("\n")));
            }
        }
        // faction requirements: a table naming who, which stage, and (sometimes) the faction
        let mut before: Vec<String> = Vec::new();
        if let Some(fb) = h2_body(content, "Faction Requirements") {
            let head = fb.lines().find(|l| l.trim_start().starts_with('!')).unwrap_or("").to_lowercase();
            let has_fac = head.contains("faction");
            let rank = ["scowls", "threatening", "dubious", "apprehensive", "indifferent", "amiable", "kindly", "warmly", "ally"];
            for cells in table_rows(fb) {
                let who = self.strip(&cells[0]);
                let st_no = stage_no(&who.split('(').nth(1).unwrap_or("").replace(')', "")).map(|s| s.0);
                let need_i = if has_fac { 2 } else { 1 };
                let need = cells.get(need_i).map(|c| self.strip(c)).unwrap_or_default();
                let how = cells.get(need_i + 1).map(|c| self.strip(c)).unwrap_or_default();
                let con = need.to_lowercase().split_whitespace().find(|w| rank.contains(w)).map(|s| s.to_string());
                let facs: Vec<String> = if has_fac { cells.get(1).map(|c| self.links_in(c)).unwrap_or_default() } else { vec![] };
                let text = format!("{who}: {need}{}", if how.is_empty() { String::new() } else { format!(" - {how}") });
                if let (Some(con), false) = (&con, facs.is_empty()) {
                    // attach to that stage (the Nth checklist stage)
                    let target = st_no.and_then(|n| stages.iter().position(|s| s["__no"].as_u64() == Some(n as u64)));
                    let idx = target.unwrap_or(first_real.min(stages.len().saturating_sub(1)));
                    for f in &facs {
                        if let Some(s) = stages.get_mut(idx) {
                            let list = s["factions"].as_array_mut().unwrap();
                            let ri = |c: &str| rank.iter().position(|x| *x == c).unwrap_or(0);
                            match list.iter_mut().find(|e| e["faction"].as_str() == Some(f.as_str())) {
                                // one line per faction: the highest standing any NPC of this stage needs
                                Some(e) => {
                                    if ri(con) > ri(e["con"].as_str().unwrap_or("")) {
                                        *e = json!({"faction": f, "con": con, "high": false, "text": take(&text, 200)});
                                    }
                                }
                                None => list.push(json!({"faction": f, "con": con, "high": false, "text": take(&text, 200)})),
                            }
                        }
                    }
                }
                before.push(format!("Faction: {text}"));
            }
            for l in self.plain_lines(fb.split("{|").next().unwrap_or("")) {
                before.insert(0, l);
            }
            if let Some(after) = fb.rsplit("|}").next().filter(|_| fb.contains("|}")) {
                before.extend(self.plain_lines(after));
            }
        }
        if let Some(bs) = h2_body(content, "Before You Start") {
            before.extend(self.plain_lines(bs));
        }
        let _ = (cls, kind_q);
        for s in stages.iter_mut() {
            s.as_object_mut().unwrap().remove("__no");
        }
        Some((stages, before))
    }
}

impl<'a> Ctx<'a> {
    /// A page written as sections of "Turn these in to [[NPC]]" followed by item bullets
    /// ("* 4x [[Gnoll Pup Scalp]]s - where", "*1 - [[Snake Fang]] - where", "* Yellow Headband - From prior Quest").
    fn list_stages(&self, content: &str) -> Vec<Value> {
        static RES: std::sync::OnceLock<[Regex; 8]> = std::sync::OnceLock::new();
        let x = RES.get_or_init(|| {
            [
                re(r"(?m)^==\s*([^=].*?)\s*==\s*$"),
                re(r"(?i)^(sections?|faction|rewards?|related quests?|see also|additional information|checklist|notes?|blue and black.*|purple,\s*blue.*)$"),
                re(r"(?i)^(attention|warning|reminder|important|note)\b"),
                re(r"(?i)(?:turn|give|bring|hand)\b[^\n]{0,60}?\b(?:to|him)\s+(?:'''\s*)?(?:\[\[([^\]|]+)(?:\|[^\]]*)?\]\]|([A-Z][A-Za-z`' ]{3,40}?))(?:\s*'''|\s+in\b|\s*:|\s*$)"),
                re(r"^([*#]+)\s*(?:(\d+)\s*(?:x\b)?\s*(?:-\s*)?)?(.*)$"),
                re(r"(?i)\b(?:receive|recieve)\b[^\n]*?\[\[([^\]|]+)"),
                re(r"(?i)\bproduces?\s+(?:the\s+)?\[\[([^\]|]+)"),
                re(r"^\s*(?:'''\s*)?\[\[([^\]|]+)(?:\|[^\]]*)?\]\]"),
            ]
        });
        let npc_by_lower = |t: &str| -> Option<String> {
            let tl = t.trim().to_lowercase();
            self.lp.keys().find(|k| k.to_lowercase() == tl && self.kind(k) == Some("npc")).cloned()
        };
        let heads: Vec<(usize, usize, String)> = x[0].captures_iter(content).map(|c| (c.get(0).unwrap().start(), c.get(0).unwrap().end(), c[1].to_string())).collect();
        // (name, body) with ATTENTION-style headings folded into the stage above
        let mut secs: Vec<(String, String)> = Vec::new();
        for (i, (_, e, h)) in heads.iter().enumerate() {
            let end = heads.get(i + 1).map(|n| n.0).unwrap_or(content.len());
            let body = &content[*e..end];
            let name = self.strip(h);
            if x[2].is_match(&name) {
                if let Some(last) = secs.last_mut() {
                    last.1.push('\n');
                    last.1.push_str(body);
                }
                continue;
            }
            if x[1].is_match(&name) {
                continue;
            }
            secs.push((name, body.to_string()));
        }
        let mut stages: Vec<Value> = Vec::new();
        let mut giver: Option<String> = None;
        for (name, body) in secs {
            // who takes the items: the heading's NPC, else the NPC the section names for the turn-in
            let heading_npc = npc_by_lower(&name);
            let mut g: Option<String> = None;
            for c in x[3].captures_iter(&body) {
                let cand = c.get(1).and_then(|m| clean_link(m.as_str())).or_else(|| c.get(2).and_then(|m| npc_by_lower(m.as_str())));
                if let Some(n) = cand.filter(|n| self.kind(n) == Some("npc")) {
                    g = Some(n);
                    break;
                }
            }
            if let Some(n) = heading_npc.clone().or(g) {
                giver = Some(n);
            }
            let mut steps: Vec<Value> = Vec::new();
            if let Some(gv) = &giver {
                steps.push(json!({"kind": "talk", "text": format!("Hail {gv}"), "npc": gv, "zone": self.npc_zone(gv), "way": self.npc_loc(gv).map(|l| json!([gv, l, "known"])).unwrap_or(Value::Null)}));
            }
            let mut parent_item: Option<String> = None;
            for line in body.lines() {
                let l = line.trim();
                let Some(b) = x[4].captures(l) else { continue };
                let depth = b[1].len();
                let rest = b[3].trim().to_string();
                if rest.is_empty() || rest.to_lowercase().starts_with("your faction") || rest.starts_with("[[Category") {
                    continue;
                }
                let count = b.get(2).and_then(|m| m.as_str().parse::<u64>().ok()).unwrap_or(1);
                let (item, linked) = match x[7].captures(&rest) {
                    Some(c) => (clean_link(&c[1]), true),
                    None => (Some(self.strip(rest.split(" - ").next().unwrap_or(&rest)).trim_matches(|c: char| c == '.' || c == ' ').to_string()).filter(|s| !s.is_empty() && s.len() < 50), false),
                };
                let Some(item) = item else { continue };
                // items, and also songs / spells bought from a vendor (their pages aren't filed as items)
                if linked && matches!(self.kind(&item), Some("npc") | Some("zone") | Some("quest")) {
                    continue;
                }
                let note_raw = rest.splitn(2, " - ").nth(1).unwrap_or("");
                let mut note = take(&self.strip(&self.locs_plain(note_raw)), 240);
                if depth > 1 {
                    if let Some(p) = &parent_item {
                        note = format!("For the {p}{}{note}", if note.is_empty() { "" } else { ". " });
                    }
                } else {
                    parent_item = Some(item.clone());
                }
                let how = if linked { self.item_how(&item, &[]) } else { vec![] };
                let zone = how.iter().find_map(|h| h["zone"].as_str().map(|s| s.to_string()));
                steps.push(json!({"kind": "collect", "text": if count > 1 { format!("{count}x {item}") } else { item.clone() }, "item": item, "count": count, "zone": zone,
                    "note": if note.is_empty() { Value::Null } else { json!(note) }, "how": how}));
            }
            if steps.iter().all(|s| s["kind"] != "collect") {
                continue;
            }
            let reward = x[6].captures(&body).or_else(|| x[5].captures(&body)).and_then(|c| clean_link(&c[1])).or_else(|| (self.kind(&name) == Some("item")).then(|| name.clone()));
            let combine = x[6].is_match(&body) || body.to_lowercase().contains("for the combine");
            if combine {
                if let Some(rw) = &reward {
                    steps.push(json!({"kind": "collect", "text": format!("Combine everything above to make the {rw}"), "item": rw, "count": 1, "how": [{"how": "craft", "detail": "Tailoring combine in a sewing kit"}]}));
                }
                // a combine has no NPC to talk to
                steps.retain(|s| s["kind"] != "talk");
            } else if let Some(gv) = &giver {
                steps.push(json!({"kind": "turnin", "text": format!("Give the items to {gv}{}", reward.as_ref().map(|r| format!(" and receive the {r}")).unwrap_or_default()),
                    "npc": gv, "zone": self.npc_zone(gv), "reward": reward, "way": self.npc_loc(gv).map(|l| json!([gv, l, "known"])).unwrap_or(Value::Null)}));
            }
            stages.push(json!({"name": name, "giver": if combine { Value::Null } else { json!(giver) }, "reward": reward, "summary": "", "guide": "", "steps": steps,
                "factions": self.faction_reqs(&body, "Monk", "class")}));
        }
        stages
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    struct NoNet;
    impl Fetch for NoNet {
        fn get(&self, _: &str) -> Result<String, String> {
            Err("offline".into())
        }
    }
    fn page(cat: &str) -> Page {
        Page { content: String::new(), cats: vec![cat.to_string()] }
    }

    #[test]
    fn helpers() {
        assert_eq!(stage_no("Stage 3: Fist of Fire"), Some((3, "Fist of Fire".to_string())));
        assert_eq!(stage_no("Fist of Fire"), None);
        let c = "== A ==\none\n== Checklist ==\ntwo\n=== Sub ===\nthree\n== B ==\nfour";
        assert_eq!(h2_body(c, "Checklist").map(|s| s.trim().to_string()), Some("two\n=== Sub ===\nthree".to_string()));
        let t = "{| class=\"wikitable\"\n! Who !! Need\n|-\n| [[Telin]] (Stage 1) || Amiable\n|-\n| [[Kinlo]] (Stage 3) || Apprehensive\n|}";
        let rows = table_rows(t);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1][1], "Apprehensive");
    }

    #[test]
    fn standard_layout() {
        let content = "== Items You Can Get Any Time ==\n{{CheckboxList}}\n{| class=\"wikitable\"\n! Item !! NPC !! Zone !! Stage\n|-\n| <ul><li data-eql-persist=\"anytime-a\">[[Envy]] and [[Woe]]</li></ul>\n| [[Glaron]] || [[Rathe Mountains]] || 2\n|}\n{{End}}\n\
== Checklist ==\n{{CheckboxList}}\n'''Stage 1: The Start'''\n<ul>\n<li data-eql-persist=\"step-1\">Say '''hello''' to [[Bob]] in [[Rathe Mountains]]</li>\n<li data-eql-persist=\"step-2\">Kill [[Glaron]] and loot the '''[[Envy]]'''</li>\n</ul>\n\n'''Stage 2: The End'''\n<ul>\n<li data-eql-persist=\"step-3\">Go to [[Bob]] and give him the [[Envy]] and [[Woe]]. Receive the '''[[Prize]]'''</li>\n</ul>\n{{End}}\n\
== Walkthrough ==\n=== Stage 1: The Start ===\n[[Bob]] stands at {{Loc|Rathe Mountains|100, 200}}.\n=== Stage 2: The End ===\nHand it all in.\n";
        let mut lp = HashMap::new();
        for (t, c) in [("Envy", "Items"), ("Woe", "Items"), ("Prize", "Items"), ("Bob", "NPCs"), ("Glaron", "NPCs"), ("Rathe Mountains", "Zones")] {
            lp.insert(t.to_string(), page(c));
        }
        let cx = Ctx { r: R::new(), lp, zones: HashMap::new(), http: &NoNet };
        let (st, _) = cx.std_stages(content, "Shaman", "epic").expect("standard layout");
        assert_eq!(st.len(), 3, "{st:#?}");
        // both items in one any-time row become two steps
        assert_eq!(st[0]["steps"].as_array().unwrap().len(), 2);
        assert_eq!(st[1]["name"], "The Start");
        assert_eq!(st[1]["steps"][0]["kind"], "talk");
        assert_eq!(st[1]["steps"][0]["way"][1], "100, 200");
        assert_eq!(st[1]["steps"][1]["kind"], "collect");
        assert_eq!(st[1]["steps"][1]["item"], "Envy");
        assert_eq!(st[1]["reward"], "Envy");
        // "Go to Bob and give him ..." is a hand-in
        assert_eq!(st[2]["steps"][0]["kind"], "turnin");
        assert_eq!(st[2]["reward"], "Prize");
        assert!(st[1]["guide"].as_str().unwrap().contains("(100, 200)"));
        assert!(cx.std_stages("== Checklist ==\n* nothing new", "Shaman", "epic").is_none());
    }

    #[test]
    fn turnin_lists() {
        let content = "== White Headband ==\nTurn these in to '''Phin Esrinap''' in Qeynos.\n* 4x [[Gnoll Pup Scalp]]s - gnoll pups outside Qeynos\n\n== Yellow Headband ==\nTurn these in to '''Phin Esrinap''' in Qeynos.\n* 3x [[Putrid Rib Bone]]s - skeletons\n* 1 White Headband - From Prior Quest\n\
== ATTENTION: DO NOT TURN INTO SOMEONE ELSE ==\n* [[Bat Wing]] - bats\n== The Robe ==\n'''For the combine you will need the following:'''\n* [[Needle]]\n* [[Shadow Silk]]\n**1 x [[Silk Swatch]] - spiders\nThis produces the [[Robe]].\n== Related Quests ==\n* [[Other]]\n";
        let mut lp = HashMap::new();
        for (t, c) in [("Gnoll Pup Scalp", "Items"), ("Putrid Rib Bone", "Items"), ("Bat Wing", "Items"), ("Needle", "Items"), ("Shadow Silk", "Items"), ("Silk Swatch", "Items"), ("Robe", "Items"), ("Phin Esrinap", "NPCs"), ("Other", "Quests")] {
            lp.insert(t.to_string(), page(c));
        }
        let cx = Ctx { r: R::new(), lp, zones: HashMap::new(), http: &NoNet };
        let st = cx.list_stages(content);
        assert_eq!(st.len(), 3, "{st:#?}");
        let w = st[0]["steps"].as_array().unwrap();
        assert_eq!(w[0]["kind"], "talk");
        assert_eq!(w[1]["count"], 4);
        assert_eq!(w[2]["npc"], "Phin Esrinap");
        // the unlinked prior headband counts, and the ATTENTION section folds into the stage above
        let y: Vec<&str> = st[1]["steps"].as_array().unwrap().iter().filter_map(|s| s["item"].as_str()).collect();
        assert_eq!(y, vec!["Putrid Rib Bone", "White Headband", "Bat Wing"]);
        // a combine: no NPC, the sub-ingredient says what it's for, the last step makes the robe
        let r = st[2]["steps"].as_array().unwrap();
        assert!(r.iter().all(|s| s["kind"] != "talk"));
        assert!(r[2]["note"].as_str().unwrap().starts_with("For the Shadow Silk"));
        assert_eq!(r.last().unwrap()["item"], "Robe");
        assert_eq!(st[2]["reward"], "Robe");
    }

    #[test]
    fn page_check_rules() {
        assert_eq!(zone_key("The Northern Plains of Karana"), zone_key("Northern Karana"));
        assert_eq!(zone_key("South Karana"), zone_key("Southern Karana"));
        assert_eq!(zone_key("Tormar's Terrorfields"), zone_key("Tomar's Terrorfields"));
        let t = "| location = (1, 2) | description = Note: Both are level 55 and cannot be attacked as of 7/31/2026 | AC = 5";
        assert_eq!(excerpt(t, t.find("cannot").unwrap()), "Note: Both are level 55 and cannot be attacked as of 7/31/2026");
        let mut lp = HashMap::new();
        lp.insert("Lativ".to_string(), Page { content: "| description = This version of Lativ cannot be attacked unless you hand him the Seal".into(), cats: vec!["NPCs".into()] });
        lp.insert("Thena".to_string(), Page { content: "| description = (Note: cannot be attacked or cast on as of 7/31/2026)".into(), cats: vec!["NPCs".into()] });
        lp.insert("Golem".to_string(), Page { content: "Note: \"A Bone Golem\" does not spawn on EQL servers when Kazen Fecae is killed.".into(), cats: vec!["NPCs".into()] });
        lp.insert("Gimblox".to_string(), Page { content: "This room has a throne, but he does not spawn on it.".into(), cats: vec!["NPCs".into()] });
        let cx = Ctx { r: R::new(), lp, zones: HashMap::new(), http: &NoNet };
        assert!(cx.npc_trouble("Lativ", true).is_none(), "\"unless\" is a quest step");
        assert!(cx.npc_trouble("Thena", true).is_some());
        assert!(cx.npc_trouble("Thena", false).is_none(), "talking to someone you can't attack is fine");
        assert!(cx.npc_trouble("Golem", false).is_some());
        assert!(cx.npc_trouble("Gimblox", true).is_none());
    }

    #[test]
    fn shipped_data() {
        let d: Value = serde_json::from_str(crate::quests::BUILTIN).unwrap();
        let qs = d["quests"].as_array().unwrap();
        let q = |id: &str| qs.iter().find(|q| q["id"] == id).unwrap_or_else(|| panic!("{id}"));
        for c in EPICS {
            let e = q(&format!("epic_{}", c.to_lowercase().replace(' ', "_")));
            assert_eq!(e["layout"], "standard", "{c}");
            assert!(e["stages"].as_array().unwrap().len() >= 4, "{c}");
        }
        let kids: Vec<&str> = qs.iter().filter(|x| x["parent"] == "epic_monk").map(|x| x["id"].as_str().unwrap()).collect();
        assert_eq!(kids, vec!["mnk_headbands", "mnk_sashes", "mnk_lost_circle"]);
        assert_eq!(q("mnk_headbands")["stages"].as_array().unwrap().last().unwrap()["reward"], "Purple Headband");
        assert_eq!(q("mnk_sashes")["stages"].as_array().unwrap().last().unwrap()["reward"], "Red Sash of Order");
        assert_eq!(q("mnk_lost_circle")["stages"].as_array().unwrap().last().unwrap()["reward"], "Robe of the Lost Circle");
        let sh = q("mnk_shackles")["stages"].as_array().unwrap();
        let t7 = sh.iter().find(|s| s["name"].as_str().unwrap().contains("Tynnonium")).unwrap();
        assert!(t7["steps"].as_array().unwrap().iter().any(|s| s["item"] == "Mark of Clarity"));
        assert!(!sh.iter().any(|s| s["name"] == "Tome solutions"));
        // the Kaiaren hand-ins: the right spots, and the warning on the last one
        let mk = q("epic_monk")["stages"].as_array().unwrap().last().unwrap()["steps"].as_array().unwrap().clone();
        assert_eq!(mk[0]["way"][1], "-1609, -2679");
        assert_eq!(mk[1]["way"][1], "305, 2470");
        assert_eq!(mk[2]["way"][1], "305, 2470");
        assert!(mk[2]["warn"].as_str().unwrap().contains("NOT the fangs"));
    }
}

// ---------------------------------------------------------------------------------------------
// One step deeper: every quest step checked against the wiki pages of its NPCs and items.
// What a page says that the quest page doesn't (an NPC that can't be attacked, a Lore item a step
// wants several of, an NPC in a different zone or far from the step's spot) goes on the step as a
// "check" and into the build's report.
// ---------------------------------------------------------------------------------------------

/// A short excerpt around a match: the sentence it's in, plain text, without template field junk.
fn excerpt(text: &str, at: usize) -> String {
    let stop = |c: char| c == '.' || c == '\n' || c == '|';
    let start = text[..at].rfind(stop).map(|i| i + 1).unwrap_or(0);
    let end = text[at..].find(stop).map(|i| at + i).unwrap_or(text.len());
    let s = text[start..end].trim().trim_start_matches(|c: char| c == '(' || c == ':' || c == ' ').trim_end_matches(|c: char| c == ')' || c == ' ');
    let s = s.split_once("description =").map(|x| x.1.trim()).unwrap_or(s);
    take(s, 180)
}

/// A zone name for comparing: lower case, no "the", South/Southern and the like the same.
fn zone_key(z: &str) -> String {
    let z = z.to_lowercase();
    let z = z.trim_start_matches("the ");
    let k: String = z.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    k.replace("southern", "south").replace("northern", "north").replace("eastern", "east").replace("western", "west").replace("tormar", "tomar").replace("plainsof", "")
}

impl<'a> Ctx<'a> {
    /// What an NPC's own page says about it not being there (doesn't spawn on EQL, not in game, removed),
    /// and - when you'd have to kill it (`fight`) - about it not being attackable.
    fn npc_trouble(&self, n: &str, fight: bool) -> Option<String> {
        static RES: std::sync::OnceLock<[Regex; 2]> = std::sync::OnceLock::new();
        let r = RES.get_or_init(|| {
            [
                re(r"(?i)does(?:n't| not) spawn (?:on|in) (?:eql|everquest legends|legends)|not in (?:the )?game|not (?:yet )?(?:available|implemented) (?:in|on) (?:eql|legends|everquest legends)|has been removed|was removed from|no longer spawns"),
                re(r"(?i)(?:cannot|can't|can not) be (?:attacked|killed|engaged|fought)"),
            ]
        });
        let p = self.lp.get(n)?;
        let plain = self.strip(&p.content);
        if let Some(m) = r[0].find(&plain) {
            return Some(excerpt(&plain, m.start()));
        }
        if fight {
            for m in r[1].find_iter(&plain) {
                // "cannot be attacked unless you hand him the Seal" is a quest step, not a blocker
                if !plain[m.end()..].trim_start().to_lowercase().starts_with("unless") {
                    return Some(excerpt(&plain, m.start()));
                }
            }
        }
        None
    }

    /// Every zone an NPC's page names ("[[Lake Rathetear]] / [[Timorous Deep]]").
    fn npc_zones(&self, t: &str) -> Vec<String> {
        static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let r = RE.get_or_init(|| re(r"\|\s*zone\s*=\s*(.+)"));
        let Some(p) = self.lp.get(t) else { return vec![] };
        let Some(c) = r.captures(&p.content) else { return vec![] };
        let ls: Vec<String> = self.r.link.captures_iter(&c[1]).filter_map(|x| clean_link(x.get(2).map(|m| m.as_str()).unwrap_or(&x[1]))).collect();
        if !ls.is_empty() {
            return ls;
        }
        let s = self.strip(&c[1]);
        if s.is_empty() { vec![] } else { vec![s] }
    }

    /// What an item's own page says about it no longer being available.
    fn item_trouble(&self, t: &str) -> Option<String> {
        static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        let r = RE.get_or_init(|| re(r"(?i)no longer (?:drops|available|obtainable|in (?:the )?game)|not (?:currently )?obtainable|cannot be obtained|can't be obtained|isn't available|not available (?:yet|in eql|on legends|in legends)|removed from (?:the )?game"));
        let p = self.lp.get(t)?;
        let plain = self.strip(&p.content);
        let m = r.find(&plain)?;
        Some(excerpt(&plain, m.start()))
    }

    /// The item is Lore (you can only hold one): "LORE ITEM" or a bare LORE in its stats ("Lore Equipped" doesn't count).
    fn item_lore(&self, t: &str) -> bool {
        let Some(p) = self.lp.get(t) else { return false };
        let stats = block_of(&self.r, &p.content, "statsblock").unwrap_or_default();
        let words: Vec<&str> = stats.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
        words.iter().enumerate().any(|(i, w)| *w == "LORE" && words.get(i + 1).map(|n| !n.eq_ignore_ascii_case("equipped")).unwrap_or(true))
    }

    /// Check every step of every quest against its NPC and item pages. Returns report lines.
    fn page_checks(&self, quests: &mut [Value]) -> Vec<String> {
        let mut report: Vec<String> = Vec::new();
        for q in quests.iter_mut() {
            let qname = q["name"].as_str().unwrap_or("").to_string();
            for st in q["stages"].as_array_mut().into_iter().flatten() {
                let sname = st["name"].as_str().unwrap_or("").to_string();
                for x in st["steps"].as_array_mut().into_iter().flatten() {
                    let mut checks: Vec<String> = Vec::new();
                    // the NPC you go to
                    if let Some(n) = x["npc"].as_str().map(|s| s.to_string()) {
                        if self.kind(&n) == Some("npc") {
                            if let Some(t) = self.npc_trouble(&n, false) {
                                checks.push(format!("{n}'s wiki page: \"{t}\""));
                            }
                            let nz = self.npc_zones(&n);
                            if let Some(sz) = x["zone"].as_str().map(|s| s.to_string()) {
                                let a = zone_key(&sz);
                                let fits = nz.iter().map(|z| zone_key(z)).any(|b| b.is_empty() || a.contains(&b) || b.contains(&a));
                                // a step that names its zone itself knows best (Marl Kastane turns up in City of Mist)
                                let low = x["text"].as_str().unwrap_or("").to_lowercase();
                                const PLAIN: [&str; 9] = ["temple", "plains", "mountains", "city", "castle", "forest", "woods", "island", "lake"];
                                let said = zone_key(&low).contains(&a)
                                    || sz.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w.len() >= 5 && !PLAIN.contains(&w) && low.contains(w));
                                if !a.is_empty() && !nz.is_empty() && !fits && !said {
                                    if nz.len() == 1 {
                                        // the quest page didn't say where: the NPC's own page does
                                        x["zone"] = json!(nz[0]);
                                        if x["way"][0].as_str() == Some(n.as_str()) && self.npc_loc(&n).is_none() {
                                            x["way"] = Value::Null;
                                        }
                                        report.push(format!("{qname} › {sname} › {}: zone {sz} -> {} (from {n}'s wiki page)", take(x["text"].as_str().unwrap_or(""), 60), nz[0]));
                                    } else {
                                        checks.push(format!("{n}'s wiki page puts them in {}, not {sz}", nz.join(" / ")));
                                    }
                                }
                            }
                        }
                    }
                    // the item you collect
                    if x["kind"] == "collect" {
                        if let Some(it) = x["item"].as_str().map(|s| s.to_string()) {
                            if let Some(t) = self.item_trouble(&it) {
                                checks.push(format!("{it}'s wiki page: \"{t}\""));
                            }
                            if x["count"].as_u64().unwrap_or(1) > 1 && self.item_lore(&it) {
                                checks.push(format!("{it} is Lore on its wiki page, so you can only hold one of the same item. If the ones you need are different versions with the same name, you can carry them all - check in game before farming more"));
                            }
                            // kill sources whose NPC can't be fought: say so, and drop them when there's another way
                            if let Some(how) = x["how"].as_array_mut() {
                                let mut bad: Vec<usize> = Vec::new();
                                for (i, h) in how.iter().enumerate() {
                                    if h["how"] != "kill" {
                                        continue;
                                    }
                                    let mobs: Vec<String> = h["mobs"].as_array().into_iter().flatten().filter_map(|m| m.as_str().map(|s| s.to_string())).collect();
                                    if mobs.is_empty() {
                                        continue;
                                    }
                                    let troubled: Vec<(String, String)> = mobs.iter().filter_map(|m| self.npc_trouble(m, true).map(|t| (m.clone(), t))).collect();
                                    if troubled.len() == mobs.len() {
                                        for (m, t) in &troubled {
                                            checks.push(format!("drops from {m}, but {m}'s wiki page says: \"{t}\""));
                                        }
                                        bad.push(i);
                                    }
                                }
                                if !bad.is_empty() && bad.len() < how.len() {
                                    for i in bad.into_iter().rev() {
                                        how.remove(i);
                                    }
                                }
                            }
                        }
                    }
                    checks.dedup();
                    if !checks.is_empty() {
                        for c in &checks {
                            report.push(format!("{qname} › {sname} › {}: {c}", take(x["text"].as_str().unwrap_or(""), 60)));
                        }
                        x["checks"] = json!(checks);
                    }
                }
            }
        }
        report
    }
}
