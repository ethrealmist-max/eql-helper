//! Motes & Fragments of Potential: EQL's upgrade currency for gear and spells.
//! Everything here comes from your own log ("You looted a Mote of ... and stored it in your currency",
//! "You have successfully merged two items together ...") and your inventory export (Void-Touched Potential).
//! Motes go straight to the currency tab and spending them isn't logged, so the app doesn't try to
//! track how many you hold - only what you've earned, and how fast.

use super::*;
use character::{mote_label, FRAGMENTS, MOTES};

impl App {
    pub(crate) fn ui_potential(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let now = history::now_secs();
        let c = Arc::clone(&self.chr);
        let day = |t: i64| (t + lockouts::pacific_offset(t)).div_euclid(86400);
        let today = day(now);
        let week: ([u32; 10], [u32; 10]) = {
            let (mut m, mut f) = ([0u32; 10], [0u32; 10]);
            for (d, v) in c.days.range(today - 6..=today) {
                let _ = d;
                for i in 0..10 {
                    m[i] += v.motes[i];
                    f[i] += v.frags[i];
                }
            }
            (m, f)
        };
        let td = c.days.get(&today).cloned().unwrap_or_default();
        egui::ScrollArea::vertical().id_salt("potential").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                crate::heraldry::label(ui, RichText::new("✨ Motes & Fragments of Potential").size(20.0).strong().color(pal.violet));
                if self.char_loading {
                    ui.spinner();
                }
                if ui.small_button("⟳ re-read log").clicked() {
                    let ctx = ui.ctx().clone();
                    self.char_refresh(&ctx);
                }
            });
            ui.label(
                RichText::new("Counted from your loot lines. Spending them isn't in the log, so this is what you've earned - check your currency tab for what you hold.")
                    .small()
                    .color(pal.weak),
            );
            ui.add_space(6.0);

            // ---------------- per rank
            Self::card(ui, &pal, "💎 By rank", pal.violet, |ui| {
                egui::Grid::new("pot_ranks").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["", "Use on gear up to", "Today", "Last 7 days", "In this log", "Item pts each", "Spell pts each"] {
                        ui.label(RichText::new(h).small().strong().color(pal.weak));
                    }
                    ui.end_row();
                    for frag in [false, true] {
                        for r in 1..=10 {
                            let all = if frag { c.frags[r - 1] } else { c.motes[r - 1] };
                            // hide ranks you've never seen (but always show the first four motes)
                            if all == 0 && (frag || r > 4) {
                                continue;
                            }
                            let name = mote_label(frag, r);
                            ui.horizontal(|ui| {
                                self.ent(ui, &name, sources::Ent::Item, RichText::new(&name).color(if frag { pal.reward } else { pal.item }));
                            });
                            ui.label(RichText::new(format!("+{} to +{}", r - 1, r)).small().color(pal.weak))
                                .on_hover_text(format!("Adds points to gear at +{} or lower. Spells have no limit.", r - 1));
                            let t = if frag { td.frags[r - 1] } else { td.motes[r - 1] };
                            let w = if frag { week.1[r - 1] } else { week.0[r - 1] };
                            ui.label(if t > 0 { RichText::new(format!("+{t}")).color(pal.good).strong() } else { RichText::new("-").color(pal.weak) });
                            ui.label(if w > 0 { RichText::new(w.to_string()) } else { RichText::new("-").color(pal.weak) });
                            ui.label(all.to_string());
                            let (ip, sp) = if frag { FRAGMENTS[r - 1] } else { (MOTES[r - 1].1, MOTES[r - 1].2) };
                            ui.label(RichText::new(ip.to_string()).small());
                            ui.label(RichText::new(sp.to_string()).small());
                            ui.end_row();
                        }
                    }
                });
                let pts = |m: &[u32; 10], f: &[u32; 10]| -> (u32, u32) {
                    ((0..10).map(|i| m[i] * MOTES[i].1 + f[i] * FRAGMENTS[i].0).sum(), (0..10).map(|i| m[i] * MOTES[i].2 + f[i] * FRAGMENTS[i].1).sum())
                };
                let (ti, ts) = pts(&td.motes, &td.frags);
                let (wi, ws) = pts(&week.0, &week.1);
                let (ai, as_) = pts(&c.motes, &c.frags);
                ui.label(format!("Worth: today {ti} item / {ts} spell points · last 7 days {wi} / {ws} · this log {ai} / {as_}"));
                let vt = self.inv_raw.iter().filter(|r| r.0 == "Void-Touched Potential").map(|r| r.1).sum::<u32>();
                ui.horizontal_wrapped(|ui| {
                    self.ent(ui, "Void-Touched Potential", sources::Ent::Item, RichText::new("Void-Touched Potential").color(pal.reward));
                    ui.label(RichText::new(format!("{vt} of 3 held (last inventory export)")).color(if vt >= 3 { pal.amber } else { pal.good }));
                    ui.label(
                        RichText::new(format!("· raises one item or spell a full tier · up to 3 a week from raids · resets in {}", lockouts::dur(lockouts::weekly_reset_after(now) - now)))
                            .small()
                            .color(pal.weak),
                    );
                });
                if vt >= 3 {
                    crate::heraldry::label(ui, RichText::new("⚠ You're at the cap of 3 - use one before your next raid or the next one is wasted.").small().color(pal.amber));
                }
            });
            ui.add_space(6.0);

            // ---------------- how fast
            Self::card(ui, &pal, "⏱ How fast you're getting them", pal.teal, |ui| {
                self.ui_pot_rates(ui, &pal, &c, today);
                ui.label(
                    RichText::new("Yellow/red mobs and harder zones drop them more often, rares double the chance and raid targets triple it; mobs over level 35 can drop Fragments instead (EQL wiki).")
                        .small()
                        .color(pal.weak),
                );
            });
            ui.add_space(6.0);

            // ---------------- where
            Self::card(ui, &pal, "🗺 Where you get the most", pal.orange, |ui| {
                let mut z: Vec<(&String, &character::ZonePot)> = c.pot_zones.iter().filter(|(z, p)| !z.is_empty() && (p.count() > 0 || p.kills >= 20)).collect();
                if z.is_empty() {
                    ui.label(RichText::new("No zones yet - zones come from \"You have entered\" lines in your log.").small().color(pal.weak));
                    return;
                }
                // item points per hour played there (zones with under 10 min sort by points per kill)
                let score = |p: &character::ZonePot| if p.played >= 600 { p.item_pts() as f64 * 3600.0 / p.played as f64 } else { p.item_pts() as f64 / p.kills.max(1) as f64 };
                z.sort_by(|a, b| score(b.1).total_cmp(&score(a.1)));
                egui::Grid::new("pot_zones").striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                    for h in ["Zone", "Played", "Kills", "Motes + frags", "Per 100 kills", "Item pts / hour", "Best rank seen"] {
                        ui.label(RichText::new(h).small().strong().color(pal.weak));
                    }
                    ui.end_row();
                    for (zn, p) in z.iter().take(15) {
                        self.ent(ui, zn, sources::Ent::Zone, RichText::new(zn.as_str()).strong().color(pal.teal));
                        ui.label(lockouts::dur(p.played));
                        ui.label(p.kills.to_string());
                        ui.label(p.count().to_string());
                        ui.label(if p.kills > 0 { format!("{:.1}", p.count() as f64 * 100.0 / p.kills as f64) } else { "-".into() });
                        ui.label(if p.played >= 600 { format!("{:.0}", p.item_pts() as f64 * 3600.0 / p.played as f64) } else { "< 10 min".to_string() });
                        let tr = p.top_rank();
                        ui.label(RichText::new(if tr > 0 { mote_label(p.frags[tr - 1] > 0 && p.motes[tr - 1] == 0, tr) } else { "-".into() }).small().color(pal.item));
                        ui.end_row();
                    }
                });
                ui.label(RichText::new("Sorted by item points per hour you spent there. A zone needs a good few kills before its numbers mean much.").small().color(pal.weak));
            });
            ui.add_space(6.0);

            // ---------------- recent
            Self::card(ui, &pal, "🕘 Latest motes & fragments", pal.item, |ui| {
                if c.pot_recent.is_empty() {
                    ui.label(RichText::new("None in this log yet.").small().color(pal.weak));
                    return;
                }
                egui::Grid::new("pot_recent").striped(true).spacing([14.0, 3.0]).show(ui, |ui| {
                    for l in c.pot_recent.iter().rev().take(20) {
                        ui.label(RichText::new(ago(l.t)).small().color(pal.weak));
                        let n = mote_label(l.frag, l.rank);
                        ui.horizontal(|ui| {
                            self.ent(ui, &n, sources::Ent::Item, RichText::new(&n).color(if l.frag { pal.reward } else { pal.item }));
                        });
                        if l.mob.is_empty() {
                            ui.label("");
                        } else {
                            self.ent(ui, &l.mob, sources::Ent::Npc, RichText::new(&l.mob).small().color(pal.orange));
                        }
                        if l.zone.is_empty() {
                            ui.label("");
                        } else {
                            self.ent(ui, &l.zone, sources::Ent::Zone, RichText::new(&l.zone).small().color(pal.weak));
                        }
                        ui.end_row();
                    }
                });
            });
            ui.add_space(6.0);

            // ---------------- merges
            Self::card(ui, &pal, "⬆ Upgrades you've made", pal.good, |ui| {
                if c.merges.is_empty() {
                    ui.label(RichText::new("No merges in this log yet.").small().color(pal.weak));
                    return;
                }
                ui.label(RichText::new("From \"You have successfully merged...\" and collection merges. The log doesn't say whether a mote or a duplicate went in.").small().color(pal.weak));
                // newest per item first
                let mut seen = HashSet::new();
                let mut rows: Vec<(i64, String, u32)> = Vec::new();
                for (t, made) in c.merges.iter().rev() {
                    let base = merge_base(made);
                    if seen.insert(base.to_lowercase()) {
                        let n = c.merges.iter().filter(|(_, m)| merge_base(m).eq_ignore_ascii_case(&base)).count() as u32;
                        rows.push((*t, made.clone(), n));
                    }
                }
                egui::Grid::new("pot_merges").striped(true).spacing([14.0, 3.0]).show(ui, |ui| {
                    for (t, made, n) in rows.iter().take(25) {
                        ui.label(RichText::new(ago(*t)).small().color(pal.weak));
                        let base = merge_base(made);
                        ui.horizontal(|ui| {
                            self.ent(ui, &base, sources::Ent::Item, RichText::new(made).color(pal.item));
                        });
                        ui.label(RichText::new(if *n > 1 { format!("{n} merges") } else { String::new() }).small().color(pal.weak));
                        ui.end_row();
                    }
                });
            });
            ui.add_space(6.0);

            // ---------------- how it works
            Self::card(ui, &pal, "💡 Getting the most out of them (EQL wiki, Mote Guide)", pal.amber, |ui| {
                for t in [
                    "Gear at +N needs 2^N points for the next tier (+0 needs 1, +4 needs 16, +9 needs 512). A mote only works on gear up to its own limit; spells take any mote.",
                    "Fragments are the stronger version of each rank (more points, same gear limit). Mobs over level 35 can drop them instead of motes, raid bosses always do, and Dungeon Crawls are a good source.",
                    "Constructed Potential (in the cities) turns 2 of a rank into 1 of the next. Only worth it for Minor and Lesser motes - those double in value. Higher ranks lose value, so spend them on spells or merge duplicate gear instead.",
                    "Merging a duplicate of the same item is often better than motes at high tiers: a +N copy is worth 2^N points.",
                    "Void-Touched Potential jumps one item or spell a whole tier no matter how many points it needs - save it for your highest tiers.",
                ] {
                    ui.label(RichText::new(format!("• {t}")).small());
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Your worn gear and what each piece needs next is on").small().color(pal.weak));
                    if ui.link(RichText::new("👤 Character").small()).clicked() {
                        self.set_tab(Tab::Character);
                    }
                });
            });
        });
    }
}

/// "Shard of Night +3" -> "Shard of Night", "Dementia IV" -> "Dementia", "Yaulp III II" -> "Yaulp III"
/// One row of the rates table: a day or a play session.
struct RateRow {
    label: String,
    when: i64,
    played: i64,
    kills: u32,
    motes: u32,
    frags: u32,
    item_pts: u32,
    spell_pts: u32,
    best: usize,
    best_frag: bool,
}

impl RateRow {
    fn total(&self) -> u32 {
        self.motes + self.frags
    }
    fn per_hour(&self, n: f64) -> f64 {
        if self.played > 60 {
            n * 3600.0 / self.played as f64
        } else {
            0.0
        }
    }
    fn per_100(&self) -> f64 {
        if self.kills > 0 {
            self.total() as f64 * 100.0 / self.kills as f64
        } else {
            0.0
        }
    }
    fn from(label: String, when: i64, played: i64, kills: u32, m: &[u32; 10], f: &[u32; 10]) -> Self {
        let item_pts = (0..10).map(|i| m[i] * MOTES[i].1 + f[i] * FRAGMENTS[i].0).sum();
        let spell_pts = (0..10).map(|i| m[i] * MOTES[i].2 + f[i] * FRAGMENTS[i].1).sum();
        let best = (0..10).rev().find(|i| m[*i] + f[*i] > 0);
        RateRow {
            label,
            when,
            played,
            kills,
            motes: m.iter().sum(),
            frags: f.iter().sum(),
            item_pts,
            spell_pts,
            best: best.map(|i| i + 1).unwrap_or(0),
            best_frag: best.map(|i| f[i] > 0 && m[i] == 0).unwrap_or(false),
        }
    }
}

/// Columns: (heading, hover text)
const RATE_COLS: &[(&str, &str)] = &[
    ("When", "Newest first by default"),
    ("Played", "Time in game"),
    ("Kills", ""),
    ("Motes", ""),
    ("Fragments", ""),
    ("Total", "Motes + fragments"),
    ("Per hour", "Motes + fragments per hour played"),
    ("Per 100 kills", "Motes + fragments per 100 kills"),
    ("Item pts", "Upgrade points for gear"),
    ("Item pts / h", "Gear upgrade points per hour played - the fairest way to compare"),
    ("Spell pts", "Upgrade points for spells"),
    ("Best rank", "Highest rank looted"),
];

impl App {
    /// The rates table: by day or by play session, any time range, sorted by any column.
    fn ui_pot_rates(&mut self, ui: &mut egui::Ui, pal: &Palette, c: &character::CharStats, today: i64) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Rows:");
            for (i, n) in ["Days", "Play sessions"].iter().enumerate() {
                if ui.selectable_label(self.pot_rates.0 == i as u8, *n).clicked() {
                    self.pot_rates.0 = i as u8;
                }
            }
            ui.separator();
            ui.label("Show:");
            for (i, n) in ["Last 7 days", "Last 30 days", "Everything"].iter().enumerate() {
                if ui.selectable_label(self.pot_rates.1 == i as u8, *n).clicked() {
                    self.pot_rates.1 = i as u8;
                }
            }
            ui.label(RichText::new("· click a column to sort by it").small().color(pal.weak));
        });
        let span = match self.pot_rates.1 {
            0 => 7,
            1 => 30,
            _ => 100_000,
        };
        let now = history::now_secs();
        let mut rows: Vec<RateRow> = Vec::new();
        if self.pot_rates.0 == 0 {
            for (d, v) in c.days.range(today - (span - 1)..=today).rev() {
                if v.played == 0 && v.motes.iter().sum::<u32>() + v.frags.iter().sum::<u32>() == 0 {
                    continue;
                }
                let label = if *d == today {
                    "Today".to_string()
                } else if *d == today - 1 {
                    "Yesterday".to_string()
                } else if today - d < 7 {
                    gameclock::WEEKDAYS[((d + 4).rem_euclid(7)) as usize].to_string()
                } else {
                    format!("{} days ago", today - d)
                };
                rows.push(RateRow::from(label, *d * 86400, v.played, v.kills, &v.motes, &v.frags));
            }
        } else {
            for s in c.sessions.iter().rev().filter(|s| now - s.start <= span * 86400) {
                if s.secs() < 120 && s.pot() == 0 {
                    continue;
                }
                rows.push(RateRow::from(format!("{} ({})", ago(s.start), lockouts::dur(s.secs())), s.start, s.secs(), s.kills, &s.motes, &s.frags));
            }
        }
        let (col, desc) = self.pot_sort;
        let key = |r: &RateRow| -> f64 {
            match col {
                0 => r.when as f64,
                1 => r.played as f64,
                2 => r.kills as f64,
                3 => r.motes as f64,
                4 => r.frags as f64,
                5 => r.total() as f64,
                6 => r.per_hour(r.total() as f64),
                7 => r.per_100(),
                8 => r.item_pts as f64,
                9 => r.per_hour(r.item_pts as f64),
                10 => r.spell_pts as f64,
                _ => r.best as f64,
            }
        };
        rows.sort_by(|a, b| {
            let o = key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal);
            if desc {
                o.reverse()
            } else {
                o
            }
        });
        if rows.is_empty() {
            ui.label(RichText::new("Nothing in this range yet.").color(pal.weak));
            return;
        }
        // the best value in each rate column, to highlight it
        let best_of = |f: &dyn Fn(&RateRow) -> f64| rows.iter().map(|r| f(r)).fold(0.0f64, f64::max);
        let (b_ph, b_pk, b_iph) = (best_of(&|r| r.per_hour(r.total() as f64)), best_of(&|r| r.per_100()), best_of(&|r| r.per_hour(r.item_pts as f64)));
        let mut new_sort = None;
        egui::ScrollArea::vertical().id_salt("pot_rates").max_height(420.0).show(ui, |ui| {
            egui::Grid::new("pot_rates_grid").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for (i, (h, tip)) in RATE_COLS.iter().enumerate() {
                    let pad = if col == i { "    " } else { "" };
                    let mut r = ui.add(egui::Label::new(RichText::new(format!("{h}{pad}")).small().strong().color(if col == i { pal.accent } else { pal.weak })).sense(egui::Sense::click()));
                    if col == i {
                        // a little triangle: down = biggest first
                        let c = egui::pos2(r.rect.right() - 5.0, r.rect.center().y);
                        let pts = if desc { vec![c + egui::vec2(-4.0, -2.5), c + egui::vec2(4.0, -2.5), c + egui::vec2(0.0, 3.0)] } else { vec![c + egui::vec2(-4.0, 2.5), c + egui::vec2(4.0, 2.5), c + egui::vec2(0.0, -3.0)] };
                        ui.painter().add(egui::Shape::convex_polygon(pts, pal.accent, egui::Stroke::NONE));
                    }
                    if !tip.is_empty() {
                        r = r.on_hover_text(*tip);
                    }
                    if r.clicked() {
                        // first click: biggest first (oldest first for When is rarely wanted, so newest first)
                        new_sort = Some(if col == i { (i, !desc) } else { (i, true) });
                    }
                }
                ui.end_row();
                let hi = |v: f64, best: f64, txt: String| if v > 0.0 && (v - best).abs() < 1e-9 && rows.len() > 1 { RichText::new(txt).strong().color(pal.good) } else { RichText::new(txt) };
                for r in &rows {
                    ui.label(RichText::new(&r.label).strong());
                    ui.label(lockouts::dur(r.played));
                    ui.label(r.kills.to_string());
                    ui.label(r.motes.to_string());
                    ui.label(r.frags.to_string());
                    ui.label(RichText::new(r.total().to_string()).strong());
                    let ph = r.per_hour(r.total() as f64);
                    ui.label(hi(ph, b_ph, if r.played > 60 { format!("{ph:.1}") } else { "-".into() }));
                    let pk = r.per_100();
                    ui.label(hi(pk, b_pk, if r.kills > 0 { format!("{pk:.1}") } else { "-".into() }));
                    ui.label(r.item_pts.to_string());
                    let iph = r.per_hour(r.item_pts as f64);
                    ui.label(hi(iph, b_iph, if r.played > 60 { format!("{iph:.0}") } else { "-".into() }));
                    ui.label(r.spell_pts.to_string());
                    ui.label(RichText::new(if r.best > 0 { mote_label(r.best_frag, r.best) } else { String::new() }).small().color(pal.item));
                    ui.end_row();
                }
            });
        });
        if let Some(s) = new_sort {
            self.pot_sort = s;
        }
        // totals for what's shown
        let played: i64 = rows.iter().map(|r| r.played).sum();
        let kills: u32 = rows.iter().map(|r| r.kills).sum();
        let total: u32 = rows.iter().map(|r| r.total()).sum();
        let ip: u32 = rows.iter().map(|r| r.item_pts).sum();
        let per = |n: f64| if played > 60 { format!("{:.1}", n * 3600.0 / played as f64) } else { "-".into() };
        ui.label(
            RichText::new(format!(
                "All shown: {total} from {kills} kills in {} - {} per hour, {} per 100 kills, {} item points per hour.",
                lockouts::dur(played),
                per(total as f64),
                if kills > 0 { format!("{:.1}", total as f64 * 100.0 / kills as f64) } else { "-".into() },
                per(ip as f64)
            ))
            .small()
            .color(pal.weak),
        );
    }
}

pub fn merge_base(made: &str) -> String {
    let (b, _) = character::tier_of(made);
    let romans = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    match b.rsplit_once(' ') {
        Some((head, last)) if romans.contains(&last) && b == made => head.to_string(),
        _ => b,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn merge_names() {
        assert_eq!(super::merge_base("Shard of Night +3"), "Shard of Night");
        assert_eq!(super::merge_base("Dementia IV"), "Dementia");
        assert_eq!(super::merge_base("Yaulp III II"), "Yaulp III");
        assert_eq!(super::merge_base("Greenmist +4"), "Greenmist");
    }
}
