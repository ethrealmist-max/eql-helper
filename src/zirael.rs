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
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
                    self.history_buttons(ui, width);
                });
                ui.separator();
                let (n, total, conflicts) = self.bar_counts();
                let active = section_of(self.tab);
                for (sec, tab, name, accent) in [
                    (Section::Home, Tab::Home, "Home", pal.accent),
                    (Section::Quests, Tab::Quests, "Quests", pal.pink),
                    (Section::Items, Tab::Inventory, "Items", pal.item),
                    (Section::Character, Tab::Character, "Character", pal.violet),
                    (Section::Combat, Tab::Fight, "Combat", pal.warn),
                    (Section::World, Tab::Map, "World", pal.teal),
                    (Section::Log, Tab::Log, "Settings", pal.quest),
                ] {
                    let on = active == sec;
                    let mark = match sec {
                        Section::Home if self.patch.unread() > 0 => "  •",
                        Section::Quests if conflicts > 0 => "  ⚠",
                        Section::Combat if !self.combat.active.is_empty() => "  •",
                        _ => "",
                    };
                    let tint = if on {
                        nav::tab_ink(accent)
                    } else {
                        ui.visuals().text_color()
                    };
                    let response = ui.add_sized(
                        [ui.available_width(), 35.0],
                        egui::Button::new("").frame(false),
                    );
                    let r = response.rect;
                    if on || response.hovered() || response.has_focus() {
                        ui.painter().rect_filled(
                            r,
                            5.0,
                            if on {
                                accent
                            } else {
                                ui.visuals().widgets.hovered.bg_fill
                            },
                        );
                    }
                    heraldry::emblem(
                        ui.painter(),
                        r.left_center() + egui::vec2(18., 0.),
                        sec,
                        tint,
                        if on { tint } else { accent },
                    );
                    ui.painter().text(
                        r.left_center() + egui::vec2(36., 0.),
                        egui::Align2::LEFT_CENTER,
                        name,
                        egui::FontId::proportional(14.),
                        tint,
                    );
                    ui.painter().text(
                        r.right_center() - egui::vec2(6.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        mark.trim(),
                        egui::FontId::proportional(14.0),
                        if on { tint } else { pal.amber },
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, name)
                    });
                    if response.clicked() && !on {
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
                            .fill(pal.accent.gamma_multiply(0.35))
                            .text(format!("{n} / {total}")),
                    );
                    if ui.button("This Session").clicked() {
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
                let width = ui.available_width();
                let side = width >= 760.0;
                let notes_width = if side {
                    (width * 0.34).min(520.0)
                } else {
                    width
                };
                let body_width = if side {
                    width - notes_width - 24.0
                } else {
                    width
                };
                let layout = if side {
                    egui::Layout::left_to_right(egui::Align::Min)
                } else {
                    egui::Layout::top_down(egui::Align::Min)
                };
                ui.with_layout(layout, |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(body_width, 0.0),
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
                                    ui.menu_button(
                                        format!("Switch quest ({})", pending.len()),
                                        |ui| {
                                            for i in &pending {
                                                let q = &self.qdata.quests[*i];
                                                if ui.button(&q.name).clicked() {
                                                    focus = Some(q.id.clone());
                                                    ui.close_menu();
                                                }
                                            }
                                        },
                                    );
                                }
                            });
                            if let Some(q) = quest {
                                if let Some((si, ti)) = self.next_step(q) {
                                    let step = &q.stages[si].steps[ti];
                                    ui.label(RichText::new(&q.name).size(21.0).strong());
                                    let stage = &q.stages[si];
                                    ui.label(
                                        RichText::new(format!(
                                            "Stage {} of {}  ·  {}  ·  Step {} of {}",
                                            si + 1,
                                            q.stages.len(),
                                            stage.name,
                                            ti + 1,
                                            stage.steps.len()
                                        ))
                                        .color(pal.weak),
                                    );
                                    if let Some(w) = &step.warn {
                                        ui.colored_label(pal.warn, w);
                                    }

                                    ui.label(RichText::new(&step.text).size(15.0));
                                    ui.add_space(4.0);
                                    let (d, t) = total;
                                    ui.add(
                                        egui::ProgressBar::new(d as f32 / t.max(1) as f32)
                                            .desired_width((body_width - 6.0).min(480.0))
                                            .fill(pal.accent.gamma_multiply(0.35))
                                            .text(format!("{d} / {t} steps")),
                                    );
                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Complete step")
                                                        .strong()
                                                        .color(Color32::BLACK),
                                                )
                                                .fill(pal.accent),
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
                    if side {
                        ui.add_space(24.0 - ui.spacing().item_spacing.x);
                    } else {
                        ui.separator();
                    }
                    {
                        ui.allocate_ui_with_layout(
                            egui::vec2(notes_width, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(notes_width);
                                if side {
                                    let start = ui.cursor().min - egui::vec2(12.0, 0.0);
                                    ui.painter().line_segment(
                                        [start, start + egui::vec2(0.0, 88.0)],
                                        ui.visuals().widgets.noninteractive.bg_stroke,
                                    );
                                }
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
                                            None => String::new(),
                                        };
                                        if !hint.is_empty() {
                                            ui.label(RichText::new(hint).size(16.0).strong());
                                        }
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
