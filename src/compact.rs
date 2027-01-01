//! Compact mode: a small window with only what matters while playing.

use super::*;

impl App {
    pub(crate) fn set_compact(&mut self, ctx: &egui::Context, on: bool) {
        if on {
            let r = ctx.input(|i| i.viewport().inner_rect).map(|r| (r.width(), r.height()));
            self.settings.full_size = r.or(self.settings.full_size);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(430.0, 620.0)));
        } else {
            let (w, h) = self.settings.full_size.unwrap_or((1320.0, 820.0));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
        }
        self.settings.compact = on;
        self.save_settings();
    }

    pub(crate) fn ui_compact(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        let mut copied: Option<String> = None;
        egui::TopBottomPanel::top("compact_top").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("🗖 Full view").on_hover_text("Back to the full window").clicked() {
                    self.set_compact(ctx, false);
                }
                let (txt, col) = if self.watching.is_some() { ("👁", pal.good) } else { ("▶ Watch", pal.amber) };
                if ui.button(RichText::new(txt).color(col)).on_hover_text("Start / stop watching the log").clicked() {
                    self.toggle_watch(ctx);
                }
                self.ui_attention_badge(ui);
            });
            ui.horizontal(|ui| self.ui_shutdown_badge(ui));
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                // where you are + what to do here
                match self.current_zone.clone() {
                    Some(z) => {
                        ui.horizontal_wrapped(|ui| {
                            crate::heraldry::label(ui, RichText::new(format!("📍 {z}")).strong().size(17.0).color(pal.reward));
                            if let Some(t) = &self.zone_tier {
                                ui.label(RichText::new(t).small().color(pal.violet));
                            }
                        });
                        for (l, c) in self.make_briefing(&z) {
                            let way = l.find("/way ").map(|i| l[i..].trim().to_string());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(l.split("  /way").next().unwrap_or(&l)).color(c));
                                if let Some(w) = way {
                                    if crate::heraldry::small_button(ui, RichText::new(format!("📍 {w}")).small()).on_hover_text("Copy").clicked() {
                                        copied = Some(w);
                                    }
                                }
                            });
                        }
                    }
                    None => {
                        crate::heraldry::label(ui, RichText::new("📍 Zone unknown - watch the log, or /who in game").color(pal.weak));
                    }
                }
                ui.separator();
                // next steps of tracked quests
                let tracked: Vec<usize> = self.settings.tracked.iter().filter_map(|id| self.qdata.quests.iter().position(|q| &q.id == id)).collect();
                ui.label(RichText::new(if tracked.is_empty() { "★ No tracked quests - star some in the full view" } else { "★ Next steps" }).strong().color(pal.amber));
                for qi in tracked {
                    let q = &self.qdata.quests[qi];
                    let (d, t) = self.qdata.counts(q, &self.cl_progress);
                    ui.horizontal_wrapped(|ui| {
                        self.quest_link(ui, &pal, &q.id, RichText::new(format!("{} {}", icons::class(&q.class), q.name)).strong().color(class_color(&q.class, &pal, self.settings.night_mode)));
                        ui.label(RichText::new(format!("{d}/{t}")).small().color(pal.weak));
                    });
                    if let Some((si, ti)) = self.next_step(q) {
                        let st = &q.stages[si].steps[ti];
                        let (icon, word) = icons::step(&st.kind);
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(14.0);
                            ui.label(RichText::new(format!("{icon} {word}")).small().strong().color(pal.weak)).icon_tip(&format!("{icon} {word}"));
                            self.linked_text(ui, &st.text.replace('→', "->"), |s| RichText::new(s).small(), pal.teal);
                            if let Some(z) = &st.zone {
                                self.ent(ui, z, sources::Ent::Zone, RichText::new(z).small().color(pal.teal));
                            }
                            if let Some((_, c, _)) = &st.way {
                                if ui.small_button(RichText::new("📍").small()).on_hover_text(format!("/way {c} - copy")).clicked() {
                                    copied = Some(format!("/way {c}"));
                                }
                            }
                        });
                    }
                }
                // recent quest loot
                let recent: Vec<&Row> = self.hist_rows.iter().filter(|r| !r.quest.is_empty() && !r.quest.starts_with('(')).take(4).collect();
                if !recent.is_empty() {
                    ui.separator();
                    crate::heraldry::label(ui, RichText::new("🎒 Just looted").strong().color(pal.item));
                    for r in recent {
                        ui.label(RichText::new(format!("{}  -  {}", r.item, r.quest)).small());
                    }
                }
            });
        });
        if let Some(c) = copied {
            self.copy_command(ctx, &c);
        }
    }
}
