//! Section and sub-tab bars, and the scan controls shared by several tabs.

use super::*;

impl App {
    /// A slow answer that's fine a second old: worked out at most every `ms` milliseconds.
    pub(crate) fn memo<T: Clone + 'static>(&self, key: &'static str, ms: u64, f: impl FnOnce(&Self) -> T) -> T {
        if let Some((t, v)) = self.memo.borrow().get(key) {
            if t.elapsed() < Duration::from_millis(ms) {
                if let Some(v) = v.downcast_ref::<T>() {
                    return v.clone();
                }
            }
        }
        let v = f(self);
        self.memo.borrow_mut().insert(key, (Instant::now(), Box::new(v.clone())));
        v
    }

    /// (quest steps done, quest steps, loot filter conflicts) for the tab bars - worked out at most
    /// once a second, not every frame.
    pub(crate) fn bar_counts(&self) -> (usize, usize, usize) {
        if let Some((t, v)) = *self.bar_cache.borrow() {
            if t.elapsed() < Duration::from_millis(1000) {
                return v;
            }
        }
        let (qd, qt) = self.qdata.quests.iter().fold((0, 0), |a, q| {
            let (d, t) = self.qdata.counts(q, &self.cl_progress);
            (a.0 + d, a.1 + t)
        });
        let v = (qd, qt, self.lf_conflicts().len());
        *self.bar_cache.borrow_mut() = Some((Instant::now(), v));
        v
    }

    /// The row under the Items tabs on My quest items / Loot history: scan, look up, and the tab's own actions.
    /// (Its own row, so nothing overlaps on narrower windows.)
    pub(crate) fn ui_items_toolbar(&mut self, ui: &mut egui::Ui, pal: Palette) {
        if !matches!(self.tab, Tab::Inventory | Tab::History) {
            return;
        }
        // wraps onto a second line when the window is narrow, instead of piling up
        ui.horizontal_wrapped(|ui| {
            self.ui_scan_controls(ui, pal);
            ui.separator();
            if self.tab == Tab::History {
                if ui.checkbox(&mut self.hist_show_all, "Include non-quest loot").changed() {
                    self.rebuild_history_rows();
                }
                if self.confirm_clear {
                    ui.label("Clear the whole loot history?");
                    if ui.button(RichText::new("Yes, clear it").color(pal.warn)).clicked() {
                        {
                            let mut h = self.history.lock().unwrap_or_else(|e| e.into_inner());
                            h.clear();
                            h.save();
                        }
                        self.confirm_clear = false;
                        self.rebuild_history_rows();
                    }
                    if ui.button("No").clicked() {
                        self.confirm_clear = false;
                    }
                } else if ui.small_button("Clear history").clicked() {
                    self.confirm_clear = true;
                }
            } else {
                if ui.small_button("Export CSV...").clicked() {
                    self.export_csv();
                }
                if ui.small_button("Clear table").clicked() {
                    self.rows.clear();
                    self.selected = None;
                }
            }
        });
        ui.separator();
    }

    /// Second row inside each section: its sub-tabs and its own actions.
    pub(crate) fn ui_section_bar(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.horizontal(|ui| match section_of(self.tab) {
            Section::Items => {
                let n_hist = self.history.lock().map(|h| h.entries.values().filter(|e| e.is_quest()).count()).unwrap_or(0);
                self.sub_tab(ui, Tab::Inventory, "🎒 My quest items".into(), pal.item);
                let ns = self.spares().0.len();
                self.sub_tab(ui, Tab::Spares, if ns > 0 { format!("♻ Spare quest items ({ns})") } else { "♻ Spare quest items".into() }, pal.good);
                let nx = self.my_exalts().0.len();
                self.sub_tab(ui, Tab::Exalts, if nx > 0 { format!("💎 Exaltations ({nx})") } else { "💎 Exaltations".into() }, pal.teal);
                self.sub_tab(ui, Tab::Tradeskills, "⚒ Tradeskills".into(), pal.teal);
                self.sub_tab(ui, Tab::History, format!("📜 Loot history ({n_hist})"), pal.tabs[1]);
                self.sub_tab(ui, Tab::Drops, "📊 Drop rates".into(), pal.orange);
            }
            Section::Quests => {
                let (qd, qt, _) = self.bar_counts();
                let n_done = self.entries.iter().filter(|e| self.cl_progress.is_done(&e.id)).count();
                let n_all = self.entries.len();
                self.sub_tab(ui, Tab::Quests, format!("Quest checklists ({qd}/{qt})"), pal.pink);
                self.sub_tab(ui, Tab::Checklist, format!("Drops by zone ({n_done}/{n_all})"), pal.tabs[2]);
                self.sub_tab(ui, Tab::Trip, "🚩 Trip planner".into(), pal.amber);
                let (sd, st) = self.sky_counts();
                self.sub_tab(ui, Tab::Sky, format!("☁ Plane of Sky ({sd}/{st})"), pal.quest);
                self.sub_tab(ui, Tab::Achievements, "🏆 Achievements & keys".into(), pal.reward);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.qd_busy {
                        ui.spinner();
                        ui.label(RichText::new("updating quest data...").small().color(pal.weak));
                    } else if ui.small_button("📥 Update quest data").on_hover_text("Pull the quest pages fresh from eqlwiki (about 30 seconds)").clicked() {
                        self.start_quest_update(ui.ctx());
                    }
                });
            }
            Section::Character => {
                self.sub_tab(ui, Tab::Character, "👤 Overview".into(), pal.violet);
                self.sub_tab(ui, Tab::Reincarnation, "♻ Reincarnation".into(), pal.teal);
                self.sub_tab(ui, Tab::Gear, format!("🎽 Gear Loadouts ({})", self.gear.snaps.len()), pal.reward);
                self.sub_tab(ui, Tab::Optimizer, "⚖ Gear optimizer".into(), pal.amber);
                self.sub_tab(ui, Tab::Stacking, "🔮 Buffs & stacking".into(), pal.violet);
                let tm = {
                    let now = history::now_secs();
                    let d = self.chr.days.get(&(now + lockouts::pacific_offset(now)).div_euclid(86400));
                    d.map(|d| d.motes.iter().sum::<u32>() + d.frags.iter().sum::<u32>()).unwrap_or(0)
                };
                self.sub_tab(ui, Tab::Potential, if tm > 0 { format!("✨ Potential (+{tm} today)") } else { "✨ Potential".into() }, pal.reward);
                let nf = self.fac_list.iter().filter(|f| f.value != 0).count();
                self.sub_tab(ui, Tab::Factions, if nf > 0 { format!("⚖ Factions ({nf})") } else { "⚖ Factions".into() }, pal.orange);
                if self.tab == Tab::Gear {
                    self.ui_scan_controls(ui, pal);
                }
            }
            Section::Combat => {
                self.sub_tab(ui, Tab::Fight, if self.combat.active.is_empty() { "⚔ Damage meter".into() } else { "⚔ Damage meter (fighting)".into() }, pal.warn);
                self.sub_tab(ui, Tab::Fights, format!("📜 Fight history ({})", self.combat.history.len()), pal.amber);
                self.sub_tab(ui, Tab::Kills, "💀 Kill tracker".into(), pal.reward);
                self.sub_tab(ui, Tab::Spawns, "⏱ Spawn timers".into(), pal.amber);
                self.sub_tab(ui, Tab::Lockouts, "⏳ Lockouts".into(), pal.quest);
            }
            Section::World => {
                self.sub_tab(ui, Tab::Map, "📍 Zone map".into(), pal.teal);
                self.sub_tab(ui, Tab::Route, "🗺 Leveling route 1-55".into(), pal.reward);
                self.sub_tab(ui, Tab::Timers, "⏰ Game time & timers".into(), pal.quest);
            }
            Section::Home => {
                self.sub_tab(ui, Tab::Home, "🏠 At a glance".into(), pal.accent);
                self.sub_tab(ui, Tab::Session, "⏱ This session".into(), pal.amber);
                self.sub_tab(ui, Tab::Crawls, "🏰 Dungeon Crawls".into(), pal.reward);
                self.sub_tab(ui, Tab::LogSearch, "📜 Log search".into(), pal.teal);
                let un = self.patch.unread();
                self.sub_tab(ui, Tab::Patches, if un > 0 { format!("📰 Patch notes ({un} new)") } else { "📰 Patch notes".into() }, pal.pink);
            }
            Section::Log => {
                // the settings' parts as sub-tabs, like every other section
                for (i, (label, tip)) in SETTINGS_SECTIONS.iter().enumerate() {
                    let sel = self.set_sec == i;
                    let col = pal.accent;
                    let b = egui::Button::new(RichText::new(*label).strong().color(if sel { Color32::from_gray(20) } else { col }))
                        .fill(if sel { col } else { Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 28) })
                        .stroke(egui::Stroke::new(1.0_f32, col.linear_multiply(0.6)))
                        .rounding(8.0)
                        .min_size(egui::vec2(0.0, 28.0));
                    if ui.add(b).on_hover_text(*tip).clicked() {
                        self.set_sec = i;
                    }
                }
            }
        });
        ui.separator();
    }

    /// Scan inventory / copy command / look up an item: shared by My quest items, Loot history and Gear Loadouts.
    pub(crate) fn ui_scan_controls(&mut self, ui: &mut egui::Ui, pal: Palette) {
                ui.separator();
                if self.busy {
                    let label = match self.progress {
                        Some((d, t)) if t > 1 => format!("Scanning {d}/{t}..."),
                        _ => "Scanning...".to_string(),
                    };
                    ui.add_enabled(false, egui::Button::new(RichText::new(label).strong()));
                    ui.spinner();
                    if ui.button("Cancel").clicked() {
                        if let Some(c) = &self.cancel {
                            c.store(true, Ordering::SeqCst);
                        }
                        self.status = "Cancelling - finishing the items already in progress...".into();
                    }
                } else if ui
                    .add(egui::Button::new(RichText::new("Scan inventory").strong().color(pal.item)).rounding(6.0))
                    .on_hover_text("Reads your /outputfile inventory files and looks up every item")
                    .clicked()
                {
                    self.save_settings();
                    let ctx = ui.ctx().clone();
                    self.scan_clicked(&ctx);
                }
                if cmd_button(ui, &pal, "/outputfile inventory") {
                    let ctx = ui.ctx().clone();
                    self.copy_command(&ctx, "/outputfile inventory");
                }
                self.ui_scan_age(ui, &pal);
                ui.separator();
                let r = ui.add(egui::TextEdit::singleline(&mut self.lookup_text).desired_width(180.0).hint_text("look up an item..."));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("🔍 Look up").clicked() || enter {
                    let ctx = ui.ctx().clone();
                    self.start_lookup(&ctx);
                }
    }

    /// A sub-tab: a pill in its own colour - outlined and tinted, filled solid when it's the open one.
    pub(crate) fn sub_tab(&mut self, ui: &mut egui::Ui, t: Tab, label: String, col: Color32) {
        let sel = self.tab == t;
        let dark = ui.visuals().dark_mode;
        let tint = |a: u8| Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a);
        let (fill, text) = if sel {
            // solid, with dark or light text whichever reads better on it
            let lum = 0.299 * col.r() as f32 + 0.587 * col.g() as f32 + 0.114 * col.b() as f32;
            (col, if lum > 140.0 { Color32::from_gray(20) } else { Color32::WHITE })
        } else {
            (tint(if dark { 28 } else { 36 }), col)
        };
        let r = ui
            .add(
                egui::Button::new(RichText::new(label).strong().color(text))
                    .fill(fill)
                    .stroke(egui::Stroke::new(if sel { 1.5_f32 } else { 1.0_f32 }, if sel { col } else { tint(150) }))
                    .rounding(7.0)
                    .min_size(egui::vec2(0.0, 24.0)),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if r.clicked() && !sel {
            self.set_tab(t);
        }
    }
}
