//! Things the app looks up on its own while it runs - no new build needed:
//!  - Exaltation effects (focus / proc / worn / click) for the Exaltations in your inventory export,
//!    from the EQL wiki's item pages, else Lucy by item number;
//!  - spell messages (lands on you / lands on others / wears off) for spells seen in your log that the
//!    app has no messages for, from the EQL wiki's spell pages, else Lucy by spell number;
//!  - eql-info's spell data (EQL's own client spell file), refreshed from its GitHub once a week.
//! Everything is saved in eql_lookups.json so each thing is only fetched once.

use super::*;
use eql_quest_finder::Fetch;
use std::collections::VecDeque;

pub const WIKI_API: &str = "https://eqlwiki.com/api.php";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Fx {
    /// "focus", "proc", "worn" or "click"
    pub kind: String,
    pub spell: String,
}

/// An item's window as the EQL wiki shows it (the same lines as the game's item window).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ItemCard {
    pub lines: Vec<String>,
    /// the wiki has a page for it
    pub found: bool,
    pub t: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ItemFx {
    pub fx: Vec<Fx>,
    /// "wiki", "lucy" or "none" (not found anywhere)
    pub src: String,
    pub t: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SpellMsg {
    pub on_you: String,
    /// without the target's name: "feels much faster."
    pub on_other: String,
    pub fades: String,
    pub src: String,
    pub t: i64,
}

/// What the wiki says about an NPC (zone, location) or an item (where it comes from).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Hint {
    /// an NPC's respawn time as the wiki writes it ("3 Days +/- 12 Hours")
    pub respawn: String,
    pub zone: String,
    pub loc: String,
    pub lines: Vec<String>,
    /// "wiki" or "none"
    pub src: String,
    pub t: i64,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Lookups {
    /// item name (lower case, no tier) -> its stats from the wiki (gear optimizer)
    pub stats: BTreeMap<String, optimizer::ItemStats>,
    /// "npc:name" / "item:name" -> what the wiki says (fills gaps in quest steps)
    pub hints: BTreeMap<String, Hint>,
    /// item name (lower case, without "(Exaltation)") -> its effects
    pub items: BTreeMap<String, ItemFx>,
    /// item name (lower case, no tier) -> its item window from the wiki (hover cards)
    #[serde(default)]
    pub cards: BTreeMap<String, ItemCard>,
    /// spell base name (lower case) -> its messages
    pub spells: BTreeMap<String, SpellMsg>,
    /// when eql-info's spell data was last checked
    pub spelldata_checked: i64,
    #[serde(skip)]
    pub queue: VecDeque<Job>,
    #[serde(skip)]
    pub busy: bool,
    #[serde(skip)]
    pub next: Option<Instant>,
    #[serde(skip)]
    pub rev: u64,
    /// when the last lookup finished
    #[serde(skip)]
    pub last: Option<Instant>,
    /// the wiki couldn't be asked: nothing more until then
    #[serde(skip)]
    pub hold: Option<Instant>,
    /// "nothing found" answers from while the wiki was refusing the app have been dropped
    pub refusals_cleared: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    /// item name, item number
    Item(String, u32),
    /// spell base name, spell number (for Lucy)
    Spell(String, i32),
    SpellData,
    /// key ("npc:..." / "item:..."), page name
    Hint(String, String),
    /// item pages, up to 40 in one request
    Stats(Vec<String>),
    /// spell slots for spells the game's spell file doesn't have, up to 40 pages in one request
    Slots(Vec<String>),
    /// item effects from the EQL wiki, up to 40 item pages in one request
    ItemsFx(Vec<String>),
    /// item windows for hover cards, up to 40 item pages in one request
    Cards(Vec<String>),
}

pub enum Done {
    Item(String, ItemFx),
    Spell(String, SpellMsg),
    SpellData(Result<usize, String>),
    Hint(String, Hint),
    Stats(Vec<(String, optimizer::ItemStats)>),
    Slots(Vec<(String, Vec<(u8, String)>)>),
    ItemsFx(Vec<(String, ItemFx)>),
    Cards(Vec<(String, ItemCard)>),
    /// the wiki couldn't be asked: nothing was learned, so nothing is remembered
    Failed,
}

/// From then on the wiki refused requests that weren't signed (2026-12-31 17:00 UTC).
const SIGNING_SINCE: i64 = 1_798_736_400;

fn path() -> PathBuf {
    app_dir().join("eql_lookups.json")
}

/// Where a fresh copy of eql-info's spell data is kept (stackrules loads it if it's there).
pub fn spelldata_path() -> PathBuf {
    app_dir().join("eql_spell_effects.json")
}

/// "Spiky Splintmail (Exaltation)" -> "Spiky Splintmail"
pub fn item_base(n: &str) -> String {
    n.trim().trim_end_matches("(Exaltation)").trim().to_string()
}

impl Lookups {
    pub fn load() -> Self {
        let mut l: Lookups = std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        l.clear_refusals();
        l
    }

    /// Versions before signing took the wiki's refusals for "no such page". Once: forget those, so they're asked again.
    fn clear_refusals(&mut self) {
        if std::mem::replace(&mut self.refusals_cleared, true) {
            return;
        }
        let bad = |t: i64, src: &str| t >= SIGNING_SINCE && src != "wiki";
        self.items.retain(|_, x| !bad(x.t, &x.src));
        self.spells.retain(|_, x| !bad(x.t, &x.src));
        self.hints.retain(|_, x| !bad(x.t, &x.src));
        self.stats.retain(|_, x| x.found || x.t < SIGNING_SINCE);
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string(self) {
            let _ = std::fs::write(path(), t);
        }
    }
    pub fn want(&mut self, j: Job) {
        let known = match &j {
            Job::Item(n, _) => self.items.contains_key(&n.to_lowercase()),
            Job::Spell(n, _) => self.spells.contains_key(&n.to_lowercase()),
            Job::SpellData => false,
            Job::Hint(k, _) => self.hints.contains_key(k),
            Job::Stats(_) | Job::Slots(_) | Job::ItemsFx(_) | Job::Cards(_) => false,
        };
        if !known && !self.queue.contains(&j) {
            self.queue.push_back(j);
        }
    }
    pub fn item(&self, name: &str) -> Option<&ItemFx> {
        self.items.get(&item_base(name).to_lowercase())
    }

    /// "Exaltation name: worn Haste, proc Flame Shock" (None until looked up / nothing found).
    pub fn item_fx(&self, name: &str) -> Option<String> {
        let f = self.item(name)?;
        if f.fx.is_empty() {
            return None;
        }
        Some(format!("{}: {}", name.trim_end_matches(" (Exaltation)"), f.fx.iter().map(|x| format!("{} {}", x.kind, x.spell)).collect::<Vec<_>>().join(", ")))
    }
}

// ------------------------------------------------------------------ fetching and reading pages

fn wiki_wikitext(http: &dyn eql_quest_finder::Fetch, title: &str) -> Option<String> {
    let url = format!("{WIKI_API}?action=parse&page={}&prop=wikitext&format=json&redirects=1", urlencoding(title));
    let t = http.get(&url).ok()?;
    let v: serde_json::Value = serde_json::from_str(&t).ok()?;
    v["parse"]["wikitext"]["*"].as_str().map(|s| s.to_string())
}

/// Several pages in one request: asked name (lower case) -> wikitext. Follows redirects.
fn wiki_pages(http: &dyn eql_quest_finder::Fetch, titles: &[String]) -> HashMap<String, String> {
    wiki_pages_checked(http, titles).unwrap_or_default()
}

/// Like wiki_pages, but None when the wiki couldn't be reached (so nothing is remembered as missing).
fn wiki_pages_checked(http: &dyn eql_quest_finder::Fetch, titles: &[String]) -> Option<HashMap<String, String>> {
    let mut out = HashMap::new();
    let joined: Vec<String> = titles.iter().map(|t| urlencoding(t)).collect();
    let url = format!("{WIKI_API}?action=query&prop=revisions&rvprop=content&rvslots=main&format=json&redirects=1&titles={}", joined.join("%7C"));
    let t = http.get(&url).ok()?;
    let v = serde_json::from_str::<serde_json::Value>(&t).ok()?;
    let q = &v["query"];
    // the title each asked name ended up as
    let mut to_asked: HashMap<String, String> = titles.iter().map(|t| (t.to_lowercase(), t.to_lowercase())).collect();
    for key in ["normalized", "redirects"] {
        if let Some(a) = q[key].as_array() {
            for r in a {
                if let (Some(f), Some(to)) = (r["from"].as_str(), r["to"].as_str()) {
                    let from = f.replace('_', " ").to_lowercase();
                    let asked = to_asked.get(&from).cloned().unwrap_or(from);
                    to_asked.insert(to.to_lowercase(), asked);
                }
            }
        }
    }
    if let Some(pages) = q["pages"].as_object() {
        for p in pages.values() {
            let (Some(title), Some(text)) = (p["title"].as_str(), p["revisions"][0]["slots"]["main"]["*"].as_str()) else { continue };
            let asked = to_asked.get(&title.to_lowercase()).cloned().unwrap_or_else(|| title.to_lowercase());
            out.insert(asked, text.to_string());
        }
    }
    Some(out)
}

fn urlencoding(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "_".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// "(Worn)", "(Combat, ...)", "(Any Slot, Casting Time...)", "(Must Equip...)" -> kind
fn effect_kind(paren: &str) -> &'static str {
    let p = paren.to_lowercase();
    if p.contains("worn") {
        "worn"
    } else if p.contains("combat") || p.contains("proc") {
        "proc"
    } else if p.contains("casting time") || p.contains("any slot") || p.contains("must equip") || p.contains("inventory") || p.contains("click") {
        "click"
    } else {
        "worn"
    }
}

/// Effects from a wiki item page's wikitext.
/// An item page -> its item window: the statsblock's lines, plus the focus effect and the merchant value.
pub fn parse_card(w: &str) -> ItemCard {
    let mut lines: Vec<String> = Vec::new();
    if let Some(sb) = hints::field(w, "statsblock") {
        for l in sb.split("<br>").flat_map(|l| l.split("<br/>")).flat_map(|l| l.split("<br />")).flat_map(|l| l.lines()) {
            // links can hold tags, so clean twice
            let t = hints::plain(&hints::plain(l));
            let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
            if !t.is_empty() {
                lines.push(t);
            }
        }
    }
    if let Some(f) = hints::field(w, "focus_effect").map(|f| hints::plain(&hints::plain(f)).trim().to_string()).filter(|f| !f.is_empty()) {
        if !lines.iter().any(|l| l.to_lowercase().contains(&f.to_lowercase())) {
            lines.push(format!("Focus: {f}"));
        }
    }
    if let Some(v) = hints::field(w, "merchant_value").map(|v| hints::plain(v).trim().to_string()).filter(|v| !v.is_empty()) {
        lines.push(format!("Value: {v}"));
    }
    ItemCard { lines, found: true, t: 0 }
}

pub fn parse_wiki_item(w: &str) -> Vec<Fx> {
    let mut out: Vec<Fx> = Vec::new();
    let link = regex::Regex::new(r"\[\[([^\]|]+)(?:\|[^\]]*)?\]\]").unwrap();
    for l in w.lines() {
        let l = l.trim();
        let low = l.to_lowercase();
        let (kind, rest) = if let Some(r) = low.find("focus effect:").map(|i| &l[i + 13..]) {
            ("focus".to_string(), r)
        } else if let Some(i) = low.find("effect:") {
            let r = &l[i + 7..];
            let paren = r.split_once('(').map(|x| x.1).unwrap_or("");
            (effect_kind(paren).to_string(), r)
        } else if let Some(r) = l.strip_prefix("|focus_effect").and_then(|r| r.split_once('=')).map(|x| x.1) {
            let r = r.trim();
            if !r.is_empty() {
                let name = link.captures(r).map(|c| c[1].trim().to_string()).unwrap_or_else(|| r.to_string());
                out.push(Fx { kind: "focus".into(), spell: name });
            }
            continue;
        } else if let Some(r) = l.strip_prefix("|proc").and_then(|r| r.split_once('=')).map(|x| x.1) {
            let r = r.trim();
            if !r.is_empty() {
                let name = link.captures(r).map(|c| c[1].trim().to_string()).unwrap_or_else(|| r.to_string());
                out.push(Fx { kind: "proc".into(), spell: name });
            }
            continue;
        } else {
            continue;
        };
        if let Some(c) = link.captures(rest) {
            let fx = Fx { kind, spell: c[1].trim().to_string() };
            if !out.contains(&fx) {
                out.push(fx);
            }
        }
    }
    out
}

/// Effects from a Lucy item page (HTML): "Effect: <a href=...> Enduring Breath</a> (Worn, ...)"
pub fn parse_lucy_item(h: &str) -> Vec<Fx> {
    let re = regex::Regex::new(r#"(Focus Effect|Effect|Combat Effect|Worn Effect):\s*<a [^>]*spell\.html\?id=\d+[^>]*>\s*([^<]+?)\s*</a>\s*(\([^)<]*\))?"#).unwrap();
    let mut out = Vec::new();
    for c in re.captures_iter(h) {
        let kind = match &c[1] {
            "Focus Effect" => "focus".to_string(),
            "Combat Effect" => "proc".to_string(),
            "Worn Effect" => "worn".to_string(),
            _ => effect_kind(c.get(3).map(|m| m.as_str()).unwrap_or("")).to_string(),
        };
        let fx = Fx { kind, spell: html_escape::decode_html_entities(&c[2]).trim().to_string() };
        if !out.contains(&fx) {
            out.push(fx);
        }
    }
    out
}

fn strip_someone(s: &str) -> String {
    let s = s.trim();
    s.strip_prefix("Someone").or_else(|| s.strip_prefix("someone")).unwrap_or(s).trim().to_string()
}

/// Messages from a wiki spell page's wikitext.
pub fn parse_wiki_spell(w: &str) -> Option<SpellMsg> {
    let field = |k: &str| -> String {
        w.lines().find_map(|l| l.trim().strip_prefix('|').map(|x| x.trim()).and_then(|x| x.strip_prefix(k)).and_then(|x| x.trim_start().strip_prefix('=')).map(|x| x.trim().to_string())).unwrap_or_default()
    };
    let m = SpellMsg { on_you: field("msg_cast_on_you"), on_other: strip_someone(&field("msg_cast_on_other")), fades: field("msg_wears_off"), ..Default::default() };
    (!m.on_you.is_empty() || !m.on_other.is_empty() || !m.fades.is_empty()).then_some(m)
}

/// Messages from a Lucy spell page (HTML).
pub fn parse_lucy_spell(h: &str) -> Option<SpellMsg> {
    let text = html_escape::decode_html_entities(&regex::Regex::new(r"<[^>]+>").unwrap().replace_all(h, "\n")).to_string();
    let lines: Vec<&str> = text.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let after = |k: &str| -> String { lines.iter().position(|l| *l == k).and_then(|i| lines.get(i + 1)).map(|s| s.to_string()).filter(|s| !s.ends_with(':')).unwrap_or_default() };
    let m = SpellMsg { on_you: after("Cast on you:"), on_other: strip_someone(&after("Cast on other:")), fades: after("Wears off:"), ..Default::default() };
    (!m.on_you.is_empty() || !m.on_other.is_empty() || !m.fades.is_empty()).then_some(m)
}

/// eql-info's spells.json -> the app's compact spell table (same shape as tools/eql_spell_effects.py makes).
pub fn convert_spelldata(src: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(src).map_err(|e| e.to_string())?;
    let list = v["spells"].as_array().ok_or("no spells in it")?;
    let mut out = Vec::new();
    for s in list {
        let effects: Vec<serde_json::Value> = s["effects"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|e| serde_json::json!([e["slot"], e["effect_id"], e["base_value"], e["limit_value"], e["formula"], e["max_value"], e["effect_name"].as_str().unwrap_or("")]))
                    .collect()
            })
            .unwrap_or_default();
        let cl: Vec<i64> = s["classes"].as_array().map(|a| a.iter().map(|x| x.as_i64().unwrap_or(255)).collect()).unwrap_or_else(|| vec![255; 16]);
        let bard = cl.get(7).map(|l| *l < 255).unwrap_or(false) && s["is_discipline"].as_i64().unwrap_or(0) == 0;
        out.push(serde_json::json!({
            "id": s["id"], "n": s["name"], "g": s["good_effect"].as_i64().unwrap_or(0), "d": s["buff_duration"].as_i64().unwrap_or(0),
            "f": s["buff_duration_formula"].as_i64().unwrap_or(0), "t": s["target_type"].as_i64().unwrap_or(0), "bard": bard as i32,
            "u": (s["unstackable_dot"].as_i64().unwrap_or(0) != 0) as i32, "p": cl.iter().any(|l| *l < 255) as i32, "cl": cl,
            "c": s["category"].as_str().unwrap_or(""), "k": s["effect_description"].as_str().unwrap_or(""), "e": effects,
        }));
    }
    if out.len() < 500 {
        return Err(format!("only {} spells - not using it", out.len()));
    }
    serde_json::to_string(&serde_json::json!({"source": "Amerzel/eql-info (MIT) - EverQuest Legends client spells_us.txt", "spells": out})).map_err(|e| e.to_string())
}

#[cfg(test)]
pub fn run_for_test(job: Job) -> Vec<(String, optimizer::ItemStats)> {
    match run(job) {
        Done::Stats(v) => v,
        _ => vec![],
    }
}

/// Notes whether the wiki itself failed to answer, which isn't the same as having no such page.
struct Watched<'a> {
    http: &'a dyn Fetch,
    failed: std::sync::atomic::AtomicBool,
}

impl Fetch for Watched<'_> {
    fn get(&self, url: &str) -> Result<String, String> {
        let r = self.http.get(url);
        if r.is_err() && url.starts_with(WIKI_API) {
            self.failed.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        r
    }
}

fn run(job: Job) -> Done {
    run_with(&eql_quest_finder::HttpFetch::new(), job)
}

fn run_with(http: &dyn Fetch, job: Job) -> Done {
    let http = Watched { http, failed: Default::default() };
    let d = look_up(&http, job);
    // Lucy may still have known it
    let found = match &d {
        Done::Item(_, fx) => fx.src == "lucy",
        Done::Spell(_, m) => m.src == "lucy",
        _ => false,
    };
    if http.failed.into_inner() && !found { Done::Failed } else { d }
}

fn look_up(http: &dyn Fetch, job: Job) -> Done {
    let now = history::now_secs();
    match job {
        Job::Item(name, id) => {
            let base = item_base(&name);
            if let Some(w) = wiki_wikitext(http, &base) {
                let fx = parse_wiki_item(&w);
                return Done::Item(base, ItemFx { fx, src: "wiki".into(), t: now });
            }
            if id > 0 {
                if let Ok(h) = http.get(&format!("https://lucy.allakhazam.com/item.html?id={id}")) {
                    let fx = parse_lucy_item(&h);
                    if !fx.is_empty() || h.contains(&base) {
                        return Done::Item(base, ItemFx { fx, src: "lucy".into(), t: now });
                    }
                }
            }
            Done::Item(base, ItemFx { fx: vec![], src: "none".into(), t: now })
        }
        Job::Spell(name, id) => {
            if let Some(m) = wiki_wikitext(http, &name).and_then(|w| parse_wiki_spell(&w)) {
                return Done::Spell(name, SpellMsg { src: "wiki".into(), t: now, ..m });
            }
            if id > 0 {
                if let Some(m) = http.get(&format!("https://lucy.allakhazam.com/spell.html?id={id}")).ok().and_then(|h| parse_lucy_spell(&h)) {
                    return Done::Spell(name, SpellMsg { src: "lucy".into(), t: now, ..m });
                }
            }
            Done::Spell(name, SpellMsg { src: "none".into(), t: now, ..Default::default() })
        }
        Job::Stats(names) => {
            let pages = wiki_pages(http, &names);
            let out = names
                .into_iter()
                .map(|n| {
                    let st = pages.get(&n.to_lowercase()).and_then(|w| optimizer::parse_stats(w)).unwrap_or_default();
                    (n, optimizer::ItemStats { t: now, ..st })
                })
                .collect();
            Done::Stats(out)
        }
        Job::ItemsFx(names) => {
            let pages = wiki_pages(http, &names);
            Done::ItemsFx(
                names
                    .into_iter()
                    .map(|n| {
                        let fx = match pages.get(&n.to_lowercase()) {
                            Some(w) => ItemFx { fx: parse_wiki_item(w), src: "wiki".into(), t: now },
                            None => ItemFx { fx: vec![], src: "none".into(), t: now },
                        };
                        (n, fx)
                    })
                    .collect(),
            )
        }
        Job::Cards(names) => {
            let Some(pages) = wiki_pages_checked(http, &names) else { return Done::Cards(vec![]) };
            Done::Cards(
                names
                    .into_iter()
                    .map(|n| {
                        let c = match pages.get(&n.to_lowercase()) {
                            Some(w) => ItemCard { t: now, ..parse_card(w) },
                            None => ItemCard { lines: vec![], found: false, t: now },
                        };
                        (n, c)
                    })
                    .collect(),
            )
        }
        Job::Slots(names) => {
            let pages = wiki_pages(http, &names);
            // a spell with no page (or no slots) is remembered as empty, so it isn't asked for again
            Done::Slots(names.into_iter().map(|n| {
                let rows = pages.get(&n.to_lowercase()).map(|w| crate::wikislots::parse_page(w)).unwrap_or_default();
                (n, rows)
            }).collect())
        }
        Job::Hint(key, name) => {
            let w = wiki_wikitext(http, &name);
            let mut h = match (&w, key.starts_with("npc:")) {
                (Some(w), true) => hints::parse_npc(w).unwrap_or_default(),
                (Some(w), false) if key.starts_with("named:") => hints::parse_npc(w).unwrap_or_default(),
                (Some(w), false) if key.starts_with("spell:") => hints::parse_spell_source(w),
                (Some(w), false) => hints::parse_item(w),
                (None, _) => Hint::default(),
            };
            if h.src.is_empty() {
                h.src = "none".into();
            }
            h.t = now;
            Done::Hint(key, h)
        }
        Job::SpellData => {
            let r = http.get("https://raw.githubusercontent.com/Amerzel/eql-info/main/docs/data/spells.json").map_err(|e| e.to_string()).and_then(|t| convert_spelldata(&t)).and_then(|j| {
                let n = j.matches("\"id\"").count();
                std::fs::write(spelldata_path(), j).map_err(|e| e.to_string())?;
                Ok(n)
            });
            Done::SpellData(r)
        }
    }
}

impl App {
    /// Queue lookups for what's new: Exaltations in your inventory export, spells in your log without
    /// messages, and the weekly spell data check. Then work through the queue, one page every 1.5 s.
    pub(crate) fn lookups_tick(&mut self, ctx: &egui::Context) {
        if self.settings.offline {
            return;
        }
        let now = Instant::now();
        if !wikisign::ready() || self.lookups.hold.is_some_and(|t| now < t) {
            self.card_want.borrow_mut().clear();
            return;
        }
        // item cards someone is hovering over go first, without waiting for the idle check
        let mut hover: Vec<String> = std::mem::take(&mut *self.card_want.borrow_mut());
        hover.retain(|n| !self.lookups.cards.contains_key(&n.to_lowercase()));
        hover.sort();
        hover.dedup();
        if !hover.is_empty() {
            for c in hover.chunks(40) {
                let j = Job::Cards(c.to_vec());
                if !self.lookups.queue.contains(&j) {
                    self.lookups.queue.push_front(j);
                }
            }
            let soon = self.lookups.last.map(|t| now.duration_since(t) > Duration::from_millis(700)).unwrap_or(true);
            if soon && !self.lookups.busy {
                self.lookups.next = None;
            }
        }
        if self.lookups.next.map(|t| now < t).unwrap_or(false) || self.lookups.busy {
            return;
        }
        if self.lookups.queue.is_empty() {
            // look for new things to look up at most once a minute
            self.lookups.next = Some(now + Duration::from_secs(60));
            for (name, id) in self.exaltations() {
                self.lookups.want(Job::Item(name, id));
            }
            let msgs = spelltimers::spells();
            let d = stackrules::db();
            let mut names: Vec<String> = self.stacking.events.iter().rev().take(400).flat_map(|e| [e.mine.clone(), e.other.clone()]).collect();
            names.extend(self.stacking.casts.keys().cloned());
            for n in names {
                let b = stacking::base_spell(&n);
                if b.is_empty() {
                    continue;
                }
                let has = msgs.get(&b.to_lowercase()).map(|s| !s.on_other.is_empty() || !s.on_you.is_empty()).unwrap_or(false);
                if !has {
                    let id = d.find(&b).map(|v| v.sp.id).unwrap_or(0);
                    self.lookups.want(Job::Spell(b, id));
                }
            }
            // spells in your stacking log that the game's spell file doesn't have: their slots from the wiki
            let mut missing: Vec<String> = Vec::new();
            for e in self.stacking.events.iter().rev().take(400) {
                for n in [&e.mine, &e.other] {
                    let n = n.trim().trim_end_matches('.').to_string();
                    if !n.is_empty() && d.find_game(&n).is_none() && !crate::wikislots::known(&n) && !missing.iter().any(|m| m.eq_ignore_ascii_case(&n)) {
                        missing.push(n);
                    }
                }
            }
            for c in missing.chunks(40) {
                self.lookups.want(Job::Slots(c.to_vec()));
            }
            if history::now_secs() - self.lookups.spelldata_checked > 7 * 86400 {
                self.lookups.want(Job::SpellData);
            }
            for j in self.hint_jobs() {
                self.lookups.want(j);
            }
            if self.lookups.queue.is_empty() {
                return;
            }
        }
        let Some(job) = self.lookups.queue.pop_front() else { return };
        self.lookups.busy = true;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let d = run(job);
            let _ = tx.send(Ev::Looked(Box::new(d)));
            ctx.request_repaint();
        });
    }

    pub(crate) fn on_lookup(&mut self, d: Box<Done>) {
        self.lookups.busy = false;
        self.lookups.next = Some(Instant::now() + Duration::from_millis(1500));
        self.lookups.last = Some(Instant::now());
        match *d {
            Done::Failed => {
                self.lookups.hold = Some(Instant::now() + Duration::from_secs(300));
                return;
            }
            Done::Item(n, fx) => {
                self.lookups.items.insert(n.to_lowercase(), fx);
            }
            Done::Spell(n, m) => {
                if !m.on_other.is_empty() || !m.on_you.is_empty() {
                    self.stacking.add_messages(&n, &m);
                }
                self.lookups.spells.insert(n.to_lowercase(), m);
            }
            Done::Stats(v) => {
                for (n, st) in v {
                    self.lookups.stats.insert(n.to_lowercase(), st);
                }
            }
            Done::ItemsFx(v) => {
                for (n, fx) in v {
                    self.lookups.items.insert(item_base(&n).to_lowercase(), fx);
                }
            }
            Done::Cards(v) => {
                for (n, c) in v {
                    self.lookups.cards.insert(n.to_lowercase(), c);
                }
            }
            Done::Hint(k, h) => {
                self.lookups.hints.insert(k, h);
            }
            Done::Slots(v) => {
                let n = v.iter().filter(|x| !x.1.is_empty()).count();
                crate::wikislots::remember(v);
                if n > 0 {
                    self.stacking.rev += 1;
                    self.feed_dim(&format!("Spell slots for {n} more spell(s) read from the EQL wiki (stacking checks)"));
                }
            }
            Done::SpellData(r) => {
                self.lookups.spelldata_checked = history::now_secs();
                if let Ok(n) = r {
                    self.feed_dim(&format!("Spell data refreshed from eql-info ({n} spells) - used from the next start"));
                }
            }
        }
        self.lookups.rev += 1;
        self.lookups.save();
    }

    /// Exaltations in your inventory export: (name, item number)
    pub(crate) fn exaltations(&self) -> Vec<(String, u32)> {
        let mut out: Vec<(String, u32)> = Vec::new();
        let Some(eq) = game::find_eq_dir(&self.settings.eq_dir) else { return out };
        for f in game::find_inventory_files(&eq) {
            let Ok(t) = std::fs::read_to_string(&f) else { continue };
            for l in t.lines() {
                let p: Vec<&str> = l.split('\t').collect();
                if p.len() >= 3 && p[1].ends_with("(Exaltation)") {
                    let id = p[2].trim().parse().unwrap_or(0);
                    if !out.iter().any(|x| x.0 == p[1]) {
                        out.push((p[1].trim().to_string(), id));
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn cards_survive_saving() {
        let j = r#"{"stats":{},"cards":{"green goblin skin":{"lines":["Slot: PRIMARY"],"found":true,"t":5}}}"#;
        let l: super::Lookups = serde_json::from_str(j).unwrap();
        assert_eq!(l.cards["green goblin skin"].lines[0], "Slot: PRIMARY");
        let back = serde_json::to_string(&l).unwrap();
        assert!(back.contains("\"cards\""));
    }
    #[test]
    fn reads_item_cards() {
        let w = "{{Itempage\n|itemname = Earthshaker\n|statsblock     = \nAttunable, Lore Equipped, Placeable<br>\nSlot: PRIMARY<br>\nSkill: 2H Slashing  Atk Delay: 70<br>\nDMG: 37<br>\nSTR: +6  STA: +6  DEX: -5<br>\nEffect: [[Earthquake|<span class='itemeff'>Earthquake</span>]] (Combat) at Level 45<br>\nSize: GIANT  WT: 16.0<br>\nClass: WAR PAL RNG SHD BER<br>\nRace: ALL<br>\n|focus_effect = Improved Damage III\n|merchant_value = 33p\n}}";
        let c = super::parse_card(w);
        assert_eq!(c.lines[0], "Attunable, Lore Equipped, Placeable");
        assert!(c.lines.contains(&"Skill: 2H Slashing Atk Delay: 70".to_string()));
        assert!(c.lines.contains(&"Effect: Earthquake (Combat) at Level 45".to_string()), "{:?}", c.lines);
        assert!(c.lines.contains(&"Focus: Improved Damage III".to_string()));
        assert_eq!(c.lines.last().unwrap(), "Value: 33p");
    }
    use super::*;
    #[test]
    fn reads_pages() {
        let w = "|statsblock     = \nSlot: EAR<br>\nEffect: [[Enduring Breath|<span class='itemeff'>Enduring Breath</span>]] (Worn)<br>\n|focus_effect   = Improved Damage III\n";
        assert_eq!(parse_wiki_item(w), vec![Fx { kind: "worn".into(), spell: "Enduring Breath".into() }, Fx { kind: "focus".into(), spell: "Improved Damage III".into() }]);
        let w = "Effect:  [[Cure Disease]] (Any Slot, Casting Time: Instant, Recast Time: 6 Seconds)<br>\nFocus Effect: [[Mana Preservation III]]<br>";
        assert_eq!(parse_wiki_item(w), vec![Fx { kind: "click".into(), spell: "Cure Disease".into() }, Fx { kind: "focus".into(), spell: "Mana Preservation III".into() }]);
        let h = r#"<p>Effect: <a href="/spell.html?id=12862"> Enduring Breath</a> (Worn, Casting Time: Instant)</p>"#;
        assert_eq!(parse_lucy_item(h), vec![Fx { kind: "worn".into(), spell: "Enduring Breath".into() }]);
        let w = "| msg_cast_on_you = You feel much faster.\n| msg_cast_on_other = Someone  feels much faster.\n| msg_wears_off = Your speed returns to normal.\n";
        let m = parse_wiki_spell(w).unwrap();
        assert_eq!((m.on_you.as_str(), m.on_other.as_str(), m.fades.as_str()), ("You feel much faster.", "feels much faster.", "Your speed returns to normal."));
        let h = "<div>Cast on you:</div><div>You feel much faster.</div><div>Cast on other:</div><div>Someone  feels much faster.</div><div>Wears off:</div><div>Your speed returns to normal.</div>";
        assert_eq!(parse_lucy_spell(h).unwrap().on_other, "feels much faster.");
        assert_eq!(item_base("Spiky Splintmail (Exaltation)"), "Spiky Splintmail");
    }

    #[test]
    #[ignore]
    fn live_lookups() {
        for (n, id) in [("Spiky Splintmail (Exaltation)", 177858), ("Fishbone Earring (Exaltation)", 10313), ("Obulus Death Shroud (Exaltation)", 4315), ("Shield of the Immaculate (Exaltation)", 11551), ("Fiery Avenger (Exaltation)", 0), ("Refugee Shroud (Exaltation)", 177823)] {
            if let Done::Item(b, fx) = run(Job::Item(n.into(), id)) {
                println!("{b}: {:?} from {}", fx.fx, fx.src);
            }
        }
        for (n, id) in [("Alacrity", 170), ("Augmentation", 0)] {
            if let Done::Spell(b, m) = run(Job::Spell(n.into(), id)) {
                println!("{b}: you '{}' other '{}' fades '{}' from {}", m.on_you, m.on_other, m.fades, m.src);
            }
        }
    }
}

#[cfg(test)]
mod refusal_tests {
    use super::*;

    struct Says(Result<&'static str, &'static str>);
    impl Fetch for Says {
        fn get(&self, _: &str) -> Result<String, String> {
            self.0.map(str::to_string).map_err(str::to_string)
        }
    }

    #[test]
    fn a_refusal_is_not_an_answer() {
        for job in [Job::Item("X".into(), 0), Job::Spell("X".into(), 0), Job::Hint("item:x".into(), "X".into()), Job::Stats(vec!["X".into()]), Job::ItemsFx(vec!["X".into()]), Job::Cards(vec!["X".into()]), Job::Slots(vec!["X".into()])] {
            assert!(matches!(run_with(&Says(Err("HTTP 403")), job.clone()), Done::Failed), "{job:?}");
            assert!(!matches!(run_with(&Says(Ok("{}")), job.clone()), Done::Failed), "{job:?}");
        }
    }

    #[test]
    fn refusals_are_forgotten_once() {
        let fx = |src: &str, t| ItemFx { fx: vec![], src: src.into(), t };
        let mut l = Lookups::default();
        l.items.insert("old blank".into(), fx("none", SIGNING_SINCE - 1));
        l.items.insert("refused".into(), fx("none", SIGNING_SINCE + 1));
        l.items.insert("real".into(), fx("wiki", SIGNING_SINCE + 1));
        l.clear_refusals();
        assert_eq!(l.items.keys().collect::<Vec<_>>(), ["old blank", "real"]);
        l.items.insert("really missing".into(), fx("none", SIGNING_SINCE + 2));
        l.clear_refusals();
        assert!(l.items.contains_key("really missing"));
    }
}
