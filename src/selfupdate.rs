//! Updates from GitHub Releases: the app asks GitHub for the newest release now and then, and if it's
//! newer than this build it offers to update. Updating downloads the new .exe, swaps it in for this
//! one (Windows lets a running .exe be renamed) and restarts. Settings and data live next to the exe,
//! so they carry over. Nothing here touches the game.

use super::*;

/// The repository releases come from ("owner/name"). Can be set at build time with EQLH_REPO.
pub const REPO: &str = match option_env!("EQLH_REPO") {
    Some(r) => r,
    None => "ethrealmist-max/eql-helper",
};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// How often to look while the app is open.
pub const EVERY_SECS: i64 = 6 * 3600;

#[derive(Clone, Debug, Default)]
pub struct Release {
    pub tag: String,
    pub version: (u32, u32, u32),
    pub notes: String,
    pub exe_url: String,
    pub size: u64,
    pub page: String,
    pub published: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Idle,
    Checking,
    Downloading,
    /// the new exe is in place; restart to use it
    Ready,
    Failed(String),
}

/// "v1.4.2" / "1.4" -> (1, 4, 2)
pub fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let mut it = s.split(|c: char| c == '.' || c == '-' || c == '+').map(|p| p.parse::<u32>());
    let a = it.next()?.ok()?;
    let b = it.next().and_then(|x| x.ok()).unwrap_or(0);
    let c = it.next().and_then(|x| x.ok()).unwrap_or(0);
    Some((a, b, c))
}

pub fn this_version() -> (u32, u32, u32) {
    parse_version(VERSION).unwrap_or((0, 0, 0))
}

/// The newest release, from the GitHub API JSON.
pub fn parse_release(json: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().ok_or("no releases yet")?.to_string();
    let version = parse_version(&tag).ok_or_else(|| format!("odd version {tag}"))?;
    let asset = v["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().map(|n| n.to_lowercase().ends_with(".exe")).unwrap_or(false)).ok_or("the release has no .exe")?;
    Ok(Release {
        tag,
        version,
        notes: v["body"].as_str().unwrap_or("").trim().to_string(),
        exe_url: asset["browser_download_url"].as_str().unwrap_or("").to_string(),
        size: asset["size"].as_u64().unwrap_or(0),
        page: v["html_url"].as_str().unwrap_or("").to_string(),
        published: v["published_at"].as_str().unwrap_or("").chars().take(10).collect(),
    })
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(120)).user_agent(&format!("EQL-Helper/{VERSION}")).try_proxy_from_env(true).build()
}

/// Ask GitHub for the newest release (in a background thread).
pub fn check() -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let r = agent().get(&url).set("Accept", "application/vnd.github+json").call();
    match r {
        Ok(resp) => parse_release(&resp.into_string().map_err(|e| e.to_string())?),
        Err(ureq::Error::Status(404, _)) => Err("no releases yet".into()),
        Err(ureq::Error::Status(c, _)) => Err(format!("GitHub said {c}")),
        Err(e) => Err(format!("couldn't reach GitHub: {e}")),
    }
}

/// The running exe, and where the old one is kept during a swap.
fn paths() -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let stem = exe.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "EQL Helper".into());
    let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    Ok((exe.clone(), dir.join(format!("{stem}.new.exe")), dir.join(format!("{stem}.old.exe"))))
}

/// Download the release's exe and put it in place of this one.
pub fn install(rel: &Release) -> Result<(), String> {
    if rel.exe_url.is_empty() {
        return Err("no download link".into());
    }
    let resp = agent().get(&rel.exe_url).set("Accept", "application/octet-stream").call().map_err(|e| format!("download failed: {e}"))?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(resp.into_reader(), 200 * 1024 * 1024), &mut bytes).map_err(|e| format!("download failed: {e}"))?;
    // a Windows program starts with "MZ"; a GitHub error page doesn't
    if bytes.len() < 1_000_000 || !bytes.starts_with(b"MZ") || (rel.size > 0 && bytes.len() as u64 != rel.size) {
        return Err(format!("the download doesn't look right ({} bytes) - nothing was changed", bytes.len()));
    }
    swap_in(&bytes)
}

fn swap_in(bytes: &[u8]) -> Result<(), String> {
    let (exe, new, old) = paths()?;
    std::fs::write(&new, bytes).map_err(|e| format!("couldn't save the new version: {e}"))?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|e| format!("couldn't move the old version aside: {e}"))?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        // put the old one back
        let _ = std::fs::rename(&old, &exe);
        return Err(format!("couldn't put the new version in place: {e}"));
    }
    Ok(())
}

/// Start the (new) exe; it waits a moment for this one to close.
pub fn restart() -> Result<(), String> {
    let (exe, _, _) = paths()?;
    std::process::Command::new(exe).arg("--after-update").spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// At start-up: tidy the old exe left from an update.
pub fn tidy() {
    if let Ok((_, new, old)) = paths() {
        let _ = std::fs::remove_file(old);
        let _ = std::fs::remove_file(new);
    }
}

impl App {
    /// Look for a new version now and then (start-up, then every few hours).
    pub(crate) fn update_tick(&mut self, ctx: &egui::Context) {
        if !self.settings.update_check || matches!(self.upd_stage, Stage::Checking | Stage::Downloading | Stage::Ready) {
            return;
        }
        let now = history::now_secs();
        let due = self.upd_checked == 0 && self.started.elapsed() > Duration::from_secs(10) || self.upd_checked > 0 && now - self.upd_checked > EVERY_SECS;
        if due {
            self.update_check_now(ctx);
        }
    }

    pub(crate) fn update_check_now(&mut self, ctx: &egui::Context) {
        self.upd_checked = history::now_secs();
        self.upd_stage = Stage::Checking;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Ev::UpdateChecked(check()));
            ctx.request_repaint();
        });
    }

    pub(crate) fn update_install(&mut self, ctx: &egui::Context) {
        let Some(rel) = self.upd_release.clone() else { return };
        self.upd_stage = Stage::Downloading;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Ev::UpdateInstalled(install(&rel)));
            ctx.request_repaint();
        });
    }

    /// A newer release than this build, unless you chose to skip it.
    pub(crate) fn update_available(&self) -> Option<&Release> {
        self.upd_release.as_ref().filter(|r| r.version > this_version() && r.tag != self.settings.update_skip)
    }

    /// Top bar: a button when there's an update.
    pub(crate) fn ui_update_badge(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let label = match (&self.upd_stage, self.update_available()) {
            (Stage::Ready, _) => Some("⬆ Restart to update".to_string()),
            (Stage::Downloading, _) => Some("⬆ Downloading...".to_string()),
            (_, Some(r)) => Some(format!("⬆ Update to {}", r.tag)),
            _ => None,
        };
        if let Some(l) = label {
            if ui.add(egui::Button::new(RichText::new(l).strong().color(egui::Color32::WHITE)).fill(pal.good.linear_multiply(0.8))).on_hover_text("A new version of EQL Helper is out - click for what's new").clicked() {
                self.set_sec = 3;
                self.set_tab(Tab::Log);
            }
        }
    }

    /// Settings: the Updates box.
    pub(crate) fn ui_updates(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let ctx = ui.ctx().clone();
        group_box(ui, pal, "⬆ Updates", pal.good, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("You have version {VERSION}")).strong());
                ui.label(RichText::new(format!("· from github.com/{REPO}")).small().color(pal.weak));
            });
            let mut on = self.settings.update_check;
            if ui.checkbox(&mut on, "Check for new versions by myself (when the app starts, then every few hours)").changed() {
                self.settings.update_check = on;
                self.save_settings();
            }
            ui.add_enabled_ui(self.settings.update_check, |ui| {
                let mut auto = self.settings.update_auto;
                if ui
                    .checkbox(&mut auto, "Install them by myself")
                    .on_hover_text("New versions download and go in place on their own. Found right after you open the app: it restarts into the new version straight away. Found later: it's used the next time you open the app, so nothing interrupts you while you play.")
                    .changed()
                {
                    self.settings.update_auto = auto;
                    self.save_settings();
                }
            });
            match self.upd_stage.clone() {
                Stage::Checking => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Checking...");
                    });
                }
                Stage::Downloading => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Downloading the new version...");
                    });
                }
                Stage::Ready => {
                    ui.label(RichText::new("✔ The new version is in place.").strong().color(pal.good));
                    if ui.button(RichText::new("Restart now").strong()).clicked() {
                        match restart() {
                            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                            Err(e) => self.upd_stage = Stage::Failed(format!("couldn't restart: {e} - close and open the app yourself")),
                        }
                    }
                }
                Stage::Failed(e) => {
                    ui.label(RichText::new(format!("⚠ {e}")).color(pal.warn));
                }
                Stage::Idle => {}
            }
            match self.upd_release.clone() {
                Some(r) if r.version > this_version() => {
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("Version {} is out{}", r.tag, if r.published.is_empty() { String::new() } else { format!(" ({})", r.published) })).strong().size(15.0).color(pal.good));
                    if !r.notes.is_empty() {
                        egui::ScrollArea::vertical().id_salt("upd_notes").max_height(220.0).show(ui, |ui| {
                            for l in r.notes.lines() {
                                ui.label(l.trim_start_matches(['#', ' ']));
                            }
                        });
                    }
                    ui.horizontal_wrapped(|ui| {
                        if self.upd_stage != Stage::Ready && self.upd_stage != Stage::Downloading && ui.button(RichText::new("⬆ Update now").strong()).clicked() {
                            self.update_install(&ctx);
                        }
                        if !r.page.is_empty() && ui.small_button("See it on GitHub").clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(&r.page));
                        }
                        if self.settings.update_skip != r.tag && ui.small_button("Skip this version").clicked() {
                            self.settings.update_skip = r.tag.clone();
                            self.save_settings();
                        }
                    });
                }
                Some(r) => {
                    ui.label(RichText::new(format!("✔ You're up to date (newest is {}).", r.tag)).color(pal.good));
                }
                None => {}
            }
            if !matches!(self.upd_stage, Stage::Checking | Stage::Downloading) && ui.small_button("Check now").clicked() {
                self.update_check_now(&ctx);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_releases() {
        assert_eq!(parse_version("v1.4.2"), Some((1, 4, 2)));
        assert_eq!(parse_version("2.0"), Some((2, 0, 0)));
        assert!(parse_version("v1.10.0") > parse_version("v1.9.9"));
        let j = r#"{"tag_name":"v1.2.0","body":"- new stuff","html_url":"https://github.com/a/b/releases/tag/v1.2.0","published_at":"2026-12-18T10:00:00Z",
            "assets":[{"name":"notes.txt","browser_download_url":"x","size":1},{"name":"EQL-Helper.exe","browser_download_url":"https://github.com/a/b/releases/download/v1.2.0/EQL-Helper.exe","size":29000000}]}"#;
        let r = parse_release(j).unwrap();
        assert_eq!(r.version, (1, 2, 0));
        assert!(r.exe_url.ends_with("EQL-Helper.exe"));
        assert_eq!(r.published, "2026-12-18");
        assert!(parse_release(r#"{"message":"Not Found"}"#).is_err());
    }
}

#[cfg(test)]
mod live {
    #[test]
    #[ignore]
    fn live_release() {
        let r = super::check().unwrap();
        println!("{} {:?} {} bytes {}", r.tag, r.version, r.size, r.exe_url);
        let resp = super::agent().get(&r.exe_url).set("Accept", "application/octet-stream").call().unwrap();
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut resp.into_reader(), &mut b).unwrap();
        println!("downloaded {} bytes, MZ={}", b.len(), b.starts_with(b"MZ"));
        assert_eq!(b.len() as u64, r.size);
    }
}
