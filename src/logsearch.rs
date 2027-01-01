//! Home > 📜 Log search: find anything in your logs (live ones and the archived .gz ones), filter by
//! chat type, who said it and when, and jump to it to read the lines around it. Lines are coloured
//! the way your game colours them: the [TextColors] section of eqclient.ini (your /color choices).
//! Reads files only.

use eframe::egui::{self, Color32, RichText};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::{App, Palette};

/// What kind of line it is. The number is the game's colour slot (User_N in eqclient.ini [TextColors]).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Say,
    Tell,
    Group,
    Guild,
    Raid,
    Ooc,
    Auction,
    Shout,
    Yell,
    Emote,
    /// a chat channel (General, your own channels); its number 1-10
    Channel(u8),
    YouHit,
    HitYou,
    YouMiss,
    MissYou,
    OtherHit,
    OtherMiss,
    NonMelee,
    YourDeath,
    OtherDeath,
    Spells,
    OthersSpells,
    WornOff,
    SpellFail,
    Loot,
    Random,
    Xp,
    Other,
}

/// Every kind of line, with a name, for the colour settings.
pub const ALL_KINDS: [(Kind, &str); 28] = [
    (Kind::Say, "Say"),
    (Kind::Tell, "Tells"),
    (Kind::Group, "Group"),
    (Kind::Guild, "Guild"),
    (Kind::Raid, "Raid"),
    (Kind::Channel(1), "Chat channels"),
    (Kind::Ooc, "OOC"),
    (Kind::Auction, "Auction"),
    (Kind::Shout, "Shout"),
    (Kind::Yell, "Yell for help"),
    (Kind::Emote, "Emotes"),
    (Kind::YouHit, "You hit"),
    (Kind::HitYou, "Hits on you"),
    (Kind::YouMiss, "You miss"),
    (Kind::MissYou, "Misses on you"),
    (Kind::OtherHit, "Others hitting"),
    (Kind::OtherMiss, "Others missing"),
    (Kind::NonMelee, "Spell / non-melee damage"),
    (Kind::YourDeath, "Your death"),
    (Kind::OtherDeath, "Other deaths"),
    (Kind::Spells, "Your spells"),
    (Kind::OthersSpells, "Others' spells"),
    (Kind::WornOff, "Spell worn off"),
    (Kind::SpellFail, "Spell failures"),
    (Kind::Loot, "Loot"),
    (Kind::Random, "Random rolls"),
    (Kind::Xp, "Experience"),
    (Kind::Other, "Everything else"),
];

impl Kind {
    /// The name used for its colour setting.
    pub fn name(self) -> &'static str {
        let k = if let Kind::Channel(_) = self { Kind::Channel(1) } else { self };
        ALL_KINDS.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or("Everything else")
    }

    /// The User_N colour slot in eqclient.ini (EverQuest's chat colour list).
    pub fn slot(self) -> Option<u16> {
        Some(match self {
            Kind::Say => 1,
            Kind::Tell => 2,
            Kind::Group => 3,
            Kind::Guild => 4,
            Kind::Ooc => 5,
            Kind::Auction => 6,
            Kind::Shout => 7,
            Kind::Emote => 8,
            Kind::Spells => 9,
            Kind::YouHit => 10,
            Kind::HitYou => 11,
            Kind::YouMiss => 12,
            Kind::MissYou => 13,
            Kind::YourDeath => 22,
            Kind::OtherDeath => 23,
            Kind::OtherHit => 24,
            Kind::OtherMiss => 25,
            Kind::Yell => 27,
            Kind::NonMelee => 28,
            Kind::WornOff => 29,
            Kind::Loot => 31,
            Kind::Random => 32,
            Kind::OthersSpells => 33,
            Kind::SpellFail => 34,
            Kind::Channel(n) => 35 + n.clamp(1, 10) as u16,
            Kind::Raid => 48,
            Kind::Xp => 55,
            Kind::Other => return None,
        })
    }

    /// Colour when the game's own isn't known.
    fn fallback(self) -> Color32 {
        match self {
            Kind::Say | Kind::YouHit | Kind::YouMiss => Color32::from_rgb(230, 230, 230),
            Kind::Tell => Color32::from_rgb(190, 40, 190),
            Kind::Group => Color32::from_rgb(0, 220, 220),
            Kind::Guild => Color32::from_rgb(127, 255, 40),
            Kind::Raid => Color32::from_rgb(255, 150, 0),
            Kind::Ooc | Kind::Auction => Color32::from_rgb(0, 170, 0),
            Kind::Shout | Kind::HitYou | Kind::YourDeath => Color32::from_rgb(255, 60, 60),
            Kind::Channel(_) => Color32::from_rgb(230, 170, 90),
            Kind::Spells | Kind::OthersSpells | Kind::WornOff | Kind::NonMelee => Color32::from_rgb(110, 110, 240),
            Kind::Loot | Kind::Xp => Color32::from_rgb(240, 240, 0),
            _ => Color32::from_rgb(180, 180, 180),
        }
    }

    pub fn group(self) -> Group {
        match self {
            Kind::Say | Kind::Tell | Kind::Group | Kind::Guild | Kind::Raid | Kind::Ooc | Kind::Auction | Kind::Shout | Kind::Yell | Kind::Emote | Kind::Channel(_) => Group::Chat,
            Kind::YouHit | Kind::HitYou | Kind::YouMiss | Kind::MissYou | Kind::OtherHit | Kind::OtherMiss | Kind::NonMelee | Kind::YourDeath | Kind::OtherDeath => Group::Combat,
            Kind::Spells | Kind::OthersSpells | Kind::WornOff | Kind::SpellFail => Group::Spells,
            Kind::Loot | Kind::Random => Group::Loot,
            Kind::Xp => Group::Xp,
            Kind::Other => Group::Other,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Group {
    Chat,
    Combat,
    Spells,
    Loot,
    Xp,
    Other,
}

pub const GROUPS: [(Group, &str); 6] = [
    (Group::Chat, "💬 Chat"),
    (Group::Combat, "⚔ Combat"),
    (Group::Spells, "✨ Spells"),
    (Group::Loot, "💰 Loot & rolls"),
    (Group::Xp, "⭐ Experience"),
    (Group::Other, "📄 Everything else"),
];

/// Chat kinds you can pick one by one.
pub const CHAT_KINDS: [(Kind, &str); 10] = [
    (Kind::Say, "Say"),
    (Kind::Tell, "Tells"),
    (Kind::Group, "Group"),
    (Kind::Guild, "Guild"),
    (Kind::Raid, "Raid"),
    (Kind::Channel(1), "Channels"),
    (Kind::Ooc, "OOC"),
    (Kind::Auction, "Auction"),
    (Kind::Shout, "Shout"),
    (Kind::Emote, "Emotes"),
];

/// What kind of line, and who said it (for chat).
pub fn classify(body: &str) -> (Kind, Option<String>) {
    let speaker = |sep: &str| body.split_once(sep).map(|(w, _)| w.trim().to_string());
    if let Some(i) = body.find(", '") {
        let head = &body[..i];
        let who_of = |suffix: &str| head.strip_suffix(suffix).map(|w| w.trim().to_string());
        // chat channels: "Zurak tells General:1, '...'" / "You tell General:1, '...'"
        if let Some((w, rest)) = head.split_once(" tells ").or_else(|| head.split_once(" tell ")) {
            if let Some((_, n)) = rest.rsplit_once(':') {
                if let Ok(n) = n.trim().parse::<u8>() {
                    return (Kind::Channel(n.clamp(1, 10)), Some(w.trim().to_string()));
                }
            }
            if rest == "the group" || rest == "your party" {
                return (Kind::Group, Some(w.trim().to_string()));
            }
            if rest == "the guild" {
                return (Kind::Guild, Some(w.trim().to_string()));
            }
            if rest == "the raid" || rest == "your raid" {
                return (Kind::Raid, Some(w.trim().to_string()));
            }
            if rest == "you" || rest.starts_with("you") {
                return (Kind::Tell, Some(w.trim().to_string()));
            }
        }
        if head.starts_with("You told ") {
            return (Kind::Tell, Some("You".into()));
        }
        if let Some(w) = who_of(" says out of character").or_else(|| who_of(" say out of character")) {
            return (Kind::Ooc, Some(w));
        }
        if let Some(w) = who_of(" auctions").or_else(|| who_of(" auction")) {
            return (Kind::Auction, Some(w));
        }
        if let Some(w) = who_of(" shouts").or_else(|| who_of(" shout")) {
            return (Kind::Shout, Some(w));
        }
        if let Some(w) = who_of(" say to your guild").or_else(|| who_of(" tells the guild")) {
            return (Kind::Guild, Some(w));
        }
        if let Some(w) = who_of(" says").or_else(|| who_of(" say")) {
            return (Kind::Say, Some(w));
        }
    }
    if body.contains(" YELLS ") || body.contains(" yells for help") {
        return (Kind::Yell, speaker(" "));
    }
    if body.starts_with("You gain ") && body.contains("experience") || body.starts_with("You have gained a level") || body.contains("ability point") && body.starts_with("You have gained") {
        return (Kind::Xp, None);
    }
    if body.starts_with("--") && body.contains(" looted ") || body.starts_with("You receive ") || body.contains(" has looted ") || body.starts_with("You have looted") {
        return (Kind::Loot, None);
    }
    if body.starts_with("**A Magic Die is rolled") || body.starts_with("**It could have been any number") {
        return (Kind::Random, None);
    }
    if body.starts_with("You have been slain") || body == "You died." {
        return (Kind::YourDeath, None);
    }
    if body.contains(" has been slain by ") || body.starts_with("You have slain ") || body.ends_with(" died.") {
        return (Kind::OtherDeath, None);
    }
    if body.ends_with(" spell has worn off.") || body.contains("has worn off of ") {
        return (Kind::WornOff, None);
    }
    if body.starts_with("Your spell fizzles") || body.starts_with("Your spell is interrupted") || body.starts_with("Your target resisted") || body.contains("spell did not take hold") {
        return (Kind::SpellFail, None);
    }
    if body.starts_with("You begin casting ") || body.starts_with("You begin singing ") {
        return (Kind::Spells, None);
    }
    if body.contains(" begins to cast ") || body.contains(" begins casting ") || body.contains(" begins singing ") {
        return (Kind::OthersSpells, None);
    }
    if body.contains(" non-melee damage") || body.contains("points of damage from your") || body.contains("by non-melee for") {
        return (Kind::NonMelee, None);
    }
    if body.starts_with("You ") && body.contains(" for ") && body.contains(" point") && body.contains("damage") {
        return (Kind::YouHit, None);
    }
    if (body.contains(" YOU for ") || body.contains(" you for ")) && body.contains("damage") {
        return (Kind::HitYou, None);
    }
    if body.starts_with("You try to ") && body.contains(", but miss") {
        return (Kind::YouMiss, None);
    }
    if body.contains(" tries to ") && body.contains(" YOU, but ") {
        return (Kind::MissYou, None);
    }
    if body.contains(" tries to ") && body.contains(", but ") {
        return (Kind::OtherMiss, None);
    }
    if body.contains(" for ") && body.contains(" points of damage") {
        return (Kind::OtherHit, None);
    }
    if let Some(w) = body.strip_suffix('.').and_then(|b| b.split_once(' ')).filter(|(_, rest)| rest.starts_with("smiles") || rest.starts_with("waves") || rest.starts_with("bows") || rest.starts_with("cheers") || rest.starts_with("laughs") || rest.starts_with("dances")) {
        return (Kind::Emote, Some(w.0.to_string()));
    }
    (Kind::Other, None)
}

/// Your chat colours from eqclient.ini: [TextColors] User_N_Red / _Green / _Blue.
pub fn read_colors(ini: &str) -> HashMap<u16, Color32> {
    let mut parts: HashMap<u16, [Option<u8>; 3]> = HashMap::new();
    let mut in_sec = false;
    for line in ini.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_sec = l.eq_ignore_ascii_case("[TextColors]");
            continue;
        }
        if !in_sec {
            continue;
        }
        let Some((k, v)) = l.split_once('=') else { continue };
        let Some(rest) = k.trim().strip_prefix("User_") else { continue };
        let Some((n, ch)) = rest.split_once('_') else { continue };
        let (Ok(n), Ok(v)) = (n.parse::<u16>(), v.trim().parse::<u8>()) else { continue };
        let e = parts.entry(n).or_insert([None; 3]);
        match ch {
            "Red" => e[0] = Some(v),
            "Green" => e[1] = Some(v),
            "Blue" => e[2] = Some(v),
            _ => {}
        }
    }
    parts.into_iter().filter_map(|(n, [r, g, b])| Some((n, Color32::from_rgb(r?, g?, b?)))).collect()
}

/// The search you typed: every word must be there; "quoted words" must be there together.
pub fn terms(q: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = q.trim();
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('"') {
            let (phrase, after) = r.split_once('"').unwrap_or((r, ""));
            if !phrase.trim().is_empty() {
                out.push(phrase.trim().to_lowercase());
            }
            rest = after.trim_start();
        } else {
            let (w, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            out.push(w.to_lowercase());
            rest = after.trim_start();
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub file: PathBuf,
    /// line number in that file, from 0
    pub line: usize,
    pub time: i64,
    pub stamp: String,
    pub body: String,
    pub kind: Kind,
    pub who: Option<String>,
    /// character the log belongs to
    pub character: String,
}

/// What to look for.
#[derive(Clone, Debug)]
pub struct Query {
    pub terms: Vec<String>,
    pub who: String,
    pub groups: Vec<Group>,
    /// chat kinds to keep (when Chat is on); empty = all chat
    pub chat: Vec<Kind>,
    /// only lines newer than this (unix secs), 0 = all
    pub since: i64,
    pub files: Vec<PathBuf>,
    pub max: usize,
}

impl Query {
    pub fn matches(&self, body: &str, kind: Kind, who: Option<&str>) -> bool {
        if !self.groups.contains(&kind.group()) {
            return false;
        }
        if kind.group() == Group::Chat && !self.chat.is_empty() {
            let k = if let Kind::Channel(_) = kind { Kind::Channel(1) } else { kind };
            if !self.chat.contains(&k) {
                return false;
            }
        }
        if !self.who.trim().is_empty() {
            let w = self.who.trim().to_lowercase();
            if !who.map(|x| x.to_lowercase().contains(&w)).unwrap_or(false) {
                return false;
            }
        }
        if self.terms.is_empty() {
            return true;
        }
        let lb = body.to_lowercase();
        self.terms.iter().all(|t| lb.contains(t.as_str()))
    }
}

fn open_lines(p: &Path) -> Option<Box<dyn BufRead>> {
    let f = std::fs::File::open(p).ok()?;
    if p.extension().map(|e| e.eq_ignore_ascii_case("gz")).unwrap_or(false) {
        Some(Box::new(BufReader::new(flate2::read::GzDecoder::new(f))))
    } else {
        Some(Box::new(BufReader::new(f)))
    }
}

/// One log line, read even if it isn't valid UTF-8.
fn next_line(r: &mut dyn BufRead, buf: &mut Vec<u8>) -> Option<String> {
    buf.clear();
    match r.read_until(b'\n', buf) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(String::from_utf8_lossy(buf).trim_end_matches(['\r', '\n']).to_string()),
    }
}

/// "[Sun Dec 13 21:39:03 2026] text" -> ("Sun Dec 13 21:39:03 2026", "text")
pub fn split(line: &str) -> Option<(&str, &str)> {
    let r = line.strip_prefix('[')?;
    let (ts, body) = r.split_once("] ")?;
    Some((ts, body))
}

fn char_of(p: &Path) -> String {
    let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    n.strip_prefix("eqlog_").and_then(|r| r.split('_').next()).unwrap_or("").to_string()
}

#[derive(Default)]
pub struct Out {
    pub hits: Vec<Hit>,
    pub lines_read: u64,
    pub files_done: usize,
    pub files_total: usize,
    pub done: bool,
    pub capped: bool,
}

/// Search in the background. Newest results first once done.
pub fn run(q: Query, out: Arc<Mutex<Out>>, gen: Arc<AtomicU64>, my_gen: u64, ctx: egui::Context) {
    std::thread::spawn(move || {
        let stale = || gen.load(Ordering::SeqCst) != my_gen;
        let total = q.files.len();
        if let Ok(mut o) = out.lock() {
            o.files_total = total;
        }
        let mut buf = Vec::new();
        let mut found: Vec<Hit> = Vec::new();
        let mut capped = false;
        // newest files first, so a capped search keeps the recent lines
        for (fi, p) in q.files.iter().rev().enumerate() {
            if stale() {
                return;
            }
            let Some(mut r) = open_lines(p) else { continue };
            let character = char_of(p);
            let mut n = 0usize;
            let mut in_file: Vec<Hit> = Vec::new();
            while let Some(line) = next_line(&mut *r, &mut buf) {
                n += 1;
                if n % 200_000 == 0 {
                    if stale() {
                        return;
                    }
                    if let Ok(mut o) = out.lock() {
                        o.lines_read += 200_000;
                    }
                    ctx.request_repaint();
                }
                let Some((ts, body)) = split(&line) else { continue };
                // quick reject before the slower checks
                if let Some(t0) = q.terms.first() {
                    if !body.to_lowercase().contains(t0.as_str()) && q.who.trim().is_empty() {
                        continue;
                    }
                }
                let (kind, who) = classify(body);
                if !q.matches(body, kind, who.as_deref()) {
                    continue;
                }
                let time = crate::lockouts::log_time(&line).unwrap_or(0);
                if q.since > 0 && time < q.since {
                    continue;
                }
                in_file.push(Hit { file: p.clone(), line: n - 1, time, stamp: ts.to_string(), body: body.to_string(), kind, who, character: character.clone() });
            }
            in_file.reverse();
            found.extend(in_file);
            if found.len() >= q.max {
                found.truncate(q.max);
                capped = true;
            }
            if let Ok(mut o) = out.lock() {
                o.files_done = fi + 1;
                o.hits = found.clone();
                o.capped = capped;
            }
            ctx.request_repaint();
            if capped {
                break;
            }
        }
        found.sort_by(|a, b| b.time.cmp(&a.time));
        if stale() {
            return;
        }
        if let Ok(mut o) = out.lock() {
            o.hits = found;
            o.done = true;
            o.capped = capped;
        }
        ctx.request_repaint();
    });
}

/// The lines around a hit: (line number, text).
pub fn context(file: &Path, line: usize, before: usize, after: usize) -> Vec<(usize, String)> {
    let Some(mut r) = open_lines(file) else { return Vec::new() };
    let from = line.saturating_sub(before);
    let mut buf = Vec::new();
    let mut out = Vec::new();
    let mut n = 0usize;
    while let Some(l) = next_line(&mut *r, &mut buf) {
        if n >= from {
            out.push((n, l));
        }
        n += 1;
        if n > line + after {
            break;
        }
    }
    out
}

/// The screen's state.
pub struct State {
    pub query: String,
    pub who: String,
    pub groups: Vec<Group>,
    pub chat: Vec<Kind>,
    /// 0 = all time, else days
    pub days: u32,
    pub all_chars: bool,
    pub out: Arc<Mutex<Out>>,
    pub gen: Arc<AtomicU64>,
    pub searched: bool,
    /// the hit you opened: its lines around it
    pub open: Option<(Hit, Vec<(usize, String)>)>,
    pub colors: Option<HashMap<u16, Color32>>,
    pub use_game_colors: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            query: String::new(),
            who: String::new(),
            groups: vec![Group::Chat, Group::Combat, Group::Spells, Group::Loot, Group::Xp, Group::Other],
            chat: Vec::new(),
            days: 0,
            all_chars: false,
            out: Arc::new(Mutex::new(Out::default())),
            gen: Arc::new(AtomicU64::new(0)),
            searched: false,
            open: None,
            colors: None,
            use_game_colors: true,
        }
    }
}

impl App {
    fn ls_color(&self, kind: Kind, pal: &Palette) -> Color32 {
        // your own colour for this kind wins
        if let Some([r, g, b]) = self.settings.log_colors.get(kind.name()) {
            return Color32::from_rgb(*r, *g, *b);
        }
        let s = &self.lsearch;
        if !s.use_game_colors {
            return match kind.group() {
                Group::Chat => pal.accent,
                Group::Combat => pal.warn,
                Group::Spells => pal.violet,
                Group::Loot | Group::Xp => pal.reward,
                Group::Other => pal.weak,
            };
        }
        let c = kind.slot().and_then(|n| s.colors.as_ref().and_then(|m| m.get(&n).copied())).unwrap_or_else(|| kind.fallback());
        // keep very dark game colours readable on the app's background
        let lum = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
        if lum < 70.0 {
            Color32::from_rgb(c.r().saturating_add(70), c.g().saturating_add(70), c.b().saturating_add(70))
        } else {
            c
        }
    }

    fn ls_start(&mut self, ctx: &egui::Context) {
        let mut files = if self.lsearch.all_chars { self.all_logs_full() } else { Vec::new() };
        if !self.lsearch.all_chars {
            // the character you're playing: archives first (oldest), then the live log
            let mut logs = self.all_logs();
            logs.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
            let want = self.settings.character.to_lowercase();
            let pick = logs
                .iter()
                .rev()
                .find(|p| !want.is_empty() && p.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with(&format!("eqlog_{want}_"))).unwrap_or(false))
                .or(logs.last())
                .cloned();
            if let Some(l) = pick {
                files.extend(crate::logarchive::archives_for(&l));
                files.push(l);
            }
        }
        let s = &mut self.lsearch;
        let since = if s.days == 0 { 0 } else { crate::history::now_secs() - s.days as i64 * 86400 };
        let q = Query { terms: terms(&s.query), who: s.who.clone(), groups: s.groups.clone(), chat: s.chat.clone(), since, files, max: 5000 };
        let my = s.gen.fetch_add(1, Ordering::SeqCst) + 1;
        s.out = Arc::new(Mutex::new(Out::default()));
        s.searched = true;
        s.open = None;
        run(q, s.out.clone(), s.gen.clone(), my, ctx.clone());
    }

    pub(crate) fn ui_log_search(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        if self.lsearch.colors.is_none() {
            let eq = crate::game::find_eq_dir(&self.settings.eq_dir);
            let m = eq.and_then(|d| std::fs::read(d.join("eqclient.ini")).ok()).map(|b| read_colors(&String::from_utf8_lossy(&b))).unwrap_or_default();
            self.lsearch.colors = Some(m);
        }
        let mut go = false;
        crate::group_box(ui, pal, "📜 Search your logs", pal.accent, |ui| {
            ui.horizontal_wrapped(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut self.lsearch.query).hint_text("words to find (\"quotes\" for an exact phrase)").desired_width(340.0));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    go = true;
                }
                ui.label(RichText::new("said by").small().color(pal.weak));
                let r2 = ui.add(egui::TextEdit::singleline(&mut self.lsearch.who).hint_text("anyone").desired_width(130.0));
                if r2.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    go = true;
                }
                egui::ComboBox::from_id_salt("ls_days")
                    .selected_text(match self.lsearch.days {
                        0 => "all time".to_string(),
                        1 => "last 24 hours".to_string(),
                        d => format!("last {d} days"),
                    })
                    .show_ui(ui, |ui| {
                        for (d, t) in [(0, "all time"), (1, "last 24 hours"), (7, "last 7 days"), (30, "last 30 days")] {
                            ui.selectable_value(&mut self.lsearch.days, d, t);
                        }
                    });
                ui.checkbox(&mut self.lsearch.all_chars, "all characters").on_hover_text("Off: just the character you're playing");
                if crate::heraldry::button(ui, RichText::new("🔍 Search").strong()).clicked() {
                    go = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Show:").small().color(pal.weak));
                for (g, label) in GROUPS {
                    let mut on = self.lsearch.groups.contains(&g);
                    if ui.checkbox(&mut on, RichText::new(label).small()).changed() {
                        self.lsearch.groups.retain(|x| *x != g);
                        if on {
                            self.lsearch.groups.push(g);
                        }
                    }
                }
            });
            if self.lsearch.groups.contains(&Group::Chat) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Chat:").small().color(pal.weak));
                    let all = self.lsearch.chat.is_empty();
                    if ui.selectable_label(all, RichText::new("all").small()).clicked() {
                        self.lsearch.chat.clear();
                    }
                    for (k, label) in CHAT_KINDS {
                        let on = self.lsearch.chat.contains(&k);
                        let col = self.ls_color(k, pal);
                        if ui.selectable_label(on, RichText::new(label).small().color(col)).clicked() {
                            if on {
                                self.lsearch.chat.retain(|x| *x != k);
                            } else {
                                self.lsearch.chat.push(k);
                            }
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                let have = self.lsearch.colors.as_ref().map(|m| !m.is_empty()).unwrap_or(false);
                ui.checkbox(&mut self.lsearch.use_game_colors, RichText::new("Use my in-game chat colours").small()).on_hover_text(if have {
                    "From your /color settings (eqclient.ini, [TextColors])"
                } else {
                    "Couldn't read eqclient.ini from your game folder, so standard colours are used"
                });
                if !have {
                    ui.label(RichText::new("(eqclient.ini not found - standard colours)").small().color(pal.weak));
                }
            });
            // change any colour yourself (after the app has read your game's)
            egui::CollapsingHeader::new(RichText::new("🎨 Change the colours").small()).id_salt("ls_colours").show(ui, |ui| {
                ui.label(RichText::new("Starts from your game's colours. Click a swatch to change it; ↺ puts it back.").small().color(pal.weak));
                let mut changed = false;
                egui::Grid::new("ls_colour_grid").num_columns(6).spacing([10.0, 4.0]).show(ui, |ui| {
                    for (i, (k, name)) in ALL_KINDS.iter().enumerate() {
                        let cur = self.ls_color(*k, pal);
                        let mut rgb = [cur.r(), cur.g(), cur.b()];
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            self.settings.log_colors.insert(name.to_string(), rgb);
                            changed = true;
                        }
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(*name).small().color(cur));
                            if self.settings.log_colors.contains_key(*name) && ui.small_button("↺").on_hover_text("Back to the game's colour").clicked() {
                                self.settings.log_colors.remove(*name);
                                changed = true;
                            }
                        });
                        if i % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
                if !self.settings.log_colors.is_empty() && ui.small_button("↺ Reset all to the game's colours").clicked() {
                    self.settings.log_colors.clear();
                    changed = true;
                }
                if changed {
                    self.save_settings();
                }
            });
        });
        if go && (self.lsearch.query.trim().len() >= 2 || !self.lsearch.who.trim().is_empty()) {
            self.ls_start(ui.ctx());
        } else if go {
            self.status = "Type at least 2 letters to search for, or a name in \"said by\".".into();
        }

        // ---- the lines around a result
        if let Some((hit, lines)) = self.lsearch.open.clone() {
            ui.add_space(6.0);
            let mut close = false;
            let mut more: Option<(usize, usize)> = None;
            crate::group_box(ui, pal, &format!("📍 In {}'s log, {}", hit.character, hit.stamp), pal.amber, |ui| {
                ui.horizontal(|ui| {
                    if crate::heraldry::small_button(ui, "⬆ more before").clicked() {
                        more = Some((lines.len() + 40, 40));
                    }
                    if ui.small_button("⬇ more after").clicked() {
                        more = Some((40, lines.len() + 40));
                    }
                    if crate::heraldry::small_button(ui, "📋 Copy these lines").clicked() {
                        ui.ctx().copy_text(lines.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join("\n"));
                    }
                    if ui.small_button("✖ Back to results").clicked() {
                        close = true;
                    }
                    ui.label(RichText::new(hit.file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).small().color(pal.weak));
                });
                egui::ScrollArea::vertical().id_salt("ls_ctx").max_height(ui.available_height().max(300.0) - 20.0).auto_shrink([false, true]).show(ui, |ui| {
                    for (n, l) in &lines {
                        let (ts, body) = split(l).unwrap_or(("", l.as_str()));
                        let (k, _) = classify(body);
                        let here = *n == hit.line;
                        let r = ui.horizontal(|ui| {
                            ui.label(RichText::new(if here { "▶" } else { " " }).strong().color(pal.amber));
                            ui.label(RichText::new(ts).small().monospace().color(if here { pal.amber } else { pal.weak }));
                            let mut t = RichText::new(body).color(self.ls_color(k, pal));
                            if here {
                                t = t.strong().background_color(Color32::from_black_alpha(140));
                            }
                            ui.add(egui::Label::new(t).wrap());
                        });
                        if here && ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("ls_scrolled"))).is_none() {
                            r.response.scroll_to_me(Some(egui::Align::Center));
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("ls_scrolled"), true));
                        }
                    }
                });
            });
            if let Some((b, a)) = more {
                let ls = context(&hit.file, hit.line, b, a);
                self.lsearch.open = Some((hit.clone(), ls));
            }
            if close {
                self.lsearch.open = None;
            }
            return;
        }

        // ---- results
        let (hits, done, capped, fd, ft, lr) = {
            let o = self.lsearch.out.lock().unwrap_or_else(|e| e.into_inner());
            (o.hits.clone(), o.done, o.capped, o.files_done, o.files_total, o.lines_read)
        };
        if !self.lsearch.searched {
            ui.label(
                RichText::new("Search every line of your logs, including the archived ones: what someone said, a mob, an item, a zone. Click a result to read the lines around it.")
                    .small()
                    .color(pal.weak),
            );
            return;
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if !done {
                ui.spinner();
                ui.label(RichText::new(format!("searching... file {}/{} · {}k lines read", fd.min(ft), ft, lr / 1000)).small().color(pal.weak));
            }
            ui.label(RichText::new(format!("{} line{} found{}", hits.len(), if hits.len() == 1 { "" } else { "s" }, if capped { " (showing the newest 5000 - narrow the search to see older ones)" } else { "" })).strong());
        });
        let mut open: Option<Hit> = None;
        let row_h = ui.text_style_height(&egui::TextStyle::Body) + 6.0;
        egui::ScrollArea::vertical().id_salt("ls_hits").auto_shrink([false, false]).show_rows(ui, row_h, hits.len(), |ui, range| {
            for h in &hits[range] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&h.stamp).small().monospace().color(pal.weak));
                    if self.lsearch.all_chars {
                        ui.label(RichText::new(&h.character).small().color(pal.violet));
                    }
                    let r = ui.add(egui::Label::new(RichText::new(&h.body).color(self.ls_color(h.kind, pal))).truncate().sense(egui::Sense::click()));
                    let tip = match &h.who {
                        Some(w) => format!("Said by {w}. Click to see it in the log, with the lines around it."),
                        None => "Click to see it in the log, with the lines around it".to_string(),
                    };
                    if r.on_hover_text(tip).clicked() {
                        open = Some(h.clone());
                    }
                });
            }
        });
        if let Some(h) = open {
            let lines = context(&h.file, h.line, 40, 40);
            ui.ctx().data_mut(|d| d.remove::<bool>(egui::Id::new("ls_scrolled")));
            self.lsearch.open = Some((h, lines));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_chat() {
        assert_eq!(classify("Zurak tells General:2, 'and reincarnate level will be 55 after that?'"), (Kind::Channel(2), Some("Zurak".into())));
        assert_eq!(classify("You tell General:1, 'hi'"), (Kind::Channel(1), Some("You".into())));
        assert_eq!(classify("Bob tells you, 'inc'"), (Kind::Tell, Some("Bob".into())));
        assert_eq!(classify("You told Bob, 'ok'").0, Kind::Tell);
        assert_eq!(classify("Bob tells the group, 'pull'"), (Kind::Group, Some("Bob".into())));
        assert_eq!(classify("You tell your party, 'omw'"), (Kind::Group, Some("You".into())));
        assert_eq!(classify("Bob tells the guild, 'grats'"), (Kind::Guild, Some("Bob".into())));
        assert_eq!(classify("Bob says out of character, 'lfg'"), (Kind::Ooc, Some("Bob".into())));
        assert_eq!(classify("Bob auctions, 'WTS sword'"), (Kind::Auction, Some("Bob".into())));
        assert_eq!(classify("Bob shouts, 'train!'"), (Kind::Shout, Some("Bob".into())));
        assert_eq!(classify("Guard Bob says, 'Halt!'"), (Kind::Say, Some("Guard Bob".into())));
        assert_eq!(classify("You say, 'Hail, Guard Bob'"), (Kind::Say, Some("You".into())));
    }

    #[test]
    fn classifies_other() {
        assert_eq!(classify("You gain experience! (1.5%)").0, Kind::Xp);
        assert_eq!(classify("--You have looted a Bone Chip.--").0, Kind::Loot);
        assert_eq!(classify("You slash a goblin for 30 points of damage.").0, Kind::YouHit);
        assert_eq!(classify("A goblin hits YOU for 12 points of damage.").0, Kind::HitYou);
        assert_eq!(classify("a goblin has been slain by Aylia!").0, Kind::OtherDeath);
        assert_eq!(classify("Your Clarity spell has worn off.").0, Kind::WornOff);
        assert_eq!(classify("You begin casting Mesmerization.").0, Kind::Spells);
        assert_eq!(classify("Loading, please wait...").0, Kind::Other);
    }

    #[test]
    fn reads_game_colors() {
        let ini = "[Defaults]\nUser_1_Red=1\n[TextColors]\nUser_2_Red=190\nUser_2_Green=40\nUser_2_Blue=190\nUser_3_Red=0\n[Other]\nUser_4_Red=5\n";
        let m = read_colors(ini);
        assert_eq!(m.get(&2), Some(&Color32::from_rgb(190, 40, 190)));
        assert!(m.get(&3).is_none());
        assert!(m.get(&1).is_none());
    }

    #[test]
    fn search_terms() {
        assert_eq!(terms("bone  \"Lord Bob\" chips"), vec!["bone", "lord bob", "chips"]);
        let q = Query { terms: terms("reincarnate 55"), who: "zur".into(), groups: vec![Group::Chat], chat: vec![], since: 0, files: vec![], max: 10 };
        assert!(q.matches("Zurak tells General:2, 'and reincarnate level will be 55 after that?'", Kind::Channel(2), Some("Zurak")));
        assert!(!q.matches("Bob tells General:2, 'reincarnate at 55'", Kind::Channel(2), Some("Bob")));
        let q2 = Query { chat: vec![Kind::Tell], ..q };
        assert!(!q2.matches("Zurak tells General:2, 'reincarnate 55'", Kind::Channel(2), Some("Zurak")));
    }
}
