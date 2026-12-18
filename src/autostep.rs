//! Talk and hand-in steps tick themselves from what NPCs say to you in the log:
//!   "Kurron Ni says, 'Hello there, Aylia...'"   -> "Talk to Kurron Ni" done
//!   "Kurron Ni hands you a Letter to Duriek"    -> the hand-in before it done, and that item collected
//! Only quests you've started or are tracking, and only NPCs those quests name.

use super::*;

/// (speaker, what they said / handed over, handed you something?)
pub fn npc_speech(body: &str) -> Option<(String, String, bool)> {
    for (sep, hand) in [(" says, '", false), (" tells you, '", false), (" hands you ", true), (" gives you ", true)] {
        if let Some(i) = body.find(sep) {
            let who = body[..i].trim();
            if who.is_empty() || who.starts_with("You") || who.contains(' ') && who.split(' ').count() > 6 {
                return None;
            }
            return Some((who.to_string(), body[i + sep.len()..].to_string(), hand));
        }
    }
    None
}

impl App {
    pub(crate) fn npc_line(&mut self, body: &str) {
        if !self.settings.auto_steps {
            return;
        }
        let Some((who, said, hand)) = npc_speech(body) else { return };
        let me = if !self.chr.name.is_empty() { self.chr.name.clone() } else { self.settings.character.clone() };
        let to_me = hand || body.contains(" tells you, '") || me.is_empty() || said.to_lowercase().contains(&me.to_lowercase());
        if !to_me {
            return;
        }
        let wk = sources::key(&who);
        let said_l = said.to_lowercase();
        let mut done: Vec<(String, String)> = Vec::new();
        for q in &self.qdata.quests {
            let started = q.stages.iter().enumerate().any(|(si, s)| (0..s.steps.len()).any(|ti| self.cl_progress.is_done(&quests::step_id(&q.id, si, ti))));
            if !started && !self.is_tracked(&q.id) {
                continue;
            }
            for (si, s) in q.stages.iter().enumerate() {
                let is_done = |ti: usize| self.cl_progress.is_done(&quests::step_id(&q.id, si, ti));
                let mut talked_now = false;
                for (ti, st) in s.steps.iter().enumerate() {
                    if is_done(ti) {
                        continue;
                    }
                    let npc = st.npc.as_deref().or(s.giver.as_deref()).map(sources::key).unwrap_or_default();
                    let id = quests::step_id(&q.id, si, ti);
                    match st.kind.as_str() {
                        "talk" if npc == wk && st.kill_list().is_empty() => {
                            done.push((id, format!("{} spoke to you", who)));
                            talked_now = true;
                        }
                        "turnin" if npc == wk && !talked_now => {
                            // everything collected for it, and you'd already talked to them before
                            let before: Vec<usize> = (0..ti).collect();
                            let all_in = before.iter().all(|&b| is_done(b) || s.steps[b].kind != "collect");
                            let had_talk = before.iter().any(|&b| s.steps[b].kind == "talk" && is_done(b)) || !before.iter().any(|&b| s.steps[b].kind == "talk");
                            if all_in && had_talk && (hand || before.iter().any(|&b| s.steps[b].kind == "collect")) {
                                done.push((id, format!("handed in to {}", who)));
                            }
                        }
                        "collect" if hand => {
                            if let Some(it) = &st.item {
                                let k = sources::key(it);
                                if k.len() > 3 && said_l.contains(&k) {
                                    done.push((id, format!("{} handed it to you", who)));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if done.is_empty() {
            return;
        }
        let mut lines = Vec::new();
        for (id, why) in &done {
            let m = self.cl_progress.marks.entry(id.clone()).or_default();
            if m.blocked || m.done {
                continue;
            }
            m.done = true;
            m.auto = true;
            m.why = why.clone();
            if let Some(p) = self.step_title(id) {
                lines.push(p);
            }
        }
        if lines.is_empty() {
            return;
        }
        self.cl_progress.save();
        for l in &lines {
            self.feed_dim(&format!("Quest step done: {l}"));
        }
        let title = if lines.len() == 1 { "Quest step done".to_string() } else { format!("{} quest steps done", lines.len()) };
        self.toast(ToastKind::Info, "✔", title, lines);
    }

    /// "Shadow Knight Epic 1.0 - Talk to Kurron Ni"
    pub(crate) fn step_title(&self, id: &str) -> Option<String> {
        let rest = id.strip_prefix("q:")?;
        let mut it = rest.rsplitn(3, ':');
        let ti: usize = it.next()?.parse().ok()?;
        let si: usize = it.next()?.parse().ok()?;
        let q = self.qdata.quests.iter().find(|q| q.id == it.next().unwrap_or(""))?;
        Some(format!("{} - {}", q.name, q.stages.get(si)?.steps.get(ti)?.text))
    }
}

#[cfg(test)]
mod tests {
    use super::npc_speech;
    #[test]
    fn speech() {
        let (w, s, h) = npc_speech("Kurron Ni says, 'Hello there, Aylia.'").unwrap();
        assert_eq!((w.as_str(), h), ("Kurron Ni", false));
        assert!(s.contains("Aylia"));
        let (w, s, h) = npc_speech("An Iksar master hands you an old tattered sack.  'This shall be'").unwrap();
        assert_eq!((w.as_str(), h), ("An Iksar master", true));
        assert!(s.starts_with("an old tattered sack"));
        assert!(npc_speech("You say, 'Hail'").is_none());
    }
}
