//! "Is everything set up?" - one checklist with a fix button on every line, shown by itself the first
//! time (or whenever something basic is missing), and always available from Settings and Home.

use super::*;

pub struct Check {
    pub ok: bool,
    /// still works without it (shown amber instead of red)
    pub optional: bool,
    pub title: String,
    pub detail: String,
    pub fix: Option<SetupFix>,
}

#[derive(Clone)]
pub enum SetupFix {
    FindFolder,
    Copy(&'static str),
    Watch,
    Scan,
    PickCharacter(String),
}

/// More places the game may be installed (Daybreak launcher, Steam, other drives).
fn candidate_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = game::DEFAULT_EQ_DIRS.iter().map(PathBuf::from).collect();
    for drive in ["C", "D", "E", "F", "G"] {
        for sub in [
            "EverQuest Legends",
            "Games\\EverQuest Legends",
            "Daybreak\\EverQuest Legends",
            "SteamLibrary\\steamapps\\common\\EverQuest Legends",
            "Program Files (x86)\\Steam\\steamapps\\common\\EverQuest Legends",
            "Users\\Public\\Daybreak Game Company\\Installed Games\\EverQuest Legends",
        ] {
            v.push(PathBuf::from(format!("{drive}:\\{sub}")));
        }
    }
    v
}

/// A real EverQuest Legends folder has the game's files and a Logs folder or maps.
pub fn looks_like_eq(p: &Path) -> bool {
    p.is_dir() && (p.join("eqgame.exe").exists() || p.join("Logs").is_dir() || p.join("eqclient.ini").exists() || p.join("maps").is_dir())
}

pub fn find_eq() -> Option<PathBuf> {
    candidate_dirs().into_iter().find(|p| looks_like_eq(p))
}

impl App {
    pub(crate) fn setup_checks(&self) -> Vec<Check> {
        let mut v = Vec::new();
        let eq = game::find_eq_dir(&self.settings.eq_dir).filter(|p| looks_like_eq(p));
        v.push(Check {
            ok: eq.is_some(),
            optional: false,
            title: match &eq {
                Some(p) => format!("Game folder: {}", p.display()),
                None => "Game folder not found".into(),
            },
            detail: if eq.is_some() { "Logs, inventory exports, loot filter and maps are read from here.".into() } else { "Click Find it - or set it under Settings > Game folders.".into() },
            fix: (eq.is_none()).then_some(SetupFix::FindFolder),
        });
        let logs = self.all_logs();
        let newest = logs.iter().filter_map(|p| std::fs::metadata(p).ok()?.modified().ok()).map(factions::secs).max().map(|s| s as i64);
        let fresh = newest.map(|t| history::now_secs() - t < 2 * 86400).unwrap_or(false);
        v.push(Check {
            ok: fresh,
            optional: false,
            title: match newest {
                Some(t) if fresh => format!("Logging is on (last written {})", ago(t)),
                Some(t) => format!("Your log hasn't changed since {} - is logging on?", ago(t)),
                None => "No log files yet - logging is probably off".into(),
            },
            detail: "Type /log on in game once (it stays on). The app reads loot, zones and kills from the log.".into(),
            fix: (!fresh).then_some(SetupFix::Copy("/log on")),
        });
        let chars: Vec<String> = logs
            .iter()
            .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_string()))
            .filter_map(|s| s.strip_prefix("eqlog_").map(|x| x.split('_').next().unwrap_or("").to_string()))
            .filter(|s| !s.is_empty())
            .collect();
        let have_char = !self.settings.character.trim().is_empty();
        v.push(Check {
            ok: have_char || chars.len() <= 1,
            optional: true,
            title: if have_char { format!("Character: {}", self.settings.character) } else if let Some(c) = chars.first() { format!("Character: {c} (from your newest log)") } else { "Character not known yet".into() },
            detail: if chars.len() > 1 && !have_char { format!("Several characters have logs ({}). Pick the one you're playing.", chars.join(", ")) } else { "Used for your loot filter, factions and progress.".into() },
            fix: if chars.len() > 1 && !have_char { chars.first().cloned().map(SetupFix::PickCharacter) } else { None },
        });
        v.push(Check {
            ok: self.watching.is_some(),
            optional: false,
            title: if self.watching.is_some() { "Watching your log".into() } else { "Not watching your log".into() },
            detail: "While watching: loot alerts, zone briefings, auto-scans, experience and lockouts update by themselves.".into(),
            fix: (self.watching.is_none()).then_some(SetupFix::Watch),
        });
        v.push(Check {
            ok: self.chr.level.is_some() && !self.chr.classes.is_empty(),
            optional: true,
            title: match (self.chr.level, self.chr.classes.is_empty()) {
                (Some(l), false) => format!("Level {l} {}", self.chr.classes.join("/")),
                _ => "Level and classes not known yet".into(),
            },
            detail: "Type /who in game - the app reads your level and class combo from it.".into(),
            fix: (self.chr.classes.is_empty()).then_some(SetupFix::Copy("/who")),
        });
        let inv_ok = self.scan_info.as_ref().map(|s| history::now_secs() - s.file_time < 3 * 86400).unwrap_or(false);
        v.push(Check {
            ok: inv_ok,
            optional: true,
            title: match &self.scan_info {
                Some(s) => format!("Inventory export {}", ago(s.file_time)),
                None => "No inventory export yet".into(),
            },
            detail: "Open your bank, Dragon's Hoard and Tradeskill Depot, then type /outputfile inventory. It's read automatically.".into(),
            fix: if self.new_inv_file { Some(SetupFix::Scan) } else if !inv_ok { Some(SetupFix::Copy("/outputfile inventory")) } else { None },
        });
        v.push(Check {
            ok: !self.fac_files.is_empty(),
            optional: true,
            title: if self.fac_files.is_empty() { "No faction export yet".into() } else { "Faction export found".into() },
            detail: "Type /outputfile faction - quests check your faction requirements with it.".into(),
            fix: (self.fac_files.is_empty()).then_some(SetupFix::Copy("/outputfile faction")),
        });
        let book = self.spellbook();
        v.push(Check {
            ok: book.time > 0,
            optional: true,
            title: if book.time > 0 { format!("Spell book export {}", ago(book.time)) } else { "No spell book export yet".into() },
            detail: "Type /outputfile spellbook (and /outputfile missingspells) - spell ranks, the buff planner and the spells you could still get use them.".into(),
            fix: (book.time == 0).then_some(SetupFix::Copy("/outputfile spellbook")),
        });
        v.push(Check {
            ok: self.lf.path.is_some(),
            optional: true,
            title: if self.lf.path.is_some() { "Loot filter found".into() } else { "No loot filter file yet".into() },
            detail: "Made by the game when you set a loot rule (/advloot > Edit Filters). Used to warn you before a quest item gets sold.".into(),
            fix: None,
        });
        let maps = eq.as_ref().map(|d| d.join("maps").is_dir()).unwrap_or(false);
        v.push(Check { ok: maps, optional: true, title: if maps { "Maps folder found".into() } else { "No maps folder".into() }, detail: "The Map screen draws your game's own map files.".into(), fix: None });
        v
    }

    pub(crate) fn setup_problems(&self) -> usize {
        self.setup_checks().iter().filter(|c| !c.ok && !c.optional).count()
    }

    pub(crate) fn ui_setup_list(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let mut act: Option<SetupFix> = None;
        for c in self.setup_checks() {
            ui.horizontal_wrapped(|ui| {
                let (icon, col) = if c.ok { ("✔", pal.good) } else if c.optional { ("○", pal.amber) } else { ("✖", pal.warn) };
                ui.label(RichText::new(icon).strong().size(16.0).color(col));
                ui.label(RichText::new(&c.title).strong().color(if c.ok { ui.visuals().text_color() } else { col }));
                if let Some(f) = &c.fix {
                    let label = match f {
                        SetupFix::FindFolder => "🔍 Find it".to_string(),
                        SetupFix::Copy(cmd) => format!("📋 Copy {cmd}"),
                        SetupFix::Watch => "▶ Start watching".to_string(),
                        SetupFix::Scan => "Read it now".to_string(),
                        SetupFix::PickCharacter(c) => format!("Use {c}"),
                    };
                    if ui.button(label).clicked() {
                        act = Some(f.clone());
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add_space(26.0);
                ui.label(RichText::new(&c.detail).small().color(pal.weak));
            });
        }
        if let Some(f) = act {
            let ctx = ui.ctx().clone();
            match f {
                SetupFix::FindFolder => match find_eq() {
                    Some(p) => {
                        self.settings.eq_dir = p.display().to_string();
                        self.save_settings();
                        self.status = format!("Found the game in {}", p.display());
                        self.fac_refresh(true);
                    }
                    None => {
                        self.status = "Couldn't find it automatically - set it under Settings > Game folders (Browse).".into();
                        self.set_tab(Tab::Log);
                    }
                },
                SetupFix::Copy(c) => self.copy_command(&ctx, c),
                SetupFix::Watch => self.toggle_watch(&ctx),
                SetupFix::Scan => self.scan_clicked(&ctx),
                SetupFix::PickCharacter(c) => {
                    self.settings.character = c;
                    self.save_settings();
                    self.char_refresh(&ctx);
                }
            }
        }
    }

    /// Shown by itself the first time, and whenever something essential is missing at start-up.
    pub(crate) fn ui_setup_window(&mut self, ctx: &egui::Context) {
        if !self.setup_open {
            return;
        }
        let mut open = true;
        let mut done = false;
        egui::Window::new(RichText::new("👋 Let's get you set up").strong().size(18.0))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(620.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Everything below is read from files the game writes - nothing touches the game itself. Green means ready.");
                ui.separator();
                self.ui_setup_list(ui);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.settings.auto_watch, "Start watching my log when the app opens");
                    if ui.button(RichText::new("Done").strong()).clicked() {
                        done = true;
                    }
                });
                ui.label(RichText::new("You can open this list again any time from Settings (Setup checklist).").small().color(pal_weak(ui)));
            });
        if done {
            // finish on your own data
            self.set_tab(Tab::Home);
        }
        if !open || done {
            self.setup_open = false;
            self.settings.setup_seen = true;
            self.save_settings();
        }
    }
}

impl App {
    /// Characters with a log file (name, server), newest first.
    pub(crate) fn log_characters(&self) -> Vec<(String, String)> {
        self.memo("log_chars", 10_000, |a| {
            let mut logs: Vec<(std::time::SystemTime, PathBuf)> = a.all_logs().into_iter().filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p))).collect();
            logs.sort_by(|x, y| y.0.cmp(&x.0));
            let mut out: Vec<(String, String)> = Vec::new();
            for (_, p) in logs {
                let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_string()) else { continue };
                let Some(rest) = stem.strip_prefix("eqlog_") else { continue };
                let mut it = rest.splitn(2, '_');
                let (n, srv) = (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string());
                if !n.is_empty() && !out.iter().any(|(m, s)| m.eq_ignore_ascii_case(&n) && *s == srv) {
                    out.push((n, srv));
                }
            }
            out
        })
    }

    /// Top bar: which character the app follows (only shown when you have more than one).
    pub(crate) fn ui_char_picker(&mut self, ui: &mut egui::Ui) {
        let chars = self.log_characters();
        if chars.len() < 2 {
            return;
        }
        let cur = self.settings.character.trim().to_string();
        let label = if cur.is_empty() { format!("👤 {} (auto)", chars[0].0) } else { format!("👤 {cur}") };
        let mut pick: Option<String> = None;
        egui::ComboBox::from_id_salt("charpick").selected_text(label).width(150.0).show_ui(ui, |ui| {
            if ui.selectable_label(cur.is_empty(), "Follow whoever I'm playing").on_hover_text("Uses the character whose log was written to last").clicked() {
                pick = Some(String::new());
            }
            ui.separator();
            for (n, srv) in &chars {
                if ui.selectable_label(cur.eq_ignore_ascii_case(n), format!("{n}  ({srv})")).clicked() {
                    pick = Some(n.clone());
                }
            }
        });
        if let Some(c) = pick {
            if !c.eq_ignore_ascii_case(&cur) {
                let ctx = ui.ctx().clone();
                self.settings.character = c.clone();
                self.save_settings();
                self.char_refresh(&ctx);
                self.fac_refresh(true);
                // follow the other log
                if self.watching.is_some() {
                    self.toggle_watch(&ctx);
                    self.toggle_watch(&ctx);
                }
                self.status = if c.is_empty() { "Following whoever you're playing.".into() } else { format!("Now following {c}.") };
            }
        }
    }
}

fn pal_weak(ui: &egui::Ui) -> Color32 {
    ui.visuals().weak_text_color()
}
