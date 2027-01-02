//! EQL Quest Finder - lookup engine and game-file helpers.
//!
//! Lookup order: EQL Wiki (eqlwiki.com, MediaWiki API) first, then Allakhazam
//! (public quest-item index + item pages) for items the EQL wiki marks as quest
//! items but has no quest for, or doesn't know at all.

pub mod game;
pub mod wikisign;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const EQL_BASE: &str = "https://eqlwiki.com";
pub const EQL_API: &str = "https://eqlwiki.com/api.php";
pub const ZAM_BASE: &str = "https://everquest.allakhazam.com";
const USER_AGENT: &str = "EQLQuestFinder/1.0 (personal inventory helper)";
const CACHE_TTL_SECS: f64 = 7.0 * 24.0 * 3600.0;

// ---------------------------------------------------------------------------
// Data
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Role {
    TurnIn,
    Reward,
    TurnInAndReward,
    Related,
}

impl Role {
    pub fn label(&self) -> &'static str {
        match self {
            Role::TurnIn => "Turn in",
            Role::Reward => "Reward",
            Role::TurnInAndReward => "Turn in + reward",
            Role::Related => "Related",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Quest {
    pub title: String,
    pub url: String,
    pub role: Role,
    pub giver: String,
    pub zone: String,
    pub level: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct LookupResult {
    pub source: String,
    pub caveat: String,
    pub item: String,
    pub url: String,
    pub quest_item: bool,
    pub notes: String,
    pub quests: Vec<Quest>,
    pub not_found: bool,
}

impl LookupResult {
    /// Not flagged as a quest item and only ever appears as a quest *reward*
    /// (e.g. Backpack, Ration) - usually noise when scanning your bags.
    pub fn reward_only(&self) -> bool {
        !self.quest_item && !self.quests.is_empty() && self.quests.iter().all(|q| q.role == Role::Reward)
    }

    /// Worth showing: has a quest, is flagged as a quest item, or notes mention quests.
    pub fn is_questy(&self) -> bool {
        !self.quests.is_empty() || self.quest_item || self.notes.to_lowercase().contains("quest")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct QuestPage {
    title: String,
    exists: bool,
    content: String,
    giver: String,
    zone: String,
    level: String,
}

// ---------------------------------------------------------------------------
// HTTP + cache
// ---------------------------------------------------------------------------

pub trait Fetch: Send + Sync {
    fn get(&self, url: &str) -> Result<String, String>;
}

/// Offline mode (Settings > Data & updates): nothing in the app reaches the internet.
static OFFLINE: AtomicBool = AtomicBool::new(false);

pub fn offline() -> bool {
    OFFLINE.load(Ordering::SeqCst)
}

pub fn set_offline(on: bool) {
    OFFLINE.store(on, Ordering::SeqCst);
}

pub const OFFLINE_MSG: &str = "Offline Only Mode is on (Settings > Data & updates) - turn it off to download this";

pub struct HttpFetch {
    agent: ureq::Agent,
    /// for signed wiki requests: no redirects
    signed: ureq::Agent,
}

impl HttpFetch {
    pub fn new() -> Self {
        let build = || ureq::AgentBuilder::new().timeout(Duration::from_secs(12)).user_agent(USER_AGENT).try_proxy_from_env(true);
        HttpFetch { agent: build().build(), signed: build().redirects(0).build() }
    }
}

impl Default for HttpFetch {
    fn default() -> Self {
        Self::new()
    }
}

impl Fetch for HttpFetch {
    fn get(&self, url: &str) -> Result<String, String> {
        if offline() {
            return Err(OFFLINE_MSG.into());
        }
        if wikisign::covers(url) {
            return wikisign::get(&self.signed, url);
        }
        let mut last = String::new();
        for attempt in 0..2u64 {
            match self.agent.get(url).call() {
                Ok(resp) => return resp.into_string().map_err(|e| e.to_string()),
                Err(ureq::Error::Status(code, _)) => {
                    last = format!("HTTP {code} for {url}");
                    if ![429, 500, 502, 503, 504].contains(&code) {
                        return Err(last);
                    }
                }
                Err(e) => last = format!("Could not reach {url}: {e}"),
            }
            std::thread::sleep(Duration::from_millis(1200 * (attempt + 1)));
        }
        Err(last)
    }
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

#[derive(Serialize, Deserialize)]
struct CacheEntry {
    t: f64,
    v: Value,
}

pub struct Cache {
    path: Option<PathBuf>,
    data: Mutex<HashMap<String, CacheEntry>>,
    dirty: Mutex<bool>,
}

impl Cache {
    pub fn new(path: Option<PathBuf>) -> Self {
        let data = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Cache { path, data: Mutex::new(data), dirty: Mutex::new(false) }
    }

    fn get<T: for<'de> Deserialize<'de>>(&self, key: &str) -> Option<T> {
        let d = self.data.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.get(key)?;
        if now() - e.t > CACHE_TTL_SECS {
            return None;
        }
        serde_json::from_value(e.v.clone()).ok()
    }

    /// Like get, but also hands back expired entries: (value, still fresh?)
    fn get_any<T: for<'de> Deserialize<'de>>(&self, key: &str) -> Option<(T, bool)> {
        let d = self.data.lock().unwrap_or_else(|e| e.into_inner());
        let e = d.get(key)?;
        let fresh = now() - e.t <= CACHE_TTL_SECS;
        serde_json::from_value(e.v.clone()).ok().map(|v| (v, fresh))
    }

    fn set<T: Serialize>(&self, key: &str, v: &T) {
        if let Ok(v) = serde_json::to_value(v) {
            self.data.lock().unwrap_or_else(|e| e.into_inner()).insert(key.to_string(), CacheEntry { t: now(), v });
            *self.dirty.lock().unwrap_or_else(|e| e.into_inner()) = true;
        }
    }

    pub fn save(&self) {
        let Some(path) = &self.path else { return };
        let mut dirty = self.dirty.lock().unwrap_or_else(|e| e.into_inner());
        if !*dirty {
            return;
        }
        let json = {
            let d = self.data.lock().unwrap_or_else(|e| e.into_inner());
            serde_json::to_string(&*d)
        };
        if let Ok(json) = json {
            let tmp = path.with_extension("tmp");
            if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, path).is_ok() {
                *dirty = false;
            }
        }
    }

    pub fn clear(&self) {
        self.data.lock().unwrap_or_else(|e| e.into_inner()).clear();
        *self.dirty.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.save();
    }
}

// ---------------------------------------------------------------------------
// Wikitext helpers
// ---------------------------------------------------------------------------

fn re(pat: &str) -> Regex {
    Regex::new(pat).expect("valid regex")
}

macro_rules! lazy_re {
    ($name:ident, $pat:expr) => {
        fn $name() -> &'static Regex {
            static R: OnceLock<Regex> = OnceLock::new();
            R.get_or_init(|| re($pat))
        }
    };
}

lazy_re!(link_re, r"\[\[\s*([^\]|#]+?)\s*(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]");
lazy_re!(heading_re, r"(?m)^\s*=+\s*(.+?)\s*=+\s*$");
lazy_re!(param_line_re, r"^\s*\|\s*[A-Za-z_ ]+\s*=");
lazy_re!(tag_re, r"<[^>]+>");
lazy_re!(piped_link_re, r"\[\[[^\]|]*\|([^\]]*)\]\]");
lazy_re!(plain_link_re, r"\[\[([^\]]*)\]\]");
lazy_re!(template_re, r"\{\{[^{}]*\}\}");
lazy_re!(bold_re, r"'{2,}");
lazy_re!(space_re, r"\s+");

pub fn wiki_links(text: &str) -> Vec<String> {
    link_re()
        .captures_iter(text)
        .filter_map(|c| {
            let t = c[1].trim().replace('_', " ");
            let lower = t.to_lowercase();
            let bad = ["category:", "file:", "image:", "template:", "user:", "special:"];
            if bad.iter().any(|b| lower.starts_with(b)) {
                None
            } else {
                Some(t)
            }
        })
        .collect()
}

pub fn strip_markup(text: &str) -> String {
    let t = tag_re().replace_all(text, "");
    let t = piped_link_re().replace_all(&t, "$1");
    let t = plain_link_re().replace_all(&t, "$1");
    let t = template_re().replace_all(&t, "");
    let t = bold_re().replace_all(&t, "");
    let t = html_escape::decode_html_entities(&t).to_string();
    space_re().replace_all(t.trim(), " ").to_string()
}

/// Value of a `|name = ...` template parameter, up to the next `|param =` line or `}}`.
pub fn template_param(content: &str, name: &str) -> String {
    let start = Regex::new(&format!(r"(?mi)^\s*\|\s*{}\s*=", regex::escape(name))).unwrap();
    let Some(m) = start.find(content) else { return String::new() };
    let rest = &content[m.end()..];
    let mut out = Vec::new();
    for (i, line) in rest.split('\n').enumerate() {
        if i > 0 && (param_line_re().is_match(line) || line.trim_start().starts_with("}}")) {
            break;
        }
        out.push(line);
    }
    out.join("\n").trim().to_string()
}

/// Value from the quest page's top table: `! ''' Quest Giver: '''` then `| [[Name]]`.
fn quest_table_field(content: &str, labels: &[&str]) -> String {
    for label in labels {
        let r = Regex::new(&format!(
            r"(?mi)^!\s*(?:'{{2,3}})?\s*{}\s*:?\s*(?:'{{2,3}})?\s*\r?\n\s*\|\s*(.+)$",
            regex::escape(label)
        ))
        .unwrap();
        if let Some(c) = r.captures(content) {
            let v = strip_markup(&c[1]);
            if !v.is_empty() {
                return v;
            }
        }
        // template-style fallback: | questgiver = X
        let key = label.to_lowercase().replace(' ', "");
        let v = template_param(content, &key);
        if !v.is_empty() {
            return strip_markup(v.lines().next().unwrap_or(""));
        }
    }
    String::new()
}

fn quest_notes(content: &str) -> String {
    let mut notes = Vec::new();
    for line in content.lines() {
        let s = line.trim();
        if s.is_empty() || "|{}*!=[<".contains(s.chars().next().unwrap()) {
            continue;
        }
        let plain = strip_markup(s);
        if plain.to_lowercase().contains("quest") && plain.len() > 10 && plain.len() < 300 {
            notes.push(plain);
        }
    }
    notes.truncate(2);
    notes.join(" ")
}

fn is_quest_category_set(cats: &[String]) -> bool {
    let has_quest = cats.iter().any(|c| c == "Quests" || c.ends_with(" Quests") || c.ends_with(" Quest"));
    let excluded = ["Guides", "NPCs", "Named Mobs", "Zones", "Items", "Quest Items"];
    has_quest && !cats.iter().any(|c| excluded.contains(&c.as_str()))
}

fn is_list_title(t: &str) -> bool {
    let l = t.to_lowercase();
    l.starts_with("all ")
        || l.starts_with("popular ")
        || l.starts_with("list of")
        || l.starts_with("class epic quest list")
        || l.contains(" quests by ")
        || l.contains("quest list")
        || l.ends_with(" guide")
        || l == "quests"
        || l == "quest"
}

/// Is the item handed in, given as a reward, or both, on this quest page?
fn item_role(item: &str, content: &str) -> Role {
    if content.is_empty() {
        return Role::Related;
    }
    let esc = regex::escape(item);
    let pats = [
        format!(r"(?i)\[\[\s*{esc}\s*(?:\||\]\])"),
        format!(r"(?i)\{{\{{\s*:\s*{esc}\s*\}}\}}"),
    ];
    let mut occ: Vec<usize> = Vec::new();
    for p in &pats {
        occ.extend(Regex::new(p).unwrap().find_iter(content).map(|m| m.start()));
    }
    if occ.is_empty() {
        let plain = Regex::new(&format!(r"(?i)\b{esc}")).unwrap();
        occ.extend(plain.find_iter(content).map(|m| m.start()));
    }
    if occ.is_empty() {
        return Role::Related;
    }
    let heads: Vec<(usize, String)> =
        heading_re().captures_iter(content).map(|c| (c.get(0).unwrap().start(), c[1].to_lowercase())).collect();
    let (mut reward, mut turnin) = (false, false);
    for pos in occ {
        let head = heads.iter().filter(|(s, _)| *s <= pos).last().map(|(_, h)| h.as_str()).unwrap_or("");
        let line_start = content[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let line = content[line_start..pos].to_lowercase();
        if head.contains("reward") || line.contains("reward") {
            reward = true;
        } else {
            turnin = true;
        }
    }
    match (turnin, reward) {
        (true, true) => Role::TurnInAndReward,
        (false, true) => Role::Reward,
        _ => Role::TurnIn,
    }
}


/// Fast scan of `<a href="...{marker}{id}"...>Name</a>` occurrences (no regex: pages are 100-500 KB).
fn scan_links(page: &str, markers: &[&str]) -> Vec<(String, String, usize)> {
    let mut out = Vec::new();
    for marker in markers {
        let mut from = 0;
        while let Some(i) = page[from..].find(marker) {
            let start = from + i + marker.len();
            from = start;
            let id: String = page[start..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if id.is_empty() {
                continue;
            }
            let Some(gt) = page[start..].find('>') else { break };
            let text_start = start + gt + 1;
            let Some(lt) = page[text_start..].find('<') else { break };
            let name = html_escape::decode_html_entities(page[text_start..text_start + lt].trim()).to_string();
            if !name.is_empty() && name.len() < 200 {
                out.push((id, name, text_start + lt));
            }
        }
    }
    out
}

/// After an anchor's text: `</a> (8 quests)` -> 8
fn quest_count_after(page: &str, pos: usize) -> Option<u32> {
    let rest = page.get(pos..(pos + 80).min(page.len()))?;
    let rest = rest.strip_prefix("</a>")?.trim_start().strip_prefix('(')?;
    let n: String = rest.trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
    n.parse().ok()
}

/// EQL upgrade tiers: "Rusty Short Sword +2", "Rusty Short Sword (+2)", "+2 Rusty Short Sword"
/// all mean the same item for quest purposes.
pub fn base_name(name: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| re(r"^\s*\+\d{1,2}\s+|\s*\(?\s*\+\d{1,2}\s*\)?\s*$"));
    let b = r.replace_all(name.trim(), "").trim().to_string();
    if b.is_empty() { name.trim().to_string() } else { b }
}

pub fn page_url(base: &str, title: &str) -> String {
    format!("{}/{}", base, urlencoding::encode(&title.replace(' ', "_")).replace("%2F", "/"))
}

// ---------------------------------------------------------------------------
// EQL wiki (MediaWiki API)
// ---------------------------------------------------------------------------

#[derive(Default, Debug)]
struct Page {
    title: String,
    missing: bool,
    content: String,
    cats: Vec<String>,
    links_here: Vec<String>,
}

pub struct Engine {
    fetch: Box<dyn Fetch>,
    pub cache: Cache,
    pub use_zam: AtomicBool,
    /// items answered from an expired cache entry - refreshed quietly after the scan
    pub stale: Mutex<Vec<String>>,
    zam_locks: Mutex<HashMap<char, std::sync::Arc<Mutex<()>>>>,
}

impl Engine {
    pub fn new(fetch: Box<dyn Fetch>, cache: Cache, use_zam: bool) -> Self {
        Engine { fetch, cache, use_zam: AtomicBool::new(use_zam), zam_locks: Mutex::new(HashMap::new()), stale: Mutex::new(Vec::new()) }
    }

    fn api(&self, params: &[(&str, String)]) -> Result<Value, String> {
        let mut q: Vec<(String, String)> = params.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
        q.push(("format".into(), "json".into()));
        q.push(("formatversion".into(), "2".into()));
        let qs: Vec<String> =
            q.iter().map(|(k, v)| format!("{}={}", urlencoding::encode(k), urlencoding::encode(v))).collect();
        let body = self.fetch.get(&format!("{}?{}", EQL_API, qs.join("&")))?;
        serde_json::from_str(&body).map_err(|e| format!("Bad response from EQL wiki: {e}"))
    }

    /// Query with continuation; returns pages keyed by title plus a from->to title map.
    fn query_all(&self, params: &[(&str, String)]) -> Result<(BTreeMap<String, Page>, HashMap<String, String>), String> {
        let mut pages: BTreeMap<String, Page> = BTreeMap::new();
        let mut redirects = HashMap::new();
        let mut cont: Vec<(String, String)> = Vec::new();
        for _ in 0..80 {
            let mut p: Vec<(&str, String)> = params.to_vec();
            for (k, v) in &cont {
                p.push((k.as_str(), v.clone()));
            }
            let j = self.api(&p)?;
            if let Some(err) = j.get("error") {
                return Err(format!("EQL wiki error: {}", err));
            }
            let q = &j["query"];
            for key in ["normalized", "redirects"] {
                if let Some(arr) = q[key].as_array() {
                    for r in arr {
                        if let (Some(f), Some(t)) = (r["from"].as_str(), r["to"].as_str()) {
                            redirects.insert(f.to_string(), t.to_string());
                        }
                    }
                }
            }
            if let Some(arr) = q["pages"].as_array() {
                for pg in arr {
                    let title = pg["title"].as_str().unwrap_or("").to_string();
                    let e = pages.entry(title.clone()).or_insert_with(|| Page { title, ..Default::default() });
                    if pg.get("missing").is_some() || pg.get("invalid").is_some() {
                        e.missing = true;
                    }
                    if let Some(revs) = pg["revisions"].as_array() {
                        if let Some(r) = revs.first() {
                            let c = r["slots"]["main"]["content"].as_str().or(r["content"].as_str()).unwrap_or("");
                            if !c.is_empty() {
                                e.content = c.to_string();
                            }
                        }
                    }
                    if let Some(lh) = pg["linkshere"].as_array() {
                        for l in lh {
                            if let Some(t) = l["title"].as_str() {
                                e.links_here.push(t.to_string());
                            }
                        }
                    }
                    if let Some(cats) = pg["categories"].as_array() {
                        for c in cats {
                            if let Some(t) = c["title"].as_str() {
                                e.cats.push(t.split_once(':').map(|x| x.1).unwrap_or(t).to_string());
                            }
                        }
                    }
                }
            }
            match j.get("continue").and_then(|c| c.as_object()) {
                Some(obj) => {
                    cont = obj.iter().map(|(k, v)| (k.clone(), v.as_str().map(String::from).unwrap_or(v.to_string()))).collect();
                }
                None => break,
            }
        }
        Ok((pages, redirects))
    }

    fn resolve(redirects: &HashMap<String, String>, t: &str) -> String {
        let mut cur = t.to_string();
        for _ in 0..4 {
            match redirects.get(&cur) {
                Some(n) => cur = n.clone(),
                None => break,
            }
        }
        cur
    }

    fn eql_item_page(&self, name: &str) -> Result<Option<Page>, String> {
        let titles = format!("{name}|{name} (item)|{name} (Item)");
        let (pages, _) = self.query_all(&[
            ("action", "query".into()),
            ("titles", titles),
            ("redirects", "1".into()),
            ("prop", "categories|revisions".into()),
            ("rvprop", "content".into()),
            ("rvslots", "main".into()),
            ("cllimit", "max".into()),
        ])?;
        let found: Vec<Page> = pages.into_values().filter(|p| !p.missing).collect();
        let is_item = |p: &Page| {
            let c = p.content.to_lowercase();
            c.contains("{{itempage") || p.cats.iter().any(|x| x == "Items" || x == "Quest Items")
        };
        let mut items: Vec<&Page> = found.iter().filter(|p| is_item(p)).collect();
        items.sort_by_key(|p| p.title.to_lowercase() != name.to_lowercase());
        let pick = items.first().map(|p| p.title.clone()).or_else(|| found.first().map(|p| p.title.clone()));
        Ok(pick.and_then(|t| found.into_iter().find(|p| p.title == t)))
    }

    fn eql_quest_backlinks(&self, title: &str) -> Result<Vec<String>, String> {
        let (pages, _) = self.query_all(&[
            ("action", "query".into()),
            ("generator", "backlinks".into()),
            ("gbltitle", title.into()),
            ("gblnamespace", "0".into()),
            ("gbllimit", "max".into()),
            ("gblredirect", "1".into()),
            ("prop", "categories".into()),
            ("cllimit", "max".into()),
        ])?;
        Ok(pages
            .into_values()
            .filter(|p| !is_list_title(&p.title) && is_quest_category_set(&p.cats))
            .map(|p| p.title)
            .collect())
    }

    /// Fetch quest pages in batches of 50 (cached). Returns requested title -> page.
    fn eql_quest_pages(&self, titles: &[String]) -> HashMap<String, QuestPage> {
        let mut out = HashMap::new();
        let mut need = Vec::new();
        for t in titles {
            match self.cache.get::<QuestPage>(&format!("eql:quest:{t}")) {
                Some(q) => {
                    out.insert(t.clone(), q);
                }
                None => need.push(t.clone()),
            }
        }
        for chunk in need.chunks(50) {
            let Ok((pages, redirects)) = self.query_all(&[
                ("action", "query".into()),
                ("titles", chunk.join("|")),
                ("redirects", "1".into()),
                ("prop", "revisions".into()),
                ("rvprop", "content".into()),
                ("rvslots", "main".into()),
            ]) else {
                continue;
            };
            for t in chunk {
                let fin = Self::resolve(&redirects, t);
                let qp = match pages.get(&fin) {
                    Some(p) if !p.missing => {
                        let mut content = p.content.clone();
                        if content.len() > 80_000 {
                            let mut cut = 80_000;
                            while !content.is_char_boundary(cut) {
                                cut -= 1;
                            }
                            content.truncate(cut);
                        }
                        QuestPage {
                            title: p.title.clone(),
                            exists: true,
                            giver: quest_table_field(&content, &["Quest Giver", "questgiver"]),
                            zone: fix_cabilis(&quest_table_field(&content, &["Start Zone", "startzone"])),
                            level: quest_table_field(&content, &["Minimum Level", "minlevel"]),
                            content,
                        }
                    }
                    _ => QuestPage {
                        title: t.clone(),
                        exists: false,
                        content: String::new(),
                        giver: String::new(),
                        zone: String::new(),
                        level: String::new(),
                    },
                };
                self.cache.set(&format!("eql:quest:{t}"), &qp);
                out.insert(t.clone(), qp);
            }
        }
        out
    }

    pub fn lookup_eql(&self, name: &str) -> Result<Option<LookupResult>, String> {
        let key = format!("eql:item:{}", name.to_lowercase());
        if let Some(r) = self.cache.get::<Option<LookupResult>>(&key) {
            return Ok(r);
        }
        let Some(page) = self.eql_item_page(name)? else {
            self.cache.set(&key, &None::<LookupResult>);
            return Ok(None);
        };
        let backs = self.eql_quest_backlinks(&page.title).unwrap_or_default();
        let res = self.build_eql_result(&page, backs);
        self.cache.set(&key, &Some(res.clone()));
        Ok(Some(res))
    }

    fn build_eql_result(&self, page: &Page, backs: Vec<String>) -> LookupResult {
        let title = page.title.clone();
        let stats = template_param(&page.content, "statsblock");
        let quest_item = page.cats.iter().any(|c| c == "Quest Items")
            || Regex::new(r"(?i)\bquest\b").unwrap().is_match(&stats);
        let mut notes = strip_markup(&template_param(&page.content, "notes"));
        if notes.is_empty() && !page.content.to_lowercase().contains("{{itempage") {
            notes = quest_notes(&page.content);
        }

        let related = wiki_links(&template_param(&page.content, "relatedquests"));
        let mut ordered: Vec<String> = Vec::new();
        for t in related.iter().chain(backs.iter()) {
            if !ordered.contains(t) {
                ordered.push(t.clone());
            }
        }
        let details = self.eql_quest_pages(&ordered);

        let mut quests: Vec<Quest> = Vec::new();
        let mut seen = HashSet::new();
        for t in &ordered {
            let Some(d) = details.get(t) else { continue };
            if !d.exists || !seen.insert(d.title.clone()) {
                continue;
            }
            let role = item_role(&title, &d.content);
            // A backlink whose text never names the item came from a transcluded
            // template (e.g. an item box) - not a real quest use.
            if role == Role::Related && !related.contains(t) {
                continue;
            }
            // Index pages ("Bone Chips Quests", "Faction Quests") have no quest table.
            if d.giver.is_empty() && d.zone.is_empty() && d.level.is_empty() {
                continue;
            }
            quests.push(Quest {
                title: d.title.clone(),
                url: page_url(EQL_BASE, &d.title),
                role,
                giver: d.giver.clone(),
                zone: d.zone.clone(),
                level: d.level.clone(),
            });
        }
        LookupResult {
            source: "EQL Wiki".into(),
            caveat: String::new(),
            url: page_url(EQL_BASE, &title),
            item: title,
            quest_item,
            notes,
            quests,
            not_found: false,
        }
    }

    fn is_item_page(p: &Page) -> bool {
        p.content.to_lowercase().contains("{{itempage") || p.cats.iter().any(|x| x == "Items" || x == "Quest Items")
    }

    /// Every quest page title on the wiki (Category:Quests + its "... Quests" subcategories).
    fn eql_quest_set(&self) -> Result<HashSet<String>, String> {
        if let Some(v) = self.cache.get::<Vec<String>>("eql:questset") {
            return Ok(v.into_iter().collect());
        }
        let members = |cat: &str, ns: &str| -> Result<Vec<String>, String> {
            let mut out = Vec::new();
            let mut cont: Vec<(String, String)> = Vec::new();
            for _ in 0..40 {
                let mut p: Vec<(&str, String)> = vec![
                    ("action", "query".into()),
                    ("list", "categorymembers".into()),
                    ("cmtitle", cat.into()),
                    ("cmnamespace", ns.into()),
                    ("cmlimit", "max".into()),
                ];
                for (k, v) in &cont {
                    p.push((k.as_str(), v.clone()));
                }
                let j = self.api(&p)?;
                for m in j["query"]["categorymembers"].as_array().cloned().unwrap_or_default() {
                    if let Some(t) = m["title"].as_str() {
                        out.push(t.to_string());
                    }
                }
                match j.get("continue").and_then(|c| c.as_object()) {
                    Some(o) => cont = o.iter().map(|(k, v)| (k.clone(), v.as_str().map(String::from).unwrap_or(v.to_string()))).collect(),
                    None => break,
                }
            }
            Ok(out)
        };
        let mut set: HashSet<String> = members("Category:Quests", "0")?.into_iter().collect();
        let subs: Vec<String> = members("Category:Quests", "14")?.into_iter().filter(|c| c.ends_with("Quests")).collect();
        let found: Vec<Vec<String>> = std::thread::scope(|sc| {
            let hs: Vec<_> = subs.chunks(6).map(|ch| sc.spawn(move || {
                ch.iter().flat_map(|c| members(c, "0").unwrap_or_default()).collect::<Vec<_>>()
            })).collect();
            hs.into_iter().map(|h| h.join().unwrap_or_default()).collect()
        });
        set.extend(found.into_iter().flatten());
        set.retain(|t| !is_list_title(t));
        let v: Vec<String> = set.iter().cloned().collect();
        self.cache.set("eql:questset", &v);
        Ok(set)
    }

    /// Fast path for many items at once (inventory scans): item pages 25 at a time,
    /// "what links here" 50 at a time, quest pages 50 at a time.
    pub fn lookup_many(
        &self,
        names: &[String],
        cancel: &AtomicBool,
        progress: &(dyn Fn(usize, usize, &str) + Sync),
    ) -> HashMap<String, LookupResult> {
        let mut bases: Vec<String> = names.iter().map(|n| base_name(n)).collect();
        bases.sort();
        bases.dedup();
        let res = self.lookup_many_base(&bases, cancel, progress);
        names
            .iter()
            .filter_map(|n| res.get(&base_name(n)).map(|r| (n.clone(), r.clone())))
            .collect()
    }

    /// Look again at items that were answered from an old cache entry (call after a scan; no hurry).
    pub fn refresh_stale(&self, cancel: &AtomicBool) -> usize {
        let names: Vec<String> = std::mem::take(&mut *self.stale.lock().unwrap_or_else(|e| e.into_inner()));
        if names.is_empty() {
            return 0;
        }
        let n = names.len();
        let _ = self.lookup_many_inner(&names, cancel, &|_, _, _| {}, true);
        n
    }

    fn lookup_many_base(
        &self,
        names: &[String],
        cancel: &AtomicBool,
        progress: &(dyn Fn(usize, usize, &str) + Sync),
    ) -> HashMap<String, LookupResult> {
        self.lookup_many_inner(names, cancel, progress, false)
    }

    fn lookup_many_inner(
        &self,
        names: &[String],
        cancel: &AtomicBool,
        progress: &(dyn Fn(usize, usize, &str) + Sync),
        force: bool,
    ) -> HashMap<String, LookupResult> {
        let mut out: HashMap<String, LookupResult> = HashMap::new();
        let mut pending: Vec<String> = Vec::new();
        let mut stale: Vec<String> = Vec::new();
        for n in names {
            match (force, self.cache.get_any::<LookupResult>(&format!("res:{}", n.trim().to_lowercase()))) {
                (false, Some((r, fresh))) => {
                    // an old answer is fine for now - it's looked at again after the scan
                    if !fresh {
                        stale.push(n.clone());
                    }
                    out.insert(n.clone(), r);
                }
                _ => {
                    if !pending.contains(n) {
                        pending.push(n.clone())
                    }
                }
            }
        }
        if !stale.is_empty() {
            let mut s = self.stale.lock().unwrap_or_else(|e| e.into_inner());
            for n in stale {
                if !s.contains(&n) {
                    s.push(n);
                }
            }
        }
        let total = pending.len();
        if total == 0 {
            progress(names.len(), names.len(), "All items were cached");
            return out;
        }
        progress(0, total, "Loading the wiki's quest list");
        let quest_set = match self.eql_quest_set() {
            Ok(s) => s,
            Err(_) => {
                // wiki unreachable: fall back to one-by-one (it will report errors)
                for (i, n) in pending.iter().enumerate() {
                    if cancel.load(Ordering::SeqCst) {
                        break;
                    }
                    out.insert(n.clone(), self.lookup(n));
                    progress(i + 1, total, n);
                }
                return out;
            }
        };

        // ---- Stage 1: item pages (25 names -> 50 titles per request), 4 in parallel
        let done = AtomicUsize::new(0);
        let item_pages: Mutex<HashMap<String, Option<Page>>> = Mutex::new(HashMap::new());
        let failed: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let chunks: Vec<&[String]> = pending.chunks(25).collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|sc| {
            for _ in 0..4 {
                sc.spawn(|| loop {
                    if cancel.load(Ordering::SeqCst) {
                        break;
                    }
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(chunk) = chunks.get(i) else { break };
                    let titles: Vec<String> = chunk.iter().flat_map(|n| [n.trim().to_string(), format!("{} (item)", n.trim())]).collect();
                    let r = self.query_all(&[
                        ("action", "query".into()),
                        ("titles", titles.join("|")),
                        ("redirects", "1".into()),
                        ("prop", "categories|revisions".into()),
                        ("rvprop", "content".into()),
                        ("rvslots", "main".into()),
                        ("cllimit", "max".into()),
                    ]);
                    match r {
                        Ok((pages, redirects)) => {
                            let mut map = item_pages.lock().unwrap_or_else(|e| e.into_inner());
                            for n in chunk.iter() {
                                let cands = [n.trim().to_string(), format!("{} (item)", n.trim())];
                                let found: Vec<&Page> = cands
                                    .iter()
                                    .filter_map(|c| pages.get(&Self::resolve(&redirects, c)))
                                    .filter(|p| !p.missing)
                                    .collect();
                                let pick = found.iter().find(|p| Self::is_item_page(p)).or(found.first());
                                map.insert(n.clone(), pick.map(|p| Page {
                                    title: p.title.clone(),
                                    missing: false,
                                    content: p.content.clone(),
                                    cats: p.cats.clone(),
                                    links_here: Vec::new(),
                                }));
                            }
                        }
                        Err(_) => failed.lock().unwrap_or_else(|e| e.into_inner()).extend(chunk.iter().cloned()),
                    }
                    let d = done.fetch_add(chunk.len(), Ordering::SeqCst) + chunk.len();
                    progress(d * 6 / 10, total, "Checking items on EQL Wiki");
                });
            }
        });
        if cancel.load(Ordering::SeqCst) {
            return out;
        }
        let mut item_pages = item_pages.into_inner().unwrap_or_else(|e| e.into_inner());

        // ---- Stage 2: which quest pages link to each item (50 titles per request)
        let titles: Vec<String> = {
            let mut t: Vec<String> = item_pages.values().flatten().map(|p| p.title.clone()).collect();
            t.sort();
            t.dedup();
            t
        };
        let links: Mutex<HashMap<String, Vec<String>>> = Mutex::new(HashMap::new());
        let tchunks: Vec<&[String]> = titles.chunks(50).collect();
        let next = AtomicUsize::new(0);
        let tdone = AtomicUsize::new(0);
        std::thread::scope(|sc| {
            for _ in 0..4 {
                sc.spawn(|| loop {
                    if cancel.load(Ordering::SeqCst) {
                        break;
                    }
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(chunk) = tchunks.get(i) else { break };
                    if let Ok((pages, _)) = self.query_all(&[
                        ("action", "query".into()),
                        ("titles", chunk.join("|")),
                        ("prop", "linkshere".into()),
                        ("lhnamespace", "0".into()),
                        ("lhlimit", "max".into()),
                    ]) {
                        let mut m = links.lock().unwrap_or_else(|e| e.into_inner());
                        for p in pages.into_values() {
                            let q: Vec<String> = p.links_here.into_iter().filter(|t| quest_set.contains(t)).collect();
                            m.insert(p.title, q);
                        }
                    }
                    let d = tdone.fetch_add(1, Ordering::SeqCst) + 1;
                    progress(total * 6 / 10 + d * total / 5 / tchunks.len().max(1), total, "Finding which quests use them");
                });
            }
        });
        if cancel.load(Ordering::SeqCst) {
            return out;
        }
        let links = links.into_inner().unwrap_or_else(|e| e.into_inner());

        // ---- Stage 3: read every quest page involved (cached, 50 per request)
        let mut all_quests: Vec<String> = Vec::new();
        for p in item_pages.values().flatten() {
            for t in wiki_links(&template_param(&p.content, "relatedquests")).into_iter().chain(links.get(&p.title).cloned().unwrap_or_default()) {
                all_quests.push(t);
            }
        }
        all_quests.sort();
        all_quests.dedup();
        progress(total * 8 / 10, total, "Reading quest pages");
        let qchunks: Vec<Vec<String>> = all_quests.chunks(50).map(|c| c.to_vec()).collect();
        std::thread::scope(|sc| {
            for group in qchunks.chunks(qchunks.len().div_ceil(4).max(1)) {
                sc.spawn(move || {
                    for c in group {
                        self.eql_quest_pages(c);
                    }
                });
            }
        });

        // ---- Stage 4: assemble, Allakhazam for leftovers
        let mut leftovers: Vec<(String, Option<LookupResult>)> = Vec::new();
        let failed = failed.into_inner().unwrap_or_else(|e| e.into_inner());
        for n in &pending {
            if failed.contains(n) {
                continue;
            }
            let page = item_pages.remove(n).flatten();
            let eql = page.map(|p| {
                let backs = links.get(&p.title).cloned().unwrap_or_default();
                let r = self.build_eql_result(&p, backs);
                self.cache.set(&format!("eql:item:{}", n.to_lowercase()), &Some(r.clone()));
                r
            });
            match &eql {
                Some(r) if !r.quests.is_empty() => {
                    self.cache.set(&format!("res:{}", n.trim().to_lowercase()), r);
                    out.insert(n.clone(), r.clone());
                }
                _ => leftovers.push((n.clone(), eql)),
            }
        }
        let use_zam = self.use_zam.load(Ordering::Relaxed);
        let left_total = leftovers.len();
        let ldone = AtomicUsize::new(0);
        let results: Mutex<Vec<(String, LookupResult)>> = Mutex::new(Vec::new());
        let next = AtomicUsize::new(0);
        std::thread::scope(|sc| {
            for _ in 0..4 {
                sc.spawn(|| loop {
                    if cancel.load(Ordering::SeqCst) {
                        break;
                    }
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some((n, eql)) = leftovers.get(i) else { break };
                    let r = self.finish(n, eql.clone(), None, use_zam);
                    self.cache.set(&format!("res:{}", n.trim().to_lowercase()), &r);
                    results.lock().unwrap_or_else(|e| e.into_inner()).push((n.clone(), r));
                    let d = ldone.fetch_add(1, Ordering::SeqCst) + 1;
                    progress(total * 9 / 10 + d * total / 10 / left_total.max(1), total, "Checking Allakhazam for the rest");
                });
            }
        });
        out.extend(results.into_inner().unwrap_or_else(|e| e.into_inner()));
        // anything whose batch request failed: try one at a time
        for n in failed {
            if cancel.load(Ordering::SeqCst) {
                break;
            }
            let r = self.lookup(&n);
            out.insert(n, r);
        }
        progress(total, total, "Done");
        self.cache.save();
        out
    }

    // -----------------------------------------------------------------------
    // Allakhazam
    // -----------------------------------------------------------------------

    fn zam_index(&self, letter: char) -> HashMap<String, (String, String, u32)> {
        let key = format!("zam:list:{letter}");
        if let Some(v) = self.cache.get(&key) {
            return v;
        }
        let lock = self.zam_locks.lock().unwrap_or_else(|e| e.into_inner()).entry(letter).or_default().clone();
        let _g = lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = self.cache.get(&key) {
            return v;
        }
        let mut idx = HashMap::new();
        if let Ok(page) = self.fetch.get(&format!("{ZAM_BASE}/dyn/questitemlist{letter}.html")) {
            for (id, name, end) in scan_links(&page, &["/db/item/", "/db/item.html?item="]) {
                let Some(count) = quest_count_after(&page, end) else { continue };
                let k = name.to_lowercase();
                // several items can share a name - keep the one used in the most quests
                let better = idx.get(&k).map(|(_, _, c): &(String, String, u32)| count > *c).unwrap_or(true);
                if better {
                    idx.insert(k, (id, name, count));
                }
            }
            self.cache.set(&key, &idx);
        }
        idx
    }

    pub fn lookup_zam(&self, name: &str) -> Option<LookupResult> {
        let key = format!("zam:item2:{}", name.to_lowercase());
        if let Some(r) = self.cache.get::<Option<LookupResult>>(&key) {
            return r;
        }
        let letter = name.chars().next()?.to_ascii_uppercase();
        if !letter.is_ascii_alphabetic() {
            return None;
        }
        let idx = self.zam_index(letter);
        let Some((id, real_name, count)) = idx.get(&name.to_lowercase()).cloned() else {
            if !idx.is_empty() {
                self.cache.set(&key, &None::<LookupResult>);
            }
            return None;
        };
        let item_url = format!("{ZAM_BASE}/db/item/{id}");
        let mut quests: Vec<Quest> = Vec::new();
        if let Ok(page) = self.fetch.get(&item_url) {
            let mut seen = HashSet::new();
            for (qid, qn, _) in scan_links(&page, &["/db/quest/", "/db/quest.html?quest="]) {
                if seen.insert(qn.clone()) {
                    quests.push(Quest {
                        title: qn,
                        url: format!("{ZAM_BASE}/db/quest/{qid}"),
                        role: Role::Related,
                        giver: String::new(),
                        zone: String::new(),
                        level: String::new(),
                    });
                }
            }
        }
        // eqlwiki first: if the wiki has a page for a quest Allakhazam named, link that instead
        if !quests.is_empty() {
            let titles: Vec<String> = quests.iter().take(50).map(|q| q.title.replace(['|', '[', ']', '{', '}'], "")).collect();
            if let Ok((pages, redirects)) = self.query_all(&[("action", "query".into()), ("titles", titles.join("|")), ("redirects", "1".into())]) {
                for q in quests.iter_mut() {
                    let t = q.title.replace(['|', '[', ']', '{', '}'], "");
                    let fin = Self::resolve(&redirects, &t);
                    if let Some(p) = pages.get(&fin).filter(|p| !p.missing) {
                        q.url = format!("https://eqlwiki.com/{}", urlencoding::encode(&p.title.replace(' ', "_")));
                    }
                }
            }
        }
        let notes = if quests.is_empty() {
            format!("Used in {count} quest(s) per Allakhazam - open the link for details.")
        } else {
            String::new()
        };
        let res = LookupResult {
            source: "Allakhazam".into(),
            caveat: "Allakhazam tracks live EverQuest; EQL quests may differ.".into(),
            item: real_name,
            url: item_url,
            quest_item: true,
            notes,
            quests,
            not_found: false,
        };
        self.cache.set(&key, &Some(res.clone()));
        Some(res)
    }

    // -----------------------------------------------------------------------
    // Public
    // -----------------------------------------------------------------------

    pub fn lookup(&self, name: &str) -> LookupResult {
        let base = base_name(name);
        let name = base.as_str();
        let key = format!("res:{}", name.to_lowercase());
        if let Some(r) = self.cache.get::<LookupResult>(&key) {
            return r;
        }
        let (best, err) = match self.lookup_eql(name) {
            Ok(r) => (r, None),
            Err(e) => (None, Some(e)),
        };
        let r = self.finish(name, best, err.clone(), self.use_zam.load(Ordering::Relaxed));
        if err.is_none() {
            self.cache.set(&key, &r);
        }
        r
    }

    /// Given the EQL wiki result (if any), decide on the final answer, using
    /// Allakhazam when the item looks quest-related but EQL has no quest for it.
    fn finish(&self, name: &str, best: Option<LookupResult>, err: Option<String>, use_zam: bool) -> LookupResult {
        if let Some(b) = &best {
            if !b.quests.is_empty() {
                return b.clone();
            }
        }
        let worth = best.as_ref().map(|b| b.is_questy()).unwrap_or(true);
        if worth && use_zam {
            if let Some(mut z) = self.lookup_zam(name) {
                if let Some(b) = &best {
                    if !b.notes.is_empty() {
                        z.notes = format!("{} {}", b.notes, z.notes).trim().to_string();
                    }
                }
                return z;
            }
        }
        best.unwrap_or_else(|| LookupResult {
            item: name.to_string(),
            not_found: true,
            notes: err.unwrap_or_default(),
            ..Default::default()
        })
    }

    /// For loot lines like "3 Bone Chips": try plural forms too.
    pub fn lookup_loot(&self, raw: &str) -> LookupResult {
        let mut last = None;
        for cand in game::singular_candidates(&base_name(raw)) {
            let r = self.lookup(&cand);
            if !r.not_found {
                return r;
            }
            last = Some(r);
        }
        last.unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::base_name;
    #[test]
    fn tiers_stripped() {
        assert_eq!(base_name("Rusty Short Sword +2"), "Rusty Short Sword");
        assert_eq!(base_name("Rusty Short Sword (+4)"), "Rusty Short Sword");
        assert_eq!(base_name("+1 Gnoll Fang"), "Gnoll Fang");
        assert_eq!(base_name("Gnoll Fang+10"), "Gnoll Fang");
        assert_eq!(base_name("Gnoll Fang"), "Gnoll Fang");
        assert_eq!(base_name("Fang of the Wolf"), "Fang of the Wolf");
    }
}

/// Cabilis is one zone in EQL. Old wiki text says "East Cabilis" / "West Cabilis":
/// returns ("Cabilis", Some("east side")) etc. Anything else comes back unchanged.
pub fn merge_zone(z: &str) -> (String, Option<String>) {
    let t = z.trim();
    let l = t.to_lowercase();
    for (k, side) in [("east cabilis", "east side"), ("cabilis east", "east side"), ("west cabilis", "west side"), ("cabilis west", "west side")] {
        if l == k {
            return ("Cabilis".to_string(), Some(side.to_string()));
        }
    }
    if is_firiona(t) {
        return (TOMAR.to_string(), None);
    }
    (t.to_string(), None)
}

/// EverQuest Legends rebuilt Firiona Vie as Tomar's Terrorfields: one zone, two names.
pub const TOMAR: &str = "Tomar's Terrorfields";

/// "Firiona Vie", "Tomar's Terrorfields", "Tomar’s Terrorfields (Firiona Vie)", "tomarsterrorfield" ...
pub fn is_firiona(z: &str) -> bool {
    let k: String = z.to_lowercase().replace("the ", "").chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    k == "firiona" || k == "fv" || k.starts_with("firionavie") || k.starts_with("tomarsterror")
}

/// Text that names Firiona Vie: say "Tomar's Terrorfields (Firiona Vie)" so either name finds it.
pub fn fix_firiona(s: &str) -> String {
    let s = s.replace("Tomar's Terrorlands", TOMAR).replace("Tomar’s Terrorlands", TOMAR);
    if !s.contains("Firiona Vie") || s.contains("Terrorfields") {
        return s;
    }
    s.replace("Firiona Vie", "Tomar's Terrorfields (Firiona Vie)")
}

/// Rewrite "East Cabilis" -> "Cabilis (east side)" inside free text.
pub fn fix_cabilis(s: &str) -> String {
    if !s.contains("Cabilis") {
        return s.to_string();
    }
    s.replace("East Cabilis", "Cabilis (east side)").replace("West Cabilis", "Cabilis (west side)")
}

#[cfg(test)]
mod offline_tests {
    use super::*;
    #[test]
    fn offline_blocks_downloads() {
        set_offline(true);
        let r = HttpFetch::new().get("https://eqlwiki.com/");
        set_offline(false);
        assert_eq!(r, Err(OFFLINE_MSG.to_string()));
    }
}
