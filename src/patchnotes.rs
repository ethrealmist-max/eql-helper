//! EverQuest Legends patch notes: read from the EQL wiki's "Patch Notes" page (which copies the
//! official Discord / website notes) on the usual periodic wiki check, and kept in a log on this
//! PC for good - a patch stays in the log even if the wiki page is later trimmed or reworded.

use super::*;
use serde::{Deserialize, Serialize};

pub const PAGE: &str = "Patch Notes";

/// One check of both sources.
pub struct Fetched {
    pub wiki: Result<Option<(String, Vec<Note>)>, String>,
    pub official: Result<Vec<(String, Note)>, String>,
}
pub const WIKI_URL: &str = "https://eqlwiki.com/Patch_Notes";
pub const OFFICIAL_URL: &str = "https://www.everquestlegends.com/patch-notes";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Note {
    /// the wiki heading, e.g. "2026-12-10 - Hotfix"
    pub key: String,
    /// "2026-12-10" (empty if the heading has no date)
    pub date: String,
    pub title: String,
    /// "Rulers of Kunark Era", "Classic Era", ...
    pub era: String,
    /// (section heading, lines) - lines start with "• " (indented for sub-points)
    pub sections: Vec<(String, Vec<String>)>,
    /// when this app first saw it
    #[serde(default)]
    pub first_seen: i64,
    /// when the wiki last changed its text (0 = never)
    #[serde(default)]
    pub updated: i64,
    #[serde(default)]
    pub read: bool,
    /// "official" (everquestlegends.com) or "wiki"
    #[serde(default)]
    pub source: String,
    /// the official article's address, if it came from there
    #[serde(default)]
    pub url: String,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Log {
    pub notes: Vec<Note>,
    /// the wiki page revision we last read
    #[serde(default)]
    pub wiki_ts: String,
    #[serde(default)]
    pub checked: i64,
    /// official articles already read (their page names)
    #[serde(default)]
    pub official_seen: Vec<String>,
}

fn path() -> PathBuf {
    app_dir().join("eql_patch_notes.json")
}

impl Log {
    pub fn load() -> Log {
        let mut l: Log = std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        // older logs: one key per patch whichever site it came from
        for n in &mut l.notes {
            if n.source.is_empty() {
                n.source = "wiki".into();
            }
            if !n.date.is_empty() {
                n.key = note_key(&n.date, &n.title);
            }
        }
        let mut seen = std::collections::HashSet::new();
        l.notes.retain(|n| seen.insert(n.key.clone()));
        // notes read before the article reader knew where the page's article ends
        let mut cleaned = false;
        for n in &mut l.notes {
            let before: usize = n.sections.iter().map(|s| s.1.len()).sum();
            sanitize(&mut n.sections);
            cleaned |= n.sections.iter().map(|s| s.1.len()).sum::<usize>() != before;
        }
        if cleaned {
            l.save();
        }
        l
    }

    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path(), t);
        }
    }

    pub fn unread(&self) -> usize {
        self.notes.iter().filter(|n| !n.read).count()
    }

    /// Add new patches and update changed ones. Returns the keys of new patches.
    pub fn merge(&mut self, ts: String, parsed: Vec<Note>) -> Vec<String> {
        let now = history::now_secs();
        let first_run = self.notes.is_empty();
        let mut new = Vec::new();
        for mut p in parsed {
            match self.notes.iter_mut().find(|n| n.key == p.key) {
                // the official notes win over the wiki's copy of the same patch
                Some(n) if n.source == "official" && p.source != "official" => {}
                Some(n) if n.source != "official" && p.source == "official" => {
                    n.sections = p.sections;
                    n.title = p.title;
                    n.url = p.url;
                    n.source = p.source;
                    if n.era.is_empty() {
                        n.era = p.era;
                    }
                }
                Some(n) => {
                    if p.source == "official" {
                        p.era = n.era.clone();
                    }
                    if n.sections != p.sections || (n.era != p.era && !p.era.is_empty()) {
                        n.sections = p.sections;
                        n.era = p.era;
                        n.updated = now;
                        n.read = false;
                    }
                }
                None => {
                    if p.era.is_empty() {
                        // same era as the patch before it
                        p.era = self.notes.iter().filter(|n| n.date <= p.date && !n.era.is_empty()).max_by(|a, b| a.date.cmp(&b.date)).map(|n| n.era.clone()).unwrap_or_default();
                    }
                    p.first_seen = now;
                    // the first time: only the last couple of weeks count as new
                    // an old patch seen for the first time isn't news (the first run: only the last 2 weeks count)
                    p.read = !recent(&p.date, if first_run { 14 } else { 30 });
                    if !p.read {
                        new.push(p.key.clone());
                    }
                    self.notes.push(p);
                }
            }
        }
        // newest first; undated ones after, in the order seen
        self.notes.sort_by(|a, b| b.date.cmp(&a.date).then(b.first_seen.cmp(&a.first_seen)));
        if !ts.is_empty() {
            self.wiki_ts = ts;
        }
        self.checked = now;
        new
    }
}

fn recent(date: &str, days: i64) -> bool {
    let p: Vec<i64> = date.split('-').filter_map(|x| x.parse().ok()).collect();
    if p.len() != 3 {
        return false;
    }
    // days since 1970 (civil calendar)
    let (y, m, d) = (p[0], p[1], p[2]);
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days_since = era * 146097 + doe - 719468;
    history::now_secs() / 86400 - days_since <= days
}

fn api_url(content: bool) -> String {
    format!(
        "https://eqlwiki.com/api.php?action=query&prop=revisions&rvprop={}&rvslots=main&titles={}&redirects=1&format=json&formatversion=2",
        if content { "timestamp%7Ccontent" } else { "timestamp" },
        urlencoding::encode(PAGE)
    )
}

/// Ok(None) = the page hasn't changed since `known_ts`.
pub fn fetch(http: &dyn eql_quest_finder::Fetch, known_ts: &str) -> Result<Option<(String, Vec<Note>)>, String> {
    let head: serde_json::Value = serde_json::from_str(&http.get(&api_url(false))?).map_err(|e| e.to_string())?;
    let ts = head["query"]["pages"][0]["revisions"][0]["timestamp"].as_str().unwrap_or("").to_string();
    if ts.is_empty() {
        return Err("no Patch Notes page on the wiki".into());
    }
    if ts == known_ts {
        return Ok(None);
    }
    let full: serde_json::Value = serde_json::from_str(&http.get(&api_url(true))?).map_err(|e| e.to_string())?;
    let rev = &full["query"]["pages"][0]["revisions"][0];
    let text = rev["slots"]["main"]["content"].as_str().ok_or("empty page")?;
    let notes = parse(text);
    if notes.is_empty() {
        return Err("couldn't read the Patch Notes page".into());
    }
    Ok(Some((rev["timestamp"].as_str().unwrap_or(&ts).to_string(), notes)))
}

/// Wiki markup -> plain text.
pub fn clean(s: &str) -> String {
    static RES: std::sync::OnceLock<[regex::Regex; 6]> = std::sync::OnceLock::new();
    let r = RES.get_or_init(|| {
        [
            regex::Regex::new(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]").unwrap(),
            regex::Regex::new(r"\[https?://\S+\s+([^\]]*)\]").unwrap(),
            regex::Regex::new(r"\[https?://[^\]\s]+\]").unwrap(),
            regex::Regex::new(r"\{\{[^}]*\}\}").unwrap(),
            regex::Regex::new(r"<br\s*/?>").unwrap(),
            regex::Regex::new(r"<[^>]+>").unwrap(),
        ]
    });
    let s = r[0].replace_all(s, "$1");
    let s = r[1].replace_all(&s, "$1");
    let s = r[2].replace_all(&s, "");
    let s = r[3].replace_all(&s, "");
    let s = r[4].replace_all(&s, " ");
    let s = r[5].replace_all(&s, "");
    s.replace("'''", "").replace("''", "").replace("&nbsp;", " ").replace("&amp;", "&").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn heading(l: &str) -> Option<(usize, String)> {
    let t = l.trim();
    if !t.starts_with('=') {
        return None;
    }
    let n = t.chars().take_while(|c| *c == '=').count();
    let m = t.chars().rev().take_while(|c| *c == '=').count();
    if m == 0 || t.len() <= n + m {
        return None;
    }
    Some((n.min(m), clean(t[n..t.len() - m].trim())))
}

pub fn parse(text: &str) -> Vec<Note> {
    let date_re = regex::Regex::new(r"^(\d{4}-\d{2}-\d{2})\s*[-–—:]?\s*(.*)$").unwrap();
    let mut out: Vec<Note> = Vec::new();
    let mut era = String::new();
    for raw in text.lines() {
        let l = raw.trim_end();
        if let Some((lvl, h)) = heading(l) {
            match lvl {
                1 => era = h.trim_end_matches(" Patch Notes").to_string(),
                2 => {
                    let (date, title) = match date_re.captures(&h) {
                        Some(c) => (c[1].to_string(), c[2].trim().to_string()),
                        None => (String::new(), h.clone()),
                    };
                    let title = if title.is_empty() { "Patch Notes".to_string() } else { title };
                    let key = if date.is_empty() { h.clone() } else { note_key(&date, &title) };
                    out.push(Note { key, date, title, era: era.clone(), sections: vec![], first_seen: 0, updated: 0, read: false, source: "wiki".into(), url: String::new() });
                }
                _ => {
                    if let Some(n) = out.last_mut() {
                        n.sections.push((h, vec![]));
                    }
                }
            }
            continue;
        }
        let Some(n) = out.last_mut() else { continue };
        let t = l.trim();
        if t.is_empty() || t.starts_with("{{") || t.starts_with("{|") || t.starts_with("|") || t.starts_with("[[Category") || t.starts_with("__") || t.starts_with("These patch notes are from") {
            continue;
        }
        let depth = t.chars().take_while(|c| *c == '*' || *c == '#').count();
        let body = clean(t[depth..].trim());
        if body.is_empty() {
            continue;
        }
        let line = if depth > 0 { format!("{}• {body}", "    ".repeat(depth - 1)) } else { body };
        if n.sections.is_empty() {
            n.sections.push((String::new(), vec![]));
        }
        if let Some(s) = n.sections.last_mut() {
            s.1.push(line);
        }
    }
    // drop empty sections and empty patches
    for n in &mut out {
        n.sections.retain(|s| !s.1.is_empty());
    }
    out.retain(|n| !n.sections.is_empty());
    out
}

/// How often to look for new patch notes.
const EVERY: std::time::Duration = std::time::Duration::from_secs(20 * 60);

/// One key per patch whichever site it came from: "2026-12-10 - Hotfix", "2026-12-15 - Patch Notes".
pub fn note_key(date: &str, title: &str) -> String {
    let t = title.to_lowercase();
    let kind = if t.contains("hotfix") {
        "Hotfix"
    } else if t.contains("beta") {
        "Beta Patch Notes"
    } else {
        "Patch Notes"
    };
    format!("{date} - {kind}")
}

pub const OFFICIAL_LIST: &str = "https://www.everquestlegends.com/patch-notes";

/// "Patch Notes - December 15, 2026" -> "2026-12-15"
fn title_date(t: &str) -> Option<String> {
    let re = regex::Regex::new(r"(January|February|March|April|May|June|July|August|September|October|November|December)\s+(\d{1,2}),\s*(\d{4})").ok()?;
    let c = re.captures(t)?;
    let m = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"].iter().position(|x| *x == &c[1])? + 1;
    Some(format!("{}-{:02}-{:02}", &c[3], m, c[2].parse::<u32>().ok()?))
}

/// The official site's article body (HTML) -> sections of lines.
pub fn parse_official_body(h: &str) -> Vec<(String, Vec<String>)> {
    // the article: from the body's opening tag to its own closing </section> (the page footer, store bar
    // and scripts come after that)
    let body = match h.find("news-article-body") {
        Some(a) => {
            let start = h[a..].find('>').map(|x| a + x + 1).unwrap_or(a);
            let end = h[start..].find("</section>").map(|x| start + x).unwrap_or(h.len());
            &h[start..end]
        }
        None => h,
    };
    // scripts, styles and page templates are never notes
    let strip = regex::Regex::new(r"(?is)<(script|style|template|noscript)[^>]*>.*?</(script|style|template|noscript)>|<%.*?%>").unwrap();
    let body_owned = strip.replace_all(body, " ").to_string();
    let body = body_owned.as_str();
    let tag = regex::Regex::new(r"(?s)<(/?)([a-zA-Z0-9]+)[^>]*>").unwrap();
    let mut secs: Vec<(String, Vec<String>)> = vec![(String::new(), vec![])];
    let mut depth: usize = 0;
    let mut text = String::new();
    let mut in_head = false;
    let mut head = String::new();
    let mut first_p = true;
    let flush = |secs: &mut Vec<(String, Vec<String>)>, text: &mut String, depth: usize| {
        let t = html_escape::decode_html_entities(text.trim()).split_whitespace().collect::<Vec<_>>().join(" ");
        text.clear();
        if t.is_empty() {
            return;
        }
        let line = if depth > 0 { format!("{}• {t}", "    ".repeat(depth - 1)) } else { t };
        secs.last_mut().unwrap().1.push(line);
    };
    let mut last = 0;
    for c in tag.captures_iter(body) {
        let m = c.get(0).unwrap();
        let between = &body[last..m.start()];
        last = m.end();
        if in_head {
            head.push_str(between);
        } else {
            text.push_str(between);
        }
        let close = &c[1] == "/";
        match c[2].to_lowercase().as_str() {
            "h1" | "h2" | "h3" | "h4" | "h5" => {
                if close {
                    in_head = false;
                    let h = html_escape::decode_html_entities(head.trim()).split_whitespace().collect::<Vec<_>>().join(" ");
                    head.clear();
                    if !h.is_empty() {
                        secs.push((h, vec![]));
                    }
                } else {
                    flush(&mut secs, &mut text, depth);
                    in_head = true;
                }
            }
            "ul" | "ol" => {
                flush(&mut secs, &mut text, depth);
                if close {
                    depth = depth.saturating_sub(1);
                } else {
                    depth += 1;
                }
            }
            "li" => flush(&mut secs, &mut text, depth),
            "p" | "div" if close => {
                // the first line just repeats the title ("EverQuest Legends Patch Notes- 12/15/2026")
                let t = text.trim().to_lowercase();
                if first_p && depth == 0 && secs.len() == 1 && (t.contains("patch notes") || t.contains("hotfix")) {
                    text.clear();
                }
                first_p = false;
                flush(&mut secs, &mut text, depth);
            }
            "br" => text.push(' '),
            _ => {}
        }
    }
    text.push_str(&body[last..]);
    flush(&mut secs, &mut text, depth);
    sanitize(&mut secs);
    secs
}

/// A line that's part of the web page, not the notes.
pub fn junk(line: &str) -> bool {
    let l = line.trim().trim_start_matches('•').trim();
    let ll = l.to_lowercase();
    l.is_empty()
        || ll.contains("previous article")
        || ll.contains("next article")
        || l.contains("window.")
        || l.contains("<%")
        || l.contains("%>")
        || l.contains("{ %>")
        || l.contains("??=")
        || ll.contains("data-ga4")
        || ll.contains("target=\"_blank\"")
        || ll == "buy now"
        || ll.contains("applicable taxes")
        || ll.contains("base game and an active subscription")
        || ll.starts_with("join the ne")
        || ll.contains("edition - ")
        || (l.contains('<') && l.contains('>') && regex::Regex::new(r"</?[a-zA-Z][^>]*>").map(|r| r.is_match(l)).unwrap_or(false))
}

/// Cut a note at the end of the article and drop page leftovers; also drop a first line that only
/// repeats the title ("EverQuest Legends Update - 10/13/2026").
pub fn sanitize(secs: &mut Vec<(String, Vec<String>)>) {
    let mut ended = false;
    for (h, lines) in secs.iter_mut() {
        if ended {
            lines.clear();
            continue;
        }
        if let Some(i) = lines.iter().position(|l| {
            let ll = l.to_lowercase();
            ll.contains("previous article") || ll.contains("next article") || l.contains("window.DGC")
        }) {
            lines.truncate(i);
            ended = true;
        }
        lines.retain(|l| !junk(l));
        if junk(h) {
            h.clear();
        }
    }
    if let Some((h, lines)) = secs.first_mut() {
        if h.is_empty() {
            let title = regex::Regex::new(r"(?i)^everquest legends .*(update|patch|hotfix).*\d").unwrap();
            while lines.first().map(|l| title.is_match(l)).unwrap_or(false) {
                lines.remove(0);
            }
        }
    }
    secs.retain(|s| !s.1.is_empty());
}

/// New official patch notes (the ones not read before). Returns (page name, note).
pub fn fetch_official(http: &dyn eql_quest_finder::Fetch, seen: &[String]) -> Result<Vec<(String, Note)>, String> {
    let page = http.get(OFFICIAL_LIST)?;
    let i = page.find("window.EQL.News.articles").ok_or("no article list on the official site")?;
    let j = page[i..].find('[').ok_or("no article list")? + i;
    let mut de = serde_json::Deserializer::from_str(&page[j..]).into_iter::<serde_json::Value>();
    let list = de.next().ok_or("no article list")?.map_err(|e| e.to_string())?;
    let kind = regex::Regex::new(r#"window\.EQL\.News\.type\s*=\s*['"]([^'"]+)"#).unwrap().captures(&page).map(|c| c[1].to_string()).unwrap_or_else(|| "patch-notes".into());
    let mut out = Vec::new();
    for a in list.as_array().into_iter().flatten() {
        let name = a["pageName"].as_str().unwrap_or_default().to_string();
        let title = a["title"].as_str().unwrap_or_default().trim().to_string();
        if name.is_empty() || seen.contains(&name) {
            continue;
        }
        let date = title_date(&title).unwrap_or_default();
        let url = format!("https://www.everquestlegends.com/{kind}/{name}");
        let html = match http.get(&url) {
            Ok(h) => h,
            Err(_) => continue, // try again next time
        };
        let sections = parse_official_body(&html);
        if sections.is_empty() {
            continue;
        }
        let key = if date.is_empty() { title.clone() } else { note_key(&date, &title) };
        let short = title.split(" - ").next().unwrap_or(&title).trim().to_string();
        out.push((name, Note { key, date, title: short, era: String::new(), sections, first_seen: 0, updated: 0, read: false, source: "official".into(), url }));
        if out.len() >= 40 {
            break;
        }
    }
    Ok(out)
}

impl App {
    /// Every 20 minutes (and a few seconds after start-up): any new official patch notes? The wiki's
    /// copy is only looked at once a day.
    /// Runs on its own, whatever the quest-update setting is.
    pub(crate) fn patch_tick(&mut self, ctx: &egui::Context) {
        if self.settings.offline {
            return;
        }
        let now = std::time::Instant::now();
        let next = *self.patch_next.get_or_insert(now + std::time::Duration::from_secs(5));
        if self.patch_busy || now < next {
            if !self.patch_busy {
                ctx.request_repaint_after(next - now);
            }
            return;
        }
        self.patch_busy = true;
        self.patch_next = Some(now + EVERY);
        let ts = self.patch.wiki_ts.clone();
        let seen = self.patch.official_seen.clone();
        let wiki_only = self.settings.patch_wiki_only;
        // "Check now" zeroes patch_wiki_asked. Without a username that gives one message, not one an hour.
        let (t, asked) = (history::now_secs(), self.settings.patch_wiki_asked);
        let ask_wiki = wiki_watch::due(asked, t) && (asked == 0 || wikisign::ready());
        if ask_wiki {
            self.settings.patch_wiki_asked = t;
            self.save_settings();
        }
        if wiki_only && !ask_wiki {
            self.patch_busy = false;
            return;
        }
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let http = eql_quest_finder::HttpFetch::new();
            let official = if wiki_only { Ok(vec![]) } else { fetch_official(&http, &seen) };
            let wiki = if ask_wiki { fetch(&http, &ts) } else { Ok(None) };
            let _ = tx.send(Ev::Patch(Box::new(Fetched { wiki, official })));
            ctx.request_repaint();
        });
    }

    /// A finished check: merge into the log, tell the player about new ones.
    pub(crate) fn on_patch_notes(&mut self, f: Box<Fetched>) {
        self.patch_busy = false;
        let mut fresh = Vec::new();
        // the official site first, so its version of a patch is the one kept
        match f.official {
            Ok(list) => {
                let mut notes = Vec::new();
                for (name, n) in list {
                    self.patch.official_seen.push(name);
                    notes.push(n);
                }
                if !notes.is_empty() {
                    fresh.extend(self.patch.merge(String::new(), notes));
                }
            }
            Err(e) => self.feed_dim(&format!("Couldn't read the official patch notes ({e}) - will try again later")),
        }
        let res = f.wiki;
        match res {
            Err(e) => {
                self.settings.patch_wiki_asked = wiki_watch::retry_soon(history::now_secs());
                self.save_settings();
                self.feed_dim(&format!("Couldn't read the patch notes from the EQL wiki ({e}) - will try again later"));
                self.patch.checked = history::now_secs();
                self.patch.save();
            }
            Ok(None) => {
                self.patch.checked = history::now_secs();
                self.patch.save();
            }
            Ok(Some((ts, notes))) => {
                fresh.extend(self.patch.merge(ts, notes));
            }
        }
        self.patch.save();
        {
            {
                if !fresh.is_empty() {
                    let msg = format!("📰 New EverQuest Legends patch notes: {}", fresh.iter().take(3).cloned().collect::<Vec<_>>().join(", "));
                    self.feed_dim(&msg);
                    if self.settings.overlay_on {
                        self.toast(ToastKind::Info, "📰", "New patch notes".into(), fresh.iter().take(3).cloned().collect());
                    }
                }
            }
        }
    }

    pub(crate) fn ui_patch_notes(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new("📰 EverQuest Legends patch notes").strong().size(16.0).color(pal.accent));
            let n = self.patch.notes.len();
            let unread = self.patch.unread();
            ui.label(RichText::new(format!("{n} patches logged{}", if unread > 0 { format!(" · {unread} new") } else { String::new() })).color(pal.weak));
        });
        ui.label(
            RichText::new("Read from the official site (everquestlegends.com/patch-notes) every 20 minutes while the app runs, and from the EQL wiki's Patch Notes page once a day - no app update needed. Where both have a patch, the official text is kept. Every patch is kept here for good, even if the wiki changes later. Item, NPC and zone names are links.")
                .small()
                .color(pal.weak),
        );
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.patch_search).hint_text("search all patch notes...").desired_width(240.0));
            if !self.patch_search.is_empty() && ui.small_button("✖").clicked() {
                self.patch_search.clear();
            }
            if ui.add_enabled(!self.settings.offline, egui::Button::new(if self.patch_busy { "⏳ checking..." } else { "🔄 Check now" })).on_disabled_hover_text("Offline Only Mode is on").clicked() && !self.patch_busy {
                self.patch.wiki_ts.clear();
                self.settings.patch_wiki_asked = 0;
                self.patch_next = Some(std::time::Instant::now());
                ui.ctx().request_repaint();
            }
            let mut wo = self.settings.patch_wiki_only;
            if ui
                .checkbox(&mut wo, RichText::new("wiki only").small())
                .on_hover_text("Read patch notes from the EQL wiki only. The official site usually has them first (the wiki copies them, sometimes a day later).")
                .changed()
            {
                self.settings.patch_wiki_only = wo;
                self.save_settings();
            }
            if self.patch.unread() > 0 && crate::heraldry::button(ui, "✔ Mark all read").clicked() {
                for n in &mut self.patch.notes {
                    n.read = true;
                }
                self.patch.save();
            }
            crate::sources::link_to(ui, RichText::new("📖 EQL wiki page").small(), WIKI_URL);
            crate::sources::link_to(ui, RichText::new("🌐 official site").small(), OFFICIAL_URL);
            if self.patch.checked > 0 {
                ui.label(RichText::new(format!("checked {}", crate::ago(self.patch.checked))).small().color(pal.weak));
            }
        });
        ui.separator();
        if self.patch.notes.is_empty() {
            ui.add_space(20.0);
            ui.label("No patch notes yet - they're read from the wiki a few seconds after the app starts (click Check now).");
            return;
        }
        let q = self.patch_search.trim().to_lowercase();
        let mut mark: Vec<usize> = Vec::new();
        let mut last_era = String::new();
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            for (i, n) in self.patch.notes.iter().enumerate() {
                let hits: Vec<(usize, Vec<usize>)> = if q.is_empty() {
                    vec![]
                } else {
                    n.sections
                        .iter()
                        .enumerate()
                        .map(|(si, s)| (si, s.1.iter().enumerate().filter(|(_, l)| l.to_lowercase().contains(&q) || s.0.to_lowercase().contains(&q)).map(|(li, _)| li).collect::<Vec<_>>()))
                        .filter(|(_, v)| !v.is_empty())
                        .collect()
                };
                if !q.is_empty() && hits.is_empty() && !n.key.to_lowercase().contains(&q) {
                    continue;
                }
                if n.era != last_era {
                    last_era = n.era.clone();
                    ui.add_space(6.0);
                    ui.label(RichText::new(n.era.to_uppercase()).strong().color(pal.conts[1]));
                }
                let mut head = format!("{}  {}", if n.date.is_empty() { "" } else { &n.date }, n.title);
                if !n.read {
                    head = format!("🆕 {head}");
                }
                let col = if n.read { ui.visuals().text_color() } else { pal.reward };
                let lines: usize = n.sections.iter().map(|s| s.1.len()).sum();
                let r = egui::CollapsingHeader::new(RichText::new(format!("{head}   ({lines} changes{})", if n.updated > 0 && !n.read { ", updated" } else { "" })).strong().color(col))
                    .id_salt(("patch", &n.key))
                    .default_open(i == 0 || !n.read)
                    .open(if q.is_empty() { None } else { Some(true) })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(if n.source == "official" { "from everquestlegends.com" } else { "from the EQL wiki" }).small().color(pal.weak));
                            if !n.url.is_empty() {
                                crate::sources::link_to(ui, RichText::new("open the official page").small(), &n.url);
                            }
                        });
                        for (si, (h, ls)) in n.sections.iter().enumerate() {
                            let only = hits.iter().find(|(s, _)| *s == si).map(|(_, v)| v.clone());
                            if !q.is_empty() && only.is_none() {
                                continue;
                            }
                            if !h.is_empty() {
                                ui.label(RichText::new(h).strong().color(pal.teal));
                            }
                            for (li, l) in ls.iter().enumerate() {
                                if let Some(o) = &only {
                                    if !o.contains(&li) {
                                        continue;
                                    }
                                }
                                ui.horizontal_wrapped(|ui| {
                                    ui.add_space(8.0);
                                    self.linked_text(ui, l, |s| RichText::new(s), pal.teal);
                                });
                            }
                            ui.add_space(4.0);
                        }
                    });
                if r.header_response.clicked() && !n.read {
                    mark.push(i);
                }
            }
        });
        if !mark.is_empty() {
            for i in mark {
                self.patch.notes[i].read = true;
            }
            self.patch.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wiki_patch_notes() {
        let t = "{{TOC limit|2}}\nintro\n= Rulers of Kunark Era Patch Notes =\nblurb\n== 2026-12-10 - Hotfix ==\nThese patch notes are from the Official discord\n=== General === \n* Fixed [[Dragon Punch]] / [[Tail Rake|Rake]] tooltips.\n** sub point '''bold'''\n=== Empty ===\n== 2026-12-09 - Hotfix ==\n* One [https://x.y link text] thing\n= Classic Era Patch Notes =\n== Beta notes ==\n* old\n";
        let n = parse(t);
        assert_eq!(n.len(), 3);
        assert_eq!(n[0].date, "2026-12-10");
        assert_eq!(n[0].title, "Hotfix");
        assert_eq!(n[0].era, "Rulers of Kunark Era");
        assert_eq!(n[0].sections.len(), 1);
        assert_eq!(n[0].sections[0].1, vec!["• Fixed Dragon Punch / Rake tooltips.".to_string(), "    • sub point bold".to_string()]);
        assert_eq!(n[1].sections[0].1, vec!["• One link text thing".to_string()]);
        assert_eq!(n[2].era, "Classic Era");
        assert_eq!(n[2].date, "");
        let mut log = Log::default();
        let new = log.merge("t1".into(), n.clone());
        assert!(log.notes.len() == 3 && new.len() <= 3);
        // the same again: nothing new
        assert!(log.merge("t2".into(), n).is_empty());
    }

    #[test]
    fn official_footer_is_not_notes() {
        let h = r#"<section class="news-article-body"><p><strong>EverQuest Legends Patch Notes- 12/16/2026</strong></p><h3>Items</h3><ul><li>Fixed armor.</li></ul></section>
<div class="nav">&lt; Previous Article Next Article &gt;</div><script>window.DGC ??= {}; window.DGC.Packs.skus = ["X"];</script>
<section class="packs"><p>NOTE: Base game and an active subscription required.</p><p>* Plus applicable taxes</p><p><% data.products.forEach(function(product) { %></p><a>Buy Now</a></section>"#;
        let s = parse_official_body(h);
        assert_eq!(s, vec![("Items".to_string(), vec!["• Fixed armor.".to_string()])]);
        let mut saved = vec![("Interface".to_string(), vec!["• Real line.".to_string(), "< Previous Article Next Article > window.DGC ??= {};".to_string(), "Buy Now".to_string()]), ("More".to_string(), vec!["junk after".to_string()])];
        sanitize(&mut saved);
        assert_eq!(saved, vec![("Interface".to_string(), vec!["• Real line.".to_string()])]);
    }

    #[test]
    fn parses_official_article() {
        let h = r#"<header>x</header><section class="news-article-body"><p><strong>EverQuest Legends Patch Notes- 12/15/2026</strong></p>
<h2>Spells</h2>
<ul>
<li>The Spells window now has a <em>Source</em> column.</li>
<li>Teleports renamed:<ul><li>Wind of the North is now Circle of Skyfire Mountains</li></ul></li>
</ul>
<h2>Items &amp; Loot</h2><p>Some text&nbsp;here.</p><ul><li>Fixed Jagged&#39;s drop.</li></ul></section><footer></footer>"#;
        let s = parse_official_body(h);
        assert_eq!(s.len(), 2, "{s:?}");
        assert_eq!(s[0].0, "Spells");
        assert_eq!(s[0].1, vec!["• The Spells window now has a Source column.", "• Teleports renamed:", "    • Wind of the North is now Circle of Skyfire Mountains"]);
        assert_eq!(s[1].0, "Items & Loot");
        assert_eq!(s[1].1, vec!["Some text here.", "• Fixed Jagged's drop."]);
        assert_eq!(title_date("Hotfix Notes - December 9, 2026").as_deref(), Some("2026-12-09"));
        assert_eq!(note_key("2026-12-09", "Hotfix Notes - December 9, 2026"), "2026-12-09 - Hotfix");
    }

    #[test]
    #[ignore]
    fn live_official() {
        let http = eql_quest_finder::HttpFetch::new();
        let n = fetch_official(&http, &[]).unwrap();
        for (_, x) in n.iter().take(3) {
            println!("{} | {} sections | first: {:?}", x.key, x.sections.len(), x.sections.first().map(|s| (&s.0, s.1.first())));
        }
        println!("{} official patches", n.len());
        assert!(n.len() > 10);
    }

    #[test]
    #[ignore]
    fn live_wiki() {
        let http = eql_quest_finder::HttpFetch::new();
        let (_, n) = fetch(&http, "").unwrap().unwrap();
        println!("{} patches; newest {} ({} sections)", n.len(), n[0].key, n[0].sections.len());
        assert!(n.len() > 20);
    }
}

#[cfg(test)]
mod junk_check {
    use super::*;
    #[test]
    #[ignore]
    fn no_junk_live_or_saved() {
        let http = eql_quest_finder::HttpFetch::new();
        let mut bad = 0;
        let mut lines = 0;
        for (_, n) in fetch_official(&http, &[]).unwrap() {
            for (h, ls) in &n.sections {
                for l in ls.iter().chain(std::iter::once(h)) {
                    lines += 1;
                    if l.contains("window.") || l.contains("<%") || l.contains("Previous Article") || l.contains("Buy Now") || l.contains("taxes") {
                        bad += 1;
                        println!("LIVE JUNK {}: {l}", n.key);
                    }
                }
            }
            if let Some((h, ls)) = n.sections.last() {
                println!("{} ends: [{h}] {:?}", n.key, ls.last());
            }
        }
        println!("live lines {lines}, junk {bad}");
        let t = std::fs::read_to_string(std::env::var("PN").unwrap()).unwrap();
        let mut l: Log = serde_json::from_str(&t).unwrap();
        let mut b2 = 0;
        for n in &mut l.notes {
            sanitize(&mut n.sections);
            for (_, ls) in &n.sections {
                for x in ls {
                    if x.contains("window.") || x.contains("<%") || x.contains("Previous Article") || x.contains("Buy Now") || x.contains("taxes") {
                        b2 += 1;
                    }
                }
            }
        }
        println!("saved junk after cleaning {b2}");
        assert_eq!(bad + b2, 0);
    }
}
