//! Your own fixes to quest steps: reword a step, hide one that isn't needed, or report a problem.
//! Kept in your settings (and reports also in eql_step_reports.txt next to the program, to send in).

use super::*;

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Correction {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub report: Option<String>,
}

pub struct Edit {
    pub id: String,
    pub original: String,
    pub text: String,
    pub hidden: bool,
    pub report: String,
}

impl App {
    pub(crate) fn correction(&self, id: &str) -> Option<&Correction> {
        self.settings.corrections.get(id)
    }

    pub(crate) fn open_correction(&self, id: &str, original: &str) {
        let c = self.correction(id).cloned().unwrap_or_default();
        *self.corr_edit.borrow_mut() = Some(Edit { id: id.to_string(), original: original.to_string(), text: c.text.unwrap_or_else(|| original.to_string()), hidden: c.hidden, report: c.report.unwrap_or_default() });
    }

    pub(crate) fn ui_correction_window(&mut self, ctx: &egui::Context) {
        let Some(mut e) = self.corr_edit.take() else { return };
        let pal = self.pal;
        let mut keep = true;
        let mut save = false;
        let mut reset = false;
        let title = self.step_title(&e.id).unwrap_or_else(|| e.id.clone());
        egui::Window::new("✏ Fix this step").collapsible(false).resizable(true).default_width(480.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(RichText::new(&title).strong());
            ui.label(RichText::new(format!("Original: {}", e.original)).small().color(pal.weak));
            ui.add_space(4.0);
            ui.label("Step text (what you want to see):");
            ui.add(egui::TextEdit::multiline(&mut e.text).desired_rows(2).desired_width(f32::INFINITY));
            ui.checkbox(&mut e.hidden, "Hide this step - it isn't needed (counts as done)");
            ui.label("What's wrong? (optional - saved to eql_step_reports.txt next to the program so it can be fixed for everyone):");
            ui.add(egui::TextEdit::multiline(&mut e.report).desired_rows(2).desired_width(f32::INFINITY).hint_text("e.g. the NPC is in West Cabilis now, or this item drops from ..."));
            ui.horizontal(|ui| {
                if ui.button(RichText::new("Save").strong()).clicked() {
                    save = true;
                }
                if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    keep = false;
                }
                if self.correction(&e.id).is_some() && ui.button("↺ Back to the original").clicked() {
                    reset = true;
                }
            });
        });
        if reset {
            self.settings.corrections.remove(&e.id);
            if self.cl_progress.marks.get(&e.id).map(|m| m.why == "hidden by you").unwrap_or(false) {
                self.cl_progress.set_manual(&e.id, false);
                self.cl_progress.save();
            }
            self.save_settings();
            return;
        }
        if save {
            let text = (e.text.trim() != e.original.trim() && !e.text.trim().is_empty()).then(|| e.text.trim().to_string());
            let report = (!e.report.trim().is_empty()).then(|| e.report.trim().to_string());
            if let Some(r) = &report {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(app_dir().join("eql_step_reports.txt")) {
                    let _ = writeln!(f, "{}\t{}\t{}\t{}", history::now_secs(), e.id, title, r.replace('\n', " "));
                }
            }
            if e.hidden {
                let m = self.cl_progress.marks.entry(e.id.clone()).or_default();
                m.done = true;
                m.auto = false;
                m.why = "hidden by you".into();
                self.cl_progress.save();
            }
            if text.is_none() && !e.hidden && report.is_none() {
                self.settings.corrections.remove(&e.id);
            } else {
                self.settings.corrections.insert(e.id.clone(), Correction { text, hidden: e.hidden, report });
            }
            self.save_settings();
            self.status = "Saved your fix for this step.".into();
        } else if keep {
            *self.corr_edit.borrow_mut() = Some(e);
        }
    }
}
