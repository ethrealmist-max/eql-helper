//! Raid lockouts and personal instances, from your log.
//!
//! EQL rules (EQL wiki, Category:Raid Encounters): each raid has a weekly lockout per difficulty, shared by solo and
//! multiplayer versions, that resets Tuesdays at 8 AM Pacific. The first kill of a boss gives full loot and starts the
//! lockout; after that the boss can be killed again every 18 hours for one bonus piece of loot.
//! (Some guides say the bonus resets daily at 8 AM Pacific instead - there's a setting.)

use super::*;

pub const BUILTIN_RAIDS: &str = include_str!("data/raids_wiki.txt");
const HOUR: i64 = 3600;

#[derive(Clone, Debug)]
pub struct RaidBoss {
    pub era: String,
    pub group: String,
    pub name: String,
    /// "mini", "golem"... (from the wiki list)
    pub note: String,
}

/// Parse the wiki's raid list: era headings, a <h3> per raid, "* [[Boss]] (mini)" lines.
pub fn parse_raids(wikitext: &str) -> Vec<RaidBoss> {
    let tag = regex::Regex::new(r"<[^>]+>").unwrap();
    let link = regex::Regex::new(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]").unwrap();
    let mut out = Vec::new();
    let (mut era, mut group) = (String::new(), String::new());
    let mut in_list = false;
    for line in wikitext.lines() {
        let t = line.trim();
        if t.contains("Raid Targets") {
            in_list = true;
            continue;
        }
        if !in_list {
            continue;
        }
        if t.starts_with("==") {
            era = tag.replace_all(t.trim_matches('='), "").trim().to_string();
        } else if t.starts_with("<h3") {
            group = link.replace_all(&tag.replace_all(t, ""), "$1").trim().to_string();
        } else if let Some(r) = t.strip_prefix('*') {
            let name = link.captures(r).map(|c| c[1].trim().to_string()).unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let note = r.rsplit_once('(').map(|(_, n)| n.trim_end_matches(')').trim().to_string()).filter(|n| !n.contains("[[")).unwrap_or_default();
            out.push(RaidBoss { era: era.clone(), group: group.clone(), name, note });
        }
    }
    // "Dragons" is a group in both Kunark and Velious: keep them apart
    let mut eras: HashMap<String, HashSet<String>> = HashMap::new();
    for b in &out {
        eras.entry(b.group.clone()).or_default().insert(b.era.clone());
    }
    for b in out.iter_mut() {
        if eras.get(&b.group).map(|e| e.len() > 1).unwrap_or(false) {
            b.group = format!("{} {}", b.era, b.group);
        }
    }
    out
}

/// In-game name for a wiki title: "Cazic Thule (God)" -> "cazicthule"
fn mob_key(s: &str) -> String {
    let s = s.split(" (").next().unwrap_or(s).to_lowercase();
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}

// ------------------------------------------------------------------ Pacific time
/// Is DST in effect in the US (2nd Sunday of March 2 AM - 1st Sunday of November 2 AM, local)?
fn us_dst(utc: i64) -> bool {
    let year = wiki_watch::iso(utc)[..4].parse::<i64>().unwrap_or(2026);
    // days since epoch for y-m-d
    let days = |y: i64, m: i64, d: i64| -> i64 {
        let y2 = if m <= 2 { y - 1 } else { y };
        let era = y2.div_euclid(400);
        let yoe = y2 - era * 400;
        let mp = (m + 9) % 12;
        let doy = (153 * mp + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    };
    let weekday = |dn: i64| (dn + 4).rem_euclid(7); // 0 = Sunday
    let mar1 = days(year, 3, 1);
    let second_sun_mar = mar1 + (7 - weekday(mar1)) % 7 + 7;
    let nov1 = days(year, 11, 1);
    let first_sun_nov = nov1 + (7 - weekday(nov1)) % 7;
    // 2 AM local: 10:00 UTC in March (PST), 09:00 UTC in November (PDT)
    let start = second_sun_mar * 86400 + 10 * HOUR;
    let end = first_sun_nov * 86400 + 9 * HOUR;
    utc >= start && utc < end
}

pub fn pacific_offset(utc: i64) -> i64 {
    if us_dst(utc) {
        -7 * HOUR
    } else {
        -8 * HOUR
    }
}

/// Next time it's `hour`:00 Pacific on weekday `dow` (0 = Sunday; None = any day), strictly after `now`.
pub fn next_pacific(now: i64, dow: Option<i64>, hour: i64) -> i64 {
    let local = now + pacific_offset(now);
    let day = local.div_euclid(86400);
    for add in 0..9 {
        let d = day + add;
        if let Some(w) = dow {
            if (d + 4).rem_euclid(7) != w {
                continue;
            }
        }
        let local_t = d * 86400 + hour * HOUR;
        let utc = local_t - pacific_offset(local_t - pacific_offset(local_t));
        if utc > now {
            return utc;
        }
    }
    now + 7 * 86400
}

pub fn weekly_reset_after(t: i64) -> i64 {
    next_pacific(t, Some(2), 8) // Tuesday 8 AM Pacific
}

pub fn dur(secs: i64) -> String {
    let s = secs.max(0);
    let (d, h, m) = (s / 86400, s % 86400 / 3600, s % 3600 / 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}

// ------------------------------------------------------------------ saved state
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Kill {
    pub boss: String,
    pub group: String,
    /// EQL difficulty 1-4 when you killed it (None = normal)
    pub diff: Option<u8>,
    pub at: i64,
    /// true = you marked it by hand
    #[serde(default)]
    pub manual: bool,
    /// found in the log, but you unticked it: kept so reading the log again doesn't bring it back
    #[serde(default)]
    pub off: bool,
    /// "Solo" / "Multiplayer" / "Instance" (EQL raid instances, started at a voidling or an instance door), None = open world
    #[serde(default)]
    pub mode: Option<String>,
}

/// "Chardok - Solo", "The Ruins of Sebilis - Solo 1 (Awakened)", "X - Group 3" -> the instance mode
pub fn instance_mode(zone_line: &str) -> Option<String> {
    let l = zone_line.to_lowercase();
    for (w, name) in [(" - solo", "Solo"), (" - group", "Multiplayer"), (" - multiplayer", "Multiplayer"), (" - raid", "Raid")] {
        if l.contains(w) {
            return Some(name.to_string());
        }
    }
    None
}

/// Mode for a "You have entered X" line. Instances started from a door often enter with no
/// "- Solo" suffix ("You have entered The Temple of Droga."), so a zone we just saw
/// "creating instance" for counts as an instance too.
pub fn entered_mode(zone_line: &str, at: i64, instances: &[Instance]) -> Option<String> {
    if let Some(m) = instance_mode(zone_line) {
        return Some(m);
    }
    let z = game::clean_zone(game::split_zone(zone_line.trim_end_matches('.')).0.as_str());
    let made = instances.iter().any(|i| i.at <= at + 5 && at - i.at <= 300 && game::clean_zone(&i.zone).eq_ignore_ascii_case(&z));
    made.then(|| "Instance".to_string())
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Instance {
    pub zone: String,
    pub at: i64,
    /// a raid instance (started at a voidling: "X - Solo is now available", or the game said
    /// "this Raid instance", or a Plane): these don't use one of your instance charges
    #[serde(default)]
    pub raid: bool,
    /// "You earned a refund of your instance charge." (e.g. finishing a Dungeon Crawl)
    #[serde(default)]
    pub refunded: bool,
}

impl Instance {
    /// Did this one use up a charge?
    pub fn used_charge(&self) -> bool {
        !self.raid && !self.refunded
    }
}

/// Raid-only zones in EQL: an instance of one is a raid instance.
fn raid_only_zone(z: &str) -> bool {
    let z = z.to_lowercase();
    ["plane of hate", "plane of fear", "plane of sky"].iter().any(|p| z.contains(p))
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Store {
    pub kills: Vec<Kill>,
    pub instances: Vec<Instance>,
    /// lockout / expedition lines seen in the log, newest last (for messages we don't know yet)
    pub messages: Vec<(i64, String)>,
    /// last weekly reset we told you about
    #[serde(default)]
    pub announced_reset: i64,
    /// bonus-loot timers already announced: (boss, kill time)
    #[serde(default)]
    pub announced_bonus: Vec<(String, i64)>,
}

/// Who says a boss is locked on a difficulty this week.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
pub enum Tick {
    Open,
    /// your log has the kill, but you unticked it
    Unticked,
    /// you marked it
    You,
    Log,
}

impl Store {
    /// The kills that count (not the ones you unticked).
    pub fn live(&self) -> impl Iterator<Item = &Kill> {
        self.kills.iter().filter(|k| !k.off)
    }

    /// Each boss's state per difficulty since `reset`.
    fn ticks(&self, reset: i64) -> std::collections::HashMap<String, [Tick; 5]> {
        let mut m = std::collections::HashMap::new();
        for k in self.kills.iter().filter(|k| k.at >= reset) {
            let t = &mut m.entry(mob_key(&k.boss)).or_insert([Tick::Open; 5])[kill_diff(k) as usize];
            let new = if k.off { Tick::Unticked } else if k.manual { Tick::You } else { Tick::Log };
            if new as u8 > *t as u8 {
                *t = new;
            }
        }
        m
    }

    /// Click on a boss's difficulty. Ticked: your own mark is removed, a kill from the log is only
    /// switched off. Not ticked: the log's kill comes back if there was one, else it's your mark.
    fn toggle(&mut self, boss: &str, group: &str, diff: u8, reset: i64, now: i64) {
        let key = mob_key(boss);
        let here = |k: &Kill| k.at >= reset && kill_diff(k) == diff && mob_key(&k.boss) == key;
        if self.live().any(here) {
            self.kills.retain(|k| !(k.manual && here(k)));
            self.kills.iter_mut().filter(|k| here(k)).for_each(|k| k.off = true);
        } else if self.kills.iter().any(here) {
            self.kills.iter_mut().filter(|k| here(k)).for_each(|k| k.off = false);
        } else {
            self.kills.push(Kill { boss: boss.into(), group: group.into(), diff: Some(diff), at: now, manual: true, off: false, mode: None });
        }
    }

    /// A kill read from the log. None = already had it; else whether it's the first this week on
    /// its difficulty. It takes the place of your own mark for the same lockout.
    fn add_logged(&mut self, kill: Kill) -> Option<bool> {
        let key = mob_key(&kill.boss);
        if self.kills.iter().any(|x| !x.manual && mob_key(&x.boss) == key && (x.at - kill.at).abs() < 300) {
            return None;
        }
        let next = weekly_reset_after(kill.at);
        let week = next - 7 * 86400..next;
        let same = |x: &Kill| mob_key(&x.boss) == key && kill_diff(x) == kill_diff(&kill) && week.contains(&x.at);
        let first = !self.live().any(same);
        self.kills.retain(|x| !(x.manual && same(x)));
        self.kills.push(kill);
        Some(first)
    }

    fn path() -> PathBuf {
        app_dir().join("eql_lockouts.json")
    }
    pub fn load() -> Store {
        std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), t);
        }
    }
}

/// "[Mon Dec 14 18:01:51 2026] ..." -> unix secs (the log is in your PC's local time)
pub fn log_time(line: &str) -> Option<i64> {
    let ts = line.strip_prefix('[')?.split(']').next()?;
    let p: Vec<&str> = ts.split_whitespace().collect();
    if p.len() != 5 {
        return None;
    }
    let mon = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| *m == p[1])? as i64 + 1;
    let d: i64 = p[2].parse().ok()?;
    let y: i64 = p[4].parse().ok()?;
    let hms: Vec<i64> = p[3].split(':').filter_map(|x| x.parse().ok()).collect();
    if hms.len() != 3 {
        return None;
    }
    let y2 = if mon <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (mon + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    let local = days * 86400 + hms[0] * HOUR + hms[1] * 60 + hms[2];
    Some(local - local_offset())
}

/// This PC's offset from UTC, from the difference between now in local time and UTC.
fn local_offset() -> i64 {
    static OFF: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| {
        // Windows/Linux without a tz crate: compare a local timestamp the game would write with UTC
        #[cfg(windows)]
        {
            #[repr(C)]
            struct SystemTime {
                y: u16,
                m: u16,
                dow: u16,
                d: u16,
                h: u16,
                mi: u16,
                s: u16,
                ms: u16,
            }
            extern "system" {
                fn GetLocalTime(t: *mut SystemTime);
                fn GetSystemTime(t: *mut SystemTime);
            }
            let mut l = SystemTime { y: 0, m: 0, dow: 0, d: 0, h: 0, mi: 0, s: 0, ms: 0 };
            let mut u = SystemTime { y: 0, m: 0, dow: 0, d: 0, h: 0, mi: 0, s: 0, ms: 0 };
            unsafe {
                GetLocalTime(&mut l);
                GetSystemTime(&mut u);
            }
            let secs = |t: &SystemTime| (t.d as i64) * 86400 + (t.h as i64) * 3600 + (t.mi as i64) * 60 + t.s as i64;
            let mut diff = secs(&l) - secs(&u);
            if diff > 14 * 3600 {
                diff -= 86400 * ((diff + 43200) / 86400);
            } else if diff < -14 * 3600 {
                diff += 86400 * ((-diff + 43200) / 86400);
            }
            // round to 15 minutes
            (diff as f64 / 900.0).round() as i64 * 900
        }
        #[cfg(not(windows))]
        {
            0
        }
    })
}

impl App {
    pub(crate) fn raid_list(&self) -> Vec<RaidBoss> {
        let fresh = self.qdata.raids_wikitext.as_deref().map(parse_raids).unwrap_or_default();
        if fresh.len() >= 10 {
            fresh
        } else {
            parse_raids(BUILTIN_RAIDS)
        }
    }

    /// Log lines that matter for lockouts: kills of raid bosses, instance creation, lockout messages.
    pub(crate) fn lockout_line(&mut self, line: &str) {
        let at = log_time(line).unwrap_or_else(history::now_secs);
        let body = line.split_once("] ").map(|x| x.1).unwrap_or(line);
        // personal instances
        if let Some(rest) = body.strip_prefix("Player ").and_then(|r| r.split_once(" creating instance ")) {
            let zone = rest.1.trim_end_matches('.').trim();
            let zone = zone.rsplit_once(' ').filter(|(_, n)| n.chars().all(|c| c.is_ascii_digit())).map(|(z, _)| z).unwrap_or(zone);
            if self.lockouts.instances.iter().any(|i| i.at == at) {
                return;
            }
            let zone = game::clean_zone(zone);
            let raid = raid_only_zone(&zone);
            self.lockouts.instances.push(Instance { zone, at, raid, refunded: false });
            let cut = history::now_secs() - 7 * 86400;
            self.lockouts.instances.retain(|i| i.at > cut);
            self.lockouts.save();
            return;
        }
        // which kind of instance the newest one was, and refunds
        if let Some(r) = body.strip_suffix(" is now available to you.") {
            // "The Plane of Fear - Solo is now available to you." = a voidling (raid) instance
            if let Some((_, mode)) = r.rsplit_once(" - ") {
                if !mode.is_empty() {
                    if let Some(i) = self.lockouts.instances.iter_mut().rev().find(|i| (at - i.at).abs() <= 30) {
                        if !i.raid {
                            i.raid = true;
                            self.lockouts.save();
                        }
                    }
                }
            }
            return;
        }
        if body.starts_with("You cannot leave this Raid instance") {
            if let Some(i) = self.lockouts.instances.iter_mut().rev().find(|i| i.at <= at) {
                if !i.raid {
                    i.raid = true;
                    self.lockouts.save();
                }
            }
            return;
        }
        if body.starts_with("You earned a refund of your instance charge") {
            if let Some(i) = self.lockouts.instances.iter_mut().rev().find(|i| i.at <= at && !i.raid && !i.refunded) {
                i.refunded = true;
                self.lockouts.save();
            }
            return;
        }
        // lockout / expedition messages (kept so we learn EQL's wording)
        let low = body.to_lowercase();
        let chat = [" tells ", " says,", " shouts,", " auctions,", " tells the ", "ooc,", "guild,", " group,"].iter().any(|w| low.contains(w));
        if !chat && (low.contains("lockout") || low.contains("expedition") || low.contains("replay timer")) && !self.lockouts.messages.iter().any(|m| m.0 == at && m.1 == body) {
            self.lockouts.messages.push((at, body.to_string()));
            if self.lockouts.messages.len() > 40 {
                self.lockouts.messages.remove(0);
            }
            self.lockouts.save();
            self.feed_dim(&format!("Lockout message: {body}"));
        }
        // raid boss kills ("You have slain X!" or "X has been slain by Y!")
        let victim = body.strip_prefix("You have slain ").map(|v| v.trim_end_matches('!').trim().to_string()).or_else(|| body.split_once(" has been slain by ").map(|x| x.0.trim().to_string()));
        if let Some(v) = victim {
            let k = mob_key(&v);
            if let Some(b) = self.raid_list().into_iter().find(|b| mob_key(&b.name) == k) {
                let kill = Kill { boss: b.name.clone(), group: b.group.clone(), diff: self.zone_diff, at, manual: false, off: false, mode: self.zone_mode.clone() };
                let Some(first) = self.lockouts.add_logged(kill) else { return };
                self.lockouts.save();
                let next = weekly_reset_after(at);
                if self.backfill {
                    return;
                }
                self.toast(
                    ToastKind::Info,
                    "⏳",
                    format!("{} - lockout started", b.name),
                    vec![
                        if first { "Full loot this week. Weekly lockout until Tuesday 8 AM Pacific".into() } else { "Bonus-loot kill (already locked this week)".into() },
                        format!("Weekly reset in {} · bonus loot again in {}", dur(next - history::now_secs()), dur(self.bonus_ready(at) - history::now_secs())),
                    ],
                );
            }
        }
    }

    /// When the next bonus-loot kill is allowed after a kill at `at`.
    pub(crate) fn bonus_ready(&self, at: i64) -> i64 {
        if self.settings.bonus_daily {
            next_pacific(at, None, 8)
        } else {
            at + 18 * HOUR
        }
    }

    /// Weekly reset and bonus-loot reminders (called every few seconds).
    pub(crate) fn lockout_tick(&mut self) {
        let now = history::now_secs();
        let last_reset = weekly_reset_after(now) - 7 * 86400;
        if self.lockouts.announced_reset < last_reset {
            let had = self.lockouts.live().any(|k| k.at < last_reset && k.at > last_reset - 7 * 86400);
            self.lockouts.announced_reset = last_reset;
            self.lockouts.save();
            if had && now - last_reset < 7 * 86400 {
                self.toast(ToastKind::Info, "⏳", "Raid lockouts have reset".into(), vec!["Weekly reset (Tuesday 8 AM Pacific) - full loot is available again".into()]);
            }
        }
        if !self.settings.bonus_alerts {
            return;
        }
        let mut ready: Vec<(String, i64)> = Vec::new();
        for k in self.lockouts.live() {
            let r = self.bonus_ready(k.at);
            if r <= now && now - r < 6 * HOUR && k.at >= last_reset && !self.lockouts.announced_bonus.contains(&(k.boss.clone(), k.at)) {
                ready.push((k.boss.clone(), k.at));
            }
        }
        if !ready.is_empty() {
            let names: Vec<String> = ready.iter().map(|r| r.0.clone()).collect();
            self.lockouts.announced_bonus.extend(ready);
            if self.lockouts.announced_bonus.len() > 200 {
                let n = self.lockouts.announced_bonus.len() - 200;
                self.lockouts.announced_bonus.drain(..n);
            }
            self.lockouts.save();
            self.toast(ToastKind::Info, "⏳", "Bonus loot is ready again".into(), vec![names.join(", ")]);
        }
    }

    /// Raids started but not finished this week, per difficulty: (raid, difficulty, bosses left).
    pub(crate) fn raids_unfinished(&self) -> Vec<(String, u8, Vec<String>)> {
        let mut groups: Vec<String> = Vec::new();
        for b in self.raid_list().into_iter().filter(|b| !later_era(&b.era)) {
            if !groups.contains(&b.group) {
                groups.push(b.group);
            }
        }
        let mut out = Vec::new();
        for g in groups {
            for d in 0..=4u8 {
                let (done, left) = self.raid_progress(&g, Some(d));
                if !done.is_empty() && !left.is_empty() {
                    out.push((g.clone(), d, left));
                }
            }
        }
        out
    }

    pub(crate) fn raid_progress(&self, group: &str, diff: Option<u8>) -> (Vec<String>, Vec<String>) {
        let now = history::now_secs();
        let last_reset = weekly_reset_after(now) - 7 * 86400;
        let mut done = Vec::new();
        let mut left = Vec::new();
        for b in self.raid_list().into_iter().filter(|b| b.group == group && !later_era(&b.era)) {
            let k = mob_key(&b.name);
            if self.lockouts.live().any(|x| mob_key(&x.boss) == k && x.at >= last_reset && (diff.is_none() || Some(kill_diff(x)) == diff)) {
                done.push(b.name);
            } else {
                left.push(b.name);
            }
        }
        (done, left)
    }

    pub(crate) fn ui_lockouts(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let now = history::now_secs();
        let next = weekly_reset_after(now);
        let last_reset = next - 7 * 86400;
        let mut save = false;
        let key = ui.id().with("weekly_raids");
        let (mut page, mut filter, mut query) = ui.data_mut(|d| d.get_temp::<(usize, usize, String)>(key)).unwrap_or_default();
        let mut active: Vec<(usize, Kill)> = self.lockouts.kills.iter().cloned().enumerate().filter(|(_, k)| !k.off && k.at >= last_reset).collect();
        active.sort_by_key(|(_, k)| -k.at);
        let ready = active.iter().filter(|(_, k)| self.bonus_ready(k.at) <= now).count();
        let pill = |ui: &mut egui::Ui, title: &str, on: bool, col: Color32| {
            let ink = if on { crate::nav::tab_ink(col) } else { ui.visuals().text_color() };
            ui.add(egui::Button::new(RichText::new(title).color(ink).strong())
                .fill(if on { col } else { pal.header_bg }).rounding(7.0)
                .min_size(egui::vec2(0., 27.))).clicked()
        };
        ui.horizontal_wrapped(|ui| {
            for (i, label) in ["Raid Targets", &format!("Kill Log ({})", active.len()), "Instances", "Options"].iter().enumerate() {
                if pill(ui, label, i == page, pal.item) { page = i; }
            }
            ui.label(RichText::new(format!("Reset in {}", dur(next - now))).color(pal.violet))
                .on_hover_text("Tuesdays at 8 AM Pacific");
            if ready > 0 && ui.button(RichText::new(format!("Bonus Ready ({ready})")).color(pal.good)).clicked() { page = 1; }
        });
        ui.separator();
        if page == 0 {
            let mut pick = self.settings.lo_diff.filter(|d| *d <= 4);
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("raid_tier")
                    .selected_text(pick.map(diff_label).unwrap_or_else(|| "All Difficulties".into()))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut pick, None, "All Difficulties");
                        for d in 0..=4 { ui.selectable_value(&mut pick, Some(d), diff_label(d)); }
                    });
                ui.add(egui::TextEdit::singleline(&mut query).desired_width(205.).hint_text("Find a boss or raid"));
                if !query.is_empty() && ui.small_button("Clear").clicked() { query.clear(); }
                if ui.button("Scan Logs").on_hover_text("Read the last eight days for missing kills, instances and lockout messages").clicked() {
                    let n = self.backfill_lockouts();
                    self.status = format!("Read {n} lockout-related line(s) from your logs.");
                }
            });
            if pick != self.settings.lo_diff { self.settings.lo_diff = pick; save = true; }
            let search = query.trim().to_lowercase();
            let ticks = self.lockouts.ticks(last_reset);
            let tick = |b: &RaidBoss| ticks.get(&mob_key(&b.name)).copied().unwrap_or([Tick::Open; 5]);
            let scope = pick.map_or(31u8, |d| 1 << d);
            let mut list: Vec<_> = self.raid_list().into_iter()
                .filter(|b| self.settings.lo_later || !later_era(&b.era))
                .filter(|b| search.is_empty() || b.name.to_lowercase().contains(&search) || b.group.to_lowercase().contains(&search))
                .map(|b| {
                    let mask = tick(&b).iter().enumerate().filter(|(_, t)| **t >= Tick::You).fold(0u8, |m, (d, _)| m | 1 << d) & scope;
                    (b, mask)
                }).collect();
            // Keep the wiki's raid and boss order within each expansion.
            list.sort_by_key(|(b, _)| {
                let era = b.era.to_ascii_lowercase();
                if era.contains("kunark") { 0 } else if era.contains("classic") { 1 } else { 2 }
            });
            let total = list.len();
            let done = list.iter().filter(|(_, m)| *m != 0).count();
            ui.add_space(4.);
            ui.horizontal_wrapped(|ui| {
                for (i, (label, n, col)) in [("All", total, pal.violet), ("Remaining", total-done, pal.amber), ("Killed", done, pal.good)].into_iter().enumerate() {
                    if pill(ui, &format!("{label}  {n}"), filter == i, col) { filter = i; }
                }
                ui.label(RichText::new(if pick.is_none() { "Killed on any difficulty this week" } else { "This week on the selected difficulty" }).small().color(pal.weak));
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.;
                for (col, text) in [(pal.good, "From your log"), (pal.violet, "Marked by you")] {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(12., 12.), egui::Sense::hover());
                    ui.painter().rect_filled(r, 3., col);
                    ui.label(RichText::new(text).small());
                    ui.add_space(6.);
                }
                ui.label(RichText::new("Click a difficulty to turn it on or off").small().color(pal.weak));
            });
            ui.add_space(3.);
            ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).fill(pal.good).desired_height(4.));
            ui.add_space(4.);
            let mut mark = None;
            egui::ScrollArea::vertical().id_salt(("targets", filter, pick, &search)).auto_shrink([false,false]).show(ui, |ui| {
                let mut era = String::new();
                let mut rows = list.as_slice();
                while let Some((first, _)) = rows.first() {
                    let n = rows.iter().take_while(|(b,_)| b.era == first.era && b.group == first.group).count();
                    let group = &rows[..n];
                    rows = &rows[n..];
                    let count = group.iter().filter(|(_, m)| *m != 0).count();
                    if (filter == 1 && count == n) || (filter == 2 && count == 0) { continue; }
                    if era != first.era {
                        era.clone_from(&first.era);
                        ui.label(RichText::new(era.to_uppercase()).small().strong().color(pal.violet));
                    }
                    let group_id = key.with((&first.era, &first.group, filter, !search.is_empty()));
                    let mut closed = ui.data_mut(|d| d.get_temp::<bool>(group_id)).unwrap_or_default();
                    egui::Frame::none().fill(pal.header_bg).rounding(6.).inner_margin(5.).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            if ui.add(egui::Button::new(RichText::new(format!("{}  {}", if closed { "+" } else { "−" }, first.group)).strong().color(pal.item)).frame(false)).clicked() {
                                closed = !closed;
                                ui.data_mut(|d| d.insert_temp(group_id, closed));
                            }
                            ui.label(RichText::new(format!("{count}/{n} killed")).small().color(if count == n { pal.good } else { pal.weak }));
                            if pick.is_none() && n > 1 {
                                for d in 0..5 {
                                    let cleared = group.iter().filter(|(_, m)| m & (1 << d) != 0).count();
                                    if cleared > 0 { ui.label(RichText::new(format!("D{d}  {cleared}/{n}")).small().color(pal.good)); }
                                }
                            }
                        });
                    });
                    if closed { continue; }
                    for (boss, mask) in group {
                        let killed = *mask != 0;
                        if (filter == 1 && killed) || (filter == 2 && !killed) { continue; }
                        let ticks = tick(boss);
                        let logged = (0..5).any(|d| scope & (1 << d) != 0 && ticks[d] == Tick::Log);
                        let color = if logged { pal.good } else if killed { pal.violet } else { pal.amber };
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.;
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(75.,24.), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 5., color.linear_multiply(0.065));
                            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, if killed { "Killed" } else { "Open" }, egui::FontId::proportional(14.), color);
                            let room = ui.available_size_before_wrap().x;
                            let chips = if pick.is_some() { 54. } else { 224. };
                            let name_width = if room >= chips + 155. { room - chips - 14. } else { room.max(110.) };
                            ui.allocate_ui_with_layout(egui::vec2(name_width, 24.), egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| {
                                ui.set_min_width(name_width);
                                self.ent(ui, &boss.name, sources::Ent::Npc, RichText::new(&boss.name).strong());
                                if !boss.note.is_empty() {
                                    self.linked_text(ui, &boss.note, |s| RichText::new(s).small().color(pal.weak), pal.teal);
                                }
                            });
                            ui.allocate_ui_with_layout(egui::vec2(chips - 5., 24.), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                for d in 0..=4u8 {
                                    if scope & (1 << d) == 0 { continue; }
                                    let t = ticks[d as usize];
                                    let on = t >= Tick::You;
                                    let fill = if t == Tick::You { pal.violet } else { pal.good };
                                    let chip = egui::Button::new(RichText::new(format!("D{d}")).size(13.).color(if on { crate::nav::tab_ink(fill) } else { pal.weak }))
                                        .fill(if on { fill } else { Color32::TRANSPARENT })
                                        .stroke(egui::Stroke::new(1.0_f32, if on { fill } else { pal.weak.linear_multiply(0.38) }))
                                        .min_size(egui::vec2(31.,24.));
                                    let tip = match t {
                                        Tick::Log => "Killed this week, from your log. Click to untick it.",
                                        Tick::You => "You marked this as killed. Click to untick it.",
                                        Tick::Unticked => "Your log has a kill here, but you unticked it. Click to bring it back.",
                                        Tick::Open => "No kill recorded this week. Click to mark as killed.",
                                    };
                                    if ui.add(chip).on_hover_text(format!("{} · {}\n{tip}", boss.name, diff_label(d))).clicked() {
                                        mark = Some((boss.clone(), d));
                                    }
                                }
                            });
                        });
                    }
                    ui.add_space(5.);
                }
                if era.is_empty() {
                    ui.label(if total == 0 { "No matching raid targets." } else if filter == 1 { "All matching targets killed this week." } else { "No matching kills recorded this week." });
                }
            });
            if let Some((b, d)) = mark {
                self.lockouts.toggle(&b.name, &b.group, d, last_reset, now);
                self.lockouts.save();
            }
        } else {
            egui::ScrollArea::vertical().id_salt(("lockouts",page)).auto_shrink([false,false]).show(ui, |ui| {
                if page == 3 {
                    save |= ui.checkbox(&mut self.settings.lo_later, "Include bosses from unreleased expansions").changed();
                    ui.label("Click a difficulty on Raid Targets to record a missed kill, or to untick one that's wrong.");
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Bonus loot after a locked kill:").small());
                        if ui.radio(!self.settings.bonus_daily, "every 18 hours (EQL wiki)").clicked() {
                            self.settings.bonus_daily = false;
                            save = true;
                        }
                        if ui.radio(self.settings.bonus_daily, "daily at 8 AM Pacific (some guides)").clicked() {
                            self.settings.bonus_daily = true;
                            save = true;
                        }
                        save |= ui.checkbox(&mut self.settings.bonus_alerts, "tell me when bonus loot is ready").changed();
                    });
                    if crate::heraldry::button(ui, "📜 Read this week from my log").on_hover_text("Finds raid kills, instances and lockout messages from the last 8 days in your log files").clicked() {
                        let n = self.backfill_lockouts();
                        self.status = format!("Read {n} lockout-related line(s) from your logs.");
                    }
                    ui.label(RichText::new("Each raid has a weekly lockout per difficulty (shared by solo and group versions). The first kill each week gives full loot; after that a kill gives one bonus piece. Kills are picked up from your log; mark anything the log missed by hand.").small().color(pal.weak));
                    ui.separator();

                    // ---- messages we've seen
                    if !self.lockouts.messages.is_empty() {
                        egui::CollapsingHeader::new(RichText::new(format!("Lockout messages from your log ({})", self.lockouts.messages.len())).small()).id_salt("lo_msgs").show(ui, |ui| {
                            for (t, m) in self.lockouts.messages.iter().rev().take(20) {
                                ui.label(RichText::new(format!("{}  {m}", ago(*t))).small().monospace());
                            }
                        });
                    }
                } else if page == 1 {
                    ui.label(RichText::new(format!("🔒 Locked this week ({})", active.len())).strong().color(pal.amber));
                    if active.is_empty() {
                        ui.label(RichText::new("No raid kills this week.").color(pal.weak));
                    }
                    let mut remove: Option<usize> = None;
                    for (i, k) in &active {
                        let br = self.bonus_ready(k.at);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&k.boss).strong());
                            ui.label(RichText::new(format!("{} · {}{}", k.group, format!("difficulty {}", diff_label(kill_diff(k))), k.mode.as_ref().map(|m| format!(" · {m}")).unwrap_or_default())).small().color(pal.weak));
                            ui.label(RichText::new(format!("killed {}", ago(k.at))).small().color(pal.weak));
                            if br <= now {
                                crate::heraldry::label(ui, RichText::new("✔ bonus loot ready").small().strong().color(pal.good));
                            } else {
                                ui.label(RichText::new(format!("bonus loot in {}", dur(br - now))).small().color(pal.amber));
                            }
                            if k.manual {
                                ui.label(RichText::new("marked by you").small().color(pal.violet));
                            }
                            if ui.small_button("✖").on_hover_text("Remove this kill (one from your log can be brought back on Raid Targets)").clicked() {
                                remove = Some(*i);
                            }
                        });
                    }
                    if let Some(i) = remove {
                        // one from the log is only switched off, or the next scan would bring it back
                        if self.lockouts.kills[i].manual {
                            self.lockouts.kills.remove(i);
                        } else {
                            self.lockouts.kills[i].off = true;
                        }
                        self.lockouts.save();
                    }
                    ui.add_space(8.0);

                } else {
                    // ---- personal instances
                    crate::heraldry::label(ui, RichText::new("🏠 Personal instances (last 24 hours)").strong().color(pal.teal));
                    let recent: Vec<Instance> = self.lockouts.instances.iter().filter(|i| now - i.at < 86400).cloned().collect();
                    if recent.is_empty() {
                        ui.label(RichText::new("None created in the last day.").color(pal.weak));
                    }
                    for i in recent.iter().rev() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&i.zone).strong());
                            ui.label(RichText::new(format!("created {}", ago(i.at))).small().color(pal.weak));
                            if i.raid {
                                ui.label(RichText::new("raid instance - no charge").small().color(pal.violet));
                            } else if i.refunded {
                                ui.label(RichText::new("charge refunded").small().color(pal.good));
                            }
                            let end = i.at + HOUR;
                            if end > now {
                                ui.label(RichText::new(format!("1-hour instance timer: {} left", dur(end - now))).small().color(pal.amber));
                            }
                        });
                    }
                    let today = recent.iter().filter(|i| i.used_charge()).count();
                    let free = recent.len() - today;
                    ui.label(
                        RichText::new(format!(
                            "{today} charge{} used in 24 hours{} (you earn 1 per hour played, up to 2 stored). Raid instances don't use a charge, and finishing a Dungeon Crawl refunds it.",
                            if today == 1 { "" } else { "s" },
                            if free > 0 { format!(", {free} instance{} free", if free == 1 { "" } else { "s" }) } else { String::new() }
                        ))
                        .small()
                        .color(pal.weak),
                    );
                    ui.add_space(8.0);

                }
            });
        }
        ui.data_mut(|d| d.insert_temp(key, (page,filter,query)));
        if save {
            self.save_settings();
        }
    }
}

/// Expansions in release order, and the one EQL is in now.
const ERAS: [&str; 10] = ["classic", "kunark", "velious", "luclin", "planes of power", "power", "ykesha", "lost dungeons", "gates of discord", "omens of war"];
pub const CURRENT_ERA: &str = "kunark";

/// True when a raid's era hasn't come to EQL yet ("Velious" while EQL is in Kunark).
pub fn later_era(era: &str) -> bool {
    let e = era.to_lowercase();
    let pos = |x: &str| ERAS.iter().position(|n| x.contains(n));
    match (pos(&e), pos(CURRENT_ERA)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// A kill's difficulty: 0 (normal) to 4. Kills with no difficulty in the zone name were on 0.
pub fn kill_diff(k: &Kill) -> u8 {
    k.diff.unwrap_or(0).min(4)
}

/// "0 Normal", "1 Awakened"...
pub fn diff_label(d: u8) -> String {
    match game::tier_name(d) {
        Some(n) => format!("{d} {n}"),
        None => format!("{d} Normal"),
    }
}

#[cfg(test)]
mod era_tests {
    #[test]
    fn eras() {
        assert!(!super::later_era("Classic"));
        assert!(!super::later_era("Kunark"));
        assert!(super::later_era("Velious"));
        assert!(super::later_era("Luclin"));
    }
}

#[cfg(test)]
mod mode_tests {
    #[test]
    fn modes() {
        assert_eq!(super::instance_mode("Chardok - Solo.").as_deref(), Some("Solo"));
        assert_eq!(super::instance_mode("The Ruins of Sebilis - Solo 1 (Awakened).").as_deref(), Some("Solo"));
        assert_eq!(super::instance_mode("Chardok.").as_deref(), None);
        // instance door: no suffix, but we just saw "creating instance The Temple of Droga 686."
        let inst = vec![super::Instance { zone: "The Temple of Droga".into(), at: 1000, raid: false, refunded: false }];
        assert_eq!(super::entered_mode("The Temple of Droga.", 1018, &inst).as_deref(), Some("Instance"));
        assert_eq!(super::entered_mode("The Temple of Droga.", 900, &inst).as_deref(), None); // walked in before
        assert_eq!(super::entered_mode("The Temple of Droga.", 5000, &inst).as_deref(), None); // later, open world
        assert_eq!(super::entered_mode("Chardok - Solo.", 1018, &inst).as_deref(), Some("Solo"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raids_and_times() {
        let r = parse_raids(BUILTIN_RAIDS);
        assert!(r.len() > 60, "{}", r.len());
        assert!(r.iter().any(|b| b.name == "Lady Vox" && b.group == "Permafrost" && b.era == "Classic"));
        assert!(r.iter().any(|b| b.name == "Trakanon" && b.group == "Kunark Dragons" && b.era == "Kunark"));
        assert!(r.iter().any(|b| b.name == "Coercer T`vala" && b.note == "mini"));
        assert_eq!(mob_key("Cazic Thule (God)"), mob_key("Cazic Thule"));
        // Mon 2026-12-14 18:00 PST = 2026-12-15 02:00 UTC -> next Tuesday 8 AM PST = 2026-12-15 16:00 UTC
        let now = 1_797_300_000; // 2026-12-15 02:00 UTC
        assert_eq!(wiki_watch::iso(weekly_reset_after(now)), "2026-12-15T16:00:00Z");
        // in summer it's 8 AM PDT = 15:00 UTC (Tue 2026-07-28)
        let summer = 1_785_200_000; // 2026-07-28 ~ 00:53 UTC (Mon evening PDT)
        assert_eq!(wiki_watch::iso(weekly_reset_after(summer)), "2026-07-28T15:00:00Z");
        assert_eq!(wiki_watch::iso(next_pacific(now, None, 8)), "2026-12-15T16:00:00Z");
        assert_eq!(dur(90_000), "1d 1h");
        let lt = log_time("[Mon Dec 14 18:01:51 2026] Player Aylia creating instance The Temple of Droga 686.").unwrap();
        assert_eq!(wiki_watch::iso(lt + local_offset()), "2026-12-14T18:01:51Z");
    }
}

impl App {
    /// Read the last 8 days of every log for raid kills, instances and lockout messages.
    pub(crate) fn backfill_lockouts(&mut self) -> usize {
        let since = history::now_secs() - 8 * 86400;
        let mut n = 0;
        self.backfill = true;
        for f in self.all_logs_full() {
            // archives older than the 8 days aren't needed
            if f.extension().map(|e| e == "gz").unwrap_or(false) && std::fs::metadata(&f).and_then(|m| m.modified()).map(|m| m.elapsed().map(|e| e.as_secs() > 9 * 86400).unwrap_or(false)).unwrap_or(false) {
                continue;
            }
            let Some(text) = crate::logarchive::read_log(&f) else { continue };
            let (save_mode, save_diff) = (self.zone_mode.clone(), self.zone_diff);
            for line in text.lines() {
                let low = line.to_lowercase();
                // follow zoning so each kill gets the right difficulty and Solo / Multiplayer
                if let Some((_, z)) = line.split_once("] You have entered ") {
                    self.zone_mode = entered_mode(z, log_time(line).unwrap_or(0), &self.lockouts.instances);
                    self.zone_diff = game::split_zone(z).1;
                    continue;
                }
                if !(line.contains("] You have slain ") || line.contains(" has been slain by ") || line.contains(" creating instance ") || line.contains(" is now available to you.") || line.contains("] You cannot leave this Raid instance") || line.contains("] You earned a refund of your instance charge") || low.contains("lockout") || low.contains("expedition") || low.contains("replay timer")) {
                    continue;
                }
                if log_time(line).map(|t| t < since).unwrap_or(true) {
                    continue;
                }
                n += 1;
                self.lockout_line(line);
            }
            self.zone_mode = save_mode;
            self.zone_diff = save_diff;
        }
        self.backfill = false;
        self.lockouts.save();
        n
    }
}

#[cfg(test)]
mod charge_tests {
    use super::*;

    #[test]
    fn lockouts_toggle_both_ways() {
        let now = 1_797_300_000;
        let reset = weekly_reset_after(now) - 7 * 86400;
        let logged = |at, diff| Kill { boss: "Trakanon".into(), group: "G".into(), diff, at, manual: false, off: false, mode: None };
        let mut s = Store::default();
        let at = |s: &Store, d: usize| s.ticks(reset).get("trakanon").map(|t| t[d]).unwrap_or(Tick::Open);
        // your own mark: on, then gone
        s.toggle("Trakanon", "G", 2, reset, now);
        assert_eq!((at(&s, 2), at(&s, 1)), (Tick::You, Tick::Open));
        s.toggle("Trakanon", "G", 2, reset, now);
        assert!(s.kills.is_empty());
        // one from the log: off and back on, and reading the log again doesn't undo your choice
        assert_eq!(s.add_logged(logged(now - 9000, None)), Some(true));
        assert_eq!(at(&s, 0), Tick::Log);
        s.toggle("Trakanon", "G", 0, reset, now);
        assert_eq!(at(&s, 0), Tick::Unticked);
        assert_eq!(s.live().count(), 0);
        assert_eq!(s.add_logged(logged(now - 9000, None)), None);
        assert_eq!(at(&s, 0), Tick::Unticked);
        s.toggle("Trakanon", "G", 0, reset, now);
        assert_eq!(at(&s, 0), Tick::Log);
        // a later kill counts even if the earlier one was unticked
        s.toggle("Trakanon", "G", 0, reset, now);
        assert_eq!(s.add_logged(logged(now, None)), Some(true));
        assert_eq!(at(&s, 0), Tick::Log);
        // the log finding a kill you had marked takes the mark's place; other difficulties stay
        s.toggle("Trakanon", "G", 3, reset, now);
        s.toggle("Trakanon", "G", 4, reset, now);
        assert_eq!(s.add_logged(logged(now - 20_000, Some(3))), Some(false));
        assert_eq!((at(&s, 3), at(&s, 4)), (Tick::Log, Tick::You));
        assert_eq!(s.kills.iter().filter(|k| k.manual).count(), 1);
        // files from before this still load
        let old: Kill = serde_json::from_str(r#"{"boss":"X","group":"G","diff":null,"at":1}"#).unwrap();
        assert!(!old.off && !old.manual);
    }

    #[test]
    fn raid_and_refunded_instances_use_no_charge() {
        let i = Instance { zone: "Befallen".into(), at: 0, raid: false, refunded: false };
        assert!(i.used_charge());
        assert!(!Instance { raid: true, ..i.clone() }.used_charge());
        assert!(!Instance { refunded: true, ..i.clone() }.used_charge());
        assert!(raid_only_zone("The Plane of Hate") && !raid_only_zone("Befallen"));
    }
}
