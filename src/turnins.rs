//! Quest progress from what NPCs do in your log. EQL writes "You offered 1 X to NPC." for each item
//! you hand over and "You complete the trade with NPC." when the NPC takes them - so a finished trade
//! with a quest NPC is a hand-in. Hailing an NPC ("You say, 'Hail, NPC'") and getting an answer is
//! talking to it. Each match is offered as a check-off; nothing is ticked without your click,
//! unless you turn on auto-tick.

use super::*;

#[derive(Clone, Debug)]
pub struct Suggest {
    pub t: i64,
    pub qi: usize,
    pub step: String,
    pub quest: String,
    pub text: String,
    pub npc: String,
    pub items: Vec<String>,
}

#[derive(Default)]
pub struct TurnState {
    /// items offered and to whom, waiting for the trade to finish: (time, npc, item)
    offered: Vec<(i64, String, String)>,
    /// who you hailed: (time, npc)
    hailed: Option<(i64, String)>,
    pub suggest: Vec<Suggest>,
}

fn norm(n: &str) -> String {
    let n = n.trim().trim_end_matches(['.', '!', ',']).trim();
    let n = n.strip_prefix("a ").or_else(|| n.strip_prefix("an ")).or_else(|| n.strip_prefix("the ")).unwrap_or(n);
    n.replace('`', "'").to_lowercase()
}

/// "You offered 1 H. K. 102 to Assistant Kiolna." -> ("H. K. 102", "Assistant Kiolna")
pub fn offered(body: &str) -> Option<(String, String)> {
    let r = body.strip_prefix("You offered ")?;
    let (what, npc) = r.trim_end_matches('.').rsplit_once(" to ")?;
    let what = what.split_once(' ').filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit())).map(|(_, w)| w).unwrap_or(what);
    Some((what.trim().to_string(), npc.trim().to_string()))
}

impl App {
    pub(crate) fn turnin_line(&mut self, t: i64, body: &str) {
        if let Some((item, npc)) = offered(body) {
            self.turns.offered.retain(|o| t - o.0 < 60);
            self.turns.offered.push((t, npc, item));
            return;
        }
        if let Some(npc) = body.strip_prefix("You complete the trade with ") {
            let npc = npc.trim_end_matches('.').to_string();
            let items: Vec<String> = self.turns.offered.iter().filter(|o| norm(&o.1) == norm(&npc) && t - o.0 < 60).map(|o| o.2.clone()).collect();
            self.turns.offered.retain(|o| norm(&o.1) != norm(&npc));
            self.match_steps(t, &npc, "turnin", items);
            return;
        }
        if let Some(r) = body.strip_prefix("You say, 'Hail, ") {
            self.turns.hailed = Some((t, r.trim_end_matches('\'').trim().to_string()));
            return;
        }
        if let Some((who, _)) = body.split_once(" says, '") {
            if let Some((ht, npc)) = self.turns.hailed.clone() {
                if t - ht <= 5 && norm(who) == norm(&npc) {
                    self.turns.hailed = None;
                    self.match_steps(t, who, "talk", vec![]);
                }
            }
        }
    }

    /// Open steps of this kind with this NPC: tracked quests first. With items, a quest whose earlier
    /// steps collect one of them wins.
    fn match_steps(&mut self, t: i64, npc: &str, kind: &str, items: Vec<String>) {
        let n = norm(npc);
        let mut found: Vec<(i32, Suggest)> = Vec::new();
        for (qi, q) in self.qdata.quests.iter().enumerate() {
            let tracked = self.is_tracked(&q.id);
            for (si, st) in q.stages.iter().enumerate() {
                for (ti, s) in st.steps.iter().enumerate() {
                    if s.kind != kind || s.npc.as_deref().map(norm) != Some(n.clone()) {
                        continue;
                    }
                    let id = quests::step_id(&q.id, si, ti);
                    if self.cl_progress.is_done(&id) {
                        continue;
                    }
                    let collects: Vec<String> = q.stages.iter().flat_map(|s| s.steps.iter()).filter(|s| s.kind == "collect").filter_map(|s| s.item.as_deref().map(norm)).collect();
                    let item_hit = items.iter().filter(|i| collects.contains(&norm(i))).count() as i32;
                    let score = item_hit * 10 + if tracked { 5 } else { 0 };
                    found.push((score, Suggest { t, qi, step: id, quest: q.name.clone(), text: s.text.clone(), npc: npc.to_string(), items: items.clone() }));
                }
            }
        }
        if found.is_empty() {
            return;
        }
        found.sort_by(|a, b| b.0.cmp(&a.0));
        let best = found[0].0;
        // several equally good matches: offer each; one clear winner: just that
        let pick: Vec<Suggest> = found.into_iter().filter(|f| f.0 == best).map(|f| f.1).take(4).collect();
        let auto = self.settings.turnin_auto && pick.len() == 1 && (best >= 10 || kind == "talk" && best >= 5);
        for s in pick {
            if auto {
                self.cl_progress.set_manual(&s.step, true);
                self.cl_progress.save();
                self.feed_dim(&format!("✔ Ticked: {} ({})", s.text, s.quest));
            } else if !self.turns.suggest.iter().any(|x| x.step == s.step) {
                self.feed_dim(&format!("📜 Did you just do \"{}\" ({})? Tick it in Quests or on Home.", s.text, s.quest));
                self.turns.suggest.push(s);
            }
        }
        if self.turns.suggest.len() > 12 {
            self.turns.suggest.drain(..self.turns.suggest.len() - 12);
        }
    }

    /// The "did you just...?" card (Home and Quests).
    pub(crate) fn ui_turnin_suggest(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        self.turns.suggest.retain(|s| !self.cl_progress.is_done(&s.step));
        if self.turns.suggest.is_empty() {
            return;
        }
        let mut tick: Vec<String> = Vec::new();
        let mut drop: Vec<String> = Vec::new();
        let mut open: Option<usize> = None;
        group_box(ui, pal, "📜 Looks like you just made quest progress", pal.pink, |ui| {
            for s in self.turns.suggest.iter().rev() {
                ui.horizontal_wrapped(|ui| {
                    if crate::heraldry::button(ui, "✔ Tick").clicked() {
                        tick.push(s.step.clone());
                    }
                    if ui.small_button("✖").on_hover_text("Not this one").clicked() {
                        drop.push(s.step.clone());
                    }
                    if ui.add(egui::Label::new(RichText::new(&s.text).strong()).sense(egui::Sense::click())).on_hover_text("Open the quest").clicked() {
                        open = Some(s.qi);
                    }
                    let what = if s.items.is_empty() { format!("you talked to {}", s.npc) } else { format!("you gave {} {}", s.npc, s.items.join(", ")) };
                    ui.label(RichText::new(format!("{} · {what} {}", s.quest, ago(s.t))).small().color(pal.weak));
                });
            }
            let mut auto = self.settings.turnin_auto;
            if ui.checkbox(&mut auto, "Tick these by myself when there's only one clear match").changed() {
                self.settings.turnin_auto = auto;
                self.save_settings();
            }
        });
        for id in tick {
            self.cl_progress.set_manual(&id, true);
            self.cl_progress.save();
        }
        self.turns.suggest.retain(|s| !drop.contains(&s.step));
        if let Some(qi) = open {
            self.jump(home::Jump::Quest(qi));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_offers() {
        assert_eq!(offered("You offered 1 H. K. 102 to Assistant Kiolna."), Some(("H. K. 102".into(), "Assistant Kiolna".into())));
        assert_eq!(offered("You offered 2 Bone Chips to Drill Master Kyg."), Some(("Bone Chips".into(), "Drill Master Kyg".into())));
        assert_eq!(norm("a Froglok Shin Guard"), "froglok shin guard");
    }
}
