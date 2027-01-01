//! Damage meter, fight history and kill tracker - all from your log.
//!
//! Every damage, miss, heal and kill line is turned into an event. Events against one enemy make a
//! fight; it ends when the enemy dies (or after 30 s with nothing happening). Finished fights are kept
//! (eql_fights.json) with a full breakdown: who did what with which attack or spell, what the enemy did
//! back, who healed, and what you looted from it.

use super::*;
use regex::Regex;
use std::sync::OnceLock;

/// An encounter ends after this many seconds with no hits (unless you change it), or 2 s after
/// everything in it has died. Gaps inside real fights are almost always 6 s or less (DoTs tick every 6).
pub const GAP: i64 = 10;

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct How {
    pub dmg: u64,
    pub hits: u32,
    pub crits: u32,
    pub misses: u32,
    pub max: u32,
    /// melee / spell / damage shield / damage over time / heal
    #[serde(default)]
    pub kind: String,
    /// when each one landed and for how much (for the dots on the fight graph)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub at: Vec<(i64, u32)>,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Who {
    pub dmg: u64,
    pub hits: u32,
    pub crits: u32,
    pub misses: u32,
    pub max: u32,
    pub first: i64,
    pub last: i64,
    pub how: BTreeMap<String, How>,
}

impl Who {
    fn add(&mut self, t: i64, amt: u32, how: &str, kind: &str, crit: bool) {
        if self.first == 0 {
            self.first = t;
        }
        self.last = t;
        self.dmg += amt as u64;
        self.hits += 1;
        self.max = self.max.max(amt);
        if crit {
            self.crits += 1;
        }
        let h = self.how.entry(how.to_string()).or_default();
        h.dmg += amt as u64;
        h.hits += 1;
        if h.at.len() < 5000 {
            h.at.push((t, amt));
        }
        h.max = h.max.max(amt);
        if crit {
            h.crits += 1;
        }
        if h.kind.is_empty() {
            h.kind = kind.to_string();
        }
    }
    fn miss(&mut self, t: i64, how: &str) {
        if self.first == 0 {
            self.first = t;
        }
        self.last = t;
        self.misses += 1;
        let h = self.how.entry(how.to_string()).or_default();
        h.misses += 1;
        if h.kind.is_empty() {
            h.kind = "melee".into();
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Fight {
    pub enemy: String,
    pub zone: String,
    pub start: i64,
    pub end: i64,
    pub killed: bool,
    #[serde(default)]
    pub killer: String,
    /// you died to it
    #[serde(default)]
    pub died: bool,
    /// who damaged the enemy
    pub dealt: BTreeMap<String, Who>,
    /// who the enemy damaged ("You", group members)
    pub taken: BTreeMap<String, Who>,
    /// healing during the fight, by healer (how = spell)
    pub heals: BTreeMap<String, Who>,
    #[serde(default)]
    pub loot: Vec<String>,
    /// copper
    #[serde(default)]
    pub coin: u64,
    /// the encounter it was part of (the encounter's start time); 0 = its own
    #[serde(default)]
    pub enc: i64,
    /// second by second: (time, damage done, damage taken, healing) - for the graph
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tl: Vec<(i64, u32, u32, u32)>,
}

impl Fight {
    /// Healing split into your side's and the enemies' (mobs healing themselves or each other).
    /// Your side = you, anyone who hit the mobs or was hit by them, and pets of those.
    pub fn split_heals(&self) -> (BTreeMap<String, Who>, BTreeMap<String, Who>) {
        let ours = |k: &str| {
            k == ME
                // a player: one capitalised word (a group cleric who only healed still counts)
                || (!k.contains(' ') && k.chars().next().map(|c| c.is_uppercase()).unwrap_or(false))
                || self.dealt.contains_key(k)
                || self.taken.contains_key(k)
                || pet_owner(k).map(|o| o == ME || self.dealt.contains_key(o) || self.taken.contains_key(o)).unwrap_or(false)
        };
        let (mut a, mut b) = (BTreeMap::new(), BTreeMap::new());
        for (k, w) in &self.heals {
            if ours(k) && !k.eq_ignore_ascii_case(&self.enemy) {
                a.insert(k.clone(), w.clone());
            } else {
                b.insert(k.clone(), w.clone());
            }
        }
        (a, b)
    }

    /// Add to the graph: which = 0 damage done, 1 damage taken, 2 healing.
    pub fn tick(&mut self, t: i64, which: usize, amt: u32) {
        let i = match self.tl.iter().rposition(|x| x.0 == t) {
            Some(i) => i,
            None => {
                // keep it in time order (lines arrive in order, so this is nearly always the end)
                let pos = self.tl.iter().rposition(|x| x.0 < t).map(|p| p + 1).unwrap_or(0);
                self.tl.insert(pos, (t, 0, 0, 0));
                pos
            }
        };
        let e = &mut self.tl[i];
        match which {
            0 => e.1 = e.1.saturating_add(amt),
            1 => e.2 = e.2.saturating_add(amt),
            _ => e.3 = e.3.saturating_add(amt),
        }
    }
    fn absorb_tl(&mut self, o: &Fight) {
        for &(t, a, b, c) in &o.tl {
            self.tick(t, 0, a);
            self.tick(t, 1, b);
            self.tick(t, 2, c);
        }
    }
}

impl Who {
    fn absorb(&mut self, o: &Who) {
        if self.first == 0 || (o.first != 0 && o.first < self.first) {
            self.first = o.first;
        }
        self.last = self.last.max(o.last);
        self.dmg += o.dmg;
        self.hits += o.hits;
        self.crits += o.crits;
        self.misses += o.misses;
        self.max = self.max.max(o.max);
        for (k, h) in &o.how {
            let e = self.how.entry(k.clone()).or_default();
            e.at.extend(h.at.iter().copied());
            e.dmg += h.dmg;
            e.hits += h.hits;
            e.crits += h.crits;
            e.misses += h.misses;
            e.max = e.max.max(h.max);
            if e.kind.is_empty() {
                e.kind = h.kind.clone();
            }
        }
    }
}

/// The fights that count for an encounter: enemy pets left out unless you switched them on for it.
/// Returns (counted, how many enemy-pet fights were left out).
pub fn counted<'a>(fs: &[&'a Fight], pets_on: &BTreeSet<i64>) -> (Vec<&'a Fight>, usize) {
    let enc = fs.first().map(|f| f.enc).unwrap_or(0);
    let on = enc != 0 && pets_on.contains(&enc);
    let keep: Vec<&Fight> = fs.iter().copied().filter(|f| on || !is_enemy_pet(&f.enemy)).collect();
    // a fight that's only enemy pets: show it anyway
    if keep.is_empty() {
        return (fs.to_vec(), 0);
    }
    let left = fs.len() - keep.len();
    (keep, left)
}

/// An encounter as one fight: what counts (see `counted`), plus the loot and coin from every mob in it.
pub fn encounter_fight(all: &[&Fight], pets_on: &BTreeSet<i64>) -> Fight {
    let (fs, _) = counted(all, pets_on);
    let mut m = merged(&fs);
    for f in all {
        if !fs.iter().any(|x| std::ptr::eq(*x, *f)) {
            m.loot.extend(f.loot.iter().cloned());
            m.coin += f.coin;
        }
    }
    m
}

/// Several mobs' fights as one: everyone's damage to all of them, from the first hit to the last.
pub fn merged(fs: &[&Fight]) -> Fight {
    let mut m = Fight::default();
    if fs.len() == 1 {
        let mut f = fs[0].clone();
        if !is_enemy_pet(&f.enemy) {
            f.heals.retain(|k, _| !is_enemy_pet(k));
        }
        return f;
    }
    let mut names: BTreeMap<String, u32> = BTreeMap::new();
    for f in fs {
        *names.entry(f.enemy.clone()).or_insert(0) += 1;
        if m.start == 0 || f.start < m.start {
            m.start = f.start;
        }
        m.end = m.end.max(f.end);
        if m.zone.is_empty() {
            m.zone = f.zone.clone();
        }
        for (k, w) in &f.dealt {
            m.dealt.entry(k.clone()).or_default().absorb(w);
        }
        for (k, w) in &f.taken {
            m.taken.entry(k.clone()).or_default().absorb(w);
        }
        for (k, w) in &f.heals {
            m.heals.entry(k.clone()).or_default().absorb(w);
        }
        m.absorb_tl(f);
        m.loot.extend(f.loot.iter().cloned());
        m.coin += f.coin;
        m.died |= f.died;
        m.enc = f.enc;
    }
    // a mob pet healing its master is the pet's doing: only shown when the pets are counted
    if !fs.iter().any(|f| is_enemy_pet(&f.enemy)) {
        m.heals.retain(|k, _| !is_enemy_pet(k));
    }
    m.killed = fs.iter().all(|f| f.killed);
    m.killer = ME.into();
    let mut nv: Vec<(String, u32)> = names.into_iter().collect();
    nv.sort_by(|a, b| b.1.cmp(&a.1));
    m.enemy = nv.iter().map(|(n, c)| if *c > 1 { format!("{n} ×{c}") } else { n.clone() }).collect::<Vec<_>>().join(", ");
    m
}

impl Fight {
    pub fn secs(&self) -> i64 {
        (self.end - self.start + 1).max(1)
    }
    pub fn total(&self) -> u64 {
        self.dealt.values().map(|w| w.dmg).sum()
    }
    pub fn mine(&self) -> u64 {
        self.dealt.get(ME).map(|w| w.dmg).unwrap_or(0)
    }
    pub fn dps(&self, dmg: u64) -> f64 {
        dmg as f64 / self.secs() as f64
    }
    pub fn taken_by_me(&self) -> u64 {
        self.taken.get(ME).map(|w| w.dmg).unwrap_or(0)
    }
}

/// How you show up in the breakdowns.
pub const ME: &str = "You";

/// A fight summary to paste: one line for /gsay, or a small table for Discord. Top 6 by damage.
pub fn share_text(f: &Fight, me: &str, discord: bool, owners: &BTreeMap<String, String>) -> String {
    let total = f.total().max(1);
    let label = |k: &String| -> String {
        if k == ME && !me.is_empty() {
            return me.to_string();
        }
        match owners.get(&k.to_lowercase()).cloned().or_else(|| pet_owner(k).map(|s| s.to_string())) {
            Some(o) => format!("{k} ({o}'s pet)"),
            None => k.clone(),
        }
    };
    let mut rows: Vec<(String, u64)> = f.dealt.iter().map(|(k, w)| (label(k), w.dmg)).filter(|r| r.1 > 0).collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1));
    let secs = f.secs().max(1);
    let head = format!("{} in {}s - {} dmg, {:.0} DPS{}", f.enemy, secs, num(total), total as f64 / secs as f64, if f.died { " (died)" } else { "" });
    if discord {
        let mut t = format!("**{head}**\n```\n");
        for (n, d) in rows.iter().take(6) {
            t.push_str(&format!("{:<16} {:>9}  {:>6.0} DPS  {:>3.0}%\n", n, num(*d), *d as f64 / secs as f64, *d as f64 * 100.0 / total as f64));
        }
        t.push_str("```");
        t
    } else {
        let parts: Vec<String> = rows.iter().take(6).map(|(n, d)| format!("{n} {} ({:.0}%)", num(*d), *d as f64 * 100.0 / total as f64)).collect();
        format!("/gsay {head}: {}", parts.join(", "))
    }
}

/// "Innoruuk`s Chosen says, 'My leader is Technicz.'" -> ("Innoruuk`s Chosen", "Technicz")
pub fn leader_line(body: &str) -> Option<(String, String)> {
    let (pet, rest) = body.split_once(" says, '")?;
    let owner = rest.strip_prefix("My leader is ")?.trim_end_matches('\'').trim_end_matches('.').trim();
    let pet = pet.trim();
    (!pet.is_empty() && !owner.is_empty() && !owner.contains(' ')).then(|| (pet.to_string(), owner.to_string()))
}

/// "Kaora`s warder" -> Some("Kaora") (a player's pet)
pub fn pet_owner(name: &str) -> Option<&str> {
    let (o, _) = name.split_once("`s ").or_else(|| name.split_once("'s "))?;
    (!o.contains(' ') && o.chars().next().map(|c| c.is_uppercase()).unwrap_or(false)).then_some(o)
}

/// A mob's pet: "Harbinger Freglor pet", "Dar ghoul knight pet" (EQL names an NPC's pet after it).
/// "a coerced Erudite pet" is an ordinary mob (it has "a" in front), and players' pets
/// ("Kaora`s warder", one-word pet names) are on your side, not this.
pub fn is_enemy_pet(name: &str) -> bool {
    let l = name.trim().to_lowercase();
    if l.starts_with("a ") || l.starts_with("an ") || l == "pet" {
        return false;
    }
    if l.ends_with(" pet") {
        return true;
    }
    // "a goblin`s pet" kind of names, when the owner isn't a player
    (name.contains("`s ") || name.contains("'s ")) && pet_owner(name).is_none() && (l.ends_with("pet") || l.ends_with("familiar") || l.ends_with("servant"))
}

/// How many ordinary fights the history keeps (the newest).
pub const KEEP_FIGHTS: usize = 500;
/// How many fights from named or raid encounters it keeps.
pub const KEEP_SPECIAL: usize = 5000;

/// A named mob or a raid boss (from the EQL wiki's raid list).
pub fn is_special(enemy: &str) -> bool {
    static RAIDS: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    let raids = RAIDS.get_or_init(|| crate::lockouts::parse_raids(crate::lockouts::BUILTIN_RAIDS).into_iter().map(|r| r.name.to_lowercase()).collect());
    is_named(enemy) || raids.contains(&enemy.trim().to_lowercase())
}

/// A named mob: every word capitalised and no "a"/"an" in front ("Grachnist the Destroyer", "Tolapumj").
pub fn is_named(name: &str) -> bool {
    let n = name.trim();
    let l = n.to_lowercase();
    if l.starts_with("a ") || l.starts_with("an ") || n.is_empty() {
        return false;
    }
    n.split_whitespace().all(|w| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        w.is_empty() || ["the", "of", "a", "an", "in", "and"].contains(&w) || w.chars().next().map(|c| c.is_uppercase()).unwrap_or(true)
    })
}

/// One thing that happened.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// attacker, target, amount, how, kind, crit
    Dmg(String, String, u32, String, &'static str, bool),
    /// attacker, target, how
    Miss(String, String, String),
    /// healer, target, amount, spell
    Heal(String, String, u32, String),
    /// victim, killer ("You" if you)
    Slain(String, String),
    /// you died, killed by
    Died(String),
    Zone(String),
    /// item, from whose corpse
    Loot(String, String),
    Coin(u64),
}

fn rx(p: &str) -> Regex {
    Regex::new(p).unwrap()
}

const VERBS: &str = "hits|hit|slashes|pierces|crushes|kicks|bashes|punches|strikes|bites|claws|mauls|gores|stings|smashes|slices|cleaves|shoots|backstabs|frenzies on|rends|slams|reaves|smites|burns|stabs|whips|bludgeons|chops";

/// A log line body (after the "[time] ") -> what happened. `me` is your character name.
pub fn parse(body: &str, me: &str) -> Option<Event> {
    static R: OnceLock<Vec<Regex>> = OnceLock::new();
    let r = R.get_or_init(|| {
        vec![
            // 0 You slash a goblin for 12 points of damage. (Critical)
            rx(r"^You (\w+(?: on)?) (.+?) for (\d+) points? of damage\.(.*)$"),
            // 1 You hit a goblin for 50 points of magic damage by Lifedraw. (Critical)
            rx(r"^You hit (.+?) for (\d+) points? of (\w+) damage by (.+?)\.(.*)$"),
            // 2 A goblin is pierced by YOUR thorns for 5 points of non-melee damage.
            rx(r"^(.+?) (?:is|was) \w+ by YOUR (.+?) for (\d+) points? of non-melee damage"),
            // 3 A goblin has taken 20 damage from your Chords of Dissonance III.
            rx(r"^(.+?) has taken (\d+) damage from your (.+?)\.?$"),
            // 4 YOU are burned by Tektite's flames for 8 points of non-melee damage!
            rx(r"^YOU are \w+ by (.+?)(?:'s|`s) (.+?) for (\d+) points? of non-melee damage"),
            // 5 You have taken 12 damage from Goop Poison by gyrating goo.
            rx(r"^You have taken (\d+) damage from (.+?) by (.+?)\.?$"),
            // 6 Lener hit a goblin for 30 points of magic damage by Lifedraw.
            rx(r"^(.+?) hit (.+?) for (\d+) points? of (\w+) damage by (.+?)\.(.*)$"),
            // 7 A goblin hits YOU for 30 points of damage. / Jenartik slashes a goblin for 9 points of damage.
            rx(&format!(r"^(.+?) ({VERBS}) (.+?) for (\d+) points? of damage\.(.*)$")),
            // 8 You try to slash a goblin, but miss!
            rx(r"^You try to (\w+) (.+?), but miss!?$"),
            // 9 A goblin tries to hit YOU, but misses! / ... but YOU dodge!
            rx(r"^(.+?) tries to (\w+) (.+?), but (?:misses|YOU \w+|\w+ \w+)!?$"),
            // 10 You healed Aylia for 40 (60) hit points by Spirit Tap.  / Jenartik healed you for 100 hit points by Greater Healing.
            rx(r"^(.+?) healed (.+?) for (\d+)(?: \(\d+\))? hit points? by (.+?)\.?$"),
            // 11 You have slain a goblin!
            rx(r"^You have slain (.+?)!$"),
            // 12 A goblin has been slain by Jenartik!
            rx(r"^(.+?) has been slain by (.+?)!$"),
            // 13 You have been slain by a goblin!
            rx(r"^You have been slain by (.+?)!$"),
            // 14 You looted a Bone Chip from a goblin's corpse.
            rx(r"(?i)^-*\s*You (?:have )?looted (?:an? |the |\d+ )?(.+?) from (.+?)'s corpse"),
            // 15 You receive 3 platinum, 2 gold from the corpse.
            rx(r"^You receive (.+?) from the corpse"),
        ]
    });
    let crit = |s: &str| s.contains("Critical") || s.contains("Crippling");
    let who = |s: &str| -> String {
        let t = s.trim();
        if t == "YOU" || t == "you" || t == "You" || t.eq_ignore_ascii_case(me) {
            ME.to_string()
        } else {
            t.to_string()
        }
    };
    if let Some(z) = body.strip_prefix("You have entered ") {
        let z = z.trim_end_matches('.').split(" (").next().unwrap_or("").trim().to_string();
        let l = z.to_lowercase();
        if !z.is_empty() && !l.starts_with("an area") && !l.contains(" area") {
            return Some(Event::Zone(game::clean_zone(&game::split_zone(&z).0)));
        }
        return None;
    }
    if let Some(c) = r[1].captures(body) {
        return Some(Event::Dmg(ME.into(), c[1].to_string(), c[2].parse().ok()?, c[4].to_string(), "spell", crit(&c[5])));
    }
    if let Some(c) = r[0].captures(body) {
        // "You have taken 12 damage" is line 5, not this
        if &c[1] != "have" {
            return Some(Event::Dmg(ME.into(), c[2].to_string(), c[3].parse().ok()?, c[1].to_string(), "melee", crit(&c[4])));
        }
    }
    if let Some(c) = r[2].captures(body) {
        return Some(Event::Dmg(ME.into(), c[1].to_string(), c[3].parse().ok()?, format!("{} (damage shield)", &c[2]), "damage shield", false));
    }
    if let Some(c) = r[3].captures(body) {
        return Some(Event::Dmg(ME.into(), c[1].to_string(), c[2].parse().ok()?, c[3].to_string(), "damage over time", false));
    }
    if let Some(c) = r[4].captures(body) {
        return Some(Event::Dmg(c[1].to_string(), ME.into(), c[3].parse().ok()?, format!("{} (damage shield)", &c[2]), "damage shield", false));
    }
    if let Some(c) = r[5].captures(body) {
        return Some(Event::Dmg(c[3].to_string(), ME.into(), c[1].parse().ok()?, c[2].to_string(), "damage over time", false));
    }
    if let Some(c) = r[6].captures(body) {
        return Some(Event::Dmg(who(&c[1]), who(&c[2]), c[3].parse().ok()?, c[5].to_string(), "spell", crit(&c[6])));
    }
    if let Some(c) = r[7].captures(body) {
        let verb = c[2].trim_end_matches(" on").to_string();
        let how = if verb == "frenzies" {
            "frenzy".to_string()
        } else if let Some(stem) = verb.strip_suffix("es").filter(|st| st.ends_with("sh") || st.ends_with("ch") || st.ends_with("ss") || st.ends_with('x')) {
            stem.to_string()
        } else {
            verb.strip_suffix('s').unwrap_or(&verb).to_string()
        };
        return Some(Event::Dmg(who(&c[1]), who(&c[3]), c[4].parse().ok()?, how, "melee", crit(&c[5])));
    }
    if let Some(c) = r[8].captures(body) {
        return Some(Event::Miss(ME.into(), c[2].to_string(), c[1].to_string()));
    }
    if let Some(c) = r[9].captures(body) {
        return Some(Event::Miss(who(&c[1]), who(&c[3]), c[2].to_string()));
    }
    if let Some(c) = r[10].captures(body) {
        let healer = who(&c[1]);
        let t = c[2].trim();
        let target = if ["himself", "herself", "itself", "themselves"].contains(&t) { healer.clone() } else { who(t) };
        return Some(Event::Heal(healer, target, c[3].parse().ok()?, c[4].to_string()));
    }
    if let Some(c) = r[13].captures(body) {
        return Some(Event::Died(c[1].to_string()));
    }
    if let Some(c) = r[11].captures(body) {
        return Some(Event::Slain(c[1].to_string(), ME.into()));
    }
    if let Some(c) = r[12].captures(body) {
        return Some(Event::Slain(c[1].to_string(), who(&c[2])));
    }
    if let Some(c) = r[14].captures(body) {
        return Some(Event::Loot(c[1].trim().to_string(), c[2].trim().to_string()));
    }
    if let Some(c) = r[15].captures(body) {
        let n = character::coin(&c[1]);
        return (n > 0).then_some(Event::Coin(n));
    }
    None
}

/// Cheap check before the regexes: could this line be combat?
pub fn wanted(line: &str) -> bool {
    line.contains(" damage") || line.contains("slain") || line.contains("healed ") || line.contains(", but ") || line.contains("You have entered ") || line.contains("corpse")
}

fn key(name: &str) -> String {
    dropstats::mob_key(name)
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Combat {
    /// finished fights, oldest first
    pub history: Vec<Fight>,
    /// encounters you've switched enemy pets back on for
    pub pets_on: BTreeSet<i64>,
    /// pets and their owners, learned from "Pet says, 'My leader is Owner.'" (pet name lower case -> owner)
    pub pet_owners: BTreeMap<String, String>,
    #[serde(skip)]
    pub active: Vec<Fight>,
    #[serde(skip)]
    pub zone: String,
    /// names known to be enemies (they hit you, died, or you hit them), lower case
    #[serde(skip)]
    enemies: HashSet<String>,
    /// goes up with every change
    #[serde(skip)]
    pub rev: u64,
    #[serde(skip)]
    pub dirty: bool,
    /// how many of the oldest fights are already in eql_fights.jsonl (they can't change any more)
    #[serde(skip)]
    saved_n: usize,
    /// the whole file needs writing again (old fights dropped, or a rebuild)
    #[serde(skip)]
    rewrite: bool,
    #[serde(skip)]
    last_t: i64,
    /// the encounter going on: its start time (0 = none) and its last hostile moment
    #[serde(skip)]
    pub enc: i64,
    #[serde(skip)]
    enc_last: i64,
    /// seconds without a hit that end an encounter
    #[serde(skip)]
    pub gap: i64,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Recent {
    pets_on: BTreeSet<i64>,
    pet_owners: BTreeMap<String, String>,
    fights: Vec<Fight>,
}

impl Combat {
    fn legacy_path() -> PathBuf {
        app_dir().join("eql_fights.json")
    }
    fn lines_path() -> PathBuf {
        app_dir().join("eql_fights.jsonl")
    }
    fn recent_path() -> PathBuf {
        app_dir().join("eql_fights_recent.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::lines_path(), &Self::recent_path(), &Self::legacy_path())
    }

    /// Fights that can't change any more go one per line in a file that only ever grows;
    /// the last few (loot can still be added to them) and your pet toggles go in a small file.
    fn load_from(lines: &Path, recent: &Path, legacy: &Path) -> Self {
        if !lines.exists() {
            if let Some(mut c) = std::fs::read_to_string(legacy).ok().and_then(|t| serde_json::from_str::<Combat>(&t).ok()) {
                // move from the old one-big-file format
                c.rewrite = true;
                c.save_to(lines, recent);
                if lines.exists() {
                    let _ = std::fs::remove_file(legacy);
                }
                return c;
            }
        }
        let mut c = Combat::default();
        if let Ok(t) = std::fs::read_to_string(lines) {
            c.history = t.lines().filter_map(|l| serde_json::from_str::<Fight>(l).ok()).collect();
        }
        c.saved_n = c.history.len();
        if let Some(r) = std::fs::read_to_string(recent).ok().and_then(|t| serde_json::from_str::<Recent>(&t).ok()) {
            c.pets_on = r.pets_on;
            c.pet_owners = r.pet_owners;
            c.history.extend(r.fights);
        }
        c.prune();
        c
    }

    /// The history was replaced wholesale: write it all out next save.
    pub fn replaced(&mut self) {
        self.saved_n = 0;
        self.rewrite = true;
    }

    pub fn save(&mut self) {
        self.save_to(&Self::lines_path(), &Self::recent_path());
    }

    /// Fights up to here can still get loot or coin added (see Event::Loot / Event::Coin).
    fn sealed_upto(&self) -> usize {
        let n = self.history.len();
        let last = self.history.last().map(|f| f.end).unwrap_or(0).max(self.last_t);
        let mut i = 0;
        while i < n && (i + 40 < n || last - self.history[i].end >= 900) {
            i += 1;
        }
        i
    }

    fn save_to(&mut self, lines: &Path, recent: &Path) {
        use std::io::Write;
        let upto = self.sealed_upto();
        let line = |f: &Fight| serde_json::to_string(f).ok().map(|mut s| {
            s.push('\n');
            s
        });
        if self.rewrite || self.saved_n > upto {
            let mut all = String::new();
            for f in &self.history[..upto] {
                if let Some(l) = line(f) {
                    all.push_str(&l);
                }
            }
            let tmp = lines.with_extension("tmp");
            if std::fs::write(&tmp, all).is_ok() && std::fs::rename(&tmp, lines).is_ok() {
                self.saved_n = upto;
                self.rewrite = false;
            }
        } else if upto > self.saved_n {
            let mut add = String::new();
            for f in &self.history[self.saved_n..upto] {
                if let Some(l) = line(f) {
                    add.push_str(&l);
                }
            }
            if let Ok(mut fh) = std::fs::OpenOptions::new().create(true).append(true).open(lines) {
                if fh.write_all(add.as_bytes()).is_ok() {
                    self.saved_n = upto;
                }
            }
        }
        let r = Recent { pets_on: self.pets_on.clone(), pet_owners: self.pet_owners.clone(), fights: self.history[self.saved_n.min(self.history.len())..].to_vec() };
        if let Ok(t) = serde_json::to_string(&r) {
            let tmp = recent.with_extension("tmp");
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(tmp, recent);
            }
        }
        self.dirty = false;
    }

    /// Whose pet this is: what the pet told you ("My leader is ..."), else its name ("Kaora`s warder").
    pub fn owner(&self, name: &str) -> Option<String> {
        if let Some(o) = self.pet_owners.get(&name.trim().to_lowercase()) {
            return Some(o.clone());
        }
        pet_owner(name).map(|s| s.to_string())
    }

    fn is_enemy(&self, name: &str) -> bool {
        if name == ME {
            return false;
        }
        if self.pet_owners.contains_key(&name.trim().to_lowercase()) {
            return false;
        }
        let k = key(name);
        if self.enemies.contains(&k) || self.active.iter().any(|f| key(&f.enemy) == k) {
            return true;
        }
        if pet_owner(name).is_some() {
            return false;
        }
        let l = name.to_lowercase();
        // "a goblin", "froglok tsu shaman", "Di`Zok royal guard": mobs. One capitalised word: a player.
        l.starts_with("a ") || l.starts_with("an ") || name.chars().next().map(|c| c.is_lowercase()).unwrap_or(false) || name.contains(' ')
    }

    fn fight(&mut self, enemy: &str, t: i64) -> &mut Fight {
        let k = key(enemy);
        if let Some(i) = self.active.iter().position(|f| key(&f.enemy) == k) {
            let f = &mut self.active[i];
            // prefer the mid-sentence spelling ("a goblin" over "A goblin")
            if f.enemy.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) && enemy.chars().next().map(|c| c.is_lowercase()).unwrap_or(false) {
                f.enemy = enemy.to_string();
            }
            f.end = t;
            return &mut self.active[i];
        }
        self.enemies.insert(k);
        let enc = self.enc;
        self.active.push(Fight { enemy: enemy.to_string(), zone: self.zone.clone(), start: t, end: t, enc, ..Default::default() });
        self.active.last_mut().unwrap()
    }

    fn close(&mut self, i: usize) {
        let f = self.active.remove(i);
        // only keep real fights
        if f.total() > 0 || (f.killed && f.killer == ME) || !f.taken.is_empty() {
            self.history.push(f);
            if self.history.len() > KEEP_FIGHTS + KEEP_SPECIAL || self.history.len() % 100 == 0 {
                self.prune();
            }
        }
        self.rev += 1;
        self.dirty = true;
    }

    /// Something hostile happened at t: start an encounter or keep it going.
    fn hostile(&mut self, t: i64) {
        if self.enc == 0 {
            self.enc = t;
        }
        self.enc_last = self.enc_last.max(t);
    }

    /// End the encounter: every mob still in it is done.
    fn end_encounter(&mut self) {
        while !self.active.is_empty() {
            self.close(0);
        }
        if self.enc != 0 {
            self.enc = 0;
            self.rev += 1;
        }
    }

    /// The encounter is over when everything in it is dead (and 2 s have passed - an add may be on
    /// its way), or when nothing has hit anything for `gap` seconds.
    pub fn tick(&mut self, now: i64) {
        if self.enc == 0 {
            return;
        }
        let gap = if self.gap > 0 { self.gap } else { GAP };
        let quiet = now - self.enc_last;
        if quiet > gap || (self.active.is_empty() && quiet >= 2) {
            self.end_encounter();
        }
    }

    /// Keep the newest 500 ordinary fights, and up to 5000 named or raid encounters (every fight
    /// in an encounter with a named mob or a raid boss counts as that encounter).
    pub fn prune(&mut self) {
        let special: HashSet<i64> = self.history.iter().filter(|f| is_special(&f.enemy)).map(|f| if f.enc != 0 { f.enc } else { f.start }).collect();
        let is_sp = |f: &Fight| special.contains(&if f.enc != 0 { f.enc } else { f.start });
        let (mut ord, mut sp) = (0usize, 0usize);
        let mut keep = vec![false; self.history.len()];
        for (i, f) in self.history.iter().enumerate().rev() {
            if is_sp(f) {
                if sp < KEEP_SPECIAL {
                    sp += 1;
                    keep[i] = true;
                }
            } else if ord < KEEP_FIGHTS {
                ord += 1;
                keep[i] = true;
            }
        }
        if keep.iter().all(|k| *k) {
            return;
        }
        let mut i = 0;
        self.history.retain(|_| {
            let k = keep[i];
            i += 1;
            k
        });
        self.saved_n = 0;
        self.rewrite = true;
        self.dirty = true;
    }

    /// The fights of the encounter going on, or of the last one: (fights, still going?)
    pub fn encounter(&self) -> (Vec<&Fight>, bool) {
        if self.enc != 0 {
            let mut v: Vec<&Fight> = self.history.iter().rev().take_while(|f| f.enc == self.enc).collect();
            v.reverse();
            v.extend(self.active.iter());
            if !v.is_empty() {
                return (v, true);
            }
        }
        let Some(last) = self.history.last() else { return (vec![], false) };
        if last.enc == 0 {
            return (vec![last], false);
        }
        let mut v: Vec<&Fight> = self.history.iter().rev().take_while(|f| f.enc == last.enc).collect();
        v.reverse();
        (v, false)
    }

    /// Feed one log line (with its timestamp).
    pub fn feed(&mut self, t: i64, body: &str, me: &str) {
        if t > self.last_t {
            self.tick(t);
            self.last_t = t;
        }
        // "Innoruuk`s Chosen says, 'My leader is Technicz.'" - a pet telling you whose it is
        if let Some((pet, owner)) = leader_line(body) {
            let k = pet.to_lowercase();
            if self.pet_owners.get(&k) != Some(&owner) {
                self.pet_owners.insert(k.clone(), owner);
                self.enemies.remove(&key(&pet));
                self.dirty = true;
                self.rev += 1;
            }
            return;
        }
        let Some(ev) = parse(body, me) else { return };
        self.rev += 1;
        match ev {
            Event::Zone(z) => {
                // everything in the old zone is over
                self.end_encounter();
                self.zone = z;
            }
            Event::Dmg(a, v, amt, how, kind, crit) => {
                // anything involving you, your group or a known enemy keeps the encounter going
                if v == ME || a == ME || self.is_enemy(&a) != self.is_enemy(&v) {
                    self.hostile(t);
                }
                if v == ME {
                    self.enemies.insert(key(&a));
                    let f = self.fight(&a, t);
                    f.taken.entry(ME.into()).or_default().add(t, amt, &how, kind, crit);
                    f.tick(t, 1, amt);
                } else if a == ME {
                    let f = self.fight(&v, t);
                    f.dealt.entry(ME.into()).or_default().add(t, amt, &how, kind, crit);
                    f.tick(t, 0, amt);
                } else if self.is_enemy(&a) && !self.is_enemy(&v) {
                    // a mob hitting a group member (or their pet)
                    let f = self.fight(&a, t);
                    f.taken.entry(v).or_default().add(t, amt, &how, kind, crit);
                    f.tick(t, 1, amt);
                } else if !self.is_enemy(&a) && self.is_enemy(&v) {
                    let f = self.fight(&v, t);
                    f.dealt.entry(a).or_default().add(t, amt, &how, kind, crit);
                    f.tick(t, 0, amt);
                }
                // mob on mob, player on player: not ours
            }
            Event::Miss(a, v, how) => {
                if v == ME || a == ME || self.is_enemy(&a) != self.is_enemy(&v) {
                    self.hostile(t);
                }
                if v == ME {
                    self.enemies.insert(key(&a));
                    self.fight(&a, t).taken.entry(ME.into()).or_default().miss(t, &how);
                } else if a == ME || (!self.is_enemy(&a) && self.is_enemy(&v)) {
                    self.fight(&v, t).dealt.entry(a).or_default().miss(t, &how);
                } else if self.is_enemy(&a) {
                    self.fight(&a, t).taken.entry(v).or_default().miss(t, &how);
                }
            }
            Event::Heal(h, target, amt, spell) => {
                // to the fight that's going on (the most recent one); heals after a fight aren't part of it
                // the graph shows your side's healing only (not mobs healing themselves)
                let ours = !self.enemies.contains(&key(&h)) && !is_enemy_pet(&h);
                if let Some(f) = self.active.iter_mut().filter(|_| self.enc != 0).max_by_key(|f| f.end) {
                    let label = if target == h { spell } else { format!("{spell} → {target}") };
                    f.heals.entry(h).or_default().add(t, amt, &label, "heal", false);
                    if ours {
                        f.tick(t, 2, amt);
                    }
                    f.end = t;
                }
            }
            Event::Slain(victim, killer) => {
                let k = key(&victim);
                if victim == ME || !self.is_enemy(&victim) && killer != ME && !self.active.iter().any(|f| key(&f.enemy) == k) {
                    return; // a player died, or something we never saw fighting
                }
                self.enemies.insert(k.clone());
                let f = self.fight(&victim, t);
                f.killed = true;
                f.killer = killer;
                if let Some(i) = self.active.iter().position(|f| key(&f.enemy) == k) {
                    self.close(i);
                }
            }
            Event::Died(by) => {
                let k = key(&by);
                if let Some(f) = self.active.iter_mut().find(|f| key(&f.enemy) == k) {
                    f.died = true;
                }
                // a death ends the encounter
                self.end_encounter();
            }
            Event::Loot(item, from) => {
                let k = key(&from);
                if let Some(f) = self.history.iter_mut().rev().take(40).find(|f| key(&f.enemy) == k && t - f.end < 900) {
                    f.loot.push(item);
                    self.dirty = true;
                }
            }
            Event::Coin(c) => {
                if let Some(f) = self.history.iter_mut().rev().take(5).find(|f| f.killed && t - f.end < 120) {
                    f.coin += c;
                    self.dirty = true;
                }
            }
        }
    }

    /// Build the history from whole logs (oldest first).
    pub fn rebuild(paths: &[PathBuf], me: &str, gap: i64) -> Combat {
        let mut c = Combat { gap, ..Default::default() };
        for p in paths {
            let Some(text) = logarchive::read_log(p) else { continue };
            for line in text.lines() {
                if !wanted(line) {
                    continue;
                }
                let Some(t) = lockouts::log_time(line) else { continue };
                let body = line.split_once("] ").map(|x| x.1).unwrap_or("");
                c.feed(t, body, me);
            }
        }
        c.end_encounter();
        c.prune();
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fight_file_appends_and_migrates() {
        let d = std::env::temp_dir().join(format!("eqlfights_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (lines, recent, legacy) = (d.join("f.jsonl"), d.join("r.json"), d.join("f.json"));
        let mk = |i: i64| Fight { enemy: format!("a rat {i}"), start: i * 1000, end: i * 1000 + 30, killed: true, killer: ME.into(), enc: i * 1000, ..Default::default() };
        let mut old = Combat::default();
        old.history = (0..100).map(mk).collect();
        old.pets_on.insert(5000);
        std::fs::write(&legacy, serde_json::to_string(&old).unwrap()).unwrap();
        let mut c = Combat::load_from(&lines, &recent, &legacy);
        assert!(!legacy.exists());
        assert_eq!(c.history.len(), 100);
        let size1 = std::fs::metadata(&lines).unwrap().len();
        // new fights: the newest stay in the small file, older ones get appended
        for i in 100..110 {
            c.history.push(mk(i));
        }
        c.last_t = 109 * 1000 + 30;
        c.save_to(&lines, &recent);
        assert!(std::fs::metadata(&lines).unwrap().len() > size1);
        // loot added to the newest fight is kept
        c.history.last_mut().unwrap().loot.push("Rat Ear".into());
        c.save_to(&lines, &recent);
        let back = Combat::load_from(&lines, &recent, &legacy);
        assert_eq!(back.history.len(), 110);
        assert_eq!(back.history.last().unwrap().loot, vec!["Rat Ear".to_string()]);
        assert!(back.pets_on.contains(&5000));
        assert_eq!(back.history[50].enemy, "a rat 50");
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn parses_eql_lines() {
        let me = "Aylia";
        assert_eq!(parse("You slash a goblin for 12 points of damage. (Critical)", me), Some(Event::Dmg("You".into(), "a goblin".into(), 12, "slash".into(), "melee", true)));
        assert_eq!(parse("You hit a goblin for 50 points of magic damage by Lifedraw.", me), Some(Event::Dmg("You".into(), "a goblin".into(), 50, "Lifedraw".into(), "spell", false)));
        assert_eq!(parse("A goblin is pierced by YOUR thorns for 5 points of non-melee damage.", me), Some(Event::Dmg("You".into(), "A goblin".into(), 5, "thorns (damage shield)".into(), "damage shield", false)));
        assert_eq!(parse("A goblin has taken 20 damage from your Chords of Dissonance III.", me), Some(Event::Dmg("You".into(), "A goblin".into(), 20, "Chords of Dissonance III".into(), "damage over time", false)));
        assert_eq!(parse("A goblin hits YOU for 30 points of damage.", me), Some(Event::Dmg("A goblin".into(), "You".into(), 30, "hit".into(), "melee", false)));
        assert_eq!(parse("A drolvarg growler bashes YOU for 1 point of damage.", me), Some(Event::Dmg("A drolvarg growler".into(), "You".into(), 1, "bash".into(), "melee", false)));
        assert_eq!(parse("Jenartik pierces a goblin for 9 points of damage.", me), Some(Event::Dmg("Jenartik".into(), "a goblin".into(), 9, "pierce".into(), "melee", false)));
        assert_eq!(parse("Kaora`s warder crushes sebilite juggernaut for 40 points of damage.", me), Some(Event::Dmg("Kaora`s warder".into(), "sebilite juggernaut".into(), 40, "crush".into(), "melee", false)));
        assert_eq!(parse("YOU are burned by Tektite's flames for 8 points of non-melee damage!", me), Some(Event::Dmg("Tektite".into(), "You".into(), 8, "flames (damage shield)".into(), "damage shield", false)));
        assert_eq!(parse("You have taken 12 damage from Goop Poison by gyrating goo.", me), Some(Event::Dmg("gyrating goo".into(), "You".into(), 12, "Goop Poison".into(), "damage over time", false)));
        assert_eq!(parse("You try to slash a goblin, but miss!", me), Some(Event::Miss("You".into(), "a goblin".into(), "slash".into())));
        assert_eq!(parse("A goblin tries to hit YOU, but misses!", me), Some(Event::Miss("A goblin".into(), "You".into(), "hit".into())));
        assert_eq!(parse("You healed Aylia for 40 (60) hit points by Spirit Tap.", me), Some(Event::Heal("You".into(), "You".into(), 40, "Spirit Tap".into())));
        assert_eq!(parse("Marimbella healed herself for 100 hit points by Blessing of the Squire.", me), Some(Event::Heal("Marimbella".into(), "Marimbella".into(), 100, "Blessing of the Squire".into())));
        assert_eq!(parse("You have slain a goblin!", me), Some(Event::Slain("a goblin".into(), "You".into())));
        assert_eq!(parse("A goblin has been slain by Jenartik!", me), Some(Event::Slain("A goblin".into(), "Jenartik".into())));
        assert_eq!(parse("You have been slain by a goblin!", me), Some(Event::Died("a goblin".into())));
        assert_eq!(leader_line("Innoruuk`s Chosen says, 'My leader is Technicz.'"), Some(("Innoruuk`s Chosen".to_string(), "Technicz".to_string())));
        assert_eq!(leader_line("Guard says, 'Hail, Technicz'"), None);
        let mut c = Combat::default();
        c.feed(10, "Innoruuk`s Chosen says, 'My leader is Technicz.'", "Aylia");
        assert_eq!(c.owner("Innoruuk`s Chosen").as_deref(), Some("Technicz"));
        assert_eq!(c.owner("Gobekab"), None);
        c.feed(11, "Gobekab says, 'My leader is Kaora.'", "Aylia");
        assert_eq!(c.owner("Gobekab").as_deref(), Some("Kaora"));
        assert!(is_enemy_pet("Harbinger Freglor pet") && is_enemy_pet("Dar ghoul knight pet") && !is_enemy_pet("a coerced Erudite pet") && !is_enemy_pet("Kaora`s warder") && !is_enemy_pet("skeletal minion"));
        assert!(is_named("Grachnist the Destroyer") && is_named("Tolapumj") && !is_named("Di`Zok royal guard") && !is_named("a goblin"));
    }

    #[test]
    #[ignore]
    fn real_log() {
        let p = std::env::var("EQLOG").unwrap();
        let c = Combat::rebuild(&[PathBuf::from(p)], "Aylia", GAP);
        let mut encs: BTreeMap<i64, u32> = BTreeMap::new();
        for f in &c.history {
            *encs.entry(f.enc).or_insert(0) += 1;
        }
        let multi = encs.values().filter(|n| **n > 1).count();
        println!("encounters {} (with 2+ mobs: {multi}, biggest {})", encs.len(), encs.values().max().unwrap_or(&0));
        let kills = c.history.iter().filter(|f| f.killed).count();
        println!("fights {} kills {}", c.history.len(), kills);
        let mut odd: BTreeMap<String, u32> = BTreeMap::new();
        for f in &c.history {
            for w in f.dealt.keys() {
                *odd.entry(format!("dealer {w}")).or_insert(0) += 1;
            }
        }
        let mut v: Vec<_> = odd.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        for x in v.iter().take(25) {
            println!("{x:?}");
        }
        let f = c.history.iter().filter(|f| f.killed).max_by_key(|f| f.total()).unwrap();
        println!("biggest: {} in {} {}s total {} mine {} dealers {:?}", f.enemy, f.zone, f.secs(), f.total(), f.mine(), f.dealt.keys().collect::<Vec<_>>());
        for (h, x) in &f.dealt[ME].how {
            println!("   {h}: {} hits {} crit {} miss {} ({})", x.dmg, x.hits, x.crits, x.misses, x.kind);
        }
        let enemies: BTreeMap<String, u32> = c.history.iter().fold(BTreeMap::new(), |mut m, f| {
            *m.entry(f.enemy.clone()).or_insert(0) += 1;
            m
        });
        let mut e: Vec<_> = enemies.into_iter().collect();
        e.sort_by(|a, b| b.1.cmp(&a.1));
        println!("enemies: {:?}", &e[..e.len().min(30)]);
    }

    #[test]
    fn builds_a_fight() {
        let mut c = Combat::default();
        let me = "Aylia";
        c.feed(100, "You have entered The Overthere.", me);
        c.feed(101, "You slash a goblin for 10 points of damage.", me);
        c.feed(102, "A goblin hits YOU for 5 points of damage.", me);
        c.feed(102, "Jenartik slashes a goblin for 7 points of damage.", me);
        c.feed(103, "A goblin is pierced by YOUR thorns for 2 points of non-melee damage.", me);
        c.feed(103, "You try to slash a goblin, but miss!", me);
        c.feed(104, "You have slain a goblin!", me);
        c.feed(105, "You looted a Bone Chip from a goblin's corpse.", me);
        assert!(c.active.is_empty());
        let f = c.history.last().unwrap();
        assert_eq!(f.enemy, "a goblin");
        assert_eq!(f.zone, "The Overthere");
        assert_eq!(f.mine(), 12);
        assert_eq!(f.dealt["Jenartik"].dmg, 7);
        assert_eq!(f.taken_by_me(), 5);
        assert_eq!(f.dealt[ME].misses, 1);
        assert!(f.killed);
        assert_eq!(f.loot, vec!["Bone Chip".to_string()]);
        assert_eq!(f.secs(), 4);
        // the last encounter stays until the next starts
        c.tick(200);
        let (fs, live) = c.encounter();
        assert!(!live && fs.len() == 1);
    }

    #[test]
    fn enemy_pets_left_out_until_switched_on() {
        let mut c = Combat::default();
        let me = "Aylia";
        c.feed(100, "You slash Harbinger Freglor for 100 points of damage.", me);
        c.feed(101, "Harbinger Freglor pet hits YOU for 50 points of damage.", me);
        c.feed(101, "You slash Harbinger Freglor pet for 30 points of damage.", me);
        c.feed(101, "Kaora`s warder crushes Harbinger Freglor for 20 points of damage.", me);
        c.feed(102, "You have slain Harbinger Freglor pet!", me);
        c.feed(103, "You have slain Harbinger Freglor!", me);
        c.tick(110);
        let (all, _) = c.encounter();
        assert_eq!(all.len(), 2);
        let (fs, left) = counted(&all, &c.pets_on);
        assert_eq!(left, 1);
        let m = merged(&fs);
        assert_eq!(m.mine(), 100);
        assert_eq!(m.taken_by_me(), 0);
        assert_eq!(m.dealt["Kaora`s warder"].dmg, 20, "player pets count");
        let enc = all[0].enc;
        c.pets_on.insert(enc);
        let (all, _) = c.encounter();
        let (fs, left) = counted(&all, &c.pets_on);
        assert_eq!(left, 0);
        let m = merged(&fs);
        assert_eq!(m.mine(), 130);
        assert_eq!(m.taken_by_me(), 50);
    }

    #[test]
    fn groups_mobs_into_one_encounter() {
        let mut c = Combat::default();
        let me = "Aylia";
        c.feed(100, "You slash a goblin for 10 points of damage.", me);
        c.feed(101, "A goblin shaman hits YOU for 5 points of damage.", me);
        c.feed(104, "You have slain a goblin!", me);
        // the shaman is still up: the encounter goes on, with a gap under 10 s
        c.feed(110, "You slash a goblin shaman for 20 points of damage.", me);
        let (fs, live) = c.encounter();
        assert!(live && fs.len() == 2, "{}", fs.len());
        c.feed(112, "You have slain a goblin shaman!", me);
        // everything's dead: over 2 s later
        c.tick(115);
        let (fs, live) = c.encounter();
        assert!(!live && fs.len() == 2);
        let m = merged(&fs);
        assert_eq!(m.mine(), 30);
        assert_eq!(m.secs(), 13);
        // a new pull is a new encounter
        c.feed(130, "You slash a rat for 3 points of damage.", me);
        let (fs, live) = c.encounter();
        assert!(live && fs.len() == 1);
        // a long pause mid-fight (under the gap) doesn't end it
        c.feed(138, "You slash a rat for 3 points of damage.", me);
        c.tick(139);
        assert!(c.encounter().1);
        c.tick(160);
        assert!(!c.encounter().1);
    }
}

// ------------------------------------------------------------------ screens

#[derive(Clone)]
pub struct K {
    pub name: String,
    pub kills: u32,
    pub fights: u32,
    pub deaths: u32,
    pub zones: BTreeMap<String, u32>,
    pub last: i64,
    pub ttk: i64,
    pub my_dmg: u64,
    pub secs: i64,
    pub best_dps: f64,
    pub loot: BTreeMap<String, u32>,
}

#[derive(Default)]
pub struct CombatUi {
    /// the kill tracker's rows, worked out once per change: (history version, rows)
    pub kills_cache: Option<(u64, usize, Vec<K>)>,
    /// history index of the fight shown in Fight history
    pub sel: Option<usize>,
    /// which mob of the encounter the meter shows: None = all of them together
    pub live_mob: Option<usize>,
    /// which mob of the selected history encounter: None = all together
    pub sel_mob: Option<usize>,
    pub open: HashSet<String>,
    pub search: String,
    pub kills_only: bool,
    pub named_only: bool,
    pub rebuilding: bool,
    pub saved: Option<Instant>,
    /// this run already started the one-time rebuild that adds graphs and dots to old fights
    pub auto_tried: bool,
}

pub fn num(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn pct(a: u32, b: u32) -> String {
    if b == 0 {
        "-".into()
    } else {
        format!("{:.0}%", a as f64 * 100.0 / b as f64)
    }
}

impl App {
    /// "You", "Jenartik", "Kaora`s warder (Kaora's pet)", "Innoruuk`s Chosen (Technicz's pet)"
    fn who_label(&self, name: &str) -> String {
        match self.combat.owner(name) {
            Some(o) => format!("{name} ({o}'s pet)"),
            None => name.to_string(),
        }
    }

    /// One "who did what" table: rows by person, each opening to their attacks / spells.
    fn combat_table(&mut self, ui: &mut egui::Ui, pal: &Palette, salt: &str, rows: &BTreeMap<String, Who>, secs: i64, heal: bool) {
        let total: u64 = rows.values().map(|w| w.dmg).sum::<u64>().max(1);
        let mut v: Vec<(&String, &Who)> = rows.iter().collect();
        v.sort_by(|a, b| b.1.dmg.cmp(&a.1.dmg));
        // in a narrow pane, drop the crit / missed columns (they're in the name's hover instead) and shorten the bars
        let slim = ui.available_width() < 640.0;
        let bar_w = if slim { 64.0 } else { 110.0 };
        let full = !heal && !slim;
        egui::Grid::new(format!("ct_{salt}")).striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
            let hdr: &[&str] = if heal { &["", "Healer", "", "Healed", "Per sec", "Heals", "Biggest"] } else if slim { &["", "Who", "", "Damage", "DPS", "Hits", "Biggest"] } else { &["", "Who", "", "Damage", "DPS", "Hits", "Crit", "Biggest", "Missed"] };
            for h in hdr {
                ui.label(RichText::new(*h).small().strong().color(pal.weak));
            }
            ui.end_row();
            for (name, w) in v {
                let key = format!("{salt}:{name}");
                let open = self.combat_ui.open.contains(&key);
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
                egui::collapsing_header::paint_default_icon(ui, if open { 1.0 } else { 0.0 }, &resp.clone().with_new_rect(rect));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !self.combat_ui.open.remove(&key) {
                    self.combat_ui.open.insert(key.clone());
                }
                let is_pet = self.combat.owner(name).is_some();
                let col = if name == ME { pal.reward } else if is_pet { pal.teal } else { pal.item };
                let who_resp = if name == ME || is_pet || !name.contains(' ') {
                    ui.label(RichText::new(self.who_label(name)).strong().color(col))
                } else {
                    self.ent(ui, name, sources::Ent::Npc, RichText::new(name).strong().color(pal.orange))
                };
                let who_resp = if slim && !heal { who_resp.on_hover_text(format!("Crit {} · missed {}", pct(w.crits, w.hits), pct(w.misses, w.hits + w.misses))) } else { who_resp };
                if who_resp.hovered() {
                    let mut all: Vec<(i64, u32)> = w.how.values().flat_map(|h| h.at.iter().copied()).collect();
                    all.sort();
                    graph_mark(ui, salt, &self.who_label(name), all);
                }
                let frac = w.dmg as f32 / total as f32;
                ui.add(egui::ProgressBar::new(frac).desired_width(bar_w).text(format!("{:.0}%", frac * 100.0)));
                ui.label(RichText::new(num(w.dmg)).strong());
                ui.label(format!("{:.0}", w.dmg as f64 / secs.max(1) as f64));
                ui.label(w.hits.to_string());
                if full {
                    ui.label(pct(w.crits, w.hits));
                }
                ui.label(num(w.max as u64));
                if full {
                    ui.label(pct(w.misses, w.hits + w.misses));
                }
                ui.end_row();
                if open {
                    let mut hv: Vec<(&String, &How)> = w.how.iter().collect();
                    hv.sort_by(|a, b| b.1.dmg.cmp(&a.1.dmg));
                    let wt = w.dmg.max(1);
                    for (hn, h) in hv {
                        ui.label("");
                        ui.horizontal(|ui| {
                            ui.add_space(14.0);
                            let r = ui
                                .label(RichText::new(hn).color(match h.kind.as_str() {
                                    "spell" => pal.violet,
                                    "damage shield" => pal.teal,
                                    "damage over time" => pal.pink,
                                    "heal" => pal.good,
                                    _ => pal.weak,
                                }))
                                .on_hover_text(if h.kind.is_empty() { "Shown as dots on the graph above".to_string() } else { format!("{} - shown as dots on the graph above", h.kind) });
                            if r.hovered() {
                                graph_mark(ui, salt, hn, h.at.clone());
                            }
                        });
                        let f = h.dmg as f32 / wt as f32;
                        ui.add(egui::ProgressBar::new(f).desired_width(bar_w).text(format!("{:.0}%", f * 100.0)));
                        ui.label(num(h.dmg));
                        ui.label(RichText::new(if h.hits > 0 { format!("avg {}", h.dmg / h.hits as u64) } else { "-".into() }).small().color(pal.weak));
                        ui.label(h.hits.to_string());
                        if full {
                            ui.label(pct(h.crits, h.hits));
                        }
                        ui.label(num(h.max as u64));
                        if full {
                            ui.label(pct(h.misses, h.hits + h.misses));
                        }
                        ui.end_row();
                    }
                }
            }
        });
    }

    /// Everything about one fight.
    fn fight_detail(&mut self, ui: &mut egui::Ui, pal: &Palette, f: &Fight, salt: &str, live: bool) {
        let multi = f.enemy.contains(", ") || f.enemy.contains(" ×");
        ui.horizontal_wrapped(|ui| {
            if multi {
                ui.label(RichText::new(&f.enemy).size(19.0).strong().color(pal.orange));
            } else {
                self.ent(ui, &f.enemy, sources::Ent::Npc, RichText::new(&f.enemy).size(19.0).strong().color(pal.orange));
            }
            if !multi && is_named(&f.enemy) {
                crate::heraldry::label(ui, RichText::new("★ named").small().color(pal.reward));
            }
            if !f.zone.is_empty() {
                self.ent(ui, &f.zone, sources::Ent::Zone, RichText::new(&f.zone).color(pal.teal));
            }
            ui.label(RichText::new(if f.secs() < 120 { format!("{}s long", f.secs()) } else { format!("{} long", lockouts::dur(f.secs())) }).color(pal.weak));
            let (txt, col) = if live {
                ("⚔ fighting now".to_string(), pal.amber)
            } else if f.died {
                ("💀 you died".to_string(), pal.warn)
            } else if f.killed && multi {
                ("✔ all killed".to_string(), pal.good)
            } else if f.killed {
                (if f.killer == ME { "✔ you killed it".to_string() } else { format!("✔ killed by {}", f.killer) }, pal.good)
            } else {
                ("ended without a kill".to_string(), pal.weak)
            };
            ui.label(RichText::new(txt).strong().color(col));
            ui.label(RichText::new(ago(f.end)).small().color(pal.weak));
            let me = if self.chr.name.is_empty() { self.settings.character.clone() } else { self.chr.name.clone() };
            if crate::heraldry::small_button(ui, "📋 /gsay").on_hover_text("Copy a one-line summary to paste in game (group chat)").clicked() {
                ui.ctx().copy_text(share_text(f, &me, false, &self.combat.pet_owners));
                self.status = "Fight summary copied - paste it in game.".into();
            }
            if crate::heraldry::small_button(ui, "📋 Discord").on_hover_text("Copy a short table for Discord").clicked() {
                ui.ctx().copy_text(share_text(f, &me, true, &self.combat.pet_owners));
                self.status = "Fight summary copied for Discord.".into();
            }
        });
        let total = f.total();
        let mine = f.mine();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("You: {} damage · {:.0} DPS", num(mine), f.dps(mine))).strong().color(pal.reward));
            if total > mine {
                ui.label(RichText::new(format!("· everyone: {} · {:.0} DPS · you did {:.0}%", num(total), f.dps(total), mine as f64 * 100.0 / total.max(1) as f64)).color(pal.item));
            }
            ui.label(RichText::new(format!("· you took {}", num(f.taken_by_me()))).color(pal.warn));
            let healed: u64 = f.split_heals().0.values().map(|w| w.dmg).sum();
            if healed > 0 {
                ui.label(RichText::new(format!("· healing {}", num(healed))).color(pal.good));
            }
        });
        if !f.loot.is_empty() || f.coin > 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Loot:").small().strong());
                for l in &f.loot {
                    self.ent(ui, l, sources::Ent::Item, RichText::new(l).small().color(pal.item));
                }
                if f.coin > 0 {
                    ui.label(RichText::new(character::coin_txt(f.coin)).small().color(pal.reward));
                }
            });
        }
        ui.add_space(4.0);
        fight_graph(ui, pal, f, salt);
        ui.add_space(4.0);
        crate::heraldry::label(ui, RichText::new("⚔ Damage done").strong().color(pal.reward));
        if f.dealt.is_empty() {
            ui.label(RichText::new("none").small().color(pal.weak));
        } else {
            self.combat_table(ui, pal, &format!("{salt}d"), &f.dealt, f.secs(), false);
        }
        ui.add_space(4.0);
        ui.label(RichText::new(if multi { "🛡 Damage they did".to_string() } else { format!("🛡 Damage {} did", f.enemy) }).strong().color(pal.warn));
        if f.taken.is_empty() {
            ui.label(RichText::new("none").small().color(pal.weak));
        } else {
            self.combat_table(ui, pal, &format!("{salt}t"), &f.taken, f.secs(), false);
        }
        let (our_heals, enemy_heals) = f.split_heals();
        if !our_heals.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new("✚ Healing").strong().color(pal.good));
            self.combat_table(ui, pal, &format!("{salt}h"), &our_heals, f.secs(), true);
        }
        if !enemy_heals.is_empty() {
            let txt = enemy_heals.iter().map(|(k, w)| format!("{k} {}", num(w.dmg))).collect::<Vec<_>>().join(", ");
            let tip = enemy_heals
                .iter()
                .flat_map(|(k, w)| w.how.iter().map(move |(sp, h)| format!("{k}: {sp} x{} = {}", h.hits, num(h.dmg))))
                .collect::<Vec<_>>()
                .join("\n");
            ui.label(RichText::new(format!("Enemies healed: {txt}")).small().color(pal.weak)).on_hover_text(tip);
        }
        ui.label(RichText::new("Click the arrow next to a name for every attack and spell. Hover a coloured name for its kind (melee, spell, damage shield, damage over time).").small().color(pal.weak));
    }

    /// "All 3 mobs" + one chip per mob, and the enemy-pets switch. Returns (mob choice, pets switched).
    fn mob_chips(&self, ui: &mut egui::Ui, pal: &Palette, fs: &[Fight], sel: Option<usize>) -> (Option<Option<usize>>, bool) {
        let mut out = None;
        let mut flip = false;
        let enc = fs.first().map(|f| f.enc).unwrap_or(0);
        let pets = fs.iter().filter(|f| is_enemy_pet(&f.enemy)).count();
        let on = enc != 0 && self.combat.pets_on.contains(&enc);
        if fs.len() < 2 && pets == 0 {
            return (None, false);
        }
        ui.horizontal_wrapped(|ui| {
            if fs.len() >= 2 {
                let counted = if on { fs.len() } else { fs.len() - pets.min(fs.len() - 1) };
                if ui.selectable_label(sel.is_none(), RichText::new(if counted == 1 { "All (1 mob)".to_string() } else { format!("All {counted} mobs") }).strong()).clicked() {
                    out = Some(None);
                }
                for (i, f) in fs.iter().enumerate() {
                    let pet = is_enemy_pet(&f.enemy);
                    let t = format!("{}{} · {}{}", if f.killed { "✔ " } else { "" }, f.enemy, num(f.total()), if pet && !on { " (not counted)" } else { "" });
                    let col = if pet && !on { pal.weak } else if f.killed { pal.good } else { pal.orange };
                    if ui.selectable_label(sel == Some(i), RichText::new(t).color(col)).on_hover_text(format!("{}s · you {} · took {}", f.secs(), num(f.mine()), num(f.taken_by_me()))).clicked() {
                        out = Some(Some(i));
                    }
                }
            }
            if pets > 0 && enc != 0 && fs.len() > pets {
                let mut v = on;
                if ui
                    .checkbox(&mut v, RichText::new(format!("count enemy pets ({pets})")).small())
                    .on_hover_text("Mobs' pets (like \"Harbinger Freglor pet\") are tracked but left out of this fight's totals. Tick to count them for this fight only.")
                    .changed()
                {
                    flip = true;
                }
            }
        });
        (out, flip)
    }

    /// The Damage meter tab: the encounter going on (or the last one), all mobs together or one at a time.
    pub(crate) fn ui_fight(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let (fs, live) = {
            let (v, l) = self.combat.encounter();
            (v.into_iter().cloned().collect::<Vec<Fight>>(), l)
        };
        if live {
            ui.ctx().request_repaint_after(Duration::from_millis(900));
        }
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new("⚔ Damage meter").size(20.0).strong().color(pal.reward));
            ui.label(RichText::new("live from your log · every fight is saved in Fight history").small().color(pal.weak));
            ui.label(RichText::new("· a fight ends when everything in it is dead, or after").small().color(pal.weak));
            let mut g = self.settings.combat_gap;
            if ui.add(egui::DragValue::new(&mut g).range(4..=60).suffix(" s")).on_hover_text("Seconds with no hits that end a fight. Raise it if long fights get split (long casts, mezzes); lower it if separate pulls get joined.").changed() {
                self.settings.combat_gap = g;
                self.save_settings();
            }
            ui.label(RichText::new("with no hits").small().color(pal.weak));
        });
        // this stay in the zone
        let zone = self.combat.zone.clone();
        let since = self.combat.history.iter().rev().take_while(|f| f.zone == zone).count();
        if since > 0 && !zone.is_empty() {
            let sess: Vec<&Fight> = self.combat.history.iter().rev().take(since).filter(|f| !is_enemy_pet(&f.enemy) || self.combat.pets_on.contains(&f.enc)).collect();
            let (mut dmg, mut taken, mut kills) = (0u64, 0u64, 0u32);
            let mut encs: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
            for f in &sess {
                dmg += f.mine();
                taken += f.taken_by_me();
                if f.killed {
                    kills += 1;
                }
                let e = encs.entry(if f.enc == 0 { -f.start } else { f.enc }).or_insert((f.start, f.end));
                e.0 = e.0.min(f.start);
                e.1 = e.1.max(f.end);
            }
            let secs: i64 = encs.values().map(|(a, b)| b - a + 1).sum();
            Self::card(ui, &pal, &format!("📊 This stay in {zone}"), pal.teal, |ui| {
                ui.label(format!("{} fights · {kills} kills · you did {} damage at {:.0} DPS while fighting · took {} · {} in combat", encs.len(), num(dmg), dmg as f64 / secs.max(1) as f64, num(taken), lockouts::dur(secs)));
            });
            ui.add_space(4.0);
        }
        if fs.is_empty() {
            ui.add_space(10.0);
            ui.label(RichText::new("No fights yet. Start watching your log (top right) and go hit something - or rebuild your history from your logs in Fight history.").color(pal.weak));
            return;
        }
        if self.combat_ui.live_mob.map(|i| i >= fs.len()).unwrap_or(false) {
            self.combat_ui.live_mob = None;
        }
        let (c, flip) = self.mob_chips(ui, &pal, &fs, self.combat_ui.live_mob);
        if let Some(c) = c {
            self.combat_ui.live_mob = c;
        }
        if flip {
            self.toggle_pets(fs[0].enc);
        }
        let shown = match self.combat_ui.live_mob {
            Some(i) => fs[i].clone(),
            None => encounter_fight(&fs.iter().collect::<Vec<_>>(), &self.combat.pets_on),
        };
        if !live {
            ui.label(RichText::new(format!("Last fight (ended {}) - it stays here until the next one starts:", ago(shown.end))).small().color(pal.weak));
        }
        egui::ScrollArea::vertical().id_salt("fight_now").auto_shrink([false; 2]).show(ui, |ui| {
            self.fight_detail(ui, &pal, &shown, "live", live);
        });
    }

    fn toggle_pets(&mut self, enc: i64) {
        if enc == 0 {
            return;
        }
        if !self.combat.pets_on.remove(&enc) {
            self.combat.pets_on.insert(enc);
        }
        self.combat.rev += 1;
        self.combat.dirty = true;
    }

    pub(crate) fn combat_rebuild(&mut self, ctx: &egui::Context) {
        if self.combat_ui.rebuilding {
            return;
        }
        self.combat_ui.rebuilding = true;
        let paths = self.all_logs_full();
        let me = if self.chr.name.is_empty() { self.settings.character.clone() } else { self.chr.name.clone() };
        let gap = self.settings.combat_gap;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let c = Combat::rebuild(&paths, &me, gap);
            let _ = tx.send(Ev::CombatRebuilt(Box::new(c)));
            ctx.request_repaint();
        });
    }

    /// The Fight history tab.
    pub(crate) fn ui_fights(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new("📜 Fight history").size(20.0).strong().color(pal.reward));
            ui.label(RichText::new(format!("{} fights saved", self.combat.history.len())).small().color(pal.weak));
            ui.add(egui::TextEdit::singleline(&mut self.combat_ui.search).hint_text("search mob or zone...").desired_width(180.0));
            ui.checkbox(&mut self.combat_ui.kills_only, "kills only");
            if self.combat_ui.rebuilding {
                ui.spinner();
                ui.label(RichText::new("reading your logs...").small());
            } else if ui.small_button("⟳ Rebuild from my logs").on_hover_text("Build the whole history from every log and archive you have (replaces what's saved)").clicked() {
                let ctx = ui.ctx().clone();
                self.combat_rebuild(&ctx);
            }
        });
        ui.separator();
        let needle = self.combat_ui.search.trim().to_lowercase();
        // encounters: runs of fights with the same encounter id (newest first)
        let h = &self.combat.history;
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut i = 0;
        while i < h.len() {
            let mut j = i + 1;
            if h[i].enc != 0 {
                while j < h.len() && h[j].enc == h[i].enc {
                    j += 1;
                }
            }
            groups.push((i..j).collect());
            i = j;
        }
        groups.reverse();
        groups.retain(|g| {
            (!self.combat_ui.kills_only || g.iter().any(|i| h[*i].killed)) && (needle.is_empty() || g.iter().any(|i| h[*i].enemy.to_lowercase().contains(&needle) || h[*i].zone.to_lowercase().contains(&needle)))
        });
        if groups.is_empty() {
            ui.label(RichText::new("No fights here yet - click '⟳ Rebuild from my logs' to fill it from your past logs.").color(pal.weak));
            return;
        }
        if self.combat_ui.sel.map(|s| !groups.iter().any(|g| g[0] == s)).unwrap_or(true) {
            self.combat_ui.sel = Some(groups[0][0]);
            self.combat_ui.sel_mob = None;
        }
        let sel_group: Vec<usize> = groups.iter().find(|g| Some(g[0]) == self.combat_ui.sel).cloned().unwrap_or_default();
        egui::SidePanel::right("fight_detail").resizable(true).default_width(ui.available_width() * 0.6).show_inside(ui, |ui| {
            let fs: Vec<Fight> = sel_group.iter().filter_map(|i| self.combat.history.get(*i).cloned()).collect();
            if fs.is_empty() {
                return;
            }
            let (c, flip) = self.mob_chips(ui, &pal, &fs, self.combat_ui.sel_mob);
            if let Some(c) = c {
                self.combat_ui.sel_mob = c;
            }
            if flip {
                self.toggle_pets(fs[0].enc);
            }
            let shown = match self.combat_ui.sel_mob.filter(|i| *i < fs.len()) {
                Some(i) => fs[i].clone(),
                None => encounter_fight(&fs.iter().collect::<Vec<_>>(), &self.combat.pets_on),
            };
            egui::ScrollArea::vertical().id_salt("fight_det").auto_shrink([false; 2]).show(ui, |ui| {
                self.fight_detail(ui, &pal, &shown, "hist", false);
            });
        });
        let row_h = 38.0;
        egui::ScrollArea::vertical().id_salt("fight_list").auto_shrink([false; 2]).show_rows(ui, row_h, groups.len(), |ui, range| {
            for g in &groups[range] {
                let all: Vec<&Fight> = g.iter().map(|i| &self.combat.history[*i]).collect();
                let fs = counted(&all, &self.combat.pets_on).0;
                let f = encounter_fight(&all, &self.combat.pets_on);
                let sel = self.combat_ui.sel == Some(g[0]);
                let resp = egui::Frame::none()
                    .fill(if sel { pal.accent.linear_multiply(0.18) } else { Color32::TRANSPARENT })
                    .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                    .rounding(4.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_height(row_h - 6.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(if f.died { "💀" } else if f.killed { "✔" } else { "·" }).color(if f.died { pal.warn } else if f.killed { pal.good } else { pal.weak }));
                                let named = fs.iter().any(|x| is_named(&x.enemy));
                                ui.label(RichText::new(format!("{}s", f.secs())).small().color(pal.weak));
                                ui.add(egui::Label::new(RichText::new(&f.enemy).strong().color(if named { pal.reward } else { pal.orange })).truncate()).on_hover_text(&f.enemy);
                            });
                            let line = format!("{} · {} · you {} ({:.0} DPS){} · took {}", ago(f.end), f.zone, num(f.mine()), f.dps(f.mine()), if f.total() > f.mine() { format!(" of {}", num(f.total())) } else { String::new() }, num(f.taken_by_me()));
                            ui.add(egui::Label::new(RichText::new(&line).small().color(pal.weak)).truncate()).on_hover_text(&line);
                        });
                    })
                    .response
                    .interact(egui::Sense::click());
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.combat_ui.sel = Some(g[0]);
                    self.combat_ui.sel_mob = None;
                }
            }
        });
    }

    /// The Kills tab: every mob you've fought, with kills, times and loot.
    pub(crate) fn ui_kills(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let ver = (self.combat.rev, self.combat.history.len());
        let cached = self.combat_ui.kills_cache.as_ref().filter(|c| c.0 == ver.0 && c.1 == ver.1).map(|c| c.2.clone());
        let all: Vec<K> = match cached {
            Some(v) => v,
            None => {
        let mut m: BTreeMap<String, K> = BTreeMap::new();
        for f in &self.combat.history {
            let e = m.entry(key(&f.enemy)).or_insert_with(|| K { name: f.enemy.clone(), kills: 0, fights: 0, deaths: 0, zones: BTreeMap::new(), last: 0, ttk: 0, my_dmg: 0, secs: 0, best_dps: 0.0, loot: BTreeMap::new() });
            e.fights += 1;
            if f.killed {
                e.kills += 1;
                e.ttk += f.secs();
            }
            if f.died {
                e.deaths += 1;
            }
            *e.zones.entry(f.zone.clone()).or_insert(0) += 1;
            e.last = e.last.max(f.end);
            e.my_dmg += f.mine();
            e.secs += f.secs();
            e.best_dps = e.best_dps.max(f.dps(f.mine()));
            for l in &f.loot {
                *e.loot.entry(l.clone()).or_insert(0) += 1;
            }
        }
        let mut v: Vec<K> = m.into_values().collect();
        v.sort_by(|a, b| b.last.cmp(&a.last));
        self.combat_ui.kills_cache = Some((ver.0, ver.1, v.clone()));
        v
            }
        };
        let total_kills: u32 = all.iter().map(|k| k.kills).sum();
        let deaths: u32 = all.iter().map(|k| k.deaths).sum();
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new("💀 Kill tracker").size(20.0).strong().color(pal.reward));
            ui.label(RichText::new(format!("{total_kills} kills of {} different mobs · {deaths} deaths", all.len())).small().color(pal.weak));
            ui.add(egui::TextEdit::singleline(&mut self.combat_ui.search).hint_text("search mob or zone...").desired_width(180.0));
            crate::heraldry::checkbox(ui, &mut self.combat_ui.named_only, "★ named only");
        });
        ui.separator();
        let needle = self.combat_ui.search.trim().to_lowercase();
        let v: Vec<&K> = all
            .iter()
            .filter(|k| (!self.combat_ui.named_only || is_named(&k.name)) && (needle.is_empty() || k.name.to_lowercase().contains(&needle) || k.zones.keys().any(|z| z.to_lowercase().contains(&needle))))
            .collect();
        if v.is_empty() {
            ui.label(RichText::new("Nothing yet - fights show up as you play, or rebuild from your logs in Fight history.").color(pal.weak));
            return;
        }
        let row_h = 44.0;
        egui::ScrollArea::vertical().id_salt("kills_list").auto_shrink([false; 2]).show_rows(ui, row_h, v.len(), |ui, range| {
            for k in &v[range] {
                egui::Frame::none().inner_margin(egui::Margin::symmetric(6.0, 2.0)).show(ui, |ui| {
                    ui.set_height(row_h - 6.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            if is_enemy_pet(&k.name) {
                                ui.label(RichText::new("🐾").small().color(pal.weak)).on_hover_text("A mob's pet - left out of fight totals unless you count it for that fight");
                            } else if is_named(&k.name) {
                                ui.label(RichText::new("★").color(pal.reward)).on_hover_text("Named");
                            }
                            self.ent(ui, &k.name, sources::Ent::Npc, RichText::new(&k.name).strong().color(if is_named(&k.name) { pal.reward } else { pal.orange }));
                            ui.label(RichText::new(format!("{} kill{}", k.kills, if k.kills == 1 { "" } else { "s" })).strong());
                            if k.deaths > 0 {
                                crate::heraldry::label(ui, RichText::new(format!("💀 killed you {}×", k.deaths)).small().color(pal.warn));
                            }
                            ui.label(RichText::new(format!("last {}", ago(k.last))).small().color(pal.weak));
                            if ui.small_button("fights").on_hover_text("Show these fights in Fight history").clicked() {
                                self.combat_ui.search = k.name.clone();
                                self.set_tab(Tab::Fights);
                            }
                        });
                        let mut zs: Vec<(&String, &u32)> = k.zones.iter().collect();
                        zs.sort_by(|a, b| b.1.cmp(a.1));
                        let mut lt: Vec<(&String, &u32)> = k.loot.iter().collect();
                        lt.sort_by(|a, b| b.1.cmp(a.1));
                        let loot = lt.iter().take(4).map(|(n, c)| format!("{n} ×{c}")).collect::<Vec<_>>().join(", ");
                        ui.label(
                            RichText::new(format!(
                                "{} · {} · your DPS avg {:.0}, best {:.0}{}",
                                zs.iter().take(2).map(|z| z.0.as_str()).collect::<Vec<_>>().join(", "),
                                if k.kills > 0 { format!("{}s to kill on average", k.ttk / k.kills as i64) } else { format!("{} fights, no kills", k.fights) },
                                k.my_dmg as f64 / k.secs.max(1) as f64,
                                k.best_dps,
                                if loot.is_empty() { String::new() } else { format!(" · loot: {loot}") }
                            ))
                            .small()
                            .color(pal.weak),
                        );
                    });
                });
            }
        });
    }

    /// Overlay lines: the encounter going on, or the last one until a new one starts.
    pub(crate) fn hud_fight(&self) -> Option<(String, Vec<(String, Color32)>, Vec<(usize, f32)>)> {
        if !self.settings.ov_dps {
            return None;
        }
        let (all, live) = self.combat.encounter();
        if all.is_empty() {
            return None;
        }
        let fs = counted(&all, &self.combat.pets_on).0;
        let f = encounter_fight(&all, &self.combat.pets_on);
        let pal = self.pal;
        let total = f.total().max(1);
        let mut v: Vec<(&String, &Who)> = f.dealt.iter().collect();
        v.sort_by(|a, b| b.1.dmg.cmp(&a.1.dmg));
        let mut lines = Vec::new();
        let mut bars = Vec::new();
        let top = v.first().map(|x| x.1.dmg).unwrap_or(1).max(1);
        for (n, w) in v.iter().take(5) {
            bars.push((lines.len(), w.dmg as f32 / top as f32));
            lines.push((
                format!("{}: {} damage · {:.0} DPS · {:.0}% of all damage", self.who_label(n), num(w.dmg), f.dps(w.dmg), w.dmg as f64 * 100.0 / total as f64),
                if n.as_str() == ME { pal.reward } else { Color32::from_gray(220) },
            ));
        }
        if v.len() > 1 {
            lines.push((format!("Everyone: {} damage · {:.0} DPS", num(f.total()), f.dps(f.total())), Color32::from_gray(200)));
        }
        let healed: u64 = f.split_heals().0.values().map(|w| w.dmg).sum();
        lines.push((format!("Damage you took: {}{}", num(f.taken_by_me()), if healed > 0 { format!(" · Healing: {}", num(healed)) } else { String::new() }), Color32::from_gray(170)));
        let who = if fs.len() > 1 { format!("{} (+{} more)", fs[0].enemy, fs.len() - 1) } else { f.enemy.clone() };
        let state = if live { " · fighting".to_string() } else if f.killed { " · killed ✔".into() } else { " · ended".into() };
        Some((format!("⚔ {who} · {}s fight{state}", f.secs()), lines, bars))
    }
}


/// Damage done, damage taken and healing over the fight, as lines. Hover to read a moment.
pub fn fight_graph(ui: &mut egui::Ui, pal: &Palette, f: &Fight, salt: &str) {
    if f.tl.len() < 2 {
        return;
    }
    let t0 = f.tl.first().map(|x| x.0).unwrap_or(f.start).min(f.start.max(1));
    let t1 = f.tl.last().map(|x| x.0).unwrap_or(f.end).max(f.end);
    let span = (t1 - t0).max(1);
    // buckets: 1s for short fights, wider for long ones (about 60 points across), shown as per second
    let step = ((span as f64 / 60.0).ceil() as i64).max(1);
    let n = (span / step + 1) as usize;
    let mut v = vec![[0f32; 3]; n];
    for &(t, a, b, c) in &f.tl {
        let i = (((t - t0).max(0)) / step) as usize;
        if let Some(x) = v.get_mut(i.min(n - 1)) {
            x[0] += a as f32;
            x[1] += b as f32;
            x[2] += c as f32;
        }
    }
    // a light 3-point smoothing so single big hits don't make spikes everywhere
    let sm: Vec<[f32; 3]> = (0..n)
        .map(|i| {
            let mut o = [0f32; 3];
            let mut w = 0.0;
            for j in i.saturating_sub(1)..=(i + 1).min(n - 1) {
                let k = if j == i { 2.0 } else { 1.0 };
                for c in 0..3 {
                    o[c] += v[j][c] * k;
                }
                w += k;
            }
            o.map(|x| x / w / step as f32)
        })
        .collect();
    let max = sm.iter().flat_map(|x| x.iter().copied()).fold(1.0f32, f32::max);
    // what you're hovering in the tables below (set there last frame): its hits as dots
    let mark_id = egui::Id::new(("fgraph_mark", salt));
    let mark: Option<(usize, String, Vec<(i64, u32)>)> = ui.ctx().data_mut(|d| d.remove_temp(mark_id));
    let cols = [pal.amber, pal.warn, pal.teal];
    let names = ["Damage done", "Damage taken", "Healing"];
    let show: [bool; 3] = [true, sm.iter().any(|x| x[1] > 0.0), sm.iter().any(|x| x[2] > 0.0)];

    ui.horizontal(|ui| {
        crate::heraldry::label(ui, RichText::new("📈 Over the fight").strong());
        for k in 0..3 {
            if show[k] {
                // a colour swatch (the font has no line glyph)
                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 10.0), egui::Sense::hover());
                ui.painter().line_segment([egui::pos2(r.left(), r.center().y), egui::pos2(r.right(), r.center().y)], egui::Stroke::new(3.0_f32, cols[k]));
                ui.label(RichText::new(names[k]).small().color(cols[k]));
            }
        }
        ui.label(RichText::new("(per second)").small().color(pal.weak));
    });
    let w = ui.available_width().min(900.0);
    let h = 140.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let left = 46.0;
    let plot = egui::Rect::from_min_max(egui::pos2(rect.left() + left, rect.top() + 6.0), egui::pos2(rect.right() - 6.0, rect.bottom() - 18.0));
    p.rect_filled(plot, 4.0, Color32::from_black_alpha(40));
    // grid and scale
    for g in 0..=2 {
        let y = plot.bottom() - plot.height() * g as f32 / 2.0;
        p.line_segment([egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)], egui::Stroke::new(0.5_f32, pal.weak.linear_multiply(0.3)));
        let val = max * g as f32 / 2.0;
        p.text(egui::pos2(plot.left() - 4.0, y), egui::Align2::RIGHT_CENTER, short_num(val), egui::FontId::proportional(10.0), pal.weak);
    }
    let x_of = |i: usize| plot.left() + plot.width() * if n > 1 { i as f32 / (n - 1) as f32 } else { 0.0 };
    let y_of = |val: f32| plot.bottom() - plot.height() * (val / max).clamp(0.0, 1.0);
    for k in 0..3 {
        if !show[k] {
            continue;
        }
        let pts: Vec<egui::Pos2> = (0..n).map(|i| egui::pos2(x_of(i), y_of(sm[i][k]))).collect();
        p.add(egui::Shape::line(pts, egui::Stroke::new(2.0_f32, cols[k])));
    }
    // dots for the attack, spell or person you're hovering below
    if let Some((series, name, hits)) = &mark {
        let k = (*series).min(2);
        let big = hits.iter().map(|h| h.1).max().unwrap_or(1).max(1) as f32;
        // one dot per hit, at the exact second it landed, sitting on the line there;
        // hits in the same second stack upward so every one shows
        let mut same: std::collections::HashMap<i64, u32> = std::collections::HashMap::new();
        for &(t, amt) in hits {
            let pos = ((t - t0).max(0) as f32 / step as f32).min((n - 1) as f32);
            let (a, b) = (pos.floor() as usize, (pos.ceil() as usize).min(n - 1));
            let f = pos - pos.floor();
            let line = sm[a][k] * (1.0 - f) + sm[b][k] * f;
            let x = plot.left() + plot.width() * if n > 1 { pos / (n - 1) as f32 } else { 0.0 };
            let nth = same.entry(t).or_insert(0);
            let c = egui::pos2(x, (y_of(line) - *nth as f32 * 5.0).max(plot.top() + 3.0));
            *nth += 1;
            let r = 1.8 + 1.4 * (amt as f32 / big).sqrt();
            p.circle_filled(c, r, cols[k]);
            p.circle_stroke(c, r, egui::Stroke::new(1.0_f32, Color32::WHITE));
        }
        let total: u64 = hits.iter().map(|h| h.1 as u64).sum();
        // the name, top right, on a dark tag so it reads over the lines
        let txt = if hits.is_empty() {
            // fights saved before 1.7.3 have the graph but not each hit's time
            format!("{name}: no hit times for this fight (it's from before the dots were added)")
        } else {
            format!("{name}: {} hit{}, {}", hits.len(), if hits.len() == 1 { "" } else { "s" }, short_num(total as f32))
        };
        let galley = p.layout_no_wrap(txt, egui::FontId::proportional(12.0), cols[k]);
        let tag = egui::Rect::from_min_size(egui::pos2(plot.right() - galley.size().x - 14.0, plot.top() - 2.0), galley.size() + egui::vec2(10.0, 4.0));
        p.rect_filled(tag, 4.0, Color32::from_black_alpha(200));
        p.galley(tag.min + egui::vec2(5.0, 2.0), galley, cols[k]);
    }
    // time labels
    p.text(egui::pos2(plot.left(), plot.bottom() + 2.0), egui::Align2::LEFT_TOP, "0s", egui::FontId::proportional(10.0), pal.weak);
    p.text(egui::pos2(plot.right(), plot.bottom() + 2.0), egui::Align2::RIGHT_TOP, format!("{}s", span), egui::FontId::proportional(10.0), pal.weak);
    // hover: a line and the numbers
    if let Some(pos) = resp.hover_pos() {
        if plot.contains(pos) {
            let i = (((pos.x - plot.left()) / plot.width()) * (n.max(2) - 1) as f32).round().clamp(0.0, (n - 1) as f32) as usize;
            let x = x_of(i);
            p.line_segment([egui::pos2(x, plot.top()), egui::pos2(x, plot.bottom())], egui::Stroke::new(1.0_f32, pal.weak));
            let mut txt = format!("{}s", i as i64 * step);
            for k in 0..3 {
                if show[k] {
                    txt.push_str(&format!("\n{}: {}/s", names[k], short_num(sm[i][k])));
                }
            }
            egui::show_tooltip_at_pointer(ui.ctx(), ui.layer_id(), egui::Id::new(("fgraph", salt)), |ui| {
                ui.label(RichText::new(txt).small());
            });
        }
    }
}

fn short_num(v: f32) -> String {
    if v >= 10_000.0 {
        format!("{:.0}k", v / 1000.0)
    } else if v >= 1000.0 {
        format!("{:.1}k", v / 1000.0)
    } else {
        format!("{v:.0}")
    }
}

#[cfg(test)]
mod graph_tests {
    use super::*;
    #[test]
    fn timeline_ticks_and_merges() {
        let mut f = Fight::default();
        f.tick(10, 0, 100);
        f.tick(10, 0, 50);
        f.tick(12, 1, 30);
        f.tick(11, 2, 20);
        assert_eq!(f.tl, vec![(10, 150, 0, 0), (11, 0, 0, 20), (12, 0, 30, 0)]);
        let mut g = Fight::default();
        g.tick(11, 0, 5);
        let m = merged(&[&f, &g]);
        assert_eq!(m.tl.iter().find(|x| x.0 == 11).copied(), Some((11, 5, 0, 20)));
    }
}

/// Hovering a row in a fight's tables: show its hits as dots on that fight's graph.
/// `table_salt` is the fight's salt plus d (damage done), t (taken) or h (healing).
fn graph_mark(ui: &egui::Ui, table_salt: &str, name: &str, hits: Vec<(i64, u32)>) {
    let (fight, which) = table_salt.split_at(table_salt.len().saturating_sub(1));
    let series = match which {
        "t" => 1usize,
        "h" => 2,
        _ => 0,
    };
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(("fgraph_mark", fight)), (series, name.to_string(), hits)));
    ui.ctx().request_repaint();
}

#[cfg(test)]
mod rebuild_check {
    use super::*;
    /// cargo test rebuild_real -- --ignored --nocapture
    #[test]
    #[ignore]
    fn rebuild_real() {
        let dir = std::path::Path::new("/mnt/user-data/uploads/Everquest Legends/Logs");
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir.join("archive")).unwrap().filter_map(|e| e.ok().map(|e| e.path())).collect();
        paths.sort();
        paths.push(dir.join("eqlog_Aylia_freeport.txt"));
        let t = std::time::Instant::now();
        let c = Combat::rebuild(&paths, "Aylia", 10);
        let with_tl = c.history.iter().filter(|f| f.tl.len() >= 2).count();
        let with_at = c.history.iter().filter(|f| f.dealt.values().any(|w| w.how.values().any(|h| !h.at.is_empty()))).count();
        let bytes: usize = c.history.iter().map(|f| serde_json::to_string(f).unwrap().len()).sum();
        let sp = c.history.iter().filter(|f| is_special(&f.enemy)).count();
        println!("{} fights in {:?}; graph {with_tl}; dots {with_at}; {} MB; named/raid fights {sp}", c.history.len(), t.elapsed(), bytes / 1_000_000);
    }
}

#[cfg(test)]
mod prune_tests {
    use super::*;
    #[test]
    fn keeps_500_ordinary_and_named_encounters() {
        let mut c = Combat::default();
        for i in 0..1200i64 {
            // every 10th encounter is a named one, with an ordinary add in it
            let enc = (i + 1) * 100;
            if i % 10 == 0 {
                c.history.push(Fight { enemy: "Lord Bob".into(), start: enc, end: enc + 5, enc, ..Default::default() });
                c.history.push(Fight { enemy: "a guard".into(), start: enc + 1, end: enc + 6, enc, ..Default::default() });
            } else {
                c.history.push(Fight { enemy: "a rat".into(), start: enc, end: enc + 5, enc, ..Default::default() });
            }
        }
        c.prune();
        let named_enc = c.history.iter().filter(|f| f.enemy == "Lord Bob").count();
        let ordinary = c.history.iter().filter(|f| f.enemy == "a rat").count();
        assert_eq!(named_enc, 120, "every named encounter kept");
        assert_eq!(c.history.iter().filter(|f| f.enemy == "a guard").count(), 120, "adds in a named encounter kept");
        assert_eq!(ordinary, 500);
        // newest kept
        assert_eq!(c.history.last().unwrap().start, 1200 * 100);
    }
}

#[cfg(test)]
mod heal_split_tests {
    use super::*;
    #[test]
    fn mob_self_heals_go_to_enemies() {
        let mut f = Fight { enemy: "a goblin warrior".into(), ..Default::default() };
        f.dealt.entry(ME.into()).or_default().add(1, 10, "slash", "melee", false);
        f.heals.entry(ME.into()).or_default().add(2, 50, "Lifetap", "heal", false);
        f.heals.entry("a goblin warrior".into()).or_default().add(3, 120, "Light Healing", "heal", false);
        f.heals.entry("a goblin shaman".into()).or_default().add(3, 80, "Light Healing", "heal", false);
        f.heals.entry("Jenartik".into()).or_default().add(3, 300, "Greater Healing", "heal", false);
        let (ours, theirs) = f.split_heals();
        assert_eq!(ours.len(), 2, "you and the group cleric");
        assert_eq!(theirs.len(), 2);
    }
}
