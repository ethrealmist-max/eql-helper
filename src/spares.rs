//! Items > Spare quest items: quest items (from the app's built-in quests) you hold more of than
//! your unfinished quests still need - with every copy's exact location from your last inventory
//! scan - and a loot-filter merge file that stops looting the ones you don't need any more.
//!
//! "Need" adds up across quests: if the Druid and Ranger epics both use an item you need two.
//! An item counts as needed for every stage you haven't finished, even when its collect step is
//! already ticked (it ticks when it's in your bags, but you still have to hand it in).

use super::*;
use lootfilter::Entry;

pub struct Spare {
    pub item: String,
    pub have: u32,
    pub need: u32,
    /// (character, location, count)
    pub copies: Vec<(String, String, u32)>,
    /// (quest, how many it needs)
    pub uses: Vec<(String, u32)>,
}

/// Settings for the tab (not saved).
#[derive(Default)]
pub struct SpareUi {
    /// items left out of the loot filter file
    pub skip: HashSet<String>,
    /// tradeskill materials pre-unticked once
    pub seeded: bool,
    pub result: Option<Result<String, String>>,
}

impl App {
    /// Every built-in quest counts (started or not); a finished one needs nothing because its
    /// stages are all done.
    fn spare_quest_counts(&self, _q: &quests::Quest) -> bool {
        true
    }

    /// item (normalized) -> (display name, total still needed, [(quest, n)])
    fn quest_item_needs(&self) -> HashMap<String, (String, u32, Vec<(String, u32)>)> {
        let mut m: HashMap<String, (String, u32, Vec<(String, u32)>)> = HashMap::new();
        for q in &self.qdata.quests {
            if !self.spare_quest_counts(q) {
                continue;
            }
            for (si, s) in q.stages.iter().enumerate() {
                // used up = every step ticked AND either a hand-in/talk step is ticked or you hold a later
                // reward ("you have ..."). A stage of only "get X" steps ticked from your bags still needs X.
                let marks: Vec<checklist::Mark> = (0..s.steps.len()).map(|ti| self.cl_progress.marks.get(&quests::step_id(&q.id, si, ti)).cloned().unwrap_or_default()).collect();
                let all = marks.iter().all(|m| m.done);
                let handed = s.steps.iter().zip(&marks).any(|(st, m)| m.done && st.kind != "collect") || marks.iter().any(|m| m.done && m.why.starts_with("you have"));
                let stage_done = all && handed;
                for st in &s.steps {
                    let Some(item) = st.item.as_deref().filter(|_| st.kind == "collect") else { continue };
                    let k = checklist::norm(item);
                    let e = m.entry(k).or_insert_with(|| (item.to_string(), 0, Vec::new()));
                    if stage_done {
                        continue; // handed in / used up
                    }
                    let n = st.count.unwrap_or(1).max(1);
                    e.1 += n;
                    match e.2.iter_mut().find(|(qn, _)| *qn == q.name) {
                        Some(x) => x.1 += n,
                        None => e.2.push((q.name.clone(), n)),
                    }
                }
            }
        }
        m
    }

    /// Quest items you hold more of than every unfinished built-in quest needs together (and at least 2 copies), plus ones you
    /// hold that no unfinished stage needs at all.
    pub(crate) fn spares(&self) -> (Vec<Spare>, Vec<Spare>) {
        let needs = self.quest_item_needs();
        let mut copies: HashMap<String, Vec<(String, String, u32)>> = HashMap::new();
        for (n, c, loc, who) in &self.inv_raw {
            copies.entry(checklist::norm(n)).or_default().push((who.clone(), loc.clone(), (*c).max(1)));
        }
        let mut extra = Vec::new();
        let mut done = Vec::new();
        for (k, (name, need, uses)) in needs {
            let Some(cs) = copies.get(&k) else { continue };
            let have: u32 = cs.iter().map(|c| c.2).sum();
            let mut cs = cs.clone();
            cs.sort();
            let s = Spare { item: name, have, need, copies: cs, uses };
            if need == 0 {
                done.push(s);
            } else if have > need && have >= 2 {
                extra.push(s);
            }
        }
        extra.sort_by(|a, b| a.item.cmp(&b.item));
        done.sort_by(|a, b| a.item.cmp(&b.item));
        (extra, done)
    }

    /// Item number + icon for a filter line: your filter, then your inventory export, then TAKP.
    fn lf_line_for(&self, item: &str) -> Vec<Entry> {
        let k = checklist::norm(&eql_quest_finder::base_name(item));
        let own: Vec<Entry> = self.lf.entries.iter().filter(|e| checklist::norm(&eql_quest_finder::base_name(&e.name)) == k).cloned().collect();
        if !own.is_empty() {
            return own;
        }
        // "Illegible Scroll (Vok Na Zov V)" is item 12719 called "Illegible Scroll" in game, "Broken Seal (Chipped)" is 48069
        let game_name = crate::game::game_name(item);
        let ids = self.qdata.item_ids.get(item).cloned().unwrap_or_default();
        let icon = self.qdata.wiki_icons.get(item).copied();
        ids.iter().map(|(id, ic)| Entry { id: *id, filter: 2, icon: if *ic > 0 { *ic } else { icon.unwrap_or(0) }, name: game_name.clone() }).filter(|e| e.icon > 0).collect()
    }

    /// LF_NotNeeded_<server>.ini: the items below set to "never loot", for Edit Filters > Merge.
    fn write_not_needed(&self, items: &[String]) -> Result<String, String> {
        let dir = game::find_eq_dir(&self.settings.eq_dir).ok_or("EverQuest Legends folder not set")?.join("userdata");
        let server = self.lf.path.as_deref().and_then(lootfilter::server_of).ok_or("Couldn't find your loot filter file (userdata\\LF_<name>_<server>.ini) to learn the server name")?;
        let mut lines: Vec<Entry> = Vec::new();
        let mut unknown = Vec::new();
        for it in items {
            let l = self.lf_line_for(it);
            if l.is_empty() {
                unknown.push(it.clone());
            }
            for e in l {
                if !lines.iter().any(|x| x.id == e.id) {
                    lines.push(Entry { filter: 2, ..e });
                }
            }
        }
        if lines.is_empty() {
            return Err("Nothing to write".into());
        }
        let name = format!("LF_NotNeeded_{server}.ini");
        std::fs::write(dir.join(&name), lootfilter::render(&lines)).map_err(|e| format!("Couldn't write {name}: {e}"))?;
        let mut msg = format!("Saved {name} with {} item line(s) set to Never loot.", lines.len());
        if !unknown.is_empty() {
            msg.push_str(&format!(" No item number for: {} (left out).", unknown.join(", ")));
        }
        Ok(msg)
    }

    /// Also a tradeskill material (Bone Chips, Bottle of Milk...): don't stop looting it by default.
    fn tradeskill_item(item: &str) -> bool {
        let k = checklist::norm(item);
        crate::tradeskills::data().items.keys().any(|n| checklist::norm(n) == k)
    }

    pub(crate) fn ui_spares(&mut self, ui: &mut egui::Ui, pal: Palette) {
        if !self.spares_ui.seeded {
            self.spares_ui.seeded = true;
            let (e, d) = self.spares();
            for s in e.iter().chain(d.iter()) {
                if Self::tradeskill_item(&s.item) {
                    self.spares_ui.skip.insert(s.item.clone());
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new("♻ Spare quest items").strong().size(16.0).color(pal.teal));
            ui.label(RichText::new("quest items from this app's built-in quests that you hold more of than you still need").color(pal.weak));
        });
        ui.label(
            RichText::new(
                "Need adds up across quests (two epics that each use one = 2). An item stays needed until you finish the stage that uses it, even if its step is ticked. \
                 Every copy is listed with where it is, from your last inventory scan - re-export (/outputfile inventory) right before you delete anything.",
            )
            .small()
            .color(pal.weak),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Counts every built-in quest you haven't finished - started or not, any class.").small().color(pal.teal));
            match &self.scan_info {
                Some(si) => {
                    let age = history::now_secs() - si.file_time.max(si.scanned_at.min(si.file_time.max(1)));
                    let col = if age > 3600 { pal.amber } else { pal.good };
                    ui.label(RichText::new(format!("📦 inventory file {}", crate::ago(si.file_time.max(1)))).small().color(col));
                    if !si.hoard || !si.depot {
                        ui.label(RichText::new("(Dragon's Hoard / Tradeskill Depot weren't in it - open them in game before exporting)").small().color(pal.amber));
                    }
                }
                None => {
                    ui.label(RichText::new("No inventory scan yet - /outputfile inventory, then scan").color(pal.amber));
                }
            }
        });
        ui.separator();
        let (extra, done) = self.spares();
        let copy_list = |ui: &mut egui::Ui, s: &Spare| {
            for (who, loc, c) in &s.copies {
                ui.horizontal(|ui| {
                    ui.add_space(28.0);
                    let place = Place::from_location(loc);
                    ui.label(RichText::new(format!("• {}{loc}{}", if who.is_empty() { String::new() } else { format!("{who} · ") }, if *c > 1 { format!("  ×{c}") } else { String::new() })).small());
                    if loc.to_lowercase().starts_with("equip") || loc.to_lowercase().contains("worn") {
                        ui.label(RichText::new("(equipped - you're wearing this one)").small().color(pal.amber));
                    } else {
                        ui.label(RichText::new(format!("({})", place.label())).small().color(pal.weak));
                    }
                });
            }
        };
        let mut stop: Vec<String> = Vec::new();
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            ui.label(RichText::new(format!("EXTRA COPIES ({})", extra.len())).strong().color(pal.amber));
            if extra.is_empty() {
                ui.label(RichText::new("None - you don't hold more of any quest item than your quests need.").color(pal.weak));
            }
            for s in &extra {
                ui.horizontal_wrapped(|ui| {
                    self.item_icon(ui, &s.item, 18.0);
                    self.ent(ui, &s.item, sources::Ent::Item, RichText::new(&s.item).strong().color(pal.item));
                    ui.label(RichText::new(format!("have {} · need {} · ", s.have, s.need)).color(pal.weak));
                    ui.label(RichText::new(format!("{} spare", s.have - s.need)).strong().color(pal.good));
                    let uses = s.uses.iter().map(|(q, n)| format!("{q} ×{n}")).collect::<Vec<_>>().join(", ");
                    ui.label(RichText::new(format!("(for {uses})")).small().color(pal.weak));
                    if Self::tradeskill_item(&s.item) {
                        crate::heraldry::label(ui, RichText::new("⚒ also a tradeskill material").small().color(pal.amber));
                    }
                });
                copy_list(ui, s);
                if !self.spares_ui.skip.contains(&s.item) {
                    stop.push(s.item.clone());
                }
                ui.add_space(4.0);
            }
            ui.add_space(8.0);
            ui.label(RichText::new(format!("NOT NEEDED ANY MORE ({})", done.len())).strong().color(pal.teal));
            ui.label(RichText::new("Quest items you hold whose stages are all finished (for the quests above).").small().color(pal.weak));
            if done.is_empty() {
                ui.label(RichText::new("None.").color(pal.weak));
            }
            for s in &done {
                ui.horizontal_wrapped(|ui| {
                    self.item_icon(ui, &s.item, 18.0);
                    self.ent(ui, &s.item, sources::Ent::Item, RichText::new(&s.item).strong().color(pal.item));
                    ui.label(RichText::new(format!("have {} · no unfinished stage needs it", s.have)).color(pal.weak));
                });
                copy_list(ui, s);
                if !self.spares_ui.skip.contains(&s.item) {
                    stop.push(s.item.clone());
                }
                ui.add_space(4.0);
            }
            ui.add_space(10.0);
            ui.separator();
            ui.label(RichText::new("🚫 Stop looting these").strong().color(pal.warn));
            ui.label(
                RichText::new(
                    "Makes LF_NotNeeded_<server>.ini in your userdata folder with these items set to Never loot. In game: loot window > Edit Filters > Merge, pick NotNeeded. \
                     It only adds/changes these lines - the rest of your filter stays. Untick anything other quests or tradeskills still use.",
                )
                .small()
                .color(pal.weak),
            );
            let all: Vec<String> = extra.iter().chain(done.iter()).map(|s| s.item.clone()).collect();
            ui.horizontal_wrapped(|ui| {
                for it in &all {
                    let mut on = !self.spares_ui.skip.contains(it);
                    let label = if Self::tradeskill_item(it) { format!("{it} ⚒") } else { it.clone() };
                    if ui.checkbox(&mut on, RichText::new(label).small()).changed() {
                        if on {
                            self.spares_ui.skip.remove(it);
                        } else {
                            self.spares_ui.skip.insert(it.clone());
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(!stop.is_empty(), egui::Button::new(RichText::new(format!("💾 Write the merge file ({} items)", stop.len())).strong())).clicked() {
                    self.spares_ui.result = Some(self.write_not_needed(&stop));
                }
                match &self.spares_ui.result {
                    Some(Ok(m)) => {
                        crate::heraldry::label(ui, RichText::new(format!("✔ {m}")).color(pal.good));
                    }
                    Some(Err(e)) => {
                        crate::heraldry::label(ui, RichText::new(format!("⚠ {e}")).color(pal.warn));
                    }
                    None => {}
                }
            });
        });
    }
}
