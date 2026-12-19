//! Spell slots as the EQL wiki lists them ("1: Increase Attack Speed by 75% (L55)"), turned into the
//! form the stacking rules (stackrules.rs) work on. Used for spells the game's spell file doesn't have
//! (mostly item effects), and shown next to the game file's slots in the stacking checker.
//! Checked against a real log (622 "would not take hold" lines): the game file's slot layout predicted
//! 540 of 547; the wiki's slot numbers alone did worse, because the wiki leaves out filler and
//! stacking-blocker slots and sometimes numbers them differently. With the wiki filling the spells the
//! game file lacks, 580 of 597 matched.
//!
//! How stacking works (EverQuest's rules, which EQL keeps):
//! - Each buff has up to 12 numbered slots, each holding one effect.
//! - Two buffs only conflict where the SAME slot number holds the SAME kind of effect (haste in slot 1
//!   and haste in slot 1). The same effect in different slots stacks.
//! - On a conflict the stronger value wins: a new buff that's at least as strong overwrites the old one,
//!   a weaker one is blocked ("Your spell would not have taken hold").
//! - Some buffs carry explicit rules: "Stacking: Block new spell if slot 3 is effect 'Max Hitpoints'
//!   and < 1100" (kept on the buff that's on), "Stacking: Overwrite existing spell if slot N is ..."
//!   (on the new one).
//! - Songs and spells don't conflict with each other; a snare blocks movement-speed buffs; detrimental
//!   effects (damage over time, slows) follow their own rules - all in stackrules::check.

use crate::stackrules::{Sp, View};
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// "Increase Max Hitpoints by 1100 (L60)" -> "max hitpoints" (the key the effect table uses).
pub fn phrase(text: &str) -> String {
    static R: OnceLock<[regex::Regex; 5]> = OnceLock::new();
    let r = R.get_or_init(|| {
        [
            regex::Regex::new(r"\(L\d+\)").unwrap(),
            regex::Regex::new(r"\bto -?[\d,]+(\.\d+)?%?").unwrap(),
            regex::Regex::new(r"\bby -?[\d,]+(\.\d+)?%?").unwrap(),
            regex::Regex::new(r"-?\d[\d,]*(\.\d+)?").unwrap(),
            regex::Regex::new(r"\s+").unwrap(),
        ]
    });
    let t = r[0].replace_all(text.trim(), "");
    let t = r[1].replace_all(&t, "");
    let t = r[2].replace_all(&t, "");
    let t = r[3].replace_all(&t, "n").to_lowercase();
    let t = t.strip_prefix("increase ").or_else(|| t.strip_prefix("decrease ")).unwrap_or(&t).to_string();
    r[4].replace_all(&t, " ").trim().to_string()
}

/// Effect ids for the wiki's wording (learned by lining the wiki's slots up with the game's spell file).
fn effect_ids() -> &'static HashMap<String, i32> {
    static M: OnceLock<HashMap<String, i32>> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(include_str!("data/wiki_effect_ids.json")).unwrap_or_default())
}

/// The effect id for a slot's text. Wording the table doesn't know gets an id of its own, so the
/// same unknown effect in the same slot of two buffs still conflicts.
pub fn effect_id(text: &str) -> i32 {
    let p = phrase(text);
    if let Some(id) = effect_ids().get(&p) {
        return *id;
    }
    // names used in "Stacking:" rules: 'Max Hitpoints', 'Mana', Strength...
    if let Some(id) = effect_ids().get(&p.trim_matches('\'').to_string()) {
        return *id;
    }
    let mut h: u32 = 2166136261;
    for b in p.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    100_000 + (h % 1_000_000) as i32
}

/// The value in the text: "by 30% (L1) to 55% (L50)" -> 55 (or 30 with `low`), "Decrease ... by 40" -> -40.
fn value_at(text: &str, low: bool) -> i32 {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(r"\b(?:by|to) (-?[\d,]+(?:\.\d+)?)").unwrap());
    let all: Vec<f64> = r.captures_iter(text).filter_map(|c| c[1].replace(',', "").parse::<f64>().ok()).collect();
    let v = if low { all.first() } else { all.last() }.copied().unwrap_or(0.0);
    let v = v.round() as i32;
    if text.trim_start().to_lowercase().starts_with("decrease") { -v.abs() } else { v }
}

#[cfg(test)]
fn value(text: &str) -> i32 {
    value_at(text, false)
}

/// "Stacking: Block new spell if slot 3 is effect 'Max Hitpoints' and < 1100"
/// "Stacking: Overwrite Existing Spell if Slot 2 is Strength and Less Than 30"
/// -> (148 block / 149 overwrite, effect, slot, value)
fn stacking_rule(text: &str) -> Option<(i32, i32, i32, i32)> {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(r"(?i)^Stacking:\s*(Block|Overwrite)\b.*?\bslot (\d+) is (?:effect )?'?([^'<]+?)'? and (?:<|less than) (-?[\d,]+)").unwrap());
    let c = r.captures(text.trim())?;
    let kind = if c[1].eq_ignore_ascii_case("block") { 148 } else { 149 };
    let slot: i32 = c[2].parse().ok()?;
    let eff = effect_id(&c[3]);
    let v: i32 = c[4].replace(',', "").parse().ok()?;
    Some((kind, eff, slot, v))
}

/// Scale the wiki's numbers to the game file's units, so a wiki buff and a game-file buff compare
/// right: armor class is shown at 3/10 of its value, attack speed is kept as 100 + the percent.
fn to_game_units(eff: i32, v: i32) -> i32 {
    match eff {
        1 | 416 => (v as f64 * 10.0 / 3.0).round() as i32,
        11 | 98 => 100 + v,
        _ => v,
    }
}

/// The wiki slot rows for every player spell, saved when this version was built (name -> rows).
fn bundled() -> &'static HashMap<String, Vec<(u8, String)>> {
    static M: OnceLock<HashMap<String, Vec<(u8, String)>>> = OnceLock::new();
    M.get_or_init(|| {
        let raw: HashMap<String, Vec<(u8, String)>> = serde_json::from_str(include_str!("data/wiki_spell_slots.json")).unwrap_or_default();
        raw.into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect()
    })
}

/// Slots looked up while the app runs (spells that aren't in the built-in list, e.g. item effects).
static EXTRA: RwLock<Option<HashMap<String, Vec<(u8, String)>>>> = RwLock::new(None);

pub fn extra_path() -> std::path::PathBuf {
    crate::app_dir().join("eql_spell_slots.json")
}

fn extra_get(k: &str) -> Option<Vec<(u8, String)>> {
    {
        let r = EXTRA.read().ok()?;
        if let Some(m) = r.as_ref() {
            return m.get(k).cloned();
        }
    }
    let m: HashMap<String, Vec<(u8, String)>> = std::fs::read_to_string(extra_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let v = m.get(k).cloned();
    if let Ok(mut w) = EXTRA.write() {
        *w = Some(m);
    }
    v
}

/// Save slots found on the wiki for spells that weren't built in (an empty list = the wiki has none).
pub fn remember(found: Vec<(String, Vec<(u8, String)>)>) {
    let mut m: HashMap<String, Vec<(u8, String)>> = std::fs::read_to_string(extra_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for (k, v) in found {
        m.insert(k.to_lowercase(), v);
    }
    if let Ok(t) = serde_json::to_string(&m) {
        let _ = std::fs::write(extra_path(), t);
    }
    if let Ok(mut w) = EXTRA.write() {
        *w = Some(m);
    }
    if let Ok(mut c) = CACHE.write() {
        *c = None;
    }
}

/// Is this spell's slot list known (built in or looked up), even if it's empty?
pub fn known(name: &str) -> bool {
    let k = name.trim().to_lowercase();
    bundled().contains_key(&k) || extra_get(&k).is_some()
}

pub fn rows(name: &str) -> Option<Vec<(u8, String)>> {
    let k = name.trim().to_lowercase();
    bundled().get(&k).cloned().or_else(|| extra_get(&k)).filter(|v| !v.is_empty())
}

/// Read the slot rows out of a wiki spell page.
pub fn parse_page(wikitext: &str) -> Vec<(u8, String)> {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(r"\{\{SpellSlotRow\w*\s*\|\s*(\d+)\s*\|([^|}]*)").unwrap());
    r.captures_iter(wikitext).filter_map(|c| Some((c[1].parse::<u8>().ok()?, c[2].trim().to_string()))).filter(|x| !x.1.is_empty()).collect()
}

static CACHE: RwLock<Option<HashMap<String, Option<&'static View>>>> = RwLock::new(None);

/// The spell as the stacking rules see it, with the wiki's slots. `game` is the same spell from the
/// game files (for whether it's a song, beneficial, its duration...), if known.
pub fn view(name: &str, game: Option<&Sp>) -> Option<&'static View> {
    // for comparing against the game files alone
    if std::env::var_os("EQLH_NO_WIKI_SLOTS").is_some() {
        return None;
    }
    let k = name.trim().to_lowercase();
    if let Some(v) = CACHE.read().ok().and_then(|c| c.as_ref().and_then(|m| m.get(&k).copied())) {
        return v;
    }
    let made = rows(&k).map(|rows| {
        let mut sp = game.cloned().unwrap_or_else(|| Sp {
            id: -1,
            n: name.trim().to_string(),
            // a buff unless the wiki says it takes something away or holds the target
            g: if rows.iter().any(|(_, t)| {
                let l = t.to_lowercase();
                l.starts_with("decrease hitpoints") || l.starts_with("stun") || l.starts_with("root") || l.starts_with("mesmerize") || l.starts_with("fear") || l.starts_with("charm") || l.contains("attack speed") && l.starts_with("decrease")
            }) {
                0
            } else {
                1
            },
            d: 1,
            f: 0,
            t: 0,
            bard: 0,
            u: 0,
            p: 0,
            cl: vec![],
            c: String::new(),
            k: String::new(),
            e: vec![],
        });
        // which effect sits in which slot: the wiki. How strong it is: the game file's numbers when it
        // has the same effect in the same slot (they scale with level the way the game does, and your
        // logs agree with them - the wiki's amounts are sometimes from another version of a spell);
        // the wiki's own numbers otherwise.
        let game_e = game.map(|g| g.e.clone()).unwrap_or_default();
        // a spell the game file doesn't have is usually an item's effect, and items cast at a set (often
        // low) level: take the low end of "by 2% (L1) to 35% (L49)"
        let low = game.is_none();
        sp.e = rows
            .iter()
            .filter(|(n, _)| *n >= 1)
            .map(|(n, t)| {
                let slot = *n as i32 - 1;
                let (eff, base, limit, formula, max, label) = match stacking_rule(t) {
                    Some((kind, eff, s, v)) => (kind, eff, s, 100, v, if kind == 148 { "StackingBlock".to_string() } else { "StackingOverwrite".to_string() }),
                    None => {
                        let eff = effect_id(t);
                        let v = to_game_units(eff, value_at(t, low));
                        (eff, v, 0, 100, v, t.clone())
                    }
                };
                match game_e.iter().find(|g| g.0 == slot && g.1 == eff) {
                    Some(g) => (slot, eff, g.2, g.3, g.4, g.5, label),
                    None => (slot, eff, base, limit, formula, max, label),
                }
            })
            .collect();
        let v: &'static View = Box::leak(Box::new(View::from_sp(sp, true)));
        v
    });
    if let Ok(mut c) = CACHE.write() {
        c.get_or_insert_with(HashMap::new).insert(k, made);
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_wiki_slots() {
        assert_eq!(phrase("Increase Max Hitpoints by 470 (L60)"), "max hitpoints");
        assert_eq!(phrase("Increase Hitpoints by 9 per tick"), "hitpoints per tick");
        assert_eq!(effect_id("Increase Attack Speed by 75% (L55)"), 11);
        assert_eq!(value("Increase Movement Speed by 30% (L1) to 55% (L50)"), 55);
        assert_eq!(value("Decrease Attack Speed by 49% (L44) to 65% (L60)"), -65);
        assert_eq!(stacking_rule("Stacking: Block new spell if slot 3 is effect 'Max Hitpoints' and < 1100"), Some((148, 69, 3, 1100)));
        assert_eq!(stacking_rule("Stacking: Overwrite Existing Spell if Slot 2 is Strength and Less Than 30").map(|x| (x.0, x.2, x.3)), Some((149, 2, 30)));
        assert_eq!(to_game_units(1, 54), 180);
        assert_eq!(to_game_units(11, -65), 35);
        let rows = parse_page("{{SpellSlotRowSmart | 1 | Increase Movement Speed by 30% (L1) to 55% (L50) | simple = 0 }}");
        assert_eq!(rows, vec![(1, "Increase Movement Speed by 30% (L1) to 55% (L50)".to_string())]);
    }
}
