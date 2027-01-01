//! Character > Factions.

use super::*;

impl App {
    pub(crate) fn ui_factions(&mut self, ui: &mut egui::Ui, pal: Palette) {
        // ----- header
        ui.horizontal_wrapped(|ui| {
            let chars: Vec<String> = {
                let mut v: Vec<String> = self.fac_files.iter().map(|f| f.character.clone()).collect();
                v.dedup();
                v
            };
            let cur = self.fac_loaded.as_ref().and_then(|(p, _)| self.fac_files.iter().find(|f| &f.path == p)).map(|f| f.character.clone()).unwrap_or_default();
            if chars.len() > 1 {
                ui.label("Character:");
                egui::ComboBox::from_id_salt("fac_char").selected_text(&cur).show_ui(ui, |ui| {
                    for c in &chars {
                        if ui.selectable_label(*c == cur, c).clicked() {
                            self.settings.fac_char = c.clone();
                            self.save_settings();
                            self.fac_loaded = None;
                            self.fac_live.clear();
                        }
                    }
                });
            } else if !cur.is_empty() {
                ui.label(RichText::new(&cur).strong().color(pal.item));
            }
            if let Some((p, secs)) = &self.fac_loaded {
                let ago = factions::secs(SystemTime::now()).saturating_sub(*secs);
                let ago = if ago < 120 { format!("{ago} s ago") } else if ago < 7200 { format!("{} min ago", ago / 60) } else if ago < 172800 { format!("{} h ago", ago / 3600) } else { format!("{} days ago", ago / 86400) };
                ui.label(RichText::new(format!("{}  ·  exported {ago}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())).small().color(pal.weak));
            }
            if cmd_button(ui, &pal, "/outputfile faction") {
                let ctx = ui.ctx().clone();
                self.copy_command(&ctx, "/outputfile faction");
            }
            if crate::heraldry::Icon::Rebirth.button(ui, "Reload").clicked() {
                self.fac_refresh(true);
            }
            ui.label(RichText::new("Type /outputfile faction in game and this tab updates by itself. While watching loot, faction hits from the log show live.").small().color(pal.weak));
        });
        if self.fac_list.is_empty() {
            ui.add_space(20.0);
            ui.label(RichText::new("No faction export found yet.").size(16.0).color(pal.amber));
            ui.label("In game, type  /outputfile faction  - it writes <Name>_<server>-...Factions.txt into your EverQuest Legends folder, and it will show up here.");
            return;
        }
        let snap = self.fac_loaded.as_ref().and_then(|(p, _)| self.fac_files.iter().find(|f| &f.path == p)).and_then(|f| self.fac_store.get(&f.character)).cloned().unwrap_or_default();
        let by_name: HashMap<&str, &factions::Faction> = self.fac_list.iter().map(|f| (f.name.as_str(), f)).collect();

        // ----- Iksar cards
        ui.add_space(4.0);
        ui.label(RichText::new("IKSAR GUILDS & KUNARK").strong().color(pal.reward));
        egui::Grid::new("fac_iksar").num_columns(6).spacing([14.0, 5.0]).striped(true).show(ui, |ui| {
            for (name, why) in factions::IKSAR {
                let Some(f) = by_name.get(name) else { continue };
                let mut needs: Vec<String> = Vec::new();
                for q in &self.qdata.quests {
                    for s in &q.stages {
                        for r in &s.factions {
                            if r.faction.to_lowercase().replace('`', "'") == name.to_lowercase().replace('`', "'") {
                                let ok = self.req_status(r).0 == Some(true);
                                let what = if matches!(s.name.as_str(), "Walkthrough" | "Steps" | "Checklist" | "Quest") { q.name.clone() } else { s.name.clone() };
                                needs.push(format!("{} {} ({}{})", if ok { "✔" } else { "⚠" }, what, if r.high { "high " } else { "" }, r.con));
                            }
                        }
                    }
                }
                let why = if needs.is_empty() { why.to_string() } else { format!("{why} · needed for: {}", needs.join(", ")) };
                self.fac_row(ui, &pal, f, &snap, Some(&why));
            }
        });
        ui.separator();

        // ----- full list
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("ALL FACTIONS").strong().color(pal.orange));
            ui.add(egui::TextEdit::singleline(&mut self.fac_search).hint_text("search factions...").desired_width(200.0));
            if ui.checkbox(&mut self.settings.fac_hide_zero, "Hide untouched (0)").changed() {
                self.save_settings();
            }
            ui.label("Sort:");
            let names = ["Name", "Best first", "Worst first", "Changed since last export"];
            egui::ComboBox::from_id_salt("fac_sort").selected_text(names[self.settings.fac_sort as usize % 4]).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    if ui.selectable_value(&mut self.settings.fac_sort, i as u8, *n).changed() {
                        self.save_settings();
                    }
                }
            });
            let ally = self.fac_list.iter().filter(|f| factions::con(f.value).1 == 8).count();
            let kos = self.fac_list.iter().filter(|f| factions::con(f.value).1 <= 1).count();
            ui.label(RichText::new(format!("{ally} ally"), ).color(pal.good));
            ui.label(RichText::new(format!("{kos} threatening or worse (likely KOS)")).color(pal.warn));
        });
        let needle = self.fac_search.trim().to_lowercase();
        let mut rows: Vec<&factions::Faction> = self
            .fac_list
            .iter()
            .filter(|f| !f.name.starts_with("Faction") || f.value != 0)
            .filter(|f| !self.settings.fac_hide_zero || f.value != 0 || self.fac_live.contains_key(&f.name) || !needle.is_empty())
            .filter(|f| needle.is_empty() || f.name.to_lowercase().contains(&needle))
            .collect();
        let chg = |f: &factions::Faction| snap.prev.get(&f.name).map(|p| (f.value - p).abs()).unwrap_or(0) + self.fac_live.get(&f.name).map(|l| l.0.abs() + 1).unwrap_or(0);
        match self.settings.fac_sort {
            1 => rows.sort_by(|a, b| b.value.cmp(&a.value).then(a.name.cmp(&b.name))),
            2 => rows.sort_by(|a, b| a.value.cmp(&b.value).then(a.name.cmp(&b.name))),
            3 => rows.sort_by(|a, b| chg(b).cmp(&chg(a)).then(a.name.cmp(&b.name))),
            _ => rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        }
        let rows: Vec<factions::Faction> = rows.into_iter().cloned().collect();
        egui::ScrollArea::vertical().id_salt("fac_all").auto_shrink([false; 2]).show(ui, |ui| {
            egui::Grid::new("fac_grid").num_columns(6).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
                for h in ["Faction", "Standing", "", "Value", "Next level", "Change"] {
                    ui.label(RichText::new(h).small().strong().color(pal.weak));
                }
                ui.end_row();
                for f in &rows {
                    self.fac_row(ui, &pal, f, &snap, None);
                }
            });
            if rows.is_empty() {
                ui.label(RichText::new("Nothing matches.").color(pal.weak));
            }
        });
    }

    pub(crate) fn fac_row(&self, ui: &mut egui::Ui, pal: &Palette, f: &factions::Faction, snap: &factions::Snap, why: Option<&str>) {
        let live = self.fac_live.get(&f.name);
        let now = f.value + live.map(|l| l.0).unwrap_or(0);
        let now = if live.and_then(|l| l.3) == Some(true) { f.max() } else { now }.clamp(-2000, f.max().max(2000));
        let (con, lvl) = factions::con(now);
        let col = self.con_color(lvl, pal);
        let r = ui.label(RichText::new(&f.name).strong().color(if why.is_some() { pal.item } else { ui.visuals().text_color() }));
        if let Some(w) = why {
            r.on_hover_text(w);
        }
        ui.label(RichText::new(con).strong().color(col));
        Self::fac_bar(ui, now, col, pal);
        ui.label(RichText::new(format!("{now:+}")).monospace().color(col)).on_hover_text(format!("max {} · {} to go", f.max(), (f.max() - now).max(0)));
        match factions::to_next(now) {
            Some((n, name)) => ui.label(RichText::new(format!("{n} to {name}")).small().color(pal.weak)),
            None if now >= f.max() => ui.label(RichText::new("maxed").small().color(pal.good)),
            None => ui.label(RichText::new(format!("{} to max", f.max() - now)).small().color(pal.weak)),
        };
        ui.horizontal(|ui| {
            if let Some(p) = snap.prev.get(&f.name) {
                let d = f.value - p;
                if d != 0 {
                    ui.label(RichText::new(format!("{d:+} since last export")).small().color(if d > 0 { pal.good } else { pal.warn }));
                }
            }
            if let Some((sum, b, w, cap)) = live {
                let mut t = Vec::new();
                if *sum != 0 {
                    t.push(format!("{sum:+}"));
                }
                if *b > 0 {
                    t.push(format!("{b}x up"));
                }
                if *w > 0 {
                    t.push(format!("{w}x down"));
                }
                if *cap == Some(true) {
                    t.push("capped".into());
                }
                if *cap == Some(false) {
                    t.push("bottomed out".into());
                }
                ui.label(RichText::new(format!("live: {}", t.join(", "))).small().color(if *sum >= 0 && *w == 0 { pal.good } else { pal.amber }));
            }
            if let Some(w) = why {
                ui.label(RichText::new(w).small().color(pal.weak));
            }
        });
        ui.end_row();
    }

    /// Look for a new `/outputfile faction` export (cheap: one directory listing).
    pub(crate) fn fac_refresh(&mut self, force: bool) {
        self.fac_checked = Some(Instant::now());
        let Some(dir) = game::find_eq_dir(&self.settings.eq_dir) else { return };
        self.lf_refresh(&dir, force);
        self.check_inventory_file(&dir);
        self.ach_refresh(false);
        self.fac_files = factions::find_files(&dir);
        let want = if !self.settings.fac_char.is_empty() { self.settings.fac_char.clone() } else { self.settings.character.clone() };
        let pick = self
            .fac_files
            .iter()
            .find(|f| !want.is_empty() && f.character.eq_ignore_ascii_case(&want))
            .or_else(|| self.fac_files.first())
            .cloned();
        let Some(f) = pick else { return };
        let secs = factions::secs(f.modified);
        if !force && self.fac_loaded.as_ref() == Some(&(f.path.clone(), secs)) {
            return;
        }
        let Ok(bytes) = std::fs::read(&f.path) else { return };
        let list = factions::parse(&String::from_utf8_lossy(&bytes));
        if list.is_empty() {
            return;
        }
        let first = self.fac_loaded.is_none();
        let newer = self.fac_store.observe(&f.character, secs, &list);
        if newer {
            self.fac_store.save();
            // the new export already includes everything the log told us so far
            self.fac_live.clear();
            if !first {
                self.feed_dim(&format!("Factions updated from {}", f.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
            }
        }
        self.fac_list = list;
        self.fac_loaded = Some((f.path.clone(), secs));
    }
}
