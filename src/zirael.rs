//! One local guide. All quest actions use the standard checklist and navigation paths.
use super::*;
use crate::home::Jump;

impl App {
    pub(crate) fn guide_nav(&mut self, ctx: &egui::Context, pal: Palette) {
        egui::SidePanel::left("eql-navigation")
            .exact_width(156.0)
            .resizable(false)
            .frame(egui::Frame::none().fill(pal.header_bg).inner_margin(10.0))
            .show(ctx, |ui| {
                ui.add_space(10.0);
                ui.label(
                    RichText::new("  ADVENTURE")
                        .small()
                        .strong()
                        .color(pal.weak),
                );
                ui.add_space(10.0);
                let (n, total, conflicts) = self.bar_counts();
                let active = section_of(self.tab);
                for (sec, tab, title) in [
                    (Section::Home, Tab::Home, "🏠  Home"),
                    (Section::Quests, Tab::Quests, "📜  Quests"),
                    (Section::Items, Tab::Inventory, "🎒  Items"),
                    (Section::Character, Tab::Character, "👤  Character"),
                    (Section::Combat, Tab::Fight, "⚔  Combat"),
                    (Section::World, Tab::Map, "🗺  World"),
                    (Section::Log, Tab::Log, "⚙  Settings"),
                ] {
                    let on = active == sec;
                    let mark = match sec {
                        Section::Home if self.patch.unread() > 0 => "  •",
                        Section::Quests if conflicts > 0 => "  ⚠",
                        Section::Combat if !self.combat.active.is_empty() => "  •",
                        _ => "",
                    };
                    let tint = if on {
                        pal.accent
                    } else {
                        ui.visuals().text_color()
                    };
                    let b = egui::Button::new(
                        RichText::new(format!("  {title}{mark}"))
                            .strong()
                            .color(tint),
                    )
                    .fill(if on {
                        ui.visuals().selection.bg_fill
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(egui::Stroke::NONE)
                    .rounding(7.0);
                    if ui.add_sized([ui.available_width(), 35.0], b).clicked() && !on {
                        self.set_tab(tab);
                    }
                    ui.add_space(3.0);
                }
                if ui.available_height() > 105.0 {
                    ui.add_space(12.0);
                    ui.separator();
                    ui.label(RichText::new("Quest steps").small().color(pal.weak));
                    ui.add(
                        egui::ProgressBar::new(n as f32 / total.max(1) as f32)
                            .fill(Color32::from_rgb(132, 42, 68))
                            .text(format!("{n} / {total}")),
                    );
                    if ui.button("This session").clicked() {
                        self.set_tab(Tab::Session);
                    }
                }
            });
    }

    pub(crate) fn guide_home(&mut self, ui: &mut egui::Ui, pal: Palette, go: &mut Option<Jump>) {
        let (ids, _) = self.home_quests();
        let mut pending = ids
            .into_iter()
            .filter(|i| self.next_step(&self.qdata.quests[*i]).is_some())
            .collect::<Vec<_>>();
        if let Some(pos) = pending
            .iter()
            .position(|i| Some(&self.qdata.quests[*i].id) == self.settings.pinned_quest.as_ref())
        {
            pending.rotate_left(pos);
        }
        let quest = pending.first().map(|i| &self.qdata.quests[*i]);
        let total = quest
            .map(|q| self.qdata.counts(q, &self.cl_progress))
            .unwrap_or_default();
        let mut copied = None;
        let mut complete = None;
        let mut focus = None;
        egui::Frame::none()
            .fill(pal.header_bg)
            .rounding(12.0)
            .stroke(egui::Stroke::new(1.0_f32, pal.accent.gamma_multiply(0.5)))
            .inner_margin(14.0)
            .show(ui, |ui| {
                let size = if ui.ctx().screen_rect().height() < 750.0 {
                    112.0
                } else {
                    154.0
                };
                let width = ui.available_width();
                let info = if width > 960.0 {
                    (width * 0.25).min(340.0)
                } else {
                    0.0
                };
                let body_width = width - info;
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(body_width, size),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(body_width);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new("CURRENT OBJECTIVE")
                                        .strong()
                                        .small()
                                        .color(pal.accent),
                                );
                                if pending.len() > 1 {
                                    ui.menu_button("Switch quest", |ui| {
                                        for i in &pending {
                                            let q = &self.qdata.quests[*i];
                                            if ui.button(&q.name).clicked() {
                                                focus = Some(q.id.clone());
                                                ui.close_menu();
                                            }
                                        }
                                    });
                                }
                            });
                            if let Some(q) = quest {
                                if let Some((si, ti)) = self.next_step(q) {
                                    let step = &q.stages[si].steps[ti];
                                    if let Some(w) = &step.warn {
                                        ui.colored_label(pal.warn, w);
                                    }
                                    ui.label(RichText::new(&q.name).size(23.0).strong());
                                    ui.label(
                                        RichText::new(step.text.replace('→', "->")).size(15.0),
                                    );
                                    ui.add_space(4.0);
                                    let (d, t) = total;
                                    ui.add(
                                        egui::ProgressBar::new(d as f32 / t.max(1) as f32)
                                            .desired_width((body_width - 6.0).min(480.0))
                                            .fill(Color32::from_rgb(131, 42, 68))
                                            .text(format!("{d} / {t} steps")),
                                    );
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Complete step")
                                                        .strong()
                                                        .color(Color32::WHITE),
                                                )
                                                .fill(Color32::from_rgb(134, 35, 62)),
                                            )
                                            .clicked()
                                        {
                                            complete = Some(quests::step_id(&q.id, si, ti));
                                        }
                                        if ui.button("View quest").clicked() {
                                            *go = Some(Jump::Quest(pending[0]));
                                        }
                                        if let Some(z) = &step.zone {
                                            if ui.button(format!("Map · {z}")).clicked() {
                                                *go = Some(Jump::Zone(z.clone()));
                                            }
                                        }
                                        if let Some((_, xy, _)) = &step.way {
                                            if ui.button("Copy /way").on_hover_text(xy).clicked() {
                                                ui.ctx().copy_text(format!("/way {xy}"));
                                                copied = Some(xy.clone());
                                            }
                                        }
                                    });
                                }
                            } else {
                                ui.heading("Choose your next quest");
                                ui.label(
                                    "Star a quest in the checklist to follow its next step here.",
                                );
                                if ui.button("Open quest checklist").clicked() {
                                    *go = Some(Jump::Tab(Tab::Quests));
                                }
                            }
                        },
                    );
                    if info > 0.0 {
                        ui.allocate_ui_with_layout(
                            egui::vec2(info - 8.0, size),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(info - 8.0);
                                ui.label(
                                    RichText::new("FIELD NOTES")
                                        .small()
                                        .strong()
                                        .color(pal.accent),
                                );
                                ui.add_space(6.0);
                                if let Some(q) = quest {
                                    if let Some((si, ti)) = self.next_step(q) {
                                        let st = &q.stages[si].steps[ti];
                                        let hint = match &st.zone {
                                            Some(z)
                                                if self
                                                    .current_zone
                                                    .as_ref()
                                                    .is_some_and(|c| game::same_zone(c, z)) =>
                                            {
                                                format!("You're in {z}. This is the place.")
                                            }
                                            Some(z) => format!("Next stop: {z}."),
                                            None => q.stages[si].name.clone(),
                                        };
                                        ui.label(RichText::new(hint).size(16.0).strong());
                                        if let Some((who, xy, how)) = &st.way {
                                            ui.label(who);
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} {xy}",
                                                    if how == "known" {
                                                        "/way"
                                                    } else {
                                                        "Estimate:"
                                                    }
                                                ))
                                                .color(pal.weak),
                                            );
                                        } else if let Some(npc) = &st.npc {
                                            ui.label(npc);
                                        }
                                    }
                                }
                                ui.add_space(5.0);
                                if let Some(rate) = self.chr.xp_per_hour(history::now_secs()) {
                                    ui.label(
                                        RichText::new(format!("XP   {rate:.1}% / hour"))
                                            .color(pal.good),
                                    );
                                }
                                if ui.small_button("Session details").clicked() {
                                    *go = Some(Jump::Tab(Tab::Session));
                                }
                            },
                        );
                    }
                });
            });
        if let Some(xy) = copied {
            self.status = format!("Copied /way {xy}");
        }
        if let Some(id) = focus {
            self.settings.pinned_quest = Some(id);
            self.save_settings();
        }
        if let Some(id) = complete {
            self.finish_toggles(ui, vec![(id, true)], None);
            self.status = "Step complete. Reopen it in the quest checklist to undo.".into();
        }
        ui.add_space(10.0);
    }
}
