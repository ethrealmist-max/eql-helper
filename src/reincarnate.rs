//! Reincarnation planner (Character > ♻ Reincarnation).
//!
//! In EverQuest Legends a reincarnation sends a max-level loadout (3 classes + a race) back to
//! level 1 and gives each of those 3 classes and the race one rank of its reincarnation AA (3 ranks
//! each). Each reincarnation also adds a 10% XP penalty, tracked separately per class and race, and a
//! loadout levels at the rate of its slowest class (EQL wiki, Reincarnation System).
//!
//! So all 16 classes reach rank 3 in 16 reincarnations, but all 16 races need 48 (one race a time).
//! The planner works for any player: it reads their own history from their log (the
//! "Class Reincarnation: X" / "Race Reincarnation: X" AA lines), and every rule it uses
//! (race priorities, which classes can carry healing, what's unlocked, the goal) is a setting.

use eframe::egui::{self, Color32, RichText};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::{App, Palette};

/// How a class can keep a trio alive.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Heal {
    /// Cleric, Druid, Shaman
    Main,
    /// Paladin, Shadow Knight, Necromancer (heals or life taps)
    Carry,
    /// Ranger, Beastlord: real heals that top out low (setting decides if they're enough alone)
    Light,
    None,
}

pub struct ClassInfo {
    pub name: &'static str,
    pub abbr: &'static str,
    pub heal: Heal,
    /// 0 = little damage, 1 = some, 2 = a main damage dealer
    pub dmg: u8,
    /// can take the hits: plate tank, a pet tank, or an evasive monk
    pub front: bool,
    /// rank 1-3 passive and the rank 3 ability (eqlegendstools.com compendium; the EQL wiki doesn't list values yet)
    pub bonus: &'static str,
}

pub const CLASSES: [ClassInfo; 16] = [
    ClassInfo { name: "Bard", abbr: "BRD", heal: Heal::None, dmg: 1, front: false, bonus: "+3% movement speed per rank. Rank 3: Fading Memories (escape, improved invisibility)." },
    ClassInfo { name: "Beastlord", abbr: "BST", heal: Heal::Light, dmg: 2, front: true, bonus: "-3% pet attack delay per rank. Rank 3: Bestial Fury (+100% pet proc rate, 30s)." },
    ClassInfo { name: "Berserker", abbr: "BER", heal: Heal::None, dmg: 2, front: false, bonus: "-3% endurance cost per rank. Rank 3: Blood Scar (rune of 66% of missing HP)." },
    ClassInfo { name: "Cleric", abbr: "CLR", heal: Heal::Main, dmg: 0, front: false, bonus: "-2% mana cost of heals per rank. Rank 3: Divine Wrath (+50% damage, -50% cast time on Cleric nukes, 30s)." },
    ClassInfo { name: "Druid", abbr: "DRU", heal: Heal::Main, dmg: 1, front: false, bonus: "-2% cast time on all spells per rank. Rank 3: Nature's Revenge (+100% damage shield damage, 30s)." },
    ClassInfo { name: "Enchanter", abbr: "ENC", heal: Heal::None, dmg: 1, front: false, bonus: "-3% mana cost of non-damaging detrimental spells per rank. Rank 3: Rune of Acceleration (next 2 spells instant)." },
    ClassInfo { name: "Magician", abbr: "MAG", heal: Heal::None, dmg: 2, front: true, bonus: "+3% pet damage per rank. Rank 3: Summoner's Rune (fully restores your pet)." },
    ClassInfo { name: "Monk", abbr: "MNK", heal: Heal::None, dmg: 2, front: true, bonus: "+2% dodge chance per rank. Rank 3: Perfect Self (cure, heal 50% of max HP)." },
    ClassInfo { name: "Necromancer", abbr: "NEC", heal: Heal::Carry, dmg: 2, front: true, bonus: "-2% mana cost of DoTs per rank. Rank 3: Defiled Rune (spells cost HP instead of mana, 30s)." },
    ClassInfo { name: "Paladin", abbr: "PAL", heal: Heal::Carry, dmg: 1, front: true, bonus: "+3% incoming instant heals per rank. Rank 3: Healing Touch (heal 50% of max HP, +10% mana regen)." },
    ClassInfo { name: "Ranger", abbr: "RNG", heal: Heal::Light, dmg: 2, front: false, bonus: "+3% chance to hit per rank. Rank 3: Perfect Technique (double hit chance, strikethrough, 24s)." },
    ClassInfo { name: "Rogue", abbr: "ROG", heal: Heal::None, dmg: 2, front: false, bonus: "+3% damage on combat skills per rank. Rank 3: Preparation (restore 20% HP and endurance)." },
    ClassInfo { name: "Shadow Knight", abbr: "SHD", heal: Heal::Carry, dmg: 1, front: true, bonus: "+3% instant lifetap damage per rank. Rank 3: Drain Touch (spend 50% of HP as a lifetap)." },
    ClassInfo { name: "Shaman", abbr: "SHM", heal: Heal::Main, dmg: 1, front: false, bonus: "-3% mana cost of beneficial non-heal spells per rank. Rank 3: Judgement (DoTs that would kill land at once)." },
    ClassInfo { name: "Warrior", abbr: "WAR", heal: Heal::None, dmg: 1, front: true, bonus: "+2% melee mitigation per rank. Rank 3: Thrash (4 rounds on all mobs within 40 ft)." },
    ClassInfo { name: "Wizard", abbr: "WIZ", heal: Heal::None, dmg: 2, front: false, bonus: "-2% mana cost of nukes per rank. Rank 3: Rune of Twincast (twincast your next 2 nukes)." },
];

/// Race name and its bonus per reincarnation (eqlegendstools.com compendium).
pub const RACES: [(&str, &str); 16] = [
    ("Barbarian", "-3% incoming cold damage"),
    ("Dark Elf", "-3% incoming fire damage"),
    ("Dwarf", "+10% chance to resist fear"),
    ("Erudite", "+2 mana regen (uncapped)"),
    ("Froglok", "+10% jump height, +1 HP regen"),
    ("Gnome", "+10% chance to resist charm and mez"),
    ("Half Dark Elf", "+10% tracking and map awareness range"),
    ("Half Elf", "+3 base stat softcap, +3 all resists"),
    ("Halfling", "snares and slows on your movement 15% weaker"),
    ("High Elf", "-3% incoming magic damage"),
    ("Human", "+5 base stat softcap"),
    ("Iksar", "+5 base AC, +2 HP regen (uncapped)"),
    ("Kerran", "+2 endurance regen (uncapped), +10 Safe Fall"),
    ("Ogre", "+10% chance to resist stuns"),
    ("Troll", "+3 HP regen (uncapped)"),
    ("Wood Elf", "+10 range on spells and ranged attacks"),
];

/// Starting race priorities (anyone can change them). Favours damage and survival.
pub fn default_tier(race: &str) -> char {
    match race {
        "Human" | "Ogre" => 'S',
        "Kerran" | "Erudite" | "Iksar" | "Half Elf" => 'A',
        "High Elf" | "Wood Elf" | "Half Dark Elf" => 'B',
        _ => 'C',
    }
}

pub const MAX_RANK: u8 = 3;

pub fn class_idx(name: &str) -> Option<usize> {
    let n = name.trim();
    CLASSES.iter().position(|c| c.name.eq_ignore_ascii_case(n) || c.abbr.eq_ignore_ascii_case(n) || (n.eq_ignore_ascii_case("Shadowknight") && c.abbr == "SHD"))
}

pub fn race_idx(name: &str) -> Option<usize> {
    let n = name.trim();
    RACES.iter().position(|r| r.0.eq_ignore_ascii_case(n))
}

/// One reincarnation AA line from the log:
/// `You have gained the ability "Class Reincarnation: Bard" at a cost of 0 ability points.` (rank 1)
/// `You have improved Race Reincarnation: Kerran 2 at a cost of 0 ability points.` (rank 2+)
/// Returns (is_class, name, rank).
pub fn aa_line(body: &str) -> Option<(bool, String, u8)> {
    let (rest, gained) = if let Some(r) = body.strip_prefix("You have gained the ability \"") {
        (r.split('"').next()?, true)
    } else if let Some(r) = body.strip_prefix("You have improved ") {
        (r.split(" at a cost").next()?, false)
    } else {
        return None;
    };
    let (is_class, rest) = if let Some(r) = rest.strip_prefix("Class Reincarnation: ") {
        (true, r)
    } else if let Some(r) = rest.strip_prefix("Race Reincarnation: ") {
        (false, r)
    } else {
        return None;
    };
    let rest = rest.trim();
    if gained {
        return Some((is_class, rest.to_string(), 1));
    }
    let (name, rank) = rest.rsplit_once(' ')?;
    let rank: u8 = rank.parse().ok()?;
    Some((is_class, name.trim().to_string(), rank))
}

/// A reincarnation: 3 classes (indexes into CLASSES) and a race (into RACES).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Run {
    pub classes: [usize; 3],
    pub race: usize,
}

/// Group the AA lines from the log into reincarnations (they all land in the same second).
/// Each entry: time, classes found, race found.
pub fn runs_from_events(ev: &[(i64, bool, String, u8)]) -> Vec<(i64, Vec<usize>, Option<usize>)> {
    let mut out: Vec<(i64, Vec<usize>, Option<usize>)> = Vec::new();
    for (t, is_class, name, _) in ev {
        if out.last().map(|r| t - r.0 > 120).unwrap_or(true) {
            out.push((*t, Vec::new(), None));
        }
        let r = out.last_mut().expect("just pushed");
        if *is_class {
            if let Some(i) = class_idx(name) {
                if !r.1.contains(&i) {
                    r.1.push(i);
                }
            }
        } else if let Some(i) = race_idx(name) {
            r.2 = Some(i);
        }
    }
    out
}

/// What the planner may do.
#[derive(Clone, Debug)]
pub struct Rules {
    pub tiers: [char; 16],
    pub class_locked: [bool; 16],
    pub race_locked: [bool; 16],
    /// Ranger and Beastlord heals are enough for a trio on their own
    pub light_heal_ok: bool,
    /// after every class is at 3, keep going for the races
    pub races_after: bool,
}

impl Default for Rules {
    fn default() -> Self {
        let mut tiers = ['C'; 16];
        for (i, r) in RACES.iter().enumerate() {
            tiers[i] = default_tier(r.0);
        }
        Rules { tiers, class_locked: [false; 16], race_locked: [false; 16], light_heal_ok: true, races_after: true }
    }
}

/// How a trio holds up.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub heals: bool,
    pub kills: bool,
    pub front: bool,
    /// short reasons it isn't viable, or warnings
    pub notes: Vec<String>,
}

impl Check {
    pub fn viable(&self) -> bool {
        self.heals && self.kills
    }
}

pub fn check(trio: &[usize; 3], rules: &Rules) -> Check {
    let cs: Vec<&ClassInfo> = trio.iter().map(|&i| &CLASSES[i]).collect();
    let main = cs.iter().any(|c| matches!(c.heal, Heal::Main | Heal::Carry));
    let light = cs.iter().filter(|c| c.heal == Heal::Light).count();
    // two light healers together cover each other; one is enough if the setting says so
    let heals = main || (light > 0 && (rules.light_heal_ok || light >= 2));
    // a main damage dealer, or three classes that each bring some
    let dmg: u8 = cs.iter().map(|c| c.dmg).sum();
    let kills = cs.iter().any(|c| c.dmg >= 2) || dmg >= 3;
    let front = cs.iter().any(|c| c.front);
    let mut notes = Vec::new();
    if !heals {
        notes.push(if light > 0 { "only a light healer (Ranger/Beastlord)".into() } else { "no healing".into() });
    }
    if !kills {
        notes.push("too little damage".into());
    }
    if !front {
        notes.push("nothing to take the hits (no plate tank, pet or monk)".into());
    }
    Check { heals, kills, front, notes }
}

/// A higher number is a nicer trio (used to break ties).
fn quality(trio: &[usize; 3], rules: &Rules) -> i32 {
    let c = check(trio, rules);
    let cs: Vec<&ClassInfo> = trio.iter().map(|&i| &CLASSES[i]).collect();
    let mut q = 0;
    if cs.iter().any(|c| c.heal == Heal::Main) {
        q += 3;
    } else if cs.iter().any(|c| c.heal == Heal::Carry) {
        q += 2;
    }
    q += cs.iter().map(|c| c.dmg as i32).sum::<i32>();
    if c.front {
        q += 2;
    }
    q
}

/// One step of the suggested path.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub run: Run,
    /// XP penalty for this run in tens of percent (2 = +20%): the most-reincarnated class or race in it
    pub penalty: u8,
    /// you put it in the plan yourself (or it's the loadout you're on)
    pub fixed: bool,
    /// a class in it goes past rank 3
    pub over: Vec<usize>,
    /// a race goes past rank 3
    pub race_over: bool,
    pub check: Check,
}

pub struct Plan {
    pub steps: Vec<Step>,
    /// warnings about the whole plan
    pub problems: Vec<String>,
}

/// Can these remaining class ranks be split into viable trios? `fillers` = how many extra class slots
/// (classes going past rank 3) may be used, when the total isn't a multiple of 3 or a class is short.
fn feasible(need: [u8; 16], fillers: u8, rules: &Rules, memo: &mut HashMap<([u8; 16], u8), bool>) -> bool {
    let Some(i) = (0..16).find(|&i| need[i] > 0) else { return true };
    if let Some(&v) = memo.get(&(need, fillers)) {
        return v;
    }
    // safety valve: a search this big means there are plenty of ways - call it doable rather than freeze
    if memo.len() > 200_000 {
        return true;
    }
    let mut ok = false;
    'outer: for j in 0..16 {
        if j == i || rules.class_locked[j] {
            continue;
        }
        for k in (j + 1)..16 {
            if k == i || rules.class_locked[k] {
                continue;
            }
            let fill = (need[j] == 0) as u8 + (need[k] == 0) as u8;
            if fill > fillers {
                continue;
            }
            if !check(&[i, j, k], rules).viable() {
                continue;
            }
            let mut n = need;
            n[i] -= 1;
            n[j] = n[j].saturating_sub(1);
            n[k] = n[k].saturating_sub(1);
            if feasible(n, fillers - fill, rules, memo) {
                ok = true;
                break 'outer;
            }
        }
    }
    memo.insert((need, fillers), ok);
    ok
}

/// Can this set of classes (a bit mask, all at the same rank) be split into viable trios, with
/// `left` of them left over? Used to keep each rank's runs penalty-free as long as possible.
fn layer_ok(set: u16, left: u32, rules: &Rules, memo: &mut HashMap<(u16, u32), bool>) -> bool {
    if set.count_ones() <= left {
        return set.count_ones() == left;
    }
    if let Some(&v) = memo.get(&(set, left)) {
        return v;
    }
    let i = set.trailing_zeros() as usize;
    let rest = set & !(1 << i);
    // either i is one of the leftovers...
    let mut ok = left > 0 && layer_ok(rest, left - 1, rules, memo);
    // ...or it's in a trio with two others from the set
    if !ok {
        'o: for j in (i + 1)..16 {
            if rest & (1 << j) == 0 {
                continue;
            }
            for k in (j + 1)..16 {
                if rest & (1 << k) == 0 || !check(&[i, j, k], rules).viable() {
                    continue;
                }
                if layer_ok(rest & !(1 << j) & !(1 << k), left, rules, memo) {
                    ok = true;
                    break 'o;
                }
            }
        }
    }
    memo.insert((set, left), ok);
    ok
}

fn fillers_needed(need: &[u8; 16]) -> u8 {
    let total: u32 = need.iter().map(|&n| n as u32).sum();
    ((3 - total % 3) % 3) as u8
}

/// Pick the race for a run: the highest-priority race still under rank 3 that doesn't make the run
/// slower than its classes already do; otherwise the highest-priority one left.
fn pick_race(rc: &[u8; 16], class_max: u8, rules: &Rules) -> Option<usize> {
    let tier_rank = |c: char| "SABCD".find(c).unwrap_or(4);
    let mut open: Vec<usize> = (0..16).filter(|&r| !rules.race_locked[r] && rc[r] < MAX_RANK).collect();
    open.sort_by_key(|&r| (tier_rank(rules.tiers[r]), rc[r], r));
    open.iter().copied().find(|&r| rc[r] <= class_max).or(open.first().copied())
}

/// Build the path: your own planned runs first, then the cheapest viable trios until every class is
/// at rank 3 (never past it unless the numbers force a filler), then (if `races_after`) race runs
/// using the classes that cost the least.
pub fn plan(class_counts: [u8; 16], race_counts: [u8; 16], fixed: &[Run], rules: &Rules) -> Plan {
    let mut cc = class_counts;
    let mut rc = race_counts;
    let mut steps = Vec::new();
    let mut problems = Vec::new();
    let mut memo = HashMap::new();
    let mut layer_memo = HashMap::new();

    let push = |run: Run, fixed: bool, cc: &mut [u8; 16], rc: &mut [u8; 16], steps: &mut Vec<Step>| {
        let penalty = run.classes.iter().map(|&c| cc[c]).chain(std::iter::once(rc[run.race])).max().unwrap_or(0);
        let over: Vec<usize> = run.classes.iter().copied().filter(|&c| cc[c] >= MAX_RANK).collect();
        let race_over = rc[run.race] >= MAX_RANK;
        for &c in &run.classes {
            cc[c] = cc[c].saturating_add(1);
        }
        rc[run.race] = rc[run.race].saturating_add(1);
        steps.push(Step { run, penalty, fixed, over, race_over, check: check(&run.classes, rules) });
    };

    for (n, run) in fixed.iter().enumerate() {
        push(*run, true, &mut cc, &mut rc, &mut steps);
        let s = steps.last().expect("pushed");
        let names = |v: &[usize]| v.iter().map(|&c| CLASSES[c].name).collect::<Vec<_>>().join(", ");
        if !s.check.viable() {
            problems.push(format!("Planned run {}: {} - {}.", n + 1, trio_text(&run.classes), s.check.notes.join(", ")));
        }
        if !s.over.is_empty() {
            problems.push(format!("Planned run {}: {} would go past rank {MAX_RANK} (no new bonus, and it makes that class slower to level).", n + 1, names(&s.over)));
        }
        if s.race_over {
            problems.push(format!("Planned run {}: {} would go past rank {MAX_RANK}.", n + 1, RACES[run.race].0));
        }
    }

    // ---- classes to rank 3
    let need_of = |cc: &[u8; 16]| {
        let mut need = [0u8; 16];
        for i in 0..16 {
            if !rules.class_locked[i] {
                need[i] = MAX_RANK.saturating_sub(cc[i]);
            }
        }
        need
    };
    let open_classes = (0..16).filter(|&i| !rules.class_locked[i]).count();
    if open_classes < 3 {
        problems.push("Fewer than 3 classes unlocked - nothing to plan.".into());
        return Plan { steps, problems };
    }
    let mut need = need_of(&cc);
    let mut fill = fillers_needed(&need);
    if !feasible(need, fill, rules, &mut memo) {
        // try allowing a few more overlaps before giving up
        let extra = (1..=6).find(|&e| feasible(need, fill + 3 * e, rules, &mut memo));
        match extra {
            Some(e) => {
                problems.push(format!(
                    "The classes you have left can't all be paired into trios with healing and damage, so {} class rank{} past {MAX_RANK} {} needed.",
                    fill + 3 * e,
                    if fill + 3 * e == 1 { "" } else { "s" },
                    if fill + 3 * e == 1 { "is" } else { "are" }
                ));
                fill += 3 * e;
            }
            None => {
                problems.push("The classes you have left can't be made into trios with both healing and damage. Unlock or allow more classes, or let Ranger/Beastlord count as healers.".into());
                return Plan { steps, problems };
            }
        }
    }
    let mut guard = 0;
    while need.iter().any(|&n| n > 0) && guard < 64 {
        guard += 1;
        let mut best: Option<([usize; 3], (u32, u8, u8, i32))> = None;
        for i in 0..16 {
            for j in (i + 1)..16 {
                for k in (j + 1)..16 {
                    let t = [i, j, k];
                    if t.iter().any(|&c| rules.class_locked[c]) {
                        continue;
                    }
                    let f = t.iter().filter(|&&c| need[c] == 0).count() as u8;
                    if f == 3 || f > fill {
                        continue;
                    }
                    if !check(&t, rules).viable() {
                        continue;
                    }
                    let mut n = need;
                    for &c in &t {
                        n[c] = n[c].saturating_sub(1);
                    }
                    if !feasible(n, fill - f, rules, &mut memo) {
                        continue;
                    }
                    let max = t.iter().map(|&c| cc[c]).max().unwrap_or(0);
                    let min = t.iter().map(|&c| cc[c]).min().unwrap_or(0);
                    // the classes still at the lowest rank: can they keep pairing up at no extra penalty?
                    let low = (0..16).filter(|&c| need[c] > 0).map(|c| cc[c]).min().unwrap_or(0);
                    let mut set: u16 = 0;
                    for c in 0..16 {
                        if need[c] > 0 && cc[c] == low && !t.contains(&c) {
                            set |= 1 << c;
                        }
                    }
                    let used_low = t.iter().filter(|&&c| need[c] > 0 && cc[c] == low).count() as u32;
                    let layer_left = (set.count_ones() + used_low) % 3;
                    let bad_layer = !layer_ok(set, layer_left.min(set.count_ones()), rules, &mut layer_memo) as u8;
                    // cheapest now, then leave the rest of that rank pairable, then classes at the same
                    // rank together (none slows the others), then the nicer trio
                    let key = (max as u32, bad_layer, max - min, -quality(&t, rules));
                    if best.as_ref().map(|b| key < b.1).unwrap_or(true) {
                        best = Some((t, key));
                    }
                }
            }
        }
        let Some((t, _)) = best else { break };
        let f = t.iter().filter(|&&c| need[c] == 0).count() as u8;
        fill -= f;
        let class_max = t.iter().map(|&c| cc[c]).max().unwrap_or(0);
        let Some(race) = pick_race(&rc, class_max, rules).or_else(|| (0..16).filter(|&r| !rules.race_locked[r]).min_by_key(|&r| rc[r])) else {
            problems.push("No race unlocked.".into());
            break;
        };
        push(Run { classes: t, race }, false, &mut cc, &mut rc, &mut steps);
        need = need_of(&cc);
    }

    // ---- then the races, on the classes that cost the least
    if rules.races_after {
        let mut guard = 0;
        while guard < 64 {
            guard += 1;
            let Some(race) = pick_race(&rc, u8::MAX, rules) else { break };
            let mut best: Option<([usize; 3], (u8, i32))> = None;
            for i in 0..16 {
                for j in (i + 1)..16 {
                    for k in (j + 1)..16 {
                        let t = [i, j, k];
                        if t.iter().any(|&c| rules.class_locked[c]) || !check(&t, rules).viable() {
                            continue;
                        }
                        let max = t.iter().map(|&c| cc[c]).max().unwrap_or(0);
                        let key = (max, -quality(&t, rules));
                        if best.as_ref().map(|b| key < b.1).unwrap_or(true) {
                            best = Some((t, key));
                        }
                    }
                }
            }
            let Some((t, _)) = best else { break };
            push(Run { classes: t, race }, false, &mut cc, &mut rc, &mut steps);
        }
    }
    Plan { steps, problems }
}

pub fn trio_text(t: &[usize; 3]) -> String {
    t.iter().map(|&c| CLASSES[c].abbr).collect::<Vec<_>>().join("/")
}

/// Other good choices for the next run, cheapest first, that still leave the rest of the classes
/// pairable. (trio, XP penalty in tens of %, check)
pub fn alternatives(class_counts: [u8; 16], rules: &Rules, n: usize) -> Vec<([usize; 3], u8, Check)> {
    let mut need = [0u8; 16];
    for i in 0..16 {
        if !rules.class_locked[i] {
            need[i] = MAX_RANK.saturating_sub(class_counts[i]);
        }
    }
    let fill = fillers_needed(&need);
    let mut memo = HashMap::new();
    let mut out = Vec::new();
    for i in 0..16 {
        for j in (i + 1)..16 {
            for k in (j + 1)..16 {
                let t = [i, j, k];
                if t.iter().any(|&c| rules.class_locked[c] || need[c] == 0) {
                    continue;
                }
                let ck = check(&t, rules);
                if !ck.viable() {
                    continue;
                }
                let mut nn = need;
                for &c in &t {
                    nn[c] -= 1;
                }
                if !feasible(nn, fill, rules, &mut memo) {
                    continue;
                }
                let max = t.iter().map(|&c| class_counts[c]).max().unwrap_or(0);
                let min = t.iter().map(|&c| class_counts[c]).min().unwrap_or(0);
                out.push((t, max, max - min, quality(&t, rules), ck));
            }
        }
    }
    out.sort_by_key(|o| (o.1, o.2, -o.3));
    // a spread of ideas: each class in at most two of them
    let mut seen = [0u8; 16];
    let mut pickd = Vec::new();
    for o in out {
        if pickd.len() >= n {
            break;
        }
        if o.0.iter().any(|&c| seen[c] >= 2) {
            continue;
        }
        for &c in &o.0 {
            seen[c] += 1;
        }
        pickd.push((o.0, o.1, o.4));
    }
    pickd
}

/// Classes that pair well with the ones you've already picked for your next run, best first.
/// `chosen`: 1 or 2 classes. `counts`: class ranks after the runs you've already planned.
/// Each: (class, why). Only classes that can still make a trio that heals and kills.
pub fn suggest(chosen: &[usize], counts: [u8; 16], rules: &Rules, n: usize) -> Vec<(usize, String)> {
    let mut need = [0u8; 16];
    for i in 0..16 {
        if !rules.class_locked[i] {
            need[i] = MAX_RANK.saturating_sub(counts[i]);
        }
    }
    let mut memo = HashMap::new();
    // lower is better: (leaves the rest unpairable, classes past rank 3, XP penalty, rank spread, -quality)
    let mut score = |t: [usize; 3]| -> Option<(u8, u8, u8, u8, i32)> {
        if !check(&t, rules).viable() {
            return None;
        }
        let over = t.iter().filter(|&&c| need[c] == 0).count() as u8;
        let mut nn = need;
        for &c in &t {
            nn[c] = nn[c].saturating_sub(1);
        }
        let stuck = (!feasible(nn, fillers_needed(&nn), rules, &mut memo)) as u8;
        let max = t.iter().map(|&c| counts[c]).max().unwrap_or(0);
        let min = t.iter().map(|&c| counts[c]).min().unwrap_or(0);
        Some((stuck, over, max, max - min, -quality(&t, rules)))
    };
    let mut out: Vec<(usize, (u8, u8, u8, u8, i32), String)> = Vec::new();
    for x in 0..16 {
        if rules.class_locked[x] || chosen.contains(&x) {
            continue;
        }
        let best = if chosen.len() >= 2 {
            score([chosen[0], chosen[1], x]).map(|k| (k, None))
        } else {
            // the best third class to go with it
            (0..16)
                .filter(|&y| y != x && !chosen.contains(&y) && !rules.class_locked[y])
                .filter_map(|y| score([chosen[0], x, y]).map(|k| (k, Some(y))))
                .min_by_key(|(k, _)| *k)
        };
        let Some((k, third)) = best else { continue };
        let mut why = Vec::new();
        let c = &CLASSES[x];
        match c.heal {
            Heal::Main => why.push("brings healing"),
            Heal::Carry => why.push("heals / life taps"),
            Heal::Light if rules.light_heal_ok => why.push("some healing"),
            _ => {}
        }
        if c.dmg >= 2 {
            why.push("damage");
        }
        if c.front {
            why.push("takes the hits");
        }
        if need[x] == 0 {
            why.push("already rank 3");
        } else if counts[x] == chosen.iter().map(|&c| counts[c]).max().unwrap_or(0) {
            why.push("same rank, no extra penalty");
        }
        if why.is_empty() {
            why.push("fits the trio and keeps the rest pairable");
        }
        let mut txt = why.join(", ");
        if let Some(y) = third {
            txt = format!("{txt}{}best with {}", if txt.is_empty() { "" } else { "; " }, CLASSES[y].name);
        }
        out.push((x, k, txt));
    }
    out.sort_by_key(|o| o.1);
    out.into_iter().take(n).map(|o| (o.0, o.2)).collect()
}

// ------------------------------------------------------------------ settings and screen

/// What you've told the planner (saved in settings).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReincSettings {
    /// race name -> 'S'/'A'/'B'/'C' (missing = the default)
    pub tiers: HashMap<String, char>,
    /// classes/races you haven't unlocked
    pub locked: Vec<String>,
    /// Ranger/Beastlord heals count on their own (None = yes)
    pub light_heal_ok: Option<bool>,
    /// keep planning race runs after every class is at 3 (None = yes)
    pub races_after: Option<bool>,
    /// corrections to the counts read from your log (name -> +/-), e.g. if logging was off
    pub adjust: HashMap<String, i8>,
    /// your own next reincarnations, in order
    pub planned: Vec<Planned>,
}

/// A reincarnation you've said you'll do next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Planned {
    pub classes: [String; 3],
    pub race: String,
    /// when you added it (once your log shows it done after this, it's taken off the plan)
    pub added: i64,
}

impl Planned {
    /// `added`: the time of the newest log line (same clock as the reincarnation lines)
    fn new(classes: [usize; 3], race: usize, added: i64) -> Self {
        Planned {
            classes: classes.map(|c| CLASSES[c].name.to_string()),
            race: RACES[race].0.to_string(),
            added,
        }
    }
    fn run(&self) -> Option<Run> {
        Some(Run {
            classes: [class_idx(&self.classes[0])?, class_idx(&self.classes[1])?, class_idx(&self.classes[2])?],
            race: race_idx(&self.race)?,
        })
    }
}

impl ReincSettings {
    pub fn rules(&self) -> Rules {
        let mut r = Rules::default();
        for (i, (name, _)) in RACES.iter().enumerate() {
            if let Some(&t) = self.tiers.get(*name) {
                r.tiers[i] = t;
            }
            r.race_locked[i] = self.locked.iter().any(|l| l == name);
        }
        for (i, c) in CLASSES.iter().enumerate() {
            r.class_locked[i] = self.locked.iter().any(|l| l == c.name);
        }
        r.light_heal_ok = self.light_heal_ok.unwrap_or(true);
        r.races_after = self.races_after.unwrap_or(true);
        r
    }
    fn planned_runs(&self) -> Vec<Run> {
        self.planned.iter().filter_map(|p| p.run()).collect()
    }
}

fn pips(ui: &mut egui::Ui, pal: &Palette, n: u8, col: Color32) {
    // drawn as dots: the font has no filled circle
    let r = 5.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(MAX_RANK as f32 * (2.0 * r + 4.0), 2.0 * r + 4.0), egui::Sense::hover());
    let c = if n >= MAX_RANK { pal.good } else { col };
    for i in 0..MAX_RANK {
        let centre = egui::pos2(rect.left() + r + 2.0 + i as f32 * (2.0 * r + 4.0), rect.center().y);
        if i < n {
            ui.painter().circle_filled(centre, r, c);
        } else {
            ui.painter().circle_stroke(centre, r, egui::Stroke::new(1.2_f32, c.linear_multiply(0.6)));
        }
    }
    if n > MAX_RANK {
        ui.label(RichText::new(format!("+{}", n - MAX_RANK)).small().color(pal.warn)).on_hover_text("Reincarnated past rank 3: no new bonus, and an extra 10% XP penalty each time");
    }
}

impl App {
    /// Counts per class and race: from the log, plus your corrections.
    fn reinc_counts(&self) -> ([u8; 16], [u8; 16], usize) {
        let runs = runs_from_events(&self.chr.reinc);
        let mut cc = [0u8; 16];
        let mut rc = [0u8; 16];
        for (_, cs, r) in &runs {
            for &c in cs {
                cc[c] += 1;
            }
            if let Some(r) = r {
                rc[*r] += 1;
            }
        }
        // the AA rank in the log is the best source (a run whose lines were missed still shows in the next rank)
        for (_, is_class, name, rank) in &self.chr.reinc {
            if *is_class {
                if let Some(i) = class_idx(name) {
                    cc[i] = cc[i].max(*rank);
                }
            } else if let Some(i) = race_idx(name) {
                rc[i] = rc[i].max(*rank);
            }
        }
        let rs = &self.settings.reinc;
        for (i, c) in CLASSES.iter().enumerate() {
            cc[i] = (cc[i] as i16 + *rs.adjust.get(c.name).unwrap_or(&0) as i16).clamp(0, 9) as u8;
        }
        for (i, r) in RACES.iter().enumerate() {
            rc[i] = (rc[i] as i16 + *rs.adjust.get(r.0).unwrap_or(&0) as i16).clamp(0, 9) as u8;
        }
        (cc, rc, runs.len())
    }

    pub(crate) fn ui_reincarnation(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        // a planned run your log now shows done (after you planned it) comes off the plan
        let done = runs_from_events(&self.chr.reinc);
        let before = self.settings.reinc.planned.len();
        self.settings.reinc.planned.retain(|p| {
            let Some(r) = p.run() else { return false };
            !done.iter().any(|(t, cs, race)| *t >= p.added && r.classes.iter().all(|c| cs.contains(c)) && *race == Some(r.race))
        });
        if self.settings.reinc.planned.len() != before {
            self.save_settings();
        }
        let (cc, rc, logged_runs) = self.reinc_counts();
        let rules = self.settings.reinc.rules();
        let mut changed = false;

        // ---------------- progress
        let class_done: u32 = (0..16).map(|i| cc[i].min(MAX_RANK) as u32).sum();
        let race_done: u32 = (0..16).map(|i| rc[i].min(MAX_RANK) as u32).sum();
        crate::group_box(ui, pal, "♻ Your reincarnations", pal.violet, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Class ranks {class_done}/48")).strong().color(pal.violet));
                ui.label(RichText::new("·").color(pal.weak));
                ui.label(RichText::new(format!("Race ranks {race_done}/48")).strong().color(pal.teal));
                ui.label(RichText::new("·").color(pal.weak));
                ui.label(RichText::new(format!("{logged_runs} reincarnation{} found in your log", if logged_runs == 1 { "" } else { "s" })).small().color(pal.weak));
            });
            ui.label(
                RichText::new("Each reincarnation ranks 3 classes but only 1 race: all classes reach rank 3 in 16 runs, all races need 48.")
                    .small()
                    .color(pal.weak),
            );
            ui.add_space(4.0);
            ui.columns(2, |cols| {
                egui::Grid::new("reinc_classes").num_columns(4).spacing([10.0, 3.0]).show(&mut cols[0], |ui| {
                    ui.label(RichText::new("Class").small().strong());
                    ui.label(RichText::new("Rank").small().strong());
                    ui.label("");
                    ui.label(RichText::new("Unlocked").small().strong());
                    ui.end_row();
                    for (i, c) in CLASSES.iter().enumerate() {
                        ui.label(RichText::new(c.name).color(if rules.class_locked[i] { pal.weak } else { pal.violet })).on_hover_text(c.bonus);
                        ui.horizontal(|ui| pips(ui, pal, cc[i], pal.violet));
                        ui.horizontal(|ui| {
                            if ui.small_button("−").on_hover_text("One fewer than the log shows").clicked() {
                                *self.settings.reinc.adjust.entry(c.name.to_string()).or_insert(0) -= 1;
                                changed = true;
                            }
                            if ui.small_button("+").on_hover_text("One more than the log shows (e.g. logging was off)").clicked() {
                                *self.settings.reinc.adjust.entry(c.name.to_string()).or_insert(0) += 1;
                                changed = true;
                            }
                        });
                        let mut open = !rules.class_locked[i];
                        if ui.checkbox(&mut open, "").changed() {
                            set_locked(&mut self.settings.reinc.locked, c.name, !open);
                            changed = true;
                        }
                        ui.end_row();
                    }
                });
                egui::Grid::new("reinc_races").num_columns(5).spacing([10.0, 3.0]).show(&mut cols[1], |ui| {
                    ui.label(RichText::new("Race").small().strong());
                    ui.label(RichText::new("Rank").small().strong());
                    ui.label("");
                    ui.label(RichText::new("Priority").small().strong()).on_hover_text("Your own order: S first, then A, B, C - the planner fills the best races first. It starts from a suggested order that favours damage and survival (S: Human, Ogre · A: Kerran, Erudite, Iksar, Half Elf · B: High Elf, Wood Elf, Half Dark Elf · C: the rest).");
                    ui.label(RichText::new("Unlocked").small().strong());
                    ui.end_row();
                    for (i, (name, bonus)) in RACES.iter().enumerate() {
                        ui.label(RichText::new(*name).color(if rules.race_locked[i] { pal.weak } else { pal.teal })).on_hover_text(format!("Per rank: {bonus}"));
                        ui.horizontal(|ui| pips(ui, pal, rc[i], pal.teal));
                        ui.horizontal(|ui| {
                            if ui.small_button("−").clicked() {
                                *self.settings.reinc.adjust.entry(name.to_string()).or_insert(0) -= 1;
                                changed = true;
                            }
                            if ui.small_button("+").clicked() {
                                *self.settings.reinc.adjust.entry(name.to_string()).or_insert(0) += 1;
                                changed = true;
                            }
                        });
                        let mut t = rules.tiers[i];
                        egui::ComboBox::from_id_salt(("reinc_tier", i)).width(44.0).selected_text(t.to_string()).show_ui(ui, |ui| {
                            for c in ['S', 'A', 'B', 'C'] {
                                ui.selectable_value(&mut t, c, c.to_string());
                            }
                        });
                        if t != rules.tiers[i] {
                            self.settings.reinc.tiers.insert(name.to_string(), t);
                            changed = true;
                        }
                        let mut open = !rules.race_locked[i];
                        if ui.checkbox(&mut open, "").changed() {
                            set_locked(&mut self.settings.reinc.locked, name, !open);
                            changed = true;
                        }
                        ui.end_row();
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                let mut light = rules.light_heal_ok;
                if ui
                    .checkbox(&mut light, "Ranger and Beastlord heals are enough on their own")
                    .on_hover_text("EQL wiki: Ranger heals top out at Greater Healing (350 HP), Beastlord at Spirit Salve (about 450 HP), plus regen. Off: they only count when paired with each other.")
                    .changed()
                {
                    self.settings.reinc.light_heal_ok = Some(light);
                    changed = true;
                }
                let mut after = rules.races_after;
                if ui.checkbox(&mut after, "After all classes reach 3, keep planning for the races").on_hover_text("The extra runs reuse the classes that cost the least XP penalty").changed() {
                    self.settings.reinc.races_after = Some(after);
                    changed = true;
                }
                let custom = !self.settings.reinc.tiers.is_empty() && RACES.iter().any(|r| self.settings.reinc.tiers.get(r.0).map(|&t| t != default_tier(r.0)).unwrap_or(false));
                ui.label(RichText::new(if custom { "Race priorities: your own" } else { "Race priorities: suggested (damage and survival first) - change any of them" }).small().color(pal.weak));
                if custom && ui.small_button("Back to suggested").on_hover_text("S: Human, Ogre · A: Kerran, Erudite, Iksar, Half Elf · B: High Elf, Wood Elf, Half Dark Elf · C: the rest").clicked() {
                    self.settings.reinc.tiers.clear();
                    changed = true;
                }
            });
        });

        // ---------------- your next reincarnation
        ui.add_space(8.0);
        let cur: Vec<usize> = self.cur_classes().iter().filter_map(|c| class_idx(c)).collect();
        let cur_race = self.chr.race.as_deref().and_then(race_idx);
        crate::group_box(ui, pal, "📌 Your next reincarnations", pal.amber, |ui| {
            ui.label(RichText::new("Pick what you'll level next. The suggested path below changes to fit, and warns you if it leaves classes that can't make a working trio.").small().color(pal.weak));
            if cur.len() == 3 {
                if let Some(r) = cur_race {
                    let run = Run { classes: [cur[0], cur[1], cur[2]], race: r };
                    let planned = self.settings.reinc.planned.iter().any(|p| p.run().map(|x| x.race == run.race && run.classes.iter().all(|c| x.classes.contains(c))).unwrap_or(false));
                    if !planned {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("You're on {} · {} now.", trio_text(&run.classes), RACES[r].0)).small());
                            if ui.small_button("➕ Plan it as my next").on_hover_text("If you're levelling this loadout to reincarnate it").clicked() {
                                self.settings.reinc.planned.insert(0, Planned::new(run.classes, r, self.chr.last_line));
                                changed = true;
                            }
                        });
                    }
                }
            }
            let mut remove = None;
            let mut up = None;
            for (n, p) in self.settings.reinc.planned.iter().enumerate() {
                ui.horizontal(|ui| {
                    crate::heraldry::label(ui, RichText::new(format!("📌 {}.", n + 1)).strong().color(pal.amber));
                    ui.label(RichText::new(format!("{} / {} / {}", p.classes[0], p.classes[1], p.classes[2])).strong());
                    ui.label(RichText::new(format!("· {}", p.race)).color(pal.teal));
                    if n > 0 && ui.small_button("⬆").on_hover_text("Earlier").clicked() {
                        up = Some(n);
                    }
                    if ui.small_button("✖").on_hover_text("Take it off the plan (it comes off by itself once your log shows it done)").clicked() {
                        remove = Some(n);
                    }
                });
            }
            if let Some(n) = up {
                self.settings.reinc.planned.swap(n, n - 1);
                changed = true;
            }
            if let Some(n) = remove {
                self.settings.reinc.planned.remove(n);
                changed = true;
            }
            // picker: pick a class and it suggests what goes with it
            let pick_id = egui::Id::new("reinc_pick");
            let set_id = egui::Id::new("reinc_pick_set");
            let mut pick: ([usize; 3], usize) = ui.ctx().data(|d| d.get_temp(pick_id)).unwrap_or(([0, 1, 2], 10));
            // which slots you've chosen yourself (the rest get suggestions)
            let mut set: [bool; 3] = ui.ctx().data(|d| d.get_temp(set_id)).unwrap_or([false; 3]);
            let mut after_plan = cc;
            for r in self.settings.reinc.planned_runs() {
                for &c in &r.classes {
                    after_plan[c] = after_plan[c].saturating_add(1);
                }
            }
            // suggestions for each slot, from the slots before it
            let sugg: [Vec<(usize, String)>; 3] = [
                Vec::new(),
                if set[0] { suggest(&[pick.0[0]], after_plan, &rules, 6) } else { Vec::new() },
                if set[0] && set[1] { suggest(&[pick.0[0], pick.0[1]], after_plan, &rules, 6) } else { Vec::new() },
            ];
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Add:").small());
                for s in 0..3 {
                    let before = pick.0[s];
                    egui::ComboBox::from_id_salt(("reinc_c", s)).width(130.0).selected_text(CLASSES[pick.0[s]].name).show_ui(ui, |ui| {
                        if !sugg[s].is_empty() {
                            ui.label(RichText::new("Suggested").small().strong().color(pal.good));
                            for (i, why) in &sugg[s] {
                                ui.selectable_value(&mut pick.0[s], *i, RichText::new(format!("⭐ {} (rank {})", CLASSES[*i].name, after_plan[*i])).color(pal.good)).on_hover_text(why.as_str());
                            }
                            ui.separator();
                        }
                        for (i, c) in CLASSES.iter().enumerate() {
                            if sugg[s].iter().any(|x| x.0 == i) {
                                continue;
                            }
                            ui.selectable_value(&mut pick.0[s], i, format!("{} (rank {})", c.name, after_plan[i]));
                        }
                    });
                    if pick.0[s] != before {
                        set[s] = true;
                        // a new first class starts the suggestions over for the other two
                        for later in set.iter_mut().skip(s + 1) {
                            *later = false;
                        }
                    }
                }
                egui::ComboBox::from_id_salt("reinc_r").width(120.0).selected_text(RACES[pick.1].0).show_ui(ui, |ui| {
                    for (i, r) in RACES.iter().enumerate() {
                        ui.selectable_value(&mut pick.1, i, format!("{} ({}) {}", r.0, rc[i], rules.tiers[i]));
                    }
                });
                let t = pick.0;
                let distinct = t[0] != t[1] && t[1] != t[2] && t[0] != t[2];
                if !distinct {
                    ui.label(RichText::new("pick 3 different classes").small().color(pal.warn));
                } else {
                    let ck = check(&t, &rules);
                    if ck.viable() {
                        crate::heraldry::label(ui, RichText::new("✔ heals and kills").small().color(pal.good));
                    }
                    for n in &ck.notes {
                        crate::heraldry::label(ui, RichText::new(format!("⚠ {n}")).small().color(if ck.viable() { pal.amber } else { pal.warn }));
                    }
                    // does it leave the rest pairable, and does it push anything past 3?
                    let mut with = self.settings.reinc.planned_runs();
                    let base = plan(cc, rc, &with, &rules).problems;
                    with.push(Run { classes: t, race: pick.1 });
                    let after = plan(cc, rc, &with, &rules);
                    for p in after.problems.iter().filter(|p| !base.contains(p)) {
                        let p = p.strip_prefix(&format!("Planned run {}: ", with.len())).unwrap_or(p);
                        crate::heraldry::label(ui, RichText::new(format!("⚠ {p}")).small().color(pal.warn));
                    }
                    if let Some(st) = after.steps.get(with.len() - 1) {
                        ui.label(RichText::new(if st.penalty == 0 { "no XP penalty".to_string() } else { format!("+{}% XP", st.penalty as u32 * 10) }).small().color(pal.weak));
                    }
                    if crate::heraldry::button(ui, "📌 Add to plan").clicked() {
                        self.settings.reinc.planned.push(Planned::new(t, pick.1, self.chr.last_line));
                        changed = true;
                    }
                }
            });
            // the suggestions for the next slot you haven't chosen, as buttons
            if let Some(slot) = (1..3).find(|&k| set[k - 1] && !set[k]) {
                if !sugg[slot].is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        let with: Vec<&str> = (0..slot).map(|k| CLASSES[pick.0[k]].name).collect();
                        ui.label(RichText::new(format!("Goes well with {}:", with.join(" + "))).small().color(pal.weak));
                        for (i, why) in &sugg[slot] {
                            if ui.small_button(RichText::new(CLASSES[*i].name).color(pal.good)).on_hover_text(why.as_str()).clicked() {
                                pick.0[slot] = *i;
                                set[slot] = true;
                                for later in set.iter_mut().skip(slot + 1) {
                                    *later = false;
                                }
                            }
                        }
                    });
                }
            } else if !set[0] {
                ui.label(RichText::new("Pick your first class and the app suggests what pairs well with it.").small().color(pal.weak));
            }
            ui.ctx().data_mut(|d| {
                d.insert_temp(pick_id, pick);
                d.insert_temp(set_id, set);
            });
        });

        // ---------------- the path
        let fixed = self.settings.reinc.planned_runs();
        let pl = plan(cc, rc, &fixed, &rules);
        ui.add_space(8.0);
        crate::group_box(ui, pal, "🗺 Suggested path", pal.teal, |ui| {
            for p in &pl.problems {
                crate::heraldry::label(ui, RichText::new(format!("⚠ {p}")).color(pal.warn));
            }
            if pl.steps.is_empty() {
                ui.label(RichText::new("Nothing left to plan - every class and race you've unlocked is at rank 3.").color(pal.good));
                return;
            }
            ui.label(
                RichText::new(
                    "Cheapest first: classes at the same rank go together, so none slows the others down. The race is the best one still under 3 that doesn't add to the run's XP penalty. \
                     XP penalty = 10% per earlier reincarnation of the most-reincarnated class or race in the run (EQL wiki).",
                )
                .small()
                .color(pal.weak),
            );
            ui.add_space(4.0);
            let classes_done_at = pl.steps.iter().scan(cc, |c, s| {
                for &k in &s.run.classes {
                    c[k] = c[k].saturating_add(1);
                }
                Some((0..16).all(|i| rules.class_locked[i] || c[i] >= MAX_RANK))
            });
            let done_flags: Vec<bool> = classes_done_at.collect();
            egui::Grid::new("reinc_path").num_columns(6).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for h in ["#", "Classes", "Race", "XP penalty", "Trio", ""] {
                    ui.label(RichText::new(h).small().strong());
                }
                ui.end_row();
                let mut shown_split = false;
                for (n, s) in pl.steps.iter().enumerate() {
                    let race_phase = n > 0 && done_flags[n - 1];
                    if race_phase && !shown_split {
                        shown_split = true;
                        ui.label("");
                        ui.label(RichText::new("Every class is at rank 3 here. From now on each run is for a race, on the classes that cost the least:").small().strong().color(pal.amber));
                        ui.end_row();
                    }
                    ui.label(RichText::new(format!("{}{}", if s.fixed { "📌 " } else { "" }, n + 1)).color(if s.fixed { pal.amber } else { pal.weak }));
                    ui.horizontal(|ui| {
                        for (j, &c) in s.run.classes.iter().enumerate() {
                            if j > 0 {
                                ui.label(RichText::new("/").color(pal.weak));
                            }
                            let over = s.over.contains(&c);
                            let col = match (over, race_phase) {
                                (false, _) => pal.violet,
                                (true, true) => pal.amber,
                                (true, false) => pal.warn,
                            };
                            ui.label(RichText::new(CLASSES[c].name).color(col)).on_hover_text(format!(
                                "{}\n{}",
                                if over { "Already at rank 3: no new bonus, a bit more XP penalty." } else { "Goes up a rank." },
                                CLASSES[c].bonus
                            ));
                        }
                    });
                    ui.label(RichText::new(RACES[s.run.race].0).color(if s.race_over { pal.warn } else { pal.teal })).on_hover_text(format!("Priority {} · per rank: {}", rules.tiers[s.run.race], RACES[s.run.race].1));
                    ui.label(RichText::new(if s.penalty == 0 { "none".to_string() } else { format!("+{}%", s.penalty as u32 * 10) }).color(match s.penalty {
                        0 => pal.good,
                        1..=2 => pal.amber,
                        _ => pal.warn,
                    }));
                    ui.horizontal(|ui| {
                        if s.check.viable() {
                            ui.label(RichText::new("✔").color(pal.good)).on_hover_text("Has healing and can kill");
                        }
                        for nn in &s.check.notes {
                            ui.label(RichText::new("⚠").color(if s.check.viable() { pal.amber } else { pal.warn })).on_hover_text(nn.as_str());
                        }
                    });
                    let mut note = String::new();
                    if !s.over.is_empty() {
                        note = format!("{} past rank 3", s.over.iter().map(|&c| CLASSES[c].abbr).collect::<Vec<_>>().join(", "));
                    }
                    ui.label(RichText::new(note).small().color(if race_phase { pal.weak } else { pal.warn }));
                    ui.end_row();
                }
            });
        });

        // ---------------- other ideas for the next run
        // ideas for the run after the ones you've planned
        let mut after = cc;
        for r in &fixed {
            for &c in &r.classes {
                after[c] = after[c].saturating_add(1);
            }
        }
        let alts = alternatives(after, &rules, 8);
        if !alts.is_empty() {
            ui.add_space(8.0);
            crate::group_box(ui, pal, "💡 Other good trios for the next run", pal.reward, |ui| {
                ui.label(RichText::new("After the runs you've planned. Each still leaves the rest pairable. Click one to put it in the picker above.").small().color(pal.weak));
                ui.horizontal_wrapped(|ui| {
                    for (t, pen, ck) in &alts {
                        let txt = format!("{}  {}", trio_text(t), if *pen == 0 { "no penalty".to_string() } else { format!("+{}%", *pen as u32 * 10) });
                        let tip = if ck.notes.is_empty() { "Heals, kills and has something to take the hits".to_string() } else { ck.notes.join("; ") };
                        if ui.button(RichText::new(txt).color(pal.violet)).on_hover_text(tip).clicked() {
                            let id = egui::Id::new("reinc_pick");
                            let r = pick_race(&rc, *pen, &rules).unwrap_or(10);
                            ui.ctx().data_mut(|d| {
                                d.insert_temp(id, (*t, r));
                                d.insert_temp(egui::Id::new("reinc_pick_set"), [true; 3]);
                            });
                        }
                    }
                });
            });
        }

        if changed {
            self.save_settings();
        }
    }
}

fn set_locked(list: &mut Vec<String>, name: &str, locked: bool) {
    list.retain(|l| l != name);
    if locked {
        list.push(name.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idx(a: &str) -> usize {
        class_idx(a).unwrap()
    }

    #[test]
    fn reads_aa_lines() {
        assert_eq!(aa_line("You have gained the ability \"Class Reincarnation: Shadow Knight\" at a cost of 0 ability points."), Some((true, "Shadow Knight".into(), 1)));
        assert_eq!(aa_line("You have improved Race Reincarnation: Half Elf 2 at a cost of 0 ability points."), Some((false, "Half Elf".into(), 2)));
        assert_eq!(aa_line("You have gained the ability \"Origin\" at a cost of 3 ability points."), None);
        assert_eq!(aa_line("You have improved Innate Run Speed 2 at a cost of 2 ability points."), None);
    }

    #[test]
    fn healing_rules() {
        let r = Rules::default();
        assert!(check(&[idx("WIZ"), idx("MAG"), idx("CLR")], &r).viable());
        assert!(check(&[idx("SHD"), idx("BRD"), idx("BER")], &r).viable());
        assert!(!check(&[idx("WIZ"), idx("MAG"), idx("ENC")], &r).viable());
        // Ranger alone counts only when the setting says so
        assert!(check(&[idx("RNG"), idx("WIZ"), idx("ROG")], &r).viable());
        let strict = Rules { light_heal_ok: false, ..Rules::default() };
        assert!(!check(&[idx("RNG"), idx("WIZ"), idx("ROG")], &strict).viable());
        assert!(check(&[idx("RNG"), idx("BST"), idx("ROG")], &strict).viable());
        // a cleric with nothing to hit with
        assert!(!check(&[idx("CLR"), idx("BRD"), idx("ENC")], &r).kills);
    }

    #[test]
    fn fresh_plan_is_16_runs_every_class_exactly_3() {
        let r = Rules { races_after: false, ..Rules::default() };
        let p = plan([0; 16], [0; 16], &[], &r);
        assert!(p.problems.is_empty(), "{:?}", p.problems);
        assert_eq!(p.steps.len(), 16);
        let mut cc = [0u8; 16];
        let mut rc = [0u8; 16];
        for s in &p.steps {
            assert!(s.check.viable(), "{:?}", s);
            for &c in &s.run.classes {
                cc[c] += 1;
            }
            rc[s.run.race] += 1;
        }
        assert!(cc.iter().all(|&c| c == 3), "{cc:?}");
        assert!(rc.iter().all(|&c| c <= 3), "{rc:?}");
        // S then A races get filled first
        assert_eq!(rc[race_idx("Human").unwrap()], 3);
        assert_eq!(rc[race_idx("Ogre").unwrap()], 3);
        // rank 1s first: the first 5 runs carry no penalty
        assert!(p.steps.iter().take(5).all(|s| s.penalty == 0), "{:?}", p.steps.iter().map(|s| s.penalty).collect::<Vec<_>>());
    }

    #[test]
    fn follows_your_own_runs_and_warns() {
        let r = Rules { races_after: false, ..Rules::default() };
        let mut cc = [0u8; 16];
        for c in ["SHD", "BRD", "BER"] {
            cc[idx(c)] = 3;
        }
        // planning a 4th SHD/BRD/BER run warns it goes past rank 3
        let fixed = [Run { classes: [idx("SHD"), idx("BRD"), idx("BER")], race: race_idx("Human").unwrap() }];
        let p = plan(cc, [0; 16], &fixed, &r);
        assert!(p.problems.iter().any(|m| m.contains("past rank 3")), "{:?}", p.problems);
        // a trio with no healing is flagged
        let fixed = [Run { classes: [idx("WIZ"), idx("MAG"), idx("ENC")], race: 0 }];
        let p = plan([0; 16], [0; 16], &fixed, &r);
        assert!(p.problems.iter().any(|m| m.contains("no healing")), "{:?}", p.problems);
    }

    #[test]
    fn warns_when_leftovers_cant_heal() {
        // only casters without healing are left: impossible without going past 3
        let r = Rules { races_after: false, ..Rules::default() };
        let mut cc = [3u8; 16];
        for c in ["WIZ", "MAG", "ENC"] {
            cc[idx(c)] = 2;
        }
        let p = plan(cc, [0; 16], &[], &r);
        assert!(!p.problems.is_empty());
        assert!(p.steps.iter().all(|s| s.check.viable()));
    }

    #[test]
    fn races_after_classes() {
        let r = Rules::default();
        let p = plan([3; 16], [0; 16], &[], &r);
        assert_eq!(p.steps.len(), 48);
        assert!(p.steps.iter().all(|s| s.check.viable() && !s.race_over));
    }

    #[test]
    fn suggests_partners() {
        let r = Rules::default();
        // a Wizard needs healing: the top suggestions all heal or bring a healer along
        let s = suggest(&[idx("WIZ")], [0; 16], &r, 6);
        assert!(!s.is_empty());
        assert!(matches!(CLASSES[s[0].0].heal, Heal::Main | Heal::Carry | Heal::Light), "{s:?}");
        // Wizard + Enchanter: only a healer can finish the trio
        let s = suggest(&[idx("WIZ"), idx("ENC")], [0; 16], &r, 16);
        assert!(s.iter().all(|(c, _)| CLASSES[*c].heal != Heal::None), "{s:?}");
        // classes already at 3 sink below ones that still need ranks
        let mut cc = [0u8; 16];
        cc[idx("CLR")] = 3;
        let s = suggest(&[idx("WIZ"), idx("ENC")], cc, &r, 16);
        let pos = |a: &str| s.iter().position(|(c, _)| *c == idx(a));
        assert!(pos("CLR").unwrap_or(99) > pos("SHM").unwrap_or(0), "{s:?}");
    }

    #[test]
    fn groups_log_events_into_runs() {
        let ev = vec![
            (100, false, "Iksar".to_string(), 1),
            (100, true, "Paladin".to_string(), 1),
            (100, true, "Monk".to_string(), 1),
            (101, true, "Enchanter".to_string(), 1),
            (90000, true, "Bard".to_string(), 2),
        ];
        let runs = runs_from_events(&ev);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].1.len(), 3);
        assert_eq!(runs[0].2, race_idx("Iksar"));
    }
}

#[cfg(test)]
mod show {
    use super::*;
    /// cargo test show_plan -- --ignored --nocapture
    #[test]
    #[ignore]
    fn show_plan() {
        let r = Rules::default();
        let mut cc = [0u8; 16];
        let mut rc = [0u8; 16];
        for c in ["PAL", "MNK", "ENC"] {
            cc[class_idx(c).unwrap()] = 1;
        }
        for c in ["SHD", "BRD", "BER"] {
            cc[class_idx(c).unwrap()] = 2;
        }
        rc[race_idx("Iksar").unwrap()] = 1;
        rc[race_idx("Kerran").unwrap()] = 2;
        for (name, cc, rc) in [("fresh", [0u8; 16], [0u8; 16]), ("example history", cc, rc)] {
            let p = plan(cc, rc, &[], &r);
            println!("--- {name}: {:?}", p.problems);
            for (n, s) in p.steps.iter().enumerate().take(22) {
                println!("{:2} {} {:14} +{}% {:?}", n + 1, trio_text(&s.run.classes), RACES[s.run.race].0, s.penalty as u32 * 10, s.check.notes);
            }
            let total: u32 = p.steps.iter().take(16).map(|s| s.penalty as u32).sum();
            println!("total penalty first 16: {}", total * 10);
            for first in [&["WIZ"][..], &["WIZ", "ENC"][..], &["SHD"][..], &["SHD", "BRD"][..]] {
                let ch: Vec<usize> = first.iter().map(|c| class_idx(c).unwrap()).collect();
                let sg = suggest(&ch, cc, &r, 6);
                println!("  {:?} -> {:?}", first, sg.iter().map(|(c, w)| format!("{} ({w})", CLASSES[*c].abbr)).collect::<Vec<_>>());
            }
        }
    }
}
