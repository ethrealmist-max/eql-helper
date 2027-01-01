//! Backups of your own data (quest ticks, settings, loot history, notes...) into a `backups` folder
//! next to the app - only when you click Back up now, or once a day if you turn that on (then the
//! newest 7 daily ones are kept; ones you made yourself are never removed).
//! Caches and things the app can rebuild from your logs (fight history, wiki caches) are left out.
//! Restoring happens on the next start, before anything is loaded, so nothing overwrites it.

use super::*;

const KEEP: usize = 7;
const PENDING: &str = "restore_on_start.txt";

pub fn dir() -> PathBuf {
    app_dir().join("backups")
}

/// Files worth keeping: eql_*.json / .jsonl that aren't caches or rebuildable.
fn wanted(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("eql_")
        && (n.ends_with(".json") || n.ends_with(".jsonl"))
        && !n.contains("cache")
        && !n.contains("override")
        && !n.starts_with("eql_fights")
}

fn files_in(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.file_name().and_then(|n| n.to_str()).map(wanted).unwrap_or(false)).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Backups on disk, newest first: (folder name e.g. 2026-12-16, files, bytes).
pub fn list() -> Vec<(String, usize, u64)> {
    let mut v: Vec<(String, usize, u64)> = std::fs::read_dir(dir())
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| {
                    let fs = files_in(&e.path());
                    let bytes = fs.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
                    (e.file_name().to_string_lossy().to_string(), fs.len(), bytes)
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v
}

fn today() -> String {
    let now = history::now_secs();
    let day = (now + local_offset_secs()).div_euclid(86400);
    // civil date from days since 1970-01-01
    let z = day + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Make today's backup if there isn't one, then trim to the newest 7. Returns the folder made.
pub fn daily() -> Option<String> {
    daily_in(&app_dir(), &dir(), &today())
}

/// A backup made now, because you asked ("2026-12-18 15-20"). Never trimmed away.
pub fn now() -> Option<String> {
    let t = history::now_secs() + local_offset_secs();
    let name = format!("{} {:02}-{:02}", today(), t.rem_euclid(86400) / 3600, t.rem_euclid(3600) / 60);
    make_in(&app_dir(), &dir(), &name)
}

fn make_in(src: &Path, root: &Path, name: &str) -> Option<String> {
    let out = root.join(name);
    if out.exists() {
        return None;
    }
    let files = files_in(src);
    if files.is_empty() {
        return None;
    }
    let tmp = root.join(format!(".{name}.partial"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).ok()?;
    for f in &files {
        if let Some(n) = f.file_name() {
            if std::fs::copy(f, tmp.join(n)).is_err() {
                let _ = std::fs::remove_dir_all(&tmp);
                return None;
            }
        }
    }
    std::fs::rename(&tmp, &out).ok()?;
    Some(name.to_string())
}

fn daily_in(src: &Path, root: &Path, day: &str) -> Option<String> {
    make_in(src, root, day)?;
    let mut days: Vec<String> = std::fs::read_dir(root)
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| !n.starts_with('.') && n.len() == 10).collect())
        .unwrap_or_default();
    days.sort();
    while days.len() > KEEP {
        let old = days.remove(0);
        let _ = std::fs::remove_dir_all(root.join(old));
    }
    Some(day.to_string())
}

/// Ask for this backup to be put back the next time the app starts.
pub fn request_restore(day: &str) -> bool {
    std::fs::write(dir().join(PENDING), day).is_ok()
}

pub fn pending_restore() -> Option<String> {
    std::fs::read_to_string(dir().join(PENDING)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn cancel_restore() {
    let _ = std::fs::remove_file(dir().join(PENDING));
}

/// Called first thing at start-up: put a requested backup back. Your current files are
/// first saved as a backup named "<today> before restore" so a restore can be undone.
pub fn apply_pending() -> Option<String> {
    let day = pending_restore()?;
    cancel_restore();
    let from = dir().join(&day);
    if !from.is_dir() {
        return None;
    }
    let _ = daily_in(&app_dir(), &dir(), &format!("{} before restore", today()));
    for f in files_in(&from) {
        if let Some(n) = f.file_name() {
            let _ = std::fs::copy(&f, app_dir().join(n));
        }
    }
    Some(day)
}

impl App {
    pub(crate) fn ui_backups(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        group_box(ui, pal, "🗄 Backups", pal.teal, |ui| {
            ui.label(
                RichText::new("A backup copies your quest ticks, settings, notes, loot history, gear loadouts and other data you made into a \"backups\" folder next to the app. Caches and fight history (rebuilt from your logs) aren't included. Nothing is backed up unless you ask.")
                    .small()
                    .color(pal.weak),
            );
            ui.horizontal_wrapped(|ui| {
                if crate::heraldry::button(ui, RichText::new("💾 Back up now").strong()).clicked() {
                    self.status = match now() {
                        Some(n) => format!("Backed up as \"{n}\"."),
                        None => "Nothing to back up yet (or a backup was already made this minute).".into(),
                    };
                }
                if ui.checkbox(&mut self.settings.auto_backup, "Back up automatically once a day").on_hover_text("Keeps the newest 7 daily backups. Backups you make with Back up now are never removed.").changed() {
                    self.save_settings();
                }
            });
            if let Some(p) = pending_restore() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("↩ \"{p}\" will be restored when you next start the app.")).color(pal.warn));
                    if ui.small_button("Cancel").clicked() {
                        cancel_restore();
                    }
                });
            }
            let l = list();
            if l.is_empty() {
                ui.label(RichText::new("No backups yet.").color(pal.weak));
            }
            for (day, n, bytes) in l {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&day).strong());
                    ui.label(RichText::new(format!("{n} files · {:.1} MB", bytes as f64 / 1_048_576.0)).small().color(pal.weak));
                    if ui.small_button("↩ Restore").on_hover_text("Puts this day's files back the next time you start the app (your current files are backed up first, so you can undo it).").clicked() {
                        if request_restore(&day) {
                            self.status = format!("\"{day}\" will be restored when you restart the app.");
                        }
                    }
                });
            }
            #[cfg(windows)]
            if crate::heraldry::small_button(ui, "📂 Open backups folder").clicked() {
                let _ = std::fs::create_dir_all(dir());
                let _ = std::process::Command::new("explorer").arg(dir()).spawn();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_seven_and_skips_caches() {
        let base = std::env::temp_dir().join(format!("eqlbk_{}", std::process::id()));
        let src = base.join("app");
        let root = base.join("backups");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("eql_checklist_progress.json"), "{}").unwrap();
        std::fs::write(src.join("eql_quest_cache.json"), "{}").unwrap();
        std::fs::write(src.join("eql_fights.json"), "{}").unwrap();
        for d in 1..=9 {
            assert!(daily_in(&src, &root, &format!("2026-12-{d:02}")).is_some());
        }
        assert!(daily_in(&src, &root, "2026-12-09").is_none());
        let days: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().collect();
        assert_eq!(days.len(), 7);
        assert!(root.join("2026-12-09/eql_checklist_progress.json").exists());
        assert!(!root.join("2026-12-09/eql_quest_cache.json").exists());
        assert!(!root.join("2026-12-09/eql_fights.json").exists());
        assert!(!root.join("2026-12-02").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
