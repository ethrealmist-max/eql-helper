//! One frame of the main window: top bar, side panels and the tab in the middle.

use super::*;

/// How long a status-bar message stays before it clears (seconds).
const STATUS_SECS: f64 = 60.0;

impl App {
    pub(crate) fn update_inner(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let prof = std::env::var_os("EQLH_PROF").is_some();
        let mut pt = Instant::now();
        let mut lap = |what: &str| {
            if prof {
                eprintln!("  LAP {what} {:.2}ms", pt.elapsed().as_secs_f64() * 1000.0);
                pt = Instant::now();
            }
        };
        self.drain();
        lap("drain");
        if let Some(r) = self.wiki_result.take() {
            self.on_wiki_changes(ctx, r);
        }
        if let Some(f) = self.out_file.take() {
            self.on_output_file(ctx, &f);
        }
        if !self.char_started {
            self.char_started = true;
            self.restyle(ctx);
            // first start (or the game folder isn't found): if we can find it ourselves, just use it
            if game::find_eq_dir(&self.settings.eq_dir).map(|p| !setup::looks_like_eq(&p)).unwrap_or(true) {
                if let Some(p) = setup::find_eq() {
                    self.settings.eq_dir = p.display().to_string();
                    self.save_settings();
                }
            }
            if self.settings.auto_watch && self.watching.is_none() && game::find_eq_dir(&self.settings.eq_dir).is_some() {
                self.toggle_watch(ctx);
            }
            self.fac_refresh(true);
            self.setup_open = !self.settings.setup_seen || self.setup_problems() > 0;
            // after an update: what's new (a brand-new user gets the setup list instead)
            if self.settings.seen_version != selfupdate::VERSION {
                if self.settings.setup_seen {
                    self.whatsnew_open = true;
                } else {
                    self.settings.seen_version = selfupdate::VERSION.to_string();
                    self.save_settings();
                }
            }
            self.char_refresh(ctx);
        }
        if self.lfm_request.take() {
            self.open_lf_merge();
        }
        // tray: minimise hides to the tray icon; its Exit item closes the app
        if self.settings.tray {
            tray::start(ctx);
            if ctx.input(|i| i.viewport().minimized) == Some(true) {
                tray::hide_app();
            }
        }
        if tray::quit_requested() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.focused = ctx.input(|i| i.focused);
        // ---- back / forward: remember where you were whenever the screen, quest or map changes
        let here_now = (self.tab, self.qsel, self.map_zone.clone());
        if let Some(prev) = self.nav_last.clone() {
            if prev != here_now {
                if !self.nav_moving {
                    self.nav_back.push(prev);
                    if self.nav_back.len() > 60 {
                        self.nav_back.remove(0);
                    }
                    self.nav_fwd.clear();
                }
                self.nav_moving = false;
            }
        }
        self.nav_last = Some(here_now);
        let (go_back, go_fwd) = ctx.input(|i| {
            (
                i.pointer.button_pressed(egui::PointerButton::Extra1) || (i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft)),
                i.pointer.button_pressed(egui::PointerButton::Extra2) || (i.modifiers.alt && i.key_pressed(egui::Key::ArrowRight)),
            )
        });
        if go_back {
            self.nav_go(true);
        } else if go_fwd {
            self.nav_go(false);
        }
        self.spell_tick();
        if !self.spell_timers.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(400));
        }
        if let Some(name) = self.spot_save.take() {
            match self.my_loc.clone() {
                Some((z, y, x, zz)) => {
                    self.settings.my_spots.insert(sources::key(&name), (z.clone(), format!("{y:.0}, {x:.0}, {zz:.0}")));
                    self.save_settings();
                    self.status = format!("Saved {name} at /way {y:.0}, {x:.0} in {z} - your spot is used from now on.");
                }
                None => self.status = "Type /loc in game first (while watching your log), then save the spot.".into(),
            }
        }
        if let Some(j) = self.ent_jump.take() {
            self.jump(j);
        }
        if let Some(qi) = self.jump_q.take() {
            self.qsel = qi;
            self.set_tab(Tab::Quests);
        }
        lap("pre-ticks");
        self.drops_tick();
        self.archive_tick();
        self.gear_tick();
        if self.stacking.dirty && self.stack_ui.saved.map(|t| t.elapsed() > Duration::from_secs(30)).unwrap_or(true) {
            self.stacking.save();
            self.stack_ui.saved = Some(Instant::now());
        }
        self.lookups_tick(ctx);
        self.update_tick(ctx);
        self.combat.gap = self.settings.combat_gap;
        self.combat.tick(history::now_secs());
        if self.combat.dirty && self.combat_ui.saved.map(|t| t.elapsed() > Duration::from_secs(30)).unwrap_or(true) {
            self.combat.save();
            self.combat_ui.saved = Some(Instant::now());
        }
        lap("ticks");
        self.ui_overlay(ctx);
        lap("overlay");
        self.check_alarms();
        if self.fac_checked.map(|t| t.elapsed() > Duration::from_secs(3)).unwrap_or(true) {
            self.fac_refresh(false);
            // a fresh /outputfile inventory: scan it straight away (once it's finished writing)
            if self.settings.auto_scan && self.new_inv_file && !self.busy {
                if let Some(dir) = self.eq_dir() {
                    let newest = newest_inventory_time(&dir);
                    if history::now_secs() - newest >= 2 && self.auto_scanned != newest {
                        self.auto_scanned = newest;
                        self.feed_dim("New inventory file - scanning it automatically");
                        self.remind_storage = true;
                        self.scan_clicked(ctx);
                    }
                }
            }
            self.wiki_tick(ctx);
        self.patch_tick(ctx);
            self.lockout_tick();
            // weekly: new tradeskill recipes + fresh skill-up routes (quietly, in the background)
            if !self.ts_busy && history::now_secs() - self.settings.ts_checked.max(wiki_watch::BUILT_AT) > tsupdate::EVERY_SECS && self.char_started {
                self.ts_busy = true;
                let tx = self.tx.clone();
                let known: std::collections::HashSet<u64> = tradeskills::data().recipes.iter().map(|r| r.takp as u64).collect();
                std::thread::spawn(move || {
                    let res = tsupdate::refresh(&known, &|_| {});
                    let _ = tx.send(Ev::TsRefresh(res));
                });
            }
        }
        lap("alarms-patch");
        self.apply_text_scale(ctx);
        self.track_window(ctx);
        self.update_title(ctx);
        // once: rebuild the fight history from the logs so old fights get graphs and hit dots too
        // a new sub-quest (from an update) is starred if its parent already is - once, so un-starring it sticks
        let new_subs: Vec<(String, String)> = self.qdata.quests.iter().filter_map(|q| q.parent.as_ref().map(|p| (q.id.clone(), p.clone()))).filter(|(id, _)| !self.settings.subs_seen.contains(id)).collect();
        if !new_subs.is_empty() {
            for (id, parent) in new_subs {
                if self.settings.tracked.contains(&parent) && !self.settings.tracked.contains(&id) {
                    self.settings.tracked.push(id.clone());
                }
                self.settings.subs_seen.push(id);
            }
            self.save_settings();
        }
        if !self.settings.fight_dots_built && !self.combat_ui.auto_tried && !self.combat.history.is_empty() && !self.combat_ui.rebuilding {
            self.combat_ui.auto_tried = true;
            self.status = "Adding graphs and hit dots to your past fights from your logs (in the background)...".into();
            self.combat_rebuild(ctx);
        }
        let pal = self.pal;
        self.ui_ignored_window(ctx);
        self.ui_cmdk(ctx, pal);
        if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("open_attn"))).unwrap_or(false) {
            self.attn_open = true;
        }
        self.ui_attention_window(ctx);
        self.ui_setup_window(ctx);
        self.ui_pin_window(ctx);
        self.ui_note_window(ctx);
        self.ui_help_window(ctx);
        self.ui_correction_window(ctx);
        self.ui_home_custom(ctx);
        self.ui_lf_merge(ctx);
        lap("windows");
        if self.settings.clock.synced {
            ctx.request_repaint_after(Duration::from_millis(1000));
        }
        if self.busy || self.watching.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if self.settings.compact {
            self.ui_compact(ctx);
            return;
        }

        let rail = ctx.screen_rect().width() >= 1200.0;
        // ---------------- top bar: sections + the few things you need everywhere
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            // Zirael stands on the menu's bottom edge: her picture is drawn once the bar's height is known,
            // into room kept for her on the left (sized from the last frame's height)
            let fig = header_figure(ctx);
            let fig_key = egui::Id::new("header_figure_h");
            let fig_h: f32 = ctx.data(|d| d.get_temp(fig_key)).unwrap_or(92.0);
            let fig_aspect = fig.size()[0] as f32 / fig.size()[1].max(1) as f32;
            let fig_left = ui.max_rect().left();
            let panel_top = ui.max_rect().top() - 2.0; // the top panel frame's margin
            ui.add_space(6.0);
            // the picture and the name on the left span three rows:
            //   1. back / forward on the left, the tool buttons on the right
            //   2. the sections
            //   3. game time, zone and timers
            ui.horizontal_top(|ui| {
            ui.add_space(fig_h * fig_aspect + 4.0 - ui.spacing().item_spacing.x);
            egui::Frame::none().inner_margin(egui::Margin { left: 2.0, right: 10.0, top: 0.0, bottom: 0.0 }).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = -6.0;
                    ui.add_space(14.0);
                    ui.label(RichText::new("EQL").strong().size(26.0).color(pal.item));
                    ui.label(RichText::new("Helper").strong().size(18.0).color(pal.quest));
                });
            });
            ui.vertical(|ui| {
            // row 1: back / forward, the sections, and the tool buttons on the right
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let (nb, nf) = (!self.nav_back.is_empty(), !self.nav_fwd.is_empty());
                if ui.add_enabled(nb, egui::Button::new(RichText::new("◀").size(14.0)).min_size(egui::vec2(24.0, 32.0))).on_hover_text("Back (mouse back button, Alt+←)").clicked() {
                    self.nav_go(true);
                }
                if ui.add_enabled(nf, egui::Button::new(RichText::new("▶").size(14.0)).min_size(egui::vec2(24.0, 32.0))).on_hover_text("Forward (mouse forward button, Alt+→)").clicked() {
                    self.nav_go(false);
                }
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut picked: Option<String> = None;
                    let narrow = ui.ctx().screen_rect().width() < 1480.0;
                    ui.menu_button(RichText::new(if narrow { "📋" } else { "📋 Commands" }).size(14.0).color(pal.accent), |ui| {
                        ui.label(RichText::new("Click one to copy it, then paste it in game (Ctrl+V)").small().color(pal.weak));
                        ui.separator();
                        egui::ScrollArea::vertical().max_height(ui.ctx().screen_rect().height() - 120.0).show(ui, |ui| {
                            for (cmd, tip) in GAME_CMDS {
                                if ui.button(RichText::new(*cmd).strong()).on_hover_text(*tip).clicked() {
                                    picked = Some(cmd.to_string());
                                    ui.close_menu();
                                }
                                ui.label(RichText::new(*tip).small().color(pal.weak));
                                ui.add_space(2.0);
                                // recipes go right after the spell ones: one per tradeskill
                                if *cmd == "/outputfile missingspells" {
                                    ui.menu_button(RichText::new("/outputfile recipes ...").strong(), |ui| {
                                        ui.label(RichText::new("One tradeskill at a time - the Tradeskills tab reads them").small().color(pal.weak));
                                        for sk in RECIPE_SKILLS {
                                            let c = format!("/outputfile recipes {sk}");
                                            if ui.button(&c).clicked() {
                                                picked = Some(c);
                                                ui.close_menu();
                                            }
                                        }
                                    });
                                    ui.label(RichText::new("Writes the recipes you know for one tradeskill").small().color(pal.weak));
                                    ui.add_space(2.0);
                                }
                            }
                        });
                    });
                    if let Some(c) = picked {
                        self.copy_command(ctx, &c);
                    }
                    let label = if self.settings.night_mode { "☀" } else { "🌙" };
                    if ui.add(egui::Button::new(RichText::new(label).size(16.0)).min_size(egui::vec2(32.0, 32.0))).on_hover_text("Night mode on/off").clicked() {
                        self.settings.night_mode = !self.settings.night_mode;
                        self.restyle(ctx);
                        self.save_settings();
                    }
                    let narrow = ui.ctx().screen_rect().width() < 1480.0;
                    let (label, color) = if self.watching.is_some() { (if narrow { "👁 Watching" } else { "👁 Watching log" }, pal.good) } else { ("▶ Watch log", pal.amber) };
                    let b = egui::Button::new(RichText::new(label).strong().color(color)).min_size(egui::vec2(0.0, 32.0)).rounding(8.0);
                    if ui.add(b).on_hover_text("Reads your eqlog as you play: loot alerts, auto check-offs, your zone, faction changes").clicked() {
                        self.save_settings();
                        self.toggle_watch(ctx);
                    }
                    if ui.add(egui::Button::new(RichText::new("❓").size(16.0)).min_size(egui::vec2(32.0, 32.0))).on_hover_text("Help & glossary (F1): what TAKP, ZAM, /way, motes... mean").clicked() {
                        self.help_open = !self.help_open;
                    }
                    self.ui_attention_badge(ui);
                    self.ui_update_badge(ui);
                    self.ui_char_picker(ui);
                    if ui.add(egui::Button::new(RichText::new("Compact").size(13.0)).min_size(egui::vec2(32.0, 32.0))).on_hover_text("Compact mode: a small window with just this zone, next steps and warnings").clicked() {
                        self.set_compact(ctx, true);
                    }
                    // to the left of the compact button: the server / zone going down
                    self.ui_shutdown_badge(ui);
                    if !rail {
                    // the sections fill what's left, from the left
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let (qd, qt, _) = self.bar_counts();
                let conflicts = self.bar_counts().2;
                let cur = section_of(self.tab);
                let secs = [
                    (Section::Home, if self.patch.unread() > 0 { "🏠 Home •".to_string() } else { "🏠 Home".to_string() }, pal.accent, Tab::Home),
                    (Section::Quests, format!("📜 Quests {qd}/{qt}{}", if conflicts > 0 { "  ⚠" } else { "" }), pal.pink, Tab::Quests),
                    (Section::Items, "🎒 Items".to_string(), pal.item, Tab::Inventory),
                    (Section::Character, "👤 Character".to_string(), pal.violet, Tab::Character),
                    (Section::Combat, if self.combat.active.is_empty() { "⚔ Combat".to_string() } else { "⚔ Combat •".to_string() }, pal.warn, Tab::Fight),
                    (Section::World, "🗺 World".to_string(), pal.teal, Tab::Map),
                    (Section::Log, "⚙ Settings".to_string(), pal.weak, Tab::Log),
                ];
                // the whole row is theirs now (arrows and the tool buttons are on the row above)
                let room = ui.available_width();
                let tight = room < 760.0;
                // very little room: icons only (the name shows on hover)
                let icons_only = room < 470.0;
                for (sec, label, col, first) in secs {
                    let sel = cur == sec;
                    let full = label.clone();
                    let label = if icons_only {
                        let icon = label.split_whitespace().next().unwrap_or("").to_string();
                        if sec == Section::Quests && conflicts > 0 { format!("{icon} ⚠") } else { icon }
                    } else if tight && sec == Section::Quests {
                        format!("📜 Quests{}", if conflicts > 0 { "  ⚠" } else { "" })
                    } else {
                        label
                    };
                    let txt = RichText::new(label).strong().size(if room < 640.0 { 12.5 } else if tight { 13.5 } else { 15.0 }).color(if sel { Color32::from_rgb(15, 18, 28) } else { col });
                    let b = egui::Button::new(txt)
                        .fill(if sel { col } else { Color32::TRANSPARENT })
                        .stroke(egui::Stroke::new(if sel { 0.0_f32 } else { 1.0_f32 }, col.linear_multiply(0.6)))
                        .rounding(8.0)
                        .min_size(egui::vec2(0.0, 32.0));
                    if ui.add(b).on_hover_text(full).clicked() && !sel {
                        self.set_tab(first);
                    }
                }
                    });
                    }
                });
            });
            ui.add_space(3.0);
            // row 2: game time, zone and timers, and the search box
            ui.horizontal(|ui| {
                let search_w = 230.0_f32.min(ui.available_width() * 0.25);
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width() - search_w - 8.0, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    self.ui_clock_strip(ui, pal);
                });
                let b = egui::Button::new(RichText::new("🔍 Search everything...   Ctrl+K").color(pal.weak)).min_size(egui::vec2(search_w, 30.0)).rounding(15.0);
                if ui.add(b).on_hover_text("Quests, items, NPCs, zones, spells, screens - everything in the app (Ctrl+K)").clicked() {
                    self.cmdk_open = true;
                    self.cmdk_focus = true;
                    self.cmdk_sel = 0;
                }
            });
            });
            });
            ui.add_space(4.0);
            // the panel's bottom line is its frame's margin below the content
            let bottom = ui.min_rect().bottom() + 2.0;
            let h = (bottom - panel_top).max(40.0);
            if (h - fig_h).abs() > 0.5 {
                ctx.data_mut(|d| d.insert_temp(fig_key, h));
                ctx.request_repaint();
            }
            let r = egui::Rect::from_min_size(egui::pos2(fig_left, bottom - h), egui::vec2(h * fig_aspect, h));
            ui.painter().with_clip_rect(r.expand(1.0)).image(fig.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        });

        lap("topbar");
        // ---------------- status bar
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some((d, t)) = self.progress {
                    ui.add(egui::ProgressBar::new(d as f32 / t.max(1) as f32).desired_width(200.0).show_percentage());
                }
                // a message clears itself a minute after it last changed, unless something is still running
                let now = ui.input(|i| i.time);
                let seen: Option<(String, f64)> = ui.ctx().data(|d| d.get_temp(egui::Id::new("status_seen")));
                let since = match seen {
                    Some((m, t)) if m == self.status => t,
                    _ => {
                        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("status_seen"), (self.status.clone(), now)));
                        now
                    }
                };
                let age = now - since;
                if self.busy || self.progress.is_some() || age < STATUS_SECS {
                    let fade = if self.busy || self.progress.is_some() { 1.0 } else { (1.0 - ((age - (STATUS_SECS - 10.0)) / 10.0).clamp(0.0, 1.0)) as f32 };
                    ui.label(RichText::new(&self.status).color(ui.visuals().text_color().gamma_multiply(fade.max(0.25))));
                    if !self.status.is_empty() && !self.busy {
                        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Label::new(RichText::new(format!("v{}", selfupdate::VERSION)).small().color(pal.weak)).sense(egui::Sense::click())).on_hover_text("What's new in this version").clicked() {
                        self.whatsnew_open = true;
                    }
                    if self.settings.offline && ui.add(egui::Label::new(RichText::new("🔌 Offline Only Mode").small().strong().color(pal.amber)).sense(egui::Sense::click())).on_hover_text("Offline Only Mode is on: the app doesn't connect to the internet. Click to change it.").clicked() {
                        self.set_tab(Tab::Log);
                        self.set_sec = 3;
                    }
                });
            });
        });
        self.ui_whatsnew(ctx);
        if rail { self.guide_nav(ctx,pal); }

        // ---------------- right side: depends on the section
        match section_of(self.tab) {
            Section::Items if matches!(self.tab, Tab::Inventory | Tab::History) => {
                self.side_panel(ctx, "side_inv", |me, ui| {
                    ui.add_space(4.0);
                    me.ui_details(ui, pal);
                    ui.add_space(6.0);
                    ui.separator();
                    me.ui_loot_feed(ui, pal);
                });
            }
            Section::Quests if matches!(self.tab, Tab::Quests | Tab::Checklist | Tab::Sky) => {
                self.side_panel(ctx, "side_zone", |me, ui| {
                    ui.add_space(4.0);
                    me.ui_zone_needs(ui, pal);
                });
            }
            Section::World if self.tab == Tab::Route => {
                self.side_panel(ctx, "side_zone", |me, ui| {
                    ui.add_space(4.0);
                    me.ui_zone_needs(ui, pal);
                });
            }
            _ => {}
        }

        lap("side");
        // ---------------- center: table
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::horizontal().id_salt("section_scroll").auto_shrink([false,true]).show(ui, |ui| self.ui_section_bar(ui, pal));
            self.ui_items_toolbar(ui, pal);
            self.screen_help(ui);
            match self.tab {
                Tab::Quests => {
                    self.ui_quests(ui, pal);
                    return;
                }
                Tab::Route => {
                    self.ui_route(ui, pal);
                    return;
                }
                Tab::Checklist => {
                    self.ui_checklist(ui, pal);
                    return;
                }
                Tab::Sky => {
                    self.ui_sky(ui, pal);
                    return;
                }
                Tab::Optimizer => {
                    self.ui_optimizer(ui, pal);
                    return;
                }
                Tab::Spawns => {
                    self.ui_spawns(ui, pal);
                    return;
                }
                Tab::Session => {
                    self.ui_session(ui, pal);
                    return;
                }
                Tab::Timers => {
                    self.ui_timers(ui, pal);
                    return;
                }
                Tab::Factions => {
                    self.ui_factions(ui, pal);
                    return;
                }
                Tab::Achievements => {
                    self.ui_achievements(ui, pal);
                    return;
                }
                Tab::Patches => {
                    self.ui_patch_notes(ui, pal);
                    return;
                }
                Tab::Spares => {
                    self.ui_spares(ui, pal);
                    return;
                }
                Tab::Exalts => {
                    self.ui_exalts(ui, pal);
                    return;
                }
                Tab::Potential => {
                    self.ui_potential(ui, pal);
                    return;
                }
                Tab::Reincarnation => {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.ui_reincarnation(ui, &pal));
                    return;
                }
                Tab::Gear => {
                    self.ui_gear(ui, pal);
                    return;
                }
                Tab::Fight => {
                    self.ui_fight(ui, pal);
                    return;
                }
                Tab::Stacking => {
                    self.ui_stacking(ui, pal);
                    return;
                }
                Tab::Fights => {
                    self.ui_fights(ui, pal);
                    return;
                }
                Tab::Kills => {
                    self.ui_kills(ui, pal);
                    return;
                }
                Tab::Log => {
                    self.ui_settings(ui, pal);
                    return;
                }
                Tab::Home => {
                    self.ui_home(ui, pal);
                    return;
                }
                Tab::Trip => {
                    self.ui_trip(ui, pal);
                    return;
                }
                Tab::Map => {
                    self.ui_map(ui, pal);
                    return;
                }
                Tab::Drops => {
                    self.ui_drops(ui, pal);
                    return;
                }
                Tab::Lockouts => {
                    self.ui_lockouts(ui, pal);
                    return;
                }
                Tab::LogSearch => {
                    self.ui_log_search(ui, &pal);
                    return;
                }
                Tab::Crawls => {
                    self.ui_crawl_compare(ui, pal);
                    return;
                }
                Tab::Character => {
                    self.ui_character(ui, pal);
                    return;
                }
                Tab::Tradeskills => {
                    self.ui_tradeskills(ui, pal);
                    return;
                }
                _ => {}
            }
            let vis = self.visible();
            ui.horizontal_wrapped(|ui| {
                ui.label("Filter:");
                ui.add(egui::TextEdit::singleline(&mut self.filter).desired_width(220.0).hint_text("item, quest, zone, NPC..."));
                ui.checkbox(&mut self.only_named, "Only items with a named quest");
                ui.checkbox(&mut self.show_reward_only, "Include reward-only items")
                    .on_hover_text("Items like Backpack or Ration that quests give out but never ask for");
                let n_ign = self.settings.ignored.len();
                if ui
                    .checkbox(&mut self.settings.hide_muted, format!("Hide items with alerts off ({n_ign})"))
                    .on_hover_text("Untick the Alert box on a row to stop alerts for that item")
                    .changed()
                {
                    self.save_settings();
                }
                if ui.small_button("Alerts-off list").clicked() {
                    self.show_ignored = !self.show_ignored;
                }
                let rows = self.view();
                let items: HashSet<_> = vis.iter().map(|&i| (&rows[i].character, &rows[i].item)).collect();
                ui.label(RichText::new(format!("{} items · {} rows", items.len(), vis.len())).weak());
            });
            ui.separator();

            if self.tab_history && self.hist_rows.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.heading("No loot recorded yet");
                    ui.add_space(8.0);
                    ui.label("Click Start watching log (top right) and play. Every quest item you loot is remembered here,");
                    ui.label("with how many times you've looted it, when, and on which character.");
                    ui.label(RichText::new("Repeat drops are answered from this history instantly - no lookup needed.").weak());
                });
                return;
            }
            if !self.tab_history && self.rows.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.heading("No quest items listed yet");
                    ui.add_space(8.0);
                    ui.label("1.  In game, type  /outputfile inventory  on each character.");
                    if cmd_button(ui, &pal, "/outputfile inventory") {
                        let ctx = ui.ctx().clone();
                        self.copy_command(&ctx, "/outputfile inventory");
                    }
                    ui.label("2.  Make sure your EverQuest Legends folder is set (Settings > Setup & folders).");
                    ui.label("3.  Click Scan inventory above.");
                    ui.add_space(8.0);
                    ui.label(RichText::new("To catch quest items as they drop: type /log on in game, then click Start watching log (top right).").weak());
                });
                return;
            }

            let mut clicked: Option<usize> = None;
            let mut ctx_ignore: Option<String> = None;
            let ign_names = self.settings.ignored.clone();
            let mut dbl: Option<usize> = None;
            let mut sort_click: Option<usize> = None;
            let gold = pal.item;
            let green = pal.reward;
            let amber = pal.amber;
            let fresh_bg = pal.fresh_bg;

            // stretch columns to fill wide windows (re-lays out when the width changes a lot)
            let total: f32 = COLS.iter().map(|c| c.1).sum::<f32>() + COLS.len() as f32 * 9.0;
            let stretch = (ui.available_width() / total).max(1.0);
            let bucket = (stretch * 8.0).round() as i32;
            egui::ScrollArea::horizontal().auto_shrink([false; 2]).show(ui, |ui| {
            let mut tb = TableBuilder::new(ui).id_salt(("tbl", self.tab_history, bucket)).striped(true).resizable(true).sense(egui::Sense::click()).cell_layout(egui::Layout::left_to_right(egui::Align::Center));
            tb = tb.column(Column::exact(46.0));
            for (i, (_, w)) in COLS.iter().enumerate() {
                let w = *w * stretch;
                let c = if i == 1 || i == 4 {
                    Column::initial(w).at_least(80.0).clip(true)
                } else {
                    Column::initial(w).at_least(30.0).clip(true)
                };
                tb = tb.column(c);
            }
            tb.header(24.0, |mut header| {
                header.col(|ui| {
                    ui.label(RichText::new("Alert").strong().color(pal.good))
                        .on_hover_text("Untick to stop popups/sounds for that item (it still shows here and in the feed)");
                });
                for (i, (name, _)) in COLS.iter().enumerate() {
                    let name = match (self.tab_history, i) {
                        (true, 0) => "Character(s)",
                        (true, 2) => "Looted",
                        (true, 3) => "Last looted",
                        _ => *name,
                    };
                    header.col(|ui| {
                        let arrow = match self.sort {
                            Some((c, false)) if c == i => " ▲",
                            Some((c, true)) if c == i => " ▼",
                            _ => "",
                        };
                        let hc = [pal.violet, gold, pal.orange, pal.weak, pal.quest, pal.pink, pal.orange, pal.teal, pal.amber, pal.weak][i];
                        if ui.add(egui::Label::new(RichText::new(format!("{name}{arrow}")).strong().color(hc)).sense(egui::Sense::click())).clicked() {
                            sort_click = Some(i);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(24.0, vis.len(), |mut row| {
                    let ri = vis[row.index()];
                    let r = &self.view()[ri];
                    row.set_selected(self.sel() == Some(ri));
                    row.col(|ui| {
                        let mut on = !ign_names.contains(&checklist::norm(&r.item));
                        if ui.checkbox(&mut on, "").on_hover_text(if on { "Alerts on - untick to mute this item" } else { "Alerts off - tick to turn back on" }).changed() {
                            ctx_ignore = Some(r.item.clone());
                        }
                    });
                    for c in 0..COLS.len() {
                        row.col(|ui| {
                            if r.fresh {
                                ui.painter().rect_filled(ui.max_rect().expand(2.0), 0.0, fresh_bg);
                            }
                            let txt = r.col(c);
                            if c == 1 {
                                self.item_icon(ui, &r.item, 20.0);
                            }
                            let mut rt = RichText::new(txt);
                            rt = match c {
                                0 => rt.color(pal.violet),
                                1 if ign_names.contains(&checklist::norm(&r.item)) => rt.color(pal.weak).italics(),
                                1 => rt.color(gold),
                                2 => rt.color(pal.orange),
                                3 if txt.starts_with("SOLD") || txt.contains("(sold") => rt.color(pal.warn),
                                3 => rt.color(pal.weak),
                                4 if !r.named => rt.color(amber).italics(),
                                4 => rt.color(pal.quest),
                                5 if r.role.starts_with("Reward") => rt.color(green),
                                5 if r.role.starts_with("Turn in +") => rt.color(pal.teal),
                                5 if r.role.starts_with("Turn in") => rt.color(pal.pink),
                                6 => rt.color(pal.orange),
                                7 => rt.color(pal.teal),
                                8 => rt.color(pal.amber),
                                9 => rt.color(pal.weak),
                                _ => rt,
                            };
                            let ek = match c {
                                1 => Some(sources::Ent::Item),
                                4 if r.named => Some(sources::Ent::Quest),
                                6 => Some(sources::Ent::Npc),
                                7 => Some(sources::Ent::Zone),
                                _ => None,
                            };
                            match ek {
                                Some(k) if !txt.trim().is_empty() && txt != "-" => {
                                    let name = if c == 1 { r.item.clone() } else { txt.split(" · ").next().unwrap_or(txt).to_string() };
                                    let resp = ui.add(egui::Label::new(rt).truncate().selectable(false).sense(egui::Sense::click()));
                                    self.ent_menu(resp, &name, k, &[]);
                                }
                                _ => {
                                    ui.add(egui::Label::new(rt).truncate().selectable(false).sense(egui::Sense::hover())).on_hover_text(txt);
                                }
                            }
                        });
                    }
                    let resp = row.response();
                    let item_name = r.item.clone();
                    resp.context_menu(|ui| {
                        let label = if ign_names.contains(&checklist::norm(&item_name)) { "Turn alerts back on" } else { "Turn off alerts" };
                        if ui.button(format!("{label}: {item_name}")).clicked() {
                            ctx_ignore = Some(item_name.clone());
                            ui.close_menu();
                        }
                    });
                    if resp.clicked() {
                        clicked = Some(ri);
                    }
                    if resp.double_clicked() {
                        dbl = Some(ri);
                    }
                });
            });
            });

            if let Some(i) = clicked {
                self.set_sel(Some(i));
            }
            if let Some(n) = ctx_ignore {
                self.toggle_ignore(&n);
            }
            if let Some(i) = dbl {
                if let Some(r) = self.view().get(i) {
                    let _ = open::that(&r.url);
                }
            }
            if let Some(c) = sort_click {
                self.sort = Some(match self.sort {
                    Some((p, rev)) if p == c => (c, !rev),
                    _ => (c, false),
                });
                let sel_key = self.sel().and_then(|i| self.view().get(i)).map(|r| (r.character.clone(), r.item.clone(), r.quest.clone()));
                self.apply_sort();
                let pos = sel_key.and_then(|k| self.view().iter().position(|r| (r.character.clone(), r.item.clone(), r.quest.clone()) == k));
                self.set_sel(pos);
            }
        });
    }
}
