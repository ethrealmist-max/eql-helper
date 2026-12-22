//! Server and zone shutdown warnings from the log, for a countdown in the overlay.
//!
//! Wording from real EQL logs:
//! `<SYSTEMWIDE_MESSAGE>: Server coming down in 25 minutes. Please plan accordingly.`
//! `<SYSTEMWIDE_MESSAGE>: Server coming down in 1 minute! Log out immediately!`
//! `<SYSTEMWIDE_MESSAGE>: Server coming down NOW! Log out immediately!`
//! `MESSAGE OF THE DAY: Shutdown Imminent: Server coming down for maintenance at Wed Dec 16 06:00:11 2026. ...`
//! `This zone will shut down in 15 minutes! Please zone elsewhere or use /pickzone. ...`
//! `<SYSTEMWIDE_MESSAGE>:  Secrets : ... Please avoid the Frontier Mountains in the next 5 minutes, as we will be performing rolling restarts on this zone ...`

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// the whole server
    Server,
    /// the zone you're in
    ThisZone,
    /// a named zone being restarted (only matters if you're in it)
    Zone(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub what: What,
    /// when it goes down (unix secs, same clock as the log)
    pub at: i64,
    /// when we read it
    pub seen: i64,
}

fn minutes_in(s: &str) -> Option<i64> {
    // "in 25 minutes" / "in 1 minute" / "in the next 5 minutes"
    let r = s.split_once(" in the next ").or_else(|| s.split_once(" in "))?.1;
    let n: i64 = r.split_whitespace().next()?.parse().ok()?;
    r.split_whitespace().nth(1).filter(|w| w.starts_with("minute"))?;
    Some(n)
}

/// A shutdown warning in this line (body = the text after the timestamp; t = the line's time).
pub fn parse(body: &str, t: i64) -> Option<Notice> {
    let b = body.trim();
    if let Some(r) = b.strip_prefix("<SYSTEMWIDE_MESSAGE>:") {
        let r = r.trim();
        if r.starts_with("Server coming down NOW") {
            return Some(Notice { what: What::Server, at: t, seen: t });
        }
        if r.starts_with("Server coming down in ") {
            return Some(Notice { what: What::Server, at: t + minutes_in(r)? * 60, seen: t });
        }
        if r.contains("rolling restart") {
            let zone = r.split_once("avoid ").map(|x| x.1).and_then(|z| z.split_once(" in the next ")).map(|x| x.0.trim().trim_start_matches("the ").to_string());
            let mins = minutes_in(r).unwrap_or(5);
            return Some(Notice { what: zone.map(What::Zone).unwrap_or(What::ThisZone), at: t + mins * 60, seen: t });
        }
        return None;
    }
    if let Some(r) = b.split_once("Shutdown Imminent: Server coming down for maintenance at ").map(|x| x.1) {
        // "Wed Dec 16 06:00:11 2026. Please visit ..."
        let when = r.split(". ").next().unwrap_or(r).trim_end_matches('.');
        let at = crate::lockouts::log_time(&format!("[{when}] x"))?;
        return Some(Notice { what: What::Server, at, seen: t });
    }
    if b.starts_with("This zone will shut down in ") {
        return Some(Notice { what: What::ThisZone, at: t + minutes_in(b)? * 60, seen: t });
    }
    None
}

/// "12:05" / "45s"
pub fn countdown(secs: i64) -> String {
    let s = secs.max(0);
    if s >= 3600 {
        format!("{}h {:02}m", s / 3600, (s % 3600) / 60)
    } else if s >= 60 {
        format!("{}:{:02}", s / 60, s % 60)
    } else {
        format!("{s}s")
    }
}

impl crate::App {
    /// A box saying how long until the server (or your zone) goes down, while one is coming.
    pub(crate) fn ui_shutdown_badge(&mut self, ui: &mut eframe::egui::Ui) {
        use eframe::egui::{self, Color32, RichText};
        let Some(n) = self.shutdown.clone() else { return };
        let left = n.at - crate::history::now_secs();
        if left < -120 {
            return;
        }
        let label = match &n.what {
            What::Server => "Server down".to_string(),
            What::ThisZone => "Zone shuts down".to_string(),
            What::Zone(z) => {
                let here = crate::game::clean_zone(self.current_zone.as_deref().unwrap_or("")).to_lowercase();
                if !here.contains(&z.to_lowercase()) {
                    return;
                }
                format!("{z} restarts")
            }
        };
        let txt = if left > 0 { format!("⏳ {label} in {}", countdown(left)) } else { format!("⏳ {label} now") };
        let pal = self.pal;
        let col = if left <= 300 { pal.warn } else { pal.amber };
        let b = egui::Button::new(RichText::new(txt).strong().color(Color32::from_rgb(20, 20, 26))).fill(col).min_size(egui::vec2(0.0, 32.0)).rounding(8.0);
        ui.add(b).on_hover_text("From the game's \"coming down\" messages in your log. Camp somewhere safe before it hits zero.");
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_warnings() {
        let n = parse("<SYSTEMWIDE_MESSAGE>: Server coming down in 25 minutes. Please plan accordingly.", 1000).unwrap();
        assert_eq!((n.what, n.at), (What::Server, 1000 + 1500));
        let n = parse("<SYSTEMWIDE_MESSAGE>: Server coming down in 1 minute! Log out immediately!", 1000).unwrap();
        assert_eq!(n.at, 1060);
        assert_eq!(parse("<SYSTEMWIDE_MESSAGE>: Server coming down NOW! Log out immediately!", 1000).unwrap().at, 1000);
        let n = parse("This zone will shut down in 15 minutes! Please zone elsewhere or use /pickzone. Player corpses will appear in the main zone.", 1000).unwrap();
        assert_eq!((n.what, n.at), (What::ThisZone, 1900));
        let n = parse("<SYSTEMWIDE_MESSAGE>:  Secrets : Greetings, Norrath! Please avoid the Frontier Mountains in the next 5 minutes, as we will be performing rolling restarts on this zone across all servers.", 1000).unwrap();
        assert_eq!((n.what, n.at), (What::Zone("Frontier Mountains".into()), 1300));
        let line = "MESSAGE OF THE DAY: Shutdown Imminent: Server coming down for maintenance at Wed Dec 16 06:00:11 2026. Please visit https://everquestlegends.com or our Discord chat for more information.";
        let n = parse(line, 0).unwrap();
        assert_eq!(n.at, crate::lockouts::log_time("[Wed Dec 16 06:00:11 2026] x").unwrap());
        // players talking about it don't count
        assert!(parse("Zarathor tells NewPlayers:1, 'anyone know how long server will be down'", 0).is_none());
        assert!(parse("Bob tells General:1, 'Server coming down in 5 minutes lol'", 0).is_none());
    }

    #[test]
    fn countdown_text() {
        assert_eq!(countdown(725), "12:05");
        assert_eq!(countdown(45), "45s");
        assert_eq!(countdown(-5), "0s");
    }
}
