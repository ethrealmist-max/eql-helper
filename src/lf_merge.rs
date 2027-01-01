//! Loot filter merge file: a small LF_QuestItems_<server>.ini with just your quest items set to keep,
//! for the game's Edit Filters > Merge (adds to your filter instead of replacing it).
//!
//! Every line needs the exact item ID, icon ID and name:
//!   - items already in your filter: copied from it as-is (only the filter number changes)
//!   - items not in it yet: ID from your own inventory export, else every classic item with that exact
//!     name (TAKP); icon from TAKP or the EQL wiki. Items we can't identify are listed, not guessed.

use super::*;
use lootfilter::Entry;

pub struct Plan {
    /// (line now in your filter, quest that needs it, include?)
    pub fixes: Vec<(Entry, String, bool)>,
    /// (new line, where the ID came from, quest, include?)
    pub adds: Vec<(Entry, String, String, bool)>,
    /// needed items we couldn't find an ID for
    pub missing: Vec<String>,
    /// 3 = keep, 1 = loot & store
    pub target: u8,
    pub add_new: bool,
    /// which quests: 0 = tracked, 1 = started, 2 = everything on my list (same as "Needed in this zone")
    pub scope: u8,
    pub result: Option<Result<String, String>>,
}

fn base_key(n: &str) -> String {
    checklist::norm(&eql_quest_finder::base_name(n))
}

impl App {
    /// Quest items you still need: item -> first quest that needs it.
    fn needed_items(&self, scope: u8) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = Vec::new();
        let pick = |q: &quests::Quest| match scope {
            0 => self.is_tracked(&q.id),
            1 => {
                let (d, t) = self.qdata.counts(q, &self.cl_progress);
                (d > 0 && d < t) || self.is_tracked(&q.id)
            }
            _ => self.quest_in_scope(q),
        };
        for q in self.qdata.quests.iter().filter(|q| pick(q)) {
            for (si, s) in q.stages.iter().enumerate() {
                for (ti, st) in s.steps.iter().enumerate() {
                    let Some(item) = &st.item else { continue };
                    if st.kind != "collect" || self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) {
                        continue;
                    }
                    if !v.iter().any(|(i, _)| base_key(i) == base_key(item)) {
                        v.push((item.clone(), q.name.clone()));
                    }
                }
            }
        }
        v
    }

    /// Item IDs from your own /outputfile inventory files: exact name -> ids.
    fn inventory_ids(&self) -> HashMap<String, Vec<u32>> {
        let mut m: HashMap<String, Vec<u32>> = HashMap::new();
        let Some(dir) = game::find_eq_dir(&self.settings.eq_dir) else { return m };
        for f in game::find_inventory_files(&dir) {
            let Ok(t) = std::fs::read_to_string(&f) else { continue };
            for line in t.lines().skip(1) {
                let p: Vec<&str> = line.split('\t').collect();
                if p.len() < 3 {
                    continue;
                }
                if let Ok(id) = p[2].trim().parse::<u32>() {
                    if id > 0 {
                        let e = m.entry(p[1].trim().to_string()).or_default();
                        if !e.contains(&id) {
                            e.push(id);
                        }
                    }
                }
            }
        }
        m
    }

    pub(crate) fn lf_merge_plan(&self, scope: u8) -> Plan {
        let needed = self.needed_items(scope);
        let mut fixes = Vec::new();
        let mut have_line: HashSet<String> = HashSet::new();
        for e in &self.lf.entries {
            have_line.insert(base_key(&e.name));
            if let Some((_, q)) = needed.iter().find(|(i, _)| base_key(i) == base_key(&e.name)) {
                if lootfilter::Rule::from_id(e.filter).loses_item() {
                    fixes.push((e.clone(), q.clone(), true));
                }
            }
        }
        let inv = self.inventory_ids();
        let mut adds = Vec::new();
        let mut missing = Vec::new();
        for (item, q) in &needed {
            if have_line.contains(&base_key(item)) {
                continue; // already in your filter (and not set to lose it, or it's in the fixes)
            }
            let takp = self.qdata.item_ids.get(item).cloned().unwrap_or_default();
            let wiki_icon = self.qdata.wiki_icons.get(item).copied();
            let mut got = false;
            if let Some(ids) = inv.get(item) {
                for id in ids {
                    let icon = takp.iter().find(|(t, _)| t == id).map(|x| x.1).or(wiki_icon);
                    if let Some(icon) = icon {
                        adds.push((Entry { id: *id, filter: 3, icon, name: item.clone() }, "your inventory".into(), q.clone(), true));
                        got = true;
                    }
                }
            }
            if !got {
                for (id, icon) in &takp {
                    adds.push((Entry { id: *id, filter: 3, icon: *icon, name: item.clone() }, if takp.len() > 1 { format!("TAKP ({} items share this name)", takp.len()) } else { "TAKP".into() }, q.clone(), true));
                    got = true;
                }
            }
            if !got {
                missing.push(item.clone());
            }
        }
        Plan { fixes, adds, missing, target: 3, add_new: scope == 0, scope, result: None }
    }

    fn write_lf_merge(&self, plan: &Plan) -> Result<String, String> {
        let dir = game::find_eq_dir(&self.settings.eq_dir).ok_or("EverQuest Legends folder not set")?.join("userdata");
        let server = self.lf.path.as_deref().and_then(lootfilter::server_of).ok_or("Couldn't find your loot filter file (userdata\\LF_<name>_<server>.ini) to learn the server name")?;
        let mut lines: Vec<Entry> = Vec::new();
        for (e, _, on) in &plan.fixes {
            if *on {
                lines.push(Entry { filter: plan.target, ..e.clone() });
            }
        }
        if plan.add_new {
            for (e, _, _, on) in &plan.adds {
                if *on && !lines.iter().any(|l| l.id == e.id) {
                    lines.push(Entry { filter: plan.target, ..e.clone() });
                }
            }
        }
        if lines.is_empty() {
            return Err("Nothing selected".into());
        }
        let name = format!("LF_{}_{server}.ini", lootfilter::MERGE_NAME);
        std::fs::write(dir.join(&name), lootfilter::render(&lines)).map_err(|e| format!("Couldn't write {name}: {e}"))?;
        Ok(format!("Saved {name} with {} item line(s).", lines.len()))
    }

    pub(crate) fn open_lf_merge(&mut self) {
        if let Some(dir) = self.eq_dir() {
            self.lf_refresh(&dir, true);
        }
        let scope = if self.settings.tracked.is_empty() { 1 } else { 0 };
        self.lfm = Some(self.lf_merge_plan(scope));
    }

    pub(crate) fn ui_lf_merge(&mut self, ctx: &egui::Context) {
        let Some(mut plan) = self.lfm.take() else { return };
        let pal = self.pal;
        let mut open = true;
        let mut write = false;
        egui::Window::new(RichText::new("📋 Loot filter merge file").strong())
            .open(&mut open)
            .collapsible(false)
            .default_width(680.0)
            .min_height(520.0)
            .show(ctx, |ui| {
                ui.label("Makes a small loot filter file with only your quest items in it. In game you MERGE it into your filter - nothing else in your filter changes, and you don't have to log out.");
                ui.add_space(4.0);
                let mut rescope: Option<u8> = None;
                ui.horizontal(|ui| {
                    ui.label("Quest items for:");
                    for (v, l) in [(0u8, "★ tracked quests"), (1, "quests I've started"), (2, "everything on my list")] {
                        if ui.radio(plan.scope == v, l).clicked() && plan.scope != v {
                            rescope = Some(v);
                        }
                    }
                });
                if let Some(v) = rescope {
                    let t = plan.target;
                    plan = self.lf_merge_plan(v);
                    plan.target = t;
                }
                ui.horizontal(|ui| {
                    ui.label("Set them to:");
                    ui.radio_value(&mut plan.target, 3, "Keep (loot into bags)");
                    ui.radio_value(&mut plan.target, 1, "Loot & store (depot)");
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height((ctx.screen_rect().height() - 330.0).max(250.0)).show(ui, |ui| {
                    crate::heraldry::label(ui, RichText::new(format!("⚠ In your filter, set to sell or skip ({})", plan.fixes.len())).strong().color(pal.warn));
                    if plan.fixes.is_empty() {
                        ui.label(RichText::new("None - nothing you need is set to sell or skip.").small().color(pal.weak));
                    }
                    for (e, q, on) in plan.fixes.iter_mut() {
                        ui.horizontal_wrapped(|ui| {
                            self.item_icon(ui, &e.name, 18.0);
                            ui.checkbox(on, RichText::new(&e.name).color(pal.item));
                            ui.label(RichText::new(format!("{} -> {}", lootfilter::Rule::from_id(e.filter).label(), lootfilter::Rule::from_id(plan.target).label())).small().color(pal.amber));
                            ui.label(RichText::new(format!("ID {} · icon {} · {q}", e.id, e.icon)).small().color(pal.weak));
                        });
                    }
                    ui.add_space(6.0);
                    ui.checkbox(&mut plan.add_new, RichText::new(format!("Also add quest items that aren't in your filter yet ({})", plan.adds.len())).strong());
                    if plan.add_new {
                        for (e, src, q, on) in plan.adds.iter_mut() {
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(18.0);
                                self.item_icon(ui, &e.name, 18.0);
                                ui.checkbox(on, RichText::new(&e.name).color(pal.item));
                                ui.label(RichText::new(format!("ID {} · icon {} · from {src} · {q}", e.id, e.icon)).small().color(pal.weak));
                            });
                        }
                    }
                    if !plan.missing.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("Can't add ({}) - no item ID known yet (EQL-only items). Set these in game when one drops:", plan.missing.len())).small().strong().color(pal.weak));
                        ui.label(RichText::new(plan.missing.join(", ")).small().color(pal.weak));
                    }
                });
                ui.separator();
                let n = plan.fixes.iter().filter(|x| x.2).count() + if plan.add_new { plan.adds.iter().filter(|x| x.3).count() } else { 0 };
                ui.horizontal(|ui| {
                    if ui.add_enabled(n > 0, egui::Button::new(RichText::new(format!("💾 Create merge file ({n} lines)")).strong())).clicked() {
                        write = true;
                    }
                    if crate::heraldry::Icon::Rebirth.button(ui, "Reload").on_hover_text("Re-read your loot filter (after merging in game)").clicked() {
                        if let Some(dir) = self.eq_dir() {
                            self.lf_refresh(&dir, true);
                        }
                        let (keep_target, sc) = (plan.target, plan.scope);
                        plan = self.lf_merge_plan(sc);
                        plan.target = keep_target;
                    }
                });
                if let Some(r) = &plan.result {
                    match r {
                        Ok(msg) => {
                            crate::heraldry::label(ui, RichText::new(format!("✔ {msg}")).strong().color(pal.good));
                            ui.label(RichText::new("Now in game:").strong());
                            ui.label("1. Open Advanced Loot (/advloot) and click Edit Filters");
                            ui.label(format!("2. Click Merge/Replace and pick \"{}\"", lootfilter::MERGE_NAME));
                            ui.label("3. Choose MERGE (not Replace) - your other filter settings stay as they are");
                            ui.label(RichText::new("The game saves your filter when you change it or camp; the warnings here clear once it does.").small().color(pal.weak));
                        }
                        Err(e) => {
                            ui.label(RichText::new(format!("✖ {e}")).color(pal.warn));
                        }
                    }
                }
            });
        if write {
            plan.result = Some(self.write_lf_merge(&plan));
        }
        if open {
            self.lfm = Some(plan);
        }
    }
}
