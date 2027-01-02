//! The in-game overlay window and its settings.

use super::*;

/// Keep a common backdrop for all live data. Color only identifies the section
/// and meter values, so it remains easy to spot the brighter alert frames.
fn hud_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(19, 17, 26, 232))
        .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(184,167,198,55)))
        .rounding(7.0)
        .inner_margin(egui::Margin::symmetric(10.0, 5.0))
}

/// Lay each frame out once. egui may otherwise redo a frame to settle a table's size (mostly the first
/// time a screen is shown). The overlay is painted in the middle of the redo, before the letters added
/// by the first try have reached the graphics card, so its text came out scrambled.
pub(crate) fn draw_once(ctx: &egui::Context) {
    ctx.options_mut(|o| o.max_passes = std::num::NonZeroUsize::MIN);
}

fn hud_size(ui: &egui::Ui, size: f32) -> f32 {
    let scale = ui.ctx().pixels_per_point();
    (size.max(8.) * scale).round() / scale
}

// A nested horizontal icon row can expand the parent viewport past its fixed width.
// Allocate a single, measured item so the whole status moves to the next line.
fn status_item(ui: &mut egui::Ui, text: String, color: Color32) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = ui.fonts(|f| f.layout_no_wrap(text.clone(),font.clone(),color).size().x);
    let width = (width + font.size + 6.).min(ui.max_rect().width());
    ui.allocate_ui_with_layout(egui::vec2(width, font.size), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_width(width);
        crate::heraldry::label(ui, RichText::new(text).color(color));
    });
}

fn quest_card(ui: &mut egui::Ui, sec: &hud::Section, ts: f32) {
    let gold = sec.col;
    hud_frame().fill(Color32::from_rgba_unmultiplied(34,27,25,239))
        .stroke(egui::Stroke::new(1.0_f32, gold.gamma_multiply(0.68)))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let small = hud_size(ui, 12. * ts);
            for (index, objective) in sec.objectives.iter().enumerate() {
                let lead = index == 0;
                if lead {
                    let badge = RichText::new(" CURRENT STEP ").strong().size(small)
                        .color(nav::tab_ink(gold)).background_color(gold);
                    let stage = RichText::new(&objective.step).size(small).color(Color32::from_gray(208));
                    if ui.available_width() >= small * 21. {
                        ui.horizontal_wrapped(|ui| { ui.label(badge); ui.label(stage); });
                    } else {
                        ui.label(badge);
                        ui.label(stage);
                    }
                } else {
                    ui.separator();
                }
                ui.add(egui::Label::new(RichText::new(&objective.quest).size(small).color(gold)).wrap());
                let size = hud_size(ui, if lead {15.0*ts} else {13.0*ts});
                ui.add(egui::Label::new(RichText::new(&objective.action).strong().size(size)
                    .color(if lead {Color32::WHITE} else {Color32::from_gray(226)})).wrap());
                let (prefix,color) = if objective.here {("Here",Color32::from_rgb(124,228,174))}
                    else {("Go to",Color32::from_rgb(146,219,241))};
                if !objective.destination.is_empty() {
                    crate::heraldry::label(ui, RichText::new(format!("📍 {prefix} · {}",objective.destination))
                        .size(hud_size(ui,13.*ts)).color(color));
                }
                if let Some(way) = &objective.waypoint {
                    ui.add(egui::Label::new(RichText::new(way).monospace().size(small).color(color)).wrap());
                }
            }
        });
}

fn hud_section(ui: &mut egui::Ui, sec: &hud::Section, ts: f32) {
    if !sec.objectives.is_empty() { return quest_card(ui,sec,ts); }
    hud_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let title = crate::heraldry::label(ui, RichText::new(&sec.title)
            .strong().size(hud_size(ui,13.0 * ts)).color(sec.col));
        let x = title.rect.left() - 6.0;
        ui.painter().vline(x, title.rect.y_range(), egui::Stroke::new(2.5_f32, sec.col));
        let right = ui.max_rect().right();
        for (i, (line, color)) in sec.lines.iter().enumerate() {
            let bar = sec.bars.iter().find(|b| b.0 == i).map(|b| b.1.clamp(0.0, 1.0));
            let slot = ui.painter().add(egui::Shape::Noop);
            let response = ui.add(egui::Label::new(RichText::new(line)
                .size(hud_size(ui,13.0 * ts)).color(*color)).wrap());
            let row = egui::Rect::from_min_max(
                egui::pos2(response.rect.left()-3.0, response.rect.top()-0.5),
                egui::pos2(right+3.0, response.rect.bottom()+0.5));
            if let Some(fraction) = bar {
                let fill = egui::Rect::from_min_size(row.min, egui::vec2(row.width()*fraction, row.height()));
                ui.painter().set(slot, egui::Shape::Vec(vec![
                    egui::Shape::rect_filled(row, 2.0, Color32::from_rgba_unmultiplied(120,116,140,28)),
                    egui::Shape::rect_filled(fill, 2.0, color.gamma_multiply(0.19)),
                ]));
            } else if i % 2 == 1 {
                ui.painter().set(slot, egui::Shape::rect_filled(row, 3.0, Color32::from_rgba_unmultiplied(125,113,148,24)));
            }
        }
    });
}

impl App {
    pub(crate) fn ui_overlay(&mut self, ctx: &egui::Context) {
        if self.flash_pending {
            self.flash_pending = false;
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Critical));
        }
        let secs = self.settings.overlay_secs.clamp(3.0, 60.0);
        self.toasts.retain(|t| t.born.elapsed().as_secs_f32() < if t.kind == ToastKind::Problem { secs * 2.0 } else { secs });
        let hud_on = self.settings.overlay_hud && self.watching.is_some();
        let mv = self.settings.overlay_move;
        let grip = self.settings.overlay_grip && !mv && cfg!(windows);
        let mut grab_now = false;
        let mut grip_moved: Option<egui::Pos2> = None;
        let brief = self.briefing_live().cloned();
        let attn = self.attention_cached();
        if !self.settings.overlay_on || (!hud_on && self.toasts.is_empty() && !mv && brief.is_none()) {
            return;
        }
        let op = self.settings.overlay_opacity.clamp(0.3, 1.0);
        // status line: zone, what's needed here, problems
        // the slow part (what's needed in this zone, every tracked quest's step) at most once a second;
        // the damage meter and spell timers below are fresh every frame
        let fresh = self.ov_cache.as_ref().map(|c| c.0.elapsed() < Duration::from_millis(1000) && c.1 == (hud_on || mv)).unwrap_or(false);
        if !fresh {
            let hud = if hud_on || mv {
                let zone = self.current_zone.clone();
                let (n, risky) = zone
                    .as_deref()
                    .map(|z| {
                        let needs = self.zone_needs(z);
                        let r = needs.iter().filter(|x| !x.from_checklist && self.lf_warn(&x.item).map(|w| w.starts_with('⚠')).unwrap_or(false)).count();
                        (needs.len(), r)
                    })
                    .unwrap_or((0, 0));
                Some((zone, self.zone_diff, self.zone_tier.clone(), n, risky, self.lf_conflicts().len(), self.all_fetches(true).len()))
            } else {
                None
            };
            let mut sections: Vec<hud::Section> = if hud_on || mv { self.hud_sections() } else { vec![] };
            if hud_on || mv {
                let sp = self.spawn_hud_lines();
                if !sp.is_empty() {
                    sections.push(hud::Section { objectives: vec![], title: "⏱ Named respawns here".into(), col: self.pal.amber, lines: sp, bars: vec![] });
                }
            }
            self.ov_cache = Some((Instant::now(), hud_on || mv, hud, sections));
        }
        let (hud, mut sections) = self.ov_cache.as_ref().map(|c| (c.2.clone(), c.3.clone())).unwrap_or((None, vec![]));
        let toasts = self.toasts.clone();
        let pal = self.pal;
        if hud_on || mv {
            if let Some((title, lines, bars)) = self.hud_fight() {
                sections.insert(0, hud::Section { objectives: vec![], title, col: self.pal.warn, lines, bars });
            }
            // what the mob you're fighting now is good for
            // the newest alerts (quest items, steps done, timers...), for 15 minutes
            if self.settings.popup {
                let now = history::now_secs();
                let rec: Vec<(String, egui::Color32)> = alert::recent(3)
                    .into_iter()
                    .filter(|(t, _, _)| now - t < 15 * 60)
                    .map(|(t, title, body)| {
                        let first = body.lines().next().unwrap_or("").to_string();
                        (format!("{title}{}{} · {}", if first.is_empty() { "" } else { " - " }, first, ago(t)), egui::Color32::from_gray(225))
                    })
                    .collect();
                if !rec.is_empty() {
                    sections.push(hud::Section { objectives: vec![], title: "🔔 Recent".into(), col: self.pal.accent, lines: rec, bars: vec![] });
                }
            }
            // the mob you're on now, or the last one for 20 s after the fight (like the damage meter)
            let now = history::now_secs();
            let mob = self
                .combat
                .active
                .iter()
                .rev()
                .find(|f| !combat::is_enemy_pet(&f.enemy))
                .or_else(|| self.combat.history.last().filter(|f| now - f.end <= 20))
                .map(|f| f.enemy.clone());
            if let (Some(mob), true) = (mob, self.settings.hud_mobinfo) {
                let info = self.mob_info(&mob);
                if !info.is_empty() {
                    sections.insert(1.min(sections.len()), hud::Section { objectives: vec![], title: format!("🔎 {mob}"), col: self.pal.teal, lines: info, bars: vec![] });
                }
            }
        }
        // server / zone going down: a countdown at the very top
        if let Some(n) = self.shutdown.clone() {
            let now = history::now_secs();
            let left = n.at - now;
            let mine = match &n.what {
                crate::shutdown::What::Zone(z) => crate::game::clean_zone(self.current_zone.as_deref().unwrap_or("")).to_lowercase().contains(&z.to_lowercase()),
                _ => true,
            };
            if left < -120 {
                self.shutdown = None;
            } else if mine {
                let title = match &n.what {
                    crate::shutdown::What::Server => "⏳ Server going down".to_string(),
                    crate::shutdown::What::ThisZone => "⏳ This zone shuts down".to_string(),
                    crate::shutdown::What::Zone(z) => format!("⏳ {z} restarting"),
                };
                let line = if left > 0 { format!("in {}", crate::shutdown::countdown(left)) } else { "now - camp or zone out".to_string() };
                let col = if left <= 300 { pal.warn } else { pal.amber };
                let mut lines = vec![(line, col)];
                if left > 0 && left <= 300 && n.what == crate::shutdown::What::Server {
                    lines.push(("camp somewhere safe".to_string(), egui::Color32::from_gray(210)));
                }
                sections.insert(0, hud::Section { objectives: vec![], title, col, lines, bars: vec![] });
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
        if self.settings.spell_timers {
            let sl = self.spell_lines();
            if !sl.is_empty() {
                sections.insert(0, hud::Section { objectives: vec![], title: "✨ Spells".into(), col: pal.violet, lines: sl, bars: vec![] });
            }
        }
        let xp = if hud_on || mv { self.hud_xp() } else { None };
        // zone briefing duplicates "Here" when the HUD shows it
        let brief = if self.settings.ov_here && !sections.is_empty() { None } else { brief };
        // the main window's text scaling (zoom) mustn't blow the overlay up: undo it here
        let zoom = ctx.zoom_factor().max(0.3);
        let w = self.settings.overlay_w.clamp(220.0, 900.0) / zoom;
        let ts = self.settings.overlay_text.clamp(0.6, 1.8) / zoom;
        let per_line = (w / (6.6 * ts)).max(20.0);
        let line_h = |s: &str| 16.0 * ts * (1.0 + (s.chars().count() as f32 / per_line).floor());
        let est = 8.0
            + if hud.is_some() { 52.0 * ts } else { 0.0 }
            + sections.iter().map(|s| 38.0 + s.objectives.iter().map(|o| line_h(&o.action) + line_h(&o.quest)
                + line_h(&o.destination) + o.waypoint.as_deref().map(line_h).unwrap_or(0.) + 10.).sum::<f32>()
                + s.lines.iter().map(|l| line_h(&l.0)).sum::<f32>()).sum::<f32>()
            + if mv { 64.0 } else { 0.0 }
            + if grip { 18.0 * ts } else { 0.0 }
            + brief.as_ref().map(|b| 38.0 + 18.0 * b.2.len() as f32).unwrap_or(0.0)
            + toasts.iter().map(|t| 34.0 + 17.0 * t.lines.len() as f32).sum::<f32>();
        // size to what was actually drawn last frame (the estimate is only for the first frame)
        let h = if self.overlay_h > 20.0 { self.overlay_h } else { est };
        let mut measured: Option<f32> = None;
        let mut drag_done = false;
        let mut adjust: Option<(f32, f32)> = None; // (width change, text change)
        let pos = self.settings.overlay_pos.unwrap_or((40.0, 140.0));
        let mut moved: Option<egui::Pos2> = None;
        let builder = egui::ViewportBuilder::default()
            .with_title("EQL Helper overlay")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_taskbar(false)
            .with_inner_size([w, h.max(40.0)])
            .with_position([pos.0, pos.1])
            // never take focus from the game when it pops up
            .with_active(false)
            // click-through, except the grab bar while the mouse is on it
            .with_mouse_passthrough(!(mv || (grip && self.overlay_grab)));
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("eql_overlay"), builder, |ctx, _class| {
            egui::CentralPanel::default().frame(egui::Frame::none().inner_margin(4.0)).show(ctx, |ui| {
                let content_width = (w - 8.).min(ui.available_width());
                ui.set_width(content_width);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                // where the content starts: the window is sized to what's drawn below this (a panel's
                // own rect always fills the whole window, so it can't be used to measure)
                let top = ui.cursor().min.y;
                ui.spacing_mut().item_spacing.y = 3.0 * ts;
                // every text on the overlay follows its own text size
                let ppp = ctx.pixels_per_point();
                for (_, f) in ui.style_mut().text_styles.iter_mut() {
                    f.size = ((f.size * ts * 0.92).max(8.0) * ppp).round() / ppp;
                }
                if grip {
                    let hot = self.overlay_grab;
                    let r = egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(60, 50, 120, if hot { 235 } else { 120 }))
                        .rounding(5.0)
                        .inner_margin(egui::Margin::symmetric(6.0, 1.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(if hot { "✋ drag to move" } else { "☰ EQL Helper" }).size(10.5 * ts).color(Color32::from_gray(if hot { 255 } else { 190 })));
                        })
                        .response
                        .interact(egui::Sense::drag());
                    if r.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    // is the mouse on the bar? (asked from Windows: the rest of the overlay gets no mouse events)
                    let ppp = ctx.pixels_per_point();
                    let win = ctx.input(|i| i.viewport().inner_rect);
                    if let (Some(win), Some((cx, cy))) = (win, ovwin::cursor()) {
                        let bar = r.rect.translate(win.min.to_vec2()).expand(2.0);
                        grab_now = bar.contains(egui::pos2(cx / ppp, cy / ppp));
                        if grab_now || self.overlay_grab {
                            grip_moved = ctx.input(|i| i.viewport().outer_rect).map(|r| r.min);
                        }
                    }
                }
                if mv {
                    let r = egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(60, 50, 120, 235))
                        .rounding(6.0)
                        .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("✋ Drag this bar to move me").strong().color(Color32::WHITE));
                        })
                        .response
                        .interact(egui::Sense::drag());
                    if r.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    egui::Frame::none().fill(Color32::from_rgba_unmultiplied(30, 26, 60, 235)).rounding(6.0).inner_margin(egui::Margin::symmetric(6.0, 3.0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(RichText::new("🔒 Done").strong()).on_hover_text("Lock it - clicks go through to the game again").clicked() {
                                drag_done = true;
                            }
                            if ui.button("◀ narrower").clicked() {
                                adjust = Some((-30.0, 0.0));
                            }
                            if ui.button("wider ▶").clicked() {
                                adjust = Some((30.0, 0.0));
                            }
                            if ui.button("A−").on_hover_text("Smaller text").clicked() {
                                adjust = Some((0.0, -0.08));
                            }
                            if ui.button("A+").on_hover_text("Bigger text").clicked() {
                                adjust = Some((0.0, 0.08));
                            }
                        });
                    });
                }
                ui.set_opacity(op);
                if let Some((zone, diff, awk, n, risky, conflicts, fetch)) = &hud {
                    hud_frame().fill(Color32::from_rgba_unmultiplied(33, 27, 40, 238)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let mut location = zone.clone().unwrap_or_else(|| "Run /who to find your zone".into());
                        if let Some(d) = diff { location.push_str(&format!("  ·  d{d}")); }
                        if let Some(t) = awk { location.push_str(&format!("  ·  {t}")); }
                        crate::heraldry::label(ui, RichText::new(format!("📍 {location}"))
                            .strong().size(hud_size(ui,14.5*ts)).color(pal.item));
                        if let Some(x) = &xp {
                            ui.add(egui::Label::new(RichText::new(x).color(pal.violet)).wrap());
                        }
                        ui.horizontal_wrapped(|ui| {
                            status_item(ui, format!("🎒 {n} needed here"), if *n > 0 {pal.item} else {pal.weak});
                            if *fetch > 0 { status_item(ui,format!("🏦 {fetch} in storage"),pal.amber); }
                            if *risky > 0 {
                                status_item(ui,format!("⚠ {risky} sold by filter"),pal.warn);
                            } else if !attn.is_empty() {
                                status_item(ui,format!("⚠ {} need attention",attn.len()),pal.orange);
                            } else if *conflicts > 0 {
                                status_item(ui,format!("⚠ {conflicts} conflicts"),pal.amber);
                            } else {
                                status_item(ui,"✔ Clear".into(),pal.good);
                            }
                        });
                    });
                }
                for sec in &sections {
                    ui.set_max_width(content_width);
                    hud_section(ui, sec, ts);
                }
                if let Some((title, _, lines)) = &brief {
                    egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(14, 26, 30, 225))
                        .stroke(egui::Stroke::new(1.5_f32, Color32::from_rgb(80, 200, 190)))
                        .rounding(8.0)
                        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            crate::heraldry::label(ui, RichText::new(format!("📍 {title} - what to do here")).strong().size(13.5 * ts).color(Color32::from_rgb(130, 230, 215)));
                            for (l, c) in lines {
                                ui.label(RichText::new(l).small().color(*c));
                            }
                        });
                }
                for t in &toasts {
                    let age = t.born.elapsed().as_secs_f32();
                    let life = if t.kind == ToastKind::Problem { secs * 2.0 } else { secs };
                    let alpha = (age / 0.25).min(1.0) * ((life - age) / 1.0).clamp(0.0, 1.0);
                    let (bg, edge, title_col) = match t.kind {
                        ToastKind::Loot => (Color32::from_rgba_unmultiplied(40, 32, 10, 225), Color32::from_rgb(240, 190, 70), Color32::from_rgb(255, 214, 110)),
                        ToastKind::Problem => (Color32::from_rgba_unmultiplied(70, 14, 18, 235), Color32::from_rgb(255, 80, 80), Color32::from_rgb(255, 140, 140)),
                        ToastKind::Info => (Color32::from_rgba_unmultiplied(14, 30, 52, 220), Color32::from_rgb(90, 170, 255), Color32::from_rgb(150, 205, 255)),
                        ToastKind::Storage => (Color32::from_rgba_unmultiplied(48, 34, 8, 230), Color32::from_rgb(255, 170, 60), Color32::from_rgb(255, 196, 120)),
                    };
                    ui.scope(|ui| {
                        ui.set_opacity(alpha);
                        egui::Frame::none().fill(bg).stroke(egui::Stroke::new(1.5_f32, edge)).rounding(8.0).inner_margin(egui::Margin::symmetric(10.0, 6.0)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            crate::heraldry::label(ui, RichText::new(format!("{} {}", t.icon, t.title)).strong().size(13.5 * ts).color(title_col));
                            for l in &t.lines {
                                ui.label(RichText::new(l).small().color(Color32::from_gray(225)));
                            }
                        });
                    });
                }
                // content height + the panel's margins (4 top, 4 bottom), less the spacing after the last item
                let m = (ui.cursor().min.y - top - ui.spacing().item_spacing.y).max(0.0) + 8.0;
                measured = Some(m);
                if (m - h).abs() > 2.0 {
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, m.max(30.0))));
                }
            });
            if mv {
                moved = ctx.input(|i| i.viewport().outer_rect).map(|r| r.min);
            }
        });
        if let Some(m) = measured {
            if (m - self.overlay_h).abs() > 3.0 {
                self.overlay_h = m;
                ctx.request_repaint();
            }
        }
        if let Some((dw, dt)) = adjust {
            self.settings.overlay_w = (self.settings.overlay_w + dw * zoom).clamp(220.0, 900.0);
            self.settings.overlay_text = (self.settings.overlay_text + dt).clamp(0.6, 1.8);
            self.overlay_h = 0.0;
            self.save_settings();
        }
        if drag_done {
            self.settings.overlay_move = false;
            self.status = "Overlay moved and locked - clicks go through it again.".into();
            self.save_settings();
        }
        if let Some(p) = moved {
            self.settings.overlay_pos = Some((p.x, p.y));
        }
        if grip {
            if grab_now != self.overlay_grab {
                self.overlay_grab = grab_now;
                ctx.request_repaint();
            }
            if let Some(p) = grip_moved {
                let old = self.settings.overlay_pos.unwrap_or((40.0, 140.0));
                if (p.x - old.0).abs() > 1.0 || (p.y - old.1).abs() > 1.0 {
                    self.settings.overlay_pos = Some((p.x, p.y));
                    if !grab_now {
                        self.save_settings();
                    }
                }
            }
            // keep checking where the mouse is (a few times a second is plenty)
            ctx.request_repaint_after(Duration::from_millis(if self.overlay_grab { 30 } else { 120 }));
        } else {
            self.overlay_grab = false;
        }
        if !toasts.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }

    pub(crate) fn ui_overlay_settings(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.label(RichText::new("A small see-through window that stays on top of the game (use windowed or borderless-windowed mode). Clicks go straight through it.").small().color(pal.weak));
        let mut changed = false;
        changed |= ui.checkbox(&mut self.settings.overlay_on, "Show the overlay").changed();
        changed |= ui
            .checkbox(&mut self.settings.overlay_grip, "Grab bar on top (drag it to move the overlay)")
            .on_hover_text("The overlay is click-through everywhere except this thin bar. Turn off for no bar at all (use Move overlay instead).")
            .changed();
        changed |= ui.checkbox(&mut self.settings.overlay_hud, "Status line while watching (zone · items needed here · problems)").changed();
        changed |= ui
            .checkbox(&mut self.settings.problem_alerts, "Problem alerts: warning tone + flash the taskbar")
            .on_hover_text("Selling a quest item you still need, or your loot filter selling/skipping one")
            .changed();
        changed |= self.ui_spell_settings(ui, pal);
        ui.horizontal_wrapped(|ui| {
            ui.label("Width");
            changed |= ui.add(egui::Slider::new(&mut self.settings.overlay_w, 220.0..=900.0).suffix(" px").step_by(10.0)).changed();
            ui.label("Text");
            changed |= ui.add(egui::Slider::new(&mut self.settings.overlay_text, 0.6..=1.8).step_by(0.05)).changed();
            ui.label("Lines per section");
            changed |= ui.add(egui::Slider::new(&mut self.settings.overlay_lines, 1..=8)).changed();
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Show on it:").strong());
            changed |= ui.checkbox(&mut self.settings.ov_steps, "👉 my current quest steps").changed();
            changed |= crate::heraldry::checkbox(ui, &mut self.settings.ov_here, "🎯 what to get in this zone").changed();
            changed |= ui.checkbox(&mut self.settings.ov_xp, "experience / hour").changed();
            changed |= ui.checkbox(&mut self.settings.ov_dps, "damage meter").on_hover_text("Who's doing how much in the fight you're in (and for 20 s after it ends)").changed();
            changed |= crate::heraldry::checkbox(ui, &mut self.settings.hud_mobinfo, "🔎 what the mob you're fighting is good for").on_hover_text("Quest items it has dropped for you that you still need, quest steps that want it, and its respawn if it's a named").changed();
            changed |= crate::heraldry::checkbox(ui, &mut self.settings.ov_timers, "⏳ timers").changed();
            changed |= crate::heraldry::checkbox(ui, &mut self.settings.ov_ts, "⚒ next tradeskill combine").changed();
        });
        changed |= ui.checkbox(&mut self.settings.briefing, "Zone briefing when you zone in (what to kill, buy, hand in - with waypoints)").changed();
        if self.settings.briefing {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                changed |= ui.checkbox(&mut self.settings.briefing_stay, "keep it up while I'm in the zone").changed();
                if ui.small_button("Show it now").clicked() {
                    if let Some(z) = self.current_zone.clone() {
                        let b = self.make_briefing(&z);
                        self.briefing = Some((z, Instant::now(), b));
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            ui.label("See-through");
            changed |= ui.add(egui::Slider::new(&mut self.settings.overlay_opacity, 0.3..=1.0).show_value(false)).changed();
        });
        ui.horizontal(|ui| {
            ui.label("Cards stay for");
            changed |= ui.add(egui::Slider::new(&mut self.settings.overlay_secs, 3.0..=30.0).suffix(" s").integer()).changed();
            ui.label(RichText::new("(problems twice as long)").small().color(pal.weak));
        });
        ui.horizontal_wrapped(|ui| {
            let was = self.settings.overlay_move;
            if ui.checkbox(&mut self.settings.overlay_move, "Move overlay").on_hover_text("Turn on, then drag the purple bar on the overlay. It locks again (click-through) as soon as you let go.").changed() {
                changed = true;
                if was {
                    self.status = "Overlay position saved.".into();
                }
            }
            ui.label(RichText::new("or put it:").small().color(pal.weak));
            let scr = ui.ctx().input(|i| i.viewport().monitor_size).unwrap_or(egui::vec2(1920.0, 1080.0));
            for (lbl, x, y) in [("↖", 20.0, 80.0), ("↗", scr.x - 400.0, 80.0), ("↙", 20.0, scr.y - 420.0), ("↘", scr.x - 400.0, scr.y - 420.0)] {
                if ui.small_button(lbl).on_hover_text("Snap the overlay to this corner (stays click-through)").clicked() {
                    self.settings.overlay_pos = Some((x, y));
                    changed = true;
                }
            }
            for (lbl, dx, dy) in [("◀", -40.0, 0.0), ("▲", 0.0, -40.0), ("▼", 0.0, 40.0), ("▶", 40.0, 0.0)] {
                if ui.small_button(lbl).on_hover_text("Nudge").clicked() {
                    let p = self.settings.overlay_pos.unwrap_or((40.0, 140.0));
                    self.settings.overlay_pos = Some((p.0 + dx, p.1 + dy));
                    changed = true;
                }
            }
            if ui.button("Test cards").clicked() {
                self.toast(ToastKind::Loot, "🌟", "Goblin Warlord Warbeads".into(), vec!["-> 🎒 Bags".into(), "for Warrior Pike Quests · Legionnaire's Mancatcher".into()]);
                self.toast(ToastKind::Info, "📍", "Crypt of Dalnir".into(), vec!["8 quest items needed here: Dagger Hilt, Sharp Metal Shard...".into()]);
            }
            if ui.button(RichText::new("Test storage card").color(pal.amber)).clicked() {
                self.toast(ToastKind::Storage, "🏦", "Hand-in here - get these out of storage".into(), vec!["Glowing Skull - from 🏰 Bank".into(), "for Lord Korzin (Greenmist (Crusader's Tests))".into()]);
            }
            if ui.button(RichText::new("Test a problem").color(pal.warn)).clicked() {
                self.problem("Sold Petrified Redwood".into(), vec!["Still needed for Warrior Pike Quests · Legionnaire's Mancatcher".into()]);
            }
        });
        if changed {
            self.save_settings();
        }
    }
}

#[cfg(test)]
mod hud_tests {
    use super::*;

    #[test]
    fn a_frame_is_never_laid_out_twice() {
        let passes = |once: bool| {
            let ctx = egui::Context::default();
            if once {
                draw_once(&ctx);
            }
            let out = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::Grid::new("new table").show(ui, |ui| ui.label("x"));
                });
            });
            out.platform_output.num_completed_passes
        };
        assert_eq!((passes(false), passes(true)), (2, 1));
    }

    #[test]
    fn status_and_objective_fit_at_minimum_width() {
        for (width, scale) in [(220.,1.8), (220.,1.35), (340.,0.9), (500.,1.)] {
            let ctx = egui::Context::default();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 1800.))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let right = ui.max_rect().right();
                    for f in ui.style_mut().text_styles.values_mut() { f.size *= scale; }
                    hud_frame().show(ui,|ui|{
                        ui.set_width(ui.available_width());
                        ui.label("Lvl 52 · 13.9% · +133.8%/h · next in 38m · AA 28");
                        ui.horizontal_wrapped(|ui| {
                            status_item(ui,"🎒 1 needed here".into(),Color32::WHITE);
                            status_item(ui,"⚠ 12 need attention".into(),Color32::WHITE);
                        });
                    });
                    assert!(ui.min_rect().right() <= right + 1., "status {width} at {scale}");
                    let objective = hud::Objective {
                        quest: "Beastlord Epic 1.0".into(), step: "Stage 1 · Step 2/4".into(),
                        action: "Kill Spectral Champion or Spectral Commander and loot Gem of the Void (0/2)".into(),
                        destination: "Trakanon's Teeth".into(), here: false,
                        waypoint: Some("/way 3700, 2200 · sources differ".into()),
                    };
                    let section = hud::Section { objectives: vec![objective.clone(),objective], col: Color32::WHITE, ..Default::default() };
                    hud_section(ui,&section,scale);
                    assert!(ui.min_rect().right() <= right + 1., "objective {width} at {scale}");
                });
            });
        }
    }

    #[test]
    fn long_titles_and_meter_rows_wrap_within_hud() {
        for (width, scale) in [(220.0, 1.8), (325.0, 1.0), (600.0, 0.8)] {
            let ctx = egui::Context::default();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let right = ui.max_rect().right();
                    let sample = hud::Section {
                        objectives: vec![],
                        title: "Named respawns in the current zone".into(),
                        col: Color32::WHITE,
                        lines: vec![
                            ("A long tracked objective with multiple words that should wrap safely".into(), Color32::WHITE),
                            ("Current damage per second".into(), Color32::WHITE),
                        ],
                        bars: vec![(1, 0.54)],
                    };
                    hud_section(ui, &sample, scale);
                    assert!(ui.min_rect().right() <= right + 1., "width {width}");
                    assert!(ui.min_rect().height() > 30.);
                });
            });
        }
    }
}
