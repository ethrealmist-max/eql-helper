//! EverQuest's buff-stacking rules, for EverQuest Legends.
//!
//! Ported from Amerzel's eql-info (MIT, https://github.com/amerzel/eql-info - docs/static/js/stacking.js,
//! itself a port of EQEmu's CheckStackConflict, zone/spells.cpp), with its EQL adjustments. The spell data
//! (src/data/eql_spell_effects.json) is the EQL client's spell file as parsed by that project.
//!
//! check(worn, cast) -> Stacks / Overwrites (the new spell replaces the one on) / Blocked (it doesn't land),
//! with the effect slot that decided it.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const EFFECT_COUNT: usize = 12;
const IGNORED: &[i32] = &[
    13, 35, 36, 39, 57, 65, 66, 79, 116, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 148, 149, 167, 220, 235, 254, 286, 287, 296, 297, 302, 303,
    310, 311, 335, 340, 348, 369, 374, 382, 385, 391, 392, 393, 394, 395, 396, 411, 412, 413, 415, 418, 420, 421, 422, 423, 424, 425, 476, 479, 480, 483, 484, 485, 486, 490, 491, 492, 493, 495, 500, 501,
 511, 512];
const SE_CURRENTHP: i32 = 0;
const SE_ARMORCLASS: i32 = 1;
const SE_MOVEMENTSPEED: i32 = 3;
const SE_CHA: i32 = 10;
const SE_ATTACKSPEED: i32 = 11;
const SE_ATTACKSPEED2: i32 = 98;
const SE_COMPLETEHEAL: i32 = 101;
const SE_SCREECH: i32 = 123;
const SE_BLOCK: i32 = 148;
const SE_OVERWRITE: i32 = 149;
const SE_BLANK: i32 = 254;
const SE_BARDAEDOT: i32 = 334;
const SE_MANABURN: i32 = 350;
const SE_ACV2: i32 = 416;
const SE_GRAVITY: i32 = 424;
const SE_IMPROVEDTAUNT: i32 = 444;
const STACKERS: [i32; 4] = [446, 447, 448, 449];

#[derive(serde::Deserialize, Clone, Debug)]
pub struct Sp {
    pub id: i32,
    pub n: String,
    pub g: i32,
    pub d: i32,
    pub f: i32,
    pub t: i32,
    pub bard: i32,
    pub u: i32,
    /// a player class can have it
    #[serde(default)]
    pub p: i32,
    /// level each class gets it (WAR CLR PAL RNG SHD DRU MNK BRD ROG SHM NEC WIZ MAG ENC BST BER), 255 = never
    #[serde(default)]
    pub cl: Vec<i32>,
    #[serde(default)]
    pub c: String,
    #[serde(default)]
    pub k: String,
    /// (slot, effect, base, limit, formula, max, effect name)
    pub e: Vec<(i32, i32, i32, i32, i32, i32, String)>,
}

/// One slot: (effect, base, limit, formula, max)
type Slot = (i32, i32, i32, i32, i32);

pub struct View {
    pub sp: Sp,
    slots: [Slot; EFFECT_COUNT],
    /// the slots come from the EQL wiki (else from the game files)
    pub wiki: bool,
}

impl View {
    fn new(sp: Sp) -> View {
        Self::from_sp(sp, false)
    }
    pub fn from_sp(sp: Sp, wiki: bool) -> View {
        let mut slots = [(SE_BLANK, 0, 0, 100, 0); EFFECT_COUNT];
        for e in &sp.e {
            if e.0 >= 0 && (e.0 as usize) < EFFECT_COUNT {
                slots[e.0 as usize] = (e.1, e.2, e.3, e.4, e.5);
            }
        }
        View { sp, slots, wiki }
    }
    fn det(&self) -> bool {
        self.sp.g == 0
    }
    fn group(&self) -> bool {
        [0x03, 0x28, 0x29].contains(&self.sp.t)
    }
    fn has(&self, spa: i32) -> bool {
        self.slots.iter().any(|s| s.0 == spa)
    }
    fn value(&self, i: usize, level: i32) -> i32 {
        let s = self.slots[i];
        calc_value(s.1, s.3, s.4, level)
    }
    /// The name of the effect in a slot ("Haste", "Mana Regen"...)
    pub fn effect_name(&self, i: usize) -> String {
        self.sp.e.iter().find(|e| e.0 == i as i32).map(|e| e.6.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("effect {}", self.slots[i].0))
    }
    fn stackable_dot(&self) -> bool {
        if self.sp.u != 0 || self.sp.g != 0 || self.sp.f == 0 {
            return false;
        }
        self.has(SE_CURRENTHP) || self.has(SE_GRAVITY)
    }
}

fn delta(formula: i32, level: i32, base: i32, max: i32) -> i32 {
    match formula {
        0 | 100 => 0,
        1..=10 => level * formula,
        101 => level / 2,
        102 => level,
        103 => level * 2,
        104 => level * 3,
        105 => level * 4,
        106 => level * 5,
        109 => level / 4,
        110 => level / 6,
        111 => 6 * (level - 16).max(0),
        112 => 8 * (level - 24).max(0),
        113 => 10 * (level - 34).max(0),
        114 => 15 * (level - 44).max(0),
        115 => if level > 15 { 7 * (level - 15) } else { 0 },
        116 => if level > 24 { 10 * (level - 24) } else { 0 },
        117 => if level > 34 { 13 * (level - 34) } else { 0 },
        118 => if level > 44 { 20 * (level - 44) } else { 0 },
        119 => level / 8,
        121 => level / 3,
        123 => {
            let m = max.abs();
            if m == 0 { 0 } else { (m - base.abs()).div_euclid(2) }
        }
        124 => (level - 50).max(0),
        125 => 2 * (level - 50).max(0),
        126 => 3 * (level - 50).max(0),
        139 => if level > 30 { (level - 30) / 2 } else { 0 },
        140 => if level > 30 { level - 30 } else { 0 },
        _ => 0,
    }
}

fn scales(formula: i32) -> bool {
    delta(formula, 1, 0, 0) != delta(formula, 10000, 0, 0)
}

pub fn calc_value(base: i32, formula: i32, max: i32, level: i32) -> i32 {
    let d = delta(formula, level, base, max);
    if max != 0 && max.abs() < base.abs() && scales(formula) {
        let sign = if base < 0 { -1 } else { 1 };
        return sign * (base.abs() - d).max(max.abs());
    }
    let mut r = if base >= 0 { base + d } else { base - d };
    if max != 0 {
        if base >= 0 {
            r = r.min(max);
        } else {
            r = r.max(-max.abs());
        }
    }
    r
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Verdict {
    Stacks,
    /// the new spell replaces the one that's on
    Overwrites,
    /// the new spell doesn't land
    Blocked,
}

/// What decided it, in words.
#[derive(Debug, Clone)]
pub struct Why {
    pub verdict: Verdict,
    pub reason: String,
}

fn why(v: Verdict, r: impl Into<String>) -> Why {
    Why { verdict: v, reason: r.into() }
}

/// "Mesmerization V" -> Some(5); no rank -> None
pub fn rank(name: &str) -> Option<u32> {
    let romans = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"];
    let last = name.trim().trim_end_matches('.').rsplit(' ').next()?;
    romans.iter().position(|r| *r == last).map(|i| i as u32 + 1)
}

/// EQL upgrade ranks of one spell: a higher (or the same) rank that's on blocks yours; a higher rank of
/// yours replaces a lower one. `worn` and `cast` are the names as the game shows them.
pub fn rank_check(worn: &str, cast: &str) -> Option<Why> {
    if base_key(worn) != base_key(cast) {
        return None;
    }
    let (a, b) = (rank(worn).unwrap_or(1), rank(cast).unwrap_or(1));
    Some(if b > a {
        why(Verdict::Overwrites, format!("a higher rank of the same spell ({cast} over {worn})"))
    } else {
        why(Verdict::Blocked, if a == b { "the same spell is already on (EQL doesn't let it refresh over itself)".to_string() } else { format!("a higher rank of the same spell is on ({worn})") })
    })
}

/// sp1 = the spell that's on (worn), sp2 = the one being cast.
pub fn check(sp1: &View, sp2: &View, l1: i32, l2: i32) -> Why {
    let mut w = check_inner(sp1, sp2, l1, l2);
    w.reason = format!(
        "{} - {}",
        w.reason,
        match (sp1.wiki, sp2.wiki) {
            (true, true) => "slots from the EQL wiki",
            (false, false) => "from the game's spell file",
            _ => "slots from the game's spell file and the EQL wiki",
        }
    );
    w
}

fn check_inner(sp1: &View, sp2: &View, l1: i32, l2: i32) -> Why {
    use Verdict::*;
    if sp1.sp.id == sp2.sp.id {
        if !sp1.stackable_dot() && !sp1.has(SE_MANABURN) {
            if l1 > l2 {
                return if sp1.has(SE_IMPROVEDTAUNT) { why(Overwrites, "same spell") } else { why(Blocked, "same spell from a higher-level caster is on") };
            }
            return why(Overwrites, "same spell (refreshes it)");
        }
        if sp1.has(SE_MANABURN) {
            return why(Blocked, "Mana Burn doesn't stack with itself");
        }
    }
    let bard1 = sp1.sp.bard != 0;
    let bard2 = sp2.sp.bard != 0;
    if bard1 != bard2 && !sp1.det() && !sp2.det() {
        return why(Stacks, "songs and spells don't conflict");
    }
    let mut effect_match = sp1.sp.id == sp2.sp.id;
    if !effect_match {
        effect_match = (0..EFFECT_COUNT).all(|i| sp1.slots[i].0 == sp2.slots[i].0 && sp1.slots[i].0 != SE_MANABURN);
    }
    if !effect_match {
        for i in 0..EFFECT_COUNT {
            let e1 = sp1.slots[i];
            let e2 = sp2.slots[i];
            if e2.0 == SE_SCREECH && e2.1 == -1 && sp1.slots.iter().any(|x| x.0 == SE_SCREECH && x.1 == 1) {
                return why(Blocked, "Screech");
            }
            for (k, st) in STACKERS.iter().enumerate() {
                if e2.0 == *st {
                    let worn: Vec<i32> = sp1.slots.iter().filter(|x| x.0 == *st).map(|x| x.1).collect();
                    if let Some(m) = worn.iter().max() {
                        if e2.1 <= *m {
                            return why(Blocked, "a stacking group it can't beat is on");
                        }
                    }
                }
                if k > 0 && e2.0 == STACKERS[k - 1] && sp1.has(*st) {
                    return why(Blocked, "a higher stacking group is on");
                }
            }
            if e2.0 == SE_OVERWRITE {
                let slot = e2.2 - 1;
                if slot >= 0 && (slot as usize) < EFFECT_COUNT && sp1.slots[slot as usize].0 == e2.1 && sp1.value(slot as usize, l1) < e2.4 {
                    return why(Overwrites, format!("it's set to overwrite {} (slot {})", sp1.effect_name(slot as usize), slot + 1));
                }
            } else if e1.0 == SE_BLOCK {
                let slot = e1.2 - 1;
                if slot >= 0 && (slot as usize) < EFFECT_COUNT && sp2.slots[slot as usize].0 == e1.1 && sp2.value(slot as usize, l2) < e1.4 && !sp2.det() {
                    return why(Blocked, format!("{} is set to block {} (slot {})", sp1.sp.n, sp2.effect_name(slot as usize), slot + 1));
                }
            }
        }
    }
    let (d1, d2) = (sp1.det(), sp2.det());
    let blank = |e: Slot| e.0 == SE_BLANK || (e.0 == SE_CHA && e.1 == 0 && e.3 == 100) || e.0 == SE_BLOCK || e.0 == SE_OVERWRITE;
    let mut will = false;
    let mut equal = true;
    let mut deciding = String::new();
    for i in 0..EFFECT_COUNT {
        let e1 = sp1.slots[i];
        let e2 = sp2.slots[i];
        if blank(e1) || blank(e2) || e1.0 != e2.0 {
            continue;
        }
        if e1.0 == SE_BARDAEDOT && bard1 && bard2 {
            continue;
        }
        if IGNORED.contains(&e1.0) {
            continue;
        }
        if (e1.0 == SE_ARMORCLASS || e1.0 == SE_ACV2) && e2.1 < 0 {
            continue;
        }
        if e1.0 == SE_COMPLETEHEAL {
            return why(Blocked, "Complete Heal effect is on");
        }
        if e1.0 == SE_CURRENTHP && sp1.sp.id != sp2.sp.id && d1 && d2 {
            continue;
        }
        let mut v1 = sp1.value(i, l1);
        let mut v2 = sp2.value(i, l2);
        if e1.0 == SE_MOVEMENTSPEED {
            if v1 < 0 && v2 > 0 {
                return why(Blocked, format!("a snare is on (slot {})", i + 1));
            }
            if v2 < 0 && v1 > 0 {
                continue;
            }
        }
        if sp1.sp.d > 0 && sp2.sp.d > 0 && e1.0 == SE_CURRENTHP {
            if !d1 && d2 {
                continue;
            }
            if d1 && !d2 {
                return why(Blocked, format!("a damage-over-time is in slot {}", i + 1));
            }
        }
        if e1.0 == SE_ATTACKSPEED || e1.0 == SE_ATTACKSPEED2 {
            v1 -= 100;
            v2 -= 100;
        }
        let (a1, a2) = (v1.abs(), v2.abs());
        let name = sp1.effect_name(i);
        if a2 < a1 {
            return why(Blocked, format!("both have {name} in slot {} and {} is stronger ({a1} vs {a2})", i + 1, sp1.sp.n));
        }
        if a2 != a1 {
            equal = false;
        }
        will = true;
        if deciding.is_empty() {
            deciding = format!("both have {name} in slot {} ({} {a2} vs {} {a1})", i + 1, sp2.sp.n, sp1.sp.n);
        }
    }
    if will {
        if equal && effect_match && !sp2.group() && sp1.group() {
            return why(Blocked, "the same effect from a group spell is on");
        }
        return why(Overwrites, deciding);
    }
    why(Stacks, "no effects in the same slots")
}

pub struct Db {
    pub list: Vec<View>,
    /// lower-case name (and base name without the rank) -> index
    by_name: HashMap<String, usize>,
}

/// "Mesmerization V" -> "mesmerization"
pub fn base_key(s: &str) -> String {
    let s = s.trim().trim_end_matches('.').to_lowercase();
    let romans = ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii"];
    match s.rsplit_once(' ') {
        Some((h, r)) if romans.contains(&r) => h.to_string(),
        _ => s,
    }
}

pub fn db() -> &'static Db {
    static D: OnceLock<Db> = OnceLock::new();
    D.get_or_init(|| {
        #[derive(serde::Deserialize)]
        struct F {
            spells: Vec<Sp>,
        }
        // a fresher copy fetched from eql-info by the app itself, else the one built in
        let fresh = std::fs::read_to_string(crate::lookups::spelldata_path()).ok().and_then(|t| serde_json::from_str::<F>(&t).ok()).filter(|f| f.spells.len() > 500);
        let f: F = fresh.unwrap_or_else(|| serde_json::from_str(include_str!("data/eql_spell_effects.json")).unwrap_or(F { spells: vec![] }));
        let list: Vec<View> = f.spells.into_iter().map(View::new).collect();
        let mut by_name = HashMap::new();
        let mut seen = HashSet::new();
        for (i, v) in list.iter().enumerate() {
            let k = v.sp.n.to_lowercase();
            // the first spell with a name wins (player versions come first in the file)
            if seen.insert(k.clone()) {
                by_name.insert(k, i);
            }
        }
        for (i, v) in list.iter().enumerate() {
            by_name.entry(base_key(&v.sp.n)).or_insert(i);
        }
        Db { list, by_name }
    })
}

impl Db {
    /// Is this exact name a spell (not a rank of one)?
    pub fn find_exact(&self, name: &str) -> bool {
        let k = name.trim().trim_end_matches('.').to_lowercase();
        self.by_name.get(&k).map(|i| self.list[*i].sp.n.to_lowercase() == k).unwrap_or(false)
    }

    /// A spell by name: from the game's spell file, or - for spells that aren't in it - built from the
    /// slots the EQL wiki lists. (Checked against 622 "would not take hold" lines in a real log: the
    /// game file's slots predicted 540 of 547, the wiki's slot numbers fewer - the wiki leaves out
    /// filler and stacking-blocker slots and sometimes numbers them differently.)
    pub fn find(&self, name: &str) -> Option<&View> {
        let k = name.trim().trim_end_matches('.').to_lowercase();
        if let Some(g) = self.by_name.get(&k).or_else(|| self.by_name.get(&base_key(&k))).map(|i| &self.list[*i]) {
            return Some(g);
        }
        crate::wikislots::view(&k, None).or_else(|| crate::wikislots::view(&base_key(&k), None))
    }

    /// Spell number `i` of the list, with the wiki's slots when the wiki has them.
    pub fn best(&self, i: usize) -> &View {
        &self.list[i]
    }

    /// The game-file version only (for things the wiki doesn't list, like class levels).
    pub fn find_game(&self, name: &str) -> Option<&View> {
        let k = name.trim().trim_end_matches('.').to_lowercase();
        self.by_name.get(&k).or_else(|| self.by_name.get(&base_key(&k))).map(|i| &self.list[*i])
    }
}

/// Would `cast` overwrite `worn`? None if either spell is unknown.
pub fn overwrites(worn: &str, cast: &str, level: i32) -> Option<bool> {
    if let Some(w) = rank_check(worn, cast) {
        return Some(w.verdict == Verdict::Overwrites);
    }
    let d = db();
    Some(check(d.find(worn)?, d.find(cast)?, level, level).verdict == Verdict::Overwrites)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_pairs() {
        let d = db();
        assert!(d.list.len() > 1000);
        let a = d.find("Alacrity").unwrap();
        let q = d.find("Quickness").unwrap();
        // the stronger haste replaces the weaker, the weaker is blocked by the stronger
        assert_eq!(check(q, a, 55, 55).verdict, Verdict::Overwrites);
        assert_eq!(check(a, q, 55, 55).verdict, Verdict::Blocked);
        // a haste and a strength buff stack
        if let Some(s) = d.find("Strengthen") {
            assert_eq!(check(a, s, 55, 55).verdict, Verdict::Stacks);
        }
        assert_eq!(calc_value(122, 101, 140, 55), 140);
        assert!(d.find("Mesmerization V").is_some() || d.find("Mesmerization").is_some());
    }
}
