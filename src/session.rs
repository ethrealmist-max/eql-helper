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
    /// the last few things looted: (time, item, from)
    pub loot: Vec<(i64, String, String)>,
    pub zones: Vec<String>,
}

impl Session {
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
        if let Some(r) = body.strip_prefix("You gain experience! (") {
            if let Some(p) = r.split('%').next().and_then(|x| x.trim().parse::<f64>().ok()) {
                s.xp += p;
            }
        } else if body.starts_with("Welcome to level ") {
            s.levels += 1;
        } else if body.starts_with("You have gained an ability point!") {
            s.aa += 1;
        } else if body.starts_with("You have slain ") {
            s.kills += 1;
        } else if body.starts_with("You have been slain by ") || body == "You died." {
            s.deaths += 1;
        } else if let Some(r) = body.strip_prefix("You receive ") {
            if r.contains(" from ") {
                s.coin += coin(r.split(" from ").next().unwrap_or(""));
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
            let from = from.split(" and ").next().unwrap_or("").replace("'s corpse", "");
            let label = match made {
                Some(m) => format!("{item} -> {m}"),
                None if n > 1 => format!("{n} {item}"),
                None => item.to_string(),
            };
            push_loot(s, t, label, from);
        } else if let Some(r) = body.strip_prefix("--You have looted ").or_else(|| body.strip_prefix("--You looted ")) {
            let r = r.trim_end_matches("--").trim_end_matches('.');
            let (what, from) = r.split_once(" from ").unwrap_or((r, ""));
            let what = what.strip_prefix("a ").or_else(|| what.strip_prefix("an ")).unwrap_or(what).trim();
            push_loot(s, t, what.to_string(), from.replace("'s corpse", ""));
        } else if let Some(z) = body.strip_prefix("You have entered ") {
            let (base, _) = game::split_zone(z.trim_end_matches('.'));
            if !s.zones.contains(&base) {
                s.zones.push(base);
            }
        }
    }
}

fn push_loot(s: &mut Session, t: i64, item: String, from: String) {
    s.items += 1;
    s.loot.push((t, item, from.trim().to_string()));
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
        // damage you did this session, from the fight tracker
        let dmg: u64 = self.combat.history.iter().filter(|f| f.start >= cur.start && f.start <= cur.end + 60).map(|f| f.dealt.get(combat::ME).map(|w| w.dmg).unwrap_or(0)).sum();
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
                tiles.push(("⭐ Experience", format!("{:.1}%", cur.xp), format!("{}{}", rate(cur.xp, "%"), if cur.levels > 0 { format!(" · {} level{}", cur.levels, if cur.levels == 1 { "" } else { "s" }) } else { String::new() }), pal.good));
                tiles.push(("🌀 AA points", format!("{}", cur.aa), String::new(), pal.teal));
                tiles.push(("💀 Kills", format!("{}", cur.kills), rate(cur.kills as f64, ""), pal.warn));
                tiles.push(("☠ Deaths", format!("{}", cur.deaths), String::new(), if cur.deaths > 0 { pal.warn } else { pal.weak }));
                tiles.push(("⚔ Damage", combat::num(dmg), cur.per_hour(dmg as f64).map(|h| format!("{}/h", combat::num(h as u64))).unwrap_or_default(), pal.orange));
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
            ui.add_space(8.0);
            ui.label(RichText::new("Last 10 things looted").strong());
            if cur.loot.is_empty() {
                ui.label(RichText::new("Nothing yet.").color(pal.weak));
            }
            egui::Grid::new("sess_loot").num_columns(3).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                for (t, item, from) in cur.loot.iter().rev().take(10) {
                    ui.label(RichText::new(ago(*t)).small().color(pal.weak));
                    let base = item.split(" -> ").next().unwrap_or(item);
                    let base = base.split_once(' ').filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit())).map(|x| x.1).unwrap_or(base);
                    let col = if mote_rank(base).is_some() { pal.reward } else { pal.item };
                    self.ent(ui, base, sources::Ent::Item, RichText::new(item).color(col));
                    ui.label(RichText::new(from).small().color(pal.weak));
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
        assert_eq!(s.loot.last().unwrap().1, "Bone Chips");
        assert_eq!(s.loot.last().unwrap().2, "skeletal harbinger");
        assert_eq!(s.kills, 1);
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
