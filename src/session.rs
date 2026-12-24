//! Play sessions: from when you log in ("Welcome to EverQuest Legends!") or come back after 30 minutes
//! with nothing in your log, until you stop. What each one earned - coin, Motes and Fragments of
//! Potential, experience, AA points, kills, deaths, loot - built from your log like everything else,
//! so past sessions are there too.

use super::*;
use character::{coin, mote_rank, CharStats};

/// A new session after this long with nothing in the log.
pub const GAP: i64 = 30 * 60;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub start: i64,
    pub end: i64,
    /// copper: from corpses and auto-sold loot
    pub coin: u64,
    pub motes: [u32; 10],
    pub frags: [u32; 10],
    pub xp: f64,
    pub levels: u32,
    pub aa: u32,
    pub kills: u32,
    pub deaths: u32,
    pub items: u32,
    /// the last few things looted
    pub loot: Vec<Loot>,
    pub zones: Vec<String>,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Loot {
    pub t: i64,
    pub item: String,
    pub from: String,
    /// what happened to it: "Bags", "Sold (7 gold 5 silver)", "Tradeskill Depot", "Dragon's Hoard",
    /// "Currency", "Collections", later "Sold to Merchant X", "Destroyed"...
    pub went: String,
}

/// "and stored it in your tradeskill depot" -> "Tradeskill Depot"
fn place_label(p: &str) -> String {
    let l = p.trim().trim_end_matches(['.', '-']).trim().to_lowercase();
    if l.contains("depot") {
        "Tradeskill Depot".into()
    } else if l.contains("hoard") {
        "Dragon's Hoard".into()
    } else if l.contains("currency") {
        "Currency".into()
    } else if l.contains("collection") {
        "Collections".into()
    } else if l.contains("bank") {
        "Bank".into()
    } else {
        let mut c = p.trim().chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }
}

/// What "you looted ... and <rest>" did with it.
fn went_from(rest: &str) -> String {
    let r = rest.trim().trim_end_matches(['.', '-']).trim();
    if let Some(c) = r.strip_prefix("sold it for ").or_else(|| r.strip_prefix("sold them for ")) {
        if c == "free" { "Sold (for nothing)".into() } else { format!("Sold ({c})") }
    } else if let Some(p) = r.strip_prefix("stored it in your ").or_else(|| r.strip_prefix("stored them in your ")) {
        place_label(p)
    } else if r.starts_with("merged it in your collection") {
        "Merged into your collection".into()
    } else {
        "Bags".into()
    }
}

impl Session {
    /// Something you looted earlier was sold, stored or destroyed: update the newest matching one.
    fn later(&mut self, item: &str, went: String) {
        let key = item.trim().to_lowercase();
        if let Some(l) = self.loot.iter_mut().rev().find(|l| l.went == "Bags" && {
            let b = l.item.to_lowercase();
            b == key || b.ends_with(&format!(" {key}"))
        }) {
            l.went = went;
        }
    }

    pub fn secs(&self) -> i64 {
        (self.end - self.start).max(0)
    }
    pub fn per_hour(&self, v: f64) -> Option<f64> {
        let h = self.secs() as f64 / 3600.0;
        (h >= 0.1).then(|| v / h)
    }
    pub fn pot(&self) -> u32 {
        self.motes.iter().sum::<u32>() + self.frags.iter().sum::<u32>()
    }
}

const KEEP_LOOT: usize = 25;
const KEEP_SESSIONS: usize = 300;

impl CharStats {
    /// Called with every line before anything else sees it.
    pub fn session_line(&mut self, t: i64, body: &str) {
        let new = body.starts_with("Welcome to EverQuest") || self.sessions.last().map(|s| t - s.end >= GAP).unwrap_or(true);
        if new {
            // a session with nothing in it (a quick log in and out) is dropped
            if self.sessions.last().map(|s| s.secs() < 60 && s.kills == 0 && s.items == 0 && s.coin == 0).unwrap_or(false) {
                self.sessions.pop();
            }
            self.sessions.push(Session { start: t, end: t, ..Default::default() });
            if self.sessions.len() > KEEP_SESSIONS {
                self.sessions.remove(0);
            }
        }
        let s = self.sessions.last_mut().unwrap();
        s.end = t;
        if let Some(p) = crate::character::xp_gain(body) {
            s.xp += p;
        } else if body.starts_with("You have gained a level! Welcome to level ") || body.starts_with("Welcome to level ") {
            s.levels += 1;
        } else if body.starts_with("You have gained an ability point!") {
            s.aa += 1;
        } else if body.starts_with("You have slain ") {
            s.kills += 1;
        } else if body.starts_with("You have been slain by ") || body == "You died." {
            s.deaths += 1;
        } else if let Some(r) = body.strip_prefix("You received ").and_then(|r| r.strip_suffix(" from that item.")) {
            // in EQL destroying an item sells it: "You received 20 platinum, 6 gold, 3 silver and 4 copper from that item."
            let cp = coin(r);
            s.coin += cp;
            if let Some(l) = s.loot.iter_mut().rev().find(|l| l.went == "Destroyed") {
                l.went = format!("Destroyed, sold for {}", crate::character::coin_txt(cp));
            }
        } else if let Some(r) = body.strip_prefix("You receive ") {
            if r.contains(" from ") {
                s.coin += coin(r.split(" from ").next().unwrap_or(""));
            }
            if let Some((item, _, who)) = game::extract_sold(body) {
                s.later(&item, format!("Sold to {who}"));
            }
        } else if let Some(r) = body.strip_prefix("You looted ") {
            // currency (motes, fragments) and loot sold on the spot
            if let Some(i) = r.find(" and sold it for ") {
                s.coin += coin(&r[i + 17..]);
            }
            let (what, from) = r.split_once(" from ").unwrap_or((r, ""));
            let what = what.trim();
            // "3 Fragment of ..." / "a Mote of ..."
            let (n, item) = match what.split_once(' ') {
                Some((n, rest)) if n.chars().all(|c| c.is_ascii_digit()) => (n.parse::<u32>().unwrap_or(1), rest),
                _ => (1, what.strip_prefix("a ").or_else(|| what.strip_prefix("an ")).unwrap_or(what)),
            };
            if let Some((frag, rank)) = mote_rank(item) {
                if frag {
                    s.frags[rank - 1] += n;
                } else {
                    s.motes[rank - 1] += n;
                }
            }
            // "... from X's corpse to create a Sword of Skyfire +4": show what it became
            let (from, made) = match from.split_once(" to create ") {
                Some((f, m)) => (f, Some(m.trim_end_matches('.').trim_start_matches("a ").trim_start_matches("an ").to_string())),
                None => (from, None),
            };
            let went = match from.split_once(" and ") {
                Some((_, rest)) => went_from(rest),
                None => "Bags".to_string(),
            };
            let from = from.split(" and ").next().unwrap_or("").replace("'s corpse", "");
            let label = match made {
                Some(m) => format!("{item} -> {m}"),
                None if n > 1 => format!("{n} {item}"),
                None => item.to_string(),
            };
            push_loot(s, t, label, from, went);
        } else if let Some(r) = body.strip_prefix("--You have looted ").or_else(|| body.strip_prefix("--You looted ")) {
            let r = r.trim_end_matches("--").trim_end_matches('.');
            let (what, from) = r.split_once(" from ").unwrap_or((r, ""));
            let what = what.strip_prefix("a ").or_else(|| what.strip_prefix("an ")).unwrap_or(what).trim();
            let (from, went) = match from.split_once(" and ") {
                Some((f, rest)) => (f.to_string(), went_from(rest)),
                None => (from.to_string(), "Bags".to_string()),
            };
            push_loot(s, t, what.to_string(), from.replace("'s corpse", ""), went);
        } else if let Some(r) = body.strip_prefix("You have deposited ") {
            // "You have deposited 4 Spider Venom Sac to your personal depot."
            if let Some((what, to)) = r.rsplit_once(" to your ") {
                let item = what.split_once(' ').filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit())).map(|x| x.1).unwrap_or(what);
                s.later(item, place_label(to));
            }
        } else if let Some(r) = body.strip_prefix("You successfully destroyed ") {
            let what = r.trim_end_matches('.');
            let item = what.split_once(' ').filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit())).map(|x| x.1).unwrap_or(what);
            s.later(item, "Destroyed".into());
        } else if let Some(z) = body.strip_prefix("You have entered ") {
            let (base, _) = game::split_zone(z.trim_end_matches('.'));
            if !s.zones.contains(&base) {
                s.zones.push(base);
            }
        }
    }
}

fn push_loot(s: &mut Session, t: i64, item: String, from: String, went: String) {
    s.items += 1;
    s.loot.push(Loot { t, item, from: from.trim().to_string(), went });
    if s.loot.len() > KEEP_LOOT {
        s.loot.remove(0);
    }
}

fn pot_text(s: &Session, frag: bool) -> String {
    let v = if frag { &s.frags } else { &s.motes };
    let parts: Vec<String> = (0..10).filter(|i| v[*i] > 0).map(|i| format!("{} {}", v[i], character::mote_label(frag, i + 1).replace(" of ", " of\u{a0}"))).collect();
    if parts.is_empty() {
        "none".into()
    } else {
        parts.join(", ")
    }
}

impl App {
    pub(crate) fn ui_session(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let now = history::now_secs();
        let Some(cur) = self.chr.sessions.last().cloned() else {
            ui.label(RichText::new("No sessions in your log yet.").color(pal.weak));
            return;
        };
        let live = now - cur.end < GAP;
        egui::ScrollArea::vertical().id_salt("session").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(if live { "⏱ This session" } else { "⏱ Last session" }).size(20.0).strong().color(pal.accent));
                ui.label(RichText::new(format!("{} · started {}{}", lockouts::dur(cur.secs()), ago(cur.start), if live { "" } else { " (you're not on now)" })).color(pal.weak));
            });
            if !cur.zones.is_empty() {
                ui.label(RichText::new(format!("Zones: {}", cur.zones.join(", "))).small().color(pal.weak));
            }
            ui.add_space(4.0);
            let rate = |v: f64, unit: &str| cur.per_hour(v).map(|h| format!("{h:.1}{unit}/h")).unwrap_or_default();
            let tile = |ui: &mut egui::Ui, title: &str, big: String, small: String, col: Color32| {
                egui::Frame::none().fill(pal.header_bg).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
                    ui.set_min_width(150.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(title).small().color(pal.weak));
                        ui.label(RichText::new(big).size(20.0).strong().color(col));
                        if !small.is_empty() {
                            ui.label(RichText::new(small).small().color(pal.weak));
                        }
                    });
                });
            };
            // five to a row, so they never run off the side
            let mut tiles: Vec<(&str, String, String, Color32)> = Vec::new();
            {
                let cph = cur.per_hour(cur.coin as f64).map(|h| format!("{}/h", character::coin_txt(h as u64))).unwrap_or_default();
                tiles.push(("💰 Coin", character::coin_txt(cur.coin), cph, pal.amber));
                tiles.push(("✨ Motes", format!("{}", cur.motes.iter().sum::<u32>()), rate(cur.motes.iter().sum::<u32>() as f64, ""), pal.reward));
                tiles.push(("💎 Fragments", format!("{}", cur.frags.iter().sum::<u32>()), rate(cur.frags.iter().sum::<u32>() as f64, ""), pal.violet));
                tiles.push(("⭐ Experience from kills", format!("{:.1}%", cur.xp), format!("{}{}", rate(cur.xp, "%"), if cur.levels > 0 { format!(" · {} level{}", cur.levels, if cur.levels == 1 { "" } else { "s" }) } else { String::new() }), pal.good));
                // Dungeon Crawl rewards don't say how much: the guess (or the measured amount)
                let done: Vec<&crate::crawls::Crawl> = self.chr.crawls.iter().filter(|c| c.end >= cur.start && c.end <= cur.end.max(cur.start) + 60).collect();
                if !done.is_empty() {
                    let sum: f64 = done.iter().map(|c| c.measured.or(c.guess).unwrap_or(0.0)).sum();
                    let all_measured = done.iter().all(|c| c.measured.is_some());
                    tiles.push(("🏰 Crawl rewards", format!("{}{:.0}%", if all_measured { "" } else { "≈" }, sum), format!("{} crawl{} done", done.len(), if done.len() == 1 { "" } else { "s" }), pal.reward));
                }
                tiles.push(("🌀 AA points", format!("{}", cur.aa), String::new(), pal.teal));
                tiles.push(("💀 Kills", format!("{}", cur.kills), rate(cur.kills as f64, ""), pal.warn));
                tiles.push(("☠ Deaths", format!("{}", cur.deaths), String::new(), if cur.deaths > 0 { pal.warn } else { pal.weak }));
                tiles.push(("🎒 Items looted", format!("{}", cur.items), String::new(), pal.item));
            }
            let per_row = ((ui.available_width() / 170.0).floor() as usize).clamp(2, 9);
            for row in tiles.chunks(per_row) {
                ui.horizontal(|ui| {
                    for (a, b, c, d) in row {
                        tile(ui, a, b.clone(), c.clone(), *d);
                    }
                });
            }
            if cur.pot() > 0 {
                ui.add_space(4.0);
                ui.label(RichText::new(format!("Motes: {}", pot_text(&cur, false))).small());
                ui.label(RichText::new(format!("Fragments: {}", pot_text(&cur, true))).small());
            }
            self.ui_crawls(ui, &pal, cur.start);
            ui.add_space(8.0);
            ui.label(RichText::new("Last 10 things looted").strong()).on_hover_text("What happened to each: kept in your bags, sold, or stored in your Tradeskill Depot, Dragon's Hoard, currency or collection");
            if cur.loot.is_empty() {
                ui.label(RichText::new("Nothing yet.").color(pal.weak));
            }
            egui::Grid::new("sess_loot").num_columns(4).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                for Loot { t, item, from, went } in cur.loot.iter().rev().take(10) {
                    ui.label(RichText::new(ago(*t)).small().color(pal.weak));
                    let base = item.split(" -> ").next().unwrap_or(item);
                    let base = base.split_once(' ').filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit())).map(|x| x.1).unwrap_or(base);
                    let col = if mote_rank(base).is_some() { pal.reward } else { pal.item };
                    self.ent(ui, base, sources::Ent::Item, RichText::new(item).color(col));
                    ui.label(RichText::new(from).small().color(pal.weak));
                    let (icon, col) = if went.starts_with("Sold") {
                        ("💰", pal.amber)
                    } else if went.contains("Depot") {
                        ("⚒", pal.teal)
                    } else if went.contains("Hoard") {
                        ("🐉", pal.violet)
                    } else if went == "Currency" {
                        ("💰", pal.reward)
                    } else if went.contains("ollection") {
                        ("💎", pal.accent)
                    } else if went.starts_with("Destroyed, sold") {
                        ("💰", pal.amber)
                    } else if went == "Destroyed" {
                        ("✖", pal.warn)
                    } else {
                        ("🎒", pal.good)
                    };
                    let shown = if went.is_empty() { "Bags".to_string() } else { went.clone() };
                    ui.label(RichText::new(format!("{icon} {}", if shown == "Bags" { "Kept in your bags" } else { &shown })).small().color(col));
                    ui.end_row();
                }
            });
            // past sessions
            let past: Vec<Session> = self.chr.sessions.iter().rev().skip(if live { 1 } else { 0 }).take(30).cloned().collect();
            if !past.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new("Earlier sessions").strong());
                egui::Grid::new("sess_past").num_columns(9).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["When", "Length", "Coin", "Motes", "Fragments", "XP", "AA", "Kills", "Deaths"] {
                        ui.label(RichText::new(h).small().strong());
                    }
                    ui.end_row();
                    for s in past {
                        ui.label(RichText::new(ago(s.start)).small());
                        ui.label(RichText::new(lockouts::dur(s.secs())).small());
                        ui.label(RichText::new(character::coin_txt(s.coin)).small().color(pal.amber));
                        ui.label(RichText::new(format!("{}", s.motes.iter().sum::<u32>())).small()).on_hover_text(pot_text(&s, false));
                        ui.label(RichText::new(format!("{}", s.frags.iter().sum::<u32>())).small()).on_hover_text(pot_text(&s, true));
                        ui.label(RichText::new(format!("{:.1}%{}", s.xp, if s.levels > 0 { format!(" (+{})", s.levels) } else { String::new() })).small());
                        ui.label(RichText::new(format!("{}", s.aa)).small());
                        ui.label(RichText::new(format!("{}", s.kills)).small());
                        ui.label(RichText::new(format!("{}", s.deaths)).small());
                        ui.end_row();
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
    fn destroying_sells_it() {
        let mut c = CharStats::default();
        c.feed(1000, "Welcome to EverQuest Legends!");
        c.feed(1020, "You looted a Rusty Dagger from a goblin's corpse.");
        c.feed(1030, "You successfully destroyed 1 Rusty Dagger.");
        c.feed(1030, "You received 2 gold and 4 copper from that item.");
        let s = c.sessions.last().unwrap();
        assert_eq!(s.coin, 204);
        assert!(s.loot.last().unwrap().went.starts_with("Destroyed, sold for"), "{}", s.loot.last().unwrap().went);
    }

    #[test]
    fn counts_a_session() {
        let mut c = CharStats::default();
        c.feed(1000, "Welcome to EverQuest Legends!");
        c.feed(1010, "You receive 4 platinum, 7 gold, 6 silver and 9 copper from the corpse.");
        c.feed(1020, "You looted 3 Fragment of Minor Potential from Reward Chest and stored it in your currency");
        c.feed(1030, "You looted a Mote of Lesser Potential from myconid reaver's corpse and stored it in your currency");
        c.feed(1040, "--You have looted a Bone Chips from skeletal harbinger's corpse.--");
        c.feed(1050, "You have slain skeletal harbinger!");
        c.feed(1060, "You gain experience! (0.750%)");
        let s = c.sessions.last().unwrap();
        assert_eq!(s.coin, 4769);
        assert_eq!(s.frags.iter().sum::<u32>(), 3);
        assert_eq!(s.motes.iter().sum::<u32>(), 1);
        assert_eq!(s.items, 3);
        assert_eq!(s.loot.last().unwrap().item, "Bone Chips");
        assert_eq!(s.loot.last().unwrap().from, "skeletal harbinger");
        assert_eq!(s.loot.last().unwrap().went, "Bags");
        assert_eq!(s.kills, 1);
        // where things went (wording from a real EQL log)
        c.feed(1061, "You looted a Finely Crafted Targ Shield +4 from Iksar pariah's corpse and sold it for 7 gold and 5 silver.");
        c.feed(1062, "You looted a Forsaken Pariah Mask +4 from Iksar pariah's corpse and sold it for free.");
        c.feed(1063, "You looted 3 Bone Chips from a decaying skeleton and stored it in your tradeskill depot");
        c.feed(1064, "You looted a Gnoll Fang from a gnoll's corpse and stored it in your Dragon Hoard.");
        c.feed(1065, "You looted a Deepwater Helm +2 from crypt caretaker's corpse and merged it in your collections to create a Deepwater Helm +4");
        c.feed(1066, "--You have looted 2 Spider Venom Sac from a spider's corpse.--");
        c.feed(1067, "You have deposited 2 Spider Venom Sac to your personal depot.");
        let w: Vec<String> = c.sessions.last().unwrap().loot.iter().rev().take(6).map(|l| l.went.clone()).collect();
        assert_eq!(w, ["Tradeskill Depot", "Merged into your collection", "Dragon's Hoard", "Tradeskill Depot", "Sold (for nothing)", "Sold (7 gold and 5 silver)"]);
        // back after an hour: a new one
        c.feed(1060 + 3600, "You have slain a rat!");
        assert_eq!(c.sessions.len(), 2);
    }
}

#[cfg(test)]
mod live {
    #[test]
    #[ignore]
    fn real_sessions() {
        let dir = std::path::PathBuf::from("/mnt/user-data/uploads/Everquest Legends/Logs");
        let s = crate::character::from_log(&[dir.join("eqlog_Aylia_freeport.txt")], "Aylia");
        for x in s.sessions.iter().rev().take(6) {
            println!("{} .. {} ({} min) kills {} items {}", x.start, x.end, (x.end - x.start) / 60, x.kills, x.items);
        }
    }
}

impl App {
    /// Dungeon Crawls: this session's (or the last few), with the reward guessed or measured.
    fn ui_crawls(&mut self, ui: &mut egui::Ui, pal: &Palette, since: i64) {
        let list: Vec<crate::crawls::Crawl> = self.chr.crawls.iter().filter(|c| c.end > 0 || c.start >= since).rev().take(8).cloned().collect();
        if list.is_empty() {
            return;
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("🏰 Recent Dungeon Crawls").strong());
            let (share, from) = crate::crawls::share(&self.chr.crawls, "", "");
            ui.label(RichText::new("(how is the reward worked out?)").small().color(pal.accent)).on_hover_text(format!(
                "The game says \"You gained reward experience\" but not how much. The guess is a share of the experience from the crawl's kills ({:.0}%, from {from}).\n\nOnce you level up afterwards the app works out what the reward really was: you were at P% when it landed, your next level came after K% more from kills, so it was about (100 - P) - K. Those measured ones are marked ✔ and make the next guesses better.",
                share * 100.0
            ));
        });
        // narrow window: "from kills" goes into the crawl name's hover
        let slim = ui.available_width() < 900.0;
        egui::Grid::new("sess_crawls").num_columns(if slim { 7 } else { 8 }).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            let hdr: &[&str] = if slim { &["When", "Crawl", "Took", "Kills to finish", "Reward", "Motes", "Fragments"] } else { &["When", "Crawl", "Took", "Kills to finish", "From kills", "Reward", "Motes", "Fragments"] };
            for h in hdr {
                ui.label(RichText::new(*h).small().strong());
            }
            ui.end_row();
            for c in &list {
                ui.label(RichText::new(ago(if c.end > 0 { c.end } else { c.start })).small().color(pal.weak));
                let r = ui.label(RichText::new(format!("{} {} ({})", c.zone, c.tier, c.kind)).color(pal.item));
                if slim {
                    r.on_hover_text(format!("Experience from kills: {:.1}%", c.kill_xp));
                }
                let took = if c.end > 0 { c.end - c.start } else { history::now_secs() - c.start };
                ui.label(RichText::new(if c.end > 0 { format!("{} min", took / 60) } else { "in progress".into() }).small());
                ui.label(RichText::new(if c.end > 0 { c.kills.to_string() } else { format!("{} so far", c.kills) }).small()).on_hover_text("Kills from zoning in until \"You have completed the Dungeon Crawl\"");
                if !slim {
                    ui.label(RichText::new(format!("{:.1}%", c.kill_xp)).small());
                }
                let extra = match (c.levels, c.aa) {
                    (0, 0) => String::new(),
                    (l, 0) => format!(" (+{l} level{})", if l == 1 { "" } else { "s" }),
                    (0, a) => format!(" (+{a} AA)"),
                    (l, a) => format!(" (+{l} level{}, +{a} AA)", if l == 1 { "" } else { "s" }),
                };
                match (c.measured, c.guess) {
                    (Some(m), _) => ui.label(RichText::new(format!("✔ {m:.0}%{extra}")).color(pal.good)).on_hover_text(format!("Worked out at your next level-up{}", c.guess.map(|g| format!(" (the guess was {g:.0}%)")).unwrap_or_default())),
                    (None, Some(g)) => ui.label(RichText::new(format!("≈ {g:.0}%{extra}")).color(pal.reward)).on_hover_text("A guess - it's worked out properly at your next level-up on this loadout"),
                    _ => ui.label(RichText::new("-").small().color(pal.weak)),
                };
                let tip = "Looted inside the crawl, from the Reward Chest too";
                ui.label(RichText::new(c.motes.to_string()).color(if c.motes > 0 { pal.reward } else { pal.weak })).on_hover_text(tip);
                ui.label(RichText::new(c.frags.to_string()).color(if c.frags > 0 { pal.reward } else { pal.weak })).on_hover_text(tip);
                ui.end_row();
            }
        });
    }
}
