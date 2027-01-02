// Hide the console window on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod ovwin;
mod loot_view;
mod crawls;
mod reincarnate;
mod logsearch;
mod shutdown;
mod combos;
mod wikislots;
pub(crate) use icons::IconTip;
mod exalts;
mod errlog;
mod questdiff;
mod patchnotes;
mod spares;
mod lookups;
mod stackrules;
mod stacking;
mod share;
mod combat;
mod gear;
mod logarchive;
mod backup;
mod hints;
mod swapdetect;
mod optimizer;
mod spawns;
mod turnins;
mod spellbook;
mod session;
mod selfupdate;
mod quests_view;
mod overlay;
mod settings_page;
mod drops_view;
mod factions_view;
mod nav;
mod heraldry;
mod frame;
mod events;
mod potential;
mod pos;
mod achievements;
mod alert;
mod checklist;
mod checklist_data;
mod factions;
mod lootfilter;
mod dropstats;
mod icons;
mod sources;
mod gameclock;
mod history;
mod home;
mod zirael;
mod trip;
mod updater;
mod sourcing;
mod wiki_watch;
mod briefing;
mod attention;
mod compact;
mod lf_merge;
mod lockouts;
mod character;
mod item_icons;
mod setup;
mod ent;
mod plain;
mod help;
mod autostep;
mod tray;
mod next;
mod notes;
mod tradeskills;
mod hud;
mod corrections;
mod tsupdate;
mod spelltimers;
mod maps;
mod quests;
mod wiki_find;
mod theme;

use alert::Sound;
use checklist::{Entry, Progress, QuestLine};
use gameclock::{Alarm, GameClock};
use history::History;
use std::collections::HashMap;
use theme::Palette;
use eframe::egui::{self, Color32, RichText};
use egui_extras::{Column, TableBuilder};
use eql_quest_finder::game::{self, InvRow, LogTail};
use eql_quest_finder::{wikisign, Cache, Engine, HttpFetch, LookupResult};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// This installation's key for signing EQL wiki requests.
fn wiki_key_file() -> PathBuf {
    app_dir().join("eql_wiki_key.bin")
}

fn make_engine(use_zam: bool) -> Arc<Engine> {
    let cache = Cache::new(Some(app_dir().join("eql_quest_cache.json")));
    Arc::new(Engine::new(Box::new(HttpFetch::new()), cache, use_zam))
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Settings {
    eq_dir: String,
    /// where eqlog_*.txt live, if not <eq_dir>\Logs
    log_dir: String,
    character: String,
    skip_zam: bool,
    popup: bool,
    sound: Sound,
    log_all_loot: bool,
    alert_repeats: bool,
    night_mode: bool,
    ignored: Vec<String>,
    /// hide items whose alerts you've turned off
    hide_muted: bool,
    clock: GameClock,
    alarms: Vec<Alarm>,
    /// achievements completed since the last /outputfile achievements (name, when)
    #[serde(default)]
    ach_live: Vec<(String, i64)>,
    /// suggested timers already offered once (so a deleted one doesn't come back)
    #[serde(default)]
    alarms_offered: BTreeSet<String>,
    dawn: u32,
    dusk: u32,
    /// grow/shrink text with the window size
    auto_text: bool,
    /// your own text size on top of that (1.0 = normal)
    text_scale: f32,
    /// where the window was last time (size and place when not maximized, and whether it was maximized)
    win: Option<WinPlace>,
    /// the right-hand panel's share of the window width, so it grows when you maximize
    side_frac: f32,
    /// the reincarnation planner's choices (Character > Reincarnation)
    reinc: reincarnate::ReincSettings,
    /// selling a quest item turns its alerts off
    mute_sold: bool,
    /// quest lines included in the leveling route (None = all Iksar class quests)
    route_enabled: Option<Vec<String>>,
    /// epic quests whose steps are added where they share a zone with the route
    route_epics: Vec<String>,
    route_hide_done: bool,
    /// leave quests that are 100% done out of the route
    route_skip_done: bool,
    /// 2 = route holds class quests, rings and epics alike (0 = older settings file)
    #[serde(default)]
    route_v: u8,
    fac_hide_zero: bool,
    /// 0 = Iksar first then name, 1 = best, 2 = worst, 3 = recently changed
    fac_sort: u8,
    fac_char: String,
    /// last zone seen in the log (shown until the next zone-in)
    last_zone: String,
    /// "Needed in this zone": 0 = started or on my route, 1 = all quests, 2 = only started
    zone_scope: u8,
    /// no sound for quest loot that went straight to the depot / hoard / other storage
    silent_storage: bool,
    /// scan new /outputfile inventory files by themselves
    #[serde(default = "yes")]
    auto_scan: bool,
    /// keep quest data up to date as the EQL wiki changes
    #[serde(default = "yes")]
    wiki_auto: bool,
    /// last time we asked the wiki what changed (unix secs)
    #[serde(default)]
    wiki_checked: i64,
    /// when the automatic wiki check and the wiki patch notes check last ran (once a day, restarts included)
    wiki_asked: i64,
    patch_wiki_asked: i64,
    /// EQProgression: last checked, and guides seen updated (title, link, modified)
    #[serde(default)]
    eqp_checked: i64,
    #[serde(default)]
    eqp_seen: Vec<(String, String, String)>,
    /// zone briefing on the overlay when you enter a zone
    #[serde(default = "yes")]
    briefing: bool,
    /// keep the briefing up while you're in the zone (else it fades like other cards)
    #[serde(default)]
    briefing_stay: bool,
    #[serde(default = "default_opacity")]
    overlay_opacity: f32,
    #[serde(default)]
    compact: bool,
    #[serde(default = "yes")]
    show_icons: bool,
    #[serde(default = "yes")]
    auto_watch: bool,
    #[serde(default)]
    setup_seen: bool,
    /// plain-English "what to do" under each step
    #[serde(default = "yes")]
    plain_steps: bool,
    /// tick talk / hand-in steps from NPC lines in the log
    #[serde(default = "yes")]
    auto_steps: bool,
    #[serde(default)]
    high_contrast: bool,
    #[serde(default = "yes")]
    tips: bool,
    /// overlay sections
    #[serde(default = "yes")]
    ov_steps: bool,
    #[serde(default = "yes")]
    ov_here: bool,
    #[serde(default = "yes")]
    ov_xp: bool,
    /// damage meter on the overlay
    ov_dps: bool,
    #[serde(default = "yes")]
    ov_timers: bool,
    #[serde(default)]
    ov_ts: bool,
    /// overlay width (points), text size (1 = normal), lines per section
    #[serde(default = "ov_w_default")]
    overlay_w: f32,
    #[serde(default = "one_f")]
    overlay_text: f32,
    #[serde(default = "ov_lines_default")]
    overlay_lines: usize,
    /// spell timers on the overlay
    #[serde(default = "yes")]
    spell_timers: bool,
    #[serde(default)]
    spell_hide_kinds: BTreeSet<String>,
    #[serde(default)]
    spell_hidden: BTreeSet<String>,
    #[serde(default)]
    spell_seen: BTreeSet<String>,
    /// real durations seen in your log (seconds), by spell
    #[serde(default)]
    spell_learned: BTreeMap<String, u32>,
    /// 1 = learned durations are the spell's own length (older versions counted EQ's extra tick in);
    /// missing from older settings files = 0
    #[serde(default)]
    spell_learned_v: u8,
    /// the rank each learned duration was seen at
    spell_learned_rank: BTreeMap<String, u8>,
    /// your spell ranks (+0..+10), set by you
    spell_rank: BTreeMap<String, u8>,
    #[serde(default = "spell_warn_default")]
    spell_warn: u32,
    #[serde(default = "yes")]
    spell_sound: bool,
    /// item clicky started by a /tell to yourself ("Talking to yourself again?"); "" = off
    #[serde(default = "self_tell_default")]
    self_tell_clicky: String,
    /// per kind of sound: (on, volume 0..2)
    #[serde(default)]
    sounds: BTreeMap<String, (bool, f32)>,
    #[serde(default = "one_vol")]
    master_volume: f32,
    /// your fixes to quest steps (step id -> fix)
    #[serde(default)]
    corrections: BTreeMap<String, corrections::Correction>,
    /// spots you saved with your own /loc: name key -> (zone, "y, x, z")
    #[serde(default)]
    my_spots: BTreeMap<String, (String, String)>,
    /// recipes the log said you can't learn from any more: name -> your skill then
    #[serde(default)]
    ts_learned: BTreeMap<String, u32>,
    /// last weekly tradeskill refresh (unix seconds)
    #[serde(default)]
    ts_checked: i64,
    /// Home cards: hidden ones, and the order of each column
    #[serde(default)]
    home_hidden: BTreeSet<String>,
    #[serde(default = "home_left_default")]
    home_left: Vec<String>,
    #[serde(default = "home_right_default")]
    home_right: Vec<String>,
    /// how many times you've opened each screen (its tip hides itself after a few)
    #[serde(default)]
    tip_views: std::collections::HashMap<String, u32>,
    /// Exaltations: only show those whose item fits this slot ("" = any)
    #[serde(default)]
    exalt_slot: String,
    /// Exaltations: only show what your current three classes can use
    #[serde(default)]
    exalt_my_classes: bool,
    /// your own colours for kinds of log lines (Log search), name -> RGB
    #[serde(default)]
    log_colors: std::collections::HashMap<String, [u8; 3]>,
    /// "Needs your attention" notices you dismissed or put off: kind -> (put off until, 0 = until it
    /// changes; what it said when dismissed)
    #[serde(default)]
    attn_hidden: std::collections::HashMap<String, (i64, String)>,
    /// the fight history has been rebuilt once with hit times (graphs and dots for old fights)
    #[serde(default)]
    fight_dots_built: bool,
    /// Dungeon Crawls: unfinished runs (by start) you joined to your next run of the same crawl
    #[serde(default)]
    crawl_joins: Vec<i64>,
    /// Dungeon Crawls: runs you marked as not full runs (left out of the averages)
    #[serde(default)]
    crawl_partial: Vec<i64>,
    /// items you've marked as had that no export can show (in a collection, etc.): item key -> (name, how many)
    #[serde(default)]
    have_marked: HashMap<String, (String, u32)>,
    /// quest steps show their details (where, /way, what to kill) open; off = one line each, opened one by one
    #[serde(default)]
    steps_open: bool,
    /// sub-quests the app has already starred along with their parent (once each), e.g. the Monk robe quests
    #[serde(default)]
    subs_seen: Vec<String>,
    /// Home: put each card in whichever column is shorter, so the two sides stay even
    #[serde(default = "yes")]
    home_balance: bool,
    /// tradeskill levels you typed in (the log's skill-ups raise these)
    #[serde(default)]
    ts_levels: BTreeMap<String, u32>,
    #[serde(default)]
    ts_focus: Option<String>,
    /// closing / minimising goes to the tray icon next to the clock
    #[serde(default)]
    tray: bool,
    /// your notes: quest id or step id -> text
    #[serde(default)]
    notes: BTreeMap<String, String>,
    /// your own map markers
    #[serde(default)]
    pins: Vec<Pin2>,
    /// bonus loot resets daily at 8 AM Pacific (else 18 hours after the kill)
    #[serde(default)]
    bonus_daily: bool,
    /// Lockouts tab: show one difficulty (0-4), or all
    #[serde(default)]
    lo_diff: Option<u8>,
    /// Lockouts tab: also list raids from expansions EQL doesn't have yet
    #[serde(default)]
    lo_later: bool,
    #[serde(default = "yes")]
    bonus_alerts: bool,
    #[serde(default)]
    full_size: Option<(f32, f32)>,
    /// quests picked for the trip planner
    #[serde(default)]
    trip: Vec<String>,
    #[serde(default)]
    trip_next_only: bool,
    #[serde(default = "yes")]
    trip_by_travel: bool,
    /// quests you starred to track (for "Needed in this zone" and problem alerts)
    tracked: Vec<String>,
    #[serde(default)]
    pinned_quest: Option<String>,
    /// on-screen overlay over the game
    overlay_on: bool,
    overlay_hud: bool,
    overlay_secs: f32,
    overlay_move: bool,
    /// a small grab bar on top of the overlay (the only part that takes clicks)
    #[serde(default = "yes")]
    overlay_grip: bool,
    overlay_pos: Option<(f32, f32)>,
    /// warning tone + taskbar flash for problems
    problem_alerts: bool,
    /// your own mote / fragment counts: "m4" / "f4" -> (count, when you set it)
    pot_have: BTreeMap<String, (u32, i64)>,
    /// archive the log as soon as the game lets go of it
    archive_pending: bool,
    /// archive by itself past this size (MB, 0 = never)
    archive_mb: u32,
    archive_last: i64,
    /// seconds with no hits that end a fight on the damage meter
    combat_gap: i64,
    /// gear optimizer: points per 1 of each stat
    opt_weights: BTreeMap<String, f32>,
    /// your own experience corrections, per loadout
    xp_fix: BTreeMap<String, character::XpFix>,
    /// your own respawn times ("mob|zone" -> seconds)
    spawn_custom: BTreeMap<String, i64>,
    /// tick a quest step by itself when a trade / hail matches only one
    turnin_auto: bool,
    /// overlay: what the mob you're fighting is good for
    hud_mobinfo: bool,
    /// look for new versions on GitHub
    update_check: bool,
    /// a version you chose to skip
    update_skip: String,
    /// the newest version whose "What's new" you've seen
    seen_version: String,
    /// the username EQL wiki requests are signed with (the wiki needs one)
    wiki_name: String,
    /// offline mode: never reach the internet
    offline: bool,
    /// Dungeon Crawl comparison: only runs near your level
    crawl_near: bool,
    /// make a backup by itself once a day (off unless you turn it on)
    auto_backup: bool,
    /// patch notes from the EQL wiki only (not the official site)
    patch_wiki_only: bool,
    /// spell stacking history has been read from the logs once
    stack_built: bool,
    /// songs your Symphonic Aura AA keeps twisting (0-6)
    aura_songs: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            pot_have: BTreeMap::new(),
            archive_pending: false,
            archive_mb: 0,
            archive_last: 0,
            combat_gap: 10,
            opt_weights: BTreeMap::new(),
            xp_fix: BTreeMap::new(),
            spawn_custom: BTreeMap::new(),
            turnin_auto: false,
            hud_mobinfo: true,
            update_check: true,
            update_skip: String::new(),
            seen_version: String::new(),
            wiki_name: String::new(),
            offline: false,
            crawl_near: true,
            auto_backup: false,
            patch_wiki_only: false,
            stack_built: false,
            aura_songs: 6,
            eq_dir: String::new(),
            log_dir: String::new(),
            character: String::new(),
            skip_zam: false,
            popup: true,
            sound: Sound::SoftChime,
            log_all_loot: false,
            alert_repeats: false,
            night_mode: false,
            ignored: Vec::new(),
            hide_muted: false,
            clock: GameClock::default(),
            alarms: gameclock::default_alarms(),
            ach_live: Vec::new(),
            alarms_offered: gameclock::default_alarms().into_iter().map(|a| a.label).collect(),
            dawn: 6,
            dusk: 18,
            auto_text: true,
            text_scale: 1.0,
            win: None,
            side_frac: 0.27,
            reinc: Default::default(),
            mute_sold: true,
            route_enabled: None,
            route_epics: Vec::new(),
            route_hide_done: false,
            route_skip_done: true,
            route_v: 2,
            fac_hide_zero: true,
            fac_sort: 0,
            fac_char: String::new(),
            last_zone: String::new(),
            zone_scope: 0,
            silent_storage: true,
            auto_scan: true,
            wiki_auto: true,
            wiki_checked: 0,
            wiki_asked: 0,
            patch_wiki_asked: 0,
            eqp_checked: 0,
            eqp_seen: Vec::new(),
            briefing: true,
            briefing_stay: false,
            overlay_opacity: 0.88,
            compact: false,
            show_icons: true,
            auto_watch: true,
            setup_seen: false,
            plain_steps: true,
            auto_steps: true,
            high_contrast: false,
            tips: true,
            ov_steps: true,
            ov_here: true,
            ov_xp: true,
            ov_dps: true,
            ov_timers: true,
            ov_ts: false,
            overlay_w: 340.0,
            overlay_text: 0.9,
            overlay_lines: 3,
            spell_timers: true,
            spell_hide_kinds: BTreeSet::new(),
            spell_hidden: BTreeSet::new(),
            spell_seen: BTreeSet::new(),
            spell_learned: BTreeMap::new(),
            spell_learned_v: 1,
            spell_learned_rank: BTreeMap::new(),
            spell_rank: BTreeMap::new(),
            spell_warn: 6,
            spell_sound: true,
            self_tell_clicky: self_tell_default(),
            sounds: BTreeMap::new(),
            master_volume: 1.0,
            corrections: BTreeMap::new(),
            my_spots: BTreeMap::new(),
            ts_learned: BTreeMap::new(),
            ts_checked: 0,
            home_hidden: BTreeSet::new(),
            home_left: home_left_default(),
            home_right: home_right_default(),
            home_balance: true,
            fight_dots_built: false,
            subs_seen: Vec::new(),
            steps_open: false,
            have_marked: HashMap::new(),
            crawl_joins: Vec::new(),
            crawl_partial: Vec::new(),
            attn_hidden: Default::default(),
            log_colors: Default::default(),
            exalt_my_classes: false,
            exalt_slot: String::new(),
            tip_views: Default::default(),
            ts_levels: BTreeMap::new(),
            ts_focus: None,
            tray: false,
            notes: BTreeMap::new(),
            pins: Vec::new(),
            bonus_daily: false,
            lo_diff: None,
            lo_later: false,
            bonus_alerts: true,
            full_size: None,
            trip: Vec::new(),
            trip_next_only: false,
            trip_by_travel: true,
            tracked: Vec::new(),
            pinned_quest: None,
            overlay_on: true,
            overlay_hud: true,
            overlay_secs: 8.0,
            overlay_move: false,
            overlay_grip: true,
            overlay_pos: None,
            problem_alerts: true,
        }
    }
}

fn settings_path() -> PathBuf {
    app_dir().join("eql_quest_finder_settings.json")
}

/// The window's place on screen, in Windows' own (unscaled) units.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
struct WinPlace {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    max: bool,
}

/// The desktop (all monitors together) and the main monitor's size, in Windows' own units.
#[cfg(windows)]
fn desktop_rects() -> Option<(egui::Rect, egui::Vec2)> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};
    // SAFETY: plain reads of system values
    let (x, y, w, h, pw, ph) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
        )
    };
    if w <= 0 || h <= 0 || pw <= 0 || ph <= 0 {
        return None;
    }
    Some((egui::Rect::from_min_size(egui::pos2(x as f32, y as f32), egui::vec2(w as f32, h as f32)), egui::vec2(pw as f32, ph as f32)))
}
#[cfg(not(windows))]
fn desktop_rects() -> Option<(egui::Rect, egui::Vec2)> {
    None
}

/// Where to open the window: where it was last time if that's still on a screen,
/// otherwise about three quarters of the main monitor.
fn start_place(saved: Option<WinPlace>, desk: Option<(egui::Rect, egui::Vec2)>) -> (Option<egui::Pos2>, egui::Vec2, bool) {
    let fallback = egui::vec2(1320.0, 780.0);
    let Some((all, main)) = desk else {
        return match saved {
            Some(w) => (None, egui::vec2(w.w.max(900.0), w.h.max(520.0)), w.max),
            None => (None, fallback, false),
        };
    };
    if let Some(w) = saved {
        let r = egui::Rect::from_min_size(egui::pos2(w.x, w.y), egui::vec2(w.w, w.h));
        // at least a good piece of the title bar must still be on a screen (a monitor may have been unplugged)
        let bar = egui::Rect::from_min_size(r.min, egui::vec2(r.width(), 30.0));
        let fits = all.intersect(bar).width() >= 200.0 && all.intersect(bar).height() >= 10.0;
        let size = egui::vec2(w.w.clamp(900.0, all.width().max(900.0)), w.h.clamp(520.0, all.height().max(520.0)));
        return (if fits { Some(r.min) } else { None }, size, w.max);
    }
    let size = egui::vec2((main.x * 0.75).clamp(1100.0, 2400.0).min(main.x), (main.y * 0.78).clamp(680.0, 1500.0).min(main.y));
    (Some(egui::pos2(((main.x - size.x) / 2.0).max(0.0), ((main.y - size.y) / 2.5).max(0.0))), size, false)
}

fn load_settings() -> Settings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Rows + events
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct Row {
    character: String,
    item: String,
    count: String,
    location: String,
    quest: String,
    role: String,
    giver: String,
    zone: String,
    level: String,
    source: String,
    notes: String,
    caveat: String,
    url: String,
    named: bool,
    fresh: bool,
    reward_only: bool,
}

const COLS: [(&str, f32); 10] = [
    ("Character", 80.0),
    ("Item", 165.0),
    ("Qty", 52.0),
    ("Where", 122.0),
    ("Quest", 190.0),
    ("Role", 100.0),
    ("Quest giver", 125.0),
    ("Start zone", 110.0),
    ("Lvl", 36.0),
    ("Source", 80.0),
];

impl Row {
    fn col(&self, i: usize) -> &str {
        match i {
            0 => &self.character,
            1 => &self.item,
            2 => &self.count,
            3 => &self.location,
            4 => &self.quest,
            5 => &self.role,
            6 => &self.giver,
            7 => &self.zone,
            8 => &self.level,
            _ => &self.source,
        }
    }
}

fn rows_for(inv: &InvRow, res: &LookupResult) -> Vec<Row> {
    let base = Row {
        character: inv.character.clone(),
        // keep the name as it appears in game (e.g. "Rusty Short Sword +2")
        item: if inv.item.is_empty() { res.item.clone() } else { inv.item.clone() },
        count: inv.count.clone(),
        location: inv.location.clone(),
        source: res.source.clone(),
        notes: res.notes.clone(),
        caveat: res.caveat.clone(),
        url: res.url.clone(),
        reward_only: res.reward_only(),
        ..Default::default()
    };
    if res.quests.is_empty() {
        let quest = if res.notes.is_empty() { "(quest not documented)" } else { "(see notes)" };
        return vec![Row { quest: quest.into(), ..base }];
    }
    res.quests
        .iter()
        .map(|q| Row {
            quest: q.title.clone(),
            role: q.role.label().into(),
            giver: q.giver.clone(),
            zone: q.zone.clone(),
            level: q.level.clone(),
            url: if q.url.is_empty() { res.url.clone() } else { q.url.clone() },
            named: true,
            ..base.clone()
        })
        .collect()
}

enum Ev {
    /// pages the EQL wiki found for a search
    WikiFound(String, Result<Vec<wiki_find::Page>, String>),
    Status(String),
    /// a server / zone shutdown warning from the log
    Shutdown(shutdown::Notice),
    UpdateChecked(Result<selfupdate::Release, String>),
    UpdateInstalled(Result<(), String>),
    Progress(usize, usize, String),
    /// rows, cancelled, every item name + count in the scanned files
    ScanDone(Vec<Row>, bool, Vec<(String, u32, String, String)>),
    Lookup(String, LookupResult),
    /// raw looted name, result, character, result came from history (no lookup)
    Loot(String, LookupResult, String, bool, Option<String>, u32),
    Info(String),
    /// "You have entered <zone>."
    Zone(String),
    Faction(String, factions::Hit),
    /// a "You have slain X!" or "...from X's corpse" line, for drop-rate stats
    Drop(String),
    /// a damage / heal / miss / kill / zone / loot line for the damage meter
    Combat(String),
    /// fight history rebuilt from the logs
    CombatRebuilt(Box<combat::Combat>),
    /// any non-chat line, for spell stacking (casts and landings are looked back on)
    Stack(String),
    StackRebuilt(Box<stacking::Stacking>),
    /// a finished wiki / Lucy / eql-info lookup
    Looked(Box<lookups::Done>),
    /// "Your Location is Y, X, Z"
    Loc(f32, f32, f32),
    /// a line that matters for raid lockouts / instances
    Lockout(String),
    /// a line for the character tracker
    CharLine(String),
    SpellLine(String),
    TsRefresh(Result<(usize, serde_json::Value), String>),
    NpcLine(String),
    CharStats(Box<character::CharStats>),
    /// "Outputfile Complete: Name_server-Inventory.txt"
    OutputFile(String),
    /// "Update quest data" finished: Ok(log) or Err(reason)
    QuestData(Result<Vec<String>, String>),
    /// patch notes read from the wiki: Ok(None) = unchanged
    Patch(Box<patchnotes::Fetched>),
    /// wiki pages our quests use that changed: Ok((checked at, titles))
    WikiChanges(Result<(i64, Vec<String>), String>),
    /// did the EQL wiki accept a signed request?
    WikiSign(Result<(), String>),
    /// achievement how-to list re-read from the wiki: how many
    AchHow(Result<usize, String>),
    /// EQProgression guides changed since the last check: (checked at, [(title, link, modified)])
    Eqp(Result<(i64, Vec<(String, String, String)>), String>),
    /// sold to a merchant: raw name, result, character, merchant, quantity
    Sold(String, LookupResult, String, String, u32),
    /// a /time reading: weekday, hour, date text, real time it was taken
    GameTime(usize, u32, String, f64),
    /// a hoard/depot log line we couldn't read an item from
    Unrecognized(String),
    Error(String),
}

#[derive(Clone)]
enum FeedLine {
    Dim(String),
    /// quiet loot/sale line (shown with the loot, not in the activity log)
    Loot(String),
    Hit(LookupResult, u32, Option<String>),
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

struct App {
    settings: Settings,
    engine: Arc<Engine>,
    tx: Sender<Ev>,
    rx: Receiver<Ev>,
    rows: Vec<Row>,
    selected: Option<usize>,
    filter: String,
    only_named: bool,
    show_reward_only: bool,
    sort: Option<(usize, bool)>,
    lookup_text: String,
    status: String,
    progress: Option<(usize, usize)>,
    busy: bool,
    cancel: Option<Arc<AtomicBool>>,
    watching: Option<Arc<AtomicBool>>,
    feed: Vec<(String, FeedLine)>,
    history: Arc<Mutex<History>>,
    hist_rows: Vec<Row>,
    hist_selected: Option<usize>,
    tab_history: bool,
    hist_show_all: bool,
    /// Loot History: filter text, what happened, quest items only, how many rows shown
    loot_q: String,
    loot_went: loot_view::Went,
    loot_quest_only: bool,
    loot_show: usize,
    confirm_clear: bool,
    tab: Tab,
    pal: Palette,
    show_ignored: bool,
    // checklist
    entries: Vec<Entry>,
    cl_progress: Progress,
    inv_have: HashMap<String, u32>,
    /// where each item is, from the last inventory scan: norm name -> [(character, place, count)]
    inv_where: HashMap<String, Vec<(String, Place, u32)>>,
    /// same, for loot since that scan
    loot_where: HashMap<String, Vec<(String, Place, u32)>>,
    /// character of the log we're reading (when the Character setting is blank)
    log_char: Option<String>,
    /// the character and server of the log the Character pages read ("Aylia", "Freeport")
    char_file: Option<(String, String)>,
    /// Home > Log search
    lsearch: logsearch::State,
    /// the server or zone is going down: countdown in the overlay
    shutdown: Option<shutdown::Notice>,
    /// looted since the last inventory scan (added on top of the scan's counts)
    loot_since_scan: HashMap<String, u32>,
    cl_on: [bool; 4],
    cl_classes: HashSet<String>,
    cl_hide_done: bool,
    cl_search: String,
    cl_confirm_reset: bool,
    qdata: quests::Data,
    qsel: usize,
    q_search: String,
    q_hide_done: bool,
    current_zone: Option<String>,
    /// EQL zone difficulty (1-4) from the zone name, if any
    zone_diff: Option<u8>,
    /// EQL "Awakened" version of the zone
    zone_tier: Option<String>,
    my_loc: Option<(String, f32, f32, f32)>,
    zone_links: std::cell::RefCell<Option<HashMap<String, (String, Vec<String>)>>>,
    auto_scanned: i64,
    /// zone briefing: (zone, when, lines)
    briefing: Option<(String, Instant, Vec<(String, Color32)>)>,
    wiki_busy: bool,
    wiki_changed: Vec<String>,
    wiki_result: Option<Result<(i64, Vec<String>), String>>,
    /// an /outputfile just finished (from the log)
    out_file: Option<String>,
    /// remind about hoard / depot after the next scan finishes
    remind_storage: bool,
    wiki_started: i64,
    wiki_next: Option<Instant>,
    /// "Check now" pressed
    wiki_force: bool,
    /// Settings: which section is showing
    set_sec: usize,
    attn_open: bool,
    lockouts: lockouts::Store,
    chr: Arc<character::CharStats>,
    opt_ui: optimizer::OptUi,
    xp_edit: Option<(String, f64)>,
    spawn_q: String,
    spawn_edit: Option<(String, f64)>,
    turns: turnins::TurnState,
    spell_src_asked: i64,
    mobinfo_cache: Option<(String, Instant, Vec<(String, Color32)>)>,
    /// Potential rates table: (rows 0 days / 1 sessions, range 0 7d / 1 30d / 2 all)
    pot_rates: (u8, u8),
    /// (column, biggest first)
    pot_sort: (usize, bool),
    upd_stage: selfupdate::Stage,
    upd_release: Option<selfupdate::Release>,
    upd_checked: i64,
    started: Instant,
    char_loading: bool,
    char_started: bool,
    inv_raw: Vec<(String, u32, String, String)>,
    icons: item_icons::Icons,
    setup_open: bool,
    ent_jump: std::cell::RefCell<Option<home::Jump>>,
    /// every known item / NPC / zone name (lowercase) -> (name, kind), for linking names inside free text
    name_ix: std::cell::OnceCell<HashMap<String, (String, sources::Ent)>>,
    help_open: bool,
    whatsnew_open: bool,
    zone_mode: Option<String>,
    spell_timers: Vec<spelltimers::Timer>,
    spell_pending: Option<spelltimers::Pending>,
    spell_beeped: HashSet<(String, String)>,
    tick_phase: Option<f64>,
    ts_all: std::cell::Cell<bool>,
    nav_last: Option<(Tab, usize, Option<String>)>,
    nav_back: Vec<(Tab, usize, Option<String>)>,
    nav_fwd: Vec<(Tab, usize, Option<String>)>,
    nav_moving: bool,
    home_custom: bool,
    ts_busy: bool,
    ts_jump: std::cell::Cell<bool>,
    ts_jump_to: std::cell::RefCell<Option<String>>,
    last_made: Option<String>,
    spot_save: std::cell::RefCell<Option<String>>,
    /// items hovered over whose wiki item window isn't known yet
    card_want: std::cell::RefCell<Vec<String>>,
    corr_edit: std::cell::RefCell<Option<corrections::Edit>>,
    overlay_h: f32,
    /// the mouse is over the overlay's grab bar: it takes clicks (else clicks go through)
    overlay_grab: bool,
    /// patch notes log (kept on this PC for good)
    patch: patchnotes::Log,
    patch_search: String,
    patch_next: Option<std::time::Instant>,
    patch_busy: bool,
    /// quest items we've warned about at loot time (loot filter would sell/skip them), this session
    lf_warned: HashSet<String>,
    spares_ui: spares::SpareUi,
    pin_draft: Option<Pin2>,
    note_edit: std::cell::RefCell<Option<(String, String)>>,
    focused: bool,
    help_topic: String,
    /// entry to highlight and scroll to when the help opens (Some("") = just focus the search box)
    help_jump: Option<String>,
    help_scrolled: bool,
    help_focus: bool,
    backfill: bool,
    lfm: Option<lf_merge::Plan>,
    lfm_request: std::cell::Cell<bool>,
    /// a quest picked from a quest-name menu somewhere (opened next frame)
    jump_q: std::cell::Cell<Option<usize>>,
    qd_busy: bool,
    qd_log: Vec<String>,
    cmdk_open: bool,
    wiki_find: wiki_find::WikiFind,
    cmdk_q: String,
    cmdk_cache: (String, Option<Vec<home::Hit>>),
    attn_cache: std::cell::RefCell<Option<(Instant, Vec<attention::Attn>)>>,
    bar_cache: std::cell::RefCell<Option<(Instant, (usize, usize, usize))>>,
    /// slow things screens ask for every frame, kept for a moment (see App::memo)
    memo: std::cell::RefCell<HashMap<&'static str, (Instant, Box<dyn std::any::Any>)>>,
    /// overlay: (when, hud on, status line, sections)
    ov_cache: Option<(Instant, bool, Option<(Option<String>, Option<u8>, Option<String>, usize, usize, usize, usize)>, Vec<hud::Section>)>,
    cmdk_sel: usize,
    cmdk_focus: bool,
    map_zone: Option<String>,
    map_files: BTreeMap<String, String>,
    map_view: maps::View,
    map_cache: Option<maps::ZoneMap>,
    toasts: Vec<Toast>,
    flash_pending: bool,
    /// zones we've already warned about (loot filter vs items needed there), this session
    zone_warned: HashSet<String>,
    /// loot-filter conflicts last time the filter file was read (None = not read yet)
    lf_seen: Option<HashSet<String>>,
    zone_pick: String,
    scroll_to_zone: bool,
    fac_store: factions::Store,
    fac_files: Vec<factions::FactionFile>,
    fac_list: Vec<factions::Faction>,
    fac_loaded: Option<(PathBuf, u64)>,
    ach: Vec<achievements::Category>,
    ach_loaded: Option<(PathBuf, i64)>,
    ach_search: String,
    ach_show: achievements::Show,
    /// live changes from the log since the export: (sum of numeric deltas, better, worse, maxed/bottomed)
    fac_live: HashMap<String, (i32, u32, u32, Option<bool>)>,
    fac_search: String,
    fac_checked: Option<Instant>,
    lf: lootfilter::Filters,
    drops: dropstats::Stats,
    drops_dirty: bool,
    drops_saved: Option<Instant>,
    archive_checked: Option<Instant>,
    gear: gear::Store,
    gear_ui: gear::GearUi,
    combat: combat::Combat,
    combat_ui: combat::CombatUi,
    share_ui: share::ShareUi,
    wiki_ui: settings_page::WikiUi,
    stacking: stacking::Stacking,
    stack_ui: stacking::StackUi,
    lookups: lookups::Lookups,
    drops_search: String,
    drops_quest_only: bool,
    /// 0 by item, 1 by mob, 2 by zone
    drops_view: u8,
    drops_show_cur: bool,
    drops_zone: String,
    drops_open: HashSet<String>,
    drops_min: u32,
    /// the By item list, worked out only when the search, filters, your drops or your inventory change:
    /// (what it was worked out for, rows with "still need N" for quest items)
    drops_cache: Option<(String, Vec<(dropstats::ItemRow, Option<u32>)>)>,
    /// last inventory scan: when, file time, and what it covered
    scan_info: Option<ScanInfo>,
    /// a newer /outputfile inventory file is waiting to be scanned
    new_inv_file: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Home,
    Trip,
    Map,
    Drops,
    Lockouts,
    Character,
    Tradeskills,
    Inventory,
    History,
    Quests,
    Route,
    Checklist,
    Timers,
    Factions,
    Achievements,
    Patches,
    Spares,
    Exalts,
    Crawls,
    Reincarnation,
    LogSearch,
    Potential,
    Gear,
    Fight,
    Fights,
    Kills,
    Stacking,
    Sky,
    Optimizer,
    Spawns,
    Session,
    Log,
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Home,
    Quests,
    Items,
    Character,
    Combat,
    World,
    Log,
}

fn section_of(t: Tab) -> Section {
    match t {
        Tab::Home | Tab::Session | Tab::Crawls | Tab::LogSearch | Tab::Patches => Section::Home,
        Tab::Quests | Tab::Trip | Tab::Checklist | Tab::Sky | Tab::Achievements => Section::Quests,
        Tab::Inventory | Tab::Spares | Tab::Exalts | Tab::Tradeskills | Tab::History | Tab::Drops => Section::Items,
        Tab::Character | Tab::Reincarnation | Tab::Gear | Tab::Optimizer | Tab::Stacking | Tab::Potential | Tab::Factions => Section::Character,
        Tab::Fight | Tab::Fights | Tab::Kills | Tab::Spawns | Tab::Lockouts => Section::Combat,
        Tab::Map | Tab::Route | Tab::Timers => Section::World,
        Tab::Log => Section::Log,
    }
}

/// Settings page sections (label, what's in it).
pub(crate) const SETTINGS_SECTIONS: [(&str, &str); 6] = [
    ("Setup & Folders", "The setup checklist and where your game, logs and loot filter are"),
    ("Alerts & Sounds", "Loot alerts, pop-ups and each sound's volume"),
    ("Overlay & Timers", "The in-game overlay, spell timers and problem alerts"),
    ("Data & Updates", "App updates, quest data, wiki/EQProgression checks, Allakhazam lookups and backups"),
    ("Display", "Text size, colours, night mode and the help glossary"),
    ("Commands & Log", "Game commands to copy, and what the log reader is doing"),
];

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let restored = backup::apply_pending();
        let mut settings = load_settings();
        if settings.auto_backup {
            // only if you turned daily backups on (Settings > Data & updates)
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(20));
                backup::daily();
            });
        }
        eql_quest_finder::set_offline(settings.offline);
        wikisign::set_user(&settings.wiki_name, wiki_key_file());
        // Home cards added by an update go at the end of the right column
        for (id, _) in home::HOME_CARDS {
            if !settings.home_left.iter().any(|x| x == id) && !settings.home_right.iter().any(|x| x == id) {
                // the exports card is handy near the top; others go at the end
                if id == "exports" {
                    settings.home_right.insert(0, id.to_string());
                } else {
                    settings.home_right.push(id.to_string());
                }
            }
        }
        // suggested timers renamed in an update keep your settings
        for (old, new) in gameclock::RENAMED_ALARMS {
            for a in settings.alarms.iter_mut().filter(|a| a.label == *old) {
                a.label = new.to_string();
            }
            if settings.alarms_offered.remove(*old) {
                settings.alarms_offered.insert(new.to_string());
            }
        }
        // learned spell durations from before 1.5.3 included EQ's extra tick: take it off once
        if settings.spell_learned_v < 1 {
            for v in settings.spell_learned.values_mut() {
                *v = v.saturating_sub(6).max(6);
            }
            settings.spell_learned_v = 1;
        }
        // new suggested game-time timers from an update: add them (off) once
        for a in gameclock::default_alarms() {
            if settings.alarms_offered.insert(a.label.clone()) && !settings.alarms.iter().any(|b| b.label == a.label) {
                settings.alarms.push(a);
            }
        }
        if settings.eq_dir.is_empty() {
            if let Some(d) = game::find_eq_dir("") {
                settings.eq_dir = d.display().to_string();
            }
        }
        let mut style = (*cc.egui_ctx.style()).clone();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        cc.egui_ctx.set_style(style);
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        overlay::draw_once(&cc.egui_ctx);

        let (tx, rx) = channel();
        let night = settings.night_mode;
        let engine = make_engine(!settings.skip_zam);
        let mut app = App {
            settings,
            engine,
            tx,
            rx,
            rows: Vec::new(),
            selected: None,
            filter: String::new(),
            only_named: false,
            show_reward_only: false,
            sort: None,
            lookup_text: String::new(),
            status: match &restored { Some(d) => format!("Restored your backup from {d}."), None => "Ready. In game type /outputfile inventory, then click Scan Inventory.".into() },
            progress: None,
            busy: false,
            cancel: None,
            watching: None,
            feed: Vec::new(),
            history: Arc::new(Mutex::new(History::load(app_dir().join("eql_loot_history.json")))),
            hist_rows: Vec::new(),
            hist_selected: None,
            tab_history: false,
            hist_show_all: false,
            loot_q: String::new(),
            loot_went: Default::default(),
            loot_quest_only: false,
            loot_show: 200,
            confirm_clear: false,
            tab: Tab::Home,
            pal: theme::palette(night),
            show_ignored: false,
            entries: checklist::entries(),
            cl_progress: Progress::load(app_dir().join("eql_checklist_progress.json")),
            inv_have: HashMap::new(),
            inv_where: HashMap::new(),
            loot_where: HashMap::new(),
            log_char: None,
            char_file: None,
            lsearch: Default::default(),
            shutdown: None,
            loot_since_scan: HashMap::new(),
            cl_on: [true; 4],
            cl_classes: HashSet::new(),
            cl_hide_done: false,
            cl_search: String::new(),
            cl_confirm_reset: false,
            qdata: quests::load(),
            qsel: 0,
            q_search: String::new(),
            q_hide_done: false,
            current_zone: None,
            zone_diff: None,
            zone_tier: None,
            my_loc: None,
            zone_links: std::cell::RefCell::new(None),
            auto_scanned: 0,
            briefing: None,
            wiki_busy: false,
            wiki_changed: Vec::new(),
            wiki_result: None,
            out_file: None,
            remind_storage: false,
            wiki_started: 0,
            wiki_next: None,
            wiki_force: false,
            set_sec: 0,
            attn_open: false,
            lockouts: lockouts::Store::load(),
            chr: Arc::new(character::CharStats::default()),
            opt_ui: Default::default(),
            xp_edit: None,
            spawn_q: String::new(),
            spawn_edit: None,
            turns: Default::default(),
            spell_src_asked: 0,
            mobinfo_cache: None,
            pot_rates: (0, 0),
            pot_sort: (0, true),
            upd_stage: Default::default(),
            upd_release: None,
            upd_checked: 0,
            started: Instant::now(),
            char_loading: false,
            char_started: false,
            inv_raw: Vec::new(),
            icons: item_icons::Icons::default(),
            setup_open: false,
            ent_jump: std::cell::RefCell::new(None),
            name_ix: std::cell::OnceCell::new(),
            help_open: false,
            whatsnew_open: false,
            zone_mode: None,
            spell_timers: Vec::new(),
            spell_pending: None,
            spell_beeped: HashSet::new(),
            tick_phase: None,
            ts_all: std::cell::Cell::new(false),
            nav_last: None,
            nav_back: Vec::new(),
            nav_fwd: Vec::new(),
            nav_moving: false,
            home_custom: false,
            ts_busy: false,
            ts_jump: std::cell::Cell::new(false),
            ts_jump_to: std::cell::RefCell::new(None),
            last_made: None,
            spot_save: std::cell::RefCell::new(None),
            card_want: std::cell::RefCell::new(Vec::new()),
            corr_edit: std::cell::RefCell::new(None),
            overlay_h: 0.0,
            overlay_grab: false,
            patch: patchnotes::Log::load(),
            patch_search: String::new(),
            patch_next: None,
            patch_busy: false,
            lf_warned: HashSet::new(),
            spares_ui: spares::SpareUi::default(),
            pin_draft: None,
            note_edit: std::cell::RefCell::new(None),
            focused: true,
            help_topic: String::new(),
            help_jump: None,
            help_scrolled: false,
            help_focus: false,
            backfill: false,
            lfm: None,
            lfm_request: std::cell::Cell::new(false),
            jump_q: std::cell::Cell::new(None),
            qd_busy: false,
            qd_log: Vec::new(),
            cmdk_open: false,
            wiki_find: Default::default(),
            cmdk_q: String::new(),
            cmdk_cache: (String::new(), None),
            attn_cache: Default::default(),
            bar_cache: Default::default(),
            memo: Default::default(),
            ov_cache: None,
            cmdk_sel: 0,
            cmdk_focus: false,
            map_zone: None,
            map_files: BTreeMap::new(),
            map_view: maps::View::default(),
            map_cache: None,
            toasts: Vec::new(),
            flash_pending: false,
            zone_warned: HashSet::new(),
            lf_seen: None,
            zone_pick: String::new(),
            scroll_to_zone: false,
            fac_store: factions::Store::load(app_dir().join("eql_faction_history.json")),
            fac_files: Vec::new(),
            fac_list: Vec::new(),
            fac_loaded: None,
            ach: Vec::new(),
            ach_loaded: None,
            ach_search: String::new(),
            ach_show: achievements::Show::All,
            fac_live: HashMap::new(),
            fac_search: String::new(),
            fac_checked: None,
            lf: lootfilter::Filters::default(),
            drops: dropstats::Stats::load(app_dir().join("eql_drop_stats.json")),
            drops_dirty: false,
            drops_saved: None,
            archive_checked: None,
            gear: gear::Store::load(),
            gear_ui: gear::GearUi::default(),
            combat: combat::Combat::load(),
            combat_ui: combat::CombatUi::default(),
            share_ui: share::ShareUi::default(),
            wiki_ui: settings_page::WikiUi::default(),
            stacking: stacking::Stacking::load(),
            stack_ui: stacking::StackUi::default(),
            lookups: lookups::Lookups::load(),
            drops_search: String::new(),
            drops_quest_only: false,
            drops_view: 0,
            drops_show_cur: false,
            drops_zone: String::new(),
            drops_open: HashSet::new(),
            drops_min: 0,
            drops_cache: None,
            scan_info: None,
            new_inv_file: false,
        };
        checklist::add_known_ways(&mut app.entries, &app.qdata);
        theme::apply(&cc.egui_ctx, night);
        // older settings: the route used to hold class quests only - add the epics and rings once
        if app.settings.route_v < 2 {
            if let Some(v) = app.settings.route_enabled.as_mut() {
                for q in app.qdata.quests.iter().filter(|q| q.kind == "epic" || q.kind == "ring") {
                    if !v.contains(&q.id) {
                        v.push(q.id.clone());
                    }
                }
            }
            app.settings.route_v = 2;
            app.save_settings();
        }
        app.cl_progress.rekey(&app.qdata);
        // first run with the damage meter: fill the fight history from the logs you already have
        // landing messages the app looked up before
        let looked: Vec<(String, lookups::SpellMsg)> = app.lookups.spells.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for (k, m) in looked {
            app.stacking.add_messages(&k, &m);
        }
        if !app.settings.stack_built || app.stacking.casts.is_empty() {
            app.stacking_rebuild(&cc.egui_ctx);
        }
        // (and once more when fights didn't know their encounter yet)
        if app.combat.history.is_empty() || app.combat.history.iter().all(|f| f.enc == 0) {
            app.combat.gap = app.settings.combat_gap;
            app.combat_rebuild(&cc.egui_ctx);
        }
        {
            // drop stats saved before zones were tracked: learn the zones from your logs (counts stay as they are)
            let logs = app.all_logs_full();
            let refs: Vec<&Path> = logs.iter().map(|p| p.as_path()).collect();
            if !app.drops.mobs.is_empty() && app.drops.learn_zones(&refs) {
                app.drops.save();
            }
        }
        app.load_inventory_snapshot();
        app.refresh_checklist(false);
        app.rebuild_history_rows();
        app.refresh_checklist(false);
        app
    }

    fn rebuild_history_rows(&mut self) {
        let off = local_offset_secs();
        let h = self.history.lock().unwrap_or_else(|e| e.into_inner());
        let mut rows = Vec::new();
        for e in h.entries.values() {
            if !self.hist_show_all && !e.is_quest() {
                continue;
            }
            let inv = InvRow {
                character: e.characters.join(", "),
                item: e.item.clone(),
                location: if e.sold > 0 { format!("{} (sold {})", history::fmt_local(e.last_seen, off), e.sold) } else { history::fmt_local(e.last_seen, off) },
                count: e.times.to_string(),
            };
            let mut rs = rows_for(&inv, &e.result);
            if !e.is_quest() {
                for r in &mut rs {
                    r.quest = "(not a quest item)".into();
                    r.reward_only = false;
                }
            }
            rows.extend(rs);
        }
        // most recently looted first
        rows.sort_by(|a, b| b.location.cmp(&a.location));
        drop(h);
        self.hist_rows = rows;
        self.hist_selected = None;
        if self.tab_history {
            self.apply_sort();
        }
    }

    fn view(&self) -> &Vec<Row> {
        if self.tab_history { &self.hist_rows } else { &self.rows }
    }

    fn sel(&self) -> Option<usize> {
        if self.tab_history { self.hist_selected } else { self.selected }
    }

    fn set_sel(&mut self, v: Option<usize>) {
        if self.tab_history {
            self.hist_selected = v;
        } else {
            self.selected = v;
        }
    }

    fn is_ignored(&self, item: &str) -> bool {
        let n = checklist::norm(item);
        self.settings.ignored.iter().any(|i| *i == n)
    }

    fn toggle_ignore(&mut self, item: &str) {
        let n = checklist::norm(item);
        if let Some(p) = self.settings.ignored.iter().position(|i| *i == n) {
            self.settings.ignored.remove(p);
            self.status = format!("Alerts back on for {item}.");
        } else {
            self.settings.ignored.push(n);
            self.settings.ignored.sort();
            self.status = format!("Alerts off for {item}. It still shows in the tables and quietly in the feed.");
        }
        self.save_settings();
    }

    /// Check off checklist items you have in your bags (last scan) or have looted.
    fn refresh_checklist(&mut self, announce: bool) {
        let mut have: HashMap<String, (u32, String)> = HashMap::new();
        let mut sold_all: HashSet<String> = HashSet::new();
        {
            let h = self.history.lock().unwrap_or_else(|e| e.into_inner());
            for e in h.entries.values() {
                let k = checklist::norm(&e.item);
                // which of the different "Illegible Scroll"s / "Broken Seal"s a loot line was can't be told - inventory only
                if game::same_name_set(&k).is_some() {
                    continue;
                }
                // what you sold (often the loot filter) you don't have any more
                let kept = e.times.saturating_sub(e.sold);
                if kept == 0 {
                    if e.sold > 0 {
                        sold_all.insert(k);
                    }
                    continue;
                }
                let cur = have.entry(k).or_insert((0, "looted".into()));
                cur.0 = cur.0.max(kept);
            }
        }
        let mut keys: HashSet<String> = self.inv_have.keys().cloned().collect();
        keys.extend(self.loot_since_scan.keys().filter(|k| game::same_name_set(k).is_none()).cloned());
        for k in keys {
            let bags = self.inv_have.get(&k).copied().unwrap_or(0);
            let c = bags + self.loot_since_scan.get(&k).copied().unwrap_or(0);
            let cur = have.entry(k.clone()).or_insert((0, "looted".into()));
            if c >= cur.0 {
                let where_ = if bags > 0 {
                    let places: Vec<Place> = self.inv_where.get(&k).map(|v| v.iter().filter(|e| e.2 > 0).map(|e| e.1).collect()).unwrap_or_default();
                    if places.contains(&Place::Carried) {
                        "in bags".to_string()
                    } else if let Some(p) = places.first() {
                        format!("in {}", p.label())
                    } else {
                        "in bags".to_string()
                    }
                } else {
                    "looted".to_string()
                };
                *cur = (c, where_);
            }
        }
        // things you own that the inventory export can't show: items your achievements say you obtained
        // ("Obtain the Celestial Fists."), and gear worn on your other loadouts (Gear Loadouts records)
        for (item, why) in self.owned_elsewhere() {
            have.entry(checklist::norm(&item)).or_insert((1, why));
        }
        // a step ticked only because you once looted the item, when you've since sold every one: not done
        let mut unticked = 0;
        for q in &self.qdata.quests {
            for (si, st) in q.stages.iter().enumerate() {
                for (ti, step) in st.steps.iter().enumerate() {
                    let Some(item) = step.item.as_deref().filter(|_| step.kind == "collect") else { continue };
                    let k = checklist::norm(item);
                    if !sold_all.contains(&k) || have.contains_key(&k) {
                        continue;
                    }
                    if let Some(m) = self.cl_progress.marks.get_mut(&quests::step_id(&q.id, si, ti)) {
                        if m.done && m.auto && m.why == "looted" {
                            m.done = false;
                            m.auto = false;
                            m.why.clear();
                            unticked += 1;
                        }
                    }
                }
            }
        }
        for e in &self.entries {
            if e.wants.iter().flatten().any(|w| sold_all.contains(w) && !have.contains_key(w)) {
                if let Some(m) = self.cl_progress.marks.get_mut(&e.id) {
                    if m.done && m.auto && m.why == "looted" {
                        m.done = false;
                        m.auto = false;
                        m.why.clear();
                        unticked += 1;
                    }
                }
            }
        }
        for q in &self.qdata.quests {
            for (si, st) in q.stages.iter().enumerate() {
                for (ti, step) in st.steps.iter().enumerate() {
                    let Some(item) = step.item.as_deref().filter(|_| step.kind == "collect") else { continue };
                    let k = checklist::norm(item);
                    let short = have.get(&k).map(|h| h.0 < step.count.unwrap_or(1).max(1) && game::same_name_set(&k).is_some()).unwrap_or(true);
                    if !short {
                        continue;
                    }
                    if let Some(m) = self.cl_progress.marks.get_mut(&quests::step_id(&q.id, si, ti)) {
                        let from_item = m.why == "looted" || m.why.starts_with("in ");
                        if m.done && m.auto && from_item {
                            m.done = false;
                            m.auto = false;
                            m.why.clear();
                            unticked += 1;
                        }
                    }
                }
            }
        }
        if unticked > 0 {
            self.cl_progress.save();
            if announce {
                self.feed_dim(&format!("{unticked} quest step(s) un-ticked: you sold the items you'd looted for them"));
            }
        }
        // quests an achievement says you finished: every step done
        let mut by_ach = 0;
        for (qid, why) in self.quests_done_by_ach() {
            let Some(q) = self.qdata.quests.iter().find(|q| q.id == qid) else { continue };
            for (si, st) in q.stages.iter().enumerate() {
                for ti in 0..st.steps.len() {
                    let m = self.cl_progress.marks.entry(quests::step_id(&q.id, si, ti)).or_default();
                    if !m.done && !m.blocked {
                        m.done = true;
                        m.auto = true;
                        m.why = format!("you have the achievement \"{why}\"");
                        by_ach += 1;
                    }
                }
            }
        }
        if by_ach > 0 {
            self.cl_progress.save();
            if announce {
                self.feed_dim(&format!("Checked off {by_ach} quest steps your achievements say you've finished"));
            }
        }
        let qnew = self.qdata.apply_auto(&mut self.cl_progress, &have);
        if !qnew.is_empty() {
            self.cl_progress.save();
            if announce {
                if qnew.len() <= 5 {
                    for (_, d) in &qnew {
                        let line = format!("Quest step done: {d}");
                        self.feed_dim(&line);
                    }
                } else {
                    let n = qnew.len();
                    self.feed_dim(&format!("Checked off {n} quest steps from your bags and loot."));
                }
            }
        }
        let newly = self.cl_progress.apply_auto(&self.entries, &have);
        if newly.is_empty() {
            return;
        }
        self.cl_progress.save();
        if announce {
            if newly.len() <= 6 {
                for i in newly {
                    let e = &self.entries[i];
                    let line = format!("Checked off: {} ({} {})", e.text, e.q.name(), e.tag);
                    self.feed_dim(&line);
                }
            } else {
                let n = newly.len();
                let mut whys: Vec<String> = newly
                    .iter()
                    .filter_map(|&i| self.cl_progress.marks.get(&self.entries[i].id).map(|m| m.why.clone()))
                    .filter(|w| w.starts_with("you have"))
                    .collect();
                whys.sort();
                whys.dedup();
                if whys.is_empty() {
                    self.feed_dim(&format!("Checked off {n} quest checklist items you already have."));
                } else {
                    let shown: Vec<String> = whys.iter().take(3).map(|w| w.trim_start_matches("you have ").to_string()).collect();
                    self.feed_dim(&format!("Checked off {n} quest steps (you have {}).", shown.join(", ")));
                }
            }
        }
    }

    fn eq_dir(&mut self) -> Option<PathBuf> {
        let d = game::find_eq_dir(&self.settings.eq_dir);
        if d.is_none() {
            self.status = "Choose your EverQuest Legends folder first (the one with eqclient.ini in it).".into();
        }
        d
    }

    fn save_settings(&self) {
        if let Ok(s) = serde_json::to_string_pretty(&self.settings) {
            let _ = std::fs::write(settings_path(), s);
        }
    }

    // ---------------------------------------------------------------- scan
    fn start_scan(&mut self, ctx: &egui::Context, files: Vec<PathBuf>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.progress = Some((0, 1));
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Some(cancel.clone());
        let (tx, engine, ctx) = (self.tx.clone(), self.engine.clone(), ctx.clone());
        std::thread::spawn(move || {
            let tx2 = tx.clone();
            let ctx2 = ctx.clone();
            // Whatever happens inside, the app always gets ScanDone or Error back,
            // so the Scan button can never stay grayed out.
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let inv: Vec<InvRow> = files.iter().flat_map(|f| game::parse_inventory_file(f)).collect();
            if inv.is_empty() {
                let _ = tx.send(Ev::Error("No items found in the inventory file(s).".into()));
                ctx.request_repaint();
                return;
            }
            let mut names: Vec<String> = inv.iter().map(|r| r.item.clone()).collect();
            names.sort_by_key(|n| n.to_lowercase());
            names.dedup();
            let total = names.len();
            let _ = tx.send(Ev::Status(format!(
                "Read {} items from {} file(s). Looking up {} unique items...",
                inv.len(),
                files.len(),
                total
            )));
            let progress = |d: usize, t: usize, stage: &str| {
                let _ = tx.send(Ev::Progress(d.min(t), t, stage.to_string()));
                ctx.request_repaint();
            };
            let results = engine.lookup_many(&names, &cancel, &progress);
            engine.cache.save();
            let cancelled = cancel.load(Ordering::SeqCst);

            // merge stacks of the same item per character
            let mut merged: BTreeMap<(String, String), InvRow> = BTreeMap::new();
            for r in &inv {
                let key = (r.character.to_lowercase(), r.item.to_lowercase());
                match merged.get_mut(&key) {
                    Some(m) => {
                        let a: u64 = m.count.parse().unwrap_or(1);
                        let b: u64 = r.count.parse().unwrap_or(1);
                        m.count = (a + b).to_string();
                        if !r.location.is_empty() && !m.location.contains(&r.location) {
                            m.location = format!("{}, {}", m.location, r.location).trim_matches([',', ' ']).to_string();
                        }
                    }
                    None => {
                        merged.insert(key, r.clone());
                    }
                }
            }
            let mut rows = Vec::new();
            for r in merged.values() {
                if let Some(res) = results.get(&r.item) {
                    if res.is_questy() {
                        rows.extend(rows_for(r, res));
                    }
                }
            }
            let counts: Vec<(String, u32, String, String)> = inv.iter().map(|r| (r.item.clone(), r.count.parse().unwrap_or(1), r.location.clone(), r.character.clone())).collect();
            let _ = tx.send(Ev::ScanDone(rows, cancelled, counts));
            ctx.request_repaint();
            // items answered from week-old cache entries: refresh them quietly for next time
            if !cancelled {
                let n = engine.refresh_stale(&cancel);
                if n > 0 {
                    engine.cache.save();
                    let _ = tx.send(Ev::Status(format!("Refreshed {n} item lookup(s) in the background.")));
                }
            }
            }));
            if outcome.is_err() {
                let _ = tx2.send(Ev::Error("The scan hit an unexpected error. Please try again.".into()));
                ctx2.request_repaint();
            }
        });
    }

    fn scan_clicked(&mut self, ctx: &egui::Context) {
        let Some(dir) = self.eq_dir() else { return };
        let mut files = game::find_inventory_files(&dir);
        let l = self.settings.log_dir.trim().trim_matches('"').to_string();
        if !l.is_empty() {
            let lp = PathBuf::from(&l);
            for d in [Some(lp.clone()), lp.parent().map(Path::to_path_buf)].into_iter().flatten() {
                for f in game::find_inventory_files(&d) {
                    if !files.contains(&f) {
                        files.push(f);
                    }
                }
            }
        }
        if !files.is_empty() {
            self.start_scan(ctx, files);
            return;
        }
        #[cfg(windows)]
        {
            let picked = rfd::FileDialog::new()
                .set_title("No inventory dumps found - pick inventory files (type /outputfile inventory in game)")
                .set_directory(&dir)
                .add_filter("Text files", &["txt", "tab"])
                .pick_files();
            if let Some(p) = picked {
                if !p.is_empty() {
                    self.start_scan(ctx, p);
                    return;
                }
            }
        }
        self.status = format!(
            "No inventory files in {}. In game type /outputfile inventory on each character, then scan again.",
            dir.display()
        );
    }

    // -------------------------------------------------------------- lookup
    fn start_lookup(&mut self, ctx: &egui::Context) {
        let name = self.lookup_text.trim().to_string();
        if name.is_empty() {
            return;
        }
        self.status = format!("Looking up {name}...");
        let (tx, engine, ctx) = (self.tx.clone(), self.engine.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = engine.lookup(&name);
            engine.cache.save();
            let _ = tx.send(Ev::Lookup(name, r));
            ctx.request_repaint();
        });
    }

    // --------------------------------------------------------------- watch
    fn toggle_watch(&mut self, ctx: &egui::Context) {
        if let Some(stop) = self.watching.take() {
            stop.store(true, Ordering::SeqCst);
            self.feed_dim("Stopped watching.");
            return;
        }
        let eq = game::find_eq_dir(&self.settings.eq_dir);
        let dirs = game::log_dirs(eq.as_deref(), &self.settings.log_dir);
        if dirs.is_empty() {
            self.status = "Couldn't find your logs. Set the Logs folder at the top (the folder with eqlog_<Name>_<server>.txt files).".into();
            return;
        }
        let where_txt = dirs.iter().map(|d| d.display().to_string()).collect::<Vec<_>>().join("  or  ");
        let stop = Arc::new(AtomicBool::new(false));
        self.watching = Some(stop.clone());
        self.feed_dim("Watching for loot... (make sure /log on is set in game)");
        let (tx, engine, ctx) = (self.tx.clone(), self.engine.clone(), ctx.clone());
        let character = self.settings.character.clone();
        let history = self.history.clone();
        std::thread::spawn(move || {
            let mut tail = LogTail::new();
            let mut last_scan = Instant::now() - Duration::from_secs(60);
            let mut warned = false;
            while !stop.load(Ordering::SeqCst) {
                if last_scan.elapsed() > Duration::from_secs(5) {
                    last_scan = Instant::now();
                    for (li, p) in game::newest_logs(&dirs, &character).into_iter().take(3).enumerate() {
                        if !tail.is_following(&p) {
                            if li == 0 {
                                if let Some(z) = game::last_zone_in_log(&p) {
                                    let _ = tx.send(Ev::Zone(eql_quest_finder::merge_zone(&z).0));
                                }
                            }
                            if let Some((wd, hr, date, t)) = last_time_in_log(&p) {
                                let _ = tx.send(Ev::GameTime(wd, hr, date, t));
                            }
                            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            tail.follow(p);
                            let _ = tx.send(Ev::Info(format!("Following {name}")));
                            ctx.request_repaint();
                        }
                    }
                    if tail.count() == 0 && !warned {
                        warned = true;
                        let _ = tx.send(Ev::Info(format!("No eqlog_*.txt files yet in {where_txt}. Type /log on in game, or set the Logs folder at the top.")));
                        ctx.request_repaint();
                    }
                }
                for (path, line) in tail.poll() {
                    if let Some(z) = game::zone_from_line(&line, &game::character_from_log(&path)) {
                        let _ = tx.send(Ev::Zone(eql_quest_finder::merge_zone(&z).0));
                        ctx.request_repaint();
                    }
                    if let Some(i) = line.find("Outputfile Complete: ") {
                        let _ = tx.send(Ev::OutputFile(line[i + 21..].trim().to_string()));
                        ctx.request_repaint();
                    }
                    if let Some((y, x, z)) = maps::loc_from_line(&line) {
                        let _ = tx.send(Ev::Loc(y, x, z));
                        ctx.request_repaint();
                    }
                    if dropstats::slain(&line).is_some() || dropstats::looted_from(&line).is_some() || line.contains("] You have entered ") {
                        let _ = tx.send(Ev::Drop(line.clone()));
                    }
                    if combat::wanted(&line) {
                        let _ = tx.send(Ev::Combat(line.clone()));
                    }
                    if stacking::wanted(&line) {
                        let _ = tx.send(Ev::Stack(line.clone()));
                    }
                    if let Some((_, body)) = line.split_once("] ") {
                        // every line: the character record also keeps your play session going, spots loadout
                        // swaps (memorizing / singing), reads spell ranks off your casts and sees quest hand-ins
                        let _ = tx.send(Ev::CharLine(line.clone()));
                        if body.contains("coming down") || body.contains("shut down in ") || body.contains("rolling restart") {
                            if let Some(n) = shutdown::parse(body, lockouts::log_time(&line).unwrap_or_else(history::now_secs)) {
                                let _ = tx.send(Ev::Shutdown(n));
                                ctx.request_repaint();
                            }
                        }
                        if body.contains(" says, '") || body.contains(" tells you, '") || body.contains(" hands you ") || body.contains(" gives you ") {
                            let _ = tx.send(Ev::NpcLine(body.to_string()));
                        } else if !body.contains(" tells ") && !body.contains(" shouts, ") && !body.contains(" auctions, ") && !body.contains(" says out of character") {
                            let _ = tx.send(Ev::SpellLine(body.to_string()));
                        }
                    }
                    {
                        let low = line.to_lowercase();
                        if line.contains("] You have slain ") || line.contains(" has been slain by ") || line.contains(" creating instance ") || line.contains(" is now available to you.") || line.contains("] You cannot leave this Raid instance") || line.contains("] You earned a refund of your instance charge") || low.contains("lockout") || low.contains("expedition") || low.contains("replay timer") {
                            let _ = tx.send(Ev::Lockout(line.clone()));
                        }
                    }
                    if let Some((f, h)) = factions::parse_log(&line) {
                        let _ = tx.send(Ev::Faction(f, h));
                        ctx.request_repaint();
                        continue;
                    }
                    if let Some((wd, hr, date)) = gameclock::parse_time_line(&line) {
                        let _ = tx.send(Ev::GameTime(wd, hr, date, gameclock::now()));
                        ctx.request_repaint();
                        continue;
                    }
                    if game::mentions_storage(&line) {
                        let _ = tx.send(Ev::Unrecognized(line.clone()));
                        ctx.request_repaint();
                    }
                    if let Some((item, qty, merchant)) = game::extract_sold(&line) {
                        let who = game::character_from_log(&path);
                        let known = {
                            let h = history.lock().unwrap_or_else(|e| e.into_inner());
                            game::singular_candidates(&eql_quest_finder::base_name(&item)).iter().find_map(|c| h.known(c))
                        };
                        let (tx, engine, ctx) = (tx.clone(), engine.clone(), ctx.clone());
                        std::thread::spawn(move || {
                            let r = known.unwrap_or_else(|| {
                                let r = engine.lookup_loot(&item);
                                engine.cache.save();
                                r
                            });
                            let _ = tx.send(Ev::Sold(item, r, who, merchant, qty));
                            ctx.request_repaint();
                        });
                        continue;
                    }
                    if let Some(item) = game::extract_acquired(&line) {
                        let who = game::character_from_log(&path);
                        let stored = game::stored_location(&line);
                        let qty = game::looted_count(&line);
                        // Looted before? Use the stored answer - no lookup needed.
                        let known = {
                            let h = history.lock().unwrap_or_else(|e| e.into_inner());
                            game::singular_candidates(&eql_quest_finder::base_name(&item)).iter().find_map(|c| h.known(c))
                        };
                        if let Some(r) = known {
                            let _ = tx.send(Ev::Loot(item, r, who, true, stored, qty));
                            ctx.request_repaint();
                            continue;
                        }
                        let (tx, engine, ctx) = (tx.clone(), engine.clone(), ctx.clone());
                        std::thread::spawn(move || {
                            let r = engine.lookup_loot(&item);
                            engine.cache.save();
                            let _ = tx.send(Ev::Loot(item, r, who, false, stored, qty));
                            ctx.request_repaint();
                        });
                    }
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        });
    }

    fn feed_dim(&mut self, s: &str) {
        self.feed.push((clock(), FeedLine::Dim(s.into())));
    }

    fn feed_loot(&mut self, s: &str) {
        self.feed.push((clock(), FeedLine::Loot(s.into())));
    }

    fn alert(&self, res: &LookupResult) {
        self.alert_with(res, true);
    }

    /// `sound`: false for loot that went straight to storage (depot, hoard...) when that setting is on.
    fn alert_with(&self, res: &LookupResult, sound: bool) {
        if sound {
            self.sound("loot");
        }
        if self.settings.popup {
            let mut lines: Vec<String> = res
                .quests
                .iter()
                .take(3)
                .map(|q| {
                    let extra: Vec<&str> = [q.giver.as_str(), q.zone.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
                    if extra.is_empty() {
                        format!("{}: {}", q.role.label(), q.title)
                    } else {
                        format!("{}: {} ({})", q.role.label(), q.title, extra.join(", "))
                    }
                })
                .collect();
            if res.quests.len() > 3 {
                lines.push(format!("+{} more quests", res.quests.len() - 3));
            }
            if lines.is_empty() {
                lines.push(if res.notes.is_empty() { "Quest item (quest not documented yet)".into() } else { res.notes.clone() });
            }
            alert::popup(format!("Quest item: {}", res.item), lines.join("\n"));
        }
    }

    // -------------------------------------------------------------- events

    fn add_fresh(&mut self, mut new: Vec<Row>) {
        for r in &mut self.rows {
            r.fresh = false;
        }
        for r in &mut new {
            r.fresh = true;
        }
        new.extend(std::mem::take(&mut self.rows));
        self.rows = new;
        self.sort = None;
        self.selected = Some(0);
    }

    fn apply_sort(&mut self) {
        if let Some((c, rev)) = self.sort {
            let rows = if self.tab_history { &mut self.hist_rows } else { &mut self.rows };
            rows.sort_by(|a, b| {
                let (x, y) = (a.col(c), b.col(c));
                let o = match (x.parse::<f64>(), y.parse::<f64>()) {
                    (Ok(p), Ok(q)) => p.partial_cmp(&q).unwrap_or(std::cmp::Ordering::Equal),
                    _ => x.to_lowercase().cmp(&y.to_lowercase()),
                };
                if rev { o.reverse() } else { o }
            });
        }
    }

    fn visible(&self) -> Vec<usize> {
        let f = self.filter.trim().to_lowercase();
        let rows = self.view();
        (0..rows.len())
            .filter(|&i| {
                let r = &rows[i];
                (!self.only_named || r.named)
                    && !(self.settings.hide_muted && self.is_ignored(&r.item))
                    && (self.show_reward_only || !r.reward_only)
                    && (f.is_empty() || (0..COLS.len()).any(|c| r.col(c).to_lowercase().contains(&f)) || r.notes.to_lowercase().contains(&f))
            })
            .collect()
    }

    fn export_csv(&mut self) {
        if self.view().is_empty() {
            self.status = "Nothing to export yet - scan first.".into();
            return;
        }
        #[cfg(windows)]
        let path = rfd::FileDialog::new()
            .set_file_name("EQL quest items.csv")
            .add_filter("CSV spreadsheet", &["csv"])
            .save_file();
        #[cfg(not(windows))]
        let path = Some(app_dir().join("EQL quest items.csv"));
        let Some(path) = path else { return };
        let res = (|| -> Result<(), Box<dyn std::error::Error>> {
            let mut w = csv::Writer::from_path(&path)?;
            let mut head: Vec<&str> = COLS.iter().map(|c| c.0).collect();
            head.extend(["Notes", "Link"]);
            w.write_record(&head)?;
            for r in self.view() {
                let mut rec: Vec<&str> = (0..COLS.len()).map(|c| r.col(c)).collect();
                rec.push(&r.notes);
                rec.push(&r.url);
                w.write_record(&rec)?;
            }
            w.flush()?;
            Ok(())
        })();
        self.status = match res {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Couldn't save CSV: {e}"),
        };
    }
}

fn clock() -> String {
    // local time isn't in std; show elapsed-safe HH:MM:SS from UTC offset-less clock
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let local = secs as i64 + local_offset_secs();
    let s = local.rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
}

#[cfg(windows)]
fn local_offset_secs() -> i64 {
    #[repr(C)]
    struct Tzi {
        bias: i32,
        _rest: [u8; 168],
    }
    extern "system" {
        fn GetTimeZoneInformation(tzi: *mut Tzi) -> u32;
    }
    let mut tzi = Tzi { bias: 0, _rest: [0; 168] };
    let r = unsafe { GetTimeZoneInformation(&mut tzi) };
    // bias excludes DST; r==2 means daylight time in effect
    let dst_bias = i32::from_le_bytes([tzi._rest[164], tzi._rest[165], tzi._rest[166], tzi._rest[167]]);
    let total = tzi.bias + if r == 2 { dst_bias } else { 0 };
    -(total as i64) * 60
}

#[cfg(not(windows))]
fn local_offset_secs() -> i64 {
    0
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0] // lets the overlay be see-through; the main window paints its own panels
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if std::env::var_os("EQLH_PROF").is_some() {
            let t0 = Instant::now();
            self.update_inner(ctx, frame);
            eprintln!("PROF {:?} {:.2}ms", self.tab, t0.elapsed().as_secs_f64() * 1000.0);
        } else {
            self.update_inner(ctx, frame);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        tray::stop();
        if self.combat.dirty {
            self.combat.save();
        }
        self.cl_progress.save();
        self.save_settings();
        if let Some(s) = &self.watching {
            s.store(true, Ordering::SeqCst);
        }
        self.engine.cache.save();
        self.history.lock().unwrap_or_else(|e| e.into_inner()).save();
    }
}

impl App {

}

// ---------------------------------------------------------------------------
// Command line (used for testing): lookup "Item" | scan file... | line "log line"
// ---------------------------------------------------------------------------

fn cli(args: &[String]) {
    let engine = make_engine(true);
    match args[0].as_str() {
        "lookup" => {
            for n in &args[1..] {
                let r = engine.lookup(n);
                println!("{}", serde_json::to_string_pretty(&r).unwrap());
            }
        }
        "scan" => {
            for f in &args[1..] {
                for row in game::parse_inventory_file(Path::new(f)) {
                    let r = engine.lookup(&row.item);
                    if r.is_questy() {
                        println!("{} | {} | {}", row.character, r.item, r.quests.iter().map(|q| format!("{} [{}]", q.title, q.role.label())).collect::<Vec<_>>().join("; "));
                    }
                }
            }
        }
        "zam" => {
            for n in &args[1..] {
                println!("{}", serde_json::to_string_pretty(&engine.lookup_zam(n)).unwrap());
            }
        }
        "bench" => {
            let rows = game::parse_inventory_file(Path::new(&args[1]));
            let mut names: Vec<String> = rows.iter().map(|r| r.item.clone()).collect();
            names.sort();
            names.dedup();
            let t0 = Instant::now();
            let cancel = AtomicBool::new(false);
            let last = Mutex::new(String::new());
            let res = engine.lookup_many(&names, &cancel, &|d, t, s| {
                let mut l = last.lock().unwrap();
                if *l != s {
                    eprintln!("  [{:>5.1}s] {s} ({d}/{t})", t0.elapsed().as_secs_f32());
                    *l = s.to_string();
                }
            });
            let questy = res.values().filter(|r| r.is_questy() && !r.reward_only()).count();
            let nf = res.values().filter(|r| r.not_found).count();
            println!("{} items in {:.1}s: {} quest-related, {} not found", names.len(), t0.elapsed().as_secs_f32(), questy, nf);
            for n in ["Gnoll Fang", "Bone Chips", "Crushbone Belt"] {
                if let Some(r) = res.get(n) {
                    println!("  {n}: {} quests, first={:?}", r.quests.len(), r.quests.first().map(|q| (&q.title, q.role.label(), &q.giver)));
                }
            }
        }
        "report" => {
            let rows = game::parse_inventory_file(Path::new(&args[1]));
            let names: Vec<String> = rows.iter().map(|r| r.item.clone()).collect();
            let cancel = AtomicBool::new(false);
            let res = engine.lookup_many(&names, &cancel, &|_, _, _| {});
            let mut seen = HashSet::new();
            println!("ROWS {} UNIQUE {}", rows.len(), res.len());
            for r in &rows {
                let Some(x) = res.get(&r.item) else { continue };
                if !x.is_questy() || x.reward_only() || !seen.insert(r.item.clone()) {
                    continue;
                }
                let locs: Vec<&str> = rows.iter().filter(|q| q.item == r.item).map(|q| q.location.as_str()).collect();
                let qs: Vec<String> = x.quests.iter().take(4).map(|q| format!("{} [{}]{}", q.title, q.role.label(), if q.giver.is_empty() { String::new() } else { format!(" - {}", q.giver) })).collect();
                println!("ITEM\t{}\t{}\t{}\t{}\t{}\t{}", r.item, r.count, locs.join(","), x.quests.len(), qs.join(" | "), x.notes.chars().take(80).collect::<String>());
            }
        }
        "line" => {
            for l in &args[1..] {
                println!("{:?}", game::extract_acquired(l));
            }
        }
        _ => eprintln!("usage: lookup NAME... | scan FILE... | line LOGLINE..."),
    }
    engine.cache.save();
}

/// Developer check: how much of the quest data has a place to go and a source.
fn audit() {
    let d = quests::load();
    let (mut steps, mut way_k, mut way_t, mut way_g, mut no_way_npc, mut no_zone, mut kill, mut kill_way, mut no_src) = (0, 0, 0, 0, 0, 0, 0, 0, 0);
    let mut missing: Vec<String> = Vec::new();
    let mut nozone: Vec<String> = Vec::new();
    for q in &d.quests {
        for s in &q.stages {
            for st in &s.steps {
                steps += 1;
                match st.way.as_ref().map(|w| w.2.as_str()) {
                    Some("known") => way_k += 1,
                    Some("takp") => way_t += 1,
                    Some(_) => way_g += 1,
                    None => {
                        if let Some(n) = &st.npc {
                            no_way_npc += 1;
                            missing.push(format!("{} | {} | {}", q.name, n, st.zone.clone().unwrap_or_default()));
                        }
                    }
                }
                if st.zone.is_none() {
                    no_zone += 1;
                    nozone.push(format!("{} | {}", q.name, st.text.chars().take(90).collect::<String>()));
                }
                for h in &st.how {
                    if !h.mobs.is_empty() {
                        kill += 1;
                        if h.way.is_some() {
                            kill_way += 1;
                        }
                    }
                }
                if st.kind == "collect" && st.how.is_empty() {
                    no_src += 1;
                    nozone.push(format!("NOSRC {} | {} | {}", q.name, st.item.clone().unwrap_or_default(), st.note.clone().unwrap_or_default().chars().take(80).collect::<String>()));
                }
            }
        }
    }
    let entries = {
        let mut e = checklist::entries();
        checklist::add_known_ways(&mut e, &d);
        e
    };
    let with = entries.iter().filter(|e| !e.ways.is_empty()).count();
    println!("npc_locs: {} wiki NPCs", d.npc_locs.len());
    println!("steps: {steps}; with /way: wiki {way_k}, TAKP {way_t}, other {way_g}");
    println!("steps naming an NPC with no /way: {no_way_npc}");
    println!("steps with no zone: {no_zone}");
    println!("kill/drop sources: {kill}, with /way: {kill_way}");
    println!("collect steps with no source: {no_src}");
    println!("drops-by-zone lines: {}, with /way: {with}", entries.len());
    let mut by: std::collections::BTreeMap<String, usize> = Default::default();
    for v in d.checks.values() {
        for c in v {
            *by.entry(format!("{:?} {}", c.agree, c.what.rsplit(" - ").next().unwrap_or(""))).or_default() += 1;
        }
    }
    println!("EQL wiki vs TAKP: {by:?}");
    if std::env::args().any(|a| a == "-d") {
        for v in d.checks.values() {
            for c in v.iter().filter(|c| c.agree == quests::Agree::Differ && (c.what.ends_with("location") || c.what.ends_with("EQL loot"))) {
                println!("  DIFF: {}", c.text);
            }
        }
    }
    if std::env::args().any(|a| a == "-v") {
        for m in &missing {
            println!("  NO WAY: {m}");
        }
        for m in &nozone {
            println!("  NO ZONE: {m}");
        }
        for e in entries.iter().filter(|e| e.ways.is_empty()) {
            println!("  CL NO WAY: {} | {} | {}", e.zone, e.text, e.note);
        }
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    errlog::install();
    if args.first().map(|a| a == "--after-update").unwrap_or(false) {
        // the old version is closing: give it a moment to save and let go of its files
        std::thread::sleep(Duration::from_millis(2500));
    }
    selfupdate::tidy();
    if args.first().map(|a| a == "audit").unwrap_or(false) {
        audit();
        return Ok(());
    }
    if args.first().map(|a| a == "update-quests").unwrap_or(false) {
        let http = eql_quest_finder::HttpFetch::new();
        match updater::build(&http, &|m| eprintln!("{m}")) {
            Ok(mut b) => {
                let old: serde_json::Value = serde_json::from_str(quests::BUILTIN).unwrap_or_default();
                let raw = args.get(2).map(|p| std::fs::write(p, serde_json::to_string(&b.json).unwrap_or_default()));
                let kept = updater::merge_extras(&mut b.json, &old);
                let got = updater::takp_fill(&http, &mut b.json, &|m| eprintln!("{m}"), 400);
                let gd = updater::takp_fill_drops(&http, &mut b.json, &|m| eprintln!("{m}"), 300);
                let gi = updater::takp_fill_ids(&http, &mut b.json, &|m| eprintln!("{m}"), 300);
                eprintln!("TAKP: item IDs for {gi} more");
                eprintln!("TAKP: spawn points for {got} more, drop tables for {gd} more");
                for l in &b.log {
                    eprintln!("  {l}");
                }
                eprintln!("carried over TAKP/Allakhazam extras for {kept} steps");
                let out = args.get(1).cloned().unwrap_or_else(|| "quests_fresh.json".into());
                let _ = std::fs::write(&out, serde_json::to_string(&b.json).unwrap_or_default());
                eprintln!("wrote {out}{}", if raw.is_some() { " (+ raw)" } else { "" });
            }
            Err(e) => eprintln!("failed: {e}"),
        }
        return Ok(());
    }
    if !args.is_empty() && ["lookup", "scan", "line", "zam", "bench", "report"].contains(&args[0].as_str()) {
        cli(&args);
        return Ok(());
    }
    let (pos, size, maxed) = start_place(load_settings().win, desktop_rects());
    let mut vp = egui::ViewportBuilder::default()
        .with_title(tray::TITLE)
        .with_inner_size(size)
        .with_min_inner_size([900.0, 520.0])
        .with_maximized(maxed)
        .with_icon(app_icon());
    if let Some(p) = pos {
        vp = vp.with_position(p);
    }
    let options = eframe::NativeOptions { viewport: vp, ..Default::default() };
    eframe::run_native("EQL Helper", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}


/// The window title: "EQL Helper - Aylia - Level 44 SHD/BRD/BER - Freeport", leaving out what isn't known.
fn window_title(name: &str, level: u32, classes: &[String], server: &str) -> String {
    let mut parts = vec![tray::TITLE.to_string()];
    if !name.is_empty() {
        parts.push(name.to_string());
    }
    let lv = match (level, classes.is_empty()) {
        (0, true) => String::new(),
        (0, false) => classes.join("/"),
        (l, true) => format!("Level {l}"),
        (l, false) => format!("Level {l} {}", classes.join("/")),
    };
    if !lv.is_empty() && !name.is_empty() {
        parts.push(lv);
    }
    if !server.is_empty() && !name.is_empty() {
        parts.push(server.to_string());
    }
    parts.join(" - ")
}

/// "eqlog_Aylia_freeport.txt" -> ("Aylia", "Freeport")
fn char_and_server(path: &std::path::Path) -> Option<(String, String)> {
    let stem = path.file_stem()?.to_str()?;
    let rest = stem.strip_prefix("eqlog_")?;
    let (name, server) = rest.split_once('_')?;
    let server: String = server
        .split(|c: char| c == '_' || c == ' ')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ");
    (!name.is_empty()).then(|| (name.to_string(), server))
}

/// The window / taskbar icon (the same picture as the .exe icon).
fn app_icon() -> egui::IconData {
    image::load_from_memory(include_bytes!(concat!(env!("OUT_DIR"), "/icon_256.png")))
        .map(|i| {
            let i = i.to_rgba8();
            egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() }
        })
        .unwrap_or_default()
}

/// The figure beside the app name in the top bar (background removed).
fn header_figure(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::new("header_figure");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let ci = image::load_from_memory(include_bytes!(concat!(env!("OUT_DIR"), "/header_figure.png")))
        .map(|i| {
            let i = i.to_rgba8();
            egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw())
        })
        .unwrap_or_else(|_| egui::ColorImage::new([1, 1], Color32::TRANSPARENT));
    let t = ctx.load_texture("header_figure", ci, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

// ---------------------------------------------------------------------------
// Game clock, timers, checklist, ignore list
// ---------------------------------------------------------------------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// "[Sun Dec 13 18:50:01 2026] ..." -> unix seconds (the log uses your PC's local time)
fn parse_log_ts(line: &str) -> Option<f64> {
    let b = line.strip_prefix('[')?;
    let end = b.find(']')?;
    let parts: Vec<&str> = b[..end].split_whitespace().collect();
    if parts.len() != 5 {
        return None;
    }
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let m = MONTHS.iter().position(|x| *x == parts[1])? as i64 + 1;
    let d: i64 = parts[2].parse().ok()?;
    let y: i64 = parts[4].parse().ok()?;
    let hms: Vec<i64> = parts[3].split(':').filter_map(|x| x.parse().ok()).collect();
    if hms.len() != 3 {
        return None;
    }
    let local = days_from_civil(y, m, d) * 86_400 + hms[0] * 3600 + hms[1] * 60 + hms[2];
    Some((local - local_offset_secs()) as f64)
}

/// The most recent /time reading in a log file (looks at the last ~512 KB).
fn last_time_in_log(path: &Path) -> Option<(usize, u32, String, f64)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let start = len.saturating_sub(512 * 1024);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    for line in text.lines().rev() {
        if let Some((wd, hr, date)) = gameclock::parse_time_line(line) {
            let t = parse_log_ts(line)?;
            // older than ~2 real days: too stale to trust
            if gameclock::now() - t > 2.0 * 86_400.0 {
                return None;
            }
            return Some((wd, hr, date, t));
        }
    }
    None
}

impl App {
    fn is_night_hour(&self, h: u32) -> bool {
        let (dawn, dusk) = (self.settings.dawn, self.settings.dusk);
        if dusk > dawn { h >= dusk || h < dawn } else { h >= dusk && h < dawn }
    }

    fn check_alarms(&mut self) {
        if !self.settings.clock.synced {
            return;
        }
        let now = gameclock::now();
        let mut fired: Vec<(String, u32, f64)> = Vec::new();
        for a in &mut self.settings.alarms {
            if !a.enabled {
                continue;
            }
            let secs = self.settings.clock.secs_until_hour(a.hour, now);
            let warn = a.warn_mins as f64 * 60.0;
            // fire once per game day, inside the warning window (or the first ~10 s of the hour)
            let in_window = secs <= warn.max(0.0) + 0.5 || secs > 72.0 * 60.0 - 10.0;
            if in_window && now - a.last_fired > 30.0 * 60.0 {
                a.last_fired = now;
                fired.push((a.label.clone(), a.hour, secs));
            }
        }
        if fired.is_empty() {
            return;
        }
        self.save_settings();
        for (label, hour, secs) in fired {
            let when = if secs > 72.0 * 60.0 - 10.0 || secs < 5.0 {
                format!("It's {} game time", gameclock::fmt_hour(hour))
            } else {
                format!("{} game time in {}", gameclock::fmt_hour(hour), gameclock::fmt_countdown(secs))
            };
            self.sound("timer");
            if self.settings.popup {
                alert::popup(format!("Timer: {label}"), when.clone());
            }
            self.feed_dim(&format!("Timer: {label} - {when}"));
        }
    }

    fn ui_clock_strip(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let mut copy: Option<&str> = None;
        let mut sync = false;
        self.ui_clock_strip_inner(ui, pal, &mut copy, &mut sync);
        if sync {
            self.sync_quest_data();
        }
        if let Some(c) = copy {
            let ctx = ui.ctx().clone();
            self.copy_command(&ctx, c);
        }
    }

    fn ui_clock_strip_inner(&mut self, ui: &mut egui::Ui, pal: Palette, copy: &mut Option<&'static str>, sync: &mut bool) {
        let now = gameclock::now();
        let c = &self.settings.clock;
        egui::Frame::none().fill(pal.header_bg).rounding(6.0).inner_margin(egui::Margin::symmetric(10.0, 5.0)).show(ui, |ui| {
            // as wide as the row of section buttons above it
            ui.set_width(ui.available_width() - 4.0);
            ui.horizontal_wrapped(|ui| {
                if !c.synced {
                    ui.label(RichText::new("Game time: unknown").strong().color(pal.accent));
                    ui.label(RichText::new("Start watching the log, then type /time in game to sync the Norrath clock.").color(pal.weak));
                    if cmd_button(ui, &pal, "/time") {
                        *copy = Some("/time");
                    }
                    if cmd_button(ui, &pal, "/log on") {
                        *copy = Some("/log on");
                    }
                    self.ui_last_synced(ui, pal, sync);
                    return;
                }
                let hour = c.hour(now);
                let night = self.is_night_hour(hour);
                ui.label(RichText::new("Norrath time").color(pal.weak));
                ui.label(RichText::new(c.format(now)).strong().size(16.0).color(pal.teal));
                let unc = c.uncertainty();
                if unc >= 1.0 {
                    ui.label(RichText::new(format!("±{} min", unc.round() as u32)).small().color(pal.weak))
                        .on_hover_text("/time only reports the hour. Type /time again a bit later and the clock narrows it down.");
                }
                ui.separator();
                let (icon, next_label, next_hour) = if night {
                    ("🌙 Night", "dawn", self.settings.dawn)
                } else {
                    ("☀ Day", "dusk", self.settings.dusk)
                };
                ui.label(RichText::new(icon).strong().color(if night { pal.violet } else { pal.amber }));
                ui.label(RichText::new(format!("{next_label} in {}", gameclock::fmt_countdown(c.secs_until_hour(next_hour, now)))).color(if night { pal.amber } else { pal.violet }));
                let next = self
                    .settings
                    .alarms
                    .iter()
                    .filter(|a| a.enabled)
                    .map(|a| (c.secs_until_hour(a.hour, now), a.label.clone()))
                    .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                if let Some((secs, label)) = next {
                    ui.separator();
                    ui.label(RichText::new("Next timer:").color(pal.weak));
                    ui.label(RichText::new(format!("{label} in {}", gameclock::fmt_countdown(secs))).color(pal.pink));
                }
                if cmd_button(ui, &pal, "/time") {
                    *copy = Some("/time");
                }
                if let Some(z) = &self.current_zone {
                    ui.separator();
                    crate::heraldry::label(ui, RichText::new(format!("📍 {z}")).strong().color(pal.reward));
                    if let Some(d) = self.zone_diff {
                        ui.label(RichText::new(format!("difficulty {d}")).small().strong().color(pal.orange))
                            .on_hover_text("EQL zone difficulty (1-4). Same zone and same quest drops - just tougher.");
                    }
                    if let Some(t) = &self.zone_tier {
                        ui.label(RichText::new(t).small().strong().color(pal.violet))
                            .on_hover_text("EQL zone difficulty: 1 Awakened, 2 Adaptive, 3 Fused, 4 Refined - same zone for quest items");
                    }
                }
                self.ui_last_synced(ui, pal, sync);
            });
        });
    }

    /// "In-game time last sync: ... | Quest data last synced: ... Sync Now", kept together on one line.
    fn ui_last_synced(&self, ui: &mut egui::Ui, pal: Palette, sync: &mut bool) {
        let c = &self.settings.clock;
        let time = c.synced.then(|| format!("In-game time last sync: {}", ago(c.last_sync as i64)));
        let checked = self.settings.wiki_checked;
        let quests = format!("Quest data last synced: {}", if checked > 0 { ago(checked) } else { "not yet".into() });
        let busy = self.qd_busy || self.wiki_busy || self.wiki_force;
        let link = if busy { "syncing..." } else { "Sync Now" };
        let small = |t: &str| RichText::new(t).small().color(pal.weak);
        let gap = ui.spacing().item_spacing.x;
        let font = egui::TextStyle::Small.resolve(ui.style());
        let width: f32 = [time.as_deref().unwrap_or(""), &quests, link].iter().map(|t| ui.painter().layout_no_wrap(t.to_string(), font.clone(), pal.weak).size().x + gap).sum();
        if ui.max_rect().right() - ui.cursor().left() > width + 2.0 * (gap + 8.0) {
            ui.separator();
        } else {
            ui.end_row();
        }
        if let Some(t) = time {
            ui.label(small(&t)).on_hover_text("Type /time in game to sync the Norrath clock again.");
            ui.separator();
        }
        ui.label(small(&quests)).on_hover_text("When your quest data was last checked against the EQL wiki. The app does it by itself once a day, if automatic updates are on in Settings.");
        if busy {
            ui.label(small(link));
        } else if ui
            .add_enabled(!self.settings.offline, egui::Link::new(RichText::new(link).small().underline().color(pal.accent)))
            .on_hover_text("Ask the EQL wiki what changed, and update your quests if any of their pages did")
            .on_disabled_hover_text("Offline Only Mode is on")
            .clicked()
        {
            *sync = true;
        }
    }

    fn ui_timers(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let now = gameclock::now();
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            ui.add_space(6.0);
            ui.heading(RichText::new("Norrath clock").color(pal.quest));
            if self.settings.clock.synced {
                let c = &self.settings.clock;
                ui.label(RichText::new(c.format(now)).size(28.0).strong().color(pal.teal));
                ui.label(RichText::new(format!(
                    "Last /time: {} · ±{} game minutes · 1 game hour = 3 real minutes, 1 game day = 72 real minutes",
                    c.date_text,
                    c.uncertainty().round() as u32
                ))
                .color(pal.weak));
            } else {
                ui.label(RichText::new("Not synced yet.").size(20.0).color(pal.warn));
                ui.label("1. Click Start Watching Loot (it reads your log).  2. Type /time in game.  The clock then keeps running on its own.");
            }
            ui.label(RichText::new("Every /time you type re-syncs the clock automatically. /time only gives the hour, so a second /time a little later pins down the minutes.").color(pal.weak));

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label("Night from");
                hour_combo(ui, "dusk", &mut self.settings.dusk);
                ui.label("until");
                hour_combo(ui, "dawn", &mut self.settings.dawn);
                ui.label(RichText::new("(classic EQ: 6 PM to 6 AM)").color(pal.weak));
            });

            ui.add_space(12.0);
            ui.heading(RichText::new("Timers").color(pal.amber));
            ui.label(RichText::new("Each timer goes off once per game day at the game hour you pick (with a heads-up a few real minutes early), using your alert settings.").color(pal.weak));
            ui.add_space(4.0);
            let mut remove: Option<usize> = None;
            let mut changed = false;
            egui::Grid::new("alarms").num_columns(6).spacing([10.0, 6.0]).striped(true).show(ui, |ui| {
                ui.label(RichText::new("On").strong());
                ui.label(RichText::new("What").strong());
                ui.label(RichText::new("Game hour").strong());
                ui.label(RichText::new("Warn early").strong());
                ui.label(RichText::new("Next in").strong());
                ui.label("");
                ui.end_row();
                for (i, a) in self.settings.alarms.iter_mut().enumerate() {
                    changed |= ui.checkbox(&mut a.enabled, "").changed();
                    changed |= ui.add_sized([420.0, 22.0], egui::TextEdit::singleline(&mut a.label)).changed();
                    let before = a.hour;
                    hour_combo(ui, &format!("alarm{i}"), &mut a.hour);
                    changed |= a.hour != before;
                    changed |= ui.add(egui::DragValue::new(&mut a.warn_mins).range(0..=30).suffix(" min")).changed();
                    if self.settings.clock.synced {
                        let secs = self.settings.clock.secs_until_hour(a.hour, now);
                        ui.label(RichText::new(gameclock::fmt_countdown(secs)).color(if a.enabled { pal.item } else { pal.weak }));
                    } else {
                        ui.label(RichText::new("-").color(pal.weak));
                    }
                    if ui.small_button("🗑 Remove").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = remove {
                self.settings.alarms.remove(i);
                changed = true;
            }
            ui.horizontal(|ui| {
                if ui.button("+ Add timer").clicked() {
                    self.settings.alarms.push(Alarm { label: "New timer".into(), hour: 20, enabled: true, warn_mins: 2, last_fired: 0.0 });
                    changed = true;
                }
                if ui.button("Restore suggested timers").on_hover_text("Adds the night spawns from the quest checklist back in").clicked() {
                    for a in gameclock::default_alarms() {
                        if !self.settings.alarms.iter().any(|b| b.label == a.label) {
                            self.settings.alarms.push(a);
                        }
                    }
                    changed = true;
                }
            });
            if changed {
                self.save_settings();
            }
        });
    }

    fn ui_ignored_window(&mut self, ctx: &egui::Context) {
        if !self.show_ignored {
            return;
        }
        let mut open = true;
        let mut unignore: Option<String> = None;
        egui::Window::new("Items with alerts off").open(&mut open).default_width(320.0).show(ctx, |ui| {
            if self.settings.ignored.is_empty() {
                ui.label("Every item alerts. Untick an item's Alert box in the table to turn its alerts off.");
            }
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for n in &self.settings.ignored {
                    ui.horizontal(|ui| {
                        if ui.small_button("Turn alerts on").clicked() {
                            unignore = Some(n.clone());
                        }
                        ui.label(n);
                    });
                }
            });
        });
        if let Some(n) = unignore {
            self.toggle_ignore(&n);
        }
        self.show_ignored = open;
    }

}

impl App {
    /// The quest (in the Quests list) a Drops-by-zone line belongs to.
    fn checklist_quest(&self, e: &Entry) -> Option<usize> {
        let find = |id: &str| self.qdata.quests.iter().position(|q| q.id == id);
        match e.q {
            QuestLine::Greenmist => find("sk_greenmist"),
            QuestLine::Monk => find("mnk_shackles"),
            QuestLine::Rings => {
                let t = e.tag.to_lowercase();
                find(if t.contains("cord") { "dz_3_cord" } else if t.contains("band") { "dz_2_regal" } else { "dz_1_signet" })
            }
            QuestLine::Epic => {
                let cname = checklist_data::CLASSES.iter().find(|c| c.0 == e.tag).map(|c| c.1).unwrap_or(&e.tag);
                self.qdata.quests.iter().position(|q| q.kind == "epic" && q.class.eq_ignore_ascii_case(cname))
            }
        }
    }
}

fn hour_combo(ui: &mut egui::Ui, id: &str, hour: &mut u32) {
    egui::ComboBox::from_id_salt(id).selected_text(gameclock::fmt_hour(*hour)).width(80.0).show_ui(ui, |ui| {
        for h in 0..24 {
            ui.selectable_value(hour, h, gameclock::fmt_hour(h));
        }
    });
}


/// The normal size for the monitor the window is on, in screen pixels per point.
/// Windows' display scaling for that monitor (`native`: 1.0 = 100%, 1.5 = 150%) is the starting point.
/// But a sharp screen left at 100% (a 4K monitor, say) would make everything tiny, so the size
/// never goes below what its resolution needs: 1440 pixels on the short side is normal (1.0),
/// 4K (2160) is treated as 150%, 5K (2880) as 200%. 1080p and 1440p screens just use Windows' setting.
/// Windows doesn't tell apps how big a screen is in inches, only its pixels, so A+ / A- stay on top.
fn base_scale(native: f32, monitor_px: Option<egui::Vec2>) -> f32 {
    let by_res = monitor_px.map(|m| m.x.min(m.y) / 1440.0).unwrap_or(0.0);
    native.max(by_res).clamp(0.5, 4.0)
}

/// A small extra size on top of the monitor's normal size for a bigger window.
/// `size` is the window in Windows' scaled units (what a 1080p screen at 100% calls 1920 x 1080,
/// and a 4K screen at 150% calls 2560 x 1440). Windows' scaling is what you chose to read
/// comfortably, so this only nudges: normal (1.0) at 1320 x 780, at most 15% bigger, at least 10% smaller.
/// It goes by the tighter of width and height so a wide but short window doesn't overflow.
fn fit_factor(size: egui::Vec2) -> f32 {
    (size.x / 1320.0).min(size.y / 780.0).max(0.01).powf(0.3).clamp(0.9, 1.15)
}

impl App {
    /// Keep the window title on the character you're playing: name, level, classes and server.
    fn update_title(&mut self, ctx: &egui::Context) {
        let (name, server) = self.char_file.clone().unwrap_or_default();
        let name = self.active_char().filter(|n| n.eq_ignore_ascii_case(&name) || name.is_empty()).unwrap_or(name);
        let level = self.xp_now().2.unwrap_or(0);
        let level = if level == 0 { self.cur_level() } else { level };
        let classes = self.cur_classes();
        tray::set_title(ctx, &window_title(&name, level, &classes, &server));
    }

    /// Remember where the window is (saved on exit), and keep the right-hand panel
    /// the same share of the window when its size changes (e.g. maximize).
    fn track_window(&mut self, ctx: &egui::Context) {
        let (maxed, minimized, outer, inner) = ctx.input(|i| {
            let v = i.viewport();
            (v.maximized.unwrap_or(false), v.minimized.unwrap_or(false), v.outer_rect, v.inner_rect)
        });
        if minimized {
            return;
        }
        let ppp = ctx.pixels_per_point();
        let native = ctx.native_pixels_per_point().unwrap_or(1.0).max(0.5);
        let k = ppp / native; // points -> Windows' own units
        let prev = self.settings.win;
        let mut w = prev.unwrap_or(WinPlace { x: 0.0, y: 0.0, w: 1320.0, h: 780.0, max: false });
        w.max = maxed;
        if !maxed {
            if let (Some(o), Some(i)) = (outer, inner) {
                w.x = o.min.x * k;
                w.y = o.min.y * k;
                w.w = i.width() * k;
                w.h = i.height() * k;
            }
        }
        if prev.map(|p| (p.x - w.x).abs() > 0.5 || (p.y - w.y).abs() > 0.5 || (p.w - w.w).abs() > 0.5 || (p.h - w.h).abs() > 0.5 || p.max != w.max).unwrap_or(true) {
            self.settings.win = Some(w);
        }
    }

    /// Show a right-hand panel whose width follows the window: drag it and it keeps that share.
    pub(crate) fn side_panel(&mut self, ctx: &egui::Context, id: &str, add: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let pid = egui::Id::new(id);
        let win_w = ctx.screen_rect().width();
        let last_w: f32 = ctx.data(|d| d.get_temp(pid.with("win_w"))).unwrap_or(0.0);
        let frac = self.settings.side_frac.clamp(0.18, 0.45);
        let max_w = (win_w * 0.45).max(300.0);
        if (last_w - win_w).abs() > 1.0 {
            // the window changed size (or first time): set the panel to its share of the new width
            let want = (win_w * frac).clamp(280.0, max_w);
            ctx.data_mut(|d| {
                if let Some(mut st) = d.get_persisted::<egui::containers::panel::PanelState>(pid) {
                    st.rect.set_width(want);
                    d.insert_persisted(pid, st);
                }
            });
        }
        let r = egui::SidePanel::right(pid)
            .resizable(true)
            .default_width((win_w * frac).clamp(280.0, max_w))
            .min_width(280.0)
            .max_width(max_w)
            .show(ctx, |ui| add(self, ui));
        if (last_w - win_w).abs() <= 1.0 {
            // same window size as last frame: a change in width is you dragging the edge
            let f = (r.response.rect.width() / win_w.max(1.0)).clamp(0.18, 0.45);
            if (f - self.settings.side_frac).abs() > 0.004 {
                self.settings.side_frac = f;
            }
        }
        ctx.data_mut(|d| d.insert_temp(pid.with("win_w"), win_w));
    }

    /// Text size = (window-size factor) x (your own setting).
    /// The window-size factor grows gently: a maximized 1920-wide window is ~1.25x,
    /// 2560-wide ~1.5x, and small windows shrink a little (never below 0.85x).
    fn apply_text_scale(&mut self, ctx: &egui::Context) {
        // Ctrl +/- / Ctrl 0 adjust your own setting (egui's built-in zoom is turned off)
        let (plus, minus, reset) = ctx.input(|i| {
            let c = i.modifiers.command;
            (
                c && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals)),
                c && i.key_pressed(egui::Key::Minus),
                c && i.key_pressed(egui::Key::Num0),
            )
        });
        if plus || minus || reset {
            self.settings.text_scale = if reset { 1.0 } else { (self.settings.text_scale + if plus { 0.1 } else { -0.1 }).clamp(0.6, 2.5) };
            self.save_settings();
        }
        let ppp = ctx.pixels_per_point();
        let native = ctx.native_pixels_per_point().unwrap_or(1.0).max(0.5);
        // window width in "unscaled" points, independent of the current zoom
        // the starting size: Windows' scaling for this monitor, or more on a sharp screen left at low scaling
        // The monitor's size arrives in points worked out with the *previous* frame's scale, so right after
        // a scale change it's wrong for a frame. Only read it when the scale has held steady, and keep it.
        let mid = egui::Id::new("fit_monitor_px");
        let (last_ppp, settle, cached): (f32, u8, Option<egui::Vec2>) =
            ctx.data(|d| (d.get_temp(mid.with("ppp")).unwrap_or(0.0), d.get_temp(mid.with("settle")).unwrap_or(0), d.get_temp(mid)));
        let monitor = if settle == 0 && (last_ppp - ppp).abs() < 0.001 {
            let m = ctx.input(|i| i.viewport().monitor_size).map(|m| m * ppp);
            if let Some(m) = m {
                ctx.data_mut(|d| d.insert_temp(mid, m));
            }
            m.or(cached)
        } else {
            cached
        };
        ctx.data_mut(|d| {
            d.insert_temp(mid.with("ppp"), ppp);
            d.insert_temp(mid.with("settle"), settle.saturating_sub(1));
        });
        let base = base_scale(native, monitor);
        // window size in those units, whatever zoom is in use now; Fit to window only adds a small nudge
        let units = ctx.screen_rect().size() * ppp / base;
        let total = base * if self.settings.auto_text { fit_factor(units) } else { 1.0 };
        let target = (total / native * self.settings.text_scale).clamp(0.5, 4.0);
        if (ctx.zoom_factor() - target).abs() > 0.015 {
            if std::env::var_os("EQLH_ZOOM").is_some() {
                eprintln!("zoom {:.3} -> {target:.3} (Windows {native}, base {base}, monitor {monitor:?})", ctx.zoom_factor());
            }
            ctx.set_zoom_factor(target);
            ctx.data_mut(|d| d.insert_temp(mid.with("settle"), 3u8));
        }
    }

    fn ui_text_size(&mut self, ui: &mut egui::Ui, pal: Palette) {
        // drawn right-to-left
        let mut changed = false;
        if ui.checkbox(&mut self.settings.auto_text, "Fit to window")
            .on_hover_text("Starts from your Windows display scaling for the monitor the app is on (100%, 125%, 150%...), or more on a sharp screen left at 100% (4K is treated like 150%), then makes text up to 15% bigger in a big window, a little smaller in a small one. A+ / A- (or Ctrl + / Ctrl -) adjust it from there.")
            .changed()
        {
            changed = true;
        }
        if ui.small_button("A+").on_hover_text("Bigger text (Ctrl +)").clicked() {
            self.settings.text_scale = (self.settings.text_scale + 0.1).min(2.5);
            changed = true;
        }
        let pct = (self.settings.text_scale * 100.0).round() as i32;
        if ui.small_button(RichText::new(format!("{pct}%")).color(pal.teal)).on_hover_text("Reset to 100% (Ctrl 0)").clicked() {
            self.settings.text_scale = 1.0;
            changed = true;
        }
        if ui.small_button("A-").on_hover_text("Smaller text (Ctrl -)").clicked() {
            self.settings.text_scale = (self.settings.text_scale - 0.1).max(0.6);
            changed = true;
        }
        ui.label(RichText::new("Text").color(pal.weak));
        if changed {
            self.save_settings();
        }
    }
}

// ---------------------------------------------------------------------------
// Quests tab + leveling route
// ---------------------------------------------------------------------------

fn class_color(class: &str, pal: &Palette, night: bool) -> Color32 {
    let c = checklist_data::CLASSES.iter().find(|c| c.1.eq_ignore_ascii_case(class)).map(|c| c.2);
    match c {
        Some([r, g, b]) => {
            let col = Color32::from_rgb(r, g, b);
            if night { col.linear_multiply(0.6) } else { col }
        }
        None => pal.weak,
    }
}

/// Waypoint button: green = location from the wiki, red = guessed (quest text or an Allakhazam comment), grey = none.
fn way_button(ui: &mut egui::Ui, pal: &Palette, way: &Option<(String, String, String)>, way_note: Option<&str>, copied: &mut Option<String>) {
    match way {
        Some((label, coords, kind)) => {
            let cmd = format!("/way {coords}");
            let (col, tip, suffix) = if kind == "known" {
                (pal.good, "Location from the EQL wiki. Click to copy, then paste in game.".to_string(), "")
            } else if kind == "takp" {
                (pal.amber, format!("{}\nClassic EverQuest spawn point - usually right, but EQL rebuilt Kunark. Click to copy.", way_note.unwrap_or("Spawn point from TAKP")), "  (TAKP spawn)")
            } else if let Some(n) = way_note {
                (pal.warn, format!("Best guess - {n}\nMay be off. Click to copy."), "  (guess · Allakhazam)")
            } else {
                (pal.warn, "Best guess from coordinates in the quest text - may be off. Click to copy.".to_string(), "  (guess)")
            };
            if crate::heraldry::small_button(ui, RichText::new(format!("📍 {label}: {cmd}{suffix}")).color(col)).on_hover_text(tip).clicked() {
                *copied = Some(cmd);
            }
        }
        None => {
            ui.label(RichText::new("no location").small().color(pal.weak)).on_hover_text("eqlwiki, TAKP and Allakhazam don't list a location for this step");
        }
    }
}

/// "🔗 Name" menu: open this NPC / item / quest in any of the five sources.
/// Exact pages when we know them, otherwise each site's own page-name or search address.
fn sources_menu(ui: &mut egui::Ui, pal: &Palette, name: &str, kind: sources::Ent, known: &[(String, String)]) {
    let n_exact = sources::SOURCES.iter().filter(|s| sources::url_for(s, name, kind, known).1).count();
    let title = RichText::new(format!("🔗 {name}")).small().color(if n_exact > 0 { pal.teal } else { pal.weak });
    ui.menu_button(title, |ui| {
        ui.label(RichText::new(format!("Open \"{name}\" in...")).small().strong());
        ui.separator();
        for src in sources::SOURCES.iter() {
            let (url, exact) = sources::url_for(src, name, kind, known);
            if sources::site_button(ui, src, exact, "search / guess", pal.weak).on_hover_text(format!("{}\n{url}", src.site)).clicked() {
                let _ = open::that(&url);
                ui.close_menu();
            }
        }
    })
    .response
    .on_hover_text("Open in EQL Wiki, ZAM, P99 Wiki, TAKP or EQProgression");
}

/// One source menu per NPC/item named in a step's links.
fn link_buttons(ui: &mut egui::Ui, pal: &Palette, links: &[(String, String)], _no_way: bool) {
    let mut ents: Vec<String> = Vec::new();
    for (l, _) in links {
        if let Some(i) = l.rfind(" (") {
            let e = l[..i].to_string();
            if !ents.contains(&e) {
                ents.push(e);
            }
        }
    }
    for e in &ents {
        sources_menu(ui, pal, e, sources::guess_kind(e, links), links);
    }
}

impl App {
    /// Current standing (export + live log changes), by faction name.
    fn fac_value(&self, name: &str) -> Option<i32> {
        let k = |n: &str| n.to_lowercase().replace([' ', '`', '\''], "");
        let key = k(name);
        let f = self.fac_list.iter().find(|f| k(&f.name) == key)?;
        let live = self.fac_live.get(&f.name);
        if live.and_then(|l| l.3) == Some(true) {
            return Some(f.max());
        }
        Some(f.value + live.map(|l| l.0).unwrap_or(0))
    }

    /// (met?, description) for a stage's faction requirement. None = no faction export yet.
    fn req_status(&self, r: &quests::FactionReq) -> (Option<bool>, String) {
        let need = factions::threshold(&r.con, r.high);
        let con = format!("{}{}", if r.high { "high " } else { "" }, r.con.chars().next().map(|c| c.to_uppercase().collect::<String>() + &r.con[1..]).unwrap_or_default());
        match self.fac_value(&r.faction) {
            Some(v) if v >= need => (Some(true), format!("Needs {con} with {} - you're {} ({v:+})", r.faction, factions::con(v).0)),
            Some(v) => (Some(false), format!("Needs {con} with {} - you're {} ({v:+}), about {} more to go", r.faction, factions::con(v).0, need - v)),
            None => (None, format!("Needs {con} with {} - type /outputfile faction to check", r.faction)),
        }
    }

    /// Quests ticked for the route (default: every quest).
    fn route_chosen(&self) -> HashSet<String> {
        match &self.settings.route_enabled {
            Some(v) => v.iter().cloned().collect(),
            None => quests::route_quests(&self.qdata).iter().map(|q| q.id.clone()).collect(),
        }
    }

    /// What's actually on the route: ticked, minus finished quests (unless you want those too).
    fn route_enabled(&self) -> HashSet<String> {
        let mut v = self.route_chosen();
        if self.settings.route_skip_done {
            v.retain(|id| self.qdata.quests.iter().find(|q| &q.id == id).map(|q| !self.quest_finished(q)).unwrap_or(false));
        }
        v
    }

    fn quest_finished(&self, q: &quests::Quest) -> bool {
        let (d, t) = self.qdata.counts(q, &self.cl_progress);
        t > 0 && d >= t
    }

    /// One step row (used by both the Quests tab and the route). Returns true if toggled.
    #[allow(clippy::too_many_arguments)]
    /// Which of a same-name set (Scrolls of Vok Na Zov, Broken Seals) you hold (from the item numbers in your last inventory scan).
    fn variant_status(&self, ui: &mut egui::Ui, pal: &Palette, set: &game::SameName) {
        let mut have = Vec::new();
        let mut miss = Vec::new();
        for (_, n) in set.list {
            let k = checklist::norm(&set.app_name(n));
            match self.inv_where.get(&k).and_then(|v| v.first()) {
                Some((who, place, _)) => have.push(format!("{n} ({}{})", place.label(), if who.is_empty() { String::new() } else { format!(", {who}") })),
                None => miss.push(*n),
            }
        }
        ui.end_row();
        ui.label(RichText::new(set.title).small().strong().color(pal.item));
        if !have.is_empty() {
            crate::heraldry::label(ui, RichText::new(format!("✔ have {}", have.join(" · "))).small().color(pal.good));
        }
        if !miss.is_empty() {
            ui.label(RichText::new(format!("○ still need {}", miss.join(", "))).small().color(pal.amber)).on_hover_text(set.hover);
        }
        if have.is_empty() && self.inv_where.is_empty() {
            ui.label(RichText::new("(scan your inventory to see which you have)").small().color(pal.weak));
        }
    }

    fn finish_toggles(&mut self, ui: &egui::Ui, toggles: Vec<(String, bool)>, copied: Option<String>) {
        if !toggles.is_empty() {
            for (id, d) in toggles {
                self.cl_progress.set_manual(&id, d);
            }
            self.cl_progress.save();
        }
        if let Some(cmd) = copied {
            ui.ctx().copy_text(cmd.clone());
            self.status = format!("Copied {cmd} - paste it into the game chat.");
        }
    }

}

// ---------------------------------------------------------------------------
// Factions tab
// ---------------------------------------------------------------------------

impl App {

    fn con_color(&self, lvl: usize, pal: &Palette) -> Color32 {
        match lvl {
            8 => pal.good,
            7 => pal.teal,
            6 => pal.accent,
            5 => pal.violet,
            4 => pal.weak,
            3 => pal.amber,
            2 => pal.orange,
            _ => pal.warn,
        }
    }

    fn fac_bar(ui: &mut egui::Ui, v: i32, col: Color32, pal: &Palette) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(150.0, 10.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 3.0, pal.header_bg);
        let mid = r.center().x;
        let x = mid + (v.clamp(-2000, 2000) as f32 / 2000.0) * (r.width() / 2.0);
        let fill = egui::Rect::from_x_y_ranges(mid.min(x)..=mid.max(x), r.y_range());
        p.rect_filled(fill, 2.0, col);
        p.line_segment([egui::pos2(mid, r.top() - 1.0), egui::pos2(mid, r.bottom() + 1.0)], egui::Stroke::new(1.0_f32, pal.weak));
    }

}

// ---------------------------------------------------------------------------
// Needed in this zone
// ---------------------------------------------------------------------------

/// Which quests (by id) an entry of the older Drops-by-zone checklist belongs to.
fn checklist_quest_ids(e: &checklist::Entry) -> Vec<String> {
    use checklist::QuestLine;
    match e.q {
        QuestLine::Greenmist => vec!["sk_greenmist".into()],
        QuestLine::Monk => vec!["mnk_shackles".into(), "epic_monk".into()],
        QuestLine::Rings => vec!["dz_1_signet".into(), "dz_2_regal".into(), "dz_3_cord".into()],
        QuestLine::Epic => {
            let class = match e.tag.trim().to_uppercase().as_str() {
                "BRD" => "bard",
                "BST" => "beastlord",
                "BER" => "berserker",
                "CLR" => "cleric",
                "DRU" => "druid",
                "ENC" => "enchanter",
                "MAG" => "magician",
                "MNK" => "monk",
                "NEC" => "necromancer",
                "PAL" => "paladin",
                "RNG" => "ranger",
                "ROG" => "rogue",
                "SHD" | "SK" => "shadow_knight",
                "SHM" => "shaman",
                "WAR" => "warrior",
                "WIZ" => "wizard",
                _ => "",
            };
            if class.is_empty() { vec![] } else { vec![format!("epic_{class}")] }
        }
    }
}

/// One item still needed in a zone, merged across quests.
#[allow(dead_code)]
struct ZoneNeed {
    item: String,
    count: u32,
    quests: Vec<(String, String)>, // (quest name, class)
    step_ids: Vec<String>,
    how: Vec<quests::How>,
    way: Option<(String, String, String)>,
    way_note: Option<String>,
    links: Vec<(String, String)>,
    from_checklist: bool,
    /// who to bring it to afterwards: (npc, zone, quest)
    then: Vec<(String, Option<String>, String)>,
    /// the step's own zone (for its waypoint)
    step_zone: Option<String>,
}

impl App {
    fn is_tracked(&self, id: &str) -> bool {
        self.settings.tracked.iter().any(|t| t == id)
    }

    /// Star / unstar a quest. Starring the first one switches "Needed in this zone" to tracked quests.
    fn toggle_track(&mut self, id: &str) {
        // a quest's sub-quests (the Monk robe quests under the Monk epic) follow it
        let subs: Vec<String> = self.qdata.quests.iter().filter(|q| q.parent.as_deref() == Some(id)).map(|q| q.id.clone()).collect();
        let on = !self.settings.tracked.iter().any(|t| t == id);
        for c in &subs {
            let has = self.settings.tracked.iter().any(|t| t == c);
            if on && !has {
                self.settings.tracked.push(c.clone());
            } else if !on && has {
                self.settings.tracked.retain(|t| t != c);
            }
        }
        if let Some(i) = self.settings.tracked.iter().position(|t| t == id) {
            self.settings.tracked.remove(i);
        } else {
            self.settings.tracked.push(id.to_string());
            if self.settings.tracked.len() == 1 && self.settings.zone_scope != 3 {
                self.settings.zone_scope = 3;
                self.status = "Tracking on: 'Needed in this zone' now shows only your starred quests (change it in the zone panel).".into();
            }
        }
        self.save_settings();
    }

    fn star_button(&self, ui: &mut egui::Ui, pal: &Palette, id: &str) -> bool {
        let on = self.is_tracked(id);
        ui.add(egui::Button::new(RichText::new("★").size(15.0).color(if on { pal.amber } else { pal.weak.linear_multiply(0.5) })).frame(false))
            .on_hover_text(if on { "Tracked - shows in 'Needed in this zone'. Click to stop tracking." } else { "Track this quest in 'Needed in this zone'" })
            .clicked()
    }

    fn quest_in_scope(&self, q: &quests::Quest) -> bool {
        let started = q.stages.iter().enumerate().any(|(si, s)| (0..s.steps.len()).any(|ti| self.cl_progress.is_done(&quests::step_id(&q.id, si, ti))));
        match self.settings.zone_scope {
            1 => true,
            2 => started,
            3 => self.settings.tracked.contains(&q.id),
            _ => {
                started || self.route_enabled().contains(&q.id)
            }
        }
    }

}

// ---------------------------------------------------------------------------
// Section views
// ---------------------------------------------------------------------------

/// Game commands this program uses: (command, what it does here)
const GAME_CMDS: &[(&str, &str)] = &[
    ("/outputfile inventory", "Writes your inventory file (bags, bank, hoard, depot) - then click Scan inventory"),
    ("/outputfile faction", "Writes your faction standings - the Factions tab picks it up by itself"),
    ("/outputfile achievements", "Writes your achievements and zone keys - the Achievements & keys tab picks it up by itself"),
    ("/outputfile spellbook", "Writes the spells in your spell book (for the loadout you're on) - spell ranks and the buff planner use it"),
    ("/outputfile missingspells", "Writes the spells your classes can still get"),
    ("/outputfile guild", "Writes your guild roster (not used by this app yet)"),
    ("/outputfile guildbank", "Writes your guild bank (not used by this app yet)"),
    ("/outputfile guildhall", "Writes your guild hall items (not used by this app yet)"),
    ("/outputfile raid", "Writes your raid list (not used by this app yet)"),
    ("/outputfile realestate", "Writes your housing / real estate items (not used by this app yet)"),
    ("/log on", "Turns on the chat log this program reads (loot, zones, /time, faction hits)"),
    ("/time", "Shows Norrath time - syncs the game clock and timers here"),
    ("/who", "Shows your zone - updates Needed in this zone"),
    ("/loc", "Shows where you are - handy next to a /way waypoint"),
];

/// /outputfile recipes needs a tradeskill (the game's own list).
const RECIPE_SKILLS: &[&str] = &["alchemy", "baking", "blacksmithing", "brewing", "fishing", "fletching", "jewelcrafting", "poisonmaking", "pottery", "research", "tailoring", "tinkering"];

fn cmd_tip(cmd: &str) -> &'static str {
    GAME_CMDS.iter().find(|(c, _)| *c == cmd).map(|(_, t)| *t).unwrap_or("")
}

/// Small "📋 /command" button; true when clicked (the caller copies it).
fn cmd_button(ui: &mut egui::Ui, pal: &Palette, cmd: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(format!("📋 {cmd}")).small().color(pal.accent)).rounding(5.0))
        .on_hover_text(format!("{}\nClick to copy, then paste it into the game's chat box (Ctrl+V) and press Enter.", cmd_tip(cmd)))
        .clicked()
}

/// A titled box used to group things on the settings page.
fn group_box(ui: &mut egui::Ui, pal: &Palette, title: &str, col: Color32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none().fill(pal.header_bg).stroke(egui::Stroke::new(1.5_f32, col.linear_multiply(0.6))).rounding(8.0).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        heraldry::heading(ui, title, col, col, 15.0);
        title_rule(ui, col);
        add(ui);
    });
    ui.add_space(10.0);
}

/// A thin line in the section's colour under its title, so each section reads as its own block.
pub(crate) fn title_rule(ui: &mut egui::Ui, col: Color32) {
    ui.add_space(2.0);
    let r = ui.available_rect_before_wrap();
    let y = r.top() + 1.0;
    let start = egui::pos2(r.left(), y);
    ui.painter().line_segment([start, egui::pos2(r.right(), y)], ui.visuals().widgets.noninteractive.bg_stroke);
    ui.painter().line_segment([start, egui::pos2((r.left()+32.0).min(r.right()), y)], egui::Stroke::new(2.0_f32, col));
    ui.add_space(7.0);
}

impl App {
    fn copy_command(&mut self, ctx: &egui::Context, cmd: &str) {
        ctx.copy_text(cmd.to_string());
        self.status = format!("Copied  {cmd}  - click the game's chat box, press Ctrl+V, then Enter.");
    }

    /// Step back (or forward) through where you've been.
    fn nav_go(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.nav_back, &mut self.nav_fwd) } else { (&mut self.nav_fwd, &mut self.nav_back) };
        let Some(p) = from.pop() else { return };
        to.push((self.tab, self.qsel, self.map_zone.clone()));
        self.nav_moving = true;
        self.qsel = p.1;
        self.map_zone = p.2;
        self.set_tab(p.0);
    }

    fn set_tab(&mut self, t: Tab) {
        if self.tab != t {
            *self.settings.tip_views.entry(format!("{t:?}")).or_insert(0) += 1;
        }
        self.tab = t;
        self.tab_history = t == Tab::History;
        if t == Tab::History {
            self.apply_sort();
        }
    }

    fn ui_details(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.heading(RichText::new("Details").color(pal.quest));
        match self.sel().and_then(|i| self.view().get(i)).cloned() {
            Some(r) => {
                ui.horizontal(|ui| {
                    self.item_icon(ui, &r.item, 28.0);
                    self.ent(ui, &r.item, sources::Ent::Item, RichText::new(&r.item).strong().size(16.0).color(pal.item));
                });
                let whose = [r.character.as_str(), r.location.as_str()].iter().filter(|s| !s.is_empty() && **s != "-").cloned().collect::<Vec<_>>().join(" · ");
                if !whose.is_empty() {
                    ui.label(RichText::new(whose).weak());
                }
                if let Some(rule) = self.lf.rule(&r.item) {
                    let col = if rule.loses_item() && r.named { pal.warn } else { pal.weak };
                    ui.label(RichText::new(format!("Your loot filter: {}", rule.label())).small().color(col));
                }
                ui.add_space(4.0);
                if r.named {
                    ui.horizontal_wrapped(|ui| {
                        let rc = if r.role.starts_with("Reward") { pal.reward } else { pal.pink };
                        ui.label(RichText::new(format!("{}:", r.role)).strong().color(rc));
                        self.quest_link(ui, &pal, &r.quest, RichText::new(&r.quest).strong().color(pal.quest));
                    });
                    egui::Grid::new("dg").num_columns(2).show(ui, |ui| {
                        for (k, v, col) in [("Quest giver", &r.giver, pal.orange), ("Start zone", &r.zone, pal.teal), ("Min level", &r.level, pal.amber)] {
                            if !v.is_empty() {
                                ui.label(RichText::new(k).weak());
                                ui.label(RichText::new(v).color(col));
                                ui.end_row();
                            }
                        }
                    });
                }
                if !r.notes.is_empty() {
                    ui.add_space(4.0);
                    ui.label(format!("Notes: {}", r.notes));
                }
                let rates = self.drops.for_item(&r.item);
                if !rates.is_empty() {
                    crate::heraldry::label(ui, RichText::new("📊 Your drops").strong().color(pal.orange));
                    for (mob, n, k) in rates.iter().take(5) {
                        ui.label(RichText::new(format!("{mob}: {}", dropstats::rate_text(*n, *k))).small());
                    }
                }
                ui.label(RichText::new(format!("Source: {}", r.source)).color(pal.violet));
                if !r.caveat.is_empty() {
                    ui.label(RichText::new(&r.caveat).weak().italics());
                }
                ui.horizontal_wrapped(|ui| {
                    sources_menu(ui, &pal, &r.item, sources::Ent::Item, &[]);
                    if r.named && !r.quest.is_empty() {
                        let src = if r.url.contains("eqlwiki") { "eqlwiki" } else { "Allakhazam" };
                        sources_menu(ui, &pal, &r.quest, sources::Ent::Quest, &[(format!("{} ({src})", r.quest), r.url.clone())]);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let ign = self.is_ignored(&r.item);
                    let label = if ign { "🔔 Alerts back on" } else { "🔕 Turn off alerts" };
                    if ui.button(label).on_hover_text("For items you loot all the time (e.g. Bone Chips): no popup or sound, but still listed").clicked() {
                        self.toggle_ignore(&r.item);
                    }
                });
            }
            None => {
                ui.label(RichText::new("Click a row to see details. Double-click to open its quest page.").weak());
            }
        }
    }

    fn ui_loot_feed(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Recently looted").color(pal.amber));
            if self.watching.is_some() {
                ui.label(RichText::new("live").small().strong().color(pal.good));
            }
        });
        let mut feed_mute: Option<String> = None;
        let any = self.feed.iter().any(|(_, l)| !matches!(l, FeedLine::Dim(_)));
        egui::ScrollArea::vertical().id_salt("lootfeed").stick_to_bottom(true).auto_shrink([false; 2]).show(ui, |ui| {
            if !any {
                ui.label(RichText::new("Start watching the log (top right), then play. Quest items you loot show up here.").weak());
            }
            for (t, line) in &self.feed {
                match line {
                    FeedLine::Dim(_) => {}
                    FeedLine::Loot(s) => {
                        ui.label(RichText::new(format!("{t}  {s}")).weak());
                    }
                    FeedLine::Hit(res, times, stored) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(t).weak());
                            ui.label(RichText::new(&res.item).strong().color(pal.item));
                            sources_menu(ui, &pal, &res.item, sources::Ent::Item, &[]);
                            let (pi, pl) = icons::place(stored.as_deref());
                            ui.label(RichText::new(format!("-> {pi} {pl}")).color(pal.teal)).on_hover_text("Where it went: your bags, the Tradeskill Depot, the Dragon's Hoard...");
                            if *times == 1 {
                                crate::heraldry::label(ui, RichText::new("🌟 NEW").small().strong().color(pal.good)).icon_tip("🌟");
                            } else {
                                ui.label(RichText::new(format!("looted {times}x")).weak());
                            }
                            let muted = self.settings.ignored.contains(&checklist::norm(&res.item));
                            let b = if muted { "🔔 alerts on" } else { "🔕 mute" };
                            if ui.small_button(b).on_hover_text("Turn alerts for this item off / on").clicked() {
                                feed_mute = Some(res.item.clone());
                            }
                        });
                        for q in res.quests.iter().take(4) {
                            let extra: Vec<&str> = [q.giver.as_str(), q.zone.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(14.0);
                                ui.label(RichText::new(format!("{}:", q.role.label())).weak());
                                if ui.add(egui::Label::new(RichText::new(&q.title).color(pal.quest)).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    let _ = open::that(&q.url);
                                }
                                if !extra.is_empty() {
                                    ui.label(RichText::new(format!("({})", extra.join(", "))).weak());
                                }
                            });
                        }
                        if res.quests.len() > 4 {
                            ui.label(RichText::new(format!("      ...{} more in the table", res.quests.len() - 4)).weak());
                        }
                        if res.quests.is_empty() {
                            let n = if res.notes.is_empty() { "Quest item - quest not documented".to_string() } else { res.notes.clone() };
                            ui.label(RichText::new(format!("      {n}")).weak());
                        }
                    }
                }
            }
        });
        if let Some(n) = feed_mute {
            self.toggle_ignore(&n);
        }
    }

    // ------------------------------------------------------------ loot filter
    fn lf_refresh(&mut self, eq_dir: &Path, force: bool) {
        let files = lootfilter::find_files(eq_dir);
        let want = if !self.settings.fac_char.is_empty() { self.settings.fac_char.clone() } else { self.settings.character.clone() };
        let pick = files.iter().find(|f| !want.is_empty() && f.1.eq_ignore_ascii_case(&want)).or_else(|| files.first()).cloned();
        let Some((path, _, secs)) = pick else { return };
        if !force && self.lf.path.as_ref() == Some(&path) && self.lf.modified == secs {
            return;
        }
        if let Ok(b) = std::fs::read(&path) {
            let text = String::from_utf8_lossy(&b);
            self.lf.by_item = lootfilter::Filters::parse(&text);
            self.lf.entries = lootfilter::entries(&text);
            self.lf.path = Some(path);
            self.lf.modified = secs;
            let now: HashSet<String> = self.lf_conflicts().into_iter().map(|c| c.0).collect();
            if let Some(prev) = &self.lf_seen {
                let mut new: Vec<String> = now.difference(prev).cloned().collect();
                new.sort();
                if !new.is_empty() {
                    self.problem(
                        format!("Loot filter change: {} needed item(s) set to sell or skip", new.len()),
                        vec![new.join(", ")],
                    );
                }
            }
            self.lf_seen = Some(now);
        }
    }

    /// How many you hold right now (last inventory scan + loot since), by item name.
    fn holding(&self, item: &str) -> u32 {
        let k1 = checklist::norm(item);
        let k2 = checklist::norm(&eql_quest_finder::base_name(item));
        let get = |k: &str| self.inv_have.get(k).copied().unwrap_or(0) + self.loot_since_scan.get(k).copied().unwrap_or(0);
        // what you've marked yourself (a collection, anywhere the export can't see) is the least you have
        let marked = |k: &str| self.settings.have_marked.get(k).map(|m| m.1).unwrap_or(0);
        get(&k1).max(get(&k2)).max(marked(&k1)).max(marked(&k2))
    }

    /// Warning for a quest item your loot filter would sell or skip.
    /// `done`: the step is already checked off. Holding the item or being done softens it.
    /// How many of an item your unfinished quests (in scope) need at most in one step.
    /// Items you own that aren't in your bags/bank export: (item, why).
    fn owned_elsewhere(&self) -> Vec<(String, String)> {
        let mut v = Vec::new();
        for (name, n) in self.settings.have_marked.values() {
            if *n > 0 {
                v.push((name.clone(), "you marked it as had".to_string()));
            }
        }
        for c in &self.ach {
            for a in &c.list {
                for o in &a.objectives {
                    if !o.done {
                        continue;
                    }
                    if let Some(x) = o.text.strip_prefix("Obtain ") {
                        let x = x.trim().trim_end_matches('.').trim();
                        let x = x.strip_prefix("the ").or_else(|| x.strip_prefix("The ")).unwrap_or(x);
                        v.push((x.to_string(), format!("you have it (achievement \"{}\")", a.name)));
                    }
                }
            }
        }
        let current = gear::key_of(&self.cur_classes());
        for (k, snap) in &self.gear.snaps {
            if *k == current {
                continue; // your inventory export already shows what you wear now
            }
            for w in &snap.worn {
                v.push((w.name.clone(), format!("you have it (worn on your {k} loadout)")));
            }
        }
        v
    }

    /// How many of an item your unfinished quest steps still want (0 if none do).
    fn need_open(&self, item: &str) -> u32 {
        let k = checklist::norm(item);
        let mut n = 0;
        for q in &self.qdata.quests {
            for (si, s) in q.stages.iter().enumerate() {
                for (ti, st) in s.steps.iter().enumerate() {
                    if st.kind == "collect" && st.item.as_deref().map(|i| checklist::norm(i) == k).unwrap_or(false) && !self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) {
                        n = n.max(st.count.unwrap_or(1).max(1));
                    }
                }
            }
        }
        n
    }

    fn need_of(&self, item: &str) -> u32 {
        let k = checklist::norm(item);
        let mut n = 0;
        for q in &self.qdata.quests {
            if !self.quest_in_scope(q) {
                continue;
            }
            for (si, s) in q.stages.iter().enumerate() {
                for (ti, st) in s.steps.iter().enumerate() {
                    if st.kind == "collect" && st.item.as_deref().map(|i| checklist::norm(i) == k).unwrap_or(false) && !self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) {
                        n = n.max(st.count.unwrap_or(1).max(1));
                    }
                }
            }
        }
        n.max(1)
    }

    /// The Scrolls of Vok Na Zov your loot filter sells/skips, and the ones you don't have yet.
    fn vok_filter(&self) -> (Vec<&'static str>, Vec<&'static str>) {
        self.variant_filter(&game::SAME_NAME[0])
    }

    /// Which of a same-name set your loot filter sells/skips, and which you don't have yet.
    fn variant_filter(&self, set: &game::SameName) -> (Vec<&'static str>, Vec<&'static str>) {
        let mut sold = Vec::new();
        let mut miss = Vec::new();
        for (_, n) in set.list {
            let k = set.app_name(n);
            if !self.lf.risky(&k).is_empty() {
                sold.push(*n);
            }
            if self.inv_have.get(&checklist::norm(&k)).copied().unwrap_or(0) == 0 {
                miss.push(*n);
            }
        }
        (sold, miss)
    }

    fn lf_warn_for(&self, item: &str, done: bool) -> Option<String> {
        if let Some(set) = game::SAME_NAME.iter().find(|set| checklist::norm(item) == checklist::norm(set.base)) {
            let (sold, miss) = self.variant_filter(set);
            if sold.is_empty() {
                return None;
            }
            let what = set.title.trim_end_matches(':').trim_start_matches(|c: char| !c.is_alphabetic());
            let bad: Vec<&str> = sold.iter().copied().filter(|n| miss.contains(n)).collect();
            return Some(if done || bad.is_empty() {
                format!("✔ loot filter sells/skips {what} {} - you have those", sold.join(", "))
            } else {
                format!("⚠ loot filter auto-SELLS {what} {} - you still need {}", sold.join(", "), bad.join(", "))
            });
        }
        let r = self.lf.risky(item);
        let (name, rule) = r.first()?;
        let more = if r.len() > 1 { format!(" (+{} other tiers)", r.len() - 1) } else { String::new() };
        let what = match rule {
            lootfilter::Rule::Sell => "auto-sells",
            _ => "won't loot",
        };
        let have = self.holding(item);
        let need = self.need_of(item);
        if done {
            Some(format!("✔ loot filter {what} \"{name}\"{more} - this step is done, so that's probably fine"))
        } else if have >= need {
            Some(format!("✔ loot filter {what} \"{name}\"{more} - you already have {have} of the {need} needed"))
        } else if have > 0 {
            Some(format!("⚠ loot filter {} \"{name}\"{more} - you have {have} but need {need}", if what == "auto-sells" { "auto-SELLS" } else { "WON'T LOOT" }))
        } else {
            Some(format!("⚠ loot filter {} \"{name}\"{more} - you still need this", if what == "auto-sells" { "auto-SELLS" } else { "WON'T LOOT" }))
        }
    }

    fn lf_warn(&self, item: &str) -> Option<String> {
        self.lf_warn_for(item, false)
    }

    /// Unfinished quest items your loot filter would sell or skip: (item, warning, quests)
    fn lf_conflicts(&self) -> Vec<(String, String, Vec<String>)> {
        let mut out: Vec<(String, String, Vec<String>)> = Vec::new();
        if self.lf.by_item.is_empty() {
            return out;
        }
        for q in &self.qdata.quests {
            if !self.quest_in_scope(q) {
                continue;
            }
            for (si, s) in q.stages.iter().enumerate() {
                for (ti, st) in s.steps.iter().enumerate() {
                    let Some(item) = &st.item else { continue };
                    if st.kind != "collect" || self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) {
                        continue;
                    }
                    let have = match game::SAME_NAME.iter().find(|set| checklist::norm(item) == checklist::norm(set.base)) {
                        Some(set) => (set.list.len() - self.variant_filter(set).1.len()) as u32,
                        None => self.holding(item),
                    };
                    if have >= st.count.unwrap_or(1).max(1) {
                        continue; // you have enough - not a problem right now
                    }
                    if let Some(w) = self.lf_warn(item) {
                        match out.iter_mut().find(|x| x.0.eq_ignore_ascii_case(item)) {
                            Some(x) => {
                                if !x.2.contains(&q.name) {
                                    x.2.push(q.name.clone());
                                }
                            }
                            None => out.push((item.clone(), w, vec![q.name.clone()])),
                        }
                    }
                }
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// The loot filter warning; with `quest`, only the items that quest needs.
    fn ui_lf_conflicts(&self, ui: &mut egui::Ui, pal: &Palette, quest: Option<&str>) {
        let mut c = self.lf_conflicts();
        if let Some(qn) = quest {
            c.retain(|x| x.2.iter().any(|q| q == qn));
        }
        if c.is_empty() {
            return;
        }
        let head = if quest.is_some() { format!("⚠ Your loot filter would sell or skip {} item(s) this quest needs", c.len()) } else { format!("⚠ Your loot filter would sell or skip {} item(s) you still need", c.len()) };
        egui::CollapsingHeader::new(RichText::new(head).strong().color(pal.warn))
            .id_salt("lf_conflicts")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if crate::heraldry::button(ui, RichText::new("📋 Make a merge file to fix them").strong().color(pal.good)).on_hover_text("Writes LF_QuestItems_<server>.ini with these set to keep - MERGE it in game (Edit Filters)").clicked() {
                        self.lfm_request.set(true);
                    }
                    ui.label(RichText::new("or change them in the loot window (Edit Filters) one by one.").small().color(pal.weak));
                });
                ui.label(RichText::new("Only counts unfinished steps for items you don't have, in quests you've started or have on your route.").small().color(pal.weak));
                for (item, w, qs) in &c {
                    ui.horizontal_wrapped(|ui| {
                        self.ent(ui, item, sources::Ent::Item, RichText::new(item).strong().color(pal.item));
                        ui.label(RichText::new(w.trim_start_matches("⚠ ")).small().color(pal.warn));
                        for qn in qs {
                            self.quest_link(ui, pal, qn, RichText::new(qn).small().color(pal.weak));
                        }
                    });
                }
            });
    }
}

// ---------------------------------------------------------------------------
// Overlay: a small always-on-top, click-through HUD over the game
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum ToastKind {
    Loot,
    Problem,
    Info,
    Storage,
}

#[derive(Clone)]
struct Toast {
    kind: ToastKind,
    icon: String,
    title: String,
    lines: Vec<String>,
    born: Instant,
}

impl App {
    fn toast(&mut self, kind: ToastKind, icon: &str, title: String, lines: Vec<String>) {
        if kind == ToastKind::Info {
            self.notify_windows(&title, &lines.join("\n"));
            self.sound("info");
        }
        self.toasts.push(Toast { kind, icon: icon.to_string(), title, lines, born: Instant::now() });
        // keep it small: problems first to stay, oldest info goes
        while self.toasts.len() > 5 {
            let i = self.toasts.iter().position(|t| t.kind != ToastKind::Problem).unwrap_or(0);
            self.toasts.remove(i);
        }
    }

    /// Something you'd want to know right away: red card, warning tone, taskbar flash.
    fn problem(&mut self, title: String, lines: Vec<String>) {
        self.toast(ToastKind::Problem, "⚠", title.clone(), lines.clone());
        if self.settings.problem_alerts {
            self.sound("problem");
            self.flash_pending = true;
        }
        self.feed_dim(&format!("PROBLEM: {title} - {}", lines.join(" · ")));
    }

    /// Quests (in scope) with an unfinished step that needs this item: "Quest · Stage"
    fn needed_by(&self, item: &str) -> Vec<String> {
        let k1 = checklist::norm(item);
        let k2 = checklist::norm(&eql_quest_finder::base_name(item));
        let mut out: Vec<String> = Vec::new();
        for q in &self.qdata.quests {
            if !self.quest_in_scope(q) {
                continue;
            }
            for (si, s) in q.stages.iter().enumerate() {
                for (ti, st) in s.steps.iter().enumerate() {
                    let Some(it) = &st.item else { continue };
                    let k = checklist::norm(it);
                    // a looted "Broken Seal" / "Illegible Scroll" is wanted by the steps for each of its kinds
                    let same = checklist::norm(&game::game_name(it)) == k1 && k != k1;
                    if st.kind == "collect" && (k == k1 || k == k2 || same) && !self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) {
                        let label = format!("{} · {}", q.name, s.name);
                        if !out.contains(&label) {
                            out.push(label);
                        }
                    }
                }
            }
        }
        out
    }

    /// A loot card: what it's for, where it went, how far along you are.
    fn toast_loot(&mut self, res: &LookupResult, stored: Option<&str>, times: u32) {
        let (pi, pl) = icons::place(stored);
        let mut lines = vec![format!("-> {pi} {pl}{}", if times > 1 { format!("   (looted {times}x)") } else { String::new() })];
        let need = self.needed_by(&res.item);
        if need.is_empty() {
            for q in res.quests.iter().take(2) {
                lines.push(format!("{}: {}", q.role.label(), q.title));
            }
        } else {
            for n in need.iter().take(2) {
                lines.push(format!("for {n}"));
            }
            if need.len() > 2 {
                lines.push(format!("...and {} more", need.len() - 2));
            }
        }
        let icon = if times == 1 { "🌟" } else { "🎒" };
        self.toast(ToastKind::Loot, icon, res.item.clone(), lines);
    }

}

// ---------------------------------------------------------------------------
// Storage: is a hand-in item on you, or in the bank / hoard / depot?
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Place {
    Carried,
    Bank,
    SharedBank,
    Hoard,
    Depot,
}

impl Place {
    fn from_location(loc: &str) -> Place {
        let l = loc.to_lowercase().replace(' ', "");
        if l.starts_with("sharedbank") {
            Place::SharedBank
        } else if l.starts_with("bank") {
            Place::Bank
        } else if l.contains("hoard") || l.contains("dragon") {
            Place::Hoard
        } else if l.contains("depot") || l.contains("tradeskill") {
            Place::Depot
        } else {
            Place::Carried // bags, equipped, cursor, key ring...
        }
    }
    fn label(self) -> &'static str {
        match self {
            Place::Carried => "on you",
            Place::Bank => "Bank",
            Place::SharedBank => "Shared Bank",
            Place::Hoard => "Dragon's Hoard",
            Place::Depot => "Tradeskill Depot",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Place::Carried => "🎒",
            Place::Bank | Place::SharedBank => "🏰",
            Place::Hoard => "🐉",
            Place::Depot => "⚒",
        }
    }
}

/// An item you need to fetch before a hand-in.
#[derive(Clone)]
struct Fetch {
    item: String,
    from: Vec<String>, // "🏰 Bank ×2", "on Kip (Bank)"
    quest: String,
    class: String,
    stage: String,
    npc: Option<String>,
    zone: Option<String>,
    ready: bool, // everything else for this hand-in is in hand
}

impl App {
    /// The character we're playing: the Character setting, else the one whose log we follow.
    fn active_char(&self) -> Option<String> {
        if !self.settings.character.trim().is_empty() {
            return Some(self.settings.character.trim().to_string());
        }
        self.log_char.clone()
    }

    /// Where your copies of an item are: (carried by the active character, [(place label, count)] elsewhere)
    fn where_is(&self, item: &str) -> (u32, Vec<(String, u32)>) {
        let k1 = checklist::norm(item);
        let k2 = checklist::norm(&eql_quest_finder::base_name(item));
        let me = self.active_char().map(|c| c.to_lowercase());
        let mut carried = 0;
        let mut elsewhere: BTreeMap<String, u32> = BTreeMap::new();
        let keys: Vec<&String> = if k1 == k2 { vec![&k1] } else { vec![&k1, &k2] };
        for k in keys {
            for (who, place, n) in self.inv_where.get(k).into_iter().flatten().chain(self.loot_where.get(k).into_iter().flatten()) {
                let mine = me.as_ref().map(|m| who.is_empty() || who.to_lowercase() == *m).unwrap_or(true);
                if *place == Place::Carried && mine {
                    carried += n;
                } else {
                    let label = if mine { format!("{} {}", place.icon(), place.label()) } else { format!("on {who} ({})", place.label()) };
                    *elsewhere.entry(label).or_insert(0) += n;
                }
            }
        }
        (carried, elsewhere.into_iter().filter(|(_, n)| *n > 0).collect())
    }

    /// All hand-ins (quests in scope) where something has to come out of storage first.
    fn all_fetches(&self, only_ready: bool) -> Vec<Fetch> {
        let mut v = Vec::new();
        for q in &self.qdata.quests {
            if !self.quest_in_scope(q) {
                continue;
            }
            for si in 0..q.stages.len() {
                v.extend(self.stage_fetches(q, si).into_iter().filter(|f| !only_ready || f.ready));
            }
        }
        v
    }

    /// The amber "take it out first" line shown above a hand-in step.
    fn fetch_line(&self, ui: &mut egui::Ui, pal: &Palette, fetches: &[Fetch]) {
        if fetches.is_empty() {
            return;
        }
        egui::Frame::none()
            .fill(pal.amber.linear_multiply(0.12))
            .stroke(egui::Stroke::new(1.0_f32, pal.amber.linear_multiply(0.7)))
            .rounding(6.0)
            .inner_margin(egui::Margin::symmetric(8.0, 4.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("🏦 GET OUT FIRST").small().strong().color(pal.amber)).icon_tip("🏦");
                    for f in fetches {
                        self.ent(ui, &f.item, sources::Ent::Item, RichText::new(&f.item).strong().color(pal.item));
                        ui.label(RichText::new(format!("from {}", f.from.join(", "))).small().color(pal.amber));
                    }
                    ui.label(RichText::new("- not in your bags, bring it to the hand-in").small().color(pal.weak));
                });
            });
    }

    /// Items to take out of storage; with `quest`, only that quest's.
    fn ui_fetch_summary(&self, ui: &mut egui::Ui, pal: &Palette, quest: Option<&str>) {
        let mut f = self.all_fetches(true);
        if let Some(qn) = quest {
            f.retain(|x| x.quest == qn);
        }
        if f.is_empty() {
            return;
        }
        egui::CollapsingHeader::new(RichText::new(format!("🏦 {} item(s) to take out of storage for {}", f.len(), if quest.is_some() { "this quest's next hand-in" } else { "hand-ins you're ready for" })).strong().color(pal.amber))
            .id_salt("fetch_summary")
            .default_open(true)
            .show(ui, |ui| {
                for x in &f {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(icons::class(&x.class)).color(class_color(&x.class, pal, self.settings.night_mode)));
                        self.ent(ui, &x.item, sources::Ent::Item, RichText::new(&x.item).strong().color(pal.item));
                        ui.label(RichText::new(format!("from {}", x.from.join(", "))).small().color(pal.amber));
                        let to = match (&x.npc, &x.zone) {
                            (Some(n), Some(z)) => format!("-> {n} ({z})"),
                            (Some(n), None) => format!("-> {n}"),
                            _ => String::new(),
                        };
                        self.quest_link(ui, pal, &x.quest, RichText::new(&x.quest).small().color(class_color(&x.class, pal, self.settings.night_mode)));
                        ui.label(RichText::new(format!("· {} {to}", x.stage)).small().color(pal.weak));
                    });
                }
                ui.label(RichText::new("Based on your last inventory scan (open the hoard/depot window before /outputfile inventory so they're included) plus loot since.").small().color(pal.weak));
            });
    }
}

// ---------------------------------------------------------------------------
// Inventory snapshot (kept between sessions) + stale-scan reminder
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Default)]
struct ScanInfo {
    /// when you clicked Scan (unix secs)
    scanned_at: i64,
    /// newest /outputfile inventory file at that time (unix secs)
    file_time: i64,
    hoard: bool,
    depot: bool,
    characters: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct InvSnapshot {
    info: ScanInfo,
    counts: Vec<(String, u32, String, String)>,
}

fn newest_inventory_time(eq_dir: &Path) -> i64 {
    game::find_inventory_files(eq_dir)
        .iter()
        .filter_map(|p| p.metadata().ok()?.modified().ok())
        .map(|t| factions::secs(t) as i64)
        .max()
        .unwrap_or(0)
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Pin2 {
    pub zone: String,
    pub label: String,
    /// game /loc order: y, x
    pub y: f32,
    pub x: f32,
}

impl Settings {
    fn theme_mode(&self) -> u8 {
        if self.high_contrast {
            2
        } else if self.night_mode {
            1
        } else {
            0
        }
    }
}

impl App {
    /// Goes to the overlay's "recent" list (it used to be a Windows notification).
    pub(crate) fn notify_windows(&self, title: &str, body: &str) {
        if self.settings.popup {
            alert::popup(title.to_string(), body.to_string());
        }
    }

    pub(crate) fn restyle(&mut self, ctx: &egui::Context) {
        let m = self.settings.theme_mode();
        self.pal = theme::palette_mode(m);
        theme::apply_mode(ctx, m);
    }
}

fn one_vol() -> f32 {
    1.0
}

/// (id, label, warning tone?)
pub const SOUND_KINDS: [(&str, &str, bool); 6] = [
    ("loot", "🎁 Quest item looted", false),
    ("problem", "⚠ Problems (quest item sold, loot filter...)", true),
    ("timer", "⏰ Game-time alarms", false),
    ("spell_warn", "😴 Mez / charm / root / debuff / clicky about to end", false),
    ("spell_resist", "✖ Mez / charm resisted", true),
    ("info", "⭐ Level-up, quest step done, raid reset", false),
];

impl App {
    /// Play one kind of sound, if it's on, at its own volume x the master volume.
    pub(crate) fn sound(&self, kind: &str) {
        let (on, vol) = self.settings.sounds.get(kind).copied().unwrap_or((kind != "info", 1.0));
        if !on {
            return;
        }
        let problem = SOUND_KINDS.iter().find(|k| k.0 == kind).map(|k| k.2).unwrap_or(false);
        alert::play_at(self.settings.sound, problem, vol * self.settings.master_volume);
    }

}

fn spell_warn_default() -> u32 {
    6
}

fn ov_w_default() -> f32 {
    340.0
}

fn one_f() -> f32 {
    0.9
}

fn ov_lines_default() -> usize {
    3
}

fn home_left_default() -> Vec<String> {
    ["tracked", "next", "classes"].iter().map(|s| s.to_string()).collect()
}

fn home_right_default() -> Vec<String> {
    ["problems", "here", "lockouts", "loot"].iter().map(|s| s.to_string()).collect()
}

fn self_tell_default() -> String {
    "Celestial Tranquility".into()
}

fn yes() -> bool {
    true
}

fn default_opacity() -> f32 {
    0.88
}

fn ago(secs: i64) -> String {
    let d = (history::now_secs() - secs).max(0);
    if d < 90 {
        "just now".into()
    } else if d < 3600 {
        format!("{} min ago", d / 60)
    } else if d < 2 * 86400 {
        format!("{} h ago", d / 3600)
    } else {
        format!("{} days ago", d / 86400)
    }
}

impl App {
    fn load_counts(&mut self, counts: &[(String, u32, String, String)]) {
        self.inv_have.clear();
        self.loot_since_scan.clear();
        self.inv_where.clear();
        self.loot_where.clear();
        self.inv_raw = counts.to_vec();
        for (n, c, loc, who) in counts {
            *self.inv_have.entry(checklist::norm(n)).or_insert(0) += (*c).max(1);
            self.inv_where.entry(checklist::norm(n)).or_default().push((who.clone(), Place::from_location(loc), (*c).max(1)));
            // a Scroll of Vok Na Zov is also one of Greenmist's 6 "Illegible Scroll"s (the orc Oracle Scroll isn't),
            // a "Broken Seal (Chipped)" one of the 4 "Broken Seal"s
            if let Some(set) = game::SAME_NAME.iter().find(|set| set.list.iter().any(|(_, t)| checklist::norm(n) == checklist::norm(&set.app_name(t)))) {
                let b = checklist::norm(set.base);
                *self.inv_have.entry(b.clone()).or_insert(0) += 1;
                self.inv_where.entry(b).or_default().push((who.clone(), Place::from_location(loc), 1));
            }
        }
    }

    fn save_inventory_snapshot(&mut self, counts: &[(String, u32, String, String)]) {
        let file_time = game::find_eq_dir(&self.settings.eq_dir).map(|d| newest_inventory_time(&d)).unwrap_or(0);
        let mut chars: Vec<String> = counts.iter().map(|c| c.3.clone()).collect();
        chars.sort();
        chars.dedup();
        let info = ScanInfo {
            scanned_at: history::now_secs(),
            file_time,
            hoard: counts.iter().any(|c| Place::from_location(&c.2) == Place::Hoard),
            depot: counts.iter().any(|c| Place::from_location(&c.2) == Place::Depot),
            characters: chars,
        };
        let snap = InvSnapshot { info: info.clone(), counts: counts.to_vec() };
        if let Ok(t) = serde_json::to_string(&snap) {
            let _ = std::fs::write(app_dir().join("eql_inventory_snapshot.json"), t);
        }
        self.scan_info = Some(info);
        self.new_inv_file = false;
    }

    /// At startup: what you had at your last scan, so storage / check-offs work before you rescan.
    fn load_inventory_snapshot(&mut self) {
        let Ok(t) = std::fs::read_to_string(app_dir().join("eql_inventory_snapshot.json")) else { return };
        let Ok(snap) = serde_json::from_str::<InvSnapshot>(&t) else { return };
        self.load_counts(&snap.counts);
        self.scan_info = Some(snap.info);
    }

    /// Called every few seconds: is there a newer inventory file than the one we scanned?
    fn check_inventory_file(&mut self, eq_dir: &Path) {
        let newest = newest_inventory_time(eq_dir);
        self.new_inv_file = match &self.scan_info {
            Some(si) => newest > si.file_time + 1,
            None => newest > 0,
        };
    }

    /// "Inventory scanned 3 days ago · hoard ✖ · depot ✖" - shown on Home and in the Inventory toolbar.
    fn ui_scan_age(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let mut scan = false;
        match self.scan_info.clone() {
            None => {
                ui.label(RichText::new("📦 Inventory never scanned").color(pal.amber));
            }
            Some(si) => {
                let age = history::now_secs() - si.file_time.max(1);
                let col = if age > 2 * 86400 { pal.warn } else if age > 6 * 3600 { pal.amber } else { pal.good };
                ui.label(RichText::new(format!("📦 Inventory file {}", ago(si.file_time.max(si.scanned_at.min(si.file_time.max(1)))))).color(col))
                    .on_hover_text(format!("Scanned {}. Characters: {}", ago(si.scanned_at), si.characters.join(", ")));
                if !si.hoard || !si.depot {
                    let missing: Vec<&str> = [(!si.hoard).then_some("Dragon's Hoard"), (!si.depot).then_some("Tradeskill Depot")].into_iter().flatten().collect();
                    ui.label(RichText::new(format!("{} not included", missing.join(" & "))).small().color(pal.amber))
                        .on_hover_text("Open the Dragon's Hoard and Tradeskill Depot windows in game, then /outputfile inventory, so they're included");
                }
            }
        }
        if self.new_inv_file && !self.busy {
            if ui.add(egui::Button::new(RichText::new("New inventory file - scan it").strong().color(pal.good)).rounding(6.0)).clicked() {
                scan = true;
            }
        }
        if scan {
            let ctx = ui.ctx().clone();
            self.scan_clicked(&ctx);
        }
    }

    // ------------------------------------------------------------------- drop rates
    fn drops_tick(&mut self) {
        if self.drops_dirty && self.drops_saved.map(|t| t.elapsed() > Duration::from_secs(20)).unwrap_or(true) {
            self.drops.save();
            self.drops_dirty = false;
            self.drops_saved = Some(Instant::now());
        }
    }

    fn all_logs(&self) -> Vec<PathBuf> {
        let eq = game::find_eq_dir(&self.settings.eq_dir);
        let dirs = game::log_dirs(eq.as_deref(), &self.settings.log_dir);
        let mut v = Vec::new();
        for d in dirs {
            if let Ok(rd) = std::fs::read_dir(&d) {
                for e in rd.flatten() {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    if n.starts_with("eqlog_") && n.ends_with(".txt") {
                        v.push(e.path());
                    }
                }
            }
        }
        v
    }

    /// Item names the quests need (to filter the drop table)
    fn quest_item_keys(&self) -> HashSet<String> {
        let mut v = HashSet::new();
        for q in &self.qdata.quests {
            for s in &q.stages {
                for st in &s.steps {
                    if let Some(i) = &st.item {
                        v.insert(eql_quest_finder::base_name(i).to_lowercase());
                    }
                }
            }
        }
        v
    }

    fn drop_item_ok(&self, item: &str, qkeys: &HashSet<String>) -> bool {
        (self.drops_show_cur || !dropstats::is_currency(item)) && (!self.drops_quest_only || qkeys.contains(&item.to_lowercase()))
    }

    fn rate_label(ui: &mut egui::Ui, pal: &Palette, n: u32, k: u32, small: bool) {
        let pct = if k > 0 { n as f32 * 100.0 / k as f32 } else { 0.0 };
        let col = if k == 0 { pal.weak } else if pct >= 25.0 { pal.good } else if pct >= 5.0 { pal.amber } else { pal.warn };
        let mut t = RichText::new(dropstats::rate_short(n, k)).color(col);
        if small {
            t = t.small();
        }
        ui.label(t).on_hover_text(format!("{} · {:.1}% · {}", dropstats::rate_text(n, k), pct, dropstats::confidence(n, k)));
    }

    /// "1 in 34 kills" for this item from this mob, if we've seen any.
    fn rate_for(&self, item: &str, mob: &str) -> Option<String> {
        let k = dropstats::mob_key(mob);
        if let Some((_, n, kills)) = self.drops.for_item(item).into_iter().find(|(m, _, _)| dropstats::mob_key(m) == k) {
            return Some(dropstats::rate_text(n, kills));
        }
        let kills = self.drops.kills_of(mob);
        (kills > 0).then(|| format!("0 in {kills} kills"))
    }
}


impl App {
    fn start_quest_update(&mut self, ctx: &egui::Context) {
        if self.qd_busy {
            return;
        }
        if !self.settings.offline && !wikisign::ready() {
            self.status = format!("Can't update quest data: {}.", wikisign::NO_NAME);
            return;
        }
        self.qd_busy = true;
        self.qd_log = vec!["Starting...".into()];
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let http = eql_quest_finder::HttpFetch::new();
            let tx2 = tx.clone();
            let c2 = ctx.clone();
            let progress = move |m: String| {
                let _ = tx2.send(Ev::Status(m));
                c2.request_repaint();
            };
            let remote = updater::fetch_remote(&http);
            let res = updater::build(&http, &progress).and_then(|mut b| {
                b.log.insert(0, remote);
                let old: serde_json::Value = serde_json::from_str(quests::BUILTIN).map_err(|e| e.to_string())?;
                let kept = updater::merge_extras(&mut b.json, &old);
                let got = updater::takp_fill(&http, &mut b.json, &progress, 400);
                let gd = updater::takp_fill_drops(&http, &mut b.json, &progress, 300);
                let gi = updater::takp_fill_ids(&http, &mut b.json, &progress, 300);
                b.log.push(format!("TAKP: spawn points for {got} more NPCs / mobs, drop tables for {gd} and item IDs for {gi} more items."));
                // make sure the app can read it before replacing anything
                let text = serde_json::to_string(&b.json).map_err(|e| e.to_string())?;
                let parsed: quests::Data = serde_json::from_str(&text).map_err(|e| format!("new data unreadable: {e}"))?;
                if parsed.quests.len() < 10 {
                    return Err(format!("only {} quests came back - kept your current data", parsed.quests.len()));
                }
                let before = questdiff::current();
                std::fs::write(quests::override_path(), text).map_err(|e| format!("couldn't save: {e}"))?;
                let changes = questdiff::diff(&before, &b.json);
                questdiff::record(changes.clone());
                b.log.push(format!("Quest changes: {}", changes[0]));
                b.log.push(format!("Kept TAKP / Allakhazam extras for {kept} steps (classic data doesn't change)."));
                Ok(b.log)
            });
            let _ = tx.send(Ev::QuestData(res));
            ctx.request_repaint();
        });
    }

}

/// Small "✔ / ⚠ / 📖" mark for a step: what the other sources say. Hover for the details.
fn check_badge(ui: &mut egui::Ui, pal: &Palette, checks: &[quests::Check]) {
    use quests::Agree;
    if checks.is_empty() {
        return;
    }
    let has = |a: Agree| checks.iter().any(|c| c.agree == a);
    // quiet when all's well (a tick), words only when something's off
    let (txt, col) = if has(Agree::Differ) {
        ("⚠ sources differ", pal.amber)
    } else if has(Agree::Yes) {
        ("✔", pal.good)
    } else if has(Agree::OtherOnly) {
        ("⚒ only TAKP has this", pal.amber)
    } else {
        ("📖", pal.weak)
    };
    ui.label(RichText::new(txt).small().strong().color(col)).on_hover_text(check_text(checks));
}

fn check_text(checks: &[quests::Check]) -> String {
    use quests::Agree;
    let mut t = String::from("Cross-check: EQL wiki vs TAKP (classic EverQuest)\n");
    for c in checks {
        let icon = match c.agree {
            Agree::Yes => "✔",
            Agree::Differ => "⚠",
            Agree::WikiOnly => "📖",
            Agree::OtherOnly => "⚒",
        };
        t.push_str(&format!("\n{icon} {}: {}", c.what, c.text));
    }
    t
}


impl App {
    /// The game just wrote an /outputfile: pick it up straight away.
    fn on_output_file(&mut self, ctx: &egui::Context, name: &str) {
        let low = name.to_lowercase();
        if low.contains("inventory") {
            if !self.settings.auto_scan {
                self.feed_dim(&format!("{name} written - press Scan to read it (or turn on auto-scan in Settings)"));
                return;
            }
            if self.busy {
                self.feed_dim(&format!("{name} written - will scan when the current scan finishes"));
                return;
            }
            self.feed_dim(&format!("{name} written - scanning it"));
            if let Some(dir) = self.eq_dir() {
                self.auto_scanned = newest_inventory_time(&dir);
            }
            self.remind_storage = true;
            self.scan_clicked(ctx);
        } else if low.contains("achievement") {
            self.ach_refresh(true);
            let n: usize = self.ach.iter().map(|c| c.list.len()).sum();
            self.feed_dim(&format!("{name} written - {n} achievements read"));
            self.toast(ToastKind::Info, "🏆", "Achievements updated".into(), vec![name.to_string()]);
        } else if low.contains("faction") {
            self.fac_refresh(true);
            self.feed_dim(&format!("{name} written - factions updated"));
            self.toast(ToastKind::Info, "⚜", "Factions updated".into(), vec![name.to_string()]);
            self.refresh_checklist(false);
        }
    }

    /// After a scan: was the Dragon's Hoard / Tradeskill Depot in it? If not, say so where it's seen.
    fn storage_reminder(&mut self) {
        if !std::mem::take(&mut self.remind_storage) {
            return;
        }
        let Some(si) = self.scan_info.clone() else { return };
        let missing: Vec<&str> = [(!si.hoard).then_some("Dragon's Hoard"), (!si.depot).then_some("Tradeskill Depot")].into_iter().flatten().collect();
        if missing.is_empty() {
            self.toast(ToastKind::Info, "📦", "Inventory scanned".into(), vec!["Bags, bank, Dragon's Hoard and Tradeskill Depot all included ✔".into()]);
        } else {
            self.toast(
                ToastKind::Storage,
                "🏦",
                format!("{} not in this scan", missing.join(" & ")),
                vec![format!("Open the {} window in game, then /outputfile inventory again", missing.join(" and the ")), "so quest items stored there are counted (ignore this if it's empty)".into()],
            );
        }
    }
}

impl App {
    /// "✔ you looted it from X" - your own log as a source. Flags it when the guides name other mobs.
    fn loot_confirm(&self, ui: &mut egui::Ui, pal: &Palette, item: &str, guide_mobs: &[(String, Option<String>)]) {
        let got = self.drops.for_item(item);
        if got.is_empty() {
            return;
        }
        let names: Vec<String> = got.iter().take(3).map(|(m, n, k)| format!("{m} ({n} in {k} kills)")).collect();
        let k = |s: &str| sources::key(s).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        let agrees = guide_mobs.is_empty() || got.iter().any(|(m, _, _)| guide_mobs.iter().any(|(g, _)| k(g) == k(m)));
        let (txt, col) = if agrees { ("✔ you've looted this", pal.good) } else { ("✔ you've looted this - from other mobs than the guides say", pal.amber) };
        ui.label(RichText::new(txt).small().strong().color(col)).on_hover_text(format!("Your own log (most reliable - this is actual EQL):\n{}", names.join("\n")));
    }
}

#[cfg(test)]
mod title_tests {
    use super::*;
    #[test]
    fn titles() {
        let c = vec!["SHD".to_string(), "BRD".to_string(), "BER".to_string()];
        assert_eq!(window_title("Aylia", 44, &c, "Freeport"), "EQL Helper - Aylia - Level 44 SHD/BRD/BER - Freeport");
        assert_eq!(window_title("Aylia", 0, &[], "Freeport"), "EQL Helper - Aylia - Freeport");
        assert_eq!(window_title("", 44, &c, ""), "EQL Helper");
        assert_eq!(char_and_server(std::path::Path::new("C:/x/eqlog_Aylia_freeport.txt")), Some(("Aylia".into(), "Freeport".into())));
        assert_eq!(char_and_server(std::path::Path::new("eqlog_Bob_the_rathe.txt")), Some(("Bob".into(), "The Rathe".into())));
        assert_eq!(char_and_server(std::path::Path::new("notes.txt")), None);
    }
}

#[cfg(test)]
mod window_tests {
    use super::*;

    #[test]
    fn fit_factor_only_nudges_windows_scaling() {
        assert!((fit_factor(egui::vec2(1320.0, 780.0)) - 1.0).abs() < 0.01);
        // 1080p at 100%, maximized
        let fhd = fit_factor(egui::vec2(1920.0, 1010.0));
        assert!(fhd > 1.05 && fhd < 1.12, "{fhd}");
        // 4K at 150% (2560 x 1440 to Windows), maximized: capped, so 1.5 x 1.15 at most
        assert_eq!(fit_factor(egui::vec2(2560.0, 1390.0)), 1.15);
        // ultrawide but 1080 tall: goes by the height
        assert!((fit_factor(egui::vec2(3440.0, 1010.0)) - fhd).abs() < 0.01);
        assert_eq!(fit_factor(egui::vec2(900.0, 520.0)), 0.9);
    }

    #[test]
    fn base_scale_by_monitor() {
        let px = |w: f32, h: f32| Some(egui::vec2(w, h));
        // Windows' setting wins where it's already enough
        assert_eq!(base_scale(1.0, px(1920.0, 1080.0)), 1.0);
        assert_eq!(base_scale(1.0, px(2560.0, 1440.0)), 1.0);
        assert_eq!(base_scale(1.5, px(3840.0, 2160.0)), 1.5);
        assert_eq!(base_scale(1.25, px(1920.0, 1080.0)), 1.25);
        assert_eq!(base_scale(2.0, px(3840.0, 2160.0)), 2.0);
        // 4K left at 100%: treated like 150%
        assert_eq!(base_scale(1.0, px(3840.0, 2160.0)), 1.5);
        // portrait 4K
        assert_eq!(base_scale(1.0, px(2160.0, 3840.0)), 1.5);
        // monitor unknown: Windows' setting
        assert_eq!(base_scale(1.0, None), 1.0);
    }

    #[test]
    fn start_place_uses_saved_spot_only_if_on_screen() {
        let desk = Some((egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1920.0, 1080.0)), egui::vec2(1920.0, 1080.0)));
        // first run: about three quarters of the monitor, centred
        let (p, s, m) = start_place(None, desk);
        assert!(!m && s.x == 1440.0 && p.is_some());
        // saved and still visible
        let w = WinPlace { x: 100.0, y: 50.0, w: 1500.0, h: 900.0, max: true };
        let (p, s, m) = start_place(Some(w), desk);
        assert_eq!(p, Some(egui::pos2(100.0, 50.0)));
        assert_eq!(s, egui::vec2(1500.0, 900.0));
        assert!(m);
        // saved on a monitor that's gone: keep the size, let Windows place it
        let gone = WinPlace { x: 2500.0, y: 100.0, w: 1500.0, h: 900.0, max: false };
        assert_eq!(start_place(Some(gone), desk).0, None);
    }
}
