//! Your character, from the log and the inventory export: level, classes, race, experience, kills,
//! coin, motes & fragments, play time - and an upgrade planner for what you're wearing.

use super::*;
use std::collections::BTreeSet;

pub const CLASSES: &[(&str, &str)] = &[
    ("WAR", "Warrior"), ("CLR", "Cleric"), ("PAL", "Paladin"), ("RNG", "Ranger"), ("SHD", "Shadow Knight"), ("DRU", "Druid"),
    ("MNK", "Monk"), ("BRD", "Bard"), ("ROG", "Rogue"), ("SHM", "Shaman"), ("NEC", "Necromancer"), ("WIZ", "Wizard"),
    ("MAG", "Magician"), ("ENC", "Enchanter"), ("BST", "Beastlord"), ("BER", "Berserker"),
];

pub fn class_name(abbr: &str) -> String {
    CLASSES.iter().find(|(a, _)| a.eq_ignore_ascii_case(abbr)).map(|(_, n)| n.to_string()).unwrap_or_else(|| abbr.to_string())
}

/// Mote / fragment ranks 1-10 (EQL wiki, Mote Guide): (name, item points, spell points)
pub const MOTES: &[(&str, u32, u32)] = &[
    ("Infinitesimal", 1, 1), ("Minor", 1, 2), ("Lesser", 2, 4), ("", 4, 8), ("Major", 5, 16),
    ("Greater", 6, 32), ("Superior", 7, 64), ("Grand", 8, 128), ("Ascendant", 9, 256), ("Infinite", 10, 512),
];
pub const FRAGMENTS: &[(u32, u32)] = &[(2, 2), (3, 4), (4, 8), (6, 16), (8, 32), (11, 64), (16, 128), (22, 256), (32, 512), (45, 1024)];
/// Nominal motes to go from +N to +N+1: (count, rank needed) - EQL wiki, Mote Guide
pub const NEXT_TIER: &[(u32, usize)] = &[(1, 1), (2, 2), (2, 3), (2, 4), (4, 5), (5, 6), (9, 7), (16, 8), (29, 9), (51, 10)];

pub fn mote_rank(name: &str) -> Option<(bool, usize)> {
    let n = name.trim();
    let (frag, rest) = if let Some(r) = n.strip_prefix("Mote of ") {
        (false, r)
    } else if let Some(r) = n.strip_prefix("Fragment of ") {
        (true, r)
    } else {
        return None;
    };
    let adj = rest.strip_suffix("Potential")?.trim();
    MOTES.iter().position(|(a, _, _)| a.eq_ignore_ascii_case(adj)).map(|i| (frag, i + 1))
}

pub fn mote_label(frag: bool, rank: usize) -> String {
    let adj = MOTES[rank - 1].0;
    format!("{} of {}Potential", if frag { "Fragment" } else { "Mote" }, if adj.is_empty() { String::new() } else { format!("{adj} ") })
}

/// "5 platinum, 3 gold, 2 silver and 1 copper" -> copper
pub fn coin(s: &str) -> u64 {
    let mut total = 0u64;
    let words: Vec<&str> = s.split(|c: char| c == ',' || c.is_whitespace()).filter(|w| !w.is_empty() && *w != "and").collect();
    for w in words.windows(2) {
        if let Ok(n) = w[0].parse::<u64>() {
            total += n * match w[1].trim_end_matches(['.', '!']) {
                "platinum" => 1000,
                "gold" => 100,
                "silver" => 10,
                "copper" => 1,
                _ => 0,
            };
        }
    }
    total
}

pub fn coin_txt(c: u64) -> String {
    let p = c / 1000;
    if p >= 1 {
        format!("{p}p {}g", c % 1000 / 100)
    } else {
        format!("{}g {}s", c / 100, c % 100 / 10)
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    pub kills: u32,
    pub xp: f64,
    pub levels: u32,
    pub coin: u64,
    pub motes: [u32; 10],
    pub frags: [u32; 10],
    pub played: i64,
}

/// Potential (motes & fragments) you've looted in one zone.
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ZonePot {
    pub kills: u32,
    pub motes: [u32; 10],
    pub frags: [u32; 10],
    pub played: i64,
}

impl ZonePot {
    pub fn count(&self) -> u32 {
        self.motes.iter().sum::<u32>() + self.frags.iter().sum::<u32>()
    }
    pub fn item_pts(&self) -> u32 {
        (0..10).map(|i| self.motes[i] * MOTES[i].1 + self.frags[i] * FRAGMENTS[i].0).sum()
    }
    /// The highest rank you've seen drop here (1-10).
    pub fn top_rank(&self) -> usize {
        (0..10).rev().find(|i| self.motes[*i] + self.frags[*i] > 0).map(|i| i + 1).unwrap_or(0)
    }
}

/// One mote / fragment loot.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PotLoot {
    pub t: i64,
    pub frag: bool,
    pub rank: usize,
    pub mob: String,
    pub zone: String,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CharStats {
    /// the zone you're in now (from "You have entered")
    pub zone: String,
    /// zone -> kills, motes and fragments looted there
    pub pot_zones: BTreeMap<String, ZonePot>,
    /// the latest mote / fragment loots, oldest first
    pub pot_recent: Vec<PotLoot>,
    /// (time, what it made) from "You have successfully merged..." and collection merges, oldest first
    pub merges: Vec<(i64, String)>,
    /// every change seen in your /who: (time, level, classes, race) - which loadout you were on when
    pub whos: Vec<(i64, u32, Vec<String>, Option<String>)>,
    /// "You have gained an ability point! You now have N ability points.": (time, unspent after)
    pub aa: Vec<(i64, u32)>,
    pub name: String,
    pub level: Option<u32>,
    pub classes: Vec<String>,
    pub race: Option<String>,
    /// % into the current level, counted since the last "Welcome to level" (None = no level-up seen yet)
    pub xp_pct: f64,
    pub xp_known: bool,
    /// (time, % gained) for the last couple of hours
    pub xp_recent: Vec<(i64, f64)>,
    pub kills: u32,
    pub deaths: u32,
    pub coin: u64,
    pub motes: [u32; 10],
    pub frags: [u32; 10],
    pub void_touched: u32,
    pub played: i64,
    pub zones: BTreeSet<String>,
    /// (time, level)
    pub level_ups: Vec<(i64, u32)>,
    /// tradeskill -> highest level seen in "You have become better at X! (N)"
    pub tradeskills: BTreeMap<String, u32>,
    /// unix day (local) -> totals
    pub days: BTreeMap<i64, Day>,
    pub last_line: i64,
    pub first_line: i64,
    /// the classes you're on now: your /who, or a swap spotted since (see swapdetect)
    pub trio: Vec<String>,
    /// (when, what showed it) while `trio` is a guess newer than your last /who
    pub guess: Option<(i64, String)>,
    pub swap_cands: Vec<Vec<String>>,
    pub item_t: i64,
    /// not sure which loadout you're on (a level-up didn't fit): experience isn't counted till the next /who
    pub xp_lost: bool,
    /// experience per loadout ("SHD/BRD/BER" -> ...): each class trio levels on its own
    pub xp_by: BTreeMap<String, XpTrack>,
    /// spell (timer key) -> (rank from the numeral on its name, when last cast or memorized)
    pub spell_ranks: BTreeMap<String, (u8, i64)>,
    /// every spell name you've cast or memorized (without rank)
    pub spell_names: BTreeSet<String>,
    /// play sessions, oldest first (see session.rs)
    pub sessions: Vec<crate::session::Session>,
    /// every drop, oldest first, with what happened to it (Loot History)
    #[serde(default)]
    pub loot_log: Vec<crate::session::Loot>,
    /// Dungeon Crawls, oldest first (see crawls.rs); the last may still be running
    pub crawls: Vec<crate::crawls::Crawl>,
    /// reincarnation AA lines from the log: (time, is a class, name, rank) - see reincarnate.rs
    #[serde(default)]
    pub reinc: Vec<(i64, bool, String, u8)>,
    /// in a crawl now (entered its zone, not finished)
    pub in_crawl: bool,
    /// the Dungeon Crawler's Reincarnation Token: when this round started (0 = none going), tokens earned
    pub token_round: i64,
    pub tokens_earned: u32,
}

/// Your own correction of a loadout's experience: you typed `pct` when `cum` had been gained on it
/// and it had levelled `levels` times. A later level-up makes the log's own count right again.
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct XpFix {
    pub pct: f64,
    pub cum: f64,
    pub levels: u32,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct XpTrack {
    /// % into the level, counted from the last level-up seen
    pub pct: f64,
    /// a level-up was seen, so pct is a real count
    pub known: bool,
    pub level: Option<u32>,
    /// every % ever gained on this loadout (a fixed point for your own corrections)
    pub cum: f64,
    pub levels: u32,
    pub last_t: i64,
}

/// The % from an experience line - solo or party, with or without a bonus event:
/// "You gain experience! (2.740%)", "You gain party experience! (0.5%)",
/// "You gain experience (with a bonus)! (1.2%)", "You gain party experience (with a bonus)! (0.3%)".
/// The same lines with no (x%) are a full bar (no % to count).
pub fn xp_gain(body: &str) -> Option<f64> {
    let r = body.strip_prefix("You gain ")?;
    let r = r.strip_prefix("party ").unwrap_or(r);
    let r = r.strip_prefix("experience")?;
    let r = r.strip_prefix(" (with a bonus)").unwrap_or(r);
    let r = r.strip_prefix("! (")?;
    r.split('%').next()?.trim().parse::<f64>().ok()
}

impl CharStats {
    fn day(&mut self, t: i64) -> &mut Day {
        let d = (t + lockouts::pacific_offset(t)).div_euclid(86400);
        self.days.entry(d).or_default()
    }

    /// One log line (with its timestamp).
    pub fn feed(&mut self, t: i64, body: &str) {
        self.session_line(t, body);
        self.crawl_line(t, body);
        if body.starts_with("You have ") {
            if let Some((is_class, name, rank)) = crate::reincarnate::aa_line(body) {
                self.reinc.push((t, is_class, name, rank));
            }
        }
        // play time: count gaps under 10 minutes between lines
        if self.last_line > 0 {
            let gap = t - self.last_line;
            if (0..600).contains(&gap) {
                self.played += gap;
                self.day(t).played += gap;
                if !self.zone.is_empty() {
                    self.pot_zones.entry(self.zone.clone()).or_default().played += gap;
                }
            }
        } else {
            self.first_line = t;
        }
        self.last_line = t;
        if body.starts_with("Beginning to memorize ") || body.starts_with("You begin singing ") || body.starts_with("Your ") {
            self.swap_evidence(t, body);
        }
        if let Some(n) = body.strip_prefix("You begin casting ").or_else(|| body.strip_prefix("You begin singing ")).or_else(|| body.strip_prefix("Beginning to memorize ")) {
            let n = n.trim_end_matches('.').trim();
            if let Some((k, sp)) = crate::spelltimers::lookup(n) {
                // item clickies cast their spell with no rank: leave those out
                // ranks only go up; a lower one is the same spell from an item, which has no rank
                if sp.timer_kind() != "click" {
                    let r = crate::spelltimers::rank_in_name(n);
                    let e = self.spell_ranks.entry(k.to_string()).or_insert((r, t));
                    if r >= e.0 {
                        *e = (r, t);
                    }
                }
                if !self.spell_names.contains(&sp.name) {
                    self.spell_names.insert(sp.name.clone());
                }
            }
        }
        if let Some(p) = xp_gain(body) {
            {
                self.xp_pct += p;
                let cap = self.whos.iter().map(|w| w.1).max().unwrap_or(0);
                let mut over = false;
                if let Some(x) = self.xp_now_mut() {
                    x.pct += p;
                    x.cum += p;
                    x.last_t = t;
                    // well past 100% without a level-up (the level-up line comes just after the gain that crosses 100%) (and not at the level cap): this isn't the loadout you're on
                    over = x.known && x.pct > 130.0 && x.level.map(|l| l < cap).unwrap_or(false);
                    if over {
                        x.pct -= p;
                        x.cum -= p;
                        x.known = false;
                    }
                }
                if over {
                    self.xp_lost = true;
                }
                if self.in_crawl {
                    // only kills from zoning in up to "You have completed the Dungeon Crawl" count for the
                    // run (the ones after it, while you loot and leave, aren't part of finishing it)
                    if let Some(c) = self.crawls.last_mut().filter(|c| c.end == 0) {
                        c.kill_xp += p;
                        c.kills += 1;
                    }
                }
                // rewards waiting to be measured at the next level-up (on the loadout it landed on)
                let lo = if self.trio.is_empty() { self.classes.join("/") } else { self.trio.join("/") };
                for c in self.crawls.iter_mut().rev().take(5) {
                    if c.end > 0 && c.measured.is_none() && c.pct_before.is_some() && c.loadout == lo {
                        c.after += p;
                        c.last_gain = p;
                    }
                }
                self.xp_recent.push((t, p));
                self.day(t).xp += p;
                let cut = t - 3 * 3600;
                if self.xp_recent.first().map(|x| x.0 < cut).unwrap_or(false) {
                    self.xp_recent.retain(|x| x.0 >= cut);
                }
            }
        } else if let Some(r) = body.strip_prefix("You have gained a level! Welcome to level ") {
            if let Ok(l) = r.trim_end_matches('!').trim().parse::<u32>() {
                self.crawl_level_up(t, l);
                self.level = Some(l);
                self.level_ups.push((t, l));
                self.xp_pct = 0.0;
                // the wrong level for the loadout we think you're on: you've swapped since your
                // last /who and we can't tell to what, so stop counting until the next /who
                let cur = if self.trio.is_empty() { self.classes.join("/") } else { self.trio.join("/") };
                let cur_l = self.xp_by.get(&cur).and_then(|x| x.level);
                if cur_l.is_some() && cur_l != Some(l - 1) && cur_l != Some(l) {
                    self.xp_lost = true;
                }
                if let Some(x) = self.xp_now_mut() {
                    // what went past 100% carries into the new level
                    x.pct = if x.known && x.pct >= 100.0 { x.pct - 100.0 } else { 0.0 };
                    x.known = true;
                    x.level = Some(l);
                    x.levels += 1;
                    x.last_t = t;
                }
                self.xp_known = true;
                self.day(t).levels += 1;
            }
        } else if body.starts_with("You have slain ") {
            self.kills += 1;
            self.day(t).kills += 1;
            if !self.zone.is_empty() {
                self.pot_zones.entry(self.zone.clone()).or_default().kills += 1;
            }
        } else if body.starts_with("You have been slain by ") || body == "You died." {
            self.deaths += 1;
        } else if let Some(r) = body.strip_prefix("You receive ") {
            if r.contains(" from the corpse") || r.contains(" from ") {
                let c = coin(r.split(" from ").next().unwrap_or(""));
                self.coin += c;
                self.day(t).coin += c;
            }
        } else if let Some(r) = body.strip_prefix("You looted ") {
            if let Some(i) = r.find(" and sold it for ") {
                let c = coin(&r[i + 17..]);
                self.coin += c;
                self.day(t).coin += c;
            }
            let item = r.split(" from ").next().unwrap_or("").trim();
            let item = item.strip_prefix("a ").or_else(|| item.strip_prefix("an ")).unwrap_or(item);
            if let Some(i) = r.find(" and merged it in your collections to create ") {
                let made = r[i + 45..].trim_end_matches('.').trim();
                let made = made.strip_prefix("an ").or_else(|| made.strip_prefix("a ")).unwrap_or(made);
                self.push_merge(t, made);
            }
            if let Some((frag, rank)) = mote_rank(item) {
                let z = self.zone.clone();
                let zp = self.pot_zones.entry(z.clone()).or_default();
                if frag {
                    self.frags[rank - 1] += 1;
                    zp.frags[rank - 1] += 1;
                    self.day(t).frags[rank - 1] += 1;
                } else {
                    self.motes[rank - 1] += 1;
                    zp.motes[rank - 1] += 1;
                    self.day(t).motes[rank - 1] += 1;
                }
                let mob = r.split_once(" from ").map(|x| x.1).unwrap_or("");
                let mob = mob.split("'s corpse").next().unwrap_or("").trim().to_string();
                self.pot_recent.push(PotLoot { t, frag, rank, mob, zone: z });
                if self.pot_recent.len() > 20000 {
                    self.pot_recent.drain(..1000);
                }
            } else if item.starts_with("Void-Touched Potential") {
                self.void_touched += 1;
            }
        } else if let Some((sk, n)) = tradeskills::skill_up(body) {
            let e = self.tradeskills.entry(sk).or_insert(0);
            *e = (*e).max(n);
        } else if let Some(r) = body.strip_prefix("You have gained an ability point!") {
            let n = r.split_whitespace().find_map(|w| w.parse::<u32>().ok()).unwrap_or(0);
            self.aa.push((t, n));
        } else if let Some(made) = body.strip_prefix("You have successfully merged two items together to create a new item: ") {
            self.push_merge(t, made.trim_end_matches('.').trim());
        } else if let Some(z) = body.strip_prefix("You have entered ") {
            let (base, _) = game::split_zone(z.trim_end_matches('.'));
            let base = game::clean_zone(&base);
            let l = base.to_lowercase();
            if !base.is_empty() && !l.starts_with("an area") && !l.contains(" area") {
                self.zone = base.clone();
            }
            self.zones.insert(base);
        } else if let Some((l, cls, race)) = who_self(body, &self.name) {
            // /who: "[34 SHD/BRD/BER] Aylia (Dark Elf)  ZONE: ..." (maybe "AFK " / "LFG " in front)
            if let Some(l) = l {
                self.level = Some(l);
            }
            if !cls.is_empty() {
                self.classes = cls;
            }
            if race.is_some() {
                self.race = race.clone();
            }
            if !self.classes.is_empty() {
                let same = self.whos.last().map(|w| w.2 == self.classes && w.3 == self.race && Some(w.1) == l).unwrap_or(false);
                if !same {
                    self.whos.push((t, l.unwrap_or(0), self.classes.clone(), self.race.clone()));
                }
                // a /who settles which loadout you're on
                self.trio = self.classes.clone();
                self.guess = None;
                self.xp_lost = false;
                self.swap_cands.clear();
                if let Some(l) = l {
                    let k = self.classes.join("/");
                    let x = self.xp_by.entry(k).or_default();
                    if x.level != Some(l) {
                        if x.level.is_some() {
                            // levelled without us seeing it (another log, or a deleveling): start again
                            x.pct = 0.0;
                            x.known = false;
                        }
                        x.level = Some(l);
                    }
                }
            }
        }
    }

    /// Dungeon Crawl lines: entering one, finishing it, the reward (see crawls.rs).
    fn crawl_line(&mut self, t: i64, body: &str) {
        if let Some(z) = body.strip_prefix("You have entered ") {
            match crate::crawls::crawl_zone(z) {
                Some((zone, tier, kind)) => {
                    // back into the same one (after dying, say) carries on
                    let same = self.in_crawl && self.crawls.last().map(|c| c.zone == zone && c.tier == tier && c.kind == kind).unwrap_or(false);
                    if !same {
                        self.crawls.push(crate::crawls::Crawl { start: t, zone, tier, kind, ..Default::default() });
                        let n = self.crawls.len();
                        if n > 300 {
                            self.crawls.drain(..n - 300);
                        }
                    }
                    self.in_crawl = true;
                }
                None => {
                    // left without finishing: forget an unfinished one with nothing in it, else note when
                    // you left (so it can be joined to the run you finish it in)
                    if self.in_crawl {
                        if let Some(c) = self.crawls.last_mut() {
                            if c.end == 0 && c.kills == 0 {
                                self.crawls.pop();
                            } else if c.end == 0 {
                                c.left = t;
                            }
                        }
                    }
                    self.in_crawl = false;
                }
            }
        } else if body.starts_with("You have completed the Dungeon Crawl") || body.starts_with("You gained reward experience from the Dungeon Crawl") {
            // "You have completed the Dungeon Crawl and earned reward loot!" then "You gained reward
            // experience from the Dungeon Crawl!" - the same second; the first one ends it (a Reward
            // Chest alone doesn't: other things have those too)
            let loadout = if self.trio.is_empty() { self.classes.join("/") } else { self.trio.join("/") };
            let (pct, known, level) = match (self.xp_lost, self.xp_by.get(&loadout)) {
                (false, Some(x)) => (x.pct, x.known, x.level),
                _ => (0.0, false, self.level),
            };
            let past: Vec<crate::crawls::Crawl> = self.crawls.iter().rev().skip(1).take(100).cloned().collect();
            if let Some(c) = self.crawls.last_mut() {
                if c.end == 0 {
                    c.end = t;
                    c.pct_before = known.then_some(pct);
                    c.loadout = loadout;
                    c.level = level;
                    let (share, _) = crate::crawls::share(&past, &c.zone, &c.kind);
                    c.guess = Some(c.kill_xp * share);
                }
            }
            // (the guess isn't added to the log's own count of your level - a wrong guess would throw
            // that off; it's shown alongside instead)
            self.in_crawl = false;
        } else if let Some(r) = body.strip_prefix("You looted ") {
            // in the crawl, or from its Reward Chest just after
            let open = self.in_crawl || self.crawls.last().map(|c| c.end > 0 && t - c.end <= 5).unwrap_or(false);
            if open {
                let what = r.split(" from ").next().unwrap_or("").trim();
                let (n, item) = match what.split_once(' ') {
                    Some((n, rest)) if n.chars().all(|c| c.is_ascii_digit()) => (n.parse::<u32>().unwrap_or(1), rest),
                    _ => (1, what.strip_prefix("a ").or_else(|| what.strip_prefix("an ")).unwrap_or(what)),
                };
                if let Some(c) = self.crawls.last_mut() {
                    match mote_rank(item) {
                        Some((true, _)) => c.frags += n,
                        Some((false, _)) => c.motes += n,
                        None => c.items += 1,
                    }
                }
            }
        } else if body.starts_with("Your task 'Dungeon Crawler's Reincarnation Token' has been updated") || body.starts_with("You have been assigned the task 'Dungeon Crawler's Reincarnation Token'") {
            // counted towards the token (same second as finishing the crawl)
            if let Some(c) = self.crawls.last_mut() {
                if c.end > 0 && t - c.end <= 2 {
                    c.token = true;
                }
            }
            if body.starts_with("You have been assigned") {
                self.token_round = t;
            }
        } else if body.starts_with("You have been given: Dungeon Crawlers Reincarnation Token") || body.starts_with("You have been given: Dungeon Crawler's Reincarnation Token") {
            self.tokens_earned += 1;
            self.token_round = 0;
        } else if let Some(r) = body.strip_prefix("You have gained ") {
            // "You have gained 2 ability point(s)!" in the same second as the reward
            if let Some(n) = r.split(' ').next().and_then(|n| n.parse::<u32>().ok()) {
                if r.contains("ability point") {
                    if let Some(c) = self.crawls.last_mut() {
                        if c.end > 0 && t - c.end <= 1 {
                            c.aa += n;
                        }
                    }
                }
            }
        }
    }

    /// A level-up: either the reward's own (same second) or the next one, which measures it.
    fn crawl_level_up(&mut self, t: i64, l: u32) {
        let loadout = if self.trio.is_empty() { self.classes.join("/") } else { self.trio.join("/") };
        for c in self.crawls.iter_mut().rev().take(5) {
            if c.end == 0 || c.measured.is_some() || c.pct_before.is_none() {
                continue;
            }
            if t - c.end <= 1 && c.after == 0.0 {
                c.levels += 1;
                continue;
            }
            // another loadout levelling: keep waiting
            if c.loadout != loadout {
                continue;
            }
            // the next level-up on the same loadout, right after the reward's own
            let expect = c.level.map(|x| x + c.levels + 1);
            if expect == Some(l) && !self.xp_lost {
                let before = c.pct_before.unwrap_or(0.0);
                let reward = (c.levels as f64 * 100.0 - before) + (100.0 - c.after + c.last_gain / 2.0);
                c.measured = (reward > 0.0 && reward < 1000.0).then_some(reward);
            }
            // either way it can't be measured any more
            if c.measured.is_none() {
                c.pct_before = None;
            }
        }
    }

    /// The experience record for the loadout you're on (None before any /who).
    fn xp_now_mut(&mut self) -> Option<&mut XpTrack> {
        if self.xp_lost {
            return None;
        }
        let k = if self.trio.is_empty() { self.classes.join("/") } else { self.trio.join("/") };
        if k.is_empty() {
            return None;
        }
        Some(self.xp_by.entry(k).or_default())
    }

    /// Spells that give away a loadout swap (memorizing, singing): see swapdetect.
    fn swap_evidence(&mut self, t: i64, body: &str) {
        if body.starts_with("Your ") && (body.ends_with(" shimmers briefly.") || body.contains("(Exaltation)")) {
            self.item_t = t;
            return;
        }
        let Some(spell) = crate::swapdetect::evidence(body) else { return };
        let cur = if self.trio.is_empty() { self.classes.clone() } else { self.trio.clone() };
        let trios = crate::swapdetect::known_trios(self);
        let mut cands = std::mem::take(&mut self.swap_cands);
        let to = crate::swapdetect::narrow(&cur, &mut cands, &trios, spell);
        self.swap_cands = cands;
        if let Some(to) = to {
            let how = if body.starts_with("Beginning to memorize") { "memorized" } else { "sang" };
            self.guess = Some((t, format!("{how} {spell}, which {} can't have", cur.join("/"))));
            self.trio = to;
            self.xp_lost = false;
        }
    }

    /// Who you were (level, classes, race) at time t, from your last /who before it.
    pub fn who_at(&self, t: i64) -> Option<&(i64, u32, Vec<String>, Option<String>)> {
        self.whos.iter().rev().find(|w| w.0 <= t)
    }

    fn push_merge(&mut self, t: i64, made: &str) {
        self.merges.push((t, made.to_string()));
        if self.merges.len() > 600 {
            self.merges.drain(..100);
        }
    }

    /// % per hour over the last hour of play (None if under ~5 minutes of data)
    pub fn xp_per_hour(&self, now: i64) -> Option<f64> {
        let recent: Vec<&(i64, f64)> = self.xp_recent.iter().filter(|x| now - x.0 < 3600).collect();
        let first = recent.first()?.0;
        let span = (now.min(self.last_line.max(first)) - first).max(1) as f64;
        if span < 300.0 {
            return None;
        }
        Some(recent.iter().map(|x| x.1).sum::<f64>() * 3600.0 / span)
    }
}

/// Read a whole log for one character in one go (the app uses from_log_cached).
#[cfg(test)]
pub fn from_log(paths: &[PathBuf], name: &str) -> CharStats {
    let mut s = CharStats { name: name.to_string(), ..Default::default() };
    for path in paths {
        let Some(text) = crate::logarchive::read_log(path) else { continue };
        feed_text(&mut s, &text);
    }
    s
}

fn feed_text(s: &mut CharStats, text: &str) {
    for line in text.lines() {
        let Some(t) = lockouts::log_time(line) else { continue };
        let body = line.split_once("] ").map(|x| x.1).unwrap_or("");
        s.feed(t, body);
    }
}

/// What's been read already, so the next start only reads what's new.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct ReadCache {
    v: u32,
    name: String,
    /// (file, its size when read) in order; the last one may have grown since
    files: Vec<(String, u64)>,
    /// bytes of the last file already read (always at a line end)
    done: u64,
    stats: CharStats,
}

const CACHE_V: u32 = 13;

/// Like from_log, but remembers where it got to: archives are read once, and of the live
/// log only the part written since last time. Anything unexpected (a file changed, shrank,
/// or a new archive appeared) and it reads everything again.
pub fn from_log_cached(paths: &[PathBuf], name: &str, cache: &Path) -> CharStats {
    let size = |p: &PathBuf| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let now: Vec<(String, u64)> = paths.iter().map(|p| (p.display().to_string(), size(p))).collect();
    let old: Option<ReadCache> = std::fs::read(cache).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let mut resumed = None;
    if let Some(c) = old {
        let n = c.files.len();
        let same_start = c.v == CACHE_V
            && c.name == name
            && n > 0
            && n <= now.len()
            && c.files[..n - 1] == now[..n - 1]
            && c.files[n - 1].0 == now[n - 1].0
            && now[n - 1].1 >= c.done
            && !c.files[n - 1].0.ends_with(".archiving");
        if same_start {
            resumed = Some((c.stats, n - 1, c.done));
        }
    }
    let (mut s, mut from_file, mut offset) = resumed.unwrap_or((CharStats { name: name.to_string(), ..Default::default() }, 0, 0));
    let mut done = 0u64;
    for (i, path) in paths.iter().enumerate().skip(from_file) {
        let gz = path.extension().map(|e| e == "gz").unwrap_or(false);
        let text = if gz || offset == 0 {
            crate::logarchive::read_log(path)
        } else {
            std::fs::read(path).ok().map(|b| String::from_utf8_lossy(b.get(offset as usize..).unwrap_or(&[])).replace('\0', ""))
        };
        let Some(text) = text else {
            offset = 0;
            continue;
        };
        // stop at the last whole line, so a half-written line is read next time
        let whole = if gz { text.len() } else { text.rfind('\n').map(|i| i + 1).unwrap_or(0) };
        feed_text(&mut s, &text[..whole]);
        done = if gz { size(path) } else { offset + whole as u64 };
        from_file = i;
        offset = 0;
    }
    let files: Vec<(String, u64)> = now.into_iter().take(from_file + 1).collect();
    let c = ReadCache { v: CACHE_V, name: name.to_string(), files, done, stats: s.clone() };
    if let Ok(b) = serde_json::to_vec(&c) {
        let tmp = cache.with_extension("tmp");
        if std::fs::write(&tmp, b).is_ok() {
            let _ = std::fs::rename(&tmp, cache);
        }
    }
    s
}

const SLOTS: &[&str] = &[
    "Charm", "Ear", "Head", "Face", "Neck", "Shoulders", "Arms", "Back", "Wrist", "Range", "Hands", "Primary", "Secondary", "Fingers", "Chest", "Legs", "Feet", "Waist", "PowerSource", "Ammo",
];

pub fn tier_of(name: &str) -> (String, u32) {
    match name.rsplit_once(" +") {
        Some((b, n)) if n.chars().all(|c| c.is_ascii_digit()) => (b.to_string(), n.parse().unwrap_or(0)),
        _ => (name.to_string(), 0),
    }
}

impl App {
    /// Load (in the background) the stats for the character whose log we follow.
    pub(crate) fn char_refresh(&mut self, ctx: &egui::Context) {
        let Some(path) = self.char_log_path() else { return };
        self.char_file = crate::char_and_server(&path);
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let name = name.strip_prefix("eqlog_").unwrap_or(&name).split('_').next().unwrap_or("").to_string();
        if name.is_empty() {
            return;
        }
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        self.char_loading = true;
        // archived logs first (oldest first), then the live one
        let mut paths = logarchive::archives_for(&path);
        let moving = PathBuf::from(format!("{}.archiving", path.display()));
        if moving.exists() {
            paths.push(moving);
        }
        paths.push(path.clone());
        std::thread::spawn(move || {
            let s = from_log_cached(&paths, &name, &app_dir().join("eql_char_read.json"));
            let _ = tx.send(Ev::CharStats(Box::new(s)));
            ctx.request_repaint();
        });
    }

    fn char_log_path(&self) -> Option<PathBuf> {
        let mut logs = self.all_logs();
        let want = self.settings.character.to_lowercase();
        logs.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        logs.reverse();
        logs.iter().find(|p| !want.is_empty() && p.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with(&format!("eqlog_{want}_"))).unwrap_or(false)).or(logs.first()).cloned()
    }

    /// Live line from the log we're watching.
    pub(crate) fn char_line(&mut self, line: &str) {
        let Some(t) = lockouts::log_time(line) else { return };
        let body = line.split_once("] ").map(|x| x.1).unwrap_or("");
        let before = self.chr.level;
        let guess_before = self.chr.guess.as_ref().map(|g| g.0);
        Arc::make_mut(&mut self.chr).feed(t, body);
        if let Some((gt, why)) = self.chr.guess.clone() {
            if Some(gt) != guess_before {
                self.feed_dim(&format!("🔁 Looks like you swapped to {} (you {why}) - /who to confirm", self.chr.trio.join("/")));
            }
        }
        if let Some(z) = body.strip_prefix("You have entered ") {
            self.zone_mode = lockouts::entered_mode(z, t, &self.lockouts.instances);
        }
        self.turnin_line(t, body);
        if achievements_line(body) {
            self.ach_line(body, t);
        }
        if let Some(made) = body.strip_prefix("You have fashioned the items together to create something new: ") {
            self.last_made = Some(made.trim_end_matches('.').trim().to_string());
        }
        if body.starts_with("You can no longer advance your skill") {
            if let Some(m) = self.last_made.clone() {
                // the level you're at for that recipe's skill is at or above its real (EQL) trivial
                if let Some(r) = tradeskills::data().recipes.iter().find(|r| r.makes.eq_ignore_ascii_case(&m) || r.name.eq_ignore_ascii_case(&m)) {
                    let lvl = self.ts_level(&r.skill);
                    let e = self.settings.ts_learned.entry(r.name.clone()).or_insert(lvl);
                    *e = (*e).min(lvl.max(1));
                    self.save_settings();
                    self.feed_dim(&format!("{} is trivial for you now ({} {lvl})", r.name, r.skill));
                }
            }
        }
        if let Some((sk, n)) = tradeskills::skill_up(body) {
            if n > self.settings.ts_levels.get(&sk).copied().unwrap_or(0) {
                self.settings.ts_levels.insert(sk.clone(), n);
                self.save_settings();
            }
            self.feed_dim(&format!("{sk} is now {n}"));
        }
        if self.chr.level != before && before.is_some() {
            if let Some(l) = self.chr.level {
                self.toast(ToastKind::Info, "⭐", format!("Level {l}!"), vec![self.level_unlocks(l)]);
            }
        }
    }

    /// What reaching a level means for your quests.
    fn level_unlocks(&self, l: u32) -> String {
        let new: Vec<String> = self.qdata.quests.iter().filter(|q| q.min_level == Some(l)).map(|q| q.name.clone()).collect();
        if new.is_empty() {
            "Keep going!".into()
        } else {
            format!("Now high enough for: {}", new.join(", "))
        }
    }

    /// Your class names (full), from /who.
    pub(crate) fn my_classes(&self) -> Vec<String> {
        self.chr.classes.iter().map(|c| class_name(c)).collect()
    }

    /// Is this quest for one of your classes (or anyone)?
    pub(crate) fn quest_for_me(&self, q: &quests::Quest) -> Option<bool> {
        let mine = self.my_classes();
        if mine.is_empty() {
            return None;
        }
        if q.kind == "ring" || q.kind == "access" || q.class.starts_with("All") || q.class.is_empty() {
            return Some(true);
        }
        // "Bard/Rogue": for either
        Some(q.class.split('/').any(|qc| mine.iter().any(|c| c.eq_ignore_ascii_case(qc.trim()))))
    }

    /// Equipped items (from the inventory export): (slot, name, character)
    fn equipped(&self) -> Vec<(String, String, String)> {
        self.inv_raw
            .iter()
            .filter(|(_, _, loc, _)| SLOTS.iter().any(|s| loc == s))
            .map(|(n, _, loc, who)| (loc.clone(), n.clone(), who.clone()))
            .collect()
    }

    /// Experience on a loadout ("SHD/BRD/BER"): (% into level, a real count?, level), with your own
    /// correction applied - what you typed, plus everything gained on that loadout since.
    pub(crate) fn xp_of(&self, key: &str) -> (f64, bool, Option<u32>) {
        let Some(x) = self.chr.xp_by.get(key) else { return (self.chr.xp_pct, self.chr.xp_known, self.chr.level) };
        if let Some(f) = self.settings.xp_fix.get(key) {
            if f.levels == x.levels && x.cum + 1e-9 >= f.cum {
                return ((f.pct + x.cum - f.cum).max(0.0), true, x.level);
            }
        }
        (x.pct, x.known, x.level)
    }

    /// Experience on the loadout you're on now.
    pub(crate) fn xp_now(&self) -> (f64, bool, Option<u32>) {
        let k = self.cur_classes().join("/");
        let (p, known, l) = self.xp_of(&k);
        (p, known, l.or(self.chr.level))
    }

    /// Set a loadout's experience to what the game shows.
    pub(crate) fn fix_xp(&mut self, key: &str, pct: f64) {
        let x = self.chr.xp_by.get(key).cloned().unwrap_or_default();
        self.settings.xp_fix.insert(key.to_string(), XpFix { pct, cum: x.cum, levels: x.levels });
        self.save_settings();
    }

    fn ui_xp_edit(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let Some((key, mut v)) = self.xp_edit.clone() else { return };
        let mut done = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{key} is at")).small());
            ui.add(egui::DragValue::new(&mut v).range(0.0..=100.0).speed(0.1).max_decimals(3).suffix(" %"));
            if ui.button("Save").clicked() {
                self.fix_xp(&key, v);
                done = true;
            }
            if self.settings.xp_fix.contains_key(&key) && ui.small_button("go back to the log's count").clicked() {
                self.settings.xp_fix.remove(&key);
                self.save_settings();
                done = true;
            }
            if ui.small_button("Cancel").clicked() {
                done = true;
            }
            ui.label(RichText::new("(the % on your experience bar in game)").small().color(pal.weak));
        });
        self.xp_edit = if done { None } else { Some((key, v)) };
    }

    pub(crate) fn ui_character(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let now = history::now_secs();
        let c = Arc::clone(&self.chr);
        egui::ScrollArea::vertical().id_salt("char").auto_shrink([false, false]).show(ui, |ui| {
            self.swap_note(ui, &pal);
            // ---------------- who you are
            ui.horizontal_wrapped(|ui| {
                crate::heraldry::label(ui, RichText::new(format!("👤 {}", if c.name.is_empty() { "Character".into() } else { c.name.clone() })).size(22.0).strong().color(pal.reward));
                match c.level {
                    Some(l) => {
                        ui.label(RichText::new(format!("Level {l}")).size(18.0).strong());
                    }
                    None => {
                        ui.label(RichText::new("level unknown - type /who in game").color(pal.amber));
                    }
                }
                if !c.classes.is_empty() {
                    for cl in &c.classes {
                        let n = class_name(cl);
                        ui.label(RichText::new(format!("{} {n}", icons::class(&n))).strong().color(class_color(&n, &pal, self.settings.night_mode)));
                    }
                } else {
                    ui.label(RichText::new("classes unknown - type /who").small().color(pal.weak));
                }
                if let Some(r) = &c.race {
                    ui.label(RichText::new(format!("({r})")).color(pal.weak));
                }
                if self.char_loading {
                    ui.spinner();
                }
                if ui.small_button("⟳ re-read log").clicked() {
                    let ctx = ui.ctx().clone();
                    self.char_refresh(&ctx);
                }
            });
            ui.label(RichText::new("From your log (/who gives level and classes) and your last inventory export.").small().color(pal.weak));
            ui.add_space(6.0);

            // ---------------- experience
            let (pct, known, lvl) = self.xp_now();
            let pct = pct.min(100.0);
            let key = self.cur_classes().join("/");
            Self::card(ui, &pal, "⭐ Experience", pal.amber, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if known {
                        ui.add(egui::ProgressBar::new((pct / 100.0) as f32).text(format!("{pct:.1}% into level {}", lvl.unwrap_or(0))).desired_width(ui.available_width().min(460.0)));
                    } else {
                        ui.label(RichText::new(format!("At least {pct:.1}% into this level (no level-up on this loadout in the log yet to count from)")).small());
                    }
                    if !key.is_empty() && self.xp_edit.as_ref().map(|e| e.0 != key).unwrap_or(true) {
                        if ui.small_button("✏ correct").on_hover_text("Not what the game shows? Type in the % from your experience bar (hover it in game). Experience you gain from now on is added to that.").clicked() {
                            self.xp_edit = Some((key.clone(), pct));
                        }
                    }
                });
                if !key.is_empty() {
                    ui.label(RichText::new(format!("On {key}{}", if self.settings.xp_fix.contains_key(&key) { " · corrected by you" } else { "" })).small().color(pal.weak));
                }
                self.ui_xp_edit(ui, &pal);
                // the other loadouts: each levels on its own
                let others: Vec<(String, (f64, bool, Option<u32>))> = self.chr.xp_by.keys().filter(|k| **k != key).map(|k| (k.clone(), self.xp_of(k))).collect();
                if !others.is_empty() {
                    ui.add_space(4.0);
                    ui.label(RichText::new("Your other loadouts:").small().strong());
                    for (k, (p, kn, l)) in others {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&k).small().color(pal.violet));
                            let pct_txt = if kn && p < 100.0 { format!("{p:.1}%") } else { "% not known - ✏ to set it".to_string() };
                            ui.label(RichText::new(format!("level {} · {pct_txt}", l.map(|l| l.to_string()).unwrap_or("?".into()))).small());
                            if self.xp_edit.as_ref().map(|e| e.0 != k).unwrap_or(true) && ui.small_button("✏").on_hover_text("Correct this loadout's %").clicked() {
                                self.xp_edit = Some((k.clone(), p.min(100.0)));
                            }
                        });
                    }
                }
                match c.xp_per_hour(now) {
                    Some(h) => {
                        let left = (100.0 - pct).max(0.0);
                        let eta = if h > 0.0 { (left / h * 3600.0) as i64 } else { 0 };
                        ui.label(format!("{h:.1}% per hour over the last hour · next level in about {}", lockouts::dur(eta)));
                    }
                    None => {
                        ui.label(RichText::new("Experience per hour shows after a few minutes of killing.").small().color(pal.weak));
                    }
                }
                if let Some(last) = c.level_ups.last() {
                    ui.label(RichText::new(format!("Last level-up {} (level {})", ago(last.0), last.1)).small().color(pal.weak));
                }
                // time per level for the last few
                let lu = &c.level_ups;
                if lu.len() >= 2 {
                    let v: Vec<String> = lu.windows(2).rev().take(5).map(|w| format!("{}: {}", w[1].1, lockouts::dur(w[1].0 - w[0].0))).collect();
                    ui.label(RichText::new(format!("Time per level (real time): {}", v.join(" · "))).small().color(pal.weak));
                }
            });
            ui.add_space(6.0);

            // ---------------- AA
            if !c.aa.is_empty() {
                Self::card(ui, &pal, "🌟 AA Points", pal.reward, |ui| {
                    let today_n = c.aa.iter().filter(|a| (a.0 + lockouts::pacific_offset(a.0)).div_euclid(86400) == (now + lockouts::pacific_offset(now)).div_euclid(86400)).count();
                    let week_n = c.aa.iter().filter(|a| now - a.0 < 7 * 86400).count();
                    let last = c.aa.last().unwrap();
                    ui.label(RichText::new(format!("{} unspent (as of your last point, {})", last.1, ago(last.0))).strong());
                    ui.label(format!("Earned today: {today_n} · last 7 days: {week_n} · in this log: {}", c.aa.len()));
                    // time per point over the last few, counting only time you were playing
                    let recent: Vec<&(i64, u32)> = c.aa.iter().rev().take(6).collect();
                    if recent.len() >= 2 {
                        let gaps: Vec<i64> = recent.windows(2).map(|w| w[0].0 - w[1].0).filter(|g| *g < 3 * 3600).collect();
                        if !gaps.is_empty() {
                            let avg = gaps.iter().sum::<i64>() / gaps.len() as i64;
                            let next = (last.0 + avg - now).max(0);
                            ui.label(format!("About {} per point lately{}", lockouts::dur(avg), if now - last.0 < 3 * 3600 { format!(" - next in roughly {}", lockouts::dur(next)) } else { String::new() }));
                        }
                    }
                    ui.label(RichText::new("From \"You have gained an ability point\" in your log. The log doesn't say when you spend them, so 'unspent' is from your last point.").small().color(pal.weak));
                });
                ui.add_space(6.0);
            }

            // ---------------- today / totals
            let today = c.days.get(&(now + lockouts::pacific_offset(now)).div_euclid(86400)).cloned().unwrap_or_default();
            Self::card(ui, &pal, "📊 Today and overall", pal.teal, |ui| {
                egui::Grid::new("char_totals").striped(true).show(ui, |ui| {
                    ui.label("");
                    ui.label(RichText::new("Today").strong());
                    ui.label(RichText::new("In this log").strong());
                    ui.end_row();
                    crate::heraldry::label(ui, "⏱ Played");
                    ui.label(lockouts::dur(today.played));
                    ui.label(lockouts::dur(c.played));
                    ui.end_row();
                    crate::heraldry::label(ui, "⚔ Kills");
                    ui.label(today.kills.to_string());
                    ui.label(c.kills.to_string());
                    ui.end_row();
                    crate::heraldry::label(ui, "⭐ Levels");
                    ui.label(today.levels.to_string());
                    ui.label(c.level_ups.len().to_string());
                    ui.end_row();
                    crate::heraldry::label(ui, "💰 Coin (loot + auto-sell)");
                    ui.label(coin_txt(today.coin));
                    ui.label(coin_txt(c.coin));
                    ui.end_row();
                    crate::heraldry::label(ui, "💀 Deaths");
                    ui.label("");
                    ui.label(c.deaths.to_string());
                    ui.end_row();
                    crate::heraldry::label(ui, "🗺 Zones visited");
                    ui.label("");
                    ui.label(c.zones.len().to_string());
                    ui.end_row();
                });
                if c.first_line > 0 {
                    ui.label(RichText::new(format!("This log starts {}", ago(c.first_line))).small().color(pal.weak));
                }
            });
            ui.add_space(6.0);

            // ---------------- motes & fragments
            Self::card(ui, &pal, "✨ Motes & Fragments of Potential (looted)", pal.violet, |ui| {
                self.help_q(ui, "Motes", "Motes and Fragments of Potential are EQL's item-upgrade currency - click for more");
                ui.label(RichText::new("Counted from your loot lines - motes go straight to your currency tab, so what you've spent on upgrades isn't in the log.").small().color(pal.weak));
                egui::Grid::new("motes").striped(true).show(ui, |ui| {
                    ui.label(RichText::new("Rank").strong());
                    ui.label(RichText::new("Mote").strong());
                    ui.label(RichText::new("Fragment").strong());
                    ui.label(RichText::new("Today").strong());
                    ui.label(RichText::new("Item tier limit").strong());
                    ui.end_row();
                    for r in 1..=10 {
                        if c.motes[r - 1] + c.frags[r - 1] == 0 && r > 4 {
                            continue;
                        }
                        ui.label(r.to_string());
                        ui.label(RichText::new(format!("{} × {}", c.motes[r - 1], mote_label(false, r))).color(if c.motes[r - 1] > 0 { pal.item } else { pal.weak }));
                        ui.label(RichText::new(format!("{}", c.frags[r - 1])).color(if c.frags[r - 1] > 0 { pal.item } else { pal.weak }));
                        ui.label(format!("{}", today.motes[r - 1] + today.frags[r - 1]));
                        ui.label(RichText::new(format!("up to +{}", r - 1)).small().color(pal.weak));
                        ui.end_row();
                    }
                });
                let item_pts: u32 = (0..10).map(|i| c.motes[i] * MOTES[i].1 + c.frags[i] * FRAGMENTS[i].0).sum();
                let spell_pts: u32 = (0..10).map(|i| c.motes[i] * MOTES[i].2 + c.frags[i] * FRAGMENTS[i].1).sum();
                ui.label(format!("Worth about {item_pts} item points, or {spell_pts} spell points."));
                let vt = self.inv_raw.iter().filter(|r| r.0 == "Void-Touched Potential").map(|r| r.1).sum::<u32>();
                ui.label(RichText::new(format!("Void-Touched Potential held: {vt} of 3 (from your last inventory export) - up to 3 a week from raids, resets Tuesday 8 AM Pacific")).small());
                ui.label(RichText::new("Tip (EQL wiki): only condense Minor and Lesser motes - those double in value; higher ranks lose value when condensed.").small().color(pal.weak));
            });
            ui.add_space(6.0);

            // ---------------- gear & upgrades
            let eq = self.equipped();
            Self::card(ui, &pal, "🛡 What you're wearing - next upgrade", pal.item, |ui| {
                if eq.is_empty() {
                    ui.label(RichText::new("Scan your inventory (/outputfile inventory) to see your gear here.").color(pal.weak));
                    return;
                }
                let me = c.name.to_lowercase();
                egui::Grid::new("gear").striped(true).show(ui, |ui| {
                    ui.label(RichText::new("Slot").strong());
                    ui.label(RichText::new("Item").strong());
                    ui.label(RichText::new("To next tier (nominal)").strong());
                    ui.label(RichText::new("Spare copies to merge").strong());
                    ui.end_row();
                    for (slot, name, who) in eq.iter().filter(|e| me.is_empty() || e.2.to_lowercase() == me) {
                        let (base, tier) = tier_of(name);
                        ui.label(RichText::new(slot).small().color(pal.weak));
                        ui.horizontal(|ui| {
                            self.item_icon(ui, &base, 18.0);
                            self.ent(ui, &base, sources::Ent::Item, RichText::new(name).color(pal.item));
                        });
                        if (tier as usize) < NEXT_TIER.len() {
                            let (n, rank) = NEXT_TIER[tier as usize];
                            ui.label(RichText::new(format!("+{} -> +{}: {n} × rank-{rank} ({})", tier, tier + 1, mote_label(false, rank))).small());
                        } else {
                            ui.label(RichText::new("max").small());
                        }
                        let spares: u32 = self.inv_raw.iter().filter(|r| tier_of(&r.0).0 == base && !SLOTS.iter().any(|s| r.2 == *s) && r.3 == *who).map(|r| r.1).sum();
                        ui.label(if spares > 0 { RichText::new(format!("{spares} in bags/bank")).color(pal.good).strong() } else { RichText::new("-").color(pal.weak) });
                        ui.end_row();
                    }
                });
                ui.label(RichText::new("Merging duplicates also adds upgrade points. Mote counts are the EQL wiki's nominal amounts.").small().color(pal.weak));
            });
        });
    }
}

fn achievements_line(body: &str) -> bool {
    crate::achievements::completed_line(body).is_some()
}

/// Your own line in a /who: (level, class trio, race). Handles "AFK [..]", "LFG [..]",
/// "<LINKDEAD>[..]" and anonymous ("[ANONYMOUS] Aylia" gives nothing but the name).
pub fn who_self(body: &str, name: &str) -> Option<(Option<u32>, Vec<String>, Option<String>)> {
    if name.is_empty() || !body.contains("ZONE:") && !body.contains(&format!("] {name} (")) {
        return None;
    }
    let mark = format!("] {name}");
    let j = body.find(&mark)?;
    let after = &body[j + mark.len()..];
    if !(after.is_empty() || after.starts_with(' ')) {
        return None; // "Aylias", someone else
    }
    let i = body[..j].rfind('[')?;
    // only short tags like AFK / LFG / <LINKDEAD> may come before the bracket
    if body[..i].trim().len() > 12 {
        return None;
    }
    let inside = &body[i + 1..j];
    let mut it = inside.splitn(2, ' ');
    let (l, cls) = match (it.next(), it.next()) {
        (Some(l), Some(c)) => (l.parse::<u32>().ok(), c.split('/').map(|c| c.trim().to_string()).filter(|c| c.len() == 3).collect()),
        _ => (None, vec![]),
    };
    let race = after.trim_start().strip_prefix('(').and_then(|r| r.split(')').next()).map(|s| s.to_string());
    Some((l, cls, race))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_read_matches_full_read() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("eqlchr_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let arch = dir.join("eqlog_Aylia_x_old.txt");
        let live = dir.join("eqlog_Aylia_x.txt");
        let cache = dir.join("read.json");
        std::fs::write(&arch, "[Mon Dec 14 18:00:00 2026] Welcome to level 40!\n[Mon Dec 14 18:00:05 2026] You have slain a bat!\n").unwrap();
        std::fs::write(&live, "[Mon Dec 14 19:00:00 2026] You have slain a rat!\n[Mon Dec 14 19:00:01 2026] You have sla").unwrap();
        let paths = vec![arch.clone(), live.clone()];
        let a = from_log_cached(&paths, "Aylia", &cache);
        assert_eq!(a.kills, 2);
        // the half line finishes and more is written
        std::fs::OpenOptions::new().append(true).open(&live).unwrap().write_all(b"in a snake!\n[Mon Dec 14 19:00:09 2026] You have slain a cat!\n").unwrap();
        let b = from_log_cached(&paths, "Aylia", &cache);
        let full = from_log(&paths, "Aylia");
        assert_eq!(b.kills, 4);
        assert_eq!(full.kills, 4);
        assert_eq!(b.level, full.level);
        // the live log emptied by an archive -> new archive in the list -> reads everything again
        let arch2 = dir.join("eqlog_Aylia_x_new.txt");
        std::fs::copy(&live, &arch2).unwrap();
        std::fs::write(&live, "").unwrap();
        let c = from_log_cached(&[arch.clone(), arch2, live.clone()], "Aylia", &cache);
        assert_eq!(c.kills, 4);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn crawl_kills_stop_at_completion() {
        let mut c = CharStats::default();
        c.feed(100, "You have entered The Ruins of Sebilis 1 (Awakened).");
        c.feed(110, "You gain experience! (1.5%)");
        c.feed(120, "You gain party experience! (2.0%)");
        c.feed(130, "You gain experience (with a bonus)! (1.0%)");
        c.feed(200, "You have completed the Dungeon Crawl and earned reward loot!");
        c.feed(200, "You gained reward experience from the Dungeon Crawl!");
        // killing stragglers on the way out doesn't count towards finishing it
        c.feed(210, "You gain experience! (1.5%)");
        let cr = c.crawls.last().unwrap();
        assert_eq!(cr.kills, 3);
        assert!((cr.kill_xp - 4.5).abs() < 0.01, "{}", cr.kill_xp);
        assert_eq!(cr.end, 200);
    }

    #[test]
    fn crawl_left_and_back() {
        let mut c = CharStats::default();
        c.feed(100, "You have entered The Ruins of Sebilis 1 (Awakened).");
        c.feed(110, "You gain experience! (1.5%)");
        c.feed(160, "You have entered Firiona Vie.");
        c.feed(400, "You have entered The Ruins of Sebilis 1 (Awakened).");
        c.feed(410, "You gain experience! (2.0%)");
        c.feed(500, "You have completed the Dungeon Crawl and earned reward loot!");
        assert_eq!(c.crawls.len(), 2);
        assert_eq!((c.crawls[0].end, c.crawls[0].left), (0, 160));
        assert_eq!((c.crawls[1].start, c.crawls[1].end, c.crawls[1].kills), (400, 500, 1));
        // joined: one run of 2 kills, 60 s + 100 s inside
        let j = crate::crawls::effective(&c.crawls, &[100], &[]);
        assert_eq!(j.len(), 1);
        assert_eq!((j[0].kills, j[0].secs()), (2, 160));
    }

    #[test]
    fn parsing() {
        assert_eq!(mote_rank("Mote of Minor Potential"), Some((false, 2)));
        assert_eq!(mote_rank("Mote of Potential"), Some((false, 4)));
        assert_eq!(mote_rank("Fragment of Grand Potential"), Some((true, 8)));
        assert_eq!(mote_rank("Bone Fragment"), None);
        assert_eq!(mote_label(false, 4), "Mote of Potential");
        assert_eq!(coin("5 platinum, 3 gold, 2 silver and 1 copper"), 5321);
        assert_eq!(coin("12 silver and 7 copper"), 127);
        let mut s = CharStats { name: "Aylia".into(), ..Default::default() };
        s.feed(100, "[34 SHD/BRD/BER] Aylia (Dark Elf)  ZONE: The Oasis of Marr 1 (oasis)  ");
        assert_eq!(s.level, Some(34));
        assert_eq!(s.classes, vec!["SHD", "BRD", "BER"]);
        let mut w = CharStats { name: "Aylia".into(), ..Default::default() };
        w.feed(110, "AFK [35 MNK/BRD/BER] Aylia (Dark Elf)  ZONE: Chardok (chardok)  ");
        assert_eq!(w.level, Some(35));
        assert_eq!(w.classes, vec!["MNK", "BRD", "BER"]);
        w.feed(120, "[ANONYMOUS] Aylia  ZONE: Chardok (chardok)  ");
        assert_eq!(w.level, Some(35));
        w.feed(130, "[40 WAR/RNG/DRU] Aylias (Iksar)  ZONE: Chardok (chardok)  ");
        assert_eq!(w.level, Some(35));
        assert_eq!(s.race.as_deref(), Some("Dark Elf"));
        assert_eq!(xp_gain("You gain party experience! (0.5%)"), Some(0.5));
        assert_eq!(xp_gain("You gain experience (with a bonus)! (1.25%)"), Some(1.25));
        assert_eq!(xp_gain("You gain party experience (with a bonus)! (0.337%)"), Some(0.337));
        assert_eq!(xp_gain("You gain experience!"), None);
        s.feed(110, "You gain experience! (1.5%)");
        s.feed(120, "You have gained a level! Welcome to level 35!");
        s.feed(130, "You gain experience! (2.25%)");
        assert_eq!(s.level, Some(35));
        assert!((s.xp_pct - 2.25).abs() < 1e-9);
        s.feed(140, "You looted a Mote of Minor Potential from a goblin's corpse and stored it in your currency");
        s.feed(150, "You receive 3 platinum, 2 gold from the corpse.");
        s.feed(160, "You looted a Fine Steel Spear +2 from a kly believer's corpse and sold it for 1 platinum, 2 gold, 3 silver and 4 copper.");
        assert_eq!(s.motes[1], 1);
        assert_eq!(s.coin, 3200 + 1234);
        assert_eq!(s.played, 60);
        assert_eq!(tier_of("Umbral Platemail Helm +5"), ("Umbral Platemail Helm".into(), 5));
        assert_eq!(class_name("SHD"), "Shadow Knight");
    }
}

#[cfg(test)]
mod xp_live {
    #[test]
    #[ignore]
    fn xp_per_loadout_real_log() {
        let dir = std::path::PathBuf::from("/mnt/user-data/uploads/Everquest Legends/Logs");
        let paths = vec![dir.join("archive/eqlog_Aylia_freeport_2026-08-10_to_2026-12-15.txt.gz"), dir.join("eqlog_Aylia_freeport.txt")];
        let s = super::from_log(&paths, "Aylia");
        for (k, x) in &s.xp_by {
            println!("{k}: level {:?} {:.2}% known={} levels={} cum={:.1}", x.level, x.pct, x.known, x.levels, x.cum);
        }
        println!("trio now {:?} guess {:?}; old single count {:.2}%", s.trio, s.guess, s.xp_pct);
        println!("{} spell ranks", s.spell_ranks.len());
        for (k, (r, _)) in s.spell_ranks.iter().filter(|x| x.1 .0 > 0).take(25) {
            println!("  {k} +{r}");
        }
    }
}
