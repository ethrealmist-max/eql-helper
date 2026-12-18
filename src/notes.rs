//! Your own notes on any quest or step ("the vendor is in the back room"), kept in your settings.

use super::*;

impl App {
    pub(crate) fn note_of(&self, id: &str) -> Option<&String> {
        self.settings.notes.get(id).filter(|n| !n.trim().is_empty())
    }

    /// "📝" button + the note itself (if any). Works from &self - the editor opens as a window.
    pub(crate) fn note_button(&self, ui: &mut egui::Ui, id: &str, title: &str) {
        let pal = self.pal;
        let has = self.note_of(id).is_some();
        let b = egui::Button::new(RichText::new(if has { "📝 edit note" } else { "📝" }).small().color(if has { pal.violet } else { pal.weak })).frame(false);
        if ui.add(b).on_hover_text("Your own note - only you see it").clicked() {
            *self.note_edit.borrow_mut() = Some((id.to_string(), self.settings.notes.get(id).cloned().unwrap_or_default()));
            let _ = title;
        }
    }

    pub(crate) fn note_line(&self, ui: &mut egui::Ui, id: &str, indent: f32) {
        if let Some(n) = self.note_of(id) {
            let pal = self.pal;
            ui.horizontal_wrapped(|ui| {
                ui.add_space(indent);
                ui.label(RichText::new(format!("📝 {n}")).italics().color(pal.violet));
            });
        }
    }

    pub(crate) fn ui_note_window(&mut self, ctx: &egui::Context) {
        let Some((id, mut text)) = self.note_edit.take() else { return };
        let title = self.step_title(&id).or_else(|| self.qdata.quests.iter().find(|q| q.id == id).map(|q| q.name.clone())).unwrap_or_else(|| id.clone());
        let mut keep = true;
        let mut save = false;
        egui::Window::new("📝 Your note").collapsible(false).resizable(true).default_width(420.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(RichText::new(&title).strong());
            ui.add(egui::TextEdit::multiline(&mut text).desired_rows(4).desired_width(f32::INFINITY).hint_text("anything that helps you next time"));
            ui.horizontal(|ui| {
                if ui.button(RichText::new("Save").strong()).clicked() {
                    save = true;
                }
                if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    keep = false;
                }
                if !text.is_empty() && ui.button("🗑 Delete note").clicked() {
                    text.clear();
                    save = true;
                }
            });
        });
        if save {
            if text.trim().is_empty() {
                self.settings.notes.remove(&id);
            } else {
                self.settings.notes.insert(id, text);
            }
            self.save_settings();
        } else if keep {
            *self.note_edit.borrow_mut() = Some((id, text));
        }
    }
}
