//! Achievements (and zone keys, which EQL keeps as achievements) from `/outputfile achievements`
//! plus "You have completed achievement: X" lines in the log.
//!
//! Export format (tabs):
//!   Category line                     "General: Keys"
//!   C|I <tab> Achievement             "C\tIslands of Sky Keys"   (C = complete, I = incomplete)
//!   C|I <tab><tab> Objective [<tab> n/m]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui::{self, Color32, RichText};

use crate::{App, Palette};

/// How-to info from the EQL wiki's achievement list (tools/build_achievements.py).
#[derive(serde::Deserialize, Default)]
pub struct HowFile {
    #[serde(default)]
    pub list: std::collections::HashMap<String, How>,
}

#[derive(serde::Deserialize, Default, Clone)]
pub struct How {
    #[allow(dead_code)]
    pub name: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub points: Option<u32>,
    #[serde(default)]
    pub desc: Vec<String>,
    #[serde(default)]
    pub reqs: Vec<HowReq>,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub rewards: Vec<String>,
}

#[derive(serde::Deserialize, Default, Clone)]
pub struct HowReq {
    pub text: String,
    #[serde(default)]
    pub links: Vec<(String, String)>,
}

pub fn how_key(name: &str) -> String {
    name.replace(['\u{2019}', '\u{2018}'], "'").replace(['\u{2014}', '\u{2013}'], "-").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn how_store() -> &'static std::sync::RwLock<std::sync::Arc<HowFile>> {
    static D: std::sync::OnceLock<std::sync::RwLock<std::sync::Arc<HowFile>>> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        let built: HowFile = serde_json::from_str(include_str!("achievements.json")).unwrap_or_default();
        // a fresher copy fetched from the wiki by the periodic check
        let fresh = std::fs::read_to_string(override_path()).ok().and_then(|t| serde_json::from_str::<HowFile>(&t).ok()).filter(|f| f.list.len() >= built.list.len() / 2);
        std::sync::RwLock::new(std::sync::Arc::new(fresh.unwrap_or(built)))
    })
}

pub fn override_path() -> PathBuf {
    crate::app_dir().join("eql_achievements_override.json")
}

pub fn howto(name: &str) -> Option<How> {
    let d = how_store().read().ok()?.clone();
    let k = how_key(name);
    d.list.get(&k).or_else(|| d.list.get(&k.replace("primary class unlock", "class unlock"))).cloned()
}

/// Re-read the EQL wiki's achievement list (same rules as tools/build_achievements.py) and keep it.
pub fn refresh_from_wiki(http: &dyn eql_quest_finder::Fetch) -> Result<usize, String> {
    let raw = http.get("https://eqlwiki.com/index.php?title=Category:Achievements&action=raw")?;
    let list = parse_wiki(&raw);
    if list.len() < 50 {
        return Err(format!("only {} achievements found - kept the old list", list.len()));
    }
    let n = list.len();
    let v = serde_json::json!({"built": crate::history::now_secs(), "list": list});
    std::fs::write(override_path(), v.to_string()).map_err(|e| e.to_string())?;
    let f: HowFile = serde_json::from_value(v).map_err(|e| e.to_string())?;
    if let Ok(mut w) = how_store().write() {
        *w = std::sync::Arc::new(f);
    }
    Ok(n)
}

const B3: &str = "'''";

fn wclean(s: &str) -> (String, Vec<(String, String)>) {
    static R: std::sync::OnceLock<[regex::Regex; 4]> = std::sync::OnceLock::new();
    let r = R.get_or_init(|| {
        [
            regex::Regex::new(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|([^\]]+))?\]\]").unwrap(),
            regex::Regex::new(r"\[https?://\S+\s+([^\]]+)\]").unwrap(),
            regex::Regex::new(r"<[^>]+>").unwrap(),
            regex::Regex::new(r"\s+").unwrap(),
        ]
    });
    let mut links = Vec::new();
    let s = r[0].replace_all(s, |c: &regex::Captures| {
        let page = c[1].trim().to_string();
        let label = c.get(2).map(|m| m.as_str()).unwrap_or(&c[1]).trim().to_string();
        let pl = page.to_lowercase();
        if pl.starts_with("file:") || pl.starts_with("category:") || pl.starts_with("image:") {
            String::new()
        } else {
            links.push((page, label.clone()));
            label
        }
    });
    let s = r[1].replace_all(&s, "$1");
    let s = r[2].replace_all(&s, "");
    let s = s.replace(B3, "").replace("''", "").replace('☐', "").replace("&nbsp;", " ");
    let s = html_escape::decode_html_entities(&s).to_string();
    (r[3].replace_all(&s, " ").trim().to_string(), links)
}

fn wsection(body: &str, titles: &[&str]) -> Vec<HowReq> {
    let Some((i, t)) = titles.iter().find_map(|t| body.find(&format!("{B3}{t}{B3}")).map(|i| (i, *t))) else { return vec![] };
    let rest = &body[i + t.len() + 6..];
    let end = [format!("\n{B3}"), "\n|}".to_string(), "\n{|".to_string()].iter().filter_map(|m| rest.find(m.as_str())).min().unwrap_or(rest.len());
    let rest = &rest[..end];
    let mut items: Vec<String> = Vec::new();
    let mut s = rest;
    while let Some(a) = s.find("<li") {
        let Some(gt) = s[a..].find('>') else { break };
        let Some(b) = s[a + gt..].find("</li>") else { break };
        items.push(s[a + gt + 1..a + gt + b].to_string());
        s = &s[a + gt + b + 5..];
    }
    if items.is_empty() {
        items = rest.lines().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('<')).map(|l| l.to_string()).collect();
    }
    items
        .into_iter()
        .filter_map(|it| {
            let (text, links) = wclean(&it);
            (!text.is_empty()).then_some(HowReq { text, links })
        })
        .collect()
}

pub fn parse_wiki(raw: &str) -> std::collections::HashMap<String, serde_json::Value> {
    let mut out: std::collections::HashMap<String, serde_json::Value> = std::collections::HashMap::new();
    let title = regex::Regex::new(r#"title="Expand or collapse ([^"]+)""#).unwrap();
    let id = regex::Regex::new(r#"\bid="([^"]+)""#).unwrap();
    let pts = regex::Regex::new(r"(\d+)\s*Points?</div>").unwrap();
    let req = format!("{B3}Requirements{B3}");
    for p in raw.split("{| class=\"eoTable2 mw-collapsible").skip(1) {
        let Some(m) = title.captures(p) else { continue };
        let name = html_escape::decode_html_entities(m[1].trim()).to_string();
        if !p.contains(&req) && !p.contains("Points</div>") {
            continue;
        }
        let first = p.lines().next().unwrap_or("");
        let body = p.split_once("\n|-\n|").map(|x| x.1).unwrap_or(p);
        let head = body.split(&req).next().unwrap_or("");
        let desc: Vec<String> = head
            .lines()
            .map(|l| wclean(l).0)
            .filter(|t| !t.is_empty() && how_key(t) != how_key(&name) && !t.starts_with(['{', '|', '!']))
            .take(4)
            .collect();
        let reqs = wsection(body, &["Requirements"]);
        let notes: Vec<String> = wsection(body, &["Notes"]).into_iter().map(|r| r.text).collect();
        let rewards: Vec<String> = wsection(body, &["Rewards", "Reward"]).into_iter().map(|r| r.text).collect();
        let k = how_key(&name);
        let has = out.get(&k).map(|v| v["reqs"].as_array().map(|a| !a.is_empty()).unwrap_or(false)).unwrap_or(false);
        if !has {
            out.insert(
                k,
                serde_json::json!({
                    "name": name,
                    "id": id.captures(first).map(|c| c[1].to_string()),
                    "points": pts.captures(p).and_then(|c| c[1].parse::<u32>().ok()),
                    "desc": desc,
                    "reqs": reqs.iter().map(|r| serde_json::json!({"text": r.text, "links": r.links})).collect::<Vec<_>>(),
                    "notes": notes,
                    "rewards": rewards,
                }),
            );
        }
    }
    out
}

pub const WIKI_LIST: &str = "https://eqlwiki.com/Category:Achievements";

/// What kind of thing an achievement's steps name, and a plain-English hint.
/// Zone achievements: Hunter of X (named mobs), X Traveler (places), Conqueror of X.
pub fn pattern(name: &str) -> Option<(String, Option<String>, Option<crate::sources::Ent>)> {
    use crate::sources::Ent;
    if let Some(z) = name.strip_prefix("Hunter of ") {
        return Some((format!("Kill each named monster listed below in {z}. Right-click a name for where it spawns (TAKP, ZAM, P99)."), Some(z.to_string()), Some(Ent::Npc)));
    }
    if let Some(z) = name.strip_suffix(" Traveler") {
        return Some((format!("Visit each listed spot in {z} - just walk into the area. Your game map's labels usually match the names."), Some(z.to_string()), None));
    }
    if let Some(z) = name.strip_prefix("Conqueror of ") {
        return Some((format!("Kill the listed bosses in {z}."), Some(z.to_string()), Some(Ent::Npc)));
    }
    if let Some(c) = name.strip_prefix("Collections: ") {
        return Some((format!("Collect every listed piece for {c}. Collection items drop or come from quests - right-click one to see where."), None, Some(Ent::Item)));
    }
    if name.starts_with("Slayer") || name.contains("Slayer of") {
        return Some(("Kill the listed kinds of monsters - any zone counts.".into(), None, None));
    }
    None
}

#[derive(Clone, Debug, Default)]
pub struct Objective {
    pub text: String,
    pub done: bool,
    pub progress: Option<(u64, u64)>,
}

#[derive(Clone, Debug, Default)]
pub struct Ach {
    pub name: String,
    pub done: bool,
    pub objectives: Vec<Objective>,
}

#[derive(Clone, Debug, Default)]
pub struct Category {
    pub name: String,
    pub list: Vec<Ach>,
}

impl Category {
    /// "EverQuest: Keys" -> ("EverQuest", "Keys")
    pub fn group(&self) -> (&str, &str) {
        self.name.split_once(": ").map(|(a, b)| (a.trim(), b.trim())).unwrap_or(("Other", self.name.as_str()))
    }
}

pub fn parse(text: &str) -> Vec<Category> {
    let mut cats: Vec<Category> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_end_matches(['\r', '\n']);
        if line.trim().is_empty() {
            continue;
        }
        let tabs = line.chars().skip(1).take_while(|c| *c == '\t').count();
        let flag = line.chars().next().unwrap_or(' ');
        if !(flag == 'C' || flag == 'I') || tabs == 0 {
            cats.push(Category { name: line.trim().to_string(), list: vec![] });
            continue;
        }
        let done = flag == 'C';
        let rest: Vec<&str> = line[1..].trim_start_matches('\t').split('\t').collect();
        let text = rest.first().map(|s| s.trim().to_string()).unwrap_or_default();
        let Some(cat) = cats.last_mut() else { continue };
        if tabs == 1 {
            cat.list.push(Ach { name: text, done, objectives: vec![] });
        } else if let Some(a) = cat.list.last_mut() {
            let progress = rest.get(1).and_then(|p| p.trim().split_once('/')).and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
            a.objectives.push(Objective { text, done, progress });
        }
    }
    // the same category can be listed twice ("General: Keys" and "EverQuest: Keys")
    let mut seen: BTreeSet<String> = BTreeSet::new();
    cats.retain(|c| {
        let sig = format!("{}|{}", c.group().1, c.list.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(","));
        !c.list.is_empty() && seen.insert(sig)
    });
    cats
}

pub struct AchFile {
    pub path: PathBuf,
    pub character: String,
    pub modified: SystemTime,
}

pub fn find_files(dir: &Path) -> Vec<AchFile> {
    let mut v = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return v };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let l = name.to_lowercase();
        if !l.ends_with(".txt") || !l.contains("-achievements") {
            continue;
        }
        let Ok(md) = e.metadata() else { continue };
        let character = name.split(['_', '-', '.']).next().unwrap_or("").to_string();
        v.push(AchFile { path: e.path(), character, modified: md.modified().unwrap_or(SystemTime::UNIX_EPOCH) });
    }
    v.sort_by(|a, b| b.modified.cmp(&a.modified));
    v
}

/// "You have completed achievement: Hunter of The Warsliks Woods"
pub fn completed_line(body: &str) -> Option<&str> {
    body.strip_prefix("You have completed achievement: ").map(|s| s.trim().trim_end_matches('.'))
}

fn is_key_cat(c: &Category) -> bool {
    c.group().1.eq_ignore_ascii_case("keys")
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Show {
    #[default]
    All,
    NotDone,
    Started,
    Done,
}

impl App {
    /// Pick up a new `/outputfile achievements` export (cheap: one directory listing).
    pub(crate) fn ach_refresh(&mut self, force: bool) {
        let Some(dir) = crate::game::find_eq_dir(&self.settings.eq_dir) else { return };
        let files = find_files(&dir);
        let want = self.settings.character.clone();
        let Some(f) = files.iter().find(|f| !want.is_empty() && f.character.eq_ignore_ascii_case(&want)).or_else(|| files.first()) else { return };
        let secs = f.modified.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        if !force && self.ach_loaded.as_ref().map(|(p, s)| p == &f.path && *s == secs).unwrap_or(false) {
            return;
        }
        let Ok(bytes) = std::fs::read(&f.path) else { return };
        let cats = parse(&String::from_utf8_lossy(&bytes));
        if cats.is_empty() {
            return;
        }
        // the export already has everything the log told us up to when it was written
        let before = self.settings.ach_live.len();
        self.settings.ach_live.retain(|(_, at)| *at > secs);
        if self.settings.ach_live.len() != before {
            self.save_settings();
        }
        self.ach = cats;
        self.ach_loaded = Some((f.path.clone(), secs));
        // finished quests (Monk Epic 1.0 ...) tick themselves from the achievements
        self.refresh_checklist(false);
    }

    /// Quests your achievements say you've finished: "Monk Epic 1.0" (achievement) or
    /// "Complete Monk Epic" (Collections objective). Returns quest ids with the achievement that says so.
    pub(crate) fn quests_done_by_ach(&self) -> Vec<(String, String)> {
        let norm = |s: &str| s.to_lowercase().replace("shadow knight", "shadowknight").replace(|c: char| !c.is_alphanumeric(), "");
        let mut done: Vec<(String, String)> = Vec::new();
        for c in &self.ach {
            for a in &c.list {
                if self.ach_done(a) {
                    done.push((norm(&a.name), a.name.clone()));
                }
                for o in &a.objectives {
                    if o.done {
                        if let Some(r) = o.text.strip_prefix("Complete ") {
                            done.push((norm(r.trim_end_matches('.')), format!("{} ({})", a.name, o.text)));
                        }
                    }
                }
            }
        }
        for (n, _) in &self.settings.ach_live {
            done.push((norm(n), n.clone()));
        }
        let mut out = Vec::new();
        for q in &self.qdata.quests {
            let full = norm(&q.name);
            let short = norm(q.name.trim_end_matches(" 1.0"));
            // only quest-like names (epics, named quests) - not short generic ones
            if full.len() < 8 {
                continue;
            }
            if let Some((_, why)) = done.iter().find(|(n, _)| *n == full || (q.name.ends_with(" 1.0") && *n == short)) {
                out.push((q.id.clone(), why.clone()));
            }
        }
        out
    }

    /// A "You have completed achievement" line.
    pub(crate) fn ach_line(&mut self, body: &str, at: i64) {
        let Some(name) = completed_line(body) else { return };
        if self.settings.ach_live.iter().any(|(n, _)| n == name) {
            return;
        }
        self.settings.ach_live.push((name.to_string(), at));
        self.save_settings();
        if !self.backfill {
            let key = self.ach.iter().any(|c| is_key_cat(c) && c.list.iter().any(|a| a.name == name));
            self.toast(crate::ToastKind::Info, if key { "🔑" } else { "🏆" }, if key { "Key earned".into() } else { "Achievement".into() }, vec![name.to_string()]);
        }
    }

    /// Not-done achievements furthest along: (name, fraction, "n/m").
    pub(crate) fn ach_nearly_done(&self, n: usize) -> Vec<(String, f32, String)> {
        let mut v: Vec<(String, f32, String)> = Vec::new();
        for a in self.ach.iter().flat_map(|c| c.list.iter()) {
            if self.ach_done(a) || a.objectives.is_empty() || v.iter().any(|x| x.0 == a.name) {
                continue;
            }
            let (mut have, mut total) = (0u64, 0u64);
            for o in &a.objectives {
                match o.progress {
                    Some((x, m)) => {
                        have += x.min(m);
                        total += m;
                    }
                    None => {
                        have += o.done as u64;
                        total += 1;
                    }
                }
            }
            if total == 0 || have == 0 {
                continue;
            }
            let f = have as f32 / total as f32;
            let txt = if a.objectives.iter().all(|o| o.progress.is_none()) { format!("{have}/{total}") } else { format!("{:.0}%", f * 100.0) };
            v.push((a.name.clone(), f, txt));
        }
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        v.truncate(n);
        v
    }

    /// Key achievements not done yet: (name, parts done, parts).
    pub(crate) fn keys_missing(&self) -> Vec<(String, usize, usize)> {
        let mut v: Vec<(String, usize, usize)> = Vec::new();
        for a in self.ach.iter().filter(|c| is_key_cat(c)).flat_map(|c| c.list.iter()) {
            if self.ach_done(a) || v.iter().any(|x| x.0 == a.name) {
                continue;
            }
            v.push((a.name.clone(), a.objectives.iter().filter(|o| o.done).count(), a.objectives.len()));
        }
        v
    }

    /// An achievement name you can click (caller decides where to) and right-click for outside pages.
    pub(crate) fn ach_link(&self, ui: &mut egui::Ui, name: &str, rt: RichText) -> egui::Response {
        let how = howto(name);
        let r = ui.add(egui::Label::new(rt).sense(egui::Sense::click()));
        let r = r.on_hover_ui(|ui| {
            ui.set_max_width(420.0);
            ui.label(RichText::new(name).strong());
            if let Some(h) = &how {
                for l in h.desc.iter().take(2) {
                    ui.label(RichText::new(l).small().italics());
                }
                for q in h.reqs.iter().take(4) {
                    ui.label(RichText::new(format!("• {}", q.text)).small());
                }
            } else if let Some((hint, _, _)) = pattern(name) {
                ui.label(RichText::new(hint).small());
            }
            ui.label(RichText::new("Click: show it in Achievements · right-click: EQL wiki, EQProgression").small().italics().color(ui.visuals().weak_text_color()));
        });
        let wiki = match how.as_ref().and_then(|h| h.id.clone()) {
            Some(id) => format!("{WIKI_LIST}#{id}"),
            None => format!("https://eqlwiki.com/index.php?search={}", urlencoding::encode(name)),
        };
        let n = name.to_string();
        r.context_menu(|ui| {
            if ui.button(if how.is_some() { "📖 EQL wiki entry" } else { "🔍 Search the EQL wiki" }).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(wiki.clone()));
                ui.close_menu();
            }
            if ui.button("🐸 Search EQProgression").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://www.eqprogression.com/?s={}", urlencoding::encode(&n))));
                ui.close_menu();
            }
            if crate::heraldry::Icon::Copy.button(ui, "Copy name").clicked() {
                ui.ctx().copy_text(n.clone());
                ui.close_menu();
            }
        });
        r
    }

    fn ach_done(&self, a: &Ach) -> bool {
        a.done || self.settings.ach_live.iter().any(|(n, _)| n == &a.name)
    }

    pub(crate) fn ui_achievements(&mut self, ui: &mut egui::Ui, pal: Palette) {
        if self.ach.is_empty() {
            ui.add_space(8.0);
            crate::heraldry::label(ui, RichText::new("🏆 No achievements export yet").strong().size(15.0).color(pal.reward));
            ui.label("In game, type  /outputfile achievements  - it writes <Name>_<server>-Achievements.txt into your EverQuest Legends folder and shows up here by itself.");
            ui.label(RichText::new("Zone keys (Plane of Sky islands, Charasis, Veeshan's Peak, ...) are achievements in EQL, so they show up here too. New ones from your log appear as you earn them.").small().color(pal.weak));
            if !self.settings.ach_live.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new("Earned since (from your log):").strong());
                for (n, _) in self.settings.ach_live.clone() {
                    crate::heraldry::label(ui, RichText::new(format!("✔ {n}")).color(pal.good));
                }
            }
            return;
        }
        let total: usize = self.ach.iter().map(|c| c.list.len()).sum();
        let done: usize = self.ach.iter().flat_map(|c| c.list.iter()).filter(|a| self.ach_done(a)).count();
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new(format!("🏆 {done} / {total} achievements")).strong().size(15.0).color(pal.reward));
            ui.label(RichText::new(format!("({:.0}%)", 100.0 * done as f32 / total.max(1) as f32)).color(pal.weak));
            if let Some((p, secs)) = self.ach_loaded.as_ref().filter(|(_, s)| *s > 1_600_000_000) {
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                ui.label(RichText::new(format!("· {name}, {}", crate::ago(*secs))).small().color(pal.weak))
                    .on_hover_text("Type /outputfile achievements in game to refresh. Achievements you complete after that are picked up from your log (marked ✨).");
            }
        });
        // keys first: that's what most people look this up for
        let mut keys: Vec<Ach> = Vec::new();
        for a in self.ach.iter().filter(|c| is_key_cat(c)).flat_map(|c| c.list.iter()) {
            if !keys.iter().any(|k| k.name == a.name) {
                keys.push(a.clone());
            }
        }
        if !keys.is_empty() {
            egui::Frame::group(ui.style()).stroke(egui::Stroke::new(1.0_f32, pal.amber)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let kd = keys.iter().filter(|a| self.ach_done(a)).count();
                crate::heraldry::label(ui, RichText::new(format!("🔑 Zone keys - {kd} / {}", keys.len())).strong().color(pal.amber));
                ui.horizontal_wrapped(|ui| {
                    for a in &keys {
                        let d = self.ach_done(a);
                        let parts = if a.objectives.len() > 1 { format!(" ({}/{})", a.objectives.iter().filter(|o| o.done).count(), a.objectives.len()) } else { String::new() };
                        let r = ui.label(RichText::new(format!("{} {}{parts}", if d { "✔" } else { "○" }, a.name)).color(if d { pal.good } else { pal.weak }));
                        if !a.objectives.is_empty() {
                            r.on_hover_ui(|ui| {
                                for o in &a.objectives {
                                    ui.label(RichText::new(format!("{} {}", if o.done { "✔" } else { "☐" }, o.text)).color(if o.done { pal.good } else { Color32::GRAY }));
                                }
                            });
                        }
                        ui.add_space(8.0);
                    }
                });
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("🔍");
            ui.add(egui::TextEdit::singleline(&mut self.ach_search).hint_text("search achievements and steps").desired_width(220.0));
            for (s, l) in [(Show::All, "All"), (Show::NotDone, "Not done"), (Show::Started, "Started"), (Show::Done, "Done")] {
                ui.selectable_value(&mut self.ach_show, s, l);
            }
        });
        let q = self.ach_search.trim().to_lowercase();
        let show = self.ach_show;
        let live: BTreeSet<String> = self.settings.ach_live.iter().map(|(n, _)| n.clone()).collect();
        let cats = self.ach.clone();
        let mut groups: Vec<&str> = Vec::new();
        for c in &cats {
            if !groups.contains(&c.group().0) {
                groups.push(c.group().0);
            }
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for g in groups {
                let in_g: Vec<&Category> = cats.iter().filter(|c| c.group().0 == g).collect();
                let gt: usize = in_g.iter().map(|c| c.list.len()).sum();
                let gd: usize = in_g.iter().flat_map(|c| c.list.iter()).filter(|a| a.done || live.contains(&a.name)).count();
                let open = if q.is_empty() { None } else { Some(true) };
                egui::CollapsingHeader::new(RichText::new(format!("{g}  {gd}/{gt}")).strong().color(pal.accent)).id_salt(("achg", g)).open(open).show(ui, |ui| {
                    for c in in_g {
                        let rows: Vec<&Ach> = c
                            .list
                            .iter()
                            .filter(|a| {
                                let d = a.done || live.contains(&a.name);
                                let started = !d && a.objectives.iter().any(|o| o.done || o.progress.map(|p| p.0 > 0).unwrap_or(false));
                                let ok = match show {
                                    Show::All => true,
                                    Show::NotDone => !d,
                                    Show::Started => started,
                                    Show::Done => d,
                                };
                                ok && (q.is_empty() || a.name.to_lowercase().contains(&q) || a.objectives.iter().any(|o| o.text.to_lowercase().contains(&q)))
                            })
                            .collect();
                        if rows.is_empty() {
                            continue;
                        }
                        let cd = c.list.iter().filter(|a| a.done || live.contains(&a.name)).count();
                        egui::CollapsingHeader::new(RichText::new(format!("{}  {cd}/{}", c.group().1, c.list.len())).color(pal.reward)).id_salt(("achc", &c.name)).open(open).show(ui, |ui| {
                            for a in rows {
                                let fresh = !a.done && live.contains(&a.name);
                                let d = a.done || fresh;
                                let od = a.objectives.iter().filter(|o| o.done).count();
                                let title = format!(
                                    "{} {}{}{}",
                                    if d { "✔" } else { "☐" },
                                    a.name,
                                    if !d && a.objectives.len() > 1 { format!("  ({od}/{})", a.objectives.len()) } else { String::new() },
                                    if fresh { "  ✨" } else { "" }
                                );
                                let col = if d { pal.good } else { ui.visuals().text_color() };
                                let how = howto(&a.name);
                                let how = how.as_ref();
                                let pat = pattern(&a.name);
                                let quest = self.quest_index(&a.name);
                                // a single objective that just repeats the name adds nothing
                                let trivial = a.objectives.len() == 1 && a.objectives[0].progress.is_none() && how_key(&a.objectives[0].text) == how_key(&a.name);
                                let has_more = how.map(|h| !h.desc.is_empty() || !h.notes.is_empty() || !h.rewards.is_empty() || h.reqs.iter().any(|r| !r.links.is_empty())).unwrap_or(false) || pat.is_some() || quest.is_some();
                                let r = if (a.objectives.is_empty() || trivial) && !has_more {
                                    ui.label(RichText::new(title).color(col))
                                } else {
                                    egui::CollapsingHeader::new(RichText::new(title).color(col))
                                        .id_salt(("acha", &c.name, &a.name))
                                        .show(ui, |ui| {
                                            if let Some(h) = how {
                                                for l in &h.desc {
                                                    ui.label(RichText::new(l).small().italics().color(pal.weak));
                                                }
                                            }
                                            if let Some((hint, zone, _)) = &pat {
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(RichText::new(format!("👉 {hint}")).small().color(pal.accent));
                                                    if let Some(z) = zone {
                                                        self.ent(ui, z, crate::sources::Ent::Zone, RichText::new(format!("📍 {z}")).small().color(pal.teal));
                                                    }
                                                });
                                            }
                                            if let Some(qi) = quest {
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.label(RichText::new("👉 Finish this quest:").small().color(pal.accent));
                                                    let qn = self.qdata.quests[qi].name.clone();
                                                    self.quest_link(ui, &pal, &qn, RichText::new(format!("📜 {qn}")).small().color(pal.reward));
                                                });
                                            }
                                            let kind = pat.as_ref().and_then(|p| p.2);
                                            if !trivial {
                                                for o in &a.objectives {
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.label(RichText::new(if o.done || d { "✔" } else { "☐" }).color(if o.done || d { pal.good } else { pal.weak }));
                                                        let oc = if o.done || d { pal.good } else { ui.visuals().text_color() };
                                                        // the wiki's link for this step, or the step itself when it names a mob / item / key
                                                        let link = how.and_then(|h| h.reqs.iter().find(|r| how_key(&r.text) == how_key(&o.text) || how_key(&r.text).starts_with(&how_key(&o.text))).and_then(|r| r.links.first().cloned()));
                                                        let rt = RichText::new(&o.text).small().color(oc);
                                                        match (&link, kind, is_key_cat(c)) {
                                                            (Some((page, _)), _, _) => {
                                                                let k = crate::sources::guess_kind(page, &[]);
                                                                self.ent(ui, page, k, rt);
                                                            }
                                                            (None, Some(k), _) => {
                                                                self.ent(ui, &o.text, k, rt);
                                                            }
                                                            (None, None, true) => {
                                                                self.ent(ui, &o.text, crate::sources::Ent::Item, rt);
                                                            }
                                                            _ => {
                                                                ui.label(rt);
                                                            }
                                                        }
                                                        // "Complete the achievement "X"": show how far along X is
                                                        let sub = o.text.strip_prefix("Complete the achievement \"").and_then(|r| r.strip_suffix('"'));
                                                        let sub_prog = sub.filter(|_| !o.done && !d).and_then(|n| cats.iter().flat_map(|c| c.list.iter()).find(|x| x.name.eq_ignore_ascii_case(n))).and_then(|x| {
                                                            let (mut a, mut b) = (0u64, 0u64);
                                                            for so in &x.objectives {
                                                                match so.progress {
                                                                    Some((n, m)) => {
                                                                        a += n.min(m);
                                                                        b += m;
                                                                    }
                                                                    None => {
                                                                        a += so.done as u64;
                                                                        b += 1;
                                                                    }
                                                                }
                                                            }
                                                            (b > 0).then_some((a, b))
                                                        });
                                                        if let Some((n, m)) = o.progress.or(sub_prog) {
                                                            let f = (n as f32 / m.max(1) as f32).clamp(0.0, 1.0);
                                                            ui.add(egui::ProgressBar::new(f).desired_width(140.0).text(format!("{n}/{m}")));
                                                        }
                                                    });
                                                }
                                            }
                                            if let Some(h) = how {
                                                for n in &h.notes {
                                                    ui.label(RichText::new(format!("📝 {n}")).small().color(pal.weak));
                                                }
                                                if !h.rewards.is_empty() {
                                                    crate::heraldry::label(ui, RichText::new(format!("🎁 {}", h.rewards.join(", "))).small().color(pal.reward));
                                                }
                                            }
                                            ui.horizontal_wrapped(|ui| {
                                                if let Some(p) = how.and_then(|h| h.points) {
                                                    ui.label(RichText::new(format!("{p} points")).small().color(pal.weak));
                                                }
                                                let url = match how.and_then(|h| h.id.clone()) {
                                                    Some(id) => format!("{WIKI_LIST}#{id}"),
                                                    None => format!("https://eqlwiki.com/index.php?search={}", urlencoding::encode(&a.name)),
                                                };
                                                crate::sources::link_to(ui, RichText::new(if how.is_some() { "📖 EQL wiki entry" } else { "🔍 search the EQL wiki" }).small(), url);
                                                if let Some(z) = pat.as_ref().and_then(|p| p.1.clone()) {
                                                    crate::sources::link_to(ui, RichText::new(format!("📖 {z} on the EQL wiki")).small(), format!("https://eqlwiki.com/index.php?search={}", urlencoding::encode(&z)));
                                                }
                                            });
                                        })
                                        .header_response
                                };
                                let name = a.name.clone();
                                r.context_menu(|ui| {
                                    if crate::heraldry::Icon::Link.button(ui, "Look it up on the EQL wiki").clicked() {
                                        ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://eqlwiki.com/index.php?search={}", urlencoding::encode(&name))));
                                        ui.close_menu();
                                    }
                                    if crate::heraldry::Icon::Copy.button(ui, "Copy name").clicked() {
                                        ui.ctx().copy_text(name.clone());
                                        ui.close_menu();
                                    }
                                });
                            }
                        });
                    }
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wiki_parser_matches_builder() {
        let Ok(raw) = std::fs::read_to_string("/tmp/ach_wiki.txt") else { return };
        let r = parse_wiki(&raw);
        let py: serde_json::Value = serde_json::from_str(include_str!("achievements.json")).unwrap();
        let pyl = py["list"].as_object().unwrap();
        assert_eq!(r.len(), pyl.len());
        let mut diff = 0;
        for (k, v) in pyl {
            let rv = &r[k];
            if rv["reqs"] != v["reqs"] || rv["notes"] != v["notes"] || rv["rewards"] != v["rewards"] || rv["id"] != v["id"] || rv["desc"] != v["desc"] {
                if diff < 3 {
                    eprintln!("{k}\n py {v}\n rs {rv}");
                }
                diff += 1;
            }
        }
        assert_eq!(diff, 0);
    }
    #[test]
    fn parses_export() {
        let t = "General: Keys\r\nC\tIslands of Sky Keys\r\nC\t\tKey of Swords\r\nI\t\tVeeshan's Key\r\nI\tHole Key\r\nI\t\tHole Key\r\nSlayer: General\r\nI\tUndead\r\nI\t\tAnimated Armors, Ghosts.\t8472/10000\r\nEverQuest: Keys\r\nC\tIslands of Sky Keys\r\nC\t\tKey of Swords\r\nI\t\tVeeshan's Key\r\nI\tHole Key\r\nI\t\tHole Key\r\n";
        let c = parse(t);
        assert_eq!(c.len(), 2, "duplicate Keys category dropped");
        assert_eq!(c[0].group(), ("General", "Keys"));
        assert!(c[0].list[0].done);
        assert_eq!(c[0].list[0].objectives.len(), 2);
        assert!(!c[0].list[0].objectives[1].done);
        assert_eq!(c[1].list[0].objectives[0].progress, Some((8472, 10000)));
        assert_eq!(completed_line("You have completed achievement: Hunter of The Warsliks Woods"), Some("Hunter of The Warsliks Woods"));
    }

    #[test]
    fn real_export() {
        let p = "/mnt/user-data/uploads/Everquest Legends/Aylia_freeport-Achievements.txt";
        let Ok(t) = std::fs::read_to_string(p) else { return };
        let c = parse(&t);
        let n: usize = c.iter().map(|c| c.list.len()).sum();
        eprintln!("{} categories, {n} achievements", c.len());
        assert!(c.iter().any(|c| is_key_cat(c) && c.list.iter().any(|a| a.name == "Islands of Sky Keys" && a.done)));
    }
}
