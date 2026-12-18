//! "What to do" in plain words for every quest step: where to go, who to talk to or kill, what to
//! loot, what to keep, and who it's for - written from the step and the steps around it.

use super::*;
use ent::list_or;

/// Quoted phrase to say, if the step has one: Say 'I am ready' / [phrase]
fn say_phrase(t: &str) -> Option<String> {
    let l = t.to_lowercase();
    let i = l.find("say ")?;
    let rest = &t[i + 4..];
    let rest = rest.trim_start_matches(|c: char| c == ':' || c == ' ');
    let q = rest.chars().next()?;
    let close = match q {
        '\'' => '\'',
        '"' => '"',
        '“' => '”',
        '[' => ']',
        _ => return None,
    };
    let body: String = rest.chars().skip(1).take_while(|c| *c != close).collect();
    (!body.trim().is_empty()).then(|| body.trim().to_string())
}

impl App {
    /// Plain instructions for a step, from its id "q:<quest>:<stage>:<step>".
    pub(crate) fn plain_step(&self, id: &str) -> Option<String> {
        let rest = id.strip_prefix("q:")?;
        let mut it = rest.rsplitn(3, ':');
        let ti: usize = it.next()?.parse().ok()?;
        let si: usize = it.next()?.parse().ok()?;
        let qid = it.next()?;
        let q = self.qdata.quests.iter().find(|q| q.id == qid)?;
        let stage = q.stages.get(si)?;
        let st = stage.steps.get(ti)?;
        let zone = st.zone.as_deref().map(|z| format!(" in {z}{}", st.area.as_deref().map(|a| format!(" ({a})")).unwrap_or_default())).unwrap_or_default();
        let here = st.zone.as_deref().zip(self.current_zone.as_deref()).map(|(a, b)| game::same_zone(a, b)).unwrap_or(false);
        let go = if here { String::new() } else { st.zone.as_deref().map(|z| format!("Go to {z}{}. ", st.area.as_deref().map(|a| format!(" ({a})")).unwrap_or_default())).unwrap_or_default() };
        let way = if st.way.is_some() { " The 📍 button copies a /way to them." } else { "" };
        let s = match st.kind.as_str() {
            "talk" => {
                let npc = st.npc.clone().or_else(|| stage.giver.clone()).unwrap_or_else(|| "the quest giver".into());
                let kills = st.kill_list();
                let l = st.text.to_lowercase();
                if !kills.is_empty() && ["kill", "slay", "defeat"].iter().any(|w| l.contains(w)) {
                    format!("{go}Kill {}{}.{way}", list_or(&kills.iter().map(|k| k.0.clone()).collect::<Vec<_>>(), 3), if go.is_empty() { zone.clone() } else { String::new() })
                } else {
                    let say = match say_phrase(&st.text) {
                        Some(p) => format!(" Then say exactly: \"{p}\" (or click that phrase when it shows in their reply)."),
                        None => " Then click the [words in brackets] in their reply to move the conversation on.".to_string(),
                    };
                    format!("{go}Find {npc}{}, target them and say Hail (press H).{say}{way}", if go.is_empty() { zone.clone() } else { String::new() })
                }
            }
            "collect" => {
                let item = st.item.clone().unwrap_or_else(|| st.text.clone());
                let n = st.count.unwrap_or(1);
                let what = if n > 1 { format!("{n} × {item}") } else { item.clone() };
                let have = self.holding(&item);
                let mut s = if have >= n {
                    format!("You already have {what} - nothing to do here, just don't sell it.")
                } else if st.how.is_empty() {
                    // made earlier in this quest?
                    let from_earlier = q.stages[..si].iter().find(|s| s.reward.as_deref().map(|r| sources::key(r) == sources::key(&item)).unwrap_or(false));
                    match from_earlier {
                        Some(e) => format!("Get {what} - it's the reward from the earlier part \"{}\".", e.name),
                        None if st.text.to_lowercase().contains("combine") => format!("Make {what} with a combine: {}", st.text),
                        None if tradeskills::data().recipes.iter().any(|r| r.makes.eq_ignore_ascii_case(&item)) => {
                            let r = tradeskills::data().recipes.iter().find(|r| r.makes.eq_ignore_ascii_case(&item)).unwrap();
                            let parts: Vec<String> = r.ingredients.iter().map(|i| i.name.clone()).collect();
                            format!("Make {what} with {} (trivial {}, your skill {}): {} - see Character > Tradeskills for where to get the parts.", r.skill, r.trivial.unwrap_or(0), self.ts_level(&r.skill), parts.join(" + "))
                        }
                        None => format!("Get {what}. The guides don't say where it comes from - hover or right-click the name to look it up."),
                    }
                } else {
                    let ways: Vec<String> = st.how.iter().take(3).map(ent::how_words).collect();
                    let mut s = format!("Get {what}: {}", ways.join("; or "));
                    if st.how.len() > 3 {
                        s.push_str(&format!(" (or {} other ways)", st.how.len() - 3));
                    }
                    s.push('.');
                    if have > 0 {
                        s.push_str(&format!(" You have {have} so far."));
                    }
                    s
                };
                // who it's for
                if let Some(t) = stage.steps[ti + 1..].iter().find(|x| x.kind == "turnin") {
                    let who = t.npc.clone().or_else(|| stage.giver.clone());
                    if let Some(w) = who {
                        s.push_str(&format!(" Keep it - you'll hand it to {w}."));
                    }
                }
                s
            }
            "turnin" => {
                let npc = st.npc.clone().or_else(|| stage.giver.clone()).unwrap_or_else(|| "the quest giver".into());
                let items: Vec<String> = stage.steps[..ti].iter().rev().take_while(|x| x.kind != "turnin").filter(|x| x.kind == "collect").filter_map(|x| x.item.clone()).collect::<Vec<_>>().into_iter().rev().collect();
                let give = if items.is_empty() {
                    "what this part asks for (see the step text)".to_string()
                } else if items.len() <= 4 {
                    items.join(", ")
                } else {
                    format!("all {} items for this part ({})", items.len(), items.join(", "))
                };
                let missing: Vec<&String> = items.iter().filter(|i| self.holding(i) == 0).collect();
                let mut s = format!("{go}Find {npc}{}. Drag {give} onto them (or open trade), then click Give.", if go.is_empty() { zone.clone() } else { String::new() });
                if items.len() > 4 {
                    s.push_str(" You can give up to 4 items in one trade - give the rest in another.");
                }
                if !missing.is_empty() && !items.is_empty() {
                    s.push_str(&format!(" You still seem to be missing: {}.", missing.iter().map(|m| m.as_str()).collect::<Vec<_>>().join(", ")));
                }
                if let Some(r) = &stage.reward {
                    s.push_str(&format!(" You'll get {r}."));
                }
                s
            }
            _ => st.text.clone(),
        };
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::say_phrase;
    #[test]
    fn says() {
        assert_eq!(say_phrase("Say 'I am ready' to Kurron").as_deref(), Some("I am ready"));
        assert_eq!(say_phrase("Hail him and say [what task]").as_deref(), Some("what task"));
        assert_eq!(say_phrase("Talk to Teydar"), None);
    }
}
