//! The Settings page: folders, alerts and sounds, quest data and checks.

use super::*;

impl App {
    /// Log & settings page: folders, alerts, display, data, and the reader's activity log.
    pub(crate) fn ui_settings(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let ctx = ui.ctx().clone();
        let full_w = ui.available_width();
        let col_w = (full_w - 20.0).max(320.0);
        // which part: picked in the sub-tab row above
        ui.label(RichText::new(SETTINGS_SECTIONS.get(self.set_sec).map(|s| s.1).unwrap_or("")).small().color(pal.weak));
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
                                if ui.checkbox(&mut self.settings.popup, "Show alerts on the overlay (the last 3)").on_hover_text("Quest items, steps done, level-ups, raid resets, timers - the newest three show on the in-game overlay").changed() {
                                    self.save_settings();
                                }
                                if crate::heraldry::button(ui, "❓ Help & glossary").clicked() {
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
                        self.ui_offline(ui, &pal);
                        ui.add_space(6.0);
                        self.ui_wiki_sign(ui, &pal);
                        ui.add_space(6.0);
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
                                if ui.checkbox(&mut self.settings.popup, "Show on the overlay").changed() {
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
                                    crate::heraldry::label(ui, RichText::new(format!("📍 {z}")).color(pal.reward));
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
            crate::heraldry::label(ui, RichText::new("🔊 Master volume").strong());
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
            ch |= ui.checkbox(&mut self.settings.wiki_auto, "Update automatically when someone edits or adds a wiki page my quests use").on_hover_text("Checks the wiki's recent changes once a day - only rebuilds when something relevant changed").changed();
            ui.horizontal_wrapped(|ui| {
                if self.settings.wiki_auto {
                    let next = lockouts::dur(wiki_watch::next_in(self.settings.wiki_asked, history::now_secs()));
                    let last = if self.settings.wiki_checked > 0 { format!("last checked {}", ago(self.settings.wiki_checked)) } else { "not checked yet".into() };
                    ui.label(RichText::new(format!("   EQL wiki (quests + achievements) and EQProgression: {last}, next in {next}")).small().color(pal.weak));
                }
                if self.wiki_busy {
                    ui.spinner();
                } else if ui.add_enabled(!self.settings.offline, egui::Button::new("🔄 Check now").small()).on_hover_text("Ask the EQL wiki and EQProgression what changed").on_disabled_hover_text("Offline Only Mode is on").clicked() {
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
                } else if ui.add_enabled(!self.settings.offline, egui::Button::new(RichText::new("📥 Update quest data now").strong())).on_disabled_hover_text("Offline Only Mode is on - turn it off above to update").clicked() {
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
            ui.horizontal_wrapped(|ui| {
                if ui.button("🐞 Report a problem").on_hover_text("Opens a new GitHub issue with your app version and recent errors filled in - you can edit it all before sending").clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(errlog::report_url()));
                }
                let n = self.memo("errlog_n", 5000, |_| errlog::tail(500).len());
                if n > 0 && ui.small_button(format!("📄 Error log ({n} lines)")).on_hover_text(errlog::path().display().to_string()).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("file:///{}", errlog::path().display().to_string().replace('\\', "/"))));
                }
            });
            let hist = self.memo("qchanges", 2000, |_| questdiff::load());
            if !hist.is_empty() {
                egui::CollapsingHeader::new(RichText::new(format!("📜 Quest changes ({} update(s))", hist.len())).small()).id_salt("qchanges").show(ui, |ui| {
                    for (i, u) in hist.iter().enumerate() {
                        let when = history::fmt_local(u.t, crate::local_offset_secs());
                        let head = format!("{when} - {}", u.lines.first().cloned().unwrap_or_default());
                        egui::CollapsingHeader::new(RichText::new(head).small()).id_salt(("qch", i)).default_open(i == 0).show(ui, |ui| {
                            for l in u.lines.iter().skip(1) {
                                let col = if l.starts_with('+') { pal.good } else if l.starts_with('-') { pal.warn } else { ui.visuals().text_color() };
                                ui.label(RichText::new(l).small().color(col));
                            }
                        });
                    }
                });
            }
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
                    crate::heraldry::label(ui, RichText::new(format!("⚠ This quest may be incomplete: {n} steps here, but its wiki checklist has {lines}.")).strong().color(pal.amber));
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
        // one line: how the steps compare with TAKP (classic EverQuest); click it for the disagreements
        let mut head = format!("Sources: ✔ {yes} agree with TAKP");
        if differ > 0 {
            head.push_str(&format!(" · ⚠ {differ} differ"));
        }
        head.push_str(&format!(" · 📖 {wiki} EQL wiki only"));
        if other > 0 {
            head.push_str(&format!(" · ⚒ {other} TAKP only"));
        }
        if differ + other == 0 {
            ui.label(RichText::new(head).small().color(pal.weak)).on_hover_text("EQL wiki and TAKP name the same zone, mobs or spot (📖: EQL added it, so only the EQL wiki covers it)");
            return;
        }
        egui::CollapsingHeader::new(RichText::new(head).small().color(pal.amber))
            .id_salt(("xcheck", &q.id))
            .default_open(false)
            .show(ui, |ui| {
                if q.kind == "epic" {
                    ui.label(RichText::new("EQL reworked the epics - some differences are expected. The EQL wiki is used where they differ.").small().color(pal.weak));
                } else {
                    ui.label(RichText::new("Where they differ the EQL wiki is used, since EQL changed some zones and drops.").small().color(pal.weak));
                }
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

impl App {
    /// Offline mode: one switch that stops every internet connection the app makes.
    pub(crate) fn ui_offline(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let col = if self.settings.offline { pal.amber } else { pal.teal };
        group_box(ui, pal, "🔌 Internet", col, |ui| {
            let mut off = self.settings.offline;
            if ui.checkbox(&mut off, RichText::new("Offline Only Mode - never connect to the internet").strong()).on_hover_text("The app won't download or check anything. Your own logs and exports keep working.").changed() {
                self.settings.offline = off;
                eql_quest_finder::set_offline(off);
                self.save_settings();
                self.status = if off { "Offline Only Mode on - the app won't connect to the internet.".into() } else { "Offline Only Mode off - downloads and checks start again.".into() };
            }
            if self.settings.offline {
                egui::Frame::none().fill(pal.amber.linear_multiply(0.12)).rounding(6.0).inner_margin(8.0).show(ui, |ui| {
                    crate::heraldry::label(ui, RichText::new("⚠ While Offline Only Mode is on, these don't work:").strong().color(pal.amber));
                    for l in OFFLINE_LOSES {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(10.0);
                            ui.label(RichText::new(format!("• {l}")).small());
                        });
                    }
                    ui.label(RichText::new("Still works: everything read from your log and /outputfile exports (quests, loot, damage meter, overlay, timers, sessions...), the built-in quest data, and anything already downloaded. Links you click still open in your web browser.").small().color(pal.weak));
                });
            } else {
                ui.label(RichText::new("The app connects to: the EQL wiki (quest data, item stats, spell durations, patch notes), GitHub (app updates, quest fixes, item pictures), TAKP and Allakhazam (spawn points, drops, item pictures) and Lucy. Turn on Offline Only Mode to stop all of it.").small().color(pal.weak));
            }
        });
    }
}

/// The wiki sign-in box: what's being typed, and how the last try went.
#[derive(Default)]
pub struct WikiUi {
    edit: Option<String>,
    testing: bool,
    result: Option<Result<(), String>>,
}

impl App {
    /// The username EQL wiki requests are signed with, and what the wiki gets to see.
    pub(crate) fn ui_wiki_sign(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let missing = self.settings.wiki_name.is_empty();
        group_box(ui, pal, "EQL Wiki Sign-In", if missing { pal.amber } else { pal.teal }, |ui| {
            ui.label("Since December 31, 2026 the EQL wiki only answers apps that say who is asking. Enter the name you go by (your wiki username if you have an account). No password is needed.");
            let (mut save, mut clear) = (false, false);
            ui.horizontal_wrapped(|ui| {
                ui.label("Username");
                let edit = self.wiki_ui.edit.get_or_insert_with(|| self.settings.wiki_name.clone());
                let r = ui.add(egui::TextEdit::singleline(edit).desired_width(220.0).hint_text("your name on the wiki"));
                save = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let can = !self.settings.offline && !self.wiki_ui.testing && !edit.trim().is_empty();
                save |= ui.add_enabled(can, egui::Button::new(RichText::new("Save & Connect").strong())).on_disabled_hover_text(if self.settings.offline { "Offline Only Mode is on" } else { "Type a username first" }).clicked();
                save &= can;
                if !missing {
                    clear = ui.button("Remove").on_hover_text("Forget this username. The app stops asking the EQL wiki for anything.").clicked();
                }
                if self.wiki_ui.testing {
                    ui.spinner();
                }
            });
            match &self.wiki_ui.result {
                _ if self.wiki_ui.testing => {}
                Some(Ok(())) => {
                    crate::heraldry::label(ui, RichText::new("✔ Connected - the EQL wiki accepted the sign-in.").color(pal.good));
                }
                Some(Err(e)) => {
                    crate::heraldry::label(ui, RichText::new(format!("⚠ {e}")).color(pal.warn));
                }
                None if missing => {
                    crate::heraldry::label(ui, RichText::new("⚠ Not set: quest updates, new item stats and wiki patch notes can't be downloaded.").color(pal.amber));
                }
                None => {
                    ui.label(RichText::new(format!("Signed as {}.", self.settings.wiki_name)).color(pal.good));
                }
            }
            ui.label(RichText::new("Privacy: the wiki sees this username, your IP address and the pages the app asks for. Its administrators can see signed requests for 24 hours. The username is sent only to eqlwiki.com and is left out of shared settings. The signing key stays on this PC.").small().color(pal.weak));
            if clear {
                self.settings.wiki_name.clear();
                self.wiki_ui = WikiUi::default();
                wikisign::set_user("", wiki_key_file());
                self.save_settings();
            } else if save {
                self.wiki_sign_in(ui.ctx());
            }
        });
    }

    fn wiki_sign_in(&mut self, ctx: &egui::Context) {
        let name = match wikisign::check_name(self.wiki_ui.edit.as_deref().unwrap_or("")) {
            Ok(n) => n,
            Err(e) => {
                self.wiki_ui.result = Some(Err(e));
                return;
            }
        };
        wikisign::set_user(&name, wiki_key_file());
        self.wiki_ui.edit = Some(name.clone());
        self.settings.wiki_name = name;
        self.save_settings();
        self.wiki_ui.testing = true;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            use eql_quest_finder::Fetch;
            let res = HttpFetch::new().get(&format!("{}?action=query&prop=info&titles=Main_Page&format=json&formatversion=2", lookups::WIKI_API)).and_then(|t| {
                let v: serde_json::Value = serde_json::from_str(&t).map_err(|e| format!("the EQL wiki's answer was unreadable: {e}"))?;
                match v["error"]["code"].as_str() {
                    Some(c) => Err(format!("the EQL wiki answered: {c}")),
                    None => Ok(()),
                }
            });
            let _ = tx.send(Ev::WikiSign(res));
            ctx.request_repaint();
        });
    }

    /// Signed in: do now what had to wait.
    pub(crate) fn on_wiki_sign(&mut self, res: Result<(), String>) {
        self.wiki_ui.testing = false;
        if res.is_ok() {
            self.lookups.next = None;
            self.lookups.hold = None;
            self.wiki_force = self.settings.wiki_auto;
            self.patch_next = Some(Instant::now());
            self.settings.patch_wiki_asked = 0;
        }
        self.wiki_ui.result = Some(res);
    }
}

/// What stops working in offline mode (shown as a warning when it's on).
const OFFLINE_LOSES: &[&str] = &[
    "Quest data updates and the automatic \"the wiki changed\" checks",
    "App update checks (you won't hear about new versions)",
    "Patch notes",
    "Looking up items, NPCs and spells you haven't looked up before: Exaltation effects, gear optimizer stats, new spell durations, wiki hints, mob info",
    "Item pictures that haven't been downloaded yet",
    "Tradeskill recipe updates and the item \"Look up\" box",
];
