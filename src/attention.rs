//! One place for everything that needs you: a flashing badge in the top bar that opens a list.

use super::*;

#[derive(Clone)]
pub struct Attn {
    /// what kind of notice it is (stays the same when its numbers change)
    pub key: String,
    /// 2 = act now (you could lose an item), 1 = soon, 0 = tidy-up
    pub level: u8,
    pub icon: &'static str,
    pub title: String,
    pub detail: String,
    pub fix: Fix,
}

#[derive(Clone)]
pub enum Fix {
    Tab(Tab),
    Copy(&'static str),
    Scan,
    Watch,
    LfMerge,
    Setup,
    WikiName,
    None,
}

impl App {
    pub(crate) fn attention_all(&self) -> Vec<Attn> {
        let mut v: Vec<Attn> = Vec::new();
        let sp = self.setup_problems();
        if sp > 0 {
            v.push(Attn { key: "setup".into(),  level: 1, icon: "🔧", title: format!("Setup isn't finished ({sp} thing(s) missing)"), detail: "Open the setup checklist - every line has a fix button".into(), fix: Fix::Setup });
        }
        if self.settings.wiki_name.is_empty() && !self.settings.offline {
            v.push(Attn { key: "wikiname".into(), level: 1, icon: "🌐", title: "The EQL wiki needs a username".into(), detail: "Since December 31 the wiki only answers apps that sign in. Until you add a name, quest updates, item stats and wiki patch notes can't be downloaded".into(), fix: Fix::WikiName });
        }
        let lf = self.lf_conflicts();
        if !lf.is_empty() {
            let names: Vec<String> = lf.iter().take(4).map(|x| x.0.clone()).collect();
            v.push(Attn { key: "lootfilter".into(), 
                level: 2,
                icon: "⚠",
                title: format!("Your loot filter would sell or skip {} quest item(s)", lf.len()),
                detail: format!("{}{} - make a merge file and MERGE it in game (Edit Filters)", names.join(", "), if lf.len() > 4 { ", ..." } else { "" }),
                fix: Fix::LfMerge,
            });
        }
        let fetch = self.all_fetches(true);
        if !fetch.is_empty() {
            v.push(Attn { key: "storage".into(), 
                level: 1,
                icon: "🏦",
                title: format!("{} hand-in item(s) are in storage", fetch.len()),
                detail: fetch
                    .iter()
                    .take(8)
                    .map(|f| {
                        let to = match (&f.npc, &f.zone) {
                            (Some(n), Some(z)) => format!(" -> {n} in {z}"),
                            (Some(n), None) => format!(" -> {n}"),
                            (None, Some(z)) => format!(" -> {z}"),
                            _ => String::new(),
                        };
                        format!("{} from {}{to} ({})", f.item, f.from.join(", "), f.quest)
                    })
                    .chain((fetch.len() > 8).then(|| format!("and {} more", fetch.len() - 8)))
                    .collect::<Vec<_>>()
                    .join("\n"),
                fix: Fix::Tab(Tab::Inventory),
            });
        }
        if self.watching.is_none() {
            v.push(Attn { key: "watch".into(),  level: 1, icon: "👁", title: "Not watching your log".into(), detail: "Loot, zones, sales and auto-scan only work while the log is watched".into(), fix: Fix::Watch });
        }
        match &self.scan_info {
            None => v.push(Attn { key: "scan_never".into(),  level: 1, icon: "📦", title: "Inventory never scanned".into(), detail: "Type /outputfile inventory in game - it's picked up automatically".into(), fix: Fix::Copy("/outputfile inventory") }),
            Some(si) => {
                if self.new_inv_file && !self.busy {
                    v.push(Attn { key: "scan_new".into(),  level: 1, icon: "📦", title: "New inventory file not scanned yet".into(), detail: "Scan it so check-offs and storage reminders are right".into(), fix: Fix::Scan });
                } else if history::now_secs() - si.file_time > 2 * 86400 {
                    v.push(Attn { key: "scan_old".into(),  level: 0, icon: "📦", title: format!("Inventory scan is {}", ago(si.file_time)), detail: "Type /outputfile inventory in game for a fresh one".into(), fix: Fix::Copy("/outputfile inventory") });
                }
                if !si.hoard || !si.depot {
                    let missing: Vec<&str> = [(!si.hoard).then_some("Dragon's Hoard"), (!si.depot).then_some("Tradeskill Depot")].into_iter().flatten().collect();
                    v.push(Attn { key: "hoard".into(), 
                        level: 0,
                        icon: "🏦",
                        title: format!("{} not in your last scan", missing.join(" & ")),
                        detail: "Open it in game, then /outputfile inventory (ignore if it's empty)".into(),
                        fix: Fix::Copy("/outputfile inventory"),
                    });
                }
            }
        }
        for id in &self.settings.tracked {
            if let Some(q) = self.qdata.quests.iter().find(|q| &q.id == id) {
                if let Some((n, lines)) = quests::looks_thin(q) {
                    v.push(Attn { key: format!("thin:{}", q.id), level: 0, icon: "📜", title: format!("{} may be incomplete", q.name), detail: format!("{n} steps here, its wiki checklist has {lines} - update quest data"), fix: Fix::Tab(Tab::Log) });
                }
            }
        }
        if self.qd_busy {
            v.push(Attn { key: "questdata".into(),  level: 0, icon: "📥", title: "Updating quest data from the wiki...".into(), detail: "Pages your quests use were changed on the EQL wiki - rebuilding in the background".into(), fix: Fix::None });
        }
        v.sort_by(|a, b| b.level.cmp(&a.level));
        v
    }

    /// Is this notice dismissed (until it changes) or put off (for 24 hours)?
    pub(crate) fn attn_hidden(&self, a: &Attn) -> bool {
        match self.settings.attn_hidden.get(&a.key) {
            Some((until, sig)) => {
                if *until > 0 {
                    history::now_secs() < *until
                } else {
                    // dismissed: stays hidden until what it says changes
                    *sig == attn_sig(a)
                }
            }
            None => false,
        }
    }

    /// The notices you haven't dismissed or put off.
    pub(crate) fn attention_items(&self) -> Vec<Attn> {
        self.attention_all().into_iter().filter(|a| !self.attn_hidden(a)).collect()
    }

    /// attention_items, worked out at most once a second (it's asked for every frame).
    pub(crate) fn attention_cached(&self) -> Vec<Attn> {
        if let Some((t, v)) = self.attn_cache.borrow().as_ref() {
            if t.elapsed() < Duration::from_millis(1000) {
                return v.clone();
            }
        }
        let v = self.attention_items();
        *self.attn_cache.borrow_mut() = Some((Instant::now(), v.clone()));
        v
    }

    /// Top-bar badge: hard to miss when something could cost you an item.
    pub(crate) fn ui_attention_badge(&mut self, ui: &mut egui::Ui) {
        let items = self.attention_cached();
        let n = items.iter().filter(|a| a.level > 0).count();
        if items.is_empty() {
            crate::heraldry::label(ui, RichText::new("✔ all good").color(self.pal.good)).on_hover_text("Nothing needs your attention");
            return;
        }
        let urgent = items.iter().any(|a| a.level == 2);
        let t = ui.input(|i| i.time);
        let pulse = ((t * if urgent { 4.0 } else { 2.0 }).sin() * 0.5 + 0.5) as f32;
        if n > 0 {
            // a gentle pulse: ~8 frames a second is plenty (each frame costs CPU while you play)
            ui.ctx().request_repaint_after(Duration::from_millis(120));
        }
        let (base, bright) = if urgent { (Color32::from_rgb(150, 20, 30), Color32::from_rgb(235, 50, 60)) } else if n > 0 { (Color32::from_rgb(140, 80, 10), Color32::from_rgb(230, 150, 30)) } else { (Color32::from_rgb(70, 70, 80), Color32::from_rgb(90, 90, 100)) };
        let border = if n > 0 { lerp_col(base, bright, pulse) } else { bright };
        let label = if n > 0 { format!("{n} need{} attention", if n == 1 { "s" } else { "" }) } else { items.len().to_string() };
        let icon = if n > 0 { crate::heraldry::Icon::Alert } else { crate::heraldry::Icon::Bell };
        let response = icon.control(ui, &label, base, true, egui::vec2(0.,32.));
        ui.painter().rect_stroke(response.rect, 6., egui::Stroke::new(2.0_f32, border));
        if response.on_hover_text(items.iter().map(|a| format!("{} {}", a.icon, a.title)).collect::<Vec<_>>().join("\n")).clicked() {
            self.attn_open = !self.attn_open;
        }
    }

    pub(crate) fn ui_attention_window(&mut self, ctx: &egui::Context) {
        if !self.attn_open {
            return;
        }
        let pal = self.pal;
        let all = self.attention_all();
        let show_hidden: bool = ctx.data(|d| d.get_temp(egui::Id::new("attn_show_hidden"))).unwrap_or(false);
        let hidden: Vec<Attn> = all.iter().filter(|a| self.attn_hidden(a)).cloned().collect();
        let items: Vec<Attn> = all.iter().filter(|a| show_hidden || !self.attn_hidden(a)).cloned().collect();
        let mut open = true;
        let mut act: Option<Fix> = None;
        // (key, Some(until) = put off until then / None = dismiss until it changes / unhide)
        let mut hide: Option<(Attn, i64)> = None;
        let mut unhide: Option<String> = None;
        let mut toggle_hidden = false;
        egui::Window::new(RichText::new("🚨 Needs your attention").strong())
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(520.0)
            .anchor(egui::Align2::RIGHT_TOP, [-12.0, 60.0])
            .show(ctx, |ui| {
                if items.is_empty() {
                    crate::heraldry::label(ui, RichText::new("✔ Nothing right now").color(pal.good));
                }
                if !hidden.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{} dismissed or put off", hidden.len())).small().color(pal.weak));
                        if ui.small_button(if show_hidden { "hide them" } else { "show them" }).clicked() {
                            toggle_hidden = true;
                        }
                    });
                }
                for a in &items {
                    let col = match a.level {
                        2 => pal.warn,
                        1 => pal.amber,
                        _ => pal.weak,
                    };
                    let is_hidden = self.attn_hidden(a);
                    let col = if is_hidden { pal.weak } else { col };
                    egui::Frame::none().fill(col.linear_multiply(0.08)).stroke(egui::Stroke::new(1.0_f32, col.linear_multiply(0.6))).rounding(6.0).inner_margin(8.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{} {}", a.icon, a.title)).strong().color(col));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {

                                let fix = match &a.fix {
                                    Fix::Tab(_) => Some("Show me"),
                                    Fix::Copy(_) => Some("📋 Copy command"),
                                    Fix::Scan => Some("Scan now"),
                                    Fix::Watch => Some("▶ Watch log"),
                                    Fix::LfMerge => Some("📋 Make merge file"),
                                    Fix::Setup => Some("🔧 Open checklist"),
                                    Fix::WikiName => Some("Add a username"),
                                    Fix::None => None,
                                };
                                if let Some(f) = fix {
                                    if ui.button(f).clicked() {
                                        act = Some(a.fix.clone());
                                    }
                                }
                            });
                        });
                        self.linked_row(ui, &a.detail, |s| RichText::new(s).small());
                        // dismiss / put off, on their own line so the title isn't squeezed
                        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 22.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if is_hidden {
                                if ui.small_button("↩ Bring back").clicked() {
                                    unhide = Some(a.key.clone());
                                }
                            } else {
                                if ui.small_button("✖ Dismiss").on_hover_text("Hide it - it comes back only if it changes (e.g. a new item)").clicked() {
                                    hide = Some((a.clone(), 0));
                                }
                                if crate::heraldry::small_button(ui, "⏰ Remind me in 24h").clicked() {
                                    hide = Some((a.clone(), history::now_secs() + 86400));
                                }
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            });
        if !open {
            self.attn_open = false;
        }
        if toggle_hidden {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("attn_show_hidden"), !show_hidden));
        }
        if let Some((a, until)) = hide {
            self.settings.attn_hidden.insert(a.key.clone(), (until, attn_sig(&a)));
            *self.attn_cache.borrow_mut() = None;
            self.save_settings();
        }
        if let Some(k) = unhide {
            self.settings.attn_hidden.remove(&k);
            *self.attn_cache.borrow_mut() = None;
            self.save_settings();
        }
        match act {
            Some(Fix::Tab(t)) => {
                self.set_tab(t);
                self.attn_open = false;
            }
            Some(Fix::Copy(c)) => self.copy_command(ctx, c),
            Some(Fix::Scan) => self.scan_clicked(ctx),
            Some(Fix::Watch) => self.toggle_watch(ctx),
            Some(Fix::WikiName) => {
                self.set_sec = 3;
                self.set_tab(Tab::Log);
                self.attn_open = false;
            }
            Some(Fix::Setup) => {
                self.setup_open = true;
                self.attn_open = false;
            }
            Some(Fix::LfMerge) => {
                self.open_lf_merge();
                self.attn_open = false;
            }
            _ => {}
        }
    }
}

/// What a notice says, so a dismissed one comes back when it changes (a new item, a new count).
fn attn_sig(a: &Attn) -> String {
    format!("{}|{}", a.title, a.detail)
}

fn lerp_col(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}
