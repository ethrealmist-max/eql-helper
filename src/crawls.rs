//! Dungeon Crawls (personal farming instances): when each one started and finished, the experience
//! from its kills, and a guess at the reward experience - "You gained reward experience from the
//! Dungeon Crawl!" doesn't say how much.
//!
//! How the guess works: the reward can be measured afterwards. If you were at P% when it landed and
//! your next level-up came after K% more from kills, the reward was about (100 - P) - K + any levels it
//! gave. Each measured reward is kept as a share of the crawl's kill experience (in one player's logs
//! close to 20% - 25 rewards measured across Mines of Nurga, Sebilis, Droga and City of Mist), and the next crawl's
//! guess is that share - the median for the same zone and type, else for all your crawls.

use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Crawl {
    pub start: i64,
    pub end: i64,
    /// "The Mines of Nurga"
    pub zone: String,
    /// difficulty number ("4") and kind ("Refined", "Adaptive", "Awakened", "Fused")
    pub tier: String,
    pub kind: String,
    /// kills from zoning in until "You have completed the Dungeon Crawl" (each experience message is one kill)
    pub kills: u32,
    /// % gained from those kills
    pub kill_xp: f64,
    /// levels and AA points the reward gave on the spot
    pub levels: u32,
    pub aa: u32,
    /// where you were in your level when the reward landed (if known)
    pub pct_before: Option<f64>,
    /// the reward, worked out at your next level-up
    pub measured: Option<f64>,
    /// the guess made when it finished
    pub guess: Option<f64>,
    /// counting towards the measurement: % from kills since the reward, and the last gain
    pub after: f64,
    pub last_gain: f64,
    /// the loadout and level it landed on
    pub loadout: String,
    pub level: Option<u32>,
    /// motes and fragments looted inside (and from the Reward Chest), and other loot
    pub motes: u32,
    pub frags: u32,
    pub items: u32,
    /// the Dungeon Crawler's Reincarnation Token counted this crawl
    pub token: bool,
    /// when you zoned out before finishing (0 = didn't)
    pub left: i64,
    // ---- worked out for display from your joins and marks (not saved with the log's runs)
    /// the start time of each part, oldest first (one part unless you joined runs)
    #[serde(skip)]
    pub part_starts: Vec<i64>,
    /// seconds spent outside between joined parts
    #[serde(skip)]
    pub paused: i64,
    /// you marked it as not a full run: listed, but left out of the averages
    #[serde(skip)]
    pub partial: bool,
}

impl Crawl {
    /// The run's own id for your joins and marks: the start of its last part.
    pub fn id(&self) -> i64 {
        self.part_starts.last().copied().unwrap_or(self.start)
    }

    /// Seconds spent inside (joined parts don't count the time between them).
    pub fn secs(&self) -> i64 {
        (self.end - self.start - self.paused).max(0)
    }

    fn same_crawl(&self, o: &Crawl) -> bool {
        self.zone == o.zone && self.tier == o.tier && self.kind == o.kind
    }

    pub fn ratio(&self) -> Option<f64> {
        let m = self.measured?;
        // small crawls say little (a quarter-level of kills and a rounding error is a big share)
        (self.kill_xp > 60.0).then(|| m / self.kill_xp).filter(|r| (0.02..=0.8).contains(r))
    }
}

/// Your runs as you want them counted: an unfinished run you joined (its start is in `joins`) is
/// added to your next run of the same crawl - kills, experience and loot together, the time between
/// the parts left out - and runs whose id is in `partial` are marked as not full runs.
pub fn effective(list: &[Crawl], joins: &[i64], partial: &[i64]) -> Vec<Crawl> {
    let mut out: Vec<Crawl> = Vec::new();
    let mut waiting: Vec<Crawl> = Vec::new(); // joined, unfinished, looking for their next run
    for c in list {
        let mut c = c.clone();
        c.part_starts = vec![c.start];
        c.paused = 0;
        if let Some(i) = waiting.iter().position(|p| p.same_crawl(&c)) {
            let p = waiting.remove(i);
            let gap = (c.start - if p.left > 0 { p.left } else { p.start }).max(0);
            let own_kill_xp = c.kill_xp;
            c.paused += p.paused + gap;
            c.start = p.start;
            c.kills += p.kills;
            c.kill_xp += p.kill_xp;
            c.motes += p.motes;
            c.frags += p.frags;
            c.items += p.items;
            let mut parts = p.part_starts.clone();
            parts.extend(c.part_starts.drain(..));
            c.part_starts = parts;
            // the reward guess was made from the last part's kills only
            if c.measured.is_none() && own_kill_xp > 0.0 {
                c.guess = c.guess.map(|g| g / own_kill_xp * c.kill_xp);
            }
        }
        if c.end == 0 && joins.contains(&c.id()) {
            waiting.push(c);
            continue;
        }
        c.partial = partial.contains(&c.id());
        out.push(c);
    }
    // joined but nothing came after (yet): still listed on their own
    out.extend(waiting);
    out.sort_by_key(|c| c.start);
    out
}

/// "The Mines of Nurga 4 (Refined)" -> ("The Mines of Nurga", "4", "Refined")
pub fn crawl_zone(z: &str) -> Option<(String, String, String)> {
    let z = z.trim().trim_end_matches('.');
    let (rest, kind) = z.strip_suffix(')')?.rsplit_once(" (")?;
    let (zone, tier) = rest.rsplit_once(' ')?;
    (tier.len() == 1 && tier.chars().all(|c| c.is_ascii_digit()) && kind.chars().all(|c| c.is_alphabetic())).then(|| (zone.to_string(), tier.to_string(), kind.to_string()))
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    Some(v[v.len() / 2])
}

/// The share of kill experience a crawl's reward is likely to be, and what it's based on.
pub fn share(past: &[Crawl], zone: &str, kind: &str) -> (f64, String) {
    let same: Vec<f64> = past.iter().filter(|c| c.zone == zone && c.kind == kind).filter_map(|c| c.ratio()).collect();
    if same.len() >= 3 {
        return (median(same.clone()).unwrap(), format!("{} of your {zone} ({kind}) crawls", same.len()));
    }
    let all: Vec<f64> = past.iter().filter_map(|c| c.ratio()).collect();
    if all.len() >= 3 {
        return (median(all.clone()).unwrap(), format!("{} of your crawls", all.len()));
    }
    (0.20, "a starting estimate (about 20% of the crawl's kill experience) until one of yours can be measured".into())
}

use crate::*;

/// One row of the comparison: a zone + difficulty + kind.
struct Row {
    zone: String,
    tier: String,
    kind: String,
    runs: usize,
    mins: f64,
    xp: f64,
    /// kills to finish: total, fewest, most
    kills: u32,
    kills_range: (u32, u32),
    motes: f64,
    frags: f64,
    items: f64,
    levels: (u32, u32),
    last: i64,
    measured: usize,
}

impl App {
    /// Combat > 🏰 Dungeon Crawls: which crawls pay you best, from your own runs.
    pub(crate) fn ui_crawl_compare(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let lvl = self.xp_now().2.or(self.chr.level).unwrap_or(0);

        let runs = self.crawl_runs();
        // finished full runs with kills in them (very early crawls in old logs ended without the lines needed)
        let done: Vec<&Crawl> = runs.iter().filter(|c| c.end > 0 && c.end > c.start && c.kills > 0 && !c.partial).collect();
        ui.add_space(6.0);
        self.ui_token_progress(ui, &pal);
        ui.add_space(6.0);
        if done.is_empty() {
            ui.label(RichText::new("No finished Dungeon Crawls in your log yet.").color(pal.weak));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Compare runs").strong());
            let mut changed = false;
            changed |= ui.radio_value(&mut self.settings.crawl_near, true, format!("near your level ({} ±5)", lvl)).changed();
            changed |= ui.radio_value(&mut self.settings.crawl_near, false, "all levels").changed();
            if changed {
                self.save_settings();
            }
        });
        ui.label(RichText::new("Experience is % of a level per hour, from kills plus the reward (measured ✔ where it could be, else guessed). It only compares fairly between runs at similar levels - a level's worth grows as you go up.").small().color(pal.weak));
        let near = self.settings.crawl_near;
        let mut rows: Vec<Row> = Vec::new();
        for c in &done {
            if near && lvl > 0 && c.level.map(|l| (l as i64 - lvl as i64).abs() > 5).unwrap_or(true) {
                continue;
            }
            let i = match rows.iter().position(|r| r.zone == c.zone && r.tier == c.tier && r.kind == c.kind) {
                Some(i) => i,
                None => {
                    rows.push(Row { zone: c.zone.clone(), tier: c.tier.clone(), kind: c.kind.clone(), runs: 0, mins: 0.0, xp: 0.0, kills: 0, kills_range: (u32::MAX, 0), motes: 0.0, frags: 0.0, items: 0.0, levels: (u32::MAX, 0), last: 0, measured: 0 });
                    rows.len() - 1
                }
            };
            let r = &mut rows[i];
            r.runs += 1;
            r.mins += c.secs() as f64 / 60.0;
            r.kills += c.kills;
            r.kills_range = (r.kills_range.0.min(c.kills), r.kills_range.1.max(c.kills));
            r.xp += c.kill_xp + c.measured.or(c.guess).unwrap_or(0.0);
            r.motes += c.motes as f64;
            r.frags += c.frags as f64;
            r.items += c.items as f64;
            if let Some(l) = c.level {
                r.levels.0 = r.levels.0.min(l);
                r.levels.1 = r.levels.1.max(l);
            }
            r.last = r.last.max(c.end);
            if c.measured.is_some() {
                r.measured += 1;
            }
        }
        if rows.is_empty() {
            ui.label(RichText::new("No crawls near your level yet - pick \"all levels\".").color(pal.weak));
            return;
        }
        let per_hour = |r: &Row, v: f64| if r.mins > 0.0 { v / (r.mins / 60.0) } else { 0.0 };
        rows.sort_by(|a, b| per_hour(b, b.xp).total_cmp(&per_hour(a, a.xp)));
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            // narrow window: the per-run columns and levels go into the crawl name's hover
            let slim = ui.available_width() < 1150.0;
            egui::Grid::new("crawl_cmp").striped(true).num_columns(if slim { 6 } else { 10 }).spacing([14.0, 5.0]).show(ui, |ui| {
                let hdr: &[&str] = if slim { &["Crawl", "Runs", "Avg time", "Kills to finish", "Experience / hour", "Motes / hour"] } else { &["Crawl", "Runs", "Your levels", "Avg time", "Kills to finish", "Experience / hour", "Experience / run", "Motes / hour", "Fragments / run", "Items looted / run"] };
                for h in hdr {
                    ui.label(RichText::new(*h).small().strong());
                }
                ui.end_row();
                for r in &rows {
                    let n = r.runs as f64;
                    let lv = if r.levels.0 == u32::MAX { "?".into() } else if r.levels.0 == r.levels.1 { format!("{}", r.levels.0) } else { format!("{}-{}", r.levels.0, r.levels.1) };
                    let tip = if slim {
                        format!("Last run {}\nYour levels: {lv}\nExperience / run: {:.0}%\nFragments / run: {:.1}\nItems looted / run: {:.0}", ago(r.last), r.xp / n, r.frags / n, r.items / n)
                    } else {
                        format!("Last run {}", ago(r.last))
                    };
                    ui.label(RichText::new(format!("{} {} ({})", r.zone, r.tier, r.kind)).color(pal.item)).on_hover_text(tip);
                    ui.label(format!("{}", r.runs));
                    if !slim {
                        ui.label(RichText::new(lv).small());
                    }
                    ui.label(RichText::new(format!("{:.0} min", r.mins / n)).small());
                    let (lo, hi) = r.kills_range;
                    ui.label(RichText::new(format!("{:.0}", r.kills as f64 / n)).small().color(pal.warn)).on_hover_text(if r.runs > 1 && lo != hi {
                        format!("Average kills from zoning in to \"You have completed the Dungeon Crawl\". Fewest {lo}, most {hi}.")
                    } else {
                        "Kills from zoning in to \"You have completed the Dungeon Crawl\".".to_string()
                    });
                    ui.label(RichText::new(format!("{:.0}%", per_hour(r, r.xp))).strong().color(pal.good)).on_hover_text(format!("{} of {} rewards measured, the rest guessed", r.measured, r.runs));
                    if !slim {
                        ui.label(RichText::new(format!("{:.0}%", r.xp / n)).small());
                    }
                    ui.label(RichText::new(format!("{:.1}", per_hour(r, r.motes))).color(pal.reward));
                    if !slim {
                        ui.label(RichText::new(format!("{:.1}", r.frags / n)).small().color(pal.violet));
                        ui.label(RichText::new(format!("{:.0}", r.items / n)).small());
                    }
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
            let runs = self.crawl_runs();
            let unfinished = runs.iter().rev().take(40).filter(|c| c.end == 0 && c.left > 0).count();
            let head = if unfinished > 0 { format!("📜 Your runs (latest 40) · {unfinished} left unfinished") } else { "📜 Your runs (latest 40)".to_string() };
            egui::CollapsingHeader::new(RichText::new(head).strong()).id_salt("crawl_runs").default_open(unfinished > 0).show(ui, |ui| {
            ui.label(
                RichText::new("Had to leave a crawl and go back in to finish it? \"🔗 Join with next run\" adds the unfinished part to the run you finished, so it counts as one. \"Not a full run\" keeps a run out of the averages.")
                    .small()
                    .color(pal.weak),
            );
            let list: Vec<Crawl> = runs.iter().rev().take(40).cloned().collect();
            self.ui_crawl_table(ui, &pal, &list, "crawl_runs_grid");
        });
        });
    }

    /// The Dungeon Crawler's Reincarnation Token: crawls counted this round, from the game's own task lines.
    fn ui_token_progress(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let round = self.chr.token_round;
        let counted: Vec<&Crawl> = self.chr.crawls.iter().filter(|c| c.token && round > 0 && c.end >= round).collect();
        let ever: std::collections::BTreeSet<String> = self.chr.crawls.iter().filter(|c| c.token).map(|c| c.zone.clone()).collect();
        crate::group_box(ui, pal, "🎟 Dungeon Crawler's Reincarnation Token", pal.violet, |ui| {
            if round > 0 {
                ui.label(RichText::new(format!("This round: {} of 5 crawls counted", counted.len())).strong());
                for c in &counted {
                    crate::heraldry::label(ui, RichText::new(format!("✔ {} {} ({}) - {}", c.zone, c.tier, c.kind, ago(c.end))).small().color(pal.good));
                }
                ui.label(RichText::new("A zone already counted this round doesn't count again - finish crawls in other eligible zones.").small().color(pal.weak));
            } else if self.chr.tokens_earned > 0 {
                ui.label(RichText::new(format!("Token earned {} time(s). No new round started yet - finish a crawl in an eligible zone to start one.", self.chr.tokens_earned)).small());
            } else {
                ui.label(RichText::new("No token task in your log yet. Finishing a Dungeon Crawl in an eligible zone starts it (5 different eligible zones earn the token; use it before earning another).").small().color(pal.weak));
            }
            if !ever.is_empty() {
                ui.label(RichText::new(format!("Zones that have counted for you: {}", ever.into_iter().collect::<Vec<_>>().join(", "))).small().color(pal.weak));
            }
            ui.label(RichText::new("Which zones are eligible since Rulers of Kunark isn't published (only that they're Kunark dungeons); the app learns them from the game's task updates.").small().color(pal.weak));
        });
    }
}

impl App {
    /// Your crawl runs with your joins and "not a full run" marks applied (oldest first).
    pub(crate) fn crawl_runs(&self) -> Vec<Crawl> {
        effective(&self.chr.crawls, &self.settings.crawl_joins, &self.settings.crawl_partial)
    }

    /// A table of runs, newest first, with what you can do to each:
    /// join an unfinished run to your next one, split joined runs, mark a run as not full.
    pub(crate) fn ui_crawl_table(&mut self, ui: &mut egui::Ui, pal: &Palette, list: &[Crawl], grid: &str) {
        let all = self.crawl_runs();
        let in_now = self.chr.in_crawl;
        let newest = all.last().map(|c| c.id());
        // narrow window: "from kills" goes into the crawl name's hover
        let slim = ui.available_width() < 980.0;
        let mut join: Option<i64> = None;
        let mut split: Option<Vec<i64>> = None;
        let mut mark: Option<(i64, bool)> = None;
        egui::Grid::new(grid).num_columns(if slim { 8 } else { 9 }).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            let hdr: &[&str] = if slim {
                &["When", "Crawl", "Took", "Kills to finish", "Reward", "Motes", "Fragments", ""]
            } else {
                &["When", "Crawl", "Took", "Kills to finish", "From kills", "Reward", "Motes", "Fragments", ""]
            };
            for h in hdr {
                ui.label(RichText::new(*h).small().strong());
            }
            ui.end_row();
            for c in list {
                let running = c.end == 0 && c.left == 0 && in_now && Some(c.id()) == newest;
                let unfinished = c.end == 0 && !running;
                ui.label(RichText::new(ago(if c.end > 0 { c.end } else if c.left > 0 { c.left } else { c.start })).small().color(pal.weak));
                let name_col = if c.partial || unfinished { pal.weak } else { pal.item };
                let r = ui.label(RichText::new(format!("{} {} ({})", c.zone, c.tier, c.kind)).color(name_col));
                if slim {
                    r.on_hover_text(format!("Experience from kills: {:.1}%", c.kill_xp));
                }
                let took = if running {
                    "in progress".to_string()
                } else if unfinished {
                    if c.left > c.start { format!("left after {} min", (c.left - c.start) / 60) } else { "left unfinished".into() }
                } else {
                    format!("{} min", c.secs() / 60)
                };
                let tr = ui.label(RichText::new(took).small());
                if c.part_starts.len() > 1 {
                    tr.on_hover_text(format!("Time inside across {} parts - the time between them isn't counted", c.part_starts.len()));
                }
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
                    (Some(m), _) => crate::heraldry::label(ui, RichText::new(format!("✔ {m:.0}%{extra}")).color(pal.good)).on_hover_text(format!("Worked out at your next level-up{}", c.guess.map(|g| format!(" (the guess was {g:.0}%)")).unwrap_or_default())),
                    (None, Some(g)) => ui.label(RichText::new(format!("≈ {g:.0}%{extra}")).color(pal.reward)).on_hover_text("A guess - it's worked out properly at your next level-up on this loadout"),
                    _ => ui.label(RichText::new("-").small().color(pal.weak)),
                };
                let tip = "Looted inside the crawl, from the Reward Chest too";
                ui.label(RichText::new(c.motes.to_string()).color(if c.motes > 0 { pal.reward } else { pal.weak })).on_hover_text(tip);
                ui.label(RichText::new(c.frags.to_string()).color(if c.frags > 0 { pal.reward } else { pal.weak })).on_hover_text(tip);
                // what you can do with it
                ui.horizontal(|ui| {
                    if unfinished {
                        let next = all.iter().any(|o| o.start > c.start && o.same_crawl(c));
                        if next {
                            if ui
                                .small_button("🔗 Join with next run")
                                .on_hover_text("You left and went back in to finish it: add this part to your next run of the same crawl, so the kills, experience and loot count as one run (the time between isn't counted)")
                                .clicked()
                            {
                                join = Some(c.id());
                            }
                        } else {
                            ui.label(RichText::new("go back in and finish it, then join them here").small().color(pal.weak));
                        }
                    }
                    if c.part_starts.len() > 1 {
                        crate::heraldry::label(ui, RichText::new(format!("🔗 {} parts", c.part_starts.len())).small().color(pal.violet));
                        if ui.small_button("✖ Split").on_hover_text("Undo the join: show the parts as separate runs again").clicked() {
                            split = Some(c.part_starts.clone());
                        }
                    }
                    if c.end > 0 {
                        if c.partial {
                            ui.label(RichText::new("not a full run").small().color(pal.amber));
                            if ui.small_button("↩ Count it").on_hover_text("Count this run in the averages again").clicked() {
                                mark = Some((c.id(), false));
                            }
                        } else if ui
                            .small_button("Not a full run")
                            .on_hover_text("Keep it listed but leave it out of the averages (Kills to finish, time, experience per hour) - for a run you cut short or that went oddly")
                            .clicked()
                        {
                            mark = Some((c.id(), true));
                        }
                    }
                });
                ui.end_row();
            }
        });
        let mut changed = false;
        if let Some(id) = join {
            if !self.settings.crawl_joins.contains(&id) {
                self.settings.crawl_joins.push(id);
            }
            changed = true;
        }
        if let Some(parts) = split {
            self.settings.crawl_joins.retain(|j| !parts.contains(j));
            changed = true;
        }
        if let Some((id, on)) = mark {
            self.settings.crawl_partial.retain(|p| *p != id);
            if on {
                self.settings.crawl_partial.push(id);
            }
            changed = true;
        }
        if changed {
            self.save_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn joining_runs() {
        let mk = |start: i64, end: i64, left: i64, zone: &str, kills: u32, xp: f64| Crawl { start, end, left, zone: zone.into(), tier: "4".into(), kind: "Refined".into(), kills, kill_xp: xp, motes: 1, guess: (end > 0).then_some(xp * 0.2), ..Default::default() };
        // left Nurga after 10 min, did a Droga run, came back to Nurga and finished it
        let list = vec![mk(1000, 0, 1600, "Nurga", 30, 40.0), mk(2000, 2600, 0, "Droga", 50, 60.0), mk(3000, 3900, 0, "Nurga", 20, 30.0)];
        // nothing joined: three runs, the first unfinished
        let plain = effective(&list, &[], &[]);
        assert_eq!(plain.len(), 3);
        assert_eq!(plain[2].secs(), 900);
        let j = effective(&list, &[1000], &[]);
        assert_eq!(j.len(), 2);
        let n = j.iter().find(|c| c.zone == "Nurga").unwrap();
        assert_eq!(n.part_starts, vec![1000, 3000]);
        assert_eq!(n.kills, 50);
        assert_eq!(n.motes, 2);
        assert!((n.kill_xp - 70.0).abs() < 1e-9);
        // 10 min in the first part + 15 in the second; the 23 minutes outside don't count
        assert_eq!(n.secs(), 600 + 900);
        // the reward guess grows with the joined kills
        assert!((n.guess.unwrap() - 14.0).abs() < 1e-9);
        // its id is the finished part's start, so marking it works after joining
        let m = effective(&list, &[1000], &[3000]);
        assert!(m.iter().find(|c| c.zone == "Nurga").unwrap().partial);
        assert!(!m.iter().find(|c| c.zone == "Droga").unwrap().partial);
        // joined with nothing after it yet: still listed on its own
        let alone = effective(&list[..2], &[1000], &[]);
        assert_eq!(alone.len(), 2);
    }

    #[test]
    fn reads_crawl_zones() {
        assert_eq!(crawl_zone("The Mines of Nurga 4 (Refined)"), Some(("The Mines of Nurga".into(), "4".into(), "Refined".into())));
        assert_eq!(crawl_zone("The Ruins of Sebilis 1 (Awakened)."), Some(("The Ruins of Sebilis".into(), "1".into(), "Awakened".into())));
        assert_eq!(crawl_zone("Lake of Ill Omen"), None);
        assert_eq!(crawl_zone("Veeshan's Peak - Solo"), None);
    }
}

#[cfg(test)]
mod live {
    #[test]
    #[ignore]
    fn real_crawls() {
        let s = crate::character::from_log(&[std::path::PathBuf::from("/tmp/arch/old.txt"), std::path::PathBuf::from("/mnt/user-data/uploads/Everquest Legends/Logs/eqlog_Aylia_freeport.txt")], "Aylia");
        for c in &s.crawls {
            println!(
                "{:<22} {} {:<9} kills {:>3} killxp {:>7.1} lv+{} aa+{} before {:?} guess {:>6.1} measured {:?} ratio {:?} {} L{:?}",
                c.zone, c.tier, c.kind, c.kills, c.kill_xp, c.levels, c.aa, c.pct_before.map(|x| x.round()), c.guess.unwrap_or(0.0), c.measured.map(|x| x.round()), c.ratio().map(|r| (r * 100.0).round() / 100.0), c.loadout, c.level
            );
        }
    }
}
