//! What the in-game overlay shows: your current step for each tracked quest (in plain words, with a
//! /way when it's in this zone), exactly what to get in this zone and how, experience per hour,
//! raid/bonus timers and your next tradeskill combine. Each section can be turned off.

use super::*;

#[derive(Default, Clone)]
pub struct Section {
    pub title: String,
    pub col: Color32,
    pub lines: Vec<(String, Color32)>,
    /// (line index, 0..1): a bar drawn behind that line (the damage meter)
    pub bars: Vec<(usize, f32)>,
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n.saturating_sub(1)).collect::<String>() + "…"
    }
}

impl App {
    /// The open step of a quest to show as "now": first unfinished stage, skipping its talk step once started.
    pub(crate) fn current_step(&self, q: &quests::Quest) -> Option<(usize, usize)> {
        let dn = |si: usize, ti: usize| self.cl_progress.is_done(&quests::step_id(&q.id, si, ti));
        let si = q.stages.iter().enumerate().position(|(si, s)| (0..s.steps.len()).any(|ti| !dn(si, ti)))?;
        let s = &q.stages[si];
        let started = (0..s.steps.len()).any(|ti| dn(si, ti));
        let ti = s.steps.iter().enumerate().find(|(ti, st)| !dn(si, *ti) && !(started && st.kind == "talk") && !(st.kind == "collect" && st.item.as_deref().map(|i| self.holding(i) >= st.count.unwrap_or(1)).unwrap_or(false))).map(|(ti, _)| ti).or_else(|| (0..s.steps.len()).find(|ti| !dn(si, *ti)))?;
        Some((si, ti))
    }

    pub(crate) fn hud_sections(&self) -> Vec<Section> {
        let pal = self.pal;
        let zone = self.current_zone.clone().unwrap_or_default();
        let mut out = Vec::new();
        // ---- now: tracked quests (or the ones you've started)
        if self.settings.ov_steps {
            let mut lines = Vec::new();
            let mut qs: Vec<&quests::Quest> = self.settings.tracked.iter().filter_map(|id| self.qdata.quests.iter().find(|q| &q.id == id)).collect();
            if qs.is_empty() {
                qs = self.qdata.quests.iter().filter(|q| {
                    let (d, t) = self.qdata.counts(q, &self.cl_progress);
                    d > 0 && d < t
                }).take(3).collect();
            }
            let max = self.settings.overlay_lines.max(1);
            for q in qs.iter().take(max) {
                let Some((si, ti)) = self.current_step(q) else { continue };
                let st = &q.stages[si].steps[ti];
                let id = quests::step_id(&q.id, si, ti);
                let here = st.zones().iter().any(|z| game::same_zone(z, &zone));
                // the full plain-English line where you can act on it; elsewhere just what and where
                let what = if here {
                    self.plain_step(&id).unwrap_or_else(|| st.text.clone())
                } else {
                    let z = st.zones().first().map(|z| format!(" - {z}")).unwrap_or_default();
                    format!("{}{z}", st.text.replace('→', "->"))
                };
                let way = if here {
                    let name = st.npc.clone().or_else(|| st.way.as_ref().map(|w| w.0.clone())).unwrap_or_default();
                    self.best_way(&name, Some(&zone), st.way.as_ref(), st.way_note.as_deref()).map(|p| format!("  📍/way {}", p.coords)).unwrap_or_default()
                } else {
                    String::new()
                };
                let qn = q.name.split(" (").next().unwrap_or(&q.name);
                lines.push((format!("{}{}: {}{}", if here { "▶ " } else { "" }, short(qn, 22), short(&what, if here { 140 } else { 70 }), way), if here { pal.reward } else { Color32::from_gray(225) }));
            }
            if !lines.is_empty() {
                out.push(Section { title: "👉 Now".into(), col: pal.reward, lines, bars: vec![] });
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
                out.push(Section { title: format!("🎯 Here: {}", game::clean_zone(&zone)), col: pal.teal, lines, bars: vec![] });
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
                out.push(Section { title: "⏳ Timers".into(), col: pal.teal, lines, bars: vec![] });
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
                        bars: vec![],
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
