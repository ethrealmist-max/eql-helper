//! In-game (Norrath) clock, synced from /time output in your log.
//!
//! EQ time runs 20x real time: 1 game minute = 3 real seconds, 1 game hour =
//! 3 real minutes, 1 game day = 72 real minutes. /time only reports the hour,
//! so each new /time narrows down the minute; the clock shows how sure it is.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const WEEK_MIN: f64 = 7.0 * 1440.0;
/// game minutes per real second
pub const RATE: f64 = 1.0 / 3.0;

pub fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// "Game Time: Saturday, June 28, 3743 - 1 AM" -> (weekday 0-6, hour 0-23, "June 28, 3743")
pub fn parse_time_line(line: &str) -> Option<(usize, u32, String)> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| {
        Regex::new(r"(?i)Game Time:\s*([A-Za-z]+),\s*([A-Za-z]+\s+\d+,\s*\d+)\s*-\s*(\d{1,2})\s*(?::\d+\s*)?(AM|PM)").unwrap()
    });
    let c = r.captures(line)?;
    let wd = WEEKDAYS.iter().position(|d| d.eq_ignore_ascii_case(&c[1]))?;
    let h: u32 = c[3].parse().ok()?;
    if !(1..=12).contains(&h) {
        return None;
    }
    let pm = c[4].eq_ignore_ascii_case("PM");
    let hour = match (h, pm) {
        (12, false) => 0,
        (12, true) => 12,
        (h, false) => h,
        (h, true) => h + 12,
    };
    Some((wd, hour, c[2].to_string()))
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct GameClock {
    /// game minutes into the week (lo..hi) known at real time `at`
    lo: f64,
    hi: f64,
    at: f64,
    pub synced: bool,
    pub last_sync: f64,
    pub date_text: String,
}

impl GameClock {
    fn shift(&self, t: f64) -> (f64, f64) {
        let d = (t - self.at) * RATE;
        (self.lo + d, self.hi + d)
    }

    /// Feed a /time reading taken at real time `t`.
    pub fn observe(&mut self, weekday: usize, hour: u32, date: String, t: f64) {
        let obs_lo = weekday as f64 * 1440.0 + hour as f64 * 60.0;
        let obs_hi = obs_lo + 59.999;
        if self.synced {
            let (mut lo, mut hi) = self.shift(t);
            // bring prediction into the same week as the observation
            let k = ((obs_lo - lo) / WEEK_MIN).round();
            lo += k * WEEK_MIN;
            hi += k * WEEK_MIN;
            let (nlo, nhi) = (lo.max(obs_lo), hi.min(obs_hi));
            if nlo <= nhi {
                self.lo = nlo;
                self.hi = nhi;
            } else {
                // didn't line up (server restart, long gap, clock change): trust the new reading
                self.lo = obs_lo;
                self.hi = obs_hi;
            }
        } else {
            self.lo = obs_lo;
            self.hi = obs_hi;
        }
        self.at = t;
        self.synced = true;
        self.last_sync = t;
        self.date_text = date;
    }

    /// Best estimate of game minutes into the week right now.
    pub fn minutes(&self, t: f64) -> f64 {
        let (lo, hi) = self.shift(t);
        ((lo + hi) / 2.0).rem_euclid(WEEK_MIN)
    }

    /// +/- uncertainty in game minutes
    pub fn uncertainty(&self) -> f64 {
        ((self.hi - self.lo) / 2.0).max(0.0)
    }

    pub fn hour(&self, t: f64) -> u32 {
        ((self.minutes(t) % 1440.0) / 60.0) as u32
    }

    pub fn format(&self, t: f64) -> String {
        let m = self.minutes(t);
        let wd = (m / 1440.0) as usize % 7;
        let mins = (m % 1440.0) as u32;
        format!("{} {}", WEEKDAYS[wd], fmt_hm(mins / 60, mins % 60))
    }

    /// Real seconds until the game clock next reads `hour`:00.
    pub fn secs_until_hour(&self, hour: u32, t: f64) -> f64 {
        let day_min = self.minutes(t) % 1440.0;
        let target = hour as f64 * 60.0;
        let mut diff = target - day_min;
        if diff <= 0.0 {
            diff += 1440.0;
        }
        diff / RATE
    }
}

pub fn fmt_hm(h: u32, m: u32) -> String {
    let (h12, ap) = match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h - 12, "PM"),
    };
    format!("{h12}:{m:02} {ap}")
}

pub fn fmt_hour(h: u32) -> String {
    let (h12, ap) = match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h - 12, "PM"),
    };
    format!("{h12} {ap}")
}

/// "4m 30s" / "1h 02m" style real-time countdown
pub fn fmt_countdown(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    if s >= 3600 {
        format!("{}h {:02}m", s / 3600, (s / 60) % 60)
    } else if s >= 60 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{s}s")
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Alarm {
    pub label: String,
    pub hour: u32,
    pub enabled: bool,
    /// warn this many real minutes ahead (0 = exactly at the hour)
    pub warn_mins: u32,
    #[serde(default)]
    pub last_fired: f64,
}

pub fn default_alarms() -> Vec<Alarm> {
    let a = |label: &str, hour: u32| Alarm { label: label.into(), hour, enabled: false, warn_mins: 2, last_fired: 0.0 };
    vec![
        a("Froglok Raiders spawn - Swamp of No Hope (Greenmist #2)", 20),
        a("Tracker Azeal walks out - Tomar's Terrorfields / Firiona Vie (Greenmist #5)", 21),
        a("Lurking Hopeful is up - Warsliks Woods (Berserker epic)", 23),
        a("Praklion spawns - Dagnor's Cauldron (Berserker epic)", 23),
        a("Male seeker is back (daytime 7am-9pm) - Temple of Solusek Ro (Cleric epic)", 7),
        a("Mystic Dovan spawns (after 9pm; Captain Nedar by day) - Swamp of No Hope (Shaman Skulls)", 21),
        a("Night (8pm-6am): dread wolves up - Kithicor Forest (Magician epic, page 1)", 20),
        a("Night: Dance of the Fireflies for the Firefly Globe - Karnor's Castle (Ranger / Druid epic)", 20),
        a("Night: dark elves at the cabin ruins for General V'ghera - Kithicor Forest (Rogue epic / Guise of the Coercer)", 20),
        a("Malka Rale appears (8-10pm) - Qeynos Aqueducts (Guise of the Coercer / Rogue epic)", 20),
        a("Night: Vilnius the Small replaces the brigand - Western Plains of Karana (Rogue epic)", 20),
        a("Founy Jestands is back (gone 8-10 AM) - North Kaladim, Stained Parchment Top (Rogue epic / Guise of the Coercer)", 10),
        a("Tani N`Mar is back (gone 7-8 PM) - Neriak Third Gate, Stained Parchment Bottom (Rogue epic / Guise of the Coercer)", 20),
        a("Daytime (6 AM-6 PM): living Lord Grimrot - Southern Karana (Torrid Corruptor)", 6),
    ]
}

/// Suggested timers that were renamed in an update: old name -> new name (your on/off and warning
/// time are kept).
pub const RENAMED_ALARMS: &[(&str, &str)] = &[(
    "Night: dark elves at the cabin ruins for General V'ghera - Kithicor Forest (Rogue epic)",
    "Night: dark elves at the cabin ruins for General V'ghera - Kithicor Forest (Rogue epic / Guise of the Coercer)",
)];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse() {
        assert_eq!(parse_time_line("[Sun Dec 13 18:50:01 2026] Game Time: Saturday, June 28, 3743 - 1 AM").map(|x| (x.0, x.1)), Some((6, 1)));
        assert_eq!(parse_time_line("Game Time: Monday, May 2, 3126 - 12 AM").map(|x| x.1), Some(0));
        assert_eq!(parse_time_line("Game Time: Monday, May 2, 3126 - 12 PM").map(|x| x.1), Some(12));
        assert_eq!(parse_time_line("Game Time: Monday, May 2, 3126 - 7 PM").map(|x| x.1), Some(19));
        assert!(parse_time_line("Earth Time: Sunday, December 13, 2026 - 06:50 PM").is_none());
    }
    #[test]
    fn narrows_and_advances() {
        let mut c = GameClock::default();
        c.observe(1, 5, "x".into(), 1000.0); // Monday 5 AM somewhere in 5:00-5:59
        assert!(c.uncertainty() > 29.0);
        // 3 real minutes later it is one game hour later
        assert_eq!(c.hour(1000.0 + 180.0), 6);
        // at +90s (30 game min) game says it's now 6 AM -> the hour just turned recently
        c.observe(1, 6, "x".into(), 1090.0);
        assert!(c.uncertainty() < 16.0, "{}", c.uncertainty());
        let m = c.minutes(1090.0) % 1440.0;
        assert!((360.0..390.0).contains(&m), "{m}");
        // countdown to 8 PM is between 13 and 14 game hours = 39-42 real minutes
        let s = c.secs_until_hour(20, 1090.0);
        assert!((13.0 * 180.0..14.0 * 180.0 + 1.0).contains(&s), "{s}");
    }
}
