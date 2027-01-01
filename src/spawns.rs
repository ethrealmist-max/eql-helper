//! Named spawn timers: every named mob you kill starts a timer for when it can be back.
//! How long: what you typed for it, else the EQL wiki's respawn time ("3 Days +/- 12 Hours"),
//! else the shortest gap you've seen between two kills of it in the same zone (a "no sooner than").
//! Respawns differ by zone, by mob and between EQL's instances, so each timer says where its number
//! came from, and timers are per zone.

use super::*;

/// "Lord Bob" yes; "a rat", "an orc pawn", someone's pet, no.
pub fn is_named(n: &str) -> bool {
    let n = n.trim();
    let first = n.chars().next().unwrap_or(' ');
    // every word capitalised except small joining words: "Grachnist the Destroyer" yes, "Di`Zok royal guard" no
    let small = ["the", "of", "de", "von", "van", "and", "in", "on"];
    let words_ok = n.split_whitespace().all(|w| small.contains(&w) || !w.chars().next().map(|c| c.is_lowercase()).unwrap_or(false));
    words_ok && !n.is_empty() && first.is_uppercase() && !n.starts_with("A ") && !n.starts_with("An ") && !n.contains("'s ") && !n.contains("`s ") && !n.to_lowercase().ends_with(" pet") && !n.contains("corpse")
}

/// "3 Days +/- 12 Hours" -> (3 days, 12 hours); "22 minutes" -> (22 min, 0); "6 min 40 sec"; N/A -> None.
pub fn parse_respawn(s: &str) -> Option<(i64, i64)> {
    let l = s.to_lowercase();
    if l.trim().is_empty() || l.contains("n/a") || l.contains("unknown") || l.starts_with('?') {
        return None;
    }
    let (base, var) = match l.split_once("+/-").or_else(|| l.split_once("±")) {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (l.clone(), String::new()),
    };
    let secs = |t: &str| -> i64 {
        let mut total = 0f64;
        let mut num: Option<f64> = None;
        // "1h30m" -> "1 h 30 m"
        let mut spaced = String::new();
        let mut prev_digit = None;
        for c in t.replace(['(', ')', ','], " ").chars() {
            let d = c.is_ascii_digit() || c == '.';
            if c.is_alphanumeric() && prev_digit.is_some_and(|p| p != d) {
                spaced.push(' ');
            }
            prev_digit = if c.is_alphanumeric() { Some(d) } else { None };
            spaced.push(c);
        }
        for w in spaced.split_whitespace() {
            if let Ok(n) = w.parse::<f64>() {
                num = Some(n);
                continue;
            }
            // "12h", "30m"
            let (digits, unit): (String, String) = (w.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect(), w.chars().skip_while(|c| c.is_ascii_digit() || *c == '.').collect());
            let (n, unit) = if !digits.is_empty() { (digits.parse::<f64>().ok(), unit) } else { (num, w.to_string()) };
            let Some(n) = n else { continue };
            let mult = if unit.starts_with("day") || unit == "d" {
                86400.0
            } else if unit.starts_with("hour") || unit.starts_with("hr") || unit == "h" {
                3600.0
            } else if unit.starts_with("min") || unit == "m" {
                60.0
            } else if unit.starts_with("sec") || unit == "s" {
                1.0
            } else {
                continue;
            };
            total += n * mult;
            num = None;
        }
        total as i64
    };
    let b = secs(&base);
    (b > 0).then(|| (b, secs(&var)))
}

/// One named mob in one zone.
#[derive(Clone)]
pub struct SpawnRow {
    pub mob: String,
    pub zone: String,
    pub last: i64,
    pub kills: usize,
    /// (respawn, +/- variance, where the number is from)
    pub timer: Option<(i64, i64, &'static str)>,
}

impl SpawnRow {
    /// (earliest, latest) it can be back
    pub fn window(&self) -> Option<(i64, i64)> {
        self.timer.map(|(r, v, _)| (self.last + r - v, self.last + r + v))
    }
}

fn key(mob: &str, zone: &str) -> String {
    format!("{}|{}", mob.to_lowercase(), zone.to_lowercase())
}

impl App {
    /// Your named kills, latest per mob and zone, with their timers.
    pub(crate) fn spawn_rows(&self) -> Vec<SpawnRow> {
        let mut kills: BTreeMap<String, (String, String, Vec<i64>)> = BTreeMap::new();
        let mut last_zone = String::new();
        for f in &self.combat.history {
            if !f.zone.is_empty() {
                last_zone = f.zone.clone();
            }
            if !f.killed || !is_named(&f.enemy) {
                continue;
            }
            let zone = if f.zone.is_empty() { last_zone.clone() } else { f.zone.clone() };
            let e = kills.entry(key(&f.enemy, &zone)).or_insert_with(|| (f.enemy.clone(), zone.clone(), vec![]));
            e.2.push(f.end);
        }
        // kills from before the log said which zone: fold them into the mob's one known zone
        let blanks: Vec<String> = kills.iter().filter(|(_, v)| v.1.is_empty()).map(|(k, _)| k.clone()).collect();
        for b in blanks {
            let mob = kills[&b].0.to_lowercase();
            let homes: Vec<String> = kills.iter().filter(|(k, v)| **k != b && v.0.to_lowercase() == mob).map(|(k, _)| k.clone()).collect();
            if homes.len() == 1 {
                let ts = kills.remove(&b).map(|v| v.2).unwrap_or_default();
                if let Some(h) = kills.get_mut(&homes[0]) {
                    h.2.extend(ts);
                }
            }
        }
        let mut out = Vec::new();
        for (k, (mob, zone, mut ts)) in kills {
            ts.sort();
            ts.dedup_by(|a, b| (*a - *b).abs() < 30);
            let last = *ts.last().unwrap_or(&0);
            let custom = self.settings.spawn_custom.get(&k).map(|s| (*s, 0, "you"));
            let wiki = self.lookups.hints.get(&hints::named_key(&mob)).and_then(|h| parse_respawn(&h.respawn)).map(|(r, v)| (r, v, "wiki"));
            // shortest gap between two of your kills (ignoring very long ones: you weren't camping)
            // (under 10 minutes it's more likely two of them up at once than a respawn)
            let seen = ts.windows(2).map(|w| w[1] - w[0]).filter(|g| *g >= 600 && *g <= 3 * 86400).min().map(|g| (g, 0, "your kills"));
            out.push(SpawnRow { mob, zone, last, kills: ts.len(), timer: custom.or(wiki).or(seen) });
        }
        out
    }

    /// Lines for the overlay: named mobs in this zone that are up or due within 15 minutes.
    pub(crate) fn spawn_hud_lines(&self) -> Vec<(String, egui::Color32)> {
        let now = history::now_secs();
        let zone = self.current_zone.clone().unwrap_or_default().to_lowercase();
        let mut v: Vec<(i64, String, egui::Color32)> = Vec::new();
        for r in self.memo("spawn_rows", 5000, |a| a.spawn_rows()) {
            let z = r.zone.to_lowercase();
            if zone.is_empty() || !(z.contains(&zone) || zone.contains(z.trim_start_matches("the "))) {
                continue;
            }
            let Some((a, b)) = r.window() else { continue };
            if now > b + 3600 || a - now > 900 {
                continue;
            }
            let (txt, col) = if now >= a {
                (format!("{} could be up ({} since kill)", r.mob, lockouts::dur(now - r.last)), self.pal.good)
            } else {
                (format!("{} in {}", r.mob, lockouts::dur(a - now)), self.pal.amber)
            };
            v.push((a, txt, col));
        }
        v.sort_by_key(|x| x.0);
        v.into_iter().take(4).map(|x| (x.1, x.2)).collect()
    }

    pub(crate) fn ui_spawns(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let now = history::now_secs();
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new("⏱ Named spawn timers").size(20.0).strong().color(pal.amber));
            ui.label(RichText::new("from the named mobs you've killed").small().color(pal.weak));
        });
        ui.label(
            RichText::new("Respawn times differ by mob, zone and instance (a new instance starts fresh), so each timer shows where its number comes from: \"wiki\" = the EQL wiki's respawn time, \"your kills\" = the shortest gap you've seen between two kills (it can't be faster than that), \"you\" = what you typed. Click a time to set your own.")
                .small()
                .color(pal.weak),
        );
        ui.horizontal(|ui| {
            ui.label("Find:");
            ui.add(egui::TextEdit::singleline(&mut self.spawn_q).desired_width(200.0).hint_text("mob or zone"));
        });
        ui.separator();
        let q = self.spawn_q.to_lowercase();
        let mut rows: Vec<SpawnRow> = self.memo("spawn_rows", 2000, |a| a.spawn_rows()).into_iter().filter(|r| q.is_empty() || r.mob.to_lowercase().contains(&q) || r.zone.to_lowercase().contains(&q)).collect();
        // soonest first; no timer last
        rows.sort_by_key(|r| match r.window() {
            Some((a, b)) if now <= b => (0, a),
            Some((a, _)) => (1, -a),
            None => (2, -r.last),
        });
        if rows.is_empty() {
            ui.label(RichText::new("No named kills yet. Kill something with a name and it shows up here (Fight history fills from your logs too).").color(pal.weak));
            return;
        }
        egui::ScrollArea::vertical().id_salt("spawns").auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("spawn_grid").num_columns(5).striped(true).spacing([16.0, 6.0]).show(ui, |ui| {
                for h in ["Named", "Zone", "Last killed", "Respawn", "Back"] {
                    ui.label(RichText::new(h).small().strong());
                }
                ui.end_row();
                for r in rows {
                    let k = key(&r.mob, &r.zone);
                    self.ent(ui, &r.mob, sources::Ent::Npc, RichText::new(&r.mob).strong());
                    ui.label(RichText::new(if r.zone.is_empty() { "?" } else { &r.zone }).small());
                    ui.label(RichText::new(format!("{}{}", ago(r.last), if r.kills > 1 { format!(" · {} kills", r.kills) } else { String::new() })).small());
                    // the respawn time, editable
                    let editing = self.spawn_edit.as_ref().map(|e| e.0 == k).unwrap_or(false);
                    if editing {
                        let (_, mut mins) = self.spawn_edit.clone().unwrap();
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut mins).range(1.0..=20160.0).speed(1.0).suffix(" min"));
                            if ui.small_button("Save").clicked() {
                                self.settings.spawn_custom.insert(k.clone(), (mins * 60.0) as i64);
                                self.save_settings();
                                self.spawn_edit = None;
                            } else if ui.small_button("✖ Clear").on_hover_text("Go back to the wiki / your kills").clicked() {
                                self.settings.spawn_custom.remove(&k);
                                self.save_settings();
                                self.spawn_edit = None;
                            } else if let Some(e) = self.spawn_edit.as_mut() {
                                e.1 = mins;
                            }
                        });
                    } else {
                        let txt = match r.timer {
                            Some((s, v, from)) => format!("{}{} ({from})", lockouts::dur(s), if v > 0 { format!(" ± {}", lockouts::dur(v)) } else { String::new() }),
                            None => "unknown - click to set".to_string(),
                        };
                        if ui.add(egui::Label::new(RichText::new(txt).small().color(pal.teal)).sense(egui::Sense::click())).on_hover_text("Click to type your own respawn time").clicked() {
                            self.spawn_edit = Some((k.clone(), r.timer.map(|t| t.0 as f64 / 60.0).unwrap_or(30.0)));
                        }
                    }
                    match r.window() {
                        Some((a, b)) if now < a => {
                            ui.label(RichText::new(format!("in {}{}", lockouts::dur(a - now), if b > a { format!(" - {}", lockouts::dur(b - now)) } else { String::new() })).color(pal.amber));
                        }
                        Some((_, b)) if now <= b => {
                            ui.label(RichText::new(format!("in its window now (until {})", lockouts::dur(b - now))).strong().color(pal.good));
                        }
                        Some(_) => {
                            ui.label(RichText::new("could be up").color(pal.good));
                        }
                        None => {
                            ui.label(RichText::new("-").color(pal.weak));
                        }
                    }
                    ui.end_row();
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_respawn_times() {
        assert_eq!(parse_respawn("3 Days +/- 12 Hours"), Some((3 * 86400, 12 * 3600)));
        assert_eq!(parse_respawn("7 Days (+/- 8 Hours Variance)"), Some((7 * 86400, 8 * 3600)));
        assert_eq!(parse_respawn("22 minutes"), Some((22 * 60, 0)));
        assert_eq!(parse_respawn("6 min 40 sec"), Some((400, 0)));
        assert_eq!(parse_respawn("N/A"), None);
        assert_eq!(parse_respawn("1h30m"), Some((5400, 0)));
        assert!(is_named("Lord Bob"));
        assert!(is_named("Weaponsmith Ko`zirr"));
        assert!(!is_named("a rat"));
        assert!(!is_named("Aylia`s pet"));
        assert!(is_named("Grachnist the Destroyer"));
        assert!(!is_named("Di`Zok royal guard"));
    }
}

impl App {
    /// What the mob you're fighting is good for: quest items it has dropped for you that you still
    /// need, quest steps that want it, and its respawn if it's a named. Worked out once per mob.
    pub(crate) fn mob_info(&mut self, mob: &str) -> Vec<(String, egui::Color32)> {
        if let Some((m, t, v)) = &self.mobinfo_cache {
            if m == mob && t.elapsed() < Duration::from_secs(10) {
                return v.clone();
            }
        }
        let pal = self.pal;
        let mut out: Vec<(String, egui::Color32)> = Vec::new();
        let norm = |s: &str| s.trim().trim_start_matches("a ").trim_start_matches("an ").to_lowercase();
        let me = norm(mob);
        // quest items it has dropped for you, still needed
        if let Some(ms) = self.drops.mobs.get(&dropstats::mob_key(mob)) {
            let mut need: Vec<(String, u32)> = ms.drops.iter().filter(|(i, _)| self.need_open(i) > 0).map(|(i, n)| (i.clone(), *n)).collect();
            need.sort_by(|a, b| b.1.cmp(&a.1));
            for (i, n) in need.into_iter().take(3) {
                out.push((format!("🎯 drops {i} you need ({})", dropstats::rate_short(n, ms.kills)), pal.good));
            }
        }
        // quest steps that want it killed / looted
        let mut steps = 0;
        for q in &self.qdata.quests {
            for (si, s) in q.stages.iter().enumerate() {
                for (ti, st) in s.steps.iter().enumerate() {
                    if steps >= 3 || self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) {
                        continue;
                    }
                    if st.kill_list().iter().any(|(m, _)| norm(m) == me) {
                        let what = st.item.clone().map(|i| format!("loot {i}")).unwrap_or_else(|| "kill it".into());
                        out.push((format!("📜 {}: {what}", q.name), pal.pink));
                        steps += 1;
                    }
                }
            }
        }
        if out.is_empty() {
            out.push(("not needed for any quest you have open".into(), pal.weak));
        }
        // what it has dropped for you, needed or not
        if let Some(ms) = self.drops.mobs.get(&dropstats::mob_key(mob)) {
            let mut top: Vec<(&String, &u32)> = ms.drops.iter().filter(|(i, _)| !dropstats::is_currency(i)).collect();
            top.sort_by(|a, b| b.1.cmp(a.1));
            let list: Vec<String> = top.iter().take(3).map(|(i, n)| format!("{i} ({})", dropstats::rate_short(**n, ms.kills))).collect();
            out.push((
                if list.is_empty() { format!("killed {} time{} · no drops seen", ms.kills, if ms.kills == 1 { "" } else { "s" }) } else { format!("killed {} · drops {}", ms.kills, list.join(", ")) },
                pal.weak,
            ));
        } else {
            out.push(("first time you've fought one".into(), pal.weak));
        }
        if is_named(mob) {
            let r = self.lookups.hints.get(&hints::named_key(mob)).and_then(|h| parse_respawn(&h.respawn));
            out.push((
                match r {
                    Some((s, v)) => format!("⏱ named - respawn {}{}", lockouts::dur(s), if v > 0 { format!(" ± {}", lockouts::dur(v)) } else { String::new() }),
                    None => "⏱ named - its timer starts when it dies".into(),
                },
                pal.amber,
            ));
        }
        self.mobinfo_cache = Some((mob.to_string(), Instant::now(), out.clone()));
        out
    }
}
