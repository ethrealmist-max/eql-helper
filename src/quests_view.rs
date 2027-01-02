//! Quest screens: quest checklists, quest steps, drops by zone, the leveling route and "needed here".

use super::*;

fn step_disclosure(ui: &mut egui::Ui, pal: &Palette, open: bool, key: egui::Id) {
    let text = if open { "Hide Details" } else { "Details" };
    if ui.add(egui::Button::new(RichText::new(text).size(12.).color(pal.accent)).frame(false))
        .on_hover_text("Locations, sources, and how to complete this step").clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(key, !open));
    }
}

impl App {
    fn step_destination(&self, ui: &mut egui::Ui, pal: &Palette, st: &quests::Step, copied: &mut Option<String>) {
        let mut zones = st.zones();
        let here = |z: &str| self.current_zone.as_deref().is_some_and(|a|game::same_zone(a,z));
        zones.sort_by_key(|z| !here(z));
        ui.horizontal_wrapped(|ui| {
            for (i, &z) in zones.iter().enumerate() {
                if i>0 { ui.weak("or"); }
                let local = here(z);
                let color = if local {pal.good} else {pal.item};
                if i==0 {
                    crate::heraldry::label(ui,RichText::new(if local {"📍 You’re here"} else {"📍 Go to"}).color(color));
                }
                self.ent(ui,z,sources::Ent::Zone,RichText::new(game::clean_zone(z)).strong().color(color));
                if st.zone.as_deref()==Some(z) {
                    if let Some(area)=&st.area {ui.weak(format!("· {area}"));}
                }
            }
            if zones.is_empty() {
                if let Some(area)=&st.area {
                    crate::heraldry::label(ui, RichText::new(format!("📍 {area}")).color(pal.item));
                } else if st.way.is_none() {
                    ui.weak("No destination listed");
                }
            }
            let name=st.npc.as_deref().or_else(||st.way.as_ref().map(|w|w.0.as_str())).unwrap_or("");
            let destination=st.zone.as_deref().or_else(|| if zones.len()==1 {Some(zones[0])} else {None});
            if destination.is_some() || st.way.is_some() {
                if let Some(pick)=self.best_way(name,destination,st.way.as_ref(),st.way_note.as_deref()) {
                    let cmd=format!("/way {}",pick.coords);
                    let confidence=match pick.level {0=>"",1=>" · TAKP",_=>" · estimate"};
                    let label=if zones.len()>1 {
                        format!("Copy /way · {}{confidence}", destination.unwrap_or(&pick.label))
                    } else {format!("Copy /way{confidence}")};
                    let tip=format!("{}  ·  {}\n{cmd}\n{}\n{}\nPaste into game chat.",pick.label,destination.unwrap_or(""),pick.srcs.join(" + "),pick.conflict.as_deref().unwrap_or(""));
                    if ui.button(RichText::new(label).color(if pick.level==0 {pal.good}else{pal.amber})).on_hover_text(tip).clicked(){
                        *copied=Some(cmd);
                    }
                    if pick.conflict.is_some(){ui.label(RichText::new("Sources disagree").small().color(pal.amber));}
                }
            }
        });
    }

    pub(crate) fn ui_quests(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let night = self.settings.night_mode;
        let mut toggles: Vec<(String, bool)> = Vec::new();
        let mut copied: Option<String> = None;
        let mut select: Option<usize> = None;
        let mut star: Option<String> = None;
        let mut track_click = false;
        // a sub-quest / parent link clicked last frame
        if let Some(i) = ui.ctx().data_mut(|d| d.remove_temp::<usize>(egui::Id::new("q_jump"))) {
            if i < self.qdata.quests.len() {
                self.qsel = i;
            }
        }
        self.ui_turnin_suggest(ui, &pal);

        let list_w = (ui.available_width() * 0.28).clamp(240.0, 355.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(list_w);
                ui.spacing_mut().item_spacing.y = 4.;
                ui.horizontal(|ui| {
                    let reserve = if self.q_search.is_empty() { 0.0 } else { 52.0 };
                    ui.add(egui::TextEdit::singleline(&mut self.q_search)
                        .hint_text("Search quests, items, NPCs or zones")
                        .desired_width(list_w - reserve - 10.0));
                    if !self.q_search.is_empty() && ui.small_button("Clear").clicked() {
                        self.q_search.clear();
                    }
                });
                let filter_id = ui.id().with("quest-list-filter");
                let mut filter = ui.data(|d| d.get_temp::<u8>(filter_id)).unwrap_or(0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for (value, label, hint) in [
                        (0, "All", "Show every quest"),
                        (1, "My Classes", "Your classes and quests open to everyone. Run /who to refresh."),
                        (2, "Tracked", "Star a quest to add it here"),
                    ] {
                        let active = filter == value;
                        let ink = if active { nav::tab_ink(pal.accent) } else { ui.visuals().text_color() };
                        let mut button = egui::Button::new(RichText::new(label).color(ink)).rounding(6.);
                        if active { button = button.fill(pal.accent); }
                        if ui.add(button).on_hover_text(hint).clicked() { filter = value; }
                    }
                });
                ui.data_mut(|d| d.insert_temp(filter_id, filter));
                ui.separator();
                if filter == 1 && self.chr.classes.is_empty() {
                    ui.weak("Run /who to filter by class.");
                }
                let mut matches = 0;
                let mut scroll = egui::ScrollArea::vertical().id_salt(("qlist",filter));
                let search_id = filter_id.with("search");
                let changed = ui.data_mut(|d| {
                    let changed = d.get_temp::<String>(search_id).as_ref() != Some(&self.q_search);
                    if changed { d.insert_temp(search_id,self.q_search.clone()); }
                    changed
                });
                if changed { scroll = scroll.vertical_scroll_offset(0.0); }
                scroll.max_height(ui.available_height()).show(ui, |ui| {
                    let needle = self.q_search.trim().to_lowercase();
                    let selected_id = filter_id.with("visible-quest");
                    let reveal = needle.is_empty() && ui.data_mut(|d| {
                        let changed = d.get_temp::<usize>(selected_id) != Some(self.qsel);
                        d.insert_temp(selected_id, self.qsel);
                        changed
                    });
                    if needle.is_empty() && filter != 1 {
                        let next: Vec<_> = self.qdata.quests.iter().enumerate()
                            .filter(|(_,q)| self.is_tracked(&q.id))
                            .filter_map(|(i,q)| self.current_step(q).map(|(si,ti)| (i,q,si,ti)))
                            .collect();
                        if !next.is_empty() {
                            egui::CollapsingHeader::new(RichText::new(format!("Next Up · {}",next.len())).strong().color(pal.amber))
                                .id_salt(("next-up",filter))
                                .default_open(filter==2)
                                .show(ui, |ui| {
                                    for (i,q,si,ti) in next {
                                        let stage=&q.stages[si];
                                        let step=&stage.steps[ti];
                                        if ui.selectable_label(self.qsel==i,RichText::new(&q.name).strong()).clicked() {
                                            select=Some(i);
                                        }
                                        let summary = RichText::new(format!("{} · {}",stage.name,step.text)).color(pal.weak);
                                        if ui.add(egui::Label::new(summary).wrap().sense(egui::Sense::click())).clicked() {
                                            select = Some(i);
                                        }
                                        ui.add_space(4.0);
                                    }
                                });
                            ui.separator();
                        }
                    }
                    for (title, epic, access) in [("IKSAR CLASS QUESTS", false, false), ("ZONE ACCESS & KEYS", false, true), ("EPIC 1.0", true, false)] {
                        if access && !self.qdata.quests.iter().any(|q| q.kind == "access") {
                            continue;
                        }
                        let mut heading = false;
                        for (class, idxs) in quests::group_by_class(&self.qdata, epic) {
                            // sub-quests (the Monk robe quests) show indented under their parent instead
                            let idxs: Vec<usize> = idxs.into_iter().filter(|i| self.qdata.quests[*i].parent.is_none() && (epic || (self.qdata.quests[*i].kind == "access") == access)).collect();
                            let idxs: Vec<usize> = idxs
                                .into_iter()
                                .flat_map(|i| {
                                    let id = self.qdata.quests[i].id.clone();
                                    std::iter::once(i).chain(self.qdata.quests.iter().enumerate().filter(move |(_, c)| c.parent.as_deref() == Some(id.as_str())).map(|(ci, _)| ci))
                                })
                                .collect();
                            let cc = class_color(&class, &pal, night);
                            let shown: Vec<usize> = idxs
                                .into_iter()
                                .filter(|&i| {
                                    let q = &self.qdata.quests[i];
                                    if filter==2 && !self.is_tracked(&q.id) {return false;}
                                    if filter==1 && self.quest_for_me(q)==Some(false) {return false;}
                                    needle.is_empty()
                                        || q.class.to_lowercase().contains(&needle)
                                        || q.rewards.iter().any(|r|r.to_lowercase().contains(&needle))
                                        || q.stages.iter().any(|s| s.name.to_lowercase().contains(&needle) ||
                                            s.steps.iter().any(|st| [st.item.as_deref(),st.npc.as_deref()].into_iter().flatten().any(|v| v.to_lowercase().contains(&needle))))
                                        || q.name.to_lowercase().contains(&needle)
                                        || q.stages.iter().any(|s| s.steps.iter().any(|st| st.text.to_lowercase().contains(&needle) || st.zone.as_deref().unwrap_or("").to_lowercase().contains(&needle)))
                                })
                                .collect();
                            if shown.is_empty() {
                                continue;
                            }
                            if !heading {
                                if matches > 0 { ui.add_space(9.0); }
                                ui.label(RichText::new(title).strong().color(pal.weak));
                                heading = true;
                            }
                            matches += shown.len();
                            if !epic && !access {
                                ui.add_space(3.0);
                                crate::heraldry::label(ui, RichText::new(format!("{} {class}",icons::class(&class))).strong().color(cc));
                            }
                            for i in shown {
                                let q = &self.qdata.quests[i];
                                let (d, t) = self.qdata.counts(q, &self.cl_progress);
                                let mine = self.quest_for_me(q) == Some(true) && q.kind != "ring";
                                let low = match (self.chr.level, q.min_level) {
                                    (Some(l), Some(m)) if l < m => format!("  (lvl {m}+)"),
                                    _ => String::new(),
                                };
                                let sub = q.parent.is_some();
                                let selected = self.qsel == i;
                                let color = if selected { nav::tab_ink(pal.accent) } else if d==t && t>0 {pal.good}
                                    else if mine {cc} else {ui.visuals().text_color()};
                                let name = if epic && !sub {&q.class} else {&q.name};
                                let label = if sub { format!("› {name}") } else {format!("{name}{low}")};
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x=3.0;
                                    if sub {ui.add_space(14.0);}
                                    if self.star_button(ui,&pal,&q.id) {star=Some(q.id.clone());}
                                    let progress=format!("{d}/{t}");
                                    let font=egui::FontId::proportional(12.0);
                                    let pw=ui.fonts(|f| f.layout_no_wrap(progress.clone(),font.clone(),color).size().x)+12.;
                                    let width=ui.available_width();
                                    let mut text=RichText::new(label).color(color);
                                    if sub {text=text.small();}
                                    if selected || mine {text=text.strong();}
                                    let job=egui::WidgetText::from(text).into_galley(ui,Some(egui::TextWrapMode::Wrap),(width-pw-16.).max(45.),egui::TextStyle::Body);
                                    let height=(job.size().y+8.).max(26.);
                                    let (rect,r)=ui.allocate_exact_size(egui::vec2(width,height),egui::Sense::click());
                                    if selected && reveal { r.scroll_to_me(Some(egui::Align::Center)); }
                                    let p=ui.painter();
                                    if selected || r.hovered() || r.has_focus() {
                                        p.rect_filled(rect,5.,if selected {pal.accent} else {ui.visuals().widgets.hovered.bg_fill});
                                    }
                                    p.galley(egui::pos2(rect.left()+8.,rect.center().y-job.size().y/2.),job,color);
                                    p.text(rect.right_center()-egui::vec2(5.,0.),egui::Align2::RIGHT_CENTER,&progress,font,
                                        if selected {color} else if d==t && t>0 {pal.good} else {pal.weak});
                                    r.widget_info(||egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel,true,selected,format!("{} {progress}",q.name)));
                                    if r.on_hover_text(format!("{} · {} · {progress} steps",q.name,q.class)).clicked(){select=Some(i);}
                                });
                            }
                        }
                    }
                    if matches==0 {
                        ui.weak(if filter==2 && needle.is_empty() {"Star a quest in All to track it here."} else {"No matching quests. Try All or clear the search."});
                    }
                });
            });
            ui.separator();
            // ---------- right: selected quest
            ui.vertical(|ui| {
                // heads-ups about all your quests (loot filter, storage) in their own box, apart from the quest
                {
                    // only what this quest needs; everything else lives in the 🚨 list at the top
                    let qname = self.qdata.quests.get(self.qsel).map(|q| q.name.clone()).unwrap_or_default();
                    let warn_box = |ui: &mut egui::Ui| {
                        self.ui_lf_conflicts(ui, &pal, Some(&qname));
                        self.ui_fetch_summary(ui, &pal, Some(&qname));
                    };
                    let probe = ui.ctx().memory(|m| m.data.get_temp::<bool>(egui::Id::new("q_warn_any")).unwrap_or(true));
                    if probe {
                        let r = egui::Frame::none().fill(pal.amber.linear_multiply(0.05)).stroke(egui::Stroke::new(1.0_f32, pal.amber.linear_multiply(0.5))).rounding(8.0).inner_margin(egui::Margin::symmetric(10.0, 6.0)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let before = ui.min_rect().height();
                            warn_box(ui);
                            ui.min_rect().height() > before + 1.0
                        });
                        ui.ctx().memory_mut(|m| m.data.insert_temp(egui::Id::new("q_warn_any"), r.inner));
                        ui.add_space(6.0);
                    } else {
                        // nothing to warn about last frame: check again without the box
                        let before = ui.min_rect().height();
                        warn_box(ui);
                        let any = ui.min_rect().height() > before + 1.0;
                        ui.ctx().memory_mut(|m| m.data.insert_temp(egui::Id::new("q_warn_any"), any));
                    }
                }
                let Some(q) = self.qdata.quests.get(self.qsel).cloned() else { return };
                let cc = class_color(&q.class, &pal, night);
                let target = self.current_step(&q);
                let focus_id = egui::Id::new(("quest-focus", &q.id));
                let mut jump = false;
                // Keep the quest and controls visible while steps scroll.
                egui::Frame::none()
                    .fill(pal.header_bg)
                    .stroke(egui::Stroke::new(1.0_f32, pal.weak.gamma_multiply(0.32)))
                    .rounding(8.0)
                    .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                    .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    sourcing::quest_menu(ui, &pal, &q, RichText::new(format!("{} {}", icons::class(&q.class), q.name)).size(19.0).strong().color(ui.visuals().strong_text_color()));
                });
                let (d,t)=self.qdata.counts(&q,&self.cl_progress);
                let frac=d as f32 / t.max(1) as f32;
                ui.horizontal_wrapped(|ui|{
                    ui.label(RichText::new(format!("{d} / {t} steps")).strong().color(pal.weak))
                        .on_hover_text("Loot and inventory scans can complete steps automatically. A stage reward completes that stage and all earlier stages.");
                    if let Some((si, ti)) = target {
                        jump = crate::heraldry::button(ui, RichText::new("🎯 Jump to Step").color(pal.item))
                            .on_hover_text(format!("Go to stage {}, step {}", si+1, ti+1)).clicked();
                    }
                    let width = ui.available_size_before_wrap().x;
                    if width > 35. {
                        ui.add(egui::ProgressBar::new(frac).desired_width(width-4.).desired_height(5.).fill(cc));
                    }
                });
                ui.horizontal_wrapped(|ui|{
                    let on=self.is_tracked(&q.id);
                    if ui.add(egui::Button::new(RichText::new(if on {"★ Tracking"} else {"★ Track"}).color(if on {pal.amber}else{pal.accent})))
                        .on_hover_text("Show this quest in Tracked and on the HUD").clicked(){ track_click=true; }
                    self.note_button(ui,&q.id,&q.name);
                    ui.checkbox(&mut self.q_hide_done, "Hide Completed");
                        if ui
                            .checkbox(&mut self.settings.steps_open, "Expand Details")
                            .on_hover_text("Open every step's details (where to go, /way buttons, what to kill). Off: each step shows one line and ⏵ details opens it")
                            .changed()
                        {
                            // forget the steps opened or closed one by one
                            let g = ui.ctx().data(|d| d.get_temp::<u64>(egui::Id::new("step_gen")).unwrap_or(0));
                            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("step_gen"), g + 1));
                            self.save_settings();
                        }
                });
                });
                ui.add_space(5.0);
                // Hold the target through the stage opening animation.
                let now = ui.input(|i| i.time);
                if let Some((si, ti)) = target {
                    ui.data_mut(|d| {
                        let previous = d.get_temp::<(usize,usize)>(focus_id);
                        if jump || previous.is_some_and(|old| old != (si,ti)) || previous.is_none() && si > 0 {
                            d.insert_temp(focus_id.with("until"), now + 0.30);
                        }
                        d.insert_temp(focus_id,(si,ti));
                    });
                } else {
                    ui.data_mut(|d| d.remove::<(usize,usize)>(focus_id));
                }
                let reveal_step = ui.data(|d| d.get_temp::<f64>(focus_id.with("until"))).is_some_and(|end| now < end);
                egui::ScrollArea::vertical().id_salt(("qsteps", self.qsel)).max_height(ui.available_height()).auto_shrink([false;2]).show(ui, |ui| {
                // what it is, your guild standing, where it's written up
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(icons::quest_kind(&q.kind)).color(cc));
                    ui.label(RichText::new(format!("{} · {}", q.class, match q.kind.as_str() { "epic" => "Epic 1.0", "armor" => "armor quest", "ring" => "Chardok ring quest (any class)", "access" => "Zone access · All classes", _ => "class quest" })).color(pal.weak));
                    sourcing::source_icons(ui, &pal, &sourcing::quest_page(&q), sources::Ent::Quest, &{
                        let page = sourcing::quest_page(&q);
                        let mut k = vec![(format!("{page} (eqlwiki)"), q.url.clone())];
                        if let Some(z) = &q.zam {
                            k.push((format!("{page} (Allakhazam)"), z.clone()));
                        }
                        k
                    });
                    if q.kind != "epic" {
                        if let Some(g) = factions::guild_for(&q.class) {
                            match self.fac_value(g) {
                                Some(v) => {
                                    let (c, lvl) = factions::con(v);
                                    ui.label(RichText::new(format!("{g}: {c} ({v:+})")).color(self.con_color(lvl, &pal))).on_hover_text("Your guild faction, from your /outputfile faction export");
                                }
                                None => {
                                    ui.label(RichText::new(format!("{g} · Faction unknown")).small().color(pal.weak))
                                        .on_hover_text("Type /outputfile faction in game to show your guild standing.");
                                }
                            }
                        }
                    }
                });
                self.note_line(ui, &q.id, 0.0);

                // what you get for it: small pictures, one wrapped line
                let rewards: Vec<String> = if q.rewards.is_empty() { q.stages.last().and_then(|s| s.reward.clone()).into_iter().collect() } else { q.rewards.clone() };
                let show_rewards = |ui: &mut egui::Ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        crate::heraldry::label(ui,RichText::new(if rewards.len() == 1 { "🎁 Reward" } else { "🎁 Rewards" }).strong().color(pal.reward));
                        for (i, r) in rewards.iter().enumerate() {
                            if i > 0 {
                                ui.label(RichText::new("·").color(pal.weak));
                            }
                            self.item_icon(ui, r, 20.0);
                            self.ent(ui, r, sources::Ent::Item, RichText::new(r).color(pal.item));
                        }
                    });
                };
                if rewards.len()>3 {
                    egui::CollapsingHeader::new(RichText::new(format!("Rewards ({})",rewards.len())).color(pal.reward))
                        .id_salt(("quest-rewards",&q.id)).show(ui,show_rewards);
                } else if !rewards.is_empty() {
                    show_rewards(ui);
                }
                self.ui_quest_checks(ui, &pal, &q);
                self.ui_combo(ui, &pal, &q.id);
                self.ui_subquests(ui, &pal, &q);
                self.ui_before(ui, &pal, &q);
                ui.add_space(5.);
                ui.separator();
                ui.add_space(4.);
                    let first_open = target.map(|(si,_)| si);
                    for (si, s) in q.stages.iter().enumerate() {
                        let sd = (0..s.steps.len()).filter(|&ti| self.cl_progress.is_done(&quests::step_id(&q.id, si, ti))).count();
                        let reward = s.reward.as_ref().filter(|r| !r.trim().eq_ignore_ascii_case(s.name.trim())).map(|r| format!("  ·  {r}")).unwrap_or_default();
                        let fstat: Vec<(Option<bool>, String, String)> = s.factions.iter().map(|r| { let (m, t) = self.req_status(r); (m, t, r.text.clone()) }).collect();
                        let fmark = if fstat.iter().any(|f| f.0 == Some(false)) { "   ⚠ faction" } else if !fstat.is_empty() && fstat.iter().all(|f| f.0 == Some(true)) { "   faction ✔" } else if !fstat.is_empty() { "   faction?" } else { "" };
                        ui.add_space(4.0);
                        let current = if Some(si)==first_open && sd>0 {"  ·  In Progress"} else {""};
                        let head = RichText::new(format!("{}. {}{}   {}/{}{current}{fmark}", si + 1, s.name, reward, sd, s.steps.len()))
                            .strong()
                            .color(if sd == s.steps.len() { pal.good } else if Some(si)==first_open { pal.quest } else {ui.visuals().text_color()});
                        egui::CollapsingHeader::new(head)
                            .id_salt((&q.id, si))
                            .open((reveal_step && Some(si) == first_open).then_some(true))
                            .default_open(Some(si) == first_open || (first_open.is_none() && si == 0))
                            .show(ui, |ui| {
                                for (met, t, src) in &fstat {
                                    let col = match met { Some(true) => pal.good, Some(false) => pal.warn, None => pal.amber };
                                    let icon = match met { Some(true) => "✔", Some(false) => "⚠", None => "?" };
                                    ui.label(RichText::new(format!("{icon} {t}")).strong().color(col)).on_hover_text(format!("From the wiki: \"{src}\""));
                                }
                                for (ti, st) in s.steps.iter().enumerate() {
                                    let id = quests::step_id(&q.id, si, ti);
                                    if self.q_hide_done && self.cl_progress.is_done(&id) {
                                        continue;
                                    }
                                    if st.kind == "turnin" {
                                        self.fetch_line(ui, &pal, &self.stage_fetches(&q, si));
                                    }
                                    let current = target == Some((si,ti));
                                    let frame = if current {
                                        egui::Frame::none().fill(pal.item.gamma_multiply(0.075))
                                            .stroke(egui::Stroke::new(1.0_f32,pal.item.gamma_multiply(0.65)))
                                            .rounding(7.).inner_margin(egui::Margin::symmetric(11.,8.))
                                    } else { egui::Frame::none() };
                                    let row = frame.show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        if current {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(RichText::new(" CURRENT STEP ").strong().size(12.)
                                                    .background_color(pal.item).color(nav::tab_ink(pal.item)));
                                                ui.label(RichText::new(format!("{} of {}",ti+1,s.steps.len())).color(pal.weak));
                                                let (key,open) = self.step_open(ui.ctx(), &id);
                                                step_disclosure(ui, &pal, open, key);
                                            });
                                        }
                                        self.step_row(current.then_some(st), ui, &pal, &id, &st.kind, &st.text, st.zone.as_deref(), st.area.as_deref(), st.note.as_deref().unwrap_or(""), &st.way, st.way_note.as_deref(), &st.links, if st.kind == "collect" { st.item.as_deref().and_then(|i| self.lf_warn_for(i, self.cl_progress.is_done(&id))) } else { None }, None, (&st.kill_list(), st.kill_unnamed(), st.item.as_deref()), &mut toggles, &mut copied);
                                    });
                                    if current && reveal_step {
                                        ui.scroll_to_rect(row.response.rect, Some(egui::Align::Center));
                                    }
                                    if let Some(w) = &st.warn {
                                        self.step_alert(ui, &pal, w, self.cl_progress.is_done(&id));
                                    }
                                    if self.step_open(ui.ctx(), &id).1 {
                                        self.hint_line(ui, &pal, st, self.cl_progress.is_done(&id));
                                        for c in &st.checks {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.add_space(30.0);
                                                crate::heraldry::label(ui, RichText::new("📖 check:").small().strong().color(pal.amber)).on_hover_text("From the wiki page of this step's NPC or item - something the quest page itself doesn't say");
                                                ui.add(egui::Label::new(RichText::new(c).small().color(pal.amber)).wrap());
                                            });
                                        }
                                    }
                                }
                                if let Some(r) = &s.reward {
                                    ui.horizontal_wrapped(|ui| {
                                        crate::heraldry::label(ui, RichText::new("🎁 Stage Reward").small().color(pal.weak));
                                        self.item_icon(ui, r, 22.0);
                                        self.ent(ui, r, sources::Ent::Item, RichText::new(r).color(pal.item));
                                    });
                                }
                                if !s.guide.trim().is_empty() {
                                    egui::CollapsingHeader::new(RichText::new("📖 Stage Guide · EQL Wiki").small().color(pal.accent))
                                        .id_salt((&q.id, si, "guide"))
                                        .default_open(false)
                                        .show(ui, |ui| {
                                            for line in s.guide.lines() {
                                                let l = line.trim();
                                                if l.is_empty() {
                                                    ui.add_space(4.0);
                                                    continue;
                                                }
                                                let txt = RichText::new(l).small();
                                                ui.add(egui::Label::new(if l.starts_with('•') { txt } else { txt.color(ui.visuals().text_color()) }).wrap());
                                            }
                                        });
                                }
                            });
                    }
                });
            });
        });
        if let Some(i) = select {
            self.qsel = i;
        }
        if let Some(id) = star {
            self.toggle_track(&id);
        }
        if track_click {
            if let Some(id) = self.qdata.quests.get(self.qsel).map(|q| q.id.clone()) {
                self.toggle_track(&id);
            }
        }
        self.finish_toggles(ui, toggles, copied);
    }

    /// Whether a step's details are open: what you set for that step, else "Show all details".
    pub(crate) fn step_open(&self, ctx: &egui::Context, id: &str) -> (egui::Id, bool) {
        let gen = ctx.data(|d| d.get_temp::<u64>(egui::Id::new("step_gen")).unwrap_or(0));
        let key = egui::Id::new(("step_open", id, gen));
        (key, ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or(self.settings.steps_open))
    }

    pub(crate) fn step_row(
        &self,
        current: Option<&quests::Step>,
        ui: &mut egui::Ui,
        pal: &Palette,
        id: &str,
        kind: &str,
        text: &str,
        zone: Option<&str>,
        area: Option<&str>,
        note: &str,
        way: &Option<(String, String, String)>,
        way_note: Option<&str>,
        links: &[(String, String)],
        warn: Option<String>,
        prefix: Option<(String, Color32)>,
        kill: (&[(String, Option<String>)], bool, Option<&str>),
        toggles: &mut Vec<(String, bool)>,
        copied: &mut Option<String>,
    ) {
        let mark = self.cl_progress.marks.get(id).cloned().unwrap_or_default();
        let corr = self.correction(id).cloned();
        if corr.as_ref().map(|c| c.hidden).unwrap_or(false) {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(4.0);
                ui.label(RichText::new(format!("🙈 hidden by you: {}", text.replace('→', "->"))).small().italics().color(pal.weak));
                if ui.small_button("show / edit").clicked() {
                    self.open_correction(id, text);
                }
            });
            return;
        }
        let fixed_text = corr.as_ref().and_then(|c| c.text.clone());
        let text: &str = fixed_text.as_deref().unwrap_or(text);
        let here = matches!((zone, self.current_zone.as_deref()), (Some(a), Some(b)) if game::same_zone(a, b));
        // open or folded: what you set for this step, else "Show all details"
        let (open_key, open) = self.step_open(ui.ctx(), id);
        ui.horizontal_wrapped(|ui| {
            let mut d = mark.done;
            if ui.checkbox(&mut d, "").changed() {
                toggles.push((id.to_string(), d));
            }
            let killish = kind == "talk" && !kill.0.is_empty() && ["kill", "slay", "defeat", "fight"].iter().any(|w| text.to_lowercase().contains(w));
            let (icon, word) = if killish { ("⚔", "KILL") } else { icons::step(kind) };
            let bc = if killish { pal.warn } else { match kind {
                "talk" => pal.orange,
                "turnin" => pal.pink,
                _ => pal.item,
            } };
            let action = text.trim_start().to_ascii_lowercase();
            if prefix.is_some() || killish || !["talk ", "get ", "collect ", "hand in ", "give ", "turn in "].iter().any(|v| action.starts_with(v)) {
                crate::heraldry::label(ui, RichText::new(format!("{icon} {word}")).small().strong().color(bc));
            }
            if kind == "collect" {
                if let Some(it) = kill.2 {
                    self.item_icon(ui, it, 20.0);
                }
            }
            if let Some((p, c)) = prefix {
                match self.qdata.quests.iter().find(|q| p.ends_with(&q.name)) {
                    Some(q) => {
                        self.quest_link(ui, pal, &q.id, RichText::new(p).small().color(c));
                    }
                    None => {
                        ui.label(RichText::new(p).small().color(c));
                    }
                }
            }
            let done = mark.done;
            let weak = pal.weak;
            let style = |s: &str| {
                let t = if current.is_some() { RichText::new(s).strong().size(16.) } else { RichText::new(s) };
                if done { t.strikethrough().color(weak) } else { t }
            };
            if let Some(tr) = self.linked_text_r(ui, &text.replace('→', "->"), style, pal.teal) {
                self.step_text_menu(tr, id, text, kill.2, zone, kill.0, links);
            }
            let sub = area.map(|a| format!(" · {a}")).unwrap_or_default();
            if let Some(z) = zone.filter(|_|current.is_none()) {
                let zt = RichText::new(if here { format!("📍 {z}{sub} (you are here)") } else { format!("{z}{sub}") }).small();
                self.ent(ui, z, sources::Ent::Zone, if here { zt.strong().color(pal.reward) } else { zt.color(pal.teal) });
            } else if let Some(a) = area.filter(|_|current.is_none()) {
                ui.label(RichText::new(a).small().color(pal.teal));
            }
            if mark.done && mark.auto && !mark.why.is_empty() {
                crate::heraldry::label(ui, RichText::new(format!("✔ {}", mark.why)).small().color(pal.good));
                if ui.small_button("↶ undo").on_hover_text("Ticked automatically - click if that was wrong (it won't tick itself again)").clicked() {
                    toggles.push((id.to_string(), false));
                }
            }
            if fixed_text.is_some() {
                ui.label(RichText::new("✏ your wording").small().color(pal.violet)).on_hover_text("You changed this step - right-click it to edit or undo");
            }
            if let Some(w) = &warn {
                let soft = w.starts_with("✔");
                ui.label(RichText::new(w).small().strong().color(if soft { pal.amber } else { pal.warn }));
            }
            if current.is_none() {
                step_disclosure(ui, pal, open, open_key);
            }
        });
        if let Some(st) = current {
            self.step_destination(ui, pal, st, copied);
        }
        if !open {
            // your own note stays visible
            self.note_line(ui, id, 30.0);
            if current.is_some() { return; }
            ui.add_space(2.0);
            let r = ui.available_rect_before_wrap();
            ui.painter().line_segment([egui::pos2(r.left() + 30.0, r.top()), egui::pos2(r.right() - 10.0, r.top())], egui::Stroke::new(1.0_f32, pal.weak.linear_multiply(0.25)));
            ui.add_space(3.0);
            return;
        }
        if !mark.done && self.settings.plain_steps {
            if let Some(p) = self.plain_step(id) {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(30.0);
                    egui::Frame::none().fill(pal.teal.linear_multiply(0.10)).rounding(4.0).inner_margin(egui::Margin::symmetric(6.0, 3.0)).show(ui, |ui| {
                        ui.set_max_width(ui.available_width().min(900.0));
                        let sc = ui.visuals().text_color();
                        self.linked_row(ui, &format!("👉 {p}"), |s| RichText::new(s).color(sc));
                    });
                });
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_space(30.0);
            if !note.is_empty() && kind == "collect" {
                let weak = pal.weak;
                self.linked_text(ui, note, |s| RichText::new(s).small().color(weak), pal.teal);
            }
            if current.is_none() || way.is_some() { way_button(ui, pal, way, way_note, copied); }
            link_buttons(ui, pal, links, way.is_none());
            // nothing to look up in this step (a talk, a hand-in, a note): link the quest's own page
            let named = links.iter().any(|(l, _)| l.rfind(" (").is_some()) || !kill.0.is_empty() || (kind == "collect" && kill.2.is_some());
            if !named {
                if let Some(q) = id.strip_prefix("q:").and_then(|r| r.split(':').next()).and_then(|qid| self.qdata.quests.iter().find(|q| q.id == qid)) {
                    let page = sourcing::quest_page(q);
                    let mut known = vec![(format!("{page} (eqlwiki)"), q.url.clone())];
                    if let Some(z) = &q.zam {
                        known.push((format!("{page} (Allakhazam)"), z.clone()));
                    }
                    if let Some(u) = sources::eqp_quest(&q.id) {
                        known.push((format!("{page} (EQProgression)"), u));
                    }
                    sources_menu(ui, pal, &page, sources::Ent::Quest, &known);
                }
            }
            check_badge(ui, pal, self.qdata.checks.get(id).map(|v| v.as_slice()).unwrap_or(&[]));
            self.note_button(ui, id, text);
            // on the set's first step (or a step for the whole set): which of them you have
            if let Some(set) = kill.2.and_then(game::same_name_set).filter(|_| kind == "collect") {
                let it = checklist::norm(kill.2.unwrap_or(""));
                let first = it == checklist::norm(set.base) || set.list.first().map(|(_, t)| it == checklist::norm(&set.app_name(t))).unwrap_or(false);
                if first && (set.base != "Illegible Scroll" || text.contains("Vok")) {
                    self.variant_status(ui, pal, set);
                }
            }
            if kind == "collect" {
                if let Some(it) = kill.2 {
                    self.loot_confirm(ui, pal, it, kill.0);
                }
            }
        });
        self.note_line(ui, id, 30.0);
        self.kill_rows(ui, pal, kill.0, kill.1, kill.2, links, mark.done, copied);
        // a faint line between steps so each reads as its own block
        ui.add_space(4.0);
        let r = ui.available_rect_before_wrap();
        ui.painter().line_segment([egui::pos2(r.left() + 30.0, r.top()), egui::pos2(r.right() - 10.0, r.top())], egui::Stroke::new(1.0_f32, pal.weak.linear_multiply(0.25)));
        ui.add_space(5.0);
    }

    /// "⚔ Kill:" line for a step - every mob, a source menu for each, its spawn waypoint and my drop rate.
    pub(crate) fn kill_rows(&self, ui: &mut egui::Ui, pal: &Palette, kills: &[(String, Option<String>)], unnamed: bool, item: Option<&str>, links: &[(String, String)], done: bool, copied: &mut Option<String>) {
        if kills.is_empty() && !unnamed {
            return;
        }
        let shown = if done { kills.len().min(2) } else { kills.len().min(8) };
        for (i, (mob, zone)) in kills.iter().take(shown).enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(30.0);
                ui.label(RichText::new(if i == 0 { "⚔ Kill:" } else { "      or" }).small().strong().color(pal.warn));
                self.ent(ui, mob, sources::Ent::Npc, RichText::new(mob).small().strong());
                if let Some(z) = zone {
                    ui.label(RichText::new("in").small().color(pal.weak));
                    self.ent(ui, z, sources::Ent::Zone, RichText::new(z).small().color(pal.teal));
                }
                sources_menu(ui, pal, mob, sources::Ent::Npc, links);
                match self.qdata.spawn_of(mob, zone.as_deref()) {
                    Some(sp) if !sp.points.is_empty() => {
                        let [y, x, z] = sp.points[0];
                        let cmd = format!("/way {y:.0}, {x:.0}, {z:.0}");
                        let lbl = if sp.n > 1 { format!("📍 {cmd}  (1 of {} spawns · TAKP)", sp.n) } else { format!("📍 {cmd}  (TAKP spawn)") };
                        let mut tip = String::from("Classic EverQuest spawn point from TAKP - EQL rebuilt some zones, so it may be off. Click to copy.");
                        if sp.n > 1 {
                            tip.push_str("\nOther spawns:");
                            for p in sp.points.iter().skip(1).take(6) {
                                tip.push_str(&format!("\n  /way {:.0}, {:.0}, {:.0}", p[0], p[1], p[2]));
                            }
                        }
                        if ui.small_button(RichText::new(lbl).color(pal.amber)).on_hover_text(tip).clicked() {
                            *copied = Some(cmd);
                        }
                        if !sp.url.is_empty() && ui.small_button(RichText::new("TAKP page").small()).on_hover_text(&sp.url).clicked() {
                            let _ = open::that(&sp.url);
                        }
                    }
                    _ => {
                        ui.label(RichText::new("no spawn point known").small().color(pal.weak));
                    }
                }
                if let Some(it) = item {
                    if let Some(r) = self.rate_for(it, mob) {
                        crate::heraldry::label(ui, RichText::new(format!("📊 you: {r}")).small().color(pal.violet)).on_hover_text("From your own logs (Items > Drop rates)");
                    }
                } else {
                    let k = self.drops.kills_of(mob);
                    if k > 0 {
                        crate::heraldry::label(ui, RichText::new(format!("📊 you've killed {k}")).small().color(pal.violet));
                    }
                }
            });
        }
        if kills.len() > shown {
            ui.horizontal(|ui| {
                ui.add_space(30.0);
                ui.label(RichText::new(format!("      +{} more", kills.len() - shown)).small().color(pal.weak));
            });
        }
        if kills.is_empty() && unnamed {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(30.0);
                crate::heraldry::label(ui, RichText::new("⚔ Kill: not named in the guides - check the links").small().color(pal.weak));
            });
        }
    }

    pub(crate) fn ui_route(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let night = self.settings.night_mode;
        let mut chosen: HashSet<String> = self.route_chosen();
        let mut changed = false;
        let done_ids: HashSet<String> = self.qdata.quests.iter().filter(|q| self.quest_finished(q)).map(|q| q.id.clone()).collect();
        let n_on = self.route_enabled().len();
        egui::CollapsingHeader::new(RichText::new(format!("Choose quests for the route  ({n_on} on)")).strong().color(pal.amber))
            .id_salt("route_pick")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.checkbox(&mut self.settings.route_skip_done, "Leave out finished quests").on_hover_text("Quests that are 100% checked off drop out of the route by themselves").changed() {
                        changed = true;
                    }
                    ui.separator();
                    let all: Vec<&quests::Quest> = self.qdata.quests.iter().collect();
                    if ui.small_button("All").clicked() {
                        chosen = all.iter().map(|q| q.id.clone()).collect();
                        changed = true;
                    }
                    if ui.small_button("None").clicked() {
                        chosen.clear();
                        changed = true;
                    }
                    if ui.small_button("Class quests only").clicked() {
                        chosen = all.iter().filter(|q| q.kind != "epic").map(|q| q.id.clone()).collect();
                        changed = true;
                    }
                    if ui.small_button("Epics only").clicked() {
                        chosen = all.iter().filter(|q| q.kind == "epic").map(|q| q.id.clone()).collect();
                        changed = true;
                    }
                    if ui.small_button("Same as tracked ★").on_hover_text("Use the quests you starred").clicked() {
                        chosen = self.settings.tracked.iter().cloned().collect();
                        changed = true;
                    }
                });
                ui.add_space(4.0);
                for (title, epic) in [("Class & other quests", false), ("Epic 1.0", true)] {
                    ui.label(RichText::new(title).strong().color(if epic { pal.violet } else { pal.reward }));
                    ui.horizontal_wrapped(|ui| {
                        for (class, idxs) in quests::group_by_class(&self.qdata, epic) {
                            for i in idxs {
                                let q = &self.qdata.quests[i];
                                let (d, t) = self.qdata.counts(q, &self.cl_progress);
                                let fin = done_ids.contains(&q.id);
                                let mut on = chosen.contains(&q.id);
                                let name = if epic { class.clone() } else { q.name.clone() };
                                let pct = if t > 0 { d * 100 / t } else { 0 };
                                let label = if fin { format!("{} {name}  ✔ done", icons::class(&class)) } else { format!("{} {name}  {pct}%", icons::class(&class)) };
                                let col = if fin { pal.good } else { class_color(&class, &pal, night) };
                                let r = ui.checkbox(&mut on, RichText::new(label).color(col));
                                let r = if fin && self.settings.route_skip_done { r.on_hover_text("Finished - left out while 'Leave out finished quests' is on") } else { r };
                                if r.changed() {
                                    if on {
                                        chosen.insert(q.id.clone());
                                    } else {
                                        chosen.remove(&q.id);
                                    }
                                    changed = true;
                                }
                                ui.add_space(6.0);
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
            });
        if changed {
            let mut v: Vec<String> = chosen.iter().cloned().collect();
            v.sort();
            self.settings.route_enabled = Some(v);
            self.save_settings();
        }
        let enabled = self.route_enabled();
        let epics: HashSet<String> = HashSet::new();
        let stops = quests::build_route(&self.qdata, &enabled, &epics, 55);
        let total: usize = stops.iter().map(|s| s.steps.len()).sum();
        let done: usize = stops.iter().flat_map(|s| &s.steps).filter(|x| self.cl_progress.is_done(&x.id)).count();
        ui.horizontal_wrapped(|ui| {
            let frac = if total == 0 { 0.0 } else { done as f32 / total as f32 };
            ui.add(egui::ProgressBar::new(frac).desired_width(260.0).text(format!("{done}/{total} steps")).fill(pal.reward));
            if ui.checkbox(&mut self.settings.route_hide_done, "Hide done steps").changed() {
                self.save_settings();
            }
            if ui.checkbox(&mut self.settings.steps_open, "Show all details").on_hover_text("Open every step's details. Off: one line each, ⏵ details opens a step").changed() {
                let g = ui.ctx().data(|d| d.get_temp::<u64>(egui::Id::new("step_gen")).unwrap_or(0));
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("step_gen"), g + 1));
                self.save_settings();
            }
            if let Some(z) = self.current_zone.clone() {
                if crate::heraldry::button(ui, RichText::new(format!("📍 Jump to {z}")).color(pal.reward)).clicked() {
                    self.scroll_to_zone = true;
                }
            }
            ui.label(RichText::new("Levels come from each zone's monster range on the wiki; each stage starts a little later than the one before. Town = pick up / hand in.").small().color(pal.weak));
        });
        ui.separator();
        let mut toggles: Vec<(String, bool)> = Vec::new();
        let mut copied: Option<String> = None;
        let scroll_target = if self.scroll_to_zone { self.current_zone.clone() } else { None };
        let mut scrolled = false;
        egui::ScrollArea::vertical().id_salt("route").auto_shrink([false; 2]).show(ui, |ui| {
            if stops.is_empty() {
                ui.label("Pick at least one quest above to build a route.");
            }
            for (n, stop) in stops.iter().enumerate() {
                let sd = stop.steps.iter().filter(|x| self.cl_progress.is_done(&x.id)).count();
                if self.settings.route_hide_done && sd == stop.steps.len() {
                    continue;
                }
                let here = self.current_zone.as_deref().map(|z| game::same_zone(z, &stop.zone)).unwrap_or(false);
                let lv = if stop.lo == 0 { "any level".to_string() } else { format!("levels {}-{}", stop.lo, stop.hi) };
                let zr = stop.zone_range.map(|(a, b)| format!("  (zone {a}-{b})")).unwrap_or_default();
                let tag = if stop.errand { "  🏰 TOWN" } else if stop.travel { "  🗺 TRAVEL (off Kunark)" } else { "  ⚔" };
                let mut head = RichText::new(format!("Stop {} · {} · {lv}{zr}{tag}   {sd}/{}", n + 1, stop.zone, stop.steps.len())).strong();
                head = head.color(if sd == stop.steps.len() { pal.good } else if here { pal.reward } else if stop.errand { pal.orange } else { pal.quest });
                let resp = egui::CollapsingHeader::new(head).id_salt(("stop", n, &stop.zone)).default_open(sd < stop.steps.len()).show(ui, |ui| {
                    if here {
                        crate::heraldry::label(ui, RichText::new("📍 You are here").strong().color(pal.reward));
                    }
                    for st in &stop.steps {
                        if self.settings.route_hide_done && self.cl_progress.is_done(&st.id) {
                            continue;
                        }
                        let q = self.qdata.quests.iter().find(|q| q.id == st.quest_id);
                        if st.kind == "turnin" {
                            if let Some(qq) = q {
                                self.fetch_line(ui, &pal, &self.stage_fetches(qq, st.si));
                            }
                        }
                        let col = q.map(|q| class_color(&q.class, &pal, night)).unwrap_or(pal.weak);
                        let prefix = format!("{} {}{}", q.map(|q| icons::class(&q.class)).unwrap_or("📜"), if st.epic { "👑 EPIC · " } else { "" }, st.quest);
                        let zone = if stop.errand { None } else { Some(stop.zone.as_str()) };
                        // faction check on the step that starts a stage
                        let warn = if st.kind == "talk" {
                            q.and_then(|q| q.stages.get(st.si)).and_then(|s| {
                                s.factions.iter().find_map(|r| match self.req_status(r) {
                                    (Some(false), t) => Some(format!("⚠ {t}")),
                                    _ => None,
                                })
                            })
                        } else if st.kind == "collect" {
                            st.item.as_deref().and_then(|i| self.lf_warn_for(i, self.cl_progress.is_done(&st.id)))
                        } else {
                            None
                        };
                        self.step_row(None, ui, &pal, &st.id, &st.kind, &st.text, zone, st.area.as_deref(), &st.note, &st.way, st.way_note.as_deref(), &st.links, warn, Some((prefix, col)), (&st.kills, st.kill_unnamed, st.item.as_deref()), &mut toggles, &mut copied);
                        if let Some(w) = &st.alert {
                            self.step_alert(ui, &pal, w, self.cl_progress.is_done(&st.id));
                        }
                    }
                });
                if !scrolled {
                    if let Some(z) = &scroll_target {
                        if game::same_zone(&stop.zone, z) && sd < stop.steps.len() {
                            resp.header_response.scroll_to_me(Some(egui::Align::TOP));
                            scrolled = true;
                        }
                    }
                }
            }
        });
        if scroll_target.is_some() {
            self.scroll_to_zone = false;
        }
        self.finish_toggles(ui, toggles, copied);
    }

    pub(crate) fn ui_checklist(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let night = self.settings.night_mode;
        let c32 = |c: [u8; 3]| {
            let col = Color32::from_rgb(c[0], c[1], c[2]);
            if night { col.linear_multiply(0.6) } else { col }
        };
        // quest line toggles
        ui.horizontal_wrapped(|ui| {
            for (i, q) in QuestLine::ALL.iter().enumerate() {
                let all = self.entries.iter().filter(|e| e.q == *q).count();
                let dn = self.entries.iter().filter(|e| e.q == *q && self.cl_progress.is_done(&e.id)).count();
                let txt = RichText::new(format!("{} {dn}/{all}", q.name())).color(if self.cl_on[i] { c32(q.color()) } else { pal.weak });
                if ui.selectable_label(self.cl_on[i], txt).clicked() {
                    self.cl_on[i] = !self.cl_on[i];
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.cl_hide_done, "Hide done");
            ui.add(egui::TextEdit::singleline(&mut self.cl_search).desired_width(220.0).hint_text("search items, mobs, zones..."));
            ui.separator();
            {
                if ui.button("Re-check from bags & loot").on_hover_text("Run the automatic check-off again (items you unchecked by hand stay unchecked)").clicked() {
                    self.refresh_checklist(true);
                }
                if self.cl_confirm_reset {
                    ui.label("Uncheck everything?");
                    if ui.button(RichText::new("Yes, reset").color(pal.warn)).clicked() {
                        self.cl_progress.reset();
                        self.cl_progress.save();
                        self.cl_confirm_reset = false;
                    }
                    if ui.button("No").clicked() {
                        self.cl_confirm_reset = false;
                    }
                } else if ui.button("Reset all").clicked() {
                    self.cl_confirm_reset = true;
                }
            }
        });
        // epic class filter
        if self.cl_on[2] {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Epic classes:").color(pal.weak));
                for (code, name, col) in checklist_data::CLASSES {
                    let on = self.cl_classes.contains(*code);
                    let txt = RichText::new(*code).strong().color(if on { Color32::BLACK } else { c32(*col) });
                    let b = egui::Button::new(txt).fill(if on { c32(*col) } else { Color32::TRANSPARENT }).small();
                    if ui.add(b).on_hover_text(*name).clicked() {
                        if on {
                            self.cl_classes.remove(*code);
                        } else {
                            self.cl_classes.insert(code.to_string());
                        }
                    }
                }
                if ui.small_button("all classes").clicked() {
                    self.cl_classes.clear();
                }
            });
        }
        let q_on = |q: QuestLine| self.cl_on[QuestLine::ALL.iter().position(|x| *x == q).unwrap()];
        let rel: Vec<usize> = (0..self.entries.len())
            .filter(|&i| {
                let e = &self.entries[i];
                q_on(e.q) && (e.q != QuestLine::Epic || self.cl_classes.is_empty() || self.cl_classes.contains(&e.tag))
            })
            .collect();
        let done = rel.iter().filter(|&&i| self.cl_progress.is_done(&self.entries[i].id)).count();
        let frac = if rel.is_empty() { 0.0 } else { done as f32 / rel.len() as f32 };
        ui.add(egui::ProgressBar::new(frac).text(format!("{done}/{} checked ({:.0}%)", rel.len(), frac * 100.0)).fill(pal.accent));
        ui.label(RichText::new("Items you have in your bags (from Scan Inventory) or have looted are checked off automatically. Click a 📍 button to copy its /way, then paste it in game.").small().color(pal.weak));
        ui.separator();

        let needle = self.cl_search.trim().to_lowercase();
        let shown: Vec<usize> = rel
            .into_iter()
            .filter(|&i| {
                let e = &self.entries[i];
                (!self.cl_hide_done || !self.cl_progress.is_done(&e.id))
                    && (needle.is_empty()
                        || format!("{} {} {} {} {}", e.zone, e.tag, e.text, e.note, e.q.name()).to_lowercase().contains(&needle))
            })
            .collect();
        // continent -> zone -> entries
        let mut zones: BTreeMap<(usize, String), Vec<usize>> = BTreeMap::new();
        for i in &shown {
            let e = &self.entries[*i];
            zones.entry((checklist::continent_order(e.continent), e.zone.clone())).or_default().push(*i);
        }
        let mut toggles: Vec<(String, bool)> = Vec::new();
        let mut copied: Option<String> = None;
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            if zones.is_empty() {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| ui.label("Nothing to show."));
            }
            let mut last_cont = usize::MAX;
            for ((co, zone), idxs) in &zones {
                if *co != last_cont {
                    last_cont = *co;
                    let name = self.entries[idxs[0]].continent;
                    ui.add_space(8.0);
                    ui.label(RichText::new(name.to_uppercase()).strong().size(15.0).color(pal.conts[(*co).min(6)]));
                }
                let all_in_zone: Vec<&Entry> = self.entries.iter().filter(|e| &e.zone == zone && q_on(e.q)).collect();
                let zdone = all_in_zone.iter().filter(|e| self.cl_progress.is_done(&e.id)).count();
                let head = RichText::new(format!("{zone}   {zdone}/{}", all_in_zone.len())).strong().color(if zdone == all_in_zone.len() { pal.good } else { pal.conts[(*co).min(6)] });
                let zr = egui::CollapsingHeader::new(head).id_salt(zone).default_open(true).show(ui, |ui| {
                    if crate::heraldry::small_button(ui, RichText::new(format!("🗺 {zone} map")).color(pal.teal)).on_hover_text("Open this zone's map").clicked() {
                        *self.ent_jump.borrow_mut() = Some(home::Jump::Zone(zone.clone()));
                    }
                    for &i in idxs {
                        let e = &self.entries[i];
                        let mark = self.cl_progress.marks.get(&e.id).cloned().unwrap_or_default();
                        let eq = self.checklist_quest(e);
                        let qc = if e.q == QuestLine::Epic {
                            checklist_data::CLASSES.iter().find(|c| c.0 == e.tag).map(|c| c32(c.2)).unwrap_or(c32(e.q.color()))
                        } else {
                            c32(e.q.color())
                        };
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(3.0, 18.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 1.0, qc);
                            let mut d = mark.done;
                            if ui.checkbox(&mut d, "").changed() {
                                toggles.push((e.id.clone(), d));
                            }
                            ui.vertical(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    let done = mark.done;
                                    let style = |s: &str| {
                                        let t = RichText::new(s).strong();
                                        if done { t.strikethrough().color(pal.weak) } else { t }
                                    };
                                    if self.linked_text(ui, &e.text.replace('→', "->"), style, pal.teal) {
                                        if let Some(qi) = eq {
                                            *self.ent_jump.borrow_mut() = Some(home::Jump::Quest(qi));
                                        }
                                    }
                                    if e.times > 0 {
                                        ui.label(RichText::new(format!("×{} needed", e.times)).small().color(pal.amber));
                                    }
                                    if e.shared {
                                        ui.label(RichText::new("shared").small().color(pal.quest));
                                    }
                                    if mark.done && mark.auto {
                                        crate::heraldry::label(ui, RichText::new(format!("✔ {}", mark.why)).small().color(pal.good));
                                    }
                                    let pill = if e.q == QuestLine::Epic {
                                        let cname = checklist_data::CLASSES.iter().find(|c| c.0 == e.tag).map(|c| c.1).unwrap_or(&e.tag);
                                        format!("Epic · {cname}")
                                    } else {
                                        format!("{} · {}", e.q.name(), e.tag)
                                    };
                                    match eq {
                                        Some(qi) => {
                                            self.quest_link(ui, &pal, &self.qdata.quests[qi].id.clone(), RichText::new(format!("📜 {pill}")).small().color(qc));
                                        }
                                        None => {
                                            ui.label(RichText::new(pill).small().color(qc));
                                        }
                                    }
                                });
                                if !e.note.is_empty() {
                                    ui.horizontal_wrapped(|ui| {
                                        let weak = pal.weak;
                                        if self.linked_text(ui, &e.note.replace('→', "->"), |s| RichText::new(s).small().color(weak), pal.teal) {
                                            if let Some(qi) = eq {
                                                *self.ent_jump.borrow_mut() = Some(home::Jump::Quest(qi));
                                            }
                                        }
                                    });
                                }
                                if !e.ways.is_empty() {
                                    ui.horizontal_wrapped(|ui| {
                                        for (label, cmd) in &e.ways {
                                            if crate::heraldry::small_button(ui, RichText::new(format!("📍 {label}: {cmd}")).color(pal.good)).on_hover_text("Click to copy, then paste in game").clicked() {
                                                copied = Some(cmd.clone());
                                            }
                                        }
                                    });
                                }
                            });
                        });
                        ui.add_space(2.0);
                    }
                });
                self.ent_menu(zr.header_response, zone, sources::Ent::Zone, &[]);
            }
        });
        if !toggles.is_empty() {
            for (id, d) in toggles {
                self.cl_progress.set_manual(&id, d);
            }
            self.cl_progress.save();
        }
        if let Some(cmd) = copied {
            ui.ctx().copy_text(cmd.clone());
            self.status = format!("Copied {cmd} - paste it into the game chat.");
        }
    }

    pub(crate) fn ui_zone_needs(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let night = self.settings.night_mode;
        if self.current_zone.is_none() && !self.settings.last_zone.is_empty() {
            self.current_zone = Some(self.settings.last_zone.clone());
        }
        ui.horizontal_wrapped(|ui| {
            ui.heading(RichText::new("📍 Needed in this zone").color(pal.reward));
            if cmd_button(ui, &pal, "/who") {
                let ctx = ui.ctx().clone();
                self.copy_command(&ctx, "/who");
            }
        });
        ui.horizontal_wrapped(|ui| {
            let cur = self.current_zone.clone().unwrap_or_default();
            let mut zones: Vec<String> = self.qdata.zones.keys().cloned().collect();
            zones.sort();
            egui::ComboBox::from_id_salt("zone_pick")
                .selected_text(if cur.is_empty() { "pick a zone".to_string() } else { cur.clone() })
                .width(190.0)
                .show_ui(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.zone_pick).hint_text("filter...").desired_width(170.0));
                    let f = self.zone_pick.to_lowercase();
                    for z in zones.iter().filter(|z| f.is_empty() || z.to_lowercase().contains(&f)) {
                        if ui.selectable_label(game::same_zone(z, &cur), z).clicked() {
                            self.current_zone = Some(z.clone());
                            self.settings.last_zone = z.clone();
                            self.save_settings();
                        }
                    }
                })
                .response
                .on_hover_text("Follows you automatically while Watch Loot is on (zone-in message or /who). You can also pick a zone here.");
            let nt = self.settings.tracked.len();
            let names: [(u8, String); 4] = [
                (3, format!("★ Tracked quests ({nt})")),
                (0, "Started + my route".into()),
                (1, "All quests".into()),
                (2, "Started only".into()),
            ];
            let cur_name = names.iter().find(|(i, _)| *i == self.settings.zone_scope).map(|x| x.1.clone()).unwrap_or_default();
            egui::ComboBox::from_id_salt("zone_scope").selected_text(cur_name).show_ui(ui, |ui| {
                for (i, n) in names.iter() {
                    if ui.selectable_value(&mut self.settings.zone_scope, *i, n.as_str()).changed() {
                        self.save_settings();
                    }
                }
            });
            // pick tracked quests right here
            let mut flip: Option<String> = None;
            let mut set_all: Option<Vec<String>> = None;
            ui.menu_button(RichText::new("★ Pick quests").color(pal.amber), |ui| {
                ui.label(RichText::new("Tick the quests to show in 'Needed in this zone'").small().color(pal.weak));
                ui.horizontal(|ui| {
                    if ui.small_button("Started ones").on_hover_text("Track every quest you've started").clicked() {
                        set_all = Some(
                            self.qdata
                                .quests
                                .iter()
                                .filter(|q| q.stages.iter().enumerate().any(|(si, s)| (0..s.steps.len()).any(|ti| self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)))))
                                .map(|q| q.id.clone())
                                .collect(),
                        );
                    }
                    if ui.small_button("None").clicked() {
                        set_all = Some(Vec::new());
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for (title, epic) in [("Class & other quests", false), ("Epic 1.0", true)] {
                        ui.label(RichText::new(title).strong().color(if epic { pal.violet } else { pal.reward }));
                        for (class, idxs) in quests::group_by_class(&self.qdata, epic) {
                            let cc = class_color(&class, &pal, self.settings.night_mode);
                            for i in idxs {
                                let q = &self.qdata.quests[i];
                                let mut on = self.is_tracked(&q.id);
                                let label = format!("{} {}", icons::class(&class), if epic { class.clone() } else { q.name.clone() });
                                if ui.checkbox(&mut on, RichText::new(label).color(cc)).changed() {
                                    flip = Some(q.id.clone());
                                }
                            }
                        }
                        ui.add_space(4.0);
                    }
                });
            });
            if let Some(v) = set_all {
                self.settings.tracked = v;
                self.settings.zone_scope = 3;
                self.save_settings();
            }
            if let Some(id) = flip {
                self.toggle_track(&id);
            }
        });
        let Some(zone) = self.current_zone.clone() else {
            ui.label(RichText::new("Start Watching Loot and zone in (or type /who) - or pick a zone above.").small().color(pal.weak));
            return;
        };
        let needs = self.zone_needs(&zone);
        if self.settings.zone_scope == 3 && self.settings.tracked.is_empty() {
            ui.label(RichText::new("No tracked quests yet - click ★ next to a quest (Quests section) or use ★ Pick quests above.").color(pal.amber));
            return;
        }
        if needs.is_empty() {
            ui.label(RichText::new(format!("Nothing left to collect in {zone} for these quests.")).color(pal.good));
            return;
        }
        let dt = self.zone_diff.map(|d| format!(" (difficulty {d} - same drops)")).unwrap_or_default();
        ui.label(RichText::new(format!("{} item(s) still needed in {zone}{dt}", needs.len())).small().color(pal.weak));
        let mut copied: Option<String> = None;
        let mut toggles: Vec<(String, bool)> = Vec::new();
        let mut open_quest: Option<usize> = None;
        let max_h = (ui.available_height() - 6.0).max(160.0);
        egui::ScrollArea::vertical().id_salt("zone_needs").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            for n in &needs {
                egui::Frame::none().fill(pal.header_bg).stroke(egui::Stroke::new(1.0_f32, pal.teal.linear_multiply(0.35))).rounding(6.0).inner_margin(8.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // ---- 1. what to do
                    let here_how: Option<&quests::How> = n.how.iter().find(|h| h.zone.as_deref().map(|z| game::same_zone(z, &zone)).unwrap_or(h.zone.is_none()));
                    let item_n = format!("{}{}", n.item, if n.count > 1 && !n.from_checklist { format!(" ×{}", n.count) } else { String::new() });
                    let (verb, col, rest) = match here_how.map(|h| h.how.as_str()) {
                        Some("kill") => {
                            let h = here_how.unwrap();
                            let who = if h.mobs.is_empty() { "what drops it".to_string() } else { h.mobs.iter().take(3).cloned().collect::<Vec<_>>().join(" or ") };
                            ("⚔ KILL", pal.warn, format!("{who}  ->  loot"))
                        }
                        Some("forage") => ("🌿 FORAGE", pal.good, String::new()),
                        Some("ground") => ("✨ PICK UP", pal.teal, "from the ground:".to_string()),
                        Some("buy") => ("💰 BUY", pal.amber, format!("from {}:", here_how.and_then(|h| h.npc.clone()).unwrap_or_else(|| "a vendor".into()))),
                        Some("craft") => ("⚒ CRAFT", pal.accent, String::new()),
                        Some("quest") => ("📜 QUEST REWARD", pal.violet, String::new()),
                        _ => ("📦 GET", pal.item, String::new()),
                    };
                    // ---- the item: tick, picture, name, how many you have, look it up
                    ui.horizontal_wrapped(|ui| {
                        let mut d = false;
                        if ui.checkbox(&mut d, "").on_hover_text("Mark as collected").changed() {
                            for id in &n.step_ids {
                                toggles.push((id.clone(), true));
                            }
                        }
                        self.item_icon(ui, &n.item, 22.0);
                        self.ent(ui, &n.item, sources::Ent::Item, RichText::new(&item_n).strong().color(pal.item));
                        if !n.from_checklist {
                            let have = self.holding(&n.item);
                            let need = n.count.max(1);
                            ui.label(RichText::new(format!("have {have}/{need}")).small().color(if have >= need { pal.good } else { pal.weak }));
                            if let Some(note) = crate::combos::lore_note(&self.settings.tracked, &n.item, need) {
                                ui.label(RichText::new("Lore").small().strong().color(pal.amber)).on_hover_text(note);
                            }
                        }
                        sources_menu(ui, &pal, &n.item, sources::Ent::Item, &n.links);
                        let cks: Vec<quests::Check> = n.step_ids.iter().filter_map(|id| self.qdata.checks.get(id)).flatten().cloned().collect();
                        check_badge(ui, &pal, &cks);
                    });
                    if !n.from_checklist {
                        if let Some(w) = self.lf_warn(&n.item) {
                            ui.label(RichText::new(&w).small().strong().color(if w.starts_with("✔") { pal.amber } else { pal.warn })).on_hover_text("Change it in the loot window (Edit Filters) so you keep it");
                        }
                    }
                    ui.add_space(2.0);
                    // ---- then one labelled line each: how, where, also, then, for
                    let label_w = 52.0;
                    let row = |ui: &mut egui::Ui, label: &str, col: Color32, add: &mut dyn FnMut(&mut egui::Ui)| {
                        ui.horizontal_top(|ui| {
                            ui.add_space(26.0);
                            ui.allocate_ui_with_layout(egui::vec2(label_w, 16.0), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                                ui.label(RichText::new(label).small().strong().color(col));
                            });
                            ui.horizontal_wrapped(|ui| add(ui));
                        });
                    };
                    let how_txt = match here_how.map(|h| h.how.as_str()) {
                        Some("kill") => rest.trim_end_matches("  ->  loot").to_string(),
                        _ => rest.clone(),
                    };
                    row(ui, verb.split(' ').nth(1).unwrap_or(verb), col, &mut |ui: &mut egui::Ui| {
                        ui.label(RichText::new(verb.split(' ').next().unwrap_or("")).color(col)).icon_tip(verb);
                        if !how_txt.is_empty() {
                            ui.label(RichText::new(&how_txt).small());
                        }
                    });
                    // where: mobs / vendor / spot, each with its /way
                    let mut any_way = false;
                    if let Some(h) = here_how {
                        let names: Vec<String> = match h.how.as_str() {
                            "kill" => h.mobs.iter().take(3).cloned().collect(),
                            _ => h.npc.iter().cloned().collect(),
                        };
                        for (i, m) in names.iter().enumerate() {
                            row(ui, if i == 0 { "WHERE" } else { "" }, pal.teal, &mut |ui: &mut egui::Ui| {
                                self.ent(ui, m, sources::Ent::Npc, RichText::new(m).small().strong());
                                let given = h
                                    .way
                                    .as_ref()
                                    .filter(|w| w.0.eq_ignore_ascii_case(m) || names.len() == 1)
                                    .or_else(|| n.way.as_ref().filter(|w| w.0.eq_ignore_ascii_case(m) || (names.len() == 1 && w.2 == "known")));
                                if let Some(pick) = self.best_way(m, Some(&zone), given, None) {
                                    sourcing::way_pick_ui(ui, &pal, &pick, &mut copied);
                                    any_way = true;
                                } else {
                                    ui.label(RichText::new("no location known").small().color(pal.weak));
                                }
                                if h.how == "kill" {
                                    if let Some(r) = self.rate_for(&n.item, m) {
                                        crate::heraldry::label(ui, RichText::new(format!("📊 {r}")).small().color(pal.orange)).on_hover_text(format!("Your own rate from {m}, counted from your log"));
                                    }
                                }
                                sources_menu(ui, &pal, m, sources::Ent::Npc, &n.links);
                            });
                        }
                        if names.is_empty() {
                            if let Some(d) = &h.detail {
                                let d = d.clone();
                                row(ui, "WHERE", pal.teal, &mut |ui: &mut egui::Ui| {
                                    ui.label(RichText::new(&d).small().color(pal.weak));
                                });
                            }
                        }
                    }
                    if here_how.map(|h| h.how == "kill" && !h.mobs.is_empty()).unwrap_or(false) {
                        any_way = true; // each mob already says where (or that nobody knows)
                    }
                    if !any_way {
                        let wname = n.way.as_ref().map(|w| w.0.clone()).unwrap_or_default();
                        let pick = self.best_way(&wname, Some(&zone), n.way.as_ref(), n.way_note.as_deref());
                        row(ui, "WHERE", pal.teal, &mut |ui: &mut egui::Ui| {
                            match &pick {
                                Some(p) => sourcing::way_pick_ui(ui, &pal, p, &mut copied),
                                None => {
                                    ui.label(RichText::new("no location known yet - check the sources").small().color(pal.weak));
                                }
                            }
                            if n.from_checklist {
                                if let Some(note) = &n.way_note {
                                    let weak = pal.weak;
                                    self.linked_row(ui, note, |s| RichText::new(s).small().color(weak));
                                }
                            }
                        });
                    }
                    let elsewhere: Vec<String> = n
                        .how
                        .iter()
                        .filter(|h| h.zone.as_deref().map(|z| !game::same_zone(z, &zone)).unwrap_or(false))
                        .map(|h| format!("{} in {}", icons::how(&h.how).1.to_lowercase(), h.zone.clone().unwrap_or_default()))
                        .collect();
                    if !elsewhere.is_empty() {
                        row(ui, "ALSO", pal.weak, &mut |ui: &mut egui::Ui| {
                            ui.label(RichText::new(elsewhere.join(", ")).small().color(pal.weak));
                        });
                    }
                    // then what, and for which quest
                    for (npc, tz, _qn) in &n.then {
                        row(ui, "THEN", pal.pink, &mut |ui: &mut egui::Ui| {
                            ui.label(RichText::new("bring it to").small().color(pal.weak));
                            ui.label(RichText::new(npc).small().strong().color(pal.pink));
                            if let Some(z) = tz {
                                ui.label(RichText::new(format!("in {z}")).small().color(pal.teal));
                            }
                        });
                    }
                    let quests_for: Vec<(String, String)> = n.quests.clone();
                    if !quests_for.is_empty() {
                        row(ui, "FOR", pal.weak, &mut |ui: &mut egui::Ui| {
                            for (i, (qn, class)) in quests_for.iter().enumerate() {
                                if i > 0 {
                                    ui.label(RichText::new("·").small().color(pal.weak));
                                }
                                let col = if class.is_empty() { pal.weak } else { class_color(class, &pal, night) };
                                if let Some(qi) = self.quest_link(ui, &pal, qn, RichText::new(qn).small().color(col)) {
                                    open_quest = Some(qi);
                                }
                            }
                        });
                    }
                });
                ui.add_space(6.0);
            }
        });
        if let Some(qi) = open_quest {
            self.qsel = qi;
            self.set_tab(Tab::Quests);
        }
        self.finish_toggles(ui, toggles, copied);
    }

    pub(crate) fn zone_needs(&self, zone: &str) -> Vec<ZoneNeed> {
        let mut out: Vec<ZoneNeed> = Vec::new();
        for q in &self.qdata.quests {
            if !self.quest_in_scope(q) {
                continue;
            }
            for (si, s) in q.stages.iter().enumerate() {
                for (ti, st) in s.steps.iter().enumerate() {
                    if st.kind != "collect" || !st.zones().iter().any(|z| game::same_zone(z, zone)) {
                        continue;
                    }
                    let id = quests::step_id(&q.id, si, ti);
                    if self.cl_progress.is_done(&id) {
                        continue;
                    }
                    let mut item = st.item.clone().unwrap_or_else(|| st.text.clone());
                    // ways to get it here first
                    let mut how: Vec<quests::How> = st.how.iter().filter(|h| h.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(false)).cloned().collect();
                    how.extend(st.how.iter().filter(|h| !h.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(false)).cloned());
                    // the six Scrolls of Vok Na Zov: only the ones you're missing that drop in this zone
                    let mut need_here: Option<u32> = None;
                    if checklist::norm(&item) == "illegible scroll" && st.text.contains("Vok") {
                        let (_, miss) = self.vok_filter();
                        let nums = |d: &str| -> Vec<&'static str> {
                            game::VOK_NA_ZOV.iter().map(|(_, n)| *n).filter(|n| d.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == *n)).collect()
                        };
                        let here: Vec<&'static str> = st
                            .how
                            .iter()
                            .filter(|h| h.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(false))
                            .flat_map(|h| nums(h.detail.as_deref().unwrap_or("")))
                            .filter(|n| miss.contains(n))
                            .collect();
                        if here.is_empty() {
                            continue; // you have every scroll that drops here
                        }
                        how.retain(|h| {
                            let ns = nums(h.detail.as_deref().unwrap_or(""));
                            !h.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(false) || ns.iter().any(|n| here.contains(n))
                        });
                        how.retain(|h| h.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(false));
                        item = format!("Illegible Scroll (Vok Na Zov {})", here.join(", "));
                        need_here = Some(here.len() as u32);
                    }
                    // the step's own eqlwiki location (exact or from the walkthrough text) beats a TAKP spawn for a generic mob
                    let step_here = st.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(false);
                    let wiki_way = st.way.clone().filter(|w| step_here && w.2 != "takp");
                    if wiki_way.is_some() {
                        for h in how.iter_mut() {
                            if h.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(false) {
                                h.way = None;
                            }
                        }
                    }
                    let way = wiki_way.or_else(|| how.iter().filter(|h| h.zone.as_deref().map(|z| game::same_zone(z, zone)).unwrap_or(false)).find_map(|h| h.way.clone())).or_else(|| {
                        if step_here { st.way.clone() } else { None }
                    });
                    let then: Option<(String, Option<String>, String)> = s.steps.iter().find(|x| x.kind == "turnin").and_then(|t| t.npc.clone().map(|n| (n, t.zone.clone(), q.name.clone())));
                    if let Some(n) = out.iter_mut().find(|n| checklist::norm(&n.item) == checklist::norm(&item)) {
                        if let Some(t) = then.clone() {
                            if !n.then.iter().any(|x| x.0 == t.0) {
                                n.then.push(t);
                            }
                        }
                        // the same missing scrolls for Greenmist and Whistling Fists: one set at a time (they're Lore)
                        n.count += if need_here.is_some() { 0 } else { st.count.unwrap_or(1) };
                        if !n.quests.iter().any(|(qn, _)| *qn == q.name) {
                            n.quests.push((q.name.clone(), q.class.clone()));
                        }
                        n.step_ids.push(id);
                        if n.way.is_none() {
                            n.way = way;
                        }
                        continue;
                    }
                    out.push(ZoneNeed {
                        item,
                        count: need_here.unwrap_or(st.count.unwrap_or(1)),
                        quests: vec![(q.name.clone(), q.class.clone())],
                        step_ids: vec![id],
                        how,
                        way,
                        way_note: st.way_note.clone(),
                        links: st.links.clone(),
                        from_checklist: false,
                        then: then.into_iter().collect(),
                        step_zone: st.zone.clone(),
                    });
                }
            }
        }
        // quests you're doing together: an item they share counts once
        for n in out.iter_mut() {
            if n.quests.len() > 1 && crate::combos::once(&self.settings.tracked, &n.item) {
                n.count = 1;
            }
        }
        // the older Drops-by-zone checklist (Greenmist, Monk, epics, rings)
        for e in &self.entries {
            if !game::same_zone(&e.zone, zone) || self.cl_progress.is_done(&e.id) || e.wants.is_empty() {
                continue;
            }
            // only for quests in scope (tracked / started / route), same as the quest data above
            if self.settings.zone_scope != 1 {
                let ids = checklist_quest_ids(e);
                let in_scope = ids.iter().any(|id| self.qdata.quests.iter().find(|q| q.id == *id).map(|q| self.quest_in_scope(q)).unwrap_or(false));
                if !in_scope {
                    continue;
                }
            }
            let dup = e.wants.iter().flatten().any(|w| out.iter().any(|n| checklist::norm(&n.item) == *w));
            if dup {
                continue;
            }
            out.push(ZoneNeed {
                item: e.text.clone(),
                count: e.need.max(1),
                quests: vec![(format!("{} · {}", e.q.name(), e.tag), String::new())],
                step_ids: vec![e.id.clone()],
                how: Vec::new(),
                way: e.ways.first().map(|(l, w)| (l.clone(), w.trim_start_matches("/way ").to_string(), "known".to_string())),
                way_note: if e.note.is_empty() { None } else { Some(e.note.clone()) },
                links: Vec::new(),
                from_checklist: true,
                then: Vec::new(),
                step_zone: Some(e.zone.clone()),
            });
        }
        out
    }

    /// Items for this stage's hand-in that are in storage (or on another character) and not on you.
    pub(crate) fn stage_fetches(&self, q: &quests::Quest, si: usize) -> Vec<Fetch> {
        let Some(s) = q.stages.get(si) else { return vec![] };
        let turnin = s.steps.iter().enumerate().find(|(_, st)| st.kind == "turnin");
        let Some((ti, tstep)) = turnin else { return vec![] };
        if self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) {
            return vec![];
        }
        let mut out = Vec::new();
        let mut all_have = true;
        for (ci, st) in s.steps.iter().enumerate() {
            let Some(item) = &st.item else { continue };
            if st.kind != "collect" {
                continue;
            }
            let (carried, elsewhere) = self.where_is(item);
            let done = self.cl_progress.is_done(&quests::step_id(&q.id, si, ci));
            if carried == 0 && elsewhere.is_empty() && !done {
                all_have = false;
            }
            if carried == 0 && !elsewhere.is_empty() {
                out.push(Fetch {
                    item: item.clone(),
                    from: elsewhere.iter().map(|(l, n)| if *n > 1 { format!("{l} ×{n}") } else { l.clone() }).collect(),
                    quest: q.name.clone(),
                    class: q.class.clone(),
                    stage: s.name.clone(),
                    npc: tstep.npc.clone(),
                    zone: tstep.zone.clone(),
                    ready: false,
                });
            }
        }
        for f in out.iter_mut() {
            f.ready = all_have;
        }
        out
    }
}

impl App {
    /// Sub-quests of this quest (the Monk robe quests under the Monk epic), or the quest this one is part of.
    pub(crate) fn ui_subquests(&self, ui: &mut egui::Ui, pal: &Palette, q: &quests::Quest) {
        let jump = |ui: &mut egui::Ui, i: usize| ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("q_jump"), i));
        if let Some(pid) = &q.parent {
            if let Some((pi, p)) = self.qdata.quests.iter().enumerate().find(|(_, x)| &x.id == pid) {
                ui.horizontal_wrapped(|ui| {
                    crate::heraldry::label(ui, RichText::new("🔗 Part of").small().color(pal.weak));
                    if ui.link(RichText::new(&p.name).small().color(pal.accent)).clicked() {
                        jump(ui, pi);
                    }
                    ui.label(RichText::new("- starring that quest stars this one too").small().color(pal.weak));
                });
            }
            return;
        }
        let kids: Vec<(usize, &quests::Quest)> = self.qdata.quests.iter().enumerate().filter(|(_, c)| c.parent.as_deref() == Some(q.id.as_str())).collect();
        if kids.is_empty() {
            return;
        }
        egui::Frame::none().stroke(egui::Stroke::new(1.0_f32, pal.violet.linear_multiply(0.5))).rounding(8.0).inner_margin(egui::Margin::symmetric(10.0, 6.0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            // what the sub-quests make, and which step of this quest uses it
            let makes: Vec<String> = kids.iter().filter_map(|(_, c)| c.rewards.last().cloned().or_else(|| c.stages.last().and_then(|s| s.reward.clone()))).collect();
            let head = match makes.last() {
                Some(m) => format!("🔗 Sub-quests for the {m}"),
                None => "🔗 Sub-quests".to_string(),
            };
            ui.label(RichText::new(head).strong().color(pal.violet));
            ui.label(RichText::new("Their items are tracked with this quest. You can also skip them if you get the item another way - the quest's own step says how.").small().color(pal.weak));
            for (i, c) in &kids {
                let (d, t) = self.qdata.counts(c, &self.cl_progress);
                ui.horizontal(|ui| {
                    let frac = if t == 0 { 0.0 } else { d as f32 / t as f32 };
                    ui.add(egui::ProgressBar::new(frac).desired_width(90.0).text(format!("{d}/{t}")));
                    if ui.link(RichText::new(&c.name).color(if d == t && t > 0 { pal.good } else { pal.accent })).on_hover_text("Open this quest").clicked() {
                        jump(ui, *i);
                    }
                    if let Some(r) = c.stages.last().and_then(|s| s.reward.clone()) {
                        ui.label(RichText::new(format!("-> {r}")).small().color(pal.item));
                    }
                });
            }
        });
        ui.add_space(4.0);
    }

    /// The wiki's "Before you start" notes: warnings, the fights to plan for, faction needs.
    pub(crate) fn ui_before(&self, ui: &mut egui::Ui, pal: &Palette, q: &quests::Quest) {
        if q.before.is_empty() {
            return;
        }
        egui::CollapsingHeader::new(RichText::new(format!("⚠ Before you start ({} notes from the EQL wiki)", q.before.len())).color(pal.amber))
            .id_salt(("before", &q.id))
            .default_open(false)
            .show(ui, |ui| {
                for l in &q.before {
                    let t = l.trim();
                    if t.is_empty() {
                        continue;
                    }
                    let rt = RichText::new(t).small();
                    let rt = if t.starts_with("Faction:") { rt.color(pal.orange) } else if t.ends_with(':') { rt.strong() } else { rt };
                    ui.add(egui::Label::new(rt).wrap());
                }
            });
    }
}

impl App {
    /// A step's must-read warning: red, boxed, always shown (dimmed once the step is done).
    pub(crate) fn step_alert(&self, ui: &mut egui::Ui, pal: &Palette, w: &str, done: bool) {
        let col = if done { pal.weak } else { pal.warn };
        egui::Frame::none()
            .fill(col.linear_multiply(0.12))
            .stroke(egui::Stroke::new(1.5_f32, col))
            .rounding(6.0)
            .inner_margin(egui::Margin::symmetric(10.0, 6.0))
            .outer_margin(egui::Margin { left: 30.0, right: 10.0, top: 0.0, bottom: 0.0 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (i, line) in w.lines().enumerate() {
                    let t = RichText::new(if i == 0 { format!("⚠ {line}") } else { line.to_string() }).color(col);
                    ui.add(egui::Label::new(if i == 0 { t.strong() } else { t }).wrap());
                }
            });
        ui.add_space(3.0);
    }
}
