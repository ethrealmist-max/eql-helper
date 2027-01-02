//! What the in-game overlay shows: your current step for each tracked quest (in plain words, with a
//! /way when it's in this zone), exactly what to get in this zone and how, experience per hour,
//! raid/bonus timers and your next tradeskill combine. Each section can be turned off.

use super::*;

#[derive(Default, Clone)]
pub struct Section {
    pub title: String,
    pub objectives: Vec<Objective>,
    pub col: Color32,
    pub lines: Vec<(String, Color32)>,
    /// (line index, 0..1): a bar drawn behind that line (the damage meter)
    pub bars: Vec<(usize, f32)>,
}

#[derive(Clone)]
pub struct Objective {
    pub quest: String,
    pub step: String,
    pub action: String,
    pub destination: String,
    pub here: bool,
    pub waypoint: Option<String>,
}

impl App {
    /// The open step of a quest to show as "now": first unfinished stage, skipping its talk step once started.
    pub(crate) fn current_step(&self, q: &quests::Quest) -> Option<(usize, usize)> {
        for (si, stage) in q.stages.iter().enumerate() {
            let done = |ti| self.cl_progress.is_done(&quests::step_id(&q.id, si, ti));
            let started = (0..stage.steps.len()).any(done);
            let mut fallback = None;
            for (ti, st) in stage.steps.iter().enumerate() {
                if done(ti) || self.correction(&quests::step_id(&q.id, si, ti)).is_some_and(|c| c.hidden) {
                    continue;
                }
                fallback.get_or_insert((si, ti));
                let held = st.kind == "collect" && st.item.as_deref()
                    .is_some_and(|item| self.holding(item) >= st.count.unwrap_or(1));
                if !(held || started && st.kind == "talk") {
                    return Some((si, ti));
                }
            }
            if fallback.is_some() { return fallback; }
        }
        None
    }

    fn hud_objective(&self, q: &quests::Quest, si: usize, ti: usize, zone: &str) -> Objective {
        let stage = &q.stages[si];
        let st = &stage.steps[ti];
        let id = quests::step_id(&q.id, si, ti);
        let zones = st.zones();
        let local = zones.iter().copied().find(|z| !zone.is_empty() && game::same_zone(z, zone));
        let dest = local.or_else(|| zones.first().copied());
        let primary = st.zone.as_deref().zip(dest).is_some_and(|(a,b)| game::same_zone(a,b));
        let how = st.how.iter().find(|h| h.zone.as_deref().zip(dest)
            .is_some_and(|(a,b)| game::same_zone(a,b)))
            .or_else(|| st.how.iter().find(|h| h.zone.is_none()));
        let mut destination = dest.map(game::clean_zone).unwrap_or_default();
        if primary || dest.is_none() {
            if let Some(area) = st.area.as_deref().filter(|a| !a.is_empty()) {
                if !destination.is_empty() { destination.push_str(" · "); }
                destination.push_str(area);
            }
        }
        let given = how.and_then(|h| h.way.as_ref()).or_else(|| if primary || st.zone.is_none() && zones.len() <= 1 {
            st.way.as_ref()
        } else { None });
        let who = how.and_then(|h| h.npc.as_ref().or_else(|| h.mobs.first()))
            .or_else(|| if primary { st.npc.as_ref() } else { None })
            .or_else(|| given.map(|v| &v.0));
        let waypoint = dest.and_then(|z| self.best_way(who.map(String::as_str).unwrap_or(""), Some(z), given, st.way_note.as_deref()))
            .map(|p| {
                let source = if p.conflict.is_some() { " · sources differ" }
                    else if p.level == 1 { " · TAKP" } else if p.level > 1 { " · estimate" } else { "" };
                format!("/way {}{source}", p.coords)
            });
        let mut action = st.text.replace('→', "->");
        // Keep talk instructions and hand-in requirements accessible without
        // requiring a mouse click in the click-through overlay.
        if local.is_some() && (st.kind == "talk" || st.kind == "turnin") {
            if let Some(plain) = self.plain_step(&id) {
                action = plain.replace(" The 📍 button copies a /way to them.", "");
            }
        }
        if let Some(item) = st.item.as_ref().filter(|_| st.kind == "collect") {
            let count = st.count.unwrap_or(1);
            let have = self.holding(item);
            let progress = if count > 1 || have > 0 { format!(" ({have}/{count})") } else { String::new() };
            if let Some(h) = how {
                action = match h.how.as_str() {
                    "kill" if !h.mobs.is_empty() => format!("Kill {} and loot {item}", ent::list_or(&h.mobs, 3)),
                    "buy" => format!("Buy {item} from {}", h.npc.as_deref().unwrap_or("a vendor")),
                    "ground" => format!("Pick up {item} from the ground"),
                    "forage" => format!("Forage {item}"),
                    _ => action,
                };
            }
            if !action.ends_with(&progress) { action.push_str(&progress); }
        }
        if primary && !destination.is_empty() {
            // Avoid repeating a destination on both the action and the route line.
            let place = format!(" in {destination}");
            if let Some(rest) = action.strip_suffix(&place) {
                action = rest.to_owned();
            } else if action.contains(&format!("{place} and receive ")) {
                action = action.replace(&format!("{place} and receive "), " and receive ");
            }
        }
        if let Some(text) = self.correction(&id).and_then(|c| c.text.as_ref()) {
            action = text.clone();
        }
        Objective {
            quest: q.name.clone(), step: format!("Stage {} · Step {}/{}", si+1, ti+1, stage.steps.len()),
            action, destination, here: local.is_some(), waypoint,
        }
    }

    pub(crate) fn hud_sections(&self) -> Vec<Section> {
        let pal = self.pal;
        let zone = self.current_zone.clone().unwrap_or_default();
        let mut out = Vec::new();
        if self.settings.ov_steps {
            let mut quests: Vec<_> = self.settings.tracked.iter()
                .filter_map(|id| self.qdata.quests.iter().find(|q| &q.id == id))
                .collect();
            if quests.is_empty() {
                quests.extend(self.qdata.quests.iter().filter(|q| {
                    let (d,t) = self.qdata.counts(q, &self.cl_progress);
                    d > 0 && d < t
                }).take(3));
            }
            let selected = self.qdata.quests.get(self.qsel).map(|q| &q.id);
            let mut steps: Vec<_> = quests.into_iter().filter_map(|q| {
                self.current_step(q).map(|(si,ti)| (q,si,ti))
            }).collect();
            // Keep the selected tracked quest first, then objectives in the current zone.
            steps.sort_by_key(|(q,si,ti)| {
                let local = q.stages[*si].steps[*ti].zones().iter().any(|z| game::same_zone(z,&zone));
                (Some(&q.id) != selected, !local)
            });
            let objectives: Vec<_> = steps.into_iter().take(self.settings.overlay_lines.max(1))
                .map(|(q,si,ti)| self.hud_objective(q, si, ti, &zone)).collect();
            if !objectives.is_empty() {
                out.push(Section { objectives, col: pal.item, ..Default::default() });
            }
        }
        // ---- here: exactly what to get in this zone
        if self.settings.ov_here && !zone.is_empty() {
            let mut lines = Vec::new();
            let needs = self.zone_needs(&zone);
            let max = self.settings.overlay_lines.max(1);
            for n in needs.iter().take(max) {
                let h = n.how.iter().find(|h| h.zone.as_deref().map(|z| game::same_zone(z, &zone)).unwrap_or(h.zone.is_none()));
                let (line, who) = match h.map(|h| h.how.as_str()) {
                    Some("kill") => {
                        let mobs = h.map(|h| h.mobs.clone()).unwrap_or_default();
                        (format!("⚔ Kill {} -> {}", ent::list_or(&mobs, 2), n.item), mobs.first().cloned())
                    }
                    Some("buy") => {
                        let v = h.and_then(|h| h.npc.clone());
                        (format!("💰 Buy {} from {}", n.item, v.clone().unwrap_or_else(|| "a vendor".into())), v)
                    }
                    Some("forage") => (format!("🌿 Forage {} (anywhere outdoors here)", n.item), None),
                    Some("ground") => (format!("✨ Pick up {} (on the ground)", n.item), None),
                    Some("craft") => (format!("⚒ Combine {}", n.item), None),
                    _ => (format!("📦 Get {}", n.item), None),
                };
                let have = self.holding(&n.item);
                let cnt = if n.count > 1 { format!(" ({have}/{})", n.count) } else { String::new() };
                let given = h.and_then(|h| h.way.as_ref()).or(n.way.as_ref());
                let way = self.best_way(who.as_deref().unwrap_or(""), Some(&zone), given, n.way_note.as_deref()).map(|p| format!("  /way {}", p.coords)).unwrap_or_default();
                let risky = self.lf_warn(&n.item).map(|w| w.starts_with('⚠')).unwrap_or(false);
                lines.push((format!("{line}{cnt}{way}{}", if risky { "  ⚠ loot filter!" } else { "" }), if risky { pal.warn } else { pal.item }));
            }
            if needs.len() > max {
                lines.push((format!("+{} more here", needs.len() - max), Color32::from_gray(160)));
            }
            for f in self.all_fetches(true).iter().filter(|f| f.zone.as_deref().map(|fz| game::same_zone(fz, &zone)).unwrap_or(false)).take(2) {
                lines.push((format!("🏦 Take out of storage first: {}", f.item), Color32::from_rgb(255, 180, 80)));
            }
            if !lines.is_empty() {
                out.push(Section { title: format!("🎯 Here: {}", game::clean_zone(&zone)), col: pal.teal, lines, objectives: vec![], bars: vec![] });
            }
        }
        // ---- timers
        if self.settings.ov_timers {
            let mut lines = Vec::new();
            let now = history::now_secs();
            let next = lockouts::weekly_reset_after(now);
            if next - now < 2 * 86400 {
                lines.push((format!("⏳ Raid lockouts reset in {}", lockouts::dur(next - now)), pal.teal));
            }
            for (label, at) in self.timer_lines().into_iter().take(2) {
                lines.push((format!("⏰ {label} in {}", lockouts::dur(at - now)), pal.amber));
            }
            if !lines.is_empty() {
                out.push(Section { title: "⏳ Timers".into(), col: pal.teal, lines, objectives: vec![], bars: vec![] });
            }
        }
        // ---- next combine
        if self.settings.ov_ts {
            if let Some(sk) = self.settings.ts_focus.clone() {
                let lvl = self.ts_level(&sk);
                if let Some(p) = self.ts_picks(&sk, lvl).into_iter().next() {
                    let need: Vec<String> = p.gets.iter().filter(|(_, g)| !matches!(g, tradeskills::Get::Have(_))).map(|(i, _)| i.name.clone()).collect();
                    let tail = if need.is_empty() { "you have everything".to_string() } else { format!("need {}", need.join(", ")) };
                    out.push(Section {
                        title: format!("⚒ {sk} {lvl}"),
                        col: pal.item,
                        lines: vec![(format!("Make {} (trivial {}, {}% success) - {tail}", p.recipe.name, p.recipe.trivial.unwrap_or(0), p.chance), Color32::from_gray(225))],
                        objectives: vec![], bars: vec![],
                    });
                }
            }
        }
        out
    }

    /// Experience line for the overlay header: "28 · 92.7% · +4.1%/h · level in 1h 45m".
    pub(crate) fn hud_xp(&self) -> Option<String> {
        if !self.settings.ov_xp {
            return None;
        }
        let (xp, known, lvl) = self.xp_now();
        let l = lvl.or(self.chr.level)?;
        let mut s = format!("Lvl {l}");
        if known {
            s.push_str(&format!(" · {xp:.1}%"));
        }
        if let Some(r) = self.chr.xp_per_hour(history::now_secs()).filter(|r| *r > 0.05) {
            s.push_str(&format!(" · +{r:.1}%/h"));
            if known {
                let left = (100.0 - xp).max(0.0) / r * 3600.0;
                s.push_str(&format!(" · next in {}", lockouts::dur(left as i64)));
            }
        }
        if let Some(a) = self.chr.aa.last().filter(|a| history::now_secs() - a.0 < 6 * 3600) {
            s.push_str(&format!(" · AA {}", a.1));
        }
        Some(s)
    }
}

impl App {
    /// Your game-time alarms that come up next: (label, when as unix seconds).
    pub(crate) fn timer_lines(&self) -> Vec<(String, i64)> {
        if !self.settings.clock.synced {
            return vec![];
        }
        let now = gameclock::now();
        let unix = history::now_secs();
        let mut v: Vec<(String, i64)> = self
            .settings
            .alarms
            .iter()
            .filter(|a| a.enabled)
            .map(|a| (a.label.clone(), unix + self.settings.clock.secs_until_hour(a.hour, now) as i64))
            .collect();
        v.sort_by_key(|x| x.1);
        v
    }
}
