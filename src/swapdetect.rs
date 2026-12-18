//! Noticing a loadout swap from the log. The game writes nothing when you swap, so the app watches for
//! a spell that your current classes can't have: you memorize it (only spells in your own spell book
//! can be memorized), or you sing a song (casts aren't used: clickies and AAs cast spells of any class). The loadout you've used before (from your /who history) that can have it
//! becomes the "probably on" loadout until your next /who says otherwise.

use super::*;

fn class_idx(abbr: &str) -> Option<usize> {
    character::CLASSES.iter().position(|(a, _)| a.eq_ignore_ascii_case(abbr))
}

/// Can any of these classes have this spell? None when the app doesn't know the spell.
pub fn can_have(classes: &[String], spell: &str) -> Option<bool> {
    let d = stackrules::db();
    let v = d.find(spell)?;
    if v.sp.cl.len() < 16 || v.sp.cl.iter().all(|l| *l >= 255) {
        return None;
    }
    Some(classes.iter().filter_map(|c| class_idx(c)).any(|i| v.sp.cl[i] < 255))
}

/// The spell a line is evidence for: memorizing, or your own cast / song.
pub fn evidence(body: &str) -> Option<&str> {
    let s = body
        .strip_prefix("Beginning to memorize ")
        .or_else(|| body.strip_prefix("You begin singing "))?;
    Some(s.trim_end_matches("...").trim_end_matches('.').trim())
}

/// Your past loadouts (class trios), most recently used first.
pub fn known_trios(chr: &character::CharStats) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    for w in chr.whos.iter().rev() {
        if !w.2.is_empty() && !out.contains(&w.2) {
            out.push(w.2.clone());
        }
    }
    out
}

/// Narrowing down which trio you're on. `cands` is what's still possible since the last spell your
/// current trio couldn't have (empty = no doubt). Returns the trio once only one fits.
pub fn narrow(current: &[String], cands: &mut Vec<Vec<String>>, trios: &[Vec<String>], spell: &str) -> Option<Vec<String>> {
    if current.is_empty() || can_have(current, spell)? {
        return None;
    }
    let fits = |t: &Vec<String>| can_have(t, spell) == Some(true);
    let kept: Vec<Vec<String>> = cands.iter().filter(|t| fits(t)).cloned().collect();
    *cands = if kept.is_empty() { trios.iter().filter(|t| fits(t)).cloned().collect() } else { kept };
    if cands.len() == 1 {
        let one = cands.pop();
        return one;
    }
    None
}

#[cfg(test)]
pub fn swapped_to(current: &[String], trios: &[Vec<String>], spell: &str) -> Option<Vec<String>> {
    narrow(current, &mut Vec::new(), trios, spell)
}

impl App {
    /// The classes you're on: your last /who, unless a later spell says you've swapped since.
    pub(crate) fn cur_classes(&self) -> Vec<String> {
        if self.chr.trio.is_empty() { self.chr.classes.clone() } else { self.chr.trio.clone() }
    }

    /// Level for the classes you're on (each loadout has its own level).
    pub(crate) fn cur_level(&self) -> u32 {
        let c = self.cur_classes();
        if let Some(l) = self.chr.xp_by.get(&c.join("/")).and_then(|x| x.level) {
            return l;
        }
        if c == self.chr.classes {
            return self.chr.level.unwrap_or(0);
        }
        self.chr.whos.iter().rev().find(|w| w.2 == c).map(|w| w.1).unwrap_or(0)
    }

    /// "Probably on ..." note while a guess is newer than your last /who.
    pub(crate) fn swap_note(&self, ui: &mut egui::Ui, pal: &Palette) {
        if self.chr.xp_lost {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("🔁 You've swapped loadouts since your last /who (level {} doesn't fit {})", self.chr.level.unwrap_or(0), self.chr.trio.join("/"))).strong().color(pal.amber));
                ui.label(RichText::new("Type /who in game so experience, gear and buffs follow the right loadout.").small().color(pal.weak));
            });
            return;
        }
        let Some((_, why)) = &self.chr.guess else { return };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("🔁 Probably on {} now", self.chr.trio.join("/"))).strong().color(pal.amber));
            ui.label(RichText::new(format!("(you {why} - your last /who said {}). Type /who to be sure.", self.chr.classes.join("/"))).small().color(pal.weak));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spots_a_swap() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        let shd = s(&["SHD", "BRD", "BER"]);
        let pal = s(&["PAL", "MNK", "ENC"]);
        let trios = vec![shd.clone(), pal.clone()];
        // a bard song while on PAL/MNK/ENC -> the bard loadout
        assert_eq!(evidence("You begin singing Selo's Accelerando."), Some("Selo's Accelerando"));
        assert_eq!(swapped_to(&pal, &trios, "Selo's Accelerando"), Some(shd.clone()));
        // a spell the current trio has: nothing
        assert_eq!(swapped_to(&shd, &trios, "Selo's Accelerando"), None);
        assert_eq!(evidence("Beginning to memorize Improved Invisibility..."), Some("Improved Invisibility"));
    }

    /// Replay the real archive: every /who class change should have been guessed before the /who.
    #[test]
    #[ignore]
    fn real_log_swaps() {
        let p = std::path::PathBuf::from("/mnt/user-data/uploads/Everquest Legends/Logs/archive/eqlog_Aylia_freeport_2026-08-10_to_2026-12-15.txt.gz");
        let text = crate::logarchive::read_log(&p).unwrap();
        let mut chr = character::CharStats { name: "Aylia".into(), ..Default::default() };
        // trios known up front (as they would be after a while)
        for line in text.lines() {
            if let (Some(t), Some(b)) = (lockouts::log_time(line), line.split_once("] ").map(|x| x.1)) {
                chr.feed(t, b);
            }
        }
        let trios = known_trios(&chr);
        let mut cur: Vec<String> = vec![];
        let mut guess: Option<Vec<String>> = None;
        let mut cands: Vec<Vec<String>> = vec![];
        let (mut right, mut wrong, mut missed, mut item_t) = (0, 0, 0, 0i64);
        let mut c2 = character::CharStats { name: "Aylia".into(), ..Default::default() };
        for line in text.lines() {
            let (Some(t), Some(b)) = (lockouts::log_time(line), line.split_once("] ").map(|x| x.1)) else { continue };
            let before = c2.classes.clone();
            c2.feed(t, b);
            if c2.classes != before && !c2.classes.is_empty() {
                if !before.is_empty() {
                    println!("{} WHO {:?}", &line[..26], c2.classes);
                    match &guess {
                        Some(g) if *g == c2.classes => right += 1,
                        Some(_) => wrong += 1,
                        None => missed += 1,
                    }
                }
                cur = c2.classes.clone();
                guess = None;
                cands.clear();
                continue;
            }
            if b.starts_with("Your ") && (b.ends_with(" shimmers briefly.") || b.contains("(Exaltation)")) {
                item_t = t;
                continue;
            }
            if let Some(sp) = evidence(b) {
                if !b.starts_with("Beginning") && t - item_t <= 1 {
                    continue;
                }
                let now = guess.clone().unwrap_or(cur.clone());
                if let Some(to) = narrow(&now, &mut cands, &trios, sp) {
                    println!("{} on {:?} spell {sp:?} -> {:?}", &line[..26], now, to);
                    guess = Some(to);
                }
            }
        }
        println!("class changes guessed right {right}, wrong {wrong}, missed {missed}");
    }
}
