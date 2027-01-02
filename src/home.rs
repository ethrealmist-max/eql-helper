//! Home screen (everything at a glance) and the Ctrl+K search window (find in the app, or search the EQL wiki).

use super::*;

/// What a Ctrl+K result does when picked.
#[derive(Clone)]
pub enum Jump {
    Quest(usize),
    Zone(String),
    Item(String),
    Tab(Tab),
    Search(String),
    /// look it up on the EQL wiki instead
    Wiki(String),
    Skill(String),
    Help(String),
    /// an achievement or key: the Achievements tab, searched for it
    Achievement(String),
    /// a raid: the Lockouts tab on that difficulty
    Raid(Option<u8>),
    /// a spell (index in the stacking spell list): the spell checker
    Spell(usize),
    /// a mob you've fought: Fight history, searched for it
    Fight(String),
}

#[derive(Clone)]
pub struct Hit {
    pub icon: &'static str,
    pub title: String,
    pub sub: String,
    pub jump: Jump,
    score: i32,
}

/// Darken the app behind the window `window` (its title). True when the dark part was clicked.
fn dim_behind(ctx: &egui::Context, window: &str) -> bool {
    let screen = ctx.screen_rect();
    let clicked = egui::Area::new(egui::Id::new((window, "dim")))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(110));
            ui.allocate_rect(screen, egui::Sense::click()).clicked()
        })
        .inner;
    // clicking the dark part brings it to the front, and egui remembers that: without this it would
    // cover the window the next time, and every click in the window would close it
    ctx.move_to_top(egui::LayerId::new(egui::Order::Foreground, egui::Id::new(window)));
    clicked
}

/// The results list: as tall as it needs to be, up to what fits (the window itself has no set height).
pub(crate) fn results_area(ui: &egui::Ui) -> egui::ScrollArea {
    let h = (ui.ctx().screen_rect().height() - 290.0).clamp(90.0, 420.0);
    egui::ScrollArea::vertical().max_height(h).min_scrolled_height(h)
}

/// One result in the search window: icon and name, with a small line under it.
pub(crate) fn result_row(ui: &mut egui::Ui, pal: Palette, icon: Option<heraldry::Icon>, caption: &str, sub: &str, sel: bool, w: f32) -> egui::Response {
    let mut job = egui::text::LayoutJob::default();
    job.append(caption, if icon.is_some() { 24. } else { 0. }, egui::TextFormat {
        font_id: egui::TextStyle::Button.resolve(ui.style()),
        color: if sel { pal.reward } else { ui.visuals().text_color() },
        ..Default::default()
    });
    let r = ui.add(egui::Button::new(job).fill(if sel { pal.accent.linear_multiply(0.18) } else { Color32::TRANSPARENT }).stroke(egui::Stroke::NONE).min_size(egui::vec2(w - 20.0, 26.0)));
    if let Some(icon) = icon {
        icon.draw(ui.painter(), r.rect.left_center() + egui::vec2(12., 0.), pal.item, pal.accent);
    }
    ui.horizontal(|ui| {
        ui.add_space(28.0);
        ui.label(RichText::new(sub).small().color(pal.weak));
    });
    r
}

/// Small fuzzy score: whole-word and prefix matches first, then substrings, then "all letters in order".
fn score(hay: &str, needle: &str) -> Option<i32> {
    let h = hay.to_lowercase();
    let n = needle.trim().to_lowercase();
    if n.is_empty() {
        return None;
    }
    if h == n {
        return Some(1000);
    }
    if h.starts_with(&n) {
        return Some(800 - h.len() as i32);
    }
    if let Some(i) = h.find(&n) {
        let word = i == 0 || !h.as_bytes()[i - 1].is_ascii_alphanumeric();
        return Some(if word { 600 } else { 400 } - i as i32 - h.len() as i32 / 4);
    }
    // every word of the needle somewhere
    let words: Vec<&str> = n.split_whitespace().collect();
    if words.len() > 1 && words.iter().all(|w| h.contains(w)) {
        return Some(300 - h.len() as i32 / 4);
    }
    // letters in order (typo-ish)
    let mut it = h.chars();
    if n.len() >= 3 && n.chars().filter(|c| !c.is_whitespace()).all(|c| it.any(|x| x == c)) {
        return Some(100 - h.len() as i32 / 2);
    }
    None
}

impl App {
    /// The next thing to do in a quest: (stage index, step index), skipping a stage's
    /// "talk" step once you've started that stage.
    pub(crate) fn next_step(&self, q: &quests::Quest) -> Option<(usize, usize)> {
        let dn = |si: usize, ti: usize| self.cl_progress.is_done(&quests::step_id(&q.id, si, ti));
        for (si, s) in q.stages.iter().enumerate() {
            if (0..s.steps.len()).all(|ti| dn(si, ti)) {
                continue;
            }
            let started = (0..s.steps.len()).any(|ti| dn(si, ti));
            if let Some(ti) = s.steps.iter().enumerate().find(|(ti, st)| !dn(si, *ti) && !(started && st.kind == "talk")).map(|(ti, _)| ti) {
                return Some((si, ti));
            }
            if let Some(ti) = (0..s.steps.len()).find(|ti| !dn(si, *ti)) {
                return Some((si, ti));
            }
        }
        None
    }

    /// Quests shown on Home: tracked ones, or (if none tracked) the ones you've started.
    pub(crate) fn home_quests(&self) -> (Vec<usize>, bool) {
        let tracked: Vec<usize> = self.settings.tracked.iter().filter_map(|id| self.qdata.quests.iter().position(|q| &q.id == id)).collect();
        if !tracked.is_empty() {
            return (tracked, true);
        }
        let started = self
            .qdata
            .quests
            .iter()
            .enumerate()
            .filter(|(_, q)| {
                let (d, t) = self.qdata.counts(q, &self.cl_progress);
                d > 0 && d < t
            })
            .map(|(i, _)| i)
            .collect();
        (started, false)
    }

    pub(crate) fn card<R>(ui: &mut egui::Ui, pal: &Palette, title: &str, col: Color32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        egui::Frame::none()
            .fill(pal.header_bg)
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .rounding(8.0)
            .inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                heraldry::heading(ui, title, col, ui.visuals().text_color(), 16.0);
                title_rule(ui, col);
                let _ = pal;
                add(ui)
            })
            .inner
    }

    pub(crate) fn ui_home(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let night = self.settings.night_mode;
        let mut go: Option<Jump> = None;
        let mut copied: Option<String> = None;
        egui::ScrollArea::vertical().id_salt("home").auto_shrink([false, false]).show(ui, |ui| {
            // Keep dense quest details legible without resizing tables on other pages.
            if let Some(font) = ui.style_mut().text_styles.get_mut(&egui::TextStyle::Small) {
                font.size = font.size.max(12.5);
            }
            self.guide_home(ui, pal, &mut go);
            self.ui_turnin_suggest(ui, &pal);
            self.swap_note(ui, &pal);
            // ---------------- who you are
            if !self.chr.name.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    if ui.add(egui::Label::new(RichText::new(format!("👤 {}", self.chr.name)).strong().size(16.0)).sense(egui::Sense::click())).on_hover_text("Click: your character page").clicked() {
                        go = Some(Jump::Tab(Tab::Character));
                    }
                    if let Some(l) = self.chr.level {
                        if ui.add(egui::Label::new(RichText::new(format!("Level {l}")).strong()).sense(egui::Sense::click())).on_hover_text("Click: your character page").clicked() {
                            go = Some(Jump::Tab(Tab::Character));
                        }
                    }
                    for c in &self.chr.classes {
                        let n = character::class_name(c);
                        if ui.add(egui::Label::new(RichText::new(format!("{} {c}", icons::class(&n))).color(class_color(&n, &pal, night))).sense(egui::Sense::click())).on_hover_text("Click: this class's epic").clicked() {
                            go = Some(match self.qdata.quests.iter().position(|q| q.kind == "epic" && q.class.eq_ignore_ascii_case(&n)) {
                                Some(qi) => Jump::Quest(qi),
                                None => Jump::Tab(Tab::Quests),
                            });
                        }
                    }
                    let (xp, known, _) = self.xp_now();
                    if known {
                        ui.add(egui::ProgressBar::new((xp.min(100.0) / 100.0) as f32).desired_width(140.0).text(format!("{:.1}%", xp.min(100.0))));
                    }
                    if let Some(h) = self.chr.xp_per_hour(history::now_secs()) {
                        ui.label(RichText::new(format!("{h:.1}%/hour")).small().color(pal.weak));
                    }
                    if ui.small_button("details").clicked() {
                        go = Some(Jump::Tab(Tab::Character));
                    }
                });
            }
            // ---------------- where you are + status
            ui.horizontal_wrapped(|ui| {
                match self.current_zone.clone() {
                    Some(z) => {
                        if self.ent(ui, &z, sources::Ent::Zone, RichText::new(format!("📍 {z}")).size(20.0).strong().color(pal.reward)).on_hover_text("Click: open the map").clicked() {
                            go = Some(Jump::Zone(z.clone()));
                        }
                        if let Some(t) = &self.zone_tier {
                            ui.label(RichText::new(t).strong().color(pal.violet));
                        }
                        if crate::heraldry::small_button(ui, "🗺 map").clicked() {
                            go = Some(Jump::Zone(z.clone()));
                        }
                    }
                    None => {
                        crate::heraldry::label(ui, RichText::new("📍 Zone unknown - start watching your log").size(18.0).color(pal.weak));
                    }
                }
                ui.add_space(16.0);
                let (t, c) = if self.watching.is_some() { ("👁 watching log", pal.good) } else { ("👁 not watching the log", pal.amber) };
                if ui.add(egui::Label::new(RichText::new(t).color(c)).sense(egui::Sense::click())).on_hover_text("Click: setup in Settings").clicked() {
                    self.set_sec = 0;
                    go = Some(Jump::Tab(Tab::Log));
                }
                ui.add_space(10.0);
                self.ui_scan_age(ui, &pal);
                ui.add_space(10.0);
                ui.label(RichText::new("Ctrl+K: find in app · Ctrl+Shift+K: search wiki").small().color(pal.weak));
                if ui.small_button("⚙ Customize").on_hover_text("Hide cards or change their order").clicked() {
                    self.home_custom = true;
                }
            });
            ui.add_space(8.0);

            let wide = ui.available_width() > 900.0;
            // every Home card, by id - shown in the order (and column) you chose
            let card = |id: &str, ui: &mut egui::Ui, this: &mut App, go: &mut Option<Jump>, cp: &mut Option<String>| {
                let _ = &cp;
                match id {
                "tracked" => {
                let (qs, tracked) = this.home_quests();
                let title = if tracked { format!("★ Tracked quests ({})", qs.len()) } else { "📜 Quests in progress".to_string() };
                Self::card(ui, &pal, &title, pal.amber, |ui| {
                    if qs.is_empty() {
                        ui.label(RichText::new("Nothing yet. Star (★) quests in the Quests tab to follow them here.").color(pal.weak));
                        if crate::heraldry::button(ui, "📜 Open Quests").clicked() {
                            *go = Some(Jump::Tab(Tab::Quests));
                        }
                    }
                    if !tracked && !qs.is_empty() {
                        ui.label(RichText::new("Tip: star (★) quests to choose what shows here.").small().color(pal.weak));
                    }
                    let mut chosen=None;
                    for qi in qs.iter().take(14) {
                        let q = &this.qdata.quests[*qi];
                        let (d, t) = this.qdata.counts(q, &this.cl_progress);
                        let cc = class_color(&q.class, &pal, night);
                        ui.horizontal(|ui| {
                            if d < t && ui.small_button(if this.settings.pinned_quest.as_ref()==Some(&q.id) {"Pinned"} else {"Pin"}).on_hover_text("Show this quest as your current objective").clicked() {
                                chosen = Some(q.id.clone());
                            }
                            this.quest_link(ui, &pal, &q.id, RichText::new(format!("{} {}", icons::class(&q.class), q.name)).strong().color(cc));
                            let frac = if t > 0 { d as f32 / t as f32 } else { 0.0 };
                            ui.add(egui::ProgressBar::new(frac).desired_width(150.0).text(format!("{d}/{t}")).fill(cc.linear_multiply(0.75)));
                        });
                        if let Some((si, ti)) = this.next_step(q) {
                            let s = &q.stages[si];
                            let st = &s.steps[ti];
                            let fetch = this.stage_fetches(q, si);
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(18.0);
                                let (icon, word) = icons::step(&st.kind);
                                ui.label(RichText::new(format!("next: {icon} {word}")).small().strong().color(pal.weak)).icon_tip(&format!("{icon} {word}"));
                                if this.linked_text_r(ui, &st.text.replace('→', "->"), |s| RichText::new(s).small(), pal.teal).map(|r| r.on_hover_text("Click: open the quest at this step").clicked()).unwrap_or(false) {
                                    *go = Some(Jump::Quest(*qi));
                                }
                                if let Some(z) = &st.zone {
                                    let here = this.current_zone.as_deref().map(|c| game::same_zone(c, z)).unwrap_or(false);
                                    if this.ent(ui, z, sources::Ent::Zone, RichText::new(if here { format!("📍 {z} (here)") } else { z.clone() }).small().color(if here { pal.reward } else { pal.teal })).on_hover_text("Click: open the map").clicked() {
                                        *go = Some(Jump::Zone(z.clone()));
                                    }
                                }
                                if let Some((label, coords, _)) = &st.way {
                                    if crate::heraldry::small_button(ui, RichText::new(format!("📍 {label}")).small()).on_hover_text(format!("/way {coords} - click to copy")).clicked() {
                                        *cp = Some(format!("/way {coords}"));
                                    }
                                }
                                if !fetch.is_empty() {
                                    ui.label(RichText::new("🏦 get").small().strong().color(pal.amber)).icon_tip("🏦 get");
                                    for f in &fetch {
                                        if this.ent(ui, &f.item, sources::Ent::Item, RichText::new(&f.item).small().strong().color(pal.amber)).on_hover_text("Click: find it in your inventory").clicked() {
                                            *go = Some(Jump::Item(f.item.clone()));
                                        }
                                    }
                                    ui.label(RichText::new("out of storage first").small().strong().color(pal.amber));
                                }
                            });
                        } else {
                            ui.label(RichText::new("   ✔ finished").small().color(pal.good));
                        }
                        ui.add_space(2.0);
                    }
                    if chosen.is_some() {this.settings.pinned_quest=chosen; this.save_settings();}
                });
                }
                "next" => {
                Self::card(ui, &pal, "🚩 Where to go next", pal.reward, |ui| {
                    ui.label(RichText::new("Zones ranked by what your quests need there now, your level and how far away they are.").small().color(pal.weak));
                    this.ui_where_next(ui, &pal, go);
                });

                }
                "classes" => {
                // ---------------- quests for your classes you haven't started
                let mine: Vec<usize> = this
                    .qdata
                    .quests
                    .iter()
                    .enumerate()
                    .filter(|(_, q)| this.quest_for_me(q) == Some(true) && q.kind != "ring" && !this.is_tracked(&q.id))
                    .filter(|(_, q)| this.qdata.counts(q, &this.cl_progress).0 == 0)
                    .map(|(i, _)| i)
                    .collect();
                if !mine.is_empty() {
                    Self::card(ui, &pal, &format!("🎯 For your classes ({})", this.chr.classes.join("/")), pal.violet, |ui| {
                        ui.label(RichText::new("Quests for your class combo you haven't started yet:").small().color(pal.weak));
                        for qi in mine.iter().take(8) {
                            let q = &this.qdata.quests[*qi];
                            ui.horizontal_wrapped(|ui| {
                                this.quest_link(ui, &pal, &q.id, RichText::new(format!("{} {}", icons::class(&q.class), q.name)).color(class_color(&q.class, &pal, night)));
                                match (this.chr.level, q.min_level) {
                                    (Some(l), Some(m)) if l < m => {
                                        ui.label(RichText::new(format!("level {m}+ (you're {l})")).small().color(pal.amber));
                                    }
                                    (_, Some(m)) => {
                                        ui.label(RichText::new(format!("level {m}+ ✔")).small().color(pal.good));
                                    }
                                    _ => {}
                                }
                            });
                        }
                    });
                }
                }
                "exports" => {
                    this.ui_exports_card(ui, &pal);
                }
                "problems" => {
                // a short summary; the full list with fixes is the 🚨 window (one place for every warning)
                let items = this.attention_cached();
                let n = items.iter().filter(|a| a.level > 0).count();
                let col = if items.iter().any(|a| a.level == 2) { pal.warn } else if n > 0 { pal.amber } else { pal.good };
                Self::card(ui, &pal, &if items.is_empty() { "✔ No problems".to_string() } else { format!("⚠ Needs your attention ({})", items.len()) }, col, |ui| {
                    if items.is_empty() {
                        ui.label(RichText::new("Setup, loot filter, storage and inventory all look fine.").color(pal.weak));
                        return;
                    }
                    for a in items.iter().take(5) {
                        let c = match a.level { 2 => pal.warn, 1 => pal.amber, _ => pal.weak };
                        if ui.add(egui::Label::new(RichText::new(format!("{} {}", a.icon, a.title)).small().color(c)).sense(egui::Sense::click())).on_hover_text(&a.detail).clicked() {
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("open_attn"), true));
                        }
                    }
                    if items.len() > 5 {
                        ui.label(RichText::new(format!("+{} more", items.len() - 5)).small().color(pal.weak));
                    }
                    if ui.button(RichText::new("Open the list and fix them").color(pal.accent)).clicked() {
                        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("open_attn"), true));
                    }
                });
                ui.add_space(8.0);
                }
                "here" => {
                if let Some(z) = this.current_zone.clone() {
                    let needs = this.zone_needs(&z);
                    Self::card(ui, &pal, &format!("🎯 Needed here ({})", needs.len()), pal.teal, |ui| {
                        if needs.is_empty() {
                            ui.label(RichText::new("Nothing for your quests in this zone.").color(pal.weak));
                        }
                        for (i, n) in needs.iter().take(10).enumerate() {
                            if i > 0 {
                                ui.add_space(2.0);
                                ui.separator();
                            }
                            // the item on its own line; how to get it and for which quest underneath, wrapping
                            ui.horizontal_wrapped(|ui| {
                                this.item_icon(ui, &n.item, 18.0);
                                if this.ent(ui, &n.item, sources::Ent::Item, RichText::new(&n.item).strong().color(pal.item)).on_hover_text("Click: open the quest that needs it").clicked() {
                                    if let Some(qi) = n.quests.first().and_then(|q| this.quest_index(&q.0)) {
                                        *go = Some(Jump::Quest(qi));
                                    }
                                }
                                if n.count > 1 {
                                    ui.label(RichText::new(format!("×{}", n.count)).small());
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(24.0);
                                if let Some(h) = n.how.first() {
                                    let (hi, hw) = icons::how(&h.how);
                                    ui.label(RichText::new(format!("{hi} {hw}{}", if h.mobs.is_empty() { "" } else { ":" })).small().color(pal.weak));
                                    for m in h.mobs.iter().take(2) {
                                        this.ent(ui, m, sources::Ent::Npc, RichText::new(m).small().color(pal.weak));
                                    }
                                }
                                for q in n.quests.iter() {
                                    if let Some(qi) = this.quest_index(&q.0) {
                                        if ui.add(egui::Label::new(RichText::new(&q.0).small().color(pal.teal)).sense(egui::Sense::click())).on_hover_text("Click: open the quest").clicked() {
                                            *go = Some(Jump::Quest(qi));
                                        }
                                    }
                                }
                            });
                        }
                        if needs.len() > 10 {
                            ui.label(RichText::new(format!("+{} more - see the side panel in Quests", needs.len() - 10)).small().color(pal.weak));
                        }
                        ui.horizontal(|ui| {
                            if crate::heraldry::small_button(ui, "🗺 Show on map").clicked() {
                                *go = Some(Jump::Zone(z.clone()));
                            }
                            if crate::heraldry::small_button(ui, "🚩 Plan a trip").clicked() {
                                *go = Some(Jump::Tab(Tab::Trip));
                            }
                        });
                    });
                    ui.add_space(8.0);
                }
                }
                "lockouts" => {
                {
                    let now = history::now_secs();
                    let next = lockouts::weekly_reset_after(now);
                    let locked: Vec<&lockouts::Kill> = this.lockouts.live().filter(|k| k.at >= next - 7 * 86400).collect();
                    let ready = locked.iter().filter(|k| this.bonus_ready(k.at) <= now).count();
                    ui.horizontal_wrapped(|ui| {
                        if ui.add(egui::Label::new(RichText::new(format!("⏳ Raid reset in {}", lockouts::dur(next - now))).strong().color(pal.teal)).sense(egui::Sense::click())).on_hover_text("Click: raid lockouts").clicked() {
                            *go = Some(Jump::Tab(Tab::Lockouts));
                        }
                        if !locked.is_empty() {
                            ui.label(RichText::new(format!("· {} boss(es) locked", locked.len())).color(pal.amber));
                        }
                        if ready > 0 {
                            ui.label(RichText::new(format!("· {ready} bonus loot ready")).strong().color(pal.good));
                        }
                        if ui.small_button("lockouts").clicked() {
                            *go = Some(Jump::Tab(Tab::Lockouts));
                        }
                    });
                    ui.add_space(8.0);
                }
                }
                "loot" => {
                let recent: Vec<&Row> = this.hist_rows.iter().filter(|r| !r.quest.is_empty() && !r.quest.starts_with('(')).take(6).collect();
                if !recent.is_empty() {
                    Self::card(ui, &pal, "🎒 Recent quest loot", pal.item, |ui| {
                        for r in recent {
                            ui.horizontal_wrapped(|ui| {
                                if this.ent(ui, &r.item, sources::Ent::Item, RichText::new(&r.item).strong().color(pal.item)).on_hover_text("Click: find it in your inventory").clicked() {
                                    *go = Some(Jump::Item(r.item.clone()));
                                }
                                this.quest_link(ui, &pal, &r.quest, RichText::new(&r.quest).small().color(pal.weak));
                            });
                        }
                    });
                }
                }
                "achieve" => {
                    let near = this.ach_nearly_done(5);
                    if !near.is_empty() {
                        Self::card(ui, &pal, "🏆 Achievements almost done", pal.reward, |ui| {
                            for (name, f, txt) in near {
                                ui.horizontal(|ui| {
                                    ui.add(egui::ProgressBar::new(f).desired_width(90.0).text(txt));
                                    if this.ach_link(ui, &name, RichText::new(&name).color(pal.item)).clicked() {
                                        *go = Some(Jump::Achievement(name.clone()));
                                    }
                                });
                            }
                            if ui.small_button("all achievements").clicked() {
                                *go = Some(Jump::Tab(Tab::Achievements));
                            }
                        });
                    }
                }
                "keys" => {
                    let missing = this.keys_missing();
                    if !missing.is_empty() {
                        Self::card(ui, &pal, "🔑 Keys still to get", pal.amber, |ui| {
                            for (name, have, total) in missing {
                                ui.horizontal_wrapped(|ui| {
                                    if this.ach_link(ui, &name, RichText::new(format!("○ {name}")).color(ui.visuals().text_color())).clicked() {
                                        *go = Some(Jump::Achievement(name.clone()));
                                    }
                                    if total > 1 {
                                        ui.label(RichText::new(format!("{have}/{total} parts")).small().color(pal.weak));
                                    }
                                });
                            }
                            if ui.small_button("keys & achievements").clicked() {
                                *go = Some(Jump::Tab(Tab::Achievements));
                            }
                        });
                    }
                }
                "patch" => {
                    // a summary of the newest patch (always), plus any other unread ones
                    if let Some(latest) = this.patch.notes.first().cloned() {
                        let unread = this.patch.unread();
                        let title = if unread > 0 { format!("📰 Patch notes · {unread} new") } else { "📰 Latest patch".to_string() };
                        Self::card(ui, &pal, &title, pal.accent, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let t = format!("{}{}  {}", if latest.read { "" } else { "🆕 " }, latest.date, latest.title);
                                if ui.add(egui::Label::new(RichText::new(t).strong().color(if latest.read { ui.visuals().text_color() } else { pal.reward })).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Click: read the whole patch").clicked() {
                                    *go = Some(Jump::Tab(Tab::Patches));
                                }
                                let n: usize = latest.sections.iter().map(|s| s.1.len()).sum();
                                ui.label(RichText::new(format!("{n} changes")).small().color(pal.weak));
                            });
                            // what it touches: "General 8 · Veeshan's Peak 2 · Epic Quests 3"
                            let topics: Vec<String> = latest.sections.iter().filter(|s| !s.0.is_empty()).map(|s| format!("{} {}", s.0, s.1.len())).collect();
                            if !topics.is_empty() {
                                ui.label(RichText::new(topics.join(" · ")).small().color(pal.teal));
                            }
                            // the first few changes, top-level points only
                            let mut shown = 0;
                            for (_, ls) in &latest.sections {
                                for l in ls.iter().filter(|l| !l.starts_with(' ')) {
                                    if shown >= 4 {
                                        break;
                                    }
                                    let short: String = if l.chars().count() > 140 { format!("{}...", l.chars().take(137).collect::<String>()) } else { l.clone() };
                                    ui.horizontal_wrapped(|ui| {
                                        let weak = pal.weak;
                                        this.linked_text(ui, &short, |s| RichText::new(s).small().color(weak), pal.teal);
                                    });
                                    shown += 1;
                                }
                            }
                            // other unread patches
                            let others: Vec<String> = this.patch.notes.iter().skip(1).filter(|n| !n.read).take(3).map(|n| format!("🆕 {}  {}", n.date, n.title)).collect();
                            for o in others {
                                if ui.add(egui::Label::new(RichText::new(o).small().color(pal.reward)).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    *go = Some(Jump::Tab(Tab::Patches));
                                }
                            }
                            if ui.small_button("all patch notes").clicked() {
                                *go = Some(Jump::Tab(Tab::Patches));
                            }
                        });
                    }
                }
                "raids" => {
                    let open = this.memo("raids_unfinished", 3000, |a| a.raids_unfinished());
                    if !open.is_empty() {
                        Self::card(ui, &pal, "🗡 Raids left this week", pal.teal, |ui| {
                            ui.label(RichText::new("Raids you started on a difficulty but haven't finished:").small().color(pal.weak));
                            for (group, d, left) in open {
                                ui.horizontal_wrapped(|ui| {
                                    let r = ui.add(egui::Label::new(RichText::new(format!("{group} - {}", lockouts::diff_label(d))).strong().color(pal.amber)).sense(egui::Sense::click()));
                                    if r.on_hover_text("Click: open Lockouts on this difficulty").clicked() {
                                        *go = Some(Jump::Raid(Some(d)));
                                    }
                                    ui.label(RichText::new("left:").small().color(pal.weak));
                                    for (i, b) in left.iter().enumerate() {
                                        let txt = if i + 1 < left.len() { format!("{b},") } else { b.clone() };
                                        if this.ent(ui, b, sources::Ent::Npc, RichText::new(txt).small()).on_hover_text("Click: open Lockouts").clicked() {
                                            *go = Some(Jump::Raid(Some(d)));
                                        }
                                    }
                                });
                            }
                            if ui.small_button("lockouts").clicked() {
                                *go = Some(Jump::Tab(Tab::Lockouts));
                            }
                        });
                    }
                }
                    _ => {}
                }
            };
            let column = |ui: &mut egui::Ui, this: &mut App, ids: Vec<String>, go: &mut Option<Jump>, cp: &mut Option<String>| {
                let shown: Vec<String> = ids.into_iter().filter(|i| !this.settings.home_hidden.contains(i)).collect();
                for id in shown.iter() {
                    let before = ui.min_rect().height();
                    card(id, ui, this, go, cp);
                    let h = ui.min_rect().height() - before;
                    // remember how tall each card was, to balance the columns next frame
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(("home_card_h", id.as_str())), h));
                    if h > 1.0 {
                        ui.add_space(8.0);
                    }
                }
            };
            let (mut lc, mut rc) = (self.settings.home_left.clone(), self.settings.home_right.clone());
            if wide && self.settings.home_balance {
                // keep your order (left and right taken in turn), but put each card in the shorter column
                let mut order = Vec::new();
                for i in 0..lc.len().max(rc.len()) {
                    if let Some(x) = lc.get(i) {
                        order.push(x.clone());
                    }
                    if let Some(x) = rc.get(i) {
                        order.push(x.clone());
                    }
                }
                let (mut hl, mut hr) = (0.0_f32, 0.0_f32);
                let (mut nl, mut nr) = (Vec::new(), Vec::new());
                for id in order {
                    if self.settings.home_hidden.contains(&id) {
                        continue;
                    }
                    let h: f32 = ui.ctx().data(|d| d.get_temp(egui::Id::new(("home_card_h", id.as_str())))).unwrap_or(160.0);
                    if h <= 1.0 {
                        // shows nothing right now
                        nl.push(id);
                        continue;
                    }
                    if hl <= hr {
                        hl += h + 8.0;
                        nl.push(id);
                    } else {
                        hr += h + 8.0;
                        nr.push(id);
                    }
                }
                lc = nl;
                rc = nr;
            }
            if wide {
                ui.columns(2, |cols| {
                    column(&mut cols[0], self, lc, &mut go, &mut copied);
                    column(&mut cols[1], self, rc, &mut go, &mut copied);
                });
            } else {
                column(ui, self, lc.into_iter().chain(rc).collect(), &mut go, &mut copied);
            }
        });
        if let Some(c) = copied {
            let ctx = ui.ctx().clone();
            self.copy_command(&ctx, &c);
        }
        if let Some(j) = go {
            self.jump(j);
        }
    }

    pub(crate) fn jump(&mut self, j: Jump) {
        match j {
            Jump::Quest(qi) => {
                self.qsel = qi;
                self.set_tab(Tab::Quests);
            }
            Jump::Help(t) => {
                self.help_topic.clear();
                self.help_jump = Some(t);
                self.help_scrolled = false;
                self.help_focus = true;
                self.help_open = true;
            }
            Jump::Skill(sk) => {
                self.settings.ts_focus = Some(sk);
                self.save_settings();
                self.set_tab(Tab::Tradeskills);
            }
            Jump::Search(s) => {
                self.cmdk_q = s;
                self.open_search(false);
            }
            Jump::Wiki(s) => {
                self.cmdk_q = s;
                self.open_search(true);
                self.wiki_find.start = true;
            }
            Jump::Zone(z) => {
                self.map_zone = Some(z);
                self.set_tab(Tab::Map);
            }
            Jump::Item(i) => {
                self.filter = i;
                self.set_tab(Tab::Inventory);
            }
            Jump::Tab(t) => self.set_tab(t),
            Jump::Achievement(name) => {
                self.ach_search = name;
                self.ach_show = crate::achievements::Show::All;
                self.set_tab(Tab::Achievements);
            }
            Jump::Raid(d) => {
                self.settings.lo_diff = d;
                self.save_settings();
                self.set_tab(Tab::Lockouts);
            }
            Jump::Spell(i) => {
                if let Some(v) = stackrules::db().list.get(i) {
                    self.stack_ui.harm = v.sp.g == 0;
                    self.stack_ui.check_q = v.sp.n.clone();
                    self.stack_ui.check_sel = Some(i);
                }
                self.set_tab(Tab::Stacking);
            }
            Jump::Fight(m) => {
                self.combat_ui.search = m;
                self.combat_ui.sel = None;
                self.set_tab(Tab::Fights);
            }
        }
    }

    // ------------------------------------------------------------------ Ctrl+K
    fn cmdk_hits(&self, needle: &str) -> Vec<Hit> {
        let mut hits: Vec<Hit> = Vec::new();
        let push = |icon: &'static str, title: String, sub: String, jump: Jump, bonus: i32, hits: &mut Vec<Hit>| {
            if let Some(s) = score(&title, needle) {
                hits.push(Hit { icon, title, sub, jump, score: s + bonus });
            }
        };
        let tabs: &[(&str, Tab, &'static str)] = &[
            ("Home - at a glance", Tab::Home, "🏠"),
            ("Patch Notes", Tab::Patches, "📰"),
            ("This Session - coin, motes, fragments, loot", Tab::Session, "⏱"),
            ("Quest Checklists", Tab::Quests, "📜"),
            ("Drops by Zone", Tab::Checklist, "☑"),
            ("Trip Planner", Tab::Trip, "🚩"),
            ("Plane of Sky", Tab::Sky, "☁"),
            ("Achievements & Keys", Tab::Achievements, "🏆"),
            ("Quest Items (inventory)", Tab::Inventory, "🎒"),
            ("Spare Quest Items", Tab::Spares, "♻"),
            ("Loot History", Tab::History, "🎒"),
            ("Drop Rates", Tab::Drops, "📊"),
            ("Character overview, experience, AAs", Tab::Character, "👤"),
            ("Gear loadouts", Tab::Gear, "🎽"),
            ("Gear Optimizer - best gear you own", Tab::Optimizer, "⚖"),
            ("Buffs & spell stacking", Tab::Stacking, "🔮"),
            ("Potential - motes and fragments", Tab::Potential, "✨"),
            ("Factions", Tab::Factions, "⚖"),
            ("Tradeskills - what to make next", Tab::Tradeskills, "⚒"),
            ("Damage Meter / DPS", Tab::Fight, "⚔"),
            ("Fight History", Tab::Fights, "📜"),
            ("Kill Tracker", Tab::Kills, "💀"),
            ("Named spawn timers / respawns", Tab::Spawns, "⏱"),
            ("Raid lockouts / instances", Tab::Lockouts, "⏳"),
            ("Zone Map", Tab::Map, "📍"),
            ("Leveling Route", Tab::Route, "🗺"),
            ("Game Time & Timers", Tab::Timers, "⏰"),
            ("Settings, backups & log", Tab::Log, "⚙"),
        ];
        for (n, t, i) in tabs {
            push(i, n.to_string(), "screen".into(), Jump::Tab(*t), 50, &mut hits);
        }
        let mut seen: HashSet<String> = HashSet::new();
        for (qi, q) in self.qdata.quests.iter().enumerate() {
            push(icons::class(&q.class), q.name.clone(), format!("quest · {}", q.class), Jump::Quest(qi), 100, &mut hits);
            for s in &q.stages {
                for st in &s.steps {
                    if let Some(it) = &st.item {
                        if seen.insert(format!("i{}{}", qi, it.to_lowercase())) {
                            push("📦", it.clone(), format!("{} · {}", q.name, s.name), Jump::Quest(qi), 0, &mut hits);
                        }
                    }
                    if let Some(n) = &st.npc {
                        if seen.insert(format!("n{}{}", qi, n.to_lowercase())) {
                            push("💬", n.clone(), format!("NPC · {}{}", q.name, st.zone.as_ref().map(|z| format!(" · {z}")).unwrap_or_default()), Jump::Quest(qi), 0, &mut hits);
                        }
                    }
                    for (m, z) in st.kill_list() {
                        if seen.insert(format!("m{}{}", qi, m.to_lowercase())) {
                            push("⚔", m.clone(), format!("kill for {}{}", q.name, z.map(|z| format!(" · {z}")).unwrap_or_default()), Jump::Quest(qi), -20, &mut hits);
                        }
                    }
                }
            }
        }
        // ground spawns your quests use
        for (qi, q) in self.qdata.quests.iter().enumerate() {
            for s in &q.stages {
                for st in &s.steps {
                    for h in st.how.iter().filter(|h| h.how == "ground") {
                        let it = st.item.clone().unwrap_or_default();
                        if !it.is_empty() && seen.insert(format!("g{}", it.to_lowercase())) {
                            push("✨", it, format!("ground spawn{} · {}", h.zone.as_ref().map(|z| format!(" in {z}")).unwrap_or_default(), q.name), Jump::Quest(qi), 0, &mut hits);
                        }
                    }
                }
            }
        }
        // tradeskill recipes (Kunark era) - only once you've typed a few letters
        if needle.len() >= 3 {
            for r in tradeskills::data().recipes.iter().filter(|r| r.kunark) {
                push("⚒", r.name.clone(), format!("{} recipe · trivial {}", r.skill, r.trivial.unwrap_or(0)), Jump::Skill(r.skill.clone()), -10, &mut hits);
            }
        }
        let mut zones: Vec<String> = self.qdata.zones.keys().cloned().collect();
        zones.extend(self.map_files.keys().cloned());
        zones.sort();
        zones.dedup_by(|a, b| game::same_zone(a, b));
        for z in zones {
            push("🗺", z.clone(), "zone · map".into(), Jump::Zone(z), 20, &mut hits);
        }
        let mut items: HashMap<String, (u32, String)> = HashMap::new();
        for r in &self.rows {
            let e = items.entry(r.item.clone()).or_insert((0, String::new()));
            e.0 += r.count.parse::<u32>().unwrap_or(1);
            if e.1.is_empty() {
                e.1 = format!("{} · {}", r.character, r.location);
            }
        }
        for (it, (n, wh)) in items {
            push("🎒", it, format!("in your stuff ×{n} · {wh}"), Jump::Item(String::new()), 10, &mut hits);
        }
        // spells (EQL's own spell data) - after a few letters
        if needle.trim().len() >= 3 {
            let d = stackrules::db();
            let mut seen_sp: HashSet<String> = HashSet::new();
            for (i, v) in d.list.iter().enumerate() {
                if v.sp.p == 0 || !seen_sp.insert(v.sp.n.to_lowercase()) {
                    continue;
                }
                push("🔮", v.sp.n.clone(), format!("spell · {} · check how it stacks", if v.sp.g != 0 { "beneficial" } else { "detrimental" }), Jump::Spell(i), -15, &mut hits);
            }
            // mobs you've fought
            let mut fought: HashMap<String, u32> = HashMap::new();
            for f in &self.combat.history {
                *fought.entry(f.enemy.clone()).or_insert(0) += 1;
            }
            for (m, n) in fought {
                push("⚔", m.clone(), format!("you fought it {n} time{}", if n == 1 { "" } else { "s" }), Jump::Fight(m), -25, &mut hits);
            }
        }
        // inventory hits filter by their own name
        for h in hits.iter_mut() {
            if let Jump::Item(s) = &mut h.jump {
                if s.is_empty() {
                    *s = h.title.clone();
                }
            }
        }
        hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.title.cmp(&b.title)));
        hits.truncate(40);
        if !needle.trim().is_empty() {
            hits.push(Hit { icon: "📖", title: format!("Search the EQL wiki for \"{}\"", needle.trim()), sub: "Not in the app? Look it up online at eqlwiki.com".into(), jump: Jump::Wiki(needle.trim().into()), score: 0 });
        }
        hits
    }

    pub(crate) fn ui_cmdk(&mut self, ctx: &egui::Context, pal: Palette) {
        // the one with Shift first: plain Ctrl+K would take it too
        for (mods, wiki) in [(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, true), (egui::Modifiers::COMMAND, false)] {
            if ctx.input_mut(|i| i.consume_key(mods, egui::Key::K)) {
                if self.cmdk_open && self.wiki_find.on == wiki {
                    self.cmdk_open = false;
                } else {
                    self.open_search(wiki);
                }
            }
        }
        if !self.cmdk_open {
            return;
        }
        // only search again when the text changes (the list is big)
        let on_wiki = self.wiki_find.on;
        if !on_wiki && (self.cmdk_cache.0 != self.cmdk_q || self.cmdk_cache.1.is_none()) {
            let h = self.cmdk_hits(&self.cmdk_q.clone());
            self.cmdk_cache = (self.cmdk_q.clone(), Some(h));
        }
        let hits = if on_wiki { Vec::new() } else { self.cmdk_cache.1.clone().unwrap_or_default() };
        let (up, down, enter, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if esc {
            self.cmdk_open = false;
            return;
        }
        if down && !hits.is_empty() {
            self.cmdk_sel = (self.cmdk_sel + 1).min(hits.len() - 1);
        }
        if up && !on_wiki {
            self.cmdk_sel = self.cmdk_sel.saturating_sub(1);
        }
        let mut pick: Option<Jump> = if enter { hits.get(self.cmdk_sel).map(|h| h.jump.clone()) } else { None };
        let screen = ctx.screen_rect();
        let w = (screen.width() * 0.6).clamp(420.0, 720.0);
        if dim_behind(ctx, "cmdk") {
            self.cmdk_open = false;
        }
        egui::Window::new("cmdk")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .order(egui::Order::Foreground)
            .fixed_size([w, 0.0])
            .anchor(egui::Align2::CENTER_TOP, [0.0, 70.0])
            .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::same(12.0)).rounding(10.0))
            .show(ctx, |ui| {
                // which search this is
                ui.horizontal(|ui| {
                    for (wiki, icon, name, color, keys) in [(false, heraldry::Icon::Search, "Find in App", pal.quest, "Ctrl+K"), (true, heraldry::Icon::Book, "Search EQL Wiki", pal.teal, "Ctrl+Shift+K")] {
                        if icon.control(ui, name, color, on_wiki == wiki, egui::vec2(w / 2.0 - 14.0, 32.0)).on_hover_text(keys).clicked() && on_wiki != wiki {
                            self.open_search(wiki);
                        }
                    }
                });
                ui.label(
                    RichText::new(if on_wiki { "Searches eqlwiki.com online. Pages open in your web browser." } else { "Searches only what's already in EQL Helper: your quests, items, zones and screens." })
                        .small()
                        .color(pal.weak),
                );
                let mut search = std::mem::take(&mut self.wiki_find.start);
                ui.horizontal(|ui| {
                    let hint = if on_wiki { "An item, quest, NPC, zone or topic..." } else { "Find a quest, item, NPC, mob, zone, spell or screen..." };
                    let te = ui.add(egui::TextEdit::singleline(&mut self.cmdk_q).hint_text(hint).desired_width(w - if on_wiki { 110.0 } else { 28.0 }).font(egui::TextStyle::Heading));
                    if on_wiki && ui.add_enabled(!self.cmdk_q.trim().is_empty(), egui::Button::new("Search")).clicked() {
                        search = true;
                    }
                    if self.cmdk_focus {
                        te.request_focus();
                        self.cmdk_focus = false;
                    }
                    if te.changed() {
                        self.cmdk_sel = 0;
                    }
                });
                ui.separator();
                if on_wiki {
                    self.ui_wiki_find(ui, pal, w, search || enter);
                    return;
                }
                if self.cmdk_q.trim().is_empty() {
                    ui.label(RichText::new("Type to search. Up / Down to move, Enter to open, Esc to close.").color(pal.weak));
                } else if hits.len() == 1 {
                    ui.label(RichText::new("Nothing in the app matches.").color(pal.weak));
                }
                results_area(ui).show(ui, |ui| {
                    for (i, h) in hits.iter().enumerate() {
                        let sel = i == self.cmdk_sel;
                        use heraldry::Icon;
                        let icon = match &h.jump {
                            Jump::Tab(t) => Some(Icon::tab(*t)),
                            Jump::Zone(_) => Some(Icon::Pin),
                            Jump::Item(_) => Some(Icon::Section(Section::Items)),
                            Jump::Search(_) => Some(Icon::Search),
                            Jump::Wiki(_) => Some(Icon::Book),
                            Jump::Skill(_) => Some(Icon::Hammer),
                            Jump::Help(_) => Some(Icon::Help),
                            Jump::Achievement(_) => Some(Icon::Trophy),
                            Jump::Raid(_) => Some(Icon::Castle),
                            Jump::Spell(_) => Some(Icon::Spark),
                            Jump::Fight(_) => Some(Icon::Section(Section::Combat)),
                            Jump::Quest(_) => None, // retain class-specific markers
                        };
                        let caption = if icon.is_some() { h.title.clone() } else { format!("{}  {}", h.icon, h.title) };
                        let r = result_row(ui, pal, icon, &caption, &h.sub, sel, w);
                        if sel && (up || down) {
                            r.scroll_to_me(None);
                        }
                        if r.clicked() {
                            pick = Some(h.jump.clone());
                        }
                    }
                });
            });
        if let Some(j) = pick {
            self.cmdk_open = false;
            self.jump(j);
        }
    }
}


pub const HOME_CARDS: [(&str, &str); 12] = [
    ("tracked", "★ Tracked quests"),
    ("next", "🚩 Where to go next"),
    ("classes", "🎯 For your classes"),
    ("problems", "⚠ Problems"),
    ("here", "🎯 Needed here"),
    ("lockouts", "⏳ Raid lockouts"),
    ("loot", "🎒 Recent quest loot"),
    ("achieve", "🏆 Achievements almost done"),
    ("keys", "🔑 Keys still to get"),
    ("raids", "🗡 Raids left this week"),
    ("patch", "📰 Patch notes summary"),
    ("exports", "📋 Your game exports"),
];

impl App {
    pub(crate) fn ui_home_custom(&mut self, ctx: &egui::Context) {
        if !self.home_custom {
            return;
        }
        let pal = self.pal;
        let mut open = true;
        let mut changed = false;
        // make sure every card is in one of the columns
        for (id, _) in HOME_CARDS {
            if !self.settings.home_left.iter().any(|x| x == id) && !self.settings.home_right.iter().any(|x| x == id) {
                if id == "patch" {
                    self.settings.home_right.insert(0, id.to_string());
                } else {
                    self.settings.home_right.push(id.to_string());
                }
            }
        }
        egui::Window::new("⚙ Customize Home").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(RichText::new("Tick what to show; arrows change the order, ⇄ moves a card to the other column.").small().color(pal.weak));
            ui.columns(2, |cols| {
                for (ci, title) in [(0usize, "Left column"), (1, "Right column")] {
                    let ui = &mut cols[ci];
                    ui.label(RichText::new(title).strong());
                    let list = if ci == 0 { self.settings.home_left.clone() } else { self.settings.home_right.clone() };
                    for (i, id) in list.iter().enumerate() {
                        let name = HOME_CARDS.iter().find(|c| c.0 == id).map(|c| c.1).unwrap_or(id.as_str());
                        ui.horizontal(|ui| {
                            let mut on = !self.settings.home_hidden.contains(id);
                            if ui.checkbox(&mut on, name).changed() {
                                if on {
                                    self.settings.home_hidden.remove(id);
                                } else {
                                    self.settings.home_hidden.insert(id.clone());
                                }
                                changed = true;
                            }
                            let col = if ci == 0 { &mut self.settings.home_left } else { &mut self.settings.home_right };
                            if i > 0 && ui.small_button("⬆").clicked() {
                                col.swap(i, i - 1);
                                changed = true;
                            }
                            if i + 1 < list.len() && ui.small_button("⬇").clicked() {
                                col.swap(i, i + 1);
                                changed = true;
                            }
                            if ui.small_button("⇄").on_hover_text("Move to the other column").clicked() {
                                let v = col.remove(i);
                                if ci == 0 { self.settings.home_right.push(v) } else { self.settings.home_left.push(v) }
                                changed = true;
                            }
                        });
                    }
                }
            });
            if ui
                .checkbox(&mut self.settings.home_balance, "Balance the columns automatically")
                .on_hover_text("Keeps your order, but puts each card in whichever column is shorter so the two sides stay even. Off: the columns are exactly as you set them here.")
                .changed()
            {
                changed = true;
            }
            if ui.button("↺ Back to the default layout").clicked() {
                self.settings.home_hidden.clear();
                self.settings.home_left = ["tracked", "next", "classes"].iter().map(|s| s.to_string()).collect();
                self.settings.home_right = ["problems", "here", "lockouts", "loot"].iter().map(|s| s.to_string()).collect();
                changed = true;
            }
        });
        if changed {
            self.save_settings();
        }
        if !open {
            self.home_custom = false;
        }
    }
}

#[cfg(test)]
mod search_window_tests {
    use super::*;

    #[test]
    fn clicks_inside_dont_close_it() {
        let ctx = egui::Context::default();
        let mut t = 0.0;
        // show the window for a click at `pos`: (the dark part was clicked, the button was clicked)
        let mut click = |pos: egui::Pos2| {
            let mut got = (false, false);
            let press = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            for events in [vec![], vec![egui::Event::PointerMoved(pos)], vec![press(true)], vec![press(false)], vec![]] {
                t += 0.1;
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), time: Some(t), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    got.0 |= dim_behind(ctx, "test window");
                    egui::Window::new("test window").title_bar(false).order(egui::Order::Foreground).fixed_pos([200.0, 200.0]).show(ctx, |ui| {
                        got.1 |= ui.add_sized([200.0, 100.0], egui::Button::new("x")).clicked();
                    });
                });
            }
            // closed for a moment
            for _ in 0..3 {
                t += 0.1;
                let _ = ctx.run(egui::RawInput { time: Some(t), ..Default::default() }, |_| {});
            }
            got
        };
        let (inside, outside) = (egui::pos2(300.0, 260.0), egui::pos2(20.0, 20.0));
        for _ in 0..3 {
            assert_eq!(click(inside), (false, true));
            assert_eq!(click(outside), (true, false));
        }
    }
}
