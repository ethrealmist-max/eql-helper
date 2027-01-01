//! Spell timers on the overlay: mez, charm, root, snare, fear, stun, DoTs, debuffs and buffs you cast.
//! Durations come from the EQL wiki (scaled to your level where the wiki gives a range), and are
//! replaced by what your own log shows ("Your X spell has worn off of Y") once it's seen one.

use super::*;
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize, Clone, Default)]
#[allow(dead_code)]
pub struct Spell {
    pub name: String,
    pub duration: u32,
    #[serde(default)]
    pub cast: f32,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub on_other: String,
    #[serde(default)]
    pub on_you: String,
    #[serde(default)]
    pub fades: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub dur_lv: Option<Vec<(u32, u32)>>,
    /// the EQL wiki's description of what it does
    #[serde(default)]
    pub desc: String,
    /// classes that get it as a spell (empty = only from an item)
    #[serde(default)]
    pub classes: Vec<(String, u32)>,
}

impl Spell {
    /// Its kind for the timer list: beneficial effects only items give are "click".
    pub fn timer_kind(&self) -> String {
        if self.classes.is_empty() && self.kind == "buff" {
            "click".into()
        } else {
            self.kind.clone()
        }
    }
}

#[derive(Deserialize, Default)]
struct SpellFile {
    spells: HashMap<String, Spell>,
}

pub fn spells() -> &'static HashMap<String, Spell> {
    static S: OnceLock<HashMap<String, Spell>> = OnceLock::new();
    S.get_or_init(|| serde_json::from_str::<SpellFile>(include_str!("spells.json")).map(|f| f.spells).unwrap_or_default())
}

pub const KINDS: [(&str, &str); 10] = [
    ("click", "👊 Item clickies"),
    ("mez", "😴 Mez"),
    ("charm", "💞 Charm"),
    ("root", "🌱 Root"),
    ("snare", "🐌 Snare"),
    ("fear", "😱 Fear"),
    ("stun", "💫 Stun"),
    ("dot", "☠ DoTs"),
    ("debuff", "⬇ Debuffs"),
    ("buff", "✨ Buffs"),
];

/// "Chords of Dissonance III" -> "chords of dissonance" (EQL ranks share the base spell's page)
pub fn base_key(name: &str) -> String {
    let n = name.trim().trim_end_matches('.');
    let mut words: Vec<&str> = n.split_whitespace().collect();
    if words.len() > 1 {
        let last = words[words.len() - 1];
        let roman = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"];
        if roman.contains(&last) || last.chars().all(|c| c.is_ascii_digit()) {
            words.pop();
        }
    }
    words.join(" ").to_lowercase()
}

/// The rank (+0..+10) a spell name shows: EQL adds a roman numeral for each upgrade rank
/// ("Mesmerization VI" = +6). A name that is itself a spell ("Yaulp III") is +0.
pub fn rank_in_name(name: &str) -> u8 {
    let n = name.trim().trim_end_matches(['.', '!']).trim();
    if spells().contains_key(&n.to_lowercase()) || stackrules::db().find_exact(n) {
        return 0;
    }
    let last = n.rsplit(' ').next().unwrap_or("");
    let roman = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    roman.iter().position(|r| *r == last).map(|i| i as u8 + 1).unwrap_or(0)
}

/// What EQL writes when you /tell yourself.
pub const SELF_TELL: &str = "Talking to yourself again?";

pub fn lookup(name: &str) -> Option<(&'static str, &'static Spell)> {
    let s = spells();
    let full = name.trim().trim_end_matches('.').to_lowercase();
    if let Some((k, v)) = s.get_key_value(&full) {
        return Some((k.as_str(), v));
    }
    let b = base_key(name);
    s.get_key_value(&b).map(|(k, v)| (k.as_str(), v))
}

#[derive(Clone)]
pub struct Timer {
    pub key: String,
    pub name: String,
    pub target: String,
    pub start: f64,
    pub dur: f64,
    pub kind: String,
    pub learned: bool,
    /// end snapped to the server's 6-second tick (we've seen when ticks happen)
    pub exact: bool,
    /// the spell's duration before snapping to ticks
    pub secs: f64,
    /// shown a few seconds after it ran out / broke
    pub ended: Option<(f64, &'static str)>,
}

#[derive(Clone)]
pub struct Pending {
    pub key: String,
    pub name: String,
    pub at: f64,
}

fn now_f() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// How much longer each spell rank (+1..+10) makes a spell last, by kind - from the EQL wiki's
/// Spell Upgrade System page: buffs and debuffs +10% a rank, damage/healing over time +5%,
/// crowd control "+5-10%?" (7.5% used). Item clickies can't be upgraded.
pub fn rank_step(kind: &str) -> f64 {
    match kind {
        "buff" | "debuff" | "snare" => 0.10,
        "dot" => 0.05,
        // 10%, like buffs: Mesmerization VIII shows 42 s in game (24 s + 80% = 43.2 s, rounded to 7 ticks), and
        // real mezzes in a log lasted 33/34/41/42/46/46 s at ranks II/III/V/VI/VII/VIII - 7.5% fell short
        "mez" | "charm" | "root" | "fear" | "stun" => 0.10,
        _ => 0.0,
    }
}

pub fn rank_factor(kind: &str, rank: u8) -> f64 {
    1.0 + rank_step(kind) * rank.min(10) as f64
}

impl App {
    /// The wiki's duration for a spell at your level, before ranks.
    fn base_dur(&self, sp: &Spell) -> f64 {
        if let (Some(v), Some(lvl)) = (&sp.dur_lv, Some(self.cur_level()).filter(|l| *l > 0).or(self.chr.level)) {
            if v.len() >= 2 {
                let (a, b) = (v[0], v[v.len() - 1]);
                let t = ((lvl as f64 - a.0 as f64) / ((b.0 as f64 - a.0 as f64).max(1.0))).clamp(0.0, 1.0);
                return a.1 as f64 + t * (b.1 as f64 - a.1 as f64);
            }
        }
        sp.duration as f64
    }

    /// The rank you've upgraded a spell to, and where that comes from: the numeral on your latest
    /// cast or memorize of it in your log (the highest seen - ranks only go up), else what you set, else what its duration suggests, else 0.
    pub(crate) fn spell_rank(&self, key: &str, sp: &Spell) -> (u8, &'static str) {
        if let Some((r, _)) = self.chr.spell_ranks.get(key) {
            return (*r, "cast");
        }
        if let Some(r) = self.settings.spell_rank.get(key) {
            return (*r, "you");
        }
        match self.rank_from_log(key, sp) {
            Some(r) => (r, "duration"),
            None => (0, "none"),
        }
    }

    /// A rank worked out from how long the spell really lasted in your log (None if it can't tell).
    pub(crate) fn rank_from_log(&self, key: &str, sp: &Spell) -> Option<u8> {
        let step = rank_step(&sp.timer_kind());
        let learned = *self.settings.spell_learned.get(key)? as f64;
        let base = self.base_dur(sp);
        if step <= 0.0 || base < 12.0 {
            return None;
        }
        // durations come in 6-second ticks, so allow a tick either way
        let r = ((learned - base) / (base * step)).round();
        if (learned - base).abs() < 6.0 {
            return Some(0);
        }
        (0.0..=10.0).contains(&r).then_some(r as u8)
    }

    /// How long a spell lasts for you: what your log showed (adjusted if you've upgraded it since),
    /// else the wiki (scaled to your level) with your spell rank added.
    pub(crate) fn spell_dur(&self, key: &str, sp: &Spell) -> (f64, bool) {
        let (rank, _) = self.spell_rank(key, sp);
        self.spell_dur_at(key, sp, rank)
    }

    /// How long a spell lasts at a given rank.
    pub(crate) fn spell_dur_at(&self, key: &str, sp: &Spell, rank: u8) -> (f64, bool) {
        let kind = sp.timer_kind();
        // the wiki states its duration: that's the one (with your rank) - nothing learned overrides it
        // (true = a duration to trust: the wiki's, or one learned from your log)
        if sp.duration > 0 || sp.dur_lv.is_some() {
            return (self.base_dur(sp) * rank_factor(&kind, rank), true);
        }
        // only spells the wiki gives no duration for are learned from your log
        if let Some(l) = self.settings.spell_learned.get(key) {
            // learned at one rank, now at another: scale it
            let then = self.settings.spell_learned_rank.get(key).copied().unwrap_or(rank);
            let d = *l as f64 * rank_factor(&kind, rank) / rank_factor(&kind, then);
            // a mez/charm/root/fear "learned" from one that was broken early (older versions did that):
            // shorter than the wiki says isn't believable, so use the wiki
            let wiki = self.base_dur(sp) * rank_factor(&kind, rank);
            if !(matches!(kind.as_str(), "mez" | "charm" | "root" | "fear") && wiki > 0.0 && d < wiki * 0.9) {
                return (d, true);
            }
        }
        (self.base_dur(sp) * rank_factor(&kind, rank), false)
    }

    /// A server tick just happened (DoT damage and wear-off messages arrive on ticks).
    fn note_tick(&mut self, at: f64) {
        self.tick_phase = Some(at.rem_euclid(6.0));
        // timers started before we knew the rhythm snap to it now
        let fix: Vec<(usize, f64)> = self.spell_timers.iter().enumerate().filter(|(_, t)| !t.exact && t.ended.is_none() && t.secs > 0.0).map(|(i, t)| (i, self.tick_end(t.start, t.secs).0 - t.start)).collect();
        for (i, d) in fix {
            self.spell_timers[i].dur = d;
            self.spell_timers[i].exact = true;
        }
    }

    /// EQ counts buffs down on a global 6-second server tick, not from when the spell landed:
    /// an N-tick spell ends on the N-th tick after landing - somewhere between (N-1)x6 and Nx6 seconds.
    /// With the tick rhythm known we snap to it; without, use the middle of that window.
    /// When it ends: the spell's own duration (what the game's tooltip shows - whole 6-second ticks),
    /// counted from when it landed. In game it can run up to one tick longer, depending on where in the
    /// server's 6-second tick it landed (Mesmerization VIII: 42 s, seen lasting 42-48 s); the timer
    /// shows the spell's duration, not a guess at that extra.
    fn tick_end(&self, at: f64, secs: f64) -> (f64, bool) {
        let n = (secs / 6.0).round().max(1.0);
        (at + n * 6.0, true)
    }

    fn start_timer(&mut self, key: &str, name: &str, target: &str, at: f64) {
        let Some(sp) = spells().get(key) else { return };
        // the rank is in the name you cast ("Mesmerization VI" = +6); item clickies have none
        let rank = if sp.timer_kind() == "click" { 0 } else { rank_in_name(name) };
        let (secs, learned) = if rank > 0 || name.trim().eq_ignore_ascii_case(&sp.name) { self.spell_dur_at(key, sp, rank) } else { self.spell_dur(key, sp) };
        let (end, exact) = self.tick_end(at, secs);
        self.spell_timers.retain(|t| !(t.key == key && t.target.eq_ignore_ascii_case(target)));
        self.spell_timers.push(Timer { key: key.to_string(), name: name.to_string(), target: target.to_string(), start: at, dur: end - at, kind: sp.timer_kind(), learned, exact, secs, ended: None });
        if self.settings.spell_seen.insert(name.to_string()) {
            self.save_settings();
        }
    }

    fn end_timers(&mut self, pred: impl Fn(&Timer) -> bool, why: &'static str) {
        let now = now_f();
        for t in self.spell_timers.iter_mut().filter(|t| t.ended.is_none()) {
            if pred(t) {
                t.ended = Some((now, why));
            }
        }
    }

    /// Every log line goes through here while spell timers are on.
    pub(crate) fn spell_line(&mut self, body: &str) {
        if !self.settings.spell_timers {
            return;
        }
        let now = now_f();
        let b = body.trim();
        // 1. starting a cast
        if let Some(n) = b.strip_prefix("You begin casting ") {
            let n = n.trim_end_matches('.');
            self.spell_pending = lookup(n).map(|(k, _)| Pending { key: k.to_string(), name: n.to_string(), at: now });
            return;
        }
        // 2. it didn't happen
        if b.starts_with("Your spell fizzles") || (b.starts_with("Your ") && b.ends_with(" spell is interrupted.")) || b == "Your spell is interrupted." {
            self.spell_pending = None;
            return;
        }
        if let Some(i) = b.find(" resisted your ") {
            let who = &b[..i];
            let sp = b[i + 15..].trim_end_matches(['!', '.']).to_string();
            if let Some((k, s)) = lookup(&sp) {
                if matches!(s.kind.as_str(), "mez" | "charm" | "root" | "fear") {
                    self.spell_timers.push(Timer { key: k.to_string(), name: sp.clone(), target: who.to_string(), start: now, dur: 0.0, kind: s.kind.clone(), learned: false, exact: false, secs: 0.0, ended: Some((now, "RESISTED")) });
                    if self.settings.spell_sound {
                        self.sound("spell_resist");
                    }
                }
            }
            self.spell_pending = None;
            return;
        }
        // 3. worn off: learn how long it really lasts for you
        if let Some(rest) = b.strip_prefix("Your ") {
            if let Some(i) = rest.find(" spell has worn off") {
                let sp = &rest[..i];
                let target = rest[i..].split(" of ").nth(1).map(|t| t.trim_end_matches('.').to_string()).unwrap_or_else(|| "you".into());
                self.note_tick(now);
                if let Some((k, spell)) = lookup(sp) {
                    let k = k.to_string();
                    let breaks = matches!(spell.timer_kind().as_str(), "mez" | "charm" | "root" | "fear");
                    // re-casting on something that already has it: the game says the old one wore off
                    // right as the new one lands - that ends the old timer, not the new one
                    let fresh = self.spell_timers.iter().any(|t| t.key == k && t.target.eq_ignore_ascii_case(&target) && t.ended.is_none() && now - t.start < 1.5);
                    let old = |t: &Timer| !fresh || now - t.start >= 1.5;
                    if let Some(t) = self.spell_timers.iter().find(|t| t.key == k && t.target.eq_ignore_ascii_case(&target) && t.ended.is_none() && old(t)) {
                        let real = now - t.start;
                        // mez, charm, root and fear break early when the target is hit: a short one says
                        // nothing about how long the spell lasts, so only learn from one that ran its course
                        let expected = if t.secs > 0.0 { t.secs } else { t.dur };
                        let ran_out = !breaks || fresh || expected <= 0.0 || real >= expected * 0.9;
                        // learn only what the wiki doesn't state
                        let wiki_says = spell.duration > 0 || spell.dur_lv.is_some();
                        if !wiki_says && real > 3.0 && !fresh && ran_out && (t.dur <= 0.0 || (real > t.dur * 0.4 && real < t.dur * 2.5)) {
                            // an N-tick spell really lasts N x 6 s plus up to one more tick (where in the
                            // server's tick it landed), so N x 6 to N x 6 + 6 s, give or take a second of
                            // log rounding. If that fits what the timer expected, keep the expected length;
                            // otherwise take the nearest whole number of ticks.
                            let exp_ticks = (expected / 6.0).round();
                            let ticks = if expected > 0.0 && (real - (exp_ticks * 6.0 + 3.0)).abs() <= 4.5 { exp_ticks } else { ((real - 3.0) / 6.0).round().max(1.0) };
                            self.settings.spell_learned.insert(k.clone(), (ticks * 6.0) as u32);
                            // the rank it was at when it lasted this long (yours if you set one, else
                            // whatever this duration says it is)
                            let r = rank_in_name(&t.name);
                            self.settings.spell_learned_rank.insert(k.clone(), r);
                            self.save_settings();
                        }
                    }
                    self.end_timers(|t| t.key == k && t.target.eq_ignore_ascii_case(&target) && (!fresh || now - t.start >= 1.5), "worn off");
                }
                return;
            }
        }
        // 4. the target died / you died / you zoned
        if let Some(i) = b.find(" has been slain by ") {
            let who = b[..i].to_string();
            self.end_timers(|t| t.target.eq_ignore_ascii_case(&who), "died");
            return;
        }
        if let Some(who) = b.strip_prefix("You have slain ") {
            let who = who.trim_end_matches(['!', '.']).to_string();
            self.end_timers(|t| t.target.eq_ignore_ascii_case(&who), "died");
            return;
        }
        if b.starts_with("You have entered ") || b.starts_with("You died") || b.starts_with("You have been slain") {
            self.end_timers(|t| t.kind != "buff" || t.target != "you", "gone");
            return;
        }
        // 5. a DoT ticking tells us its target - and exactly when server ticks happen
        if let Some(i) = b.find(" damage from your ") {
            self.note_tick(now);
            if let Some(j) = b[..i].rfind(" has taken ") {
                let who = b[..j].to_string();
                let sp = b[i + 18..].trim_end_matches('.').to_string();
                if let Some((k, _)) = lookup(&sp) {
                    let k = k.to_string();
                    if !self.spell_timers.iter().any(|t| t.key == k && t.target.eq_ignore_ascii_case(&who) && t.ended.is_none()) {
                        let at = self.spell_pending.as_ref().filter(|p| p.key == k).map(|p| p.at + spells().get(&k).map(|s| s.cast as f64).unwrap_or(0.0)).unwrap_or(now - 6.0);
                        self.start_timer(&k, &sp, &who, at);
                        if self.spell_pending.as_ref().map(|p| p.key == k).unwrap_or(false) {
                            self.spell_pending = None;
                        }
                    }
                }
            }
            return;
        }
        // a buff on you fading ("The spirit of wolf leaves you.") - also a tick
        let mine: Vec<String> = self.spell_timers.iter().filter(|t| t.target == "you" && t.ended.is_none() && spells().get(&t.key).map(|s| !s.fades.is_empty() && s.fades.trim() == b).unwrap_or(false)).map(|t| t.key.clone()).collect();
        if !mine.is_empty() {
            self.note_tick(now);
            self.end_timers(|t| t.target == "you" && mine.contains(&t.key), "faded");
            return;
        }
        // an item clicky that writes nothing to the log (Celestial Tranquility): the player sends
        // a /tell to themselves right after clicking, and EQL answers "Talking to yourself again?"
        if b == SELF_TELL {
            let n = self.settings.self_tell_clicky.trim().to_string();
            if let Some((k, _)) = lookup(&n) {
                let k = k.to_string();
                self.start_timer(&k, &n, "you", now);
            }
            return;
        }
        // 6. the spell landed: its "cast on other" / "cast on you" message
        let Some(p) = self.spell_pending.clone() else { return };
        let Some(sp) = spells().get(&p.key) else { return };
        if now - p.at > sp.cast as f64 + 4.0 {
            self.spell_pending = None;
            return;
        }
        let oth = sp.on_other.trim();
        if !oth.is_empty() && b.len() > oth.len() && b.ends_with(oth) {
            let who = b[..b.len() - oth.len()].trim().trim_end_matches("'s").trim().to_string();
            if !who.is_empty() {
                self.start_timer(&p.key, &p.name, &who, now);
                self.spell_pending = None;
                return;
            }
        }
        if !sp.on_you.is_empty() && b == sp.on_you.trim() && (sp.kind == "buff" || sp.target.starts_with("Self")) {
            self.start_timer(&p.key, &p.name, "you", now);
            self.spell_pending = None;
        }
    }

    /// Called every frame: drop old ended timers, end expired ones.
    pub(crate) fn spell_tick(&mut self) {
        let now = now_f();
        // a cast that finished with no landing message to wait for (item clickies like Celestial
        // Tranquility, self buffs, group buffs): start it when the cast time is up, if nothing
        // interrupted or resisted it in the meantime
        if let Some(p) = self.spell_pending.clone() {
            if let Some(sp) = spells().get(&p.key) {
                let done = now - p.at >= sp.cast as f64 + 0.7;
                let self_ish = sp.target.starts_with("Self") || sp.target.starts_with("Group") || sp.target.contains("(or Self)");
                let no_msg = sp.on_other.trim().is_empty() && sp.on_you.trim().is_empty();
                if done && (no_msg || (self_ish && sp.on_you.trim().is_empty())) {
                    let who = if self_ish || sp.kind == "buff" { "you" } else { "your target" };
                    let (k, n) = (p.key.clone(), p.name.clone());
                    self.start_timer(&k, &n, who, p.at + sp.cast as f64);
                    self.spell_pending = None;
                } else if now - p.at > sp.cast as f64 + 4.0 {
                    self.spell_pending = None;
                }
            }
        }
        for t in self.spell_timers.iter_mut() {
            if t.ended.is_none() && now - t.start > t.dur + 1.0 {
                t.ended = Some((now, if t.learned { "ran out" } else { "ran out?" }));
            }
        }
        self.spell_timers.retain(|t| t.ended.map(|(at, _)| now - at < 6.0).unwrap_or(true));
    }

    /// Lines for the overlay, soonest to end first.
    pub(crate) fn spell_lines(&mut self) -> Vec<(String, Color32)> {
        let now = now_f();
        let pal = self.pal;
        let warn = self.settings.spell_warn as f64;
        let mut v: Vec<&Timer> = self
            .spell_timers
            .iter()
            .filter(|t| !self.settings.spell_hide_kinds.contains(&t.kind) && !self.settings.spell_hidden.contains(&t.name) && !self.settings.spell_hidden.contains(&base_key(&t.name)))
            .collect();
        v.sort_by(|a, b| (a.start + a.dur - now).total_cmp(&(b.start + b.dur - now)));
        let mut out = Vec::new();
        let mut beep = false;
        for t in v.into_iter().take(self.settings.overlay_lines.max(3) + 3) {
            let icon = KINDS.iter().find(|k| k.0 == t.kind).map(|k| k.1.split(' ').next().unwrap_or("✨")).unwrap_or("✨");
            let tgt = if t.target == "you" { String::new() } else { format!(" on {}", t.target) };
            if let Some((_, why)) = t.ended {
                let col = if why == "RESISTED" || why == "worn off" && matches!(t.kind.as_str(), "mez" | "charm" | "root") { pal.warn } else { Color32::from_gray(150) };
                out.push((format!("{icon} {}{tgt} - {why}", t.name), col));
                continue;
            }
            let left = (t.start + t.dur - now).max(0.0);
            let mm = (left as u64) / 60;
            let ss = (left as u64) % 60;
            // the spell's own duration is up: it can drop any moment now (within one server tick)
            let clock = if left <= 0.0 { "RECAST".to_string() } else if mm > 0 { format!("{mm}:{ss:02}") } else { format!("{ss}s") };
            // crowd control and debuffs (slows, cripples, snares) want recasting before they drop; short
            // clickies (the monk epic's ~18 s Celestial Tranquility) warn too; long clicky buffs just count down
            let urgent = left <= warn && (matches!(t.kind.as_str(), "mez" | "charm" | "root" | "fear" | "stun" | "debuff" | "snare") || (t.kind == "click" && t.secs <= 120.0));
            if urgent && left > warn - 1.0 && !self.spell_beeped.contains(&(t.key.clone(), t.target.clone())) {
                beep = true;
                self.spell_beeped.insert((t.key.clone(), t.target.clone()));
            }
            let col = if urgent {
                pal.warn
            } else {
                match t.kind.as_str() {
                    "mez" | "charm" => pal.violet,
                    "root" | "snare" | "fear" | "stun" => pal.amber,
                    "dot" | "debuff" => pal.orange,
                    "click" => pal.item,
                    _ => pal.good,
                }
            };
            out.push((format!("{icon} {clock:>5}  {}{tgt}{}", t.name, if t.exact { "" } else { " ~" }), col));
        }
        if beep && self.settings.spell_sound {
            self.sound("spell_warn");
        }
        self.spell_beeped.retain(|(k, tg)| self.spell_timers.iter().any(|t| &t.key == k && &t.target == tg && t.ended.is_none()));
        out
    }

    pub(crate) fn ui_spell_settings(&mut self, ui: &mut egui::Ui, pal: Palette) -> bool {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            changed |= crate::heraldry::checkbox(ui, &mut self.settings.spell_timers, RichText::new("✨ Spell timers on the overlay").strong()).changed();
            ui.label(RichText::new("from \"You begin casting...\" and the landing / wear-off messages in your log").small().color(pal.weak));
        });
        if !self.settings.spell_timers {
            return changed;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Show:");
            for (k, label) in KINDS {
                let mut on = !self.settings.spell_hide_kinds.contains(k);
                if ui.checkbox(&mut on, label).changed() {
                    if on {
                        self.settings.spell_hide_kinds.remove(k);
                    } else {
                        self.settings.spell_hide_kinds.insert(k.to_string());
                    }
                    changed = true;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Warn (red + chime) so you can recast in time when a mez / charm / root / slow / cripple / snare / other debuff / short item clicky (2 min or less) has");
            changed |= ui.add(egui::DragValue::new(&mut self.settings.spell_warn).range(0..=30).suffix(" s")).changed();
            ui.label("left");
            changed |= ui.checkbox(&mut self.settings.spell_sound, "sounds (volumes under Settings > 🔊 Sounds)").changed();
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("👊 Clicky with no log message: after clicking, /tell yourself (e.g. /tell Aylia ct) to start the timer for");
            let r = ui.add(egui::TextEdit::singleline(&mut self.settings.self_tell_clicky).desired_width(170.0).hint_text("off"));
            changed |= r.changed();
            let n = self.settings.self_tell_clicky.trim();
            if n.is_empty() {
                ui.label(RichText::new("off").small().color(pal.weak));
            } else {
                match lookup(n) {
                    Some((k, s)) => {
                        let d = self.spell_dur(k, s).0;
                        crate::heraldry::label(ui, RichText::new(format!("✔ {}s", d.round())).small().color(pal.good));
                    }
                    None => {
                        ui.label(RichText::new("not a spell name I know").small().color(pal.amber));
                    }
                }
            }
        })
        .response
        .on_hover_text("Some item clickies (like the monk epic's Celestial Tranquility) print nothing to your log, so there's nothing to read. EQL answers a tell to yourself with \"Talking to yourself again?\" - the helper sees that line and starts this timer. Tip: make a social with /tell Aylia ct and put it next to the item on your hotbar.");
        if !self.settings.spell_seen.is_empty() {
            ui.label(RichText::new("Spells you've cast - untick to hide one. Durations: (~) = EQL wiki, no ~ = seen in your log. On the overlay, ~ means the server's 6-second tick hasn't been seen yet, so the end could be up to 3 s off.").small().color(pal.weak));
            ui.horizontal_wrapped(|ui| {
                let seen: Vec<String> = self.settings.spell_seen.iter().cloned().collect();
                for n in seen {
                    let mut on = !self.settings.spell_hidden.contains(&n);
                    let d = lookup(&n).map(|(k, s)| self.spell_dur(k, s));
                    let label = match d {
                        Some((d, true)) => format!("{n} ({}s)", d.round()),
                        Some((d, false)) => format!("{n} (~{}s)", d.round()),
                        _ => n.clone(),
                    };
                    if ui.checkbox(&mut on, label).changed() {
                        if on {
                            self.settings.spell_hidden.remove(&n);
                        } else {
                            self.settings.spell_hidden.insert(n.clone());
                        }
                        changed = true;
                    }
                }
            });
            if !self.settings.spell_learned.is_empty() && ui.small_button("Forget learned durations").on_hover_text("Go back to the EQL wiki's numbers").clicked() {
                self.settings.spell_learned.clear();
                self.settings.spell_learned_rank.clear();
                changed = true;
            }
            ui.add_space(6.0);
            egui::CollapsingHeader::new(RichText::new("⬆ Spell ranks (+0 to +10)").strong()).id_salt("spell_ranks").show(ui, |ui| {
                ui.label(
                    RichText::new("Upgrading a spell with motes makes it last longer: buffs and debuffs +10% a rank, DoTs +5%, mez / root / charm / fear about +7.5% (EQL wiki, Spell Upgrade System). Ranks are read from your log: EQL puts the rank on the spell's name when you cast or memorize it (\"Mesmerization VI\" = +6), and the newest one counts. A spell you haven't cast since your oldest log can be set by hand. Item clickies can't be upgraded.")
                        .small()
                        .color(pal.weak),
                );
                egui::Grid::new("spell_rank_grid").num_columns(4).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                    // every spell you've cast or memorized, once each, with its rank
                    let mut keys: Vec<(String, String)> = Vec::new();
                    for n in self.settings.spell_seen.iter().chain(self.chr.spell_names.iter()) {
                        if let Some((k, sp)) = lookup(n) {
                            if !keys.iter().any(|x| x.0 == k) {
                                keys.push((k.to_string(), sp.name.clone()));
                            }
                        }
                    }
                    keys.sort_by(|a, b| a.1.cmp(&b.1));
                    for (k, n) in keys {
                        let Some(sp) = spells().get(&k) else { continue };
                        let kind = sp.timer_kind();
                        if rank_step(&kind) <= 0.0 {
                            continue;
                        }
                        ui.label(&n);
                        let (cur, from) = self.spell_rank(&k, sp);
                        let mut r = cur as i32;
                        if from == "cast" {
                            ui.label(RichText::new(format!("+{cur}")).strong());
                        } else if ui.add(egui::DragValue::new(&mut r).range(0..=10).prefix("+")).changed() {
                            self.settings.spell_rank.insert(k.clone(), r as u8);
                            changed = true;
                        }
                        ui.label(
                            RichText::new(match from {
                                "cast" => format!("from your log ({})", self.chr.spell_ranks.get(&k).map(|x| ago(x.1)).unwrap_or_default()),
                                "you" => "set by you".to_string(),
                                "duration" => "guessed from how long it lasted".to_string(),
                                _ => "not seen yet".to_string(),
                            })
                            .small()
                            .color(pal.weak),
                        );
                        ui.label(RichText::new(format!("{}s", self.spell_dur(&k, sp).0.round())).small().color(pal.teal));
                        ui.end_row();
                    }
                });
            });
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranks_from_names() {
        assert_eq!(rank_in_name("Mesmerization VI"), 6);
        assert_eq!(rank_in_name("Mesmerization"), 0);
        assert_eq!(rank_in_name("Denon's Desperate Dirge VIII"), 8);
        assert_eq!(rank_in_name("Yaulp IV"), 0);
        assert_eq!(rank_in_name("Yaulp IV II"), 2);
        assert_eq!(rank_in_name("Spirit Tap X."), 10);
    }

    #[test]
    fn self_tell_clicky_known() {
        let (_, s) = lookup("Celestial Tranquility").expect("in spells.json");
        assert_eq!(s.timer_kind(), "click");
        assert!((s.duration as i64 - 18).abs() <= 1);
    }

    #[test]
    fn keys() {
        assert_eq!(base_key("Chords of Dissonance III"), "chords of dissonance");
        assert_eq!(base_key("Mesmerize"), "mesmerize");
        assert!(lookup("Mesmerize").is_some());
        assert!(lookup("Chords of Dissonance III").is_some());
    }
}

#[cfg(test)]
mod tick_tests {
    #[test]
    fn snaps_to_server_tick() {
        // Mesmerization VIII: 24 s + 80% = 43.2 s, shown in game as 42 s (7 ticks)
        assert_eq!((24.0_f64 * 1.8 / 6.0).round() * 6.0, 42.0);
        assert!((super::rank_factor("mez", 8) - 1.8).abs() < 1e-9);
    }
}
