//! Share your settings (or just your alerts) as a paste-safe code or a file, and load someone else's.
//! Personal things - your folders, character, quest ticks, notes, pins - are never included.

use super::*;
use base64::Engine;

const PREFIX: &str = "EQLH1:";

/// Never shared: they're about you and your PC.
const PERSONAL: &[&str] = &[
    "eq_dir", "log_dir", "character", "wiki_name", "ach_live", "wiki_checked", "wiki_asked", "patch_wiki_asked", "eqp_checked", "eqp_seen", "last_zone", "fac_char", "ts_learned", "ts_checked", "ts_levels", "ts_focus", "notes", "pins", "trip",
    "tracked", "overlay_pos", "full_size", "my_spots", "pot_have", "archive_pending", "archive_last", "setup_seen", "spell_seen", "spell_learned", "spell_learned_rank", "spell_rank", "route_enabled", "route_epics", "corrections",
    "alarms_offered", "clock",
];

/// Alerts, sounds and timers.
const ALERTS: &[&str] = &[
    "popup", "sound", "sounds", "master_volume", "alert_repeats", "log_all_loot", "mute_sold", "problem_alerts", "bonus_alerts", "alarms", "spell_timers", "spell_hide_kinds", "spell_hidden", "spell_warn",
    "spell_sound", "ignored", "hide_muted", "silent_storage", "dawn", "dusk",
];

#[derive(Default)]
pub struct ShareUi {
    pub paste: String,
    pub msg: String,
}

/// A code for these settings: everything shareable, or only the alert ones.
pub fn make_code(settings: &serde_json::Value, alerts_only: bool) -> String {
    let mut out = serde_json::Map::new();
    if let Some(o) = settings.as_object() {
        for (k, v) in o {
            if PERSONAL.contains(&k.as_str()) || (alerts_only && !ALERTS.contains(&k.as_str())) {
                continue;
            }
            out.insert(k.clone(), v.clone());
        }
    }
    let json = serde_json::to_string(&serde_json::Value::Object(out)).unwrap_or_default();
    format!("{PREFIX}{}", base64::engine::general_purpose::STANDARD.encode(json))
}

/// Read a code (or a whole file's text) -> the settings in it.
pub fn read_code(text: &str) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let t = text.trim();
    let body = t.find(PREFIX).map(|i| &t[i + PREFIX.len()..]).ok_or("that isn't an EQL Helper settings code (it starts with EQLH1:)")?;
    let body: String = body.chars().take_while(|c| !c.is_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD.decode(body.as_bytes()).map_err(|_| "the code is incomplete - copy all of it")?;
    let v: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| format!("the code is damaged: {e}"))?;
    match v {
        serde_json::Value::Object(m) => Ok(m),
        _ => Err("the code is damaged".into()),
    }
}

impl App {
    pub(crate) fn ui_share(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        group_box(ui, pal, "🔗 Share settings & alerts", pal.teal, |ui| {
            ui.label(RichText::new("Copy a code to send to a friend (or keep as a backup), or paste one here. Your folders, character, quest ticks, notes and pins are never in it.").small().color(pal.weak));
            let cur = serde_json::to_value(&self.settings).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                if crate::heraldry::Icon::Copy.button(ui, "Copy all my settings").clicked() {
                    ui.ctx().copy_text(share::make_code(&cur, false));
                    self.share_ui.msg = "Settings code copied - paste it anywhere.".into();
                }
                if crate::heraldry::button(ui, "🔔 Copy just alerts, sounds & timers").clicked() {
                    ui.ctx().copy_text(share::make_code(&cur, true));
                    self.share_ui.msg = "Alerts code copied.".into();
                }
                if crate::heraldry::button(ui, "💾 Save to a file").on_hover_text("Saves a .txt next to the program with the code in it").clicked() {
                    let p = app_dir().join(format!("EQL Helper settings {}.txt", wiki_watch::iso(history::now_secs()).get(..10).unwrap_or("")));
                    let text = format!("EQL Helper settings - paste this whole line into Settings > Display > Share settings:\n{}\n", share::make_code(&cur, false));
                    match std::fs::write(&p, text) {
                        Ok(_) => {
                            self.share_ui.msg = format!("Saved {}", p.display());
                            let _ = open::that(app_dir());
                        }
                        Err(e) => self.share_ui.msg = format!("Couldn't save: {e}"),
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.share_ui.paste).hint_text("paste a code (EQLH1:...) or a saved file's text").desired_width(360.0));
                if ui.add_enabled(!self.share_ui.paste.trim().is_empty(), egui::Button::new("Use these settings")).clicked() {
                    match share::read_code(&self.share_ui.paste) {
                        Ok(m) => {
                            let mut v = serde_json::to_value(&self.settings).unwrap_or_default();
                            let mut n = 0;
                            if let Some(o) = v.as_object_mut() {
                                for (k, val) in m {
                                    if o.contains_key(&k) && !share::is_personal(&k) {
                                        o.insert(k, val);
                                        n += 1;
                                    }
                                }
                            }
                            match serde_json::from_value::<Settings>(v) {
                                Ok(s) => {
                                    self.settings = s;
                                    self.save_settings();
                                    self.share_ui.paste.clear();
                                    self.share_ui.msg = format!("Done - {n} settings updated.");
                                }
                                Err(e) => self.share_ui.msg = format!("Couldn't use that code: {e}"),
                            }
                        }
                        Err(e) => self.share_ui.msg = e,
                    }
                }
            });
            if !self.share_ui.msg.is_empty() {
                ui.label(RichText::new(&self.share_ui.msg).small().color(pal.amber));
            }
        });
    }
}

pub fn is_personal(k: &str) -> bool {
    PERSONAL.contains(&k)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let v = serde_json::json!({"eq_dir": "C:\\\\x", "popup": true, "text_scale": 1.2, "sounds": {"a": [true, 0.5]}});
        let all = read_code(&make_code(&v, false)).unwrap();
        assert!(all.get("eq_dir").is_none());
        assert_eq!(all["text_scale"], 1.2);
        let al = read_code(&format!("some text {}\n", make_code(&v, true))).unwrap();
        assert!(al.get("text_scale").is_none() && al["popup"] == true);
        assert!(read_code("nope").is_err());
    }
}
