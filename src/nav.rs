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

    /// The row under the Items tabs on Quest Items: scan, look up, and the tab's own actions.
    /// (Its own row, so nothing overlaps on narrower windows.)
    pub(crate) fn ui_items_toolbar(&mut self, ui: &mut egui::Ui, pal: Palette) {
        if self.tab != Tab::Inventory {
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
        ui.horizontal_wrapped(|ui| match section_of(self.tab) {
            Section::Items => {
                self.sub_tab(ui, Tab::Inventory, "Quest Items".into(), pal.item);
                let ns = self.spares().0.len();
                self.sub_tab(ui, Tab::Spares, if ns > 0 { format!("Spare Quest Items ({ns})") } else { "Spare Quest Items".into() }, pal.good);
                let nx = self.my_exalts().0.len();
                self.sub_tab(ui, Tab::Exalts, if nx > 0 { format!("Exaltations ({nx})") } else { "Exaltations".into() }, pal.teal);
                self.sub_tab(ui, Tab::Tradeskills, "Tradeskills".into(), pal.teal);
                self.sub_tab(ui, Tab::History, "Loot History".into(), pal.tabs[1]);
                self.sub_tab(ui, Tab::Drops, "Drop Rates".into(), pal.orange);
            }
            Section::Quests => {
                let (qd, qt, _) = self.bar_counts();
                let n_done = self.entries.iter().filter(|e| self.cl_progress.is_done(&e.id)).count();
                let n_all = self.entries.len();
                let (sd, st) = self.sky_counts();
                for (tab, name, done, total, color) in [
                    (Tab::Quests, "Checklists", qd, qt, pal.pink),
                    (Tab::Checklist, "Drops by Zone", n_done, n_all, pal.tabs[2]),
                    (Tab::Trip, "Trip Planner", 0, 0, pal.amber),
                    (Tab::Sky, "Plane of Sky", sd, st, pal.quest),
                ] {
                    let active = self.tab == tab;
                    let label = if active && total > 0 { format!("{name}  {done}/{total}") } else {name.to_owned()};
                    let response = heraldry::Icon::tab(tab).control(ui, &label, color, active, egui::vec2(0.,29.));
                    if response.clicked() && !active { self.set_tab(tab); }
                    if total > 0 { response.on_hover_text(format!("{name} · {done} of {total} complete")); }
                }
                self.sub_tab(ui, Tab::Achievements, "Achievements & Keys".into(), pal.reward);
                {
                    if self.qd_busy {
                        ui.spinner();
                        ui.label(RichText::new("updating quest data...").small().color(pal.weak));
                    } else if heraldry::Icon::Rebirth.button(ui, "Update Data").on_hover_text("Download the quest pages from the EQL wiki now (takes about 30 seconds). The app checks for changes by itself once a day.").clicked() {
                        self.start_quest_update(ui.ctx());
                    }
                }
            }
            Section::Character => {
                self.sub_tab(ui, Tab::Character, "Overview".into(), pal.violet);
                self.sub_tab(ui, Tab::Reincarnation, "Reincarnation".into(), pal.teal);
                self.sub_tab(ui, Tab::Gear, format!("Gear Loadouts ({})", self.gear.snaps.len()), pal.reward);
                self.sub_tab(ui, Tab::Optimizer, "Gear Optimizer".into(), pal.amber);
                self.sub_tab(ui, Tab::Stacking, "Buffs & Stacking".into(), pal.violet);
                let tm = {
                    let now = history::now_secs();
                    let d = self.chr.days.get(&(now + lockouts::pacific_offset(now)).div_euclid(86400));
                    d.map(|d| d.motes.iter().sum::<u32>() + d.frags.iter().sum::<u32>()).unwrap_or(0)
                };
                self.sub_tab(ui, Tab::Potential, if tm > 0 { format!("Potential (+{tm} today)") } else { "Potential".into() }, pal.reward);
                let nf = self.fac_list.iter().filter(|f| f.value != 0).count();
                self.sub_tab(ui, Tab::Factions, if nf > 0 { format!("Factions ({nf})") } else { "Factions".into() }, pal.orange);
                if self.tab == Tab::Gear {
                    self.ui_scan_controls(ui, pal);
                }
            }
            Section::Combat => {
                self.sub_tab(ui, Tab::Fight, if self.combat.active.is_empty() { "Damage Meter".into() } else { "Damage Meter (fighting)".into() }, pal.warn);
                self.sub_tab(ui, Tab::Fights, format!("Fight History ({})", self.combat.history.len()), pal.amber);
                self.sub_tab(ui, Tab::Kills, "Kill Tracker".into(), pal.reward);
                self.sub_tab(ui, Tab::Spawns, "Spawn Timers".into(), pal.amber);
                self.sub_tab(ui, Tab::Lockouts, "Lockouts".into(), pal.quest);
            }
            Section::World => {
                self.sub_tab(ui, Tab::Map, "Zone Map".into(), pal.teal);
                self.sub_tab(ui, Tab::Route, "Leveling Route 1-55".into(), pal.reward);
                self.sub_tab(ui, Tab::Timers, "Game Time & Timers".into(), pal.quest);
            }
            Section::Home => {
                self.sub_tab(ui, Tab::Home, "At a Glance".into(), pal.accent);
                self.sub_tab(ui, Tab::Session, "This Session".into(), pal.amber);
                self.sub_tab(ui, Tab::Crawls, "Dungeon Crawls".into(), pal.reward);
                self.sub_tab(ui, Tab::LogSearch, "Log Search".into(), pal.teal);
                let un = self.patch.unread();
                self.sub_tab(ui, Tab::Patches, if un > 0 { format!("Patch Notes ({un} new)") } else { "Patch Notes".into() }, pal.pink);
            }
            Section::Log => {
                // the settings' parts as sub-tabs, like every other section
                for (i, (label, tip)) in SETTINGS_SECTIONS.iter().enumerate() {
                    let sel = self.set_sec == i;
                    let col = pal.accent;
                    if heraldry::SETTINGS[i].control(ui, label, col, sel, egui::vec2(0.,29.)).on_hover_text(*tip).clicked() {
                        self.set_sec = i;
                    }
                }
            }
        });
        ui.separator();
    }

    /// Scan inventory / copy command / look up an item: shared by Quest Items and Gear Loadouts.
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
                if crate::heraldry::Icon::Search.button(ui, "Look up").clicked() || enter {
                    let ctx = ui.ctx().clone();
                    self.start_lookup(&ctx);
                }
    }

    pub(crate) fn sub_tab(&mut self, ui: &mut egui::Ui, t: Tab, label: String, col: Color32) {
        let sel = self.tab == t;
        let r = heraldry::Icon::tab(t).control(ui, &label, col, sel, egui::vec2(0.,29.));
        if r.clicked() && !sel {
            self.set_tab(t);
        }
    }
}

// Choose the higher-contrast foreground, including for dim night-mode fills.
pub(crate) fn tab_ink(fill: Color32) -> Color32 {
    let rgb = egui::Rgba::from(fill);
    let luminance = 0.2126 * rgb.r() + 0.7152 * rgb.g() + 0.0722 * rgb.b();
    if luminance > 0.179 { Color32::BLACK } else { Color32::WHITE }
}

#[test]
fn selected_tab_contrast() {
    for mode in 0..=2 {
        let p = crate::theme::palette_mode(mode);
        for fill in [p.item, p.good, p.teal, p.orange, p.pink, p.amber, p.quest,
                     p.reward, p.violet, p.warn, p.accent, p.tabs[1], p.tabs[2]] {
            let rgb = egui::Rgba::from(fill);
            let y = 0.2126 * rgb.r() + 0.7152 * rgb.g() + 0.0722 * rgb.b();
            let contrast = if tab_ink(fill) == Color32::BLACK {
                (y + 0.05) / 0.05
            } else {
                1.05 / (y + 0.05)
            };
            assert!(contrast >= 4.5, "mode {mode}, {fill:?}: {contrast}");
        }
    }
}

impl App {
    pub(crate) fn history_buttons(&mut self, ui: &mut egui::Ui, width: f32) {
        for (back, label, hint) in [
            (true, "Back", "Back (mouse back button, Alt+Left)"),
            (false, "Forward", "Forward (mouse forward button, Alt+Right)"),
        ] {
            let enabled = if back { !self.nav_back.is_empty() } else { !self.nav_fwd.is_empty() };
            let button = egui::Button::new("").min_size(egui::vec2(width, 32.0));
            let r = ui.add_enabled(enabled, button).on_hover_text(hint);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
            let icon = if back { heraldry::Icon::Back } else { heraldry::Icon::Forward };
            let ink = if enabled { self.pal.item } else { self.pal.weak.gamma_multiply(0.55) };
            icon.draw(ui.painter(), r.rect.center(), ink, ink);
            if r.clicked() {
                self.nav_go(back);
            }
        }
    }
}
