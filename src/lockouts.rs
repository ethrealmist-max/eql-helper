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

impl Store {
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
                if self.lockouts.kills.iter().any(|x| mob_key(&x.boss) == k && (x.at - at).abs() < 300) {
                    return;
                }
                let first = !self.lockouts.kills.iter().any(|x| mob_key(&x.boss) == k && x.diff == self.zone_diff && x.at >= weekly_reset_after(at) - 7 * 86400);
                self.lockouts.kills.push(Kill { boss: b.name.clone(), group: b.group.clone(), diff: self.zone_diff, at, manual: false, mode: self.zone_mode.clone() });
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
            let had = self.lockouts.kills.iter().any(|k| k.at < last_reset && k.at > last_reset - 7 * 86400);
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
        for k in &self.lockouts.kills {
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

    /// (killed this week, total) for a raid group, and the bosses left.
    /// Difficulties a boss is locked on this week.
    pub(crate) fn locked_diffs(&self, boss: &str) -> Vec<u8> {
        let last_reset = weekly_reset_after(history::now_secs()) - 7 * 86400;
        let k = mob_key(boss);
        let mut v: Vec<u8> = self.lockouts.kills.iter().filter(|x| mob_key(&x.boss) == k && x.at >= last_reset).map(kill_diff).collect();
        v.sort();
        v.dedup();
        v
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
            if self.lockouts.kills.iter().any(|x| mob_key(&x.boss) == k && x.at >= last_reset && (diff.is_none() || Some(kill_diff(x)) == diff)) {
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
        egui::ScrollArea::vertical().id_salt("lockouts").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                crate::heraldry::label(ui, RichText::new(format!("⏳ Weekly raid reset in {}", dur(next - now))).strong().size(18.0).color(pal.reward));
                ui.label(RichText::new("(Tuesdays 8 AM Pacific)").color(pal.weak));
            });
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

            // ---- active lockouts
            let mut active: Vec<(usize, Kill)> = self.lockouts.kills.iter().cloned().enumerate().filter(|(_, k)| k.at >= last_reset).collect();
            active.sort_by_key(|(_, k)| -k.at);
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
                        ui.label(RichText::new("(marked by hand)").small().color(pal.weak));
                    }
                    if ui.small_button("✖").on_hover_text("Remove this kill").clicked() {
                        remove = Some(*i);
                    }
                });
            }
            if let Some(i) = remove {
                self.lockouts.kills.remove(i);
                self.lockouts.save();
            }
            ui.add_space(8.0);

            // ---- every raid: what's left this week, per difficulty
            ui.horizontal_wrapped(|ui| {
                crate::heraldry::label(ui, RichText::new("🗡 Raids this week").strong().color(pal.teal));
                ui.add_space(10.0);
                ui.label(RichText::new("Difficulty:").small());
                let mut pick = self.settings.lo_diff;
                if ui.selectable_label(pick.is_none(), "All").clicked() {
                    pick = None;
                }
                for d in 0..=4u8 {
                    if ui.selectable_label(pick == Some(d), diff_label(d)).clicked() {
                        pick = Some(d);
                    }
                }
                if pick != self.settings.lo_diff {
                    self.settings.lo_diff = pick;
                    save = true;
                }
            });
            ui.label(RichText::new("Each boss shows its five difficulties: 🔒 = killed there this week. Click an open one to mark a kill the log missed.").small().color(pal.weak));
            let show = self.settings.lo_diff;
            let all = self.raid_list();
            let n_later = all.iter().filter(|b| later_era(&b.era)).count();
            if n_later > 0 {
                save |= ui.checkbox(&mut self.settings.lo_later, format!("Show {n_later} raid bosses from expansions EQL doesn't have yet")).changed();
            }
            let list: Vec<RaidBoss> = all.into_iter().filter(|b| self.settings.lo_later || !later_era(&b.era)).collect();
            let mut groups: Vec<(String, String)> = Vec::new();
            for b in &list {
                if !groups.iter().any(|g| g.1 == b.group) {
                    groups.push((b.era.clone(), b.group.clone()));
                }
            }
            let mut era = String::new();
            let mut mark: Option<(RaidBoss, u8)> = None;
            for (e, g) in &groups {
                if *e != era {
                    era = e.clone();
                    ui.label(RichText::new(&era).small().strong().color(pal.violet));
                }
                let total = list.iter().filter(|b| &b.group == g).count();
                let head = match show {
                    Some(d) => {
                        let (done, _) = self.raid_progress(g, Some(d));
                        (format!("{g}  {}/{total} on {}", done.len(), diff_label(d)), done.len())
                    }
                    None => {
                        // per difficulty, only the ones with kills
                        let parts: Vec<String> = (0..=4u8)
                            .filter_map(|d| {
                                let n = self.raid_progress(g, Some(d)).0.len();
                                (n > 0).then(|| format!("D{d} {n}/{total}"))
                            })
                            .collect();
                        let any = parts.len();
                        (if parts.is_empty() { format!("{g}  0/{total}") } else { format!("{g}  {}", parts.join(" · ")) }, any)
                    }
                };
                let col = if head.1 == 0 { pal.weak } else { pal.amber };
                egui::CollapsingHeader::new(RichText::new(head.0).color(col)).id_salt(("raid", g)).show(ui, |ui| {
                    for b in list.iter().filter(|b| &b.group == g) {
                        let locked = self.locked_diffs(&b.name);
                        let killed = match show {
                            Some(d) => locked.contains(&d),
                            None => !locked.is_empty(),
                        };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            for d in 0..=4u8 {
                                if show.is_some() && show != Some(d) {
                                    continue;
                                }
                                let on = locked.contains(&d);
                                let chip = egui::Button::new(RichText::new(format!("{}{d}", if on { "🔒" } else { "" })).small().color(if on { Color32::from_rgb(20, 20, 26) } else { pal.weak }))
                                    .fill(if on { pal.amber } else { Color32::TRANSPARENT })
                                    .stroke(egui::Stroke::new(1.0_f32, if on { pal.amber } else { pal.weak.linear_multiply(0.5) }))
                                    .min_size(egui::vec2(26.0, 18.0));
                                let tip = if on { format!("{} - locked on difficulty {} this week", b.name, diff_label(d)) } else { format!("Not killed on difficulty {} this week - click to mark a kill the log missed", diff_label(d)) };
                                if ui.add(chip).on_hover_text(tip).clicked() && !on {
                                    mark = Some((b.clone(), d));
                                }
                            }
                            ui.spacing_mut().item_spacing.x = 6.0;
                            self.ent(ui, &b.name, sources::Ent::Npc, RichText::new(&b.name).color(if killed { pal.weak } else { ui.visuals().text_color() }));
                            if !b.note.is_empty() {
                                let weak = pal.weak;
                                self.linked_text(ui, &b.note, |s| RichText::new(s).small().color(weak), pal.teal);
                            }
                        });
                    }
                });
            }
            if let Some((b, d)) = mark {
                self.lockouts.kills.push(Kill { boss: b.name, group: b.group, diff: Some(d), at: now, manual: true, mode: self.zone_mode.clone() });
                self.lockouts.save();
            }
            ui.add_space(8.0);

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

            // ---- messages we've seen
            if !self.lockouts.messages.is_empty() {
                egui::CollapsingHeader::new(RichText::new(format!("Lockout messages from your log ({})", self.lockouts.messages.len())).small()).id_salt("lo_msgs").show(ui, |ui| {
                    for (t, m) in self.lockouts.messages.iter().rev().take(20) {
                        ui.label(RichText::new(format!("{}  {m}", ago(*t))).small().monospace());
                    }
                });
            }
        });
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
    fn raid_and_refunded_instances_use_no_charge() {
        let i = Instance { zone: "Befallen".into(), at: 0, raid: false, refunded: false };
        assert!(i.used_charge());
        assert!(!Instance { raid: true, ..i.clone() }.used_charge());
        assert!(!Instance { refunded: true, ..i.clone() }.used_charge());
        assert!(raid_only_zone("The Plane of Hate") && !raid_only_zone("Befallen"));
    }
}
