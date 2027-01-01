//! Log archiving: move your eqlog_*.txt into Logs\archive as a .gz and let the game start a fresh one.
//! Nothing is lost - everything that reads your whole history (drop rates, motes, character, lockouts)
//! reads the archives too.
//!
//! Works while you play: the log is copied into the archive, checked, then emptied in place, so the game
//! just keeps writing to it. Only if Windows won't let the app open the log does it wait and retry.

use super::*;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::io::{Read, Write};

/// Logs\archive next to the log.
pub fn archive_dir(log: &Path) -> PathBuf {
    log.parent().map(|p| p.join("archive")).unwrap_or_else(|| PathBuf::from("archive"))
}

/// The log being archived right now (renamed away from .txt so nothing reads it as a live log).
fn moving_path(log: &Path) -> PathBuf {
    let mut s = log.as_os_str().to_owned();
    s.push(".archiving");
    PathBuf::from(s)
}

/// "eqlog_Aylia_freeport" from any of its archive names
fn stem_of(log: &Path) -> String {
    log.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// Archives of this log, oldest first.
pub fn archives_for(log: &Path) -> Vec<PathBuf> {
    let stem = stem_of(log).to_lowercase();
    let mut v: Vec<PathBuf> = std::fs::read_dir(archive_dir(log))
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                    n.starts_with(&format!("{stem}_")) && (n.ends_with(".txt.gz") || n.ends_with(".txt"))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// The text of a log, plain or .gz.
pub fn read_log(p: &Path) -> Option<String> {
    let b = std::fs::read(p).ok()?;
    if p.extension().map(|e| e.eq_ignore_ascii_case("gz")).unwrap_or(false) {
        let mut out = Vec::new();
        GzDecoder::new(&b[..]).read_to_end(&mut out).ok()?;
        return Some(String::from_utf8_lossy(&out).replace('\0', ""));
    }
    Some(String::from_utf8_lossy(&b).replace('\0', ""))
}

/// "[Sun Dec 13 20:07:32 2026] ..." -> "2026-12-13"
fn line_date(line: &str) -> Option<String> {
    let ts = line.strip_prefix('[')?.split(']').next()?;
    let p: Vec<&str> = ts.split_whitespace().collect();
    if p.len() != 5 {
        return None;
    }
    let mon = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| *m == p[1])? + 1;
    let d: u32 = p[2].parse().ok()?;
    let y: u32 = p[4].parse().ok()?;
    Some(format!("{y:04}-{mon:02}-{d:02}"))
}

/// The dates a log covers: ("2026-12-13", "2026-12-15")
fn date_range(bytes: &[u8]) -> (String, String) {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(64 * 1024)]);
    let first = head.lines().find_map(line_date).unwrap_or_else(|| "start".into());
    let tail = String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(64 * 1024)..]);
    let last = tail.lines().rev().find_map(line_date).unwrap_or_else(|| first.clone());
    (first, last)
}

#[derive(Debug)]
pub enum ArchiveErr {
    /// the game has the log open - try again when you camp / close it
    InUse,
    Other(String),
}

/// What an archive run did.
pub struct Archived {
    pub to: PathBuf,
    pub bytes: u64,
    pub gz: u64,
}

/// gzip these bytes to `part`, then check it reads back exactly.
fn write_gz(part: &Path, bytes: &[u8]) -> Result<(), String> {
    {
        let f = std::fs::File::create(part).map_err(|e| format!("couldn't write the archive: {e}"))?;
        let mut enc = GzEncoder::new(std::io::BufWriter::new(f), Compression::default());
        enc.write_all(bytes).map_err(|e| e.to_string())?;
        let mut w = enc.finish().map_err(|e| e.to_string())?;
        w.flush().map_err(|e| e.to_string())?;
    }
    let ok = std::fs::read(part).ok().and_then(|b| {
        let mut out = Vec::new();
        GzDecoder::new(&b[..]).read_to_end(&mut out).ok()?;
        Some(out == bytes)
    });
    if ok != Some(true) {
        let _ = std::fs::remove_file(part);
        return Err("the archive didn't read back correctly".into());
    }
    Ok(())
}

/// Copy the log into Logs\archive as a .gz, then empty the log in place. Works while you play:
/// the game keeps writing to the same (now empty) file. Lines the game adds while the archive is
/// being written are caught and go into the archive too.
pub fn archive_now(log: &Path) -> Result<Archived, ArchiveErr> {
    use std::io::{Seek, SeekFrom};
    // an archive run from an older version that stopped half way
    let moving = moving_path(log);
    let mut pre = Vec::new();
    if moving.exists() {
        pre = std::fs::read(&moving).unwrap_or_default();
    }
    if !log.exists() && pre.is_empty() {
        return Err(ArchiveErr::Other("the log file isn't there".into()));
    }
    // 1. everything so far (open it like the game does: shared, so this works while it's writing)
    let mut f = match std::fs::OpenOptions::new().read(true).write(true).open(log) {
        Ok(f) => f,
        Err(e) => {
            return Err(if matches!(e.raw_os_error(), Some(32) | Some(33) | Some(5)) || e.kind() == std::io::ErrorKind::PermissionDenied { ArchiveErr::InUse } else { ArchiveErr::Other(e.to_string()) });
        }
    };
    let mut bytes = pre;
    f.read_to_end(&mut bytes).map_err(|e| ArchiveErr::Other(format!("couldn't read it: {e}")))?;
    if bytes.is_empty() {
        return Err(ArchiveErr::Other("the log is already empty".into()));
    }
    let (first, last) = date_range(&bytes);
    let dir = archive_dir(log);
    std::fs::create_dir_all(&dir).map_err(|e| ArchiveErr::Other(format!("couldn't make {}: {e}", dir.display())))?;
    let base = format!("{}_{}_to_{}", stem_of(log), first, last);
    let mut to = dir.join(format!("{base}.txt.gz"));
    let mut n = 2;
    while to.exists() {
        to = dir.join(format!("{base}_{n}.txt.gz"));
        n += 1;
    }
    // 2. write and check the archive before touching the log
    let part = to.with_extension("gz.part");
    write_gz(&part, &bytes).map_err(|e| ArchiveErr::Other(format!("{e} - your log wasn't changed")))?;
    // 3. whatever the game wrote meanwhile, then empty the log (a split second between the two)
    let mut extra = Vec::new();
    let _ = f.seek(SeekFrom::Start(bytes.len() as u64 - std::fs::metadata(&moving).map(|m| m.len()).unwrap_or(0).min(bytes.len() as u64)));
    let _ = f.read_to_end(&mut extra);
    f.set_len(0).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        ArchiveErr::Other(format!("couldn't empty the log ({e}) - it wasn't changed"))
    })?;
    let _ = f.seek(SeekFrom::Start(0));
    drop(f);
    if !extra.is_empty() {
        bytes.extend_from_slice(&extra);
        if write_gz(&part, &bytes).is_err() {
            // keep those lines no matter what
            let _ = std::fs::write(dir.join(format!("{base}_last_lines.txt")), &extra);
        }
    }
    std::fs::rename(&part, &to).map_err(|e| ArchiveErr::Other(e.to_string()))?;
    let _ = std::fs::remove_file(&moving);
    let gz = std::fs::metadata(&to).map(|m| m.len()).unwrap_or(0);
    Ok(Archived { to, bytes: bytes.len() as u64, gz })
}

pub fn mb(b: u64) -> String {
    format!("{:.1} MB", b as f64 / 1_048_576.0)
}

impl App {
    /// Every log you have for full-history counts: the archives (oldest first), then the live logs.
    pub(crate) fn all_logs_full(&self) -> Vec<PathBuf> {
        let mut v = Vec::new();
        for l in self.all_logs() {
            v.extend(archives_for(&l));
            let m = moving_path(&l);
            if m.exists() {
                v.push(m);
            }
            v.push(l);
        }
        v
    }

    /// The log for the character you follow.
    fn archive_target(&self) -> Option<PathBuf> {
        let mut logs = self.all_logs();
        let want = self.settings.character.to_lowercase();
        logs.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        logs.reverse();
        logs.iter().find(|p| !want.is_empty() && p.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with(&format!("eqlog_{want}_"))).unwrap_or(false)).or(logs.first()).cloned()
    }

    /// Try to archive now; if the game has the log open, remember to do it later.
    pub(crate) fn archive_log(&mut self, quiet: bool) {
        let Some(log) = self.archive_target() else {
            self.status = "No log file found to archive.".into();
            return;
        };
        match archive_now(&log) {
            Ok(a) => {
                self.settings.archive_pending = false;
                self.settings.archive_last = history::now_secs();
                self.save_settings();
                let name = a.to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                self.status = format!("Log archived: {} -> {} ({name}). Your log is empty again and carries on as you play.", mb(a.bytes), mb(a.gz));
                self.toast(ToastKind::Info, "🗄", "Log archived".into(), vec![format!("{} squeezed to {} in Logs\\archive", mb(a.bytes), mb(a.gz))]);
            }
            Err(ArchiveErr::InUse) => {
                if !self.settings.archive_pending || !quiet {
                    self.status = "Windows wouldn't let the app open your log right now - it'll try again every minute until it can.".into();
                }
                self.settings.archive_pending = true;
                self.save_settings();
            }
            Err(ArchiveErr::Other(e)) => {
                self.settings.archive_pending = false;
                self.save_settings();
                self.status = format!("Couldn't archive the log: {e}");
            }
        }
    }

    /// Once a minute: a waiting archive, or the size limit.
    pub(crate) fn archive_tick(&mut self) {
        if self.archive_checked.map(|t| t.elapsed() < Duration::from_secs(60)).unwrap_or(false) {
            return;
        }
        self.archive_checked = Some(Instant::now());
        if self.settings.archive_pending {
            self.archive_log(true);
            return;
        }
        if self.settings.archive_mb > 0 {
            if let Some(log) = self.archive_target() {
                let len = std::fs::metadata(&log).map(|m| m.len()).unwrap_or(0);
                if len > self.settings.archive_mb as u64 * 1_048_576 {
                    self.archive_log(true);
                }
            }
        }
    }

    pub(crate) fn ui_log_archive(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        group_box(ui, pal, "🗄 Log archive", pal.teal, |ui| {
            let Some(log) = self.archive_target() else {
                ui.label(RichText::new("No log file found yet.").color(pal.weak));
                return;
            };
            let len = std::fs::metadata(&log).map(|m| m.len()).unwrap_or(0);
            let arch = archives_for(&log);
            let alen: u64 = arch.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
            ui.label(format!("{} is {} right now.", log.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), mb(len)));
            ui.label(
                RichText::new("Archiving squeezes it into Logs\\archive (usually to about a tenth of the size) and empties the log - works while you play. Nothing is lost: drop rates, motes, your character stats and lockouts all read the archives too.")
                    .small()
                    .color(pal.weak),
            );
            ui.horizontal_wrapped(|ui| {
                if self.settings.archive_pending {
                    crate::heraldry::label(ui, RichText::new("⏳ Couldn't open the log - trying again every minute.").color(pal.amber));
                    if ui.small_button("Cancel").clicked() {
                        self.settings.archive_pending = false;
                        self.save_settings();
                    }
                } else if crate::heraldry::button(ui, "🗄 Archive my log now").on_hover_text("Works while you play - the log is copied, checked, then emptied and the game keeps writing to it").clicked() {
                    self.archive_log(false);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Archive by itself when the log gets bigger than");
                let mut v = self.settings.archive_mb;
                if ui.add(egui::DragValue::new(&mut v).range(0..=2000).speed(1.0).suffix(" MB")).on_hover_text("0 = never").changed() {
                    self.settings.archive_mb = v;
                    self.save_settings();
                }
                ui.label(RichText::new("(0 = only when I click)").small().color(pal.weak));
            });
            if !arch.is_empty() {
                ui.label(RichText::new(format!("{} archive{} ({} in all){}", arch.len(), if arch.len() == 1 { "" } else { "s" }, mb(alen), if self.settings.archive_last > 0 { format!(" · last one {}", ago(self.settings.archive_last)) } else { String::new() })).small());
                for p in arch.iter().rev().take(6) {
                    ui.label(RichText::new(format!("   {}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())).small().color(pal.weak));
                }
                if crate::heraldry::small_button(ui, "📂 Open the archive folder").clicked() {
                    let _ = open::that(archive_dir(&log));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_round_trip() {
        let d = std::env::temp_dir().join(format!("eqlarch_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let log = d.join("eqlog_Bob_legends.txt");
        let text = "[Sun Dec 13 20:07:32 2026] hello\n[Tue Dec 15 21:58:32 2026] You have slain a rat!\n";
        std::fs::write(&log, text).unwrap();
        let a = archive_now(&log).map_err(|e| format!("{e:?}")).unwrap();
        assert_eq!(std::fs::metadata(&log).unwrap().len(), 0, "the log is emptied in place");
        assert!(a.to.file_name().unwrap().to_string_lossy().contains("2026-12-13_to_2026-12-15"));
        assert_eq!(read_log(&a.to).unwrap(), text);
        assert_eq!(archives_for(&log), vec![a.to.clone()]);
        // the game makes a new one; a second archive gets its own name
        std::fs::write(&log, text).unwrap();
        let b = archive_now(&log).map_err(|e| format!("{e:?}")).unwrap();
        assert_ne!(a.to, b.to);
        assert_eq!(archives_for(&log).len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn archive_while_the_game_writes() {
        let d = std::env::temp_dir().join(format!("eqlarch2_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let log = d.join("eqlog_Bob_legends.txt");
        // the "game" keeps its log open for appending
        let mut game = std::fs::OpenOptions::new().create(true).append(true).open(&log).unwrap();
        game.write_all(b"[Sun Dec 13 20:07:32 2026] one\n").unwrap();
        let a = archive_now(&log).map_err(|e| format!("{e:?}")).unwrap();
        game.write_all(b"[Sun Dec 13 20:07:33 2026] two\n").unwrap();
        drop(game);
        assert_eq!(read_log(&a.to).unwrap(), "[Sun Dec 13 20:07:32 2026] one\n");
        assert_eq!(read_log(&log).unwrap(), "[Sun Dec 13 20:07:33 2026] two\n");
        let _ = std::fs::remove_dir_all(&d);
    }
}
