//! "Where should I go next?" - every zone scored by what your quests need there right now,
//! whether it suits your level, and how far it is from where you stand.

use super::*;

pub struct Suggest {
    pub zone: String,
    pub score: f32,
    /// "Get Dusty Tome (Shadow Knight Epic 1.0)"
    /// (line, quest index, item to get)
    pub jobs: Vec<(String, usize, Option<String>)>,
    pub hops: Option<usize>,
    pub level_note: Option<(String, bool)>,
}

impl App {
    /// The open step(s) of each quest you're on: the first unfinished stage only.
    pub(crate) fn where_next(&self) -> Vec<Suggest> {
        let tracked: HashSet<&String> = self.settings.tracked.iter().collect();
        let mut by_zone: BTreeMap<String, Suggest> = BTreeMap::new();
        for (qi, q) in self.qdata.quests.iter().enumerate() {
            let started = q.stages.iter().enumerate().any(|(si, s)| (0..s.steps.len()).any(|ti| self.cl_progress.is_done(&quests::step_id(&q.id, si, ti))));
            let is_tr = tracked.contains(&q.id);
            let for_me = self.quest_for_me(q) == Some(true) && q.kind != "ring";
            let level_ok = self.chr.level.zip(q.min_level).map(|(l, m)| l + 2 >= m).unwrap_or(true);
            // tracked quests lead; then your own classes' quests; other half-done quests only if you track nothing
            let w = if is_tr {
                3.0
            } else if for_me && level_ok && (started || self.chr.level.is_some()) {
                1.5
            } else if started && tracked.is_empty() {
                0.5
            } else {
                continue;
            };
            let Some(si) = q.stages.iter().enumerate().position(|(si, s)| (0..s.steps.len()).any(|ti| !self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)))) else { continue };
            let s = &q.stages[si];
            for (ti, st) in s.steps.iter().enumerate() {
                if self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) {
                    continue;
                }
                // a hand-in only counts once its items are in
                if st.kind == "turnin" && s.steps[..ti].iter().enumerate().any(|(b, x)| x.kind == "collect" && !self.cl_progress.is_done(&quests::step_id(&q.id, si, b))) {
                    continue;
                }
                if st.kind == "collect" && st.item.as_deref().map(|i| self.holding(i) >= st.count.unwrap_or(1)).unwrap_or(false) {
                    continue;
                }
                let mut what = match st.kind.as_str() {
                    "collect" => format!("Get {}", st.item.as_deref().unwrap_or(&st.text)),
                    _ => st.text.clone(),
                };
                if what.chars().count() > 90 {
                    what = what.chars().take(88).collect::<String>() + "…";
                }
                for z in st.zones() {
                    let key = game::zone_key(z);
                    let e = by_zone.entry(key).or_insert_with(|| Suggest { zone: z.to_string(), score: 0.0, jobs: vec![], hops: None, level_note: None });
                    e.score += w;
                    let line = format!("{}{what}  ({})", if is_tr { "★ " } else { "" }, q.name);
                    if !e.jobs.iter().any(|j| j.0 == line) {
                        e.jobs.push((line, qi, if st.kind == "collect" { st.item.clone() } else { None }));
                    }
                }
            }
        }
        let here = self.current_zone.as_deref().map(game::zone_key);
        let g = self.zone_graph();
        let mut v: Vec<Suggest> = by_zone.into_values().collect();
        for s in v.iter_mut() {
            if let Some(h) = &here {
                s.hops = trip::path(&g, h, &game::zone_key(&s.zone)).map(|p| p.len().saturating_sub(1));
                match s.hops {
                    Some(0) => s.score += 3.0,
                    Some(n) => s.score -= (n as f32 * 0.4).min(3.0),
                    None => s.score -= 1.0,
                }
            }
            if let (Some(l), Some(zi)) = (self.chr.level, self.qdata.zones.iter().find(|(z, _)| game::same_zone(z, &s.zone)).map(|x| x.1)) {
                if let Some(min) = zi.min {
                    if l + 4 < min {
                        s.score -= 8.0;
                        s.level_note = Some((format!("levels {min}+ - dangerous at {l}"), false));
                    } else if let Some(max) = zi.max {
                        s.level_note = Some((format!("levels {min}-{max}"), true));
                        if l >= min && l <= max + 3 {
                            s.score += 1.0;
                        }
                    }
                }
            }
        }
        v.sort_by(|a, b| b.score.total_cmp(&a.score).then(b.jobs.len().cmp(&a.jobs.len())));
        v.truncate(5);
        v
    }

    pub(crate) fn ui_where_next(&self, ui: &mut egui::Ui, pal: &Palette, go: &mut Option<home::Jump>) {
        self.help_q(ui, "Steps", "Ranked by: open steps of quests you track (★) or have started, plus quests for your classes you're high enough for; closer zones and zones at your level rank higher.");
        let v = self.where_next();
        if v.is_empty() {
            ui.label(RichText::new("Track a quest (★) or start one and this suggests where to go.").color(pal.weak));
            return;
        }
        for (i, s) in v.iter().take(3).enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{}.", i + 1)).strong().color(if i == 0 { pal.reward } else { pal.weak }));
                self.ent(ui, &s.zone, sources::Ent::Zone, RichText::new(&s.zone).strong().size(if i == 0 { 16.0 } else { 14.0 }).color(pal.teal));
                let dist = match s.hops {
                    Some(0) => "📍 you're here".to_string(),
                    Some(1) => "next door".to_string(),
                    Some(n) => format!("{n} zones away"),
                    None => String::new(),
                };
                if !dist.is_empty() {
                    ui.label(RichText::new(dist).small().color(pal.amber));
                }
                if let Some((t, ok)) = &s.level_note {
                    ui.label(RichText::new(t).small().color(if *ok { pal.weak } else { pal.warn }));
                }
                if crate::heraldry::small_button(ui, "🗺 map").clicked() {
                    *go = Some(home::Jump::Zone(s.zone.clone()));
                }
            });
            for (j, qi, item) in s.jobs.iter().take(if i == 0 { 4 } else { 2 }) {
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    let _ = item;
                    ui.horizontal_wrapped(|ui| {
                        if self.linked_text_r(ui, &format!("• {j}"), |s| RichText::new(s).small(), self.pal.teal).map(|r| r.on_hover_text(if j.starts_with("★ ") { "★ = a quest you're tracking. Click: open the quest" } else { "Click: open the quest" }).clicked()).unwrap_or(false) {
                            *go = Some(home::Jump::Quest(*qi));
                        }
                    });
                });
            }
            if s.jobs.len() > if i == 0 { 4 } else { 2 } {
                ui.label(RichText::new(format!("      + {} more", s.jobs.len() - if i == 0 { 4 } else { 2 })).small().color(pal.weak));
            }
        }
    }
}
