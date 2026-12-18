//! The Settings page: folders, alerts and sounds, quest data and checks.

use super::*;

impl App {
    /// Log & settings page: folders, alerts, display, data, and the reader's activity log.
    pub(crate) fn ui_settings(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let ctx = ui.ctx().clone();
        let full_w = ui.available_width();
        let col_w = (full_w - 20.0).max(320.0);
        // sections, one at a time
        ui.horizontal_wrapped(|ui| {
            for (i, (label, tip)) in SETTINGS_SECTIONS.iter().enumerate() {
                if ui.selectable_label(self.set_sec == i, RichText::new(*label).strong()).on_hover_text(*tip).clicked() {
                    self.set_sec = i;
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().id_salt("settings").auto_shrink([false; 2]).show(ui, |ui| {
            ui.vertical(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    if self.set_sec == 4 {
                        group_box(ui, &pal, "Look, feel and help", pal.violet, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let mut restyle = false;
                                if ui.checkbox(&mut self.settings.high_contrast, "High contrast (black background, brighter colours)").changed() {
                                    restyle = true;
                                }
                                if ui.checkbox(&mut self.settings.night_mode, "Night mode (dim)").on_hover_text("Also the 🌙 button at the top").changed() {
                                    restyle = true;
                                }
                                if restyle {
                                    self.save_settings();
                                    let ctx = ui.ctx().clone();
                                    self.restyle(&ctx);
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Text size:");
                                let mut pct = (self.settings.text_scale * 100.0).round();
                                if ui.add(egui::Slider::new(&mut pct, 60.0..=250.0).suffix("%").step_by(10.0)).changed() {
                                    self.settings.text_scale = pct / 100.0;
                                    self.save_settings();
                                }
                                ui.label(RichText::new("(also Ctrl + / Ctrl -)").small().color(pal.weak));
                            });
                            ui.horizontal_wrapped(|ui| {
                                if ui.checkbox(&mut self.settings.plain_steps, "👉 Plain-English \"what to do\" under each quest step").changed() {
                                    self.save_settings();
                                }
                                if ui.checkbox(&mut self.settings.auto_steps, "Tick talk / hand-in steps when the NPC speaks to you").on_hover_text("Read from your log - only quests you've started or track").changed() {
                                    self.save_settings();
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                if ui.checkbox(&mut self.settings.tray, "Minimise to the tray (icon by the clock)").on_hover_text("Click the tray icon to bring the window back; right-click it for Exit").changed() {
                                    self.save_settings();
                                }
                                if ui.checkbox(&mut self.settings.popup, "Windows notifications when you're in game").on_hover_text("Quest items, steps done, level-ups, raid resets - only while this window isn't in front").changed() {
                                    self.save_settings();
                                }
                                if ui.button("❓ Help & glossary").clicked() {
                                    self.help_open = true;
                                }
                            });
                        });
                    }
                    ui.add_space(6.0);
                    if self.set_sec == 0 {
                        group_box(ui, &pal, "Setup checklist", pal.good, |ui| {
                            self.ui_setup_list(ui);
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut self.settings.auto_watch, "Start watching my log when the app opens").changed() {
                                    self.save_settings();
                                }
                                if ui.checkbox(&mut self.settings.tips, "Tip line on each screen").changed() {
                                    self.save_settings();
                                }
                                if ui.checkbox(&mut self.settings.show_icons, "Show item pictures").on_hover_text("Item pictures are built into the program (from Allakhazam); any missing one is downloaded once and kept next to the program").changed() {
                                    self.save_settings();
                                }
                            });
                        });
                    }
                    ui.add_space(6.0);
                    if self.set_sec == 3 {
                        self.ui_quest_data(ui, &pal);
                    }
                    if self.set_sec == 5 || self.set_sec == 0 {
                        self.ui_log_archive(ui, &pal);
                        ui.add_space(6.0);
                    }
                    if self.set_sec == 3 {
                        self.ui_updates(ui, &pal);
                        ui.add_space(6.0);
                        self.ui_backups(ui, &pal);
                        ui.add_space(6.0);
                    }
                    if self.set_sec == 4 || self.set_sec == 1 {
                        self.ui_share(ui, &pal);
                        ui.add_space(6.0);
                    }
                    ui.add_space(6.0);
                    if self.set_sec == 0 {
                        group_box(ui, &pal, "Game folders", pal.item, |ui| {
                            egui::Grid::new("folders").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                                ui.label("EverQuest Legends folder");
                                if ui.add_sized([col_w - 280.0, 22.0], egui::TextEdit::singleline(&mut self.settings.eq_dir).hint_text("folder that contains eqclient.ini")).lost_focus() {
                                    self.save_settings();
                                }
                                #[cfg(windows)]
                                if ui.button("Browse...").clicked() {
                                    if let Some(d) = rfd::FileDialog::new().set_title("Choose your EverQuest Legends folder").pick_folder() {
                                        self.settings.eq_dir = d.display().to_string();
                                        self.save_settings();
                                    }
                                }
                                #[cfg(not(windows))]
                                ui.label("");
                                ui.end_row();
                                ui.label("Logs folder");
                                let hint = match game::find_eq_dir(&self.settings.eq_dir) {
                                    Some(d) => format!("blank = {}", d.join("Logs").display()),
                                    None => "folder with eqlog_<Name>_<server>.txt".to_string(),
                                };
                                if ui
                                    .add_sized([col_w - 280.0, 22.0], egui::TextEdit::singleline(&mut self.settings.log_dir).hint_text(hint))
                                    .on_hover_text("Only needed if your logs aren't in the Logs folder inside your EverQuest Legends folder")
                                    .lost_focus()
                                {
                                    self.save_settings();
                                }
                                #[cfg(windows)]
                                if ui.button("Browse...").clicked() {
                                    if let Some(d) = rfd::FileDialog::new().set_title("Choose the folder with your eqlog_ files").pick_folder() {
                                        self.settings.log_dir = d.display().to_string();
                                        self.save_settings();
                                    }
                                }
                                #[cfg(not(windows))]
                                ui.label("");
                                ui.end_row();
                                ui.label("Character");
                                if ui.add_sized([180.0, 22.0], egui::TextEdit::singleline(&mut self.settings.character).hint_text("blank = all / newest")).lost_focus() {
                                    self.save_settings();
                                }
                                ui.label("");
                                ui.end_row();
                            });
                            ui.add_space(4.0);
                            let files = [
                                ("Inventory", "/outputfile inventory", game::find_eq_dir(&self.settings.eq_dir).map(|d| !game::find_inventory_files(&d).is_empty()).unwrap_or(false)),
                                ("Factions", "/outputfile faction", !self.fac_list.is_empty()),
                                ("Loot filter", "set in the loot window", self.lf.path.is_some()),
                            ];
                            ui.horizontal_wrapped(|ui| {
                                for (what, how, ok) in files {
                                    let (icon, col) = if ok { ("✔", pal.good) } else { ("✖", pal.weak) };
                                    ui.label(RichText::new(format!("{icon} {what}")).color(col)).on_hover_text(format!("Comes from: {how}"));
                                }
                            });
                        });
                    }
                    if self.set_sec == 1 {
                        group_box(ui, &pal, "🔊 Sounds - each kind on/off with its own volume", pal.violet, |ui| {
                            self.ui_sounds(ui, pal);
                        });
                    }
                    ui.add_space(6.0);
                    if self.set_sec == 1 {
                        group_box(ui, &pal, "Loot alerts", pal.amber, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if ui.checkbox(&mut self.settings.popup, "Pop-up notification").changed() {
                                    self.save_settings();
                                }
                                ui.label("Sound:");
                                let before = self.settings.sound;
                                egui::ComboBox::from_id_salt("sound").selected_text(self.settings.sound.label()).width(120.0).show_ui(ui, |ui| {
                                    for snd in [Sound::SoftChime, Sound::WindowsDing, Sound::None] {
                                        ui.selectable_value(&mut self.settings.sound, snd, snd.label());
                                    }
                                });
                                if self.settings.sound != before {
                                    self.sound("loot");
                                    self.save_settings();
                                }
                                if ui.button("Test alert").clicked() {
                                    let sample = LookupResult {
                                        item: "Gnoll Fang".into(),
                                        quest_item: true,
                                        quests: vec![eql_quest_finder::Quest {
                                            title: "Gnoll Bounty".into(),
                                            url: String::new(),
                                            role: eql_quest_finder::Role::TurnIn,
                                            giver: "Lysbith McNaff".into(),
                                            zone: "Halas".into(),
                                            level: "1".into(),
                                        }],
                                        ..Default::default()
                                    };
                                    self.alert(&sample);
                                }
                            });
                            if ui
                                .checkbox(&mut self.settings.silent_storage, "No sound for loot sent straight to storage (depot, hoard...)")
                                .on_hover_text("You still get the overlay card and the Recently looted line")
                                .changed()
                            {
                                self.save_settings();
                            }
                            if ui.checkbox(&mut self.settings.alert_repeats, "Alert on repeat drops").on_hover_text("Off: only the first time you ever loot an item").changed() {
                                self.save_settings();
                            }
                            if ui.checkbox(&mut self.settings.mute_sold, "Turn alerts off for quest items I sell").changed() {
                                self.save_settings();
                            }
                            if ui.checkbox(&mut self.settings.log_all_loot, "Also list non-quest loot under Recently looted").changed() {
                                self.save_settings();
                            }
                            ui.horizontal(|ui| {
                                ui.label(format!("{} item(s) have alerts off", self.settings.ignored.len()));
                                if ui.small_button("Show list").clicked() {
                                    self.show_ignored = true;
                                }
                            });
                        });
                    }
                    if self.set_sec == 2 {
                        group_box(ui, &pal, "Overlay & problem alerts", pal.reward, |ui| {
                            self.ui_overlay_settings(ui, pal);
                        });
                    }
                    if self.set_sec == 4 {
                        group_box(ui, &pal, "Display", pal.violet, |ui| {
                            ui.horizontal(|ui| {
                                self.ui_text_size(ui, pal);
                            });
                            let label = if self.settings.night_mode { "☀ Switch to color mode" } else { "🌙 Switch to night mode" };
                            if ui.button(label).clicked() {
                                self.settings.night_mode = !self.settings.night_mode;
                                self.restyle(&ctx);
                                self.save_settings();
                            }
                        });
                    }
                    if self.set_sec == 3 {
                        group_box(ui, &pal, "Quest data", pal.teal, |ui| {
                            let mut use_zam = !self.settings.skip_zam;
                            if ui.checkbox(&mut use_zam, "Use Allakhazam when eqlwiki has nothing").changed() {
                                self.settings.skip_zam = !use_zam;
                                self.engine.use_zam.store(use_zam, Ordering::Relaxed);
                                self.save_settings();
                            }
                            if ui.button("Refresh wiki data").on_hover_text("Forget cached lookups and fetch fresh data next time").clicked() {
                                self.engine.cache.clear();
                                {
                                    let mut h = self.history.lock().unwrap_or_else(|e| e.into_inner());
                                    h.refresh_before = history::now_secs();
                                    h.save();
                                }
                                self.status = "Cache cleared - next scan fetches fresh data.".into();
                            }
                            ui.label(RichText::new("Sources, in order: eqlwiki.com (EQL) -> Allakhazam (live EQ, Cabilis class quests only).").small().color(pal.weak));
                        });
                    }
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    if self.set_sec == 5 {
                        group_box(ui, &pal, "Game commands", pal.amber, |ui| {
                            ui.label(RichText::new("Click to copy, then paste into the game's chat box with Ctrl+V and press Enter.").small().color(pal.weak));
                            let mut picked: Option<&str> = None;
                            egui::Grid::new("cmds").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                                for (cmd, tip) in GAME_CMDS {
                                    if cmd_button(ui, &pal, cmd) {
                                        picked = Some(cmd);
                                    }
                                    ui.label(RichText::new(*tip).small());
                                    ui.end_row();
                                }
                            });
                            if let Some(c) = picked {
                                self.copy_command(&ctx, c);
                            }
                        });
                    }
                    if self.set_sec == 5 {
                        group_box(ui, &pal, "Log reader activity", pal.accent, |ui| {
                            ui.horizontal(|ui| {
                                let (t, c) = if self.watching.is_some() { ("Watching your log", pal.good) } else { ("Not watching", pal.weak) };
                                ui.label(RichText::new(t).strong().color(c));
                                if let Some(z) = &self.current_zone {
                                    ui.label(RichText::new(format!("📍 {z}")).color(pal.reward));
                                }
                            });
                            egui::ScrollArea::vertical().id_salt("activity").stick_to_bottom(true).max_height(520.0).auto_shrink([false, true]).show(ui, |ui| {
                                let mut any = false;
                                for (t, line) in &self.feed {
                                    if let FeedLine::Dim(s) = line {
                                        any = true;
                                        ui.label(RichText::new(format!("{t}  {s}")).small().color(pal.weak));
                                    }
                                }
                                if !any {
                                    ui.label(RichText::new("Nothing yet - start watching the log (top right).").weak());
                                }
                            });
                        });
                    }
                });
            });
        });
    }

    pub(crate) fn ui_sounds(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let mut changed = false;
        let mut test: Option<&str> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("🔊 Master volume").strong());
            changed |= ui.add(egui::Slider::new(&mut self.settings.master_volume, 0.0..=2.0).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))).changed();
            if self.settings.sound == Sound::WindowsDing {
                ui.label(RichText::new("(Windows sounds play at Windows' volume - pick Soft chime to set volumes here)").small().color(pal.amber));
            }
        });
        egui::Grid::new("sound_kinds").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
            for (id, label, _) in SOUND_KINDS {
                let mut cfg = self.settings.sounds.get(id).copied().unwrap_or((id != "info", 1.0));
                let a = ui.checkbox(&mut cfg.0, label).changed();
                let b = ui.add_enabled(cfg.0, egui::Slider::new(&mut cfg.1, 0.0..=2.0).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0))).changed();
                if ui.small_button("▶ test").clicked() {
                    test = Some(id);
                }
                if a || b {
                    self.settings.sounds.insert(id.to_string(), cfg);
                    changed = true;
                }
                ui.end_row();
            }
        });
        if changed {
            self.save_settings();
        }
        if let Some(t) = test {
            // test even when that kind is off, so you can hear it
            let vol = self.settings.sounds.get(t).map(|c| c.1).unwrap_or(1.0) * self.settings.master_volume;
            alert::play_at(self.settings.sound, SOUND_KINDS.iter().find(|k| k.0 == t).map(|k| k.2).unwrap_or(false), vol.max(0.05));
        }
    }

    pub(crate) fn ui_quest_data(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        group_box(ui, pal, "Quest data", pal.violet, |ui| {
            match quests::override_age() {
                Some(t) => {
                    let secs = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
                    ui.label(RichText::new(format!("Using fresh data from eqlwiki, updated {}.", ago(secs))).color(pal.good));
                }
                None => {
                    ui.label(RichText::new("Using the data built into this version.").color(pal.weak));
                }
            }
            ui.label(RichText::new("Update pulls every quest page fresh from the EQL wiki and rebuilds the steps (~30 s). Your check marks are kept.").small().color(pal.weak));
            let mut ch = false;
            ch |= ui.checkbox(&mut self.settings.wiki_auto, "Update automatically when someone edits or adds a wiki page my quests use").on_hover_text("Checks the wiki's recent changes every 20 minutes - only rebuilds when something relevant changed").changed();
            ui.horizontal_wrapped(|ui| {
                if self.settings.wiki_auto {
                    let next = self.wiki_next.map(|t| t.saturating_duration_since(Instant::now()).as_secs() / 60).unwrap_or(0);
                    let last = if self.settings.wiki_checked > 0 { format!("last checked {}", ago(self.settings.wiki_checked)) } else { "not checked yet".into() };
                    ui.label(RichText::new(format!("   EQL wiki (quests + achievements) and EQProgression: {last}, next in {next} min")).small().color(pal.weak));
                }
                if self.wiki_busy {
                    ui.spinner();
                } else if ui.small_button("🔄 Check now").on_hover_text("Ask the EQL wiki and EQProgression what changed").clicked() {
                    self.check_sources_now();
                }
            });
            if !self.settings.eqp_seen.is_empty() {
                egui::CollapsingHeader::new(RichText::new(format!("🐸 EQProgression guides updated lately ({})", self.settings.eqp_seen.len())).small()).id_salt("eqp_seen").show(ui, |ui| {
                    for (t, l, m) in self.settings.eqp_seen.clone() {
                        ui.horizontal_wrapped(|ui| {
                            crate::sources::link_to(ui, RichText::new(&t).small(), &l);
                            ui.label(RichText::new(m.replace('T', " ")).small().color(pal.weak));
                        });
                    }
                });
            }
            ch |= ui.checkbox(&mut self.settings.auto_scan, "Read new /outputfile inventory and faction files by myself").on_hover_text("As soon as the log says 'Outputfile Complete', or the file appears").changed();
            if ch {
                self.save_settings();
            }
            ui.horizontal(|ui| {
                if self.qd_busy {
                    ui.spinner();
                    ui.label(&self.status);
                } else if ui.button(RichText::new("📥 Update quest data now").strong()).clicked() {
                    self.start_quest_update(ui.ctx());
                }
                if quests::override_age().is_some() && !self.qd_busy && ui.button("Go back to built-in data").clicked() {
                    let _ = std::fs::remove_file(quests::override_path());
                    self.qdata = quests::load();
                    self.cl_progress.rekey(&self.qdata);
                    self.entries = checklist::entries();
                    checklist::add_known_ways(&mut self.entries, &self.qdata);
                    self.name_ix = std::cell::OnceCell::new();
                    self.refresh_checklist(false);
                    self.qd_log = vec!["Back to the built-in quest data.".into()];
                }
            });
            if !self.qd_log.is_empty() {
                egui::CollapsingHeader::new(RichText::new("Last update log").small()).id_salt("qd_log").show(ui, |ui| {
                    for l in &self.qd_log {
                        ui.label(RichText::new(l).small().monospace());
                    }
                });
            }
        });
    }

    /// Quest-level cross-check summary, with every disagreement listed.
    pub(crate) fn ui_quest_checks(&self, ui: &mut egui::Ui, pal: &Palette, q: &quests::Quest) {
        use quests::Agree;
        if let Some((n, lines)) = quests::looks_thin(q) {
            egui::Frame::none().fill(pal.amber.linear_multiply(0.12)).rounding(6.0).inner_margin(6.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("⚠ This quest may be incomplete: {n} steps here, but its wiki checklist has {lines}.")).strong().color(pal.amber));
                    if ui.small_button("Open the wiki page").clicked() {
                        let _ = open::that(&q.url);
                    }
                    ui.label(RichText::new("Settings > Update quest data pulls the latest version.").small().color(pal.weak));
                });
            });
        }
        let [yes, differ, wiki, other] = quests::check_counts(&self.qdata, q);
        if yes + differ + wiki + other == 0 {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Cross-checked with TAKP:").small().strong());
            ui.label(RichText::new(format!("✔ {yes} agree")).small().color(pal.good)).on_hover_text("EQL wiki and TAKP name the same zone, mobs or spot");
            if differ > 0 {
                ui.label(RichText::new(format!("⚠ {differ} differ")).small().strong().color(pal.amber)).on_hover_text("They disagree - listed below. The EQL wiki is used, since EQL changed some zones and drops");
            }
            ui.label(RichText::new(format!("📖 {wiki} EQL wiki only")).small().color(pal.weak)).on_hover_text("Not in classic EverQuest - EQL added it, so only the EQL wiki covers it");
            if other > 0 {
                ui.label(RichText::new(format!("⚒ {other} TAKP only")).small().color(pal.amber)).on_hover_text("The EQL wiki doesn't say; the TAKP (classic) answer is shown");
            }
            if q.kind == "epic" {
                ui.label(RichText::new("(EQL reworked the epics - some differences are expected)").small().color(pal.weak));
            }
        });
        if differ + other == 0 {
            return;
        }
        egui::CollapsingHeader::new(RichText::new(format!("Where the sources disagree ({})", differ + other)).small().color(pal.amber))
            .id_salt(("xcheck", &q.id))
            .default_open(false)
            .show(ui, |ui| {
                for (si, s) in q.stages.iter().enumerate() {
                    for (ti, st) in s.steps.iter().enumerate() {
                        for c in self.qdata.checks.get(&quests::step_id(&q.id, si, ti)).into_iter().flatten() {
                            if !matches!(c.agree, Agree::Differ | Agree::OtherOnly) {
                                continue;
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(if c.agree == Agree::Differ { "⚠" } else { "⚒" }).color(pal.amber));
                                ui.label(RichText::new(format!("{} ·", s.name)).small().strong());
                                self.linked_text(ui, &st.text.replace('→', "->"), |x| RichText::new(x).small().strong(), pal.teal);
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(20.0);
                                let weak = pal.weak;
                                self.linked_text(ui, &c.text, |x| RichText::new(x).small().color(weak), pal.teal);
                            });
                        }
                    }
                }
            });
    }
}
