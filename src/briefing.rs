//! Zone briefing: a short "what to do here" card on the overlay when you zone in.

use super::*;

impl App {
    /// Up to ~7 short lines: storage to fetch, hand-ins ready here, what to get here (with a waypoint), loot filter risks.
    pub(crate) fn make_briefing(&self, zone: &str) -> Vec<(String, Color32)> {
        let pal = self.pal;
        let mut out: Vec<(String, Color32)> = Vec::new();
        // 1. hand-ins that need something out of storage first
        for f in self.all_fetches(true).iter().filter(|f| f.zone.as_deref().map(|fz| game::same_zone(fz, zone)).unwrap_or(false)).take(2) {
            out.push((format!("🏦 Take out first: {} (from {})", f.item, f.from.join(", ")), Color32::from_rgb(255, 180, 80)));
        }
        // 2. hand-ins you can do here right now (everything for that stage is done or on you)
        let mut ready = 0;
        for q in self.qdata.quests.iter().filter(|q| self.quest_in_scope(q)) {
            for (si, s) in q.stages.iter().enumerate() {
                let done = |ti: usize| self.cl_progress.is_done(&quests::step_id(&q.id, si, ti));
                for (ti, st) in s.steps.iter().enumerate() {
                    if st.kind != "turnin" || done(ti) || !st.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(false) {
                        continue;
                    }
                    let all_in = s.steps.iter().enumerate().filter(|(_, x)| x.kind == "collect").all(|(i, x)| done(i) || x.item.as_deref().map(|it| self.holding(it) >= x.count.unwrap_or(1).max(1)).unwrap_or(false));
                    if all_in && ready < 3 {
                        ready += 1;
                        out.push((format!("🎁 Ready to hand in: {} ({})", st.npc.clone().unwrap_or_else(|| st.text.clone()), q.name), pal.pink));
                    }
                }
            }
        }
        // 3. what to get here
        let needs = self.zone_needs(zone);
        for n in needs.iter().take(4) {
            let h = n.how.iter().find(|h| h.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(h.zone.is_none()));
            let (line, who) = match h.map(|h| h.how.as_str()) {
                Some("kill") => {
                    let m = h.unwrap().mobs.first().cloned();
                    (format!("⚔ Kill {} -> {}", m.clone().unwrap_or_else(|| "?".into()), n.item), m)
                }
                Some("buy") => {
                    let v = h.unwrap().npc.clone();
                    (format!("💰 Buy {} from {}", n.item, v.clone().unwrap_or_else(|| "a vendor".into())), v)
                }
                Some("forage") => (format!("🌿 Forage {}", n.item), None),
                Some("ground") => (format!("✨ Pick up {} (ground spawn)", n.item), None),
                _ => (format!("📦 Get {}", n.item), None),
            };
            let given = h.and_then(|h| h.way.as_ref()).or(n.way.as_ref());
            let way = self.best_way(who.as_deref().unwrap_or(""), Some(zone), given, n.way_note.as_deref()).map(|p| format!("  /way {}", p.coords)).unwrap_or_default();
            out.push((format!("{line}{way}"), pal.item));
        }
        if needs.len() > 4 {
            out.push((format!("   +{} more - see 'Needed in this zone'", needs.len() - 4), Color32::from_gray(170)));
        }
        // 4. loot filter would throw away something needed here
        let risky: Vec<String> = needs.iter().filter(|n| !n.from_checklist && self.lf_warn(&n.item).map(|w| w.starts_with('⚠')).unwrap_or(false)).map(|n| n.item.clone()).collect();
        if !risky.is_empty() {
            out.push((format!("⚠ Loot filter would sell/skip: {}", risky.join(", ")), Color32::from_rgb(255, 110, 110)));
        }
        if out.is_empty() {
            out.push(("Nothing for your quests here ✔".into(), Color32::from_gray(190)));
        }
        out
    }

    /// Is the briefing still up?
    pub(crate) fn briefing_live(&self) -> Option<&(String, Instant, Vec<(String, Color32)>)> {
        let b = self.briefing.as_ref()?;
        if !self.settings.briefing {
            return None;
        }
        let here = self.current_zone.as_deref().map(|c| game::same_zone(c, b.0.split(" (").next().unwrap_or(&b.0))).unwrap_or(false);
        if !here {
            return None;
        }
        let life = (self.settings.overlay_secs * 3.0).max(25.0);
        (self.settings.briefing_stay || b.1.elapsed().as_secs_f32() < life).then_some(b)
    }
}
