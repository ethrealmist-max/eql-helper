//! Spell stacking: when a spell of yours (cast, proc, click or song) is blocked by another spell, or
//! gets overwritten by one. From your log:
//!   "Your Major Shielding spell did not take hold. (Blocked by Bramblecoat.)"
//!   "Your Storm Strength spell did not take hold on Technicz. (Blocked by Strength.)"
//!   "Your Tashani spell on a shiverback has been overwritten."
//! A block line names the spell in the way. An overwrite line doesn't, so the app looks at the few
//! seconds before it: what landed on that target ("Technicz feels much faster." = a haste spell) and
//! who began casting what.

use super::*;
use regex::Regex;
use std::collections::VecDeque;
use std::sync::OnceLock;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct StackEv {
    pub t: i64,
    /// "blocked" or "overwritten"
    pub kind: String,
    /// your spell
    pub mine: String,
    /// you cast it (false: a proc, click or song effect - no "You begin casting" for it)
    pub cast: bool,
    /// who it was for ("you", "Technicz", "a shiverback")
    pub target: String,
    /// the other spell (blocked by / overwritten by), when known
    pub other: String,
    /// who cast the other spell, when known
    #[serde(default)]
    pub by: String,
    /// for overwrites: true when the other spell is the app's best guess, not certain
    #[serde(default)]
    pub guess: bool,
    /// for overwrites: other spells that fit too
    #[serde(default)]
    pub maybe: Vec<String>,
    #[serde(default)]
    pub zone: String,
    /// why, by the stacking rules ("both have Haste in slot 1 and Alacrity is stronger")
    #[serde(default)]
    pub why: String,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Stacking {
    pub events: Vec<StackEv>,
    /// spells (and clickies) you've begun casting or singing, by name: how many times, and the last time
    pub casts: BTreeMap<String, (u32, i64)>,
    #[serde(skip)]
    recent: VecDeque<(i64, String)>,
    #[serde(skip)]
    pub zone: String,
    #[serde(skip)]
    pub rev: u64,
    #[serde(skip)]
    pub dirty: bool,
    /// landing messages the app looked up itself (wiki / Lucy): others' text -> spells, your text -> spells
    #[serde(skip)]
    extra_other: HashMap<String, Vec<String>>,
    #[serde(skip)]
    extra_you: HashMap<String, Vec<String>>,
    /// what your log has shown: (spell on, spell cast) -> (blocked or overwrites, times)
    #[serde(skip)]
    seen: Option<(u64, HashMap<(String, String), (stackrules::Verdict, u32)>)>,
}

fn rx(p: &str) -> Regex {
    Regex::new(p).unwrap()
}

/// "Mesmerization V" -> "Mesmerization" (EQL rank suffixes)
pub fn base_spell(s: &str) -> String {
    let s = s.trim().trim_end_matches('.');
    let romans = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"];
    match s.rsplit_once(' ') {
        Some((h, r)) if romans.contains(&r) => h.to_string(),
        _ => s.to_string(),
    }
}

/// Landing messages -> spells: (others' text like "feels much faster.", your text like "You feel much faster.")
fn landing() -> &'static (HashMap<String, Vec<String>>, HashMap<String, Vec<String>>) {
    static L: OnceLock<(HashMap<String, Vec<String>>, HashMap<String, Vec<String>>)> = OnceLock::new();
    L.get_or_init(|| {
        let mut other: HashMap<String, Vec<String>> = HashMap::new();
        let mut you: HashMap<String, Vec<String>> = HashMap::new();
        for (k, s) in spelltimers::spells().iter() {
            let name = if s.name.is_empty() { k.clone() } else { s.name.clone() };
            let o = s.on_other.trim().to_lowercase();
            if o.len() > 4 {
                other.entry(o).or_default().push(name.clone());
            }
            let y = s.on_you.trim().to_lowercase();
            if y.len() > 4 {
                you.entry(y).or_default().push(name);
            }
        }
        for v in other.values_mut().chain(you.values_mut()) {
            v.sort();
            v.dedup();
        }
        (other, you)
    })
}

/// Is this event about a beneficial spell (a buff)? By the spell data, else by its target (mobs get debuffs).
pub fn is_buff(e: &StackEv) -> bool {
    if let Some(v) = stackrules::db().find(&e.mine) {
        return v.sp.g != 0;
    }
    let t = e.target.as_str();
    !(t.starts_with("a ") || t.starts_with("an ") || t.starts_with("A ") || t.starts_with("An ") || t.chars().next().map(|c| c.is_lowercase() && t != "you").unwrap_or(false))
}

/// The stacking rules' reason, for `worn` being on and `cast` landing.
fn rule_why(worn: &str, cast: &str) -> String {
    if let Some(w) = stackrules::rank_check(worn, cast) {
        return w.reason;
    }
    let d = stackrules::db();
    match (d.find(worn), d.find(cast)) {
        (Some(a), Some(b)) => stackrules::check(a, b, 55, 55).reason,
        _ => String::new(),
    }
}

/// Cheap first look: could this line matter here? (casts and landing messages go in the look-back too)
pub fn wanted(line: &str) -> bool {
    !(line.contains(" tells ") || line.contains(" says, ") || line.contains(" shouts, ") || line.contains(" auctions, ") || line.contains(" says out of character"))
}

impl Stacking {
    fn path() -> PathBuf {
        app_dir().join("eql_spell_stacking.json")
    }
    pub fn load() -> Self {
        std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&mut self) {
        if let Ok(t) = serde_json::to_string(self) {
            let _ = std::fs::write(Self::path(), t);
        }
        self.dirty = false;
    }

    /// Add looked-up landing messages for a spell.
    pub fn add_messages(&mut self, spell: &str, m: &lookups::SpellMsg) {
        if m.on_other.trim().len() > 4 {
            let v = self.extra_other.entry(m.on_other.trim().to_lowercase()).or_default();
            if !v.iter().any(|x| x == spell) {
                v.push(spell.to_string());
            }
        }
        if m.on_you.trim().len() > 4 {
            let v = self.extra_you.entry(m.on_you.trim().to_lowercase()).or_default();
            if !v.iter().any(|x| x == spell) {
                v.push(spell.to_string());
            }
        }
    }

    /// What your log says happens when `cast` lands with `worn` on: blocked / overwrites, and how often.
    pub fn seen(&mut self, worn: &str, cast: &str) -> Option<(stackrules::Verdict, u32)> {
        if self.seen.as_ref().map(|s| s.0 != self.rev).unwrap_or(true) {
            let mut m: HashMap<(String, String), (stackrules::Verdict, u32)> = HashMap::new();
            for e in &self.events {
                if e.other.is_empty() {
                    continue;
                }
                let (k, v) = if e.kind == "blocked" {
                    ((stackrules::base_key(&e.other), stackrules::base_key(&e.mine)), stackrules::Verdict::Blocked)
                } else if !e.guess {
                    ((stackrules::base_key(&e.mine), stackrules::base_key(&e.other)), stackrules::Verdict::Overwrites)
                } else {
                    continue;
                };
                let x = m.entry(k).or_insert((v, 0));
                if x.0 == v {
                    x.1 += 1;
                }
            }
            self.seen = Some((self.rev, m));
        }
        self.seen.as_ref().and_then(|s| s.1.get(&(stackrules::base_key(worn), stackrules::base_key(cast))).copied())
    }

    /// Did you begin casting / singing this spell in the last few seconds?
    fn you_cast(&self, t: i64, spell: &str) -> bool {
        let b = base_spell(spell).to_lowercase();
        self.recent.iter().rev().take_while(|(ts, _)| t - ts <= 15).any(|(_, l)| {
            let l = l.to_lowercase();
            (l.starts_with("you begin casting ") || l.starts_with("you begin singing ")) && base_spell(l.splitn(4, ' ').nth(3).unwrap_or("")).to_lowercase() == b
        })
    }

    /// What overwrote `mine` on `target` just now: (spell, caster, guess, other candidates)
    fn overwriter(&self, t: i64, mine: &str, target: &str, me: &str) -> (String, String, bool, Vec<String>) {
        static R: OnceLock<Regex> = OnceLock::new();
        let cast_rx = R.get_or_init(|| rx(r"^(.+?) begins? (?:casting|singing) (.+?)\.$"));
        let (other_l, you_l) = landing();
        let mine_b = base_spell(mine).to_lowercase();
        let self_target = target == "you" || target.eq_ignore_ascii_case(me);
        // what landed on the target in the last 2 seconds
        let mut landed: Vec<String> = Vec::new();
        for (ts, l) in self.recent.iter().rev().take_while(|(ts, _)| t - ts <= 2) {
            let _ = ts;
            let ll = l.to_lowercase();
            let hit: Option<Vec<String>> = if self_target {
                let mut v: Vec<String> = you_l.get(&ll).cloned().unwrap_or_default();
                v.extend(self.extra_you.get(&ll).cloned().unwrap_or_default());
                (!v.is_empty()).then_some(v)
            } else {
                let tl = target.to_lowercase();
                ll.strip_prefix(&tl).map(|r| r.trim().to_string()).and_then(|r| {
                    let mut v: Vec<String> = other_l.get(&r).cloned().unwrap_or_default();
                    v.extend(self.extra_other.get(&r).cloned().unwrap_or_default());
                    (!v.is_empty()).then_some(v)
                })
            };
            if let Some(v) = hit {
                for s in &v {
                    if base_spell(s).to_lowercase() != mine_b && !landed.contains(s) {
                        landed.push(s.clone());
                    }
                }
            }
        }
        // who began casting what in the last 12 seconds (newest first)
        let mut casts: Vec<(String, String)> = Vec::new();
        for (_, l) in self.recent.iter().rev().take_while(|(ts, _)| t - ts <= 12) {
            if let Some(c) = cast_rx.captures(l) {
                let who = if &c[1] == "You" { "you".to_string() } else { c[1].to_string() };
                casts.push((who, c[2].to_string()));
            }
        }
        // the stacking rules rule out spells that couldn't have replaced yours
        let can = |sp: &str| stackrules::overwrites(mine, sp, 55);
        landed.retain(|sp| can(sp) != Some(false));
        casts.retain(|(_, sp)| can(sp) != Some(false));
        // a landing that one of those casts explains: certain
        for (who, sp) in &casts {
            let b = base_spell(sp).to_lowercase();
            if b != mine_b && landed.iter().any(|l| base_spell(l).to_lowercase() == b) {
                return (sp.clone(), who.clone(), false, vec![]);
            }
        }
        // one landing message that only one spell has: certain spell, caster unknown
        if landed.len() == 1 {
            return (landed[0].clone(), String::new(), false, vec![]);
        }
        if !landed.is_empty() {
            return (landed[0].clone(), String::new(), true, landed[1..].to_vec());
        }
        // nothing landed that we know: the newest cast that isn't your same spell (sure if the rules agree it overwrites)
        if let Some((who, sp)) = casts.iter().find(|(_, sp)| base_spell(sp).to_lowercase() != mine_b) {
            return (sp.clone(), who.clone(), can(sp) != Some(true), vec![]);
        }
        (String::new(), String::new(), true, vec![])
    }

    /// Feed a log line body with its time.
    pub fn feed(&mut self, t: i64, body: &str, me: &str) -> Option<StackEv> {
        static R: OnceLock<Vec<Regex>> = OnceLock::new();
        let r = R.get_or_init(|| {
            vec![
                rx(r"^Your (.+?) spell did not take hold(?: on (.+?))?\.\s*\(Blocked by (.+?)\.?\)\s*$"),
                rx(r"^Your (.+?) spell on (.+?) has been overwritten\.?\s*$"),
            ]
        });
        if let Some(z) = body.strip_prefix("You have entered ") {
            let z = z.trim_end_matches('.').split(" (").next().unwrap_or("").to_string();
            if !z.to_lowercase().contains(" area") {
                self.zone = game::clean_zone(&game::split_zone(&z).0);
            }
        }
        if let Some(r) = body.strip_prefix("You begin casting ").or_else(|| body.strip_prefix("You begin singing ")) {
            let n = r.trim_end_matches('.').trim().to_string();
            if !n.is_empty() && n.len() < 60 {
                let e = self.casts.entry(n).or_insert((0, 0));
                e.0 += 1;
                e.1 = e.1.max(t);
                self.dirty = true;
            }
        }
        let mut out = None;
        if body.contains("take hold") {
            if let Some(c) = r[0].captures(body) {
                let target = c.get(2).map(|m| m.as_str().to_string()).unwrap_or_else(|| "you".into());
                let target = if target.eq_ignore_ascii_case(me) { "you".into() } else { target };
                let why = rule_why(&c[3], &c[1]);
                out = Some(StackEv { t, kind: "blocked".into(), mine: c[1].to_string(), cast: self.you_cast(t, &c[1]), target, other: c[3].to_string(), zone: self.zone.clone(), why, ..Default::default() });
            }
        } else if body.contains("has been overwritten") {
            if let Some(c) = r[1].captures(body) {
                let target = if c[2].eq_ignore_ascii_case(me) { "you".to_string() } else { c[2].to_string() };
                let (other, by, guess, maybe) = self.overwriter(t, &c[1], &target, me);
                let why = if other.is_empty() { String::new() } else { rule_why(&c[1], &other) };
                out = Some(StackEv { t, kind: "overwritten".into(), mine: c[1].to_string(), cast: self.you_cast(t, &c[1]), target, other, by, guess, maybe, zone: self.zone.clone(), why });
            }
        }
        self.recent.push_back((t, body.to_string()));
        while self.recent.len() > 1500 || self.recent.front().map(|(ts, _)| t - ts > 20).unwrap_or(false) {
            self.recent.pop_front();
        }
        if let Some(e) = &out {
            self.events.push(e.clone());
            if self.events.len() > 20000 {
                self.events.drain(..2000);
            }
            self.rev += 1;
            self.dirty = true;
        }
        out
    }

    pub fn rebuild(paths: &[PathBuf], me: &str) -> Stacking {
        let mut s = Stacking::default();
        for p in paths {
            let Some(text) = logarchive::read_log(p) else { continue };
            for line in text.lines() {
                if !wanted(line) {
                    continue;
                }
                let Some(t) = lockouts::log_time(line) else { continue };
                let body = line.split_once("] ").map(|x| x.1).unwrap_or("");
                s.feed(t, body, me);
            }
        }
        s.recent.clear();
        s
    }
}

// ------------------------------------------------------------------ screen

#[derive(Default)]
pub struct StackUi {
    /// false: buffs (beneficial), true: debuffs & crowd control
    pub harm: bool,
    pub plan: Option<(String, Plan)>,
    /// your Exaltations' effects: (item, effect, where it was looked up)
    pub exalts: Vec<(String, lookups::Fx, String)>,
    pub search: String,
    /// 0 all, 1 blocked, 2 overwritten
    pub kind: u8,
    /// 0 all time, 1 today, 2 last 7 days
    pub when: u8,
    pub rebuilding: bool,
    pub saved: Option<Instant>,
    /// the spell checker: what you typed, the spell picked, and its results
    pub check_q: String,
    pub check_sel: Option<usize>,
    pub check_res: Option<(usize, u64, [Vec<(usize, String, u32)>; 3])>,
}

/// One "this spell vs that spell" pairing, summed up.
struct Pair {
    kind: String,
    mine: String,
    other: String,
    n: u32,
    last: i64,
    cast: u32,
    targets: BTreeMap<String, u32>,
    bys: BTreeMap<String, u32>,
    guess: bool,
}

impl App {
    /// "Check a spell": what it can't land over, what it replaces, what replaces it.
    fn ui_spell_checker(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        Self::card(ui, pal, "🔍 Check a spell", pal.teal, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.stack_ui.check_q).hint_text("type a spell name...").desired_width(220.0));
                ui.label(
                    RichText::new("Uses EQL's own spell data and EverQuest's stacking rules (from Amerzel's eql-info), at level 55.")
                        .small()
                        .color(pal.weak),
                );
                crate::sources::link_to(ui, RichText::new("📖 EQL wiki: Buff Lines").small(), "https://eqlwiki.com/Buff_Lines");
                crate::sources::link_to(ui, RichText::new("🌐 eql-info stacking").small(), "https://amerzel.github.io/eql-info/#/stacks");
            });
            let d = stackrules::db();
            let q = self.stack_ui.check_q.trim().to_lowercase();
            if q.chars().count() >= 2 {
                let want_good = if self.stack_ui.harm { 0 } else { 1 };
                let mut hits: Vec<usize> = (0..d.list.len()).filter(|i| d.list[*i].sp.p != 0 && (d.list[*i].sp.g != 0) == (want_good == 1) && d.list[*i].sp.n.to_lowercase().contains(&q)).collect();
                hits.sort_by_key(|i| (!d.list[*i].sp.n.to_lowercase().starts_with(&q), d.list[*i].sp.n.len()));
                hits.dedup_by_key(|i| d.list[*i].sp.n.to_lowercase());
                ui.horizontal_wrapped(|ui| {
                    for i in hits.iter().take(14) {
                        if ui.selectable_label(self.stack_ui.check_sel == Some(*i), &d.list[*i].sp.n).clicked() {
                            self.stack_ui.check_sel = Some(*i);
                        }
                    }
                    if hits.is_empty() {
                        ui.label(RichText::new("no spell by that name").small().color(pal.weak));
                    }
                });
            }
            let Some(sel) = self.stack_ui.check_sel else { return };
            if self.stack_ui.check_res.as_ref().map(|r| r.0 != sel || r.1 != self.stacking.rev).unwrap_or(true) {
                let me = d.best(sel);
                let mut res: [Vec<(usize, String, u32)>; 3] = [vec![], vec![], vec![]];
                for (i, x) in d.list.iter().enumerate() {
                    // other player buffs/debuffs of the same kind that last
                    if i == sel || x.sp.p == 0 || x.sp.g != me.sp.g || x.sp.d == 0 || x.sp.n == me.sp.n {
                        continue;
                    }
                    // your log first, then the rules
                    let a = match self.stacking.seen(&x.sp.n, &me.sp.n) {
                        Some((v, n)) => (v, "seen in your log".to_string(), n),
                        None => {
                            let w = stackrules::check(d.best(i), me, 55, 55);
                            (w.verdict, w.reason, 0)
                        }
                    };
                    match a.0 {
                        stackrules::Verdict::Blocked => res[0].push((i, a.1, a.2)),
                        stackrules::Verdict::Overwrites => res[1].push((i, a.1, a.2)),
                        _ => {}
                    }
                    let b = match self.stacking.seen(&me.sp.n, &x.sp.n) {
                        Some((v, n)) => (v, "seen in your log".to_string(), n),
                        None => {
                            let w = stackrules::check(me, d.best(i), 55, 55);
                            (w.verdict, w.reason, 0)
                        }
                    };
                    if b.0 == stackrules::Verdict::Overwrites {
                        res[2].push((i, b.1, b.2));
                    }
                }
                for r in res.iter_mut() {
                    r.sort_by(|a, b| d.list[a.0].sp.n.cmp(&d.list[b.0].sp.n));
                    r.dedup_by(|a, b| d.list[a.0].sp.n == d.list[b.0].sp.n);
                }
                // seen in your log first
                for r in res.iter_mut() {
                    r.sort_by(|a, b| b.2.cmp(&a.2).then(d.list[a.0].sp.n.cmp(&d.list[b.0].sp.n)));
                }
                self.stack_ui.check_res = Some((sel, self.stacking.rev, res));
            }
            let me = &d.list[sel];
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&me.sp.n).strong().size(16.0).color(pal.quest));
                if !me.sp.k.is_empty() || !me.sp.c.is_empty() {
                    ui.label(RichText::new([me.sp.c.as_str(), me.sp.k.as_str()].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ")).small().color(pal.weak));
                }
                let effects: Vec<String> = me.sp.e.iter().filter(|e| e.1 != 254 && !e.6.is_empty()).map(|e| format!("{}: {}", e.0 + 1, e.6)).collect();
                ui.label(RichText::new(format!("slots (game file) - {}", effects.join(" · "))).small().color(pal.weak));
            });
            if let Some(rows) = crate::wikislots::rows(&me.sp.n) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("slots (EQL wiki) -").small().color(pal.weak));
                    ui.label(RichText::new(rows.iter().map(|(n, t)| format!("{n}: {t}")).collect::<Vec<_>>().join(" · ")).small().color(pal.teal));
                    crate::sources::link_to(ui, RichText::new("📖").small(), format!("https://eqlwiki.com/{}", me.sp.n.replace(' ', "_")));
                });
            }
            ui.label(
                RichText::new("How stacking works: two buffs only clash where the same slot number holds the same kind of effect - then the stronger one wins (a new one at least as strong replaces the old, a weaker one won't take hold). Some buffs also carry a written rule (\"Stacking: Block new spell if slot 3 is ...\"). Songs don't clash with spells. (Still being researched for EQL - what your log shows always wins over these predictions.)")
                    .small()
                    .color(pal.weak),
            );
            let Some((_, _, res)) = &self.stack_ui.check_res else { return };
            for (k, (title, col)) in [("⛔ Won't land while one of these is on", pal.warn), ("♻ Replaces these", pal.good), ("↩ Gets replaced by these", pal.amber)].iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("{title} ({})", res[k].len())).strong().color(*col));
                    if res[k].is_empty() {
                        ui.label(RichText::new("none").small().color(pal.weak));
                    }
                    for (i, why, seen) in res[k].iter().take(80) {
                        if *seen > 0 {
                            crate::heraldry::label(ui, RichText::new(format!("✔ {} ({seen}×)", d.list[*i].sp.n)).small().strong().color(pal.good)).on_hover_text("Seen in your log - this is what really happened");
                        } else {
                            ui.label(RichText::new(&d.list[*i].sp.n).small().color(pal.item)).on_hover_text(format!("Predicted by the stacking rules: {why}"));
                        }
                    }
                    if res[k].len() > 80 {
                        ui.label(RichText::new(format!("+{} more", res[k].len() - 80)).small().color(pal.weak));
                    }
                });
            }
            crate::heraldry::label(ui, RichText::new("✔ green = seen in your log (what really happened). Others are predicted by the stacking rules - hover for the reason. Your log always wins.").small().color(pal.weak));
        });
    }

    pub(crate) fn stacking_rebuild(&mut self, ctx: &egui::Context) {
        if self.stack_ui.rebuilding {
            return;
        }
        self.stack_ui.rebuilding = true;
        let paths = self.all_logs_full();
        let me = if self.chr.name.is_empty() { self.settings.character.clone() } else { self.chr.name.clone() };
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let s = Stacking::rebuild(&paths, &me);
            let _ = tx.send(Ev::StackRebuilt(Box::new(s)));
            ctx.request_repaint();
        });
    }

    pub(crate) fn ui_stacking(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let now = history::now_secs();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("🔮 Spell stacking").size(20.0).strong().color(pal.violet));
            ui.label(RichText::new(format!("{} blocks and overwrites in your logs", self.stacking.events.len())).small().color(pal.weak));
            if self.stack_ui.rebuilding {
                ui.spinner();
                ui.label(RichText::new("reading your logs...").small());
            } else if ui.small_button("⟳ Rebuild from my logs").on_hover_text("Read every log and archive again").clicked() {
                let ctx = ui.ctx().clone();
                self.stacking_rebuild(&ctx);
            }
        });
        ui.label(
            RichText::new("Your spells - cast, procs, clickies and songs - that didn't land because something stronger was there (blocked), or that got replaced by another spell (overwritten). Blocked lines name the spell in the way; for overwrites the app works it out from what landed on the same target in that second and who was casting.")
                .small()
                .color(pal.weak),
        );
        ui.horizontal(|ui| {
            let nb = self.stacking.events.iter().filter(|e| is_buff(e)).count();
            let nh = self.stacking.events.len() - nb;
            if ui.selectable_label(!self.stack_ui.harm, RichText::new(format!("💚 Buffs ({nb})")).strong().size(15.0)).clicked() {
                self.stack_ui.harm = false;
                self.stack_ui.check_res = None;
            }
            if ui.selectable_label(self.stack_ui.harm, RichText::new(format!("⚔ Debuffs & crowd control ({nh})")).strong().size(15.0)).on_hover_text("Mez, slows, snares, roots, damage over time and other spells on mobs").clicked() {
                self.stack_ui.harm = true;
                self.stack_ui.check_res = None;
            }
        });
        ui.add_space(4.0);
        egui::ScrollArea::vertical().id_salt("stack_page").auto_shrink([false; 2]).show(ui, |ui| {
        if !self.stack_ui.harm {
            self.ui_buff_plan(ui, &pal);
            ui.add_space(6.0);
            self.ui_missing_spells(ui, &pal);
            ui.add_space(6.0);
        }
        self.ui_spell_checker(ui, &pal);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["All", "⛔ Blocked", "♻ Overwritten"].iter().enumerate() {
                if ui.selectable_label(self.stack_ui.kind == i as u8, *t).clicked() {
                    self.stack_ui.kind = i as u8;
                }
            }
            ui.separator();
            for (i, t) in ["All time", "Today", "Last 7 days"].iter().enumerate() {
                if ui.selectable_label(self.stack_ui.when == i as u8, *t).clicked() {
                    self.stack_ui.when = i as u8;
                }
            }
            ui.separator();
            ui.add(egui::TextEdit::singleline(&mut self.stack_ui.search).hint_text("search spell, target or caster...").desired_width(200.0));
        });
        ui.separator();
        let needle = self.stack_ui.search.trim().to_lowercase();
        let today = (now + lockouts::pacific_offset(now)).div_euclid(86400);
        let evs: Vec<&StackEv> = self
            .stacking
            .events
            .iter()
            .filter(|e| match self.stack_ui.kind {
                1 => e.kind == "blocked",
                2 => e.kind == "overwritten",
                _ => true,
            })
            .filter(|e| match self.stack_ui.when {
                1 => (e.t + lockouts::pacific_offset(e.t)).div_euclid(86400) == today,
                2 => now - e.t < 7 * 86400,
                _ => true,
            })
            .filter(|e| needle.is_empty() || [&e.mine, &e.other, &e.target, &e.by, &e.zone].iter().any(|x| x.to_lowercase().contains(&needle)))
            .filter(|e| is_buff(e) != self.stack_ui.harm)
            .collect();
        if evs.is_empty() {
            ui.label(RichText::new("Nothing here. Blocks and overwrites show up as they happen (and after a rebuild from your logs).").color(pal.weak));
        } else {
        // ---- the pairs that keep happening
        let mut pairs: BTreeMap<(String, String, String), Pair> = BTreeMap::new();
        for e in &evs {
            let k = (e.kind.clone(), base_spell(&e.mine).to_lowercase(), base_spell(&e.other).to_lowercase());
            let p = pairs.entry(k).or_insert_with(|| Pair { kind: e.kind.clone(), mine: base_spell(&e.mine), other: base_spell(&e.other), n: 0, last: 0, cast: 0, targets: BTreeMap::new(), bys: BTreeMap::new(), guess: true });
            p.n += 1;
            p.last = p.last.max(e.t);
            if e.cast {
                p.cast += 1;
            }
            let tk = if e.target == "you" { "you".to_string() } else if e.target.chars().next().map(|c| c.is_lowercase()).unwrap_or(false) || e.target.starts_with("A ") || e.target.starts_with("An ") { "mobs".to_string() } else { e.target.clone() };
            *p.targets.entry(tk).or_insert(0) += 1;
            if !e.by.is_empty() {
                *p.bys.entry(e.by.clone()).or_insert(0) += 1;
            }
            p.guess &= e.guess;
        }
        let mut pv: Vec<Pair> = pairs.into_values().collect();
        pv.sort_by(|a, b| b.n.cmp(&a.n).then(b.last.cmp(&a.last)));
        {
            Self::card(ui, &pal, "🔁 What keeps clashing", pal.violet, |ui| {
                egui::Grid::new("stack_pairs").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["", "Your spell", "", "Other spell", "Times", "Last", "On", "Their caster", "Yours was"] {
                        ui.label(RichText::new(h).small().strong().color(pal.weak));
                    }
                    ui.end_row();
                    for p in pv.iter().take(40) {
                        let blocked = p.kind == "blocked";
                        ui.label(RichText::new(if blocked { "⛔" } else { "♻" }).color(if blocked { pal.warn } else { pal.amber })).on_hover_text(if blocked { "Blocked: yours didn't land" } else { "Overwritten: yours was replaced" });
                        ui.label(RichText::new(&p.mine).strong().color(pal.quest));
                        ui.label(RichText::new(if blocked { "blocked by" } else { "overwritten by" }).small().color(pal.weak));
                        if p.other.is_empty() {
                            ui.label(RichText::new("(couldn't tell)").small().color(pal.weak));
                        } else {
                            ui.label(RichText::new(format!("{}{}", p.other, if p.guess && !blocked { " ?" } else { "" })).color(pal.item))
                                .on_hover_text(if p.guess && !blocked { "Best guess from what was cast just before" } else { "" });
                        }
                        ui.label(RichText::new(format!("{}×", p.n)).strong());
                        ui.label(RichText::new(ago(p.last)).small().color(pal.weak));
                        let mut tv: Vec<(&String, &u32)> = p.targets.iter().collect();
                        tv.sort_by(|a, b| b.1.cmp(a.1));
                        ui.label(RichText::new(tv.iter().take(3).map(|(t, n)| if tv.len() > 1 { format!("{t} ×{n}") } else { t.to_string() }).collect::<Vec<_>>().join(", ")).small());
                        let mut bv: Vec<(&String, &u32)> = p.bys.iter().collect();
                        bv.sort_by(|a, b| b.1.cmp(a.1));
                        ui.label(RichText::new(bv.iter().take(2).map(|(t, _)| t.to_string()).collect::<Vec<_>>().join(", ")).small().color(pal.weak));
                        ui.label(
                            RichText::new(if p.cast == p.n {
                                "cast".to_string()
                            } else if p.cast == 0 {
                                "proc / click / song".to_string()
                            } else {
                                format!("cast {}×, proc {}×", p.cast, p.n - p.cast)
                            })
                            .small()
                            .color(pal.weak),
                        );
                        ui.end_row();
                    }
                });
                if pv.len() > 40 {
                    ui.label(RichText::new(format!("+{} more pairings - search to narrow it down", pv.len() - 40)).small().color(pal.weak));
                }
            });
            ui.add_space(6.0);
            Self::card(ui, &pal, "🕘 Every time it happened (newest first)", pal.teal, |ui| {
                egui::Grid::new("stack_evs").striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
                    for e in evs.iter().rev().take(300) {
                        let blocked = e.kind == "blocked";
                        ui.label(RichText::new(ago(e.t)).small().color(pal.weak));
                        ui.label(RichText::new(if blocked { "⛔" } else { "♻" }).color(if blocked { pal.warn } else { pal.amber }));
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&e.mine).strong().color(pal.quest));
                            ui.label(RichText::new(if e.cast { "(cast)" } else { "(proc/click/song)" }).small().color(pal.weak));
                            ui.label(RichText::new(if blocked { "didn't land on" } else { "was overwritten on" }).small());
                            ui.label(RichText::new(&e.target).color(pal.orange));
                            if !e.other.is_empty() {
                                ui.label(RichText::new(if blocked { "- blocked by" } else { "by" }).small());
                                ui.label(RichText::new(format!("{}{}", e.other, if e.guess && !blocked { " (probably)" } else { "" })).color(pal.item));
                                if !e.by.is_empty() {
                                    ui.label(RichText::new(format!("from {}", e.by)).small().color(pal.weak));
                                }
                                if !e.maybe.is_empty() {
                                    ui.label(RichText::new(format!("or {}", e.maybe.join(" / "))).small().color(pal.weak));
                                }
                            } else if !blocked {
                                ui.label(RichText::new("- couldn't tell by what").small().color(pal.weak));
                            }
                        });
                        let z = ui.label(RichText::new(&e.zone).small().color(pal.weak));
                        if !e.why.is_empty() {
                            z.on_hover_text(format!("Stacking rules: {}", e.why));
                        }
                        ui.end_row();
                    }
                });
                if evs.len() > 300 {
                    ui.label(RichText::new(format!("showing the newest 300 of {}", evs.len())).small().color(pal.weak));
                }
            });
        }
        }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_and_overwrites() {
        let me = "Aylia";
        let mut s = Stacking::default();
        let e = s.feed(10, "Your Major Shielding spell did not take hold. (Blocked by Bramblecoat.)", me).unwrap();
        assert_eq!((e.kind.as_str(), e.mine.as_str(), e.target.as_str(), e.other.as_str(), e.cast), ("blocked", "Major Shielding", "you", "Bramblecoat", false));
        s.feed(20, "You begin casting Storm Strength.", me);
        let e = s.feed(23, "Your Storm Strength spell did not take hold on Technicz. (Blocked by Strength.)", me).unwrap();
        assert_eq!((e.target.as_str(), e.other.as_str(), e.cast), ("Technicz", "Strength", true));
        // overwritten: a cast + a matching landing on the target
        s.feed(40, "Technicz begins casting Alacrity.", me);
        s.feed(43, "Technicz feels much faster.", me);
        let e = s.feed(43, "Your Quickness spell on Technicz has been overwritten.", me).unwrap();
        assert_eq!((e.kind.as_str(), e.other.as_str(), e.by.as_str(), e.guess), ("overwritten", "Alacrity", "Technicz", false));
        // overwritten: only a cast to go on
        s.feed(60, "A worry wraith begins casting Tashania.", me);
        let e = s.feed(61, "Your Tashani spell on a shiverback has been overwritten.", me).unwrap();
        assert_eq!((e.other.as_str(), e.by.as_str(), e.guess), ("Tashania", "A worry wraith", false), "the rules say Tashania overwrites Tashani");
        assert_eq!(base_spell("Mesmerization V"), "Mesmerization");
    }
}

#[cfg(test)]
mod real {
    use super::*;
    #[test]
    #[ignore]
    fn real_logs() {
        let paths: Vec<PathBuf> = std::env::var("LOGS").unwrap().split('|').map(PathBuf::from).collect();
        let s = Stacking::rebuild(&paths, "Aylia");
        let b = s.events.iter().filter(|e| e.kind == "blocked").count();
        let o: Vec<&StackEv> = s.events.iter().filter(|e| e.kind == "overwritten").collect();
        let sure = o.iter().filter(|e| !e.guess).count();
        let unknown = o.iter().filter(|e| e.other.is_empty()).count();
        println!("blocked {b} overwritten {} (certain {sure}, guess {}, unknown {unknown}) procs {}", o.len(), o.len() - sure - unknown, s.events.iter().filter(|e| !e.cast).count());
        let mut m: BTreeMap<String, u32> = BTreeMap::new();
        for e in &s.events {
            *m.entry(format!("{} | {} | {}{}", e.kind, base_spell(&e.mine), e.other, if e.guess && e.kind == "overwritten" { " ?" } else { "" })).or_insert(0) += 1;
        }
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        for x in v.iter().take(30) {
            println!("{x:?}");
        }
    }
}

// ------------------------------------------------------------------ best buffs for your setup

/// Effects worth having from a buff (EverQuest effect numbers): HP, AC, attack, movement, the seven stats,
/// haste, mana regen, resists, rune, damage shield, max HP, mana pool, overhaste.
const USEFUL: &[i32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 15, 46, 47, 48, 49, 50, 55, 59, 69, 97, 98, 119];

#[derive(Clone)]
pub struct Pick {
    /// index in the spell table
    pub i: usize,
    /// "Enchanter 44", "you've cast it"
    pub from: String,
    pub used: bool,
}

#[derive(Clone, Default)]
pub struct Plan {
    pub spells: Vec<Pick>,
    pub songs: Vec<Pick>,
    /// left out: (spell, the chosen one it clashes with, why)
    pub left: Vec<(usize, usize, String)>,
    /// buffs your classes get at your level that aren't in your spell book: (spell, "Enchanter 44")
    pub unscribed: Vec<(usize, String)>,
}

/// The strongest set of buffs your classes (and the clickies you've used) give that all stack.
pub fn plan(
    classes: &[String],
    level: i32,
    casts: &BTreeMap<String, (u32, i64)>,
    seen: &mut dyn FnMut(&str, &str) -> Option<stackrules::Verdict>,
    clickies: &[(String, String)],
    book: Option<&HashSet<String>>,
) -> Plan {
    let mut unscribed: Vec<(usize, String)> = Vec::new();
    let d = stackrules::db();
    let cls_idx: Vec<usize> = classes.iter().filter_map(|c| character::CLASSES.iter().position(|(a, _)| a.eq_ignore_ascii_case(c))).collect();
    let used: HashSet<String> = casts.keys().map(|k| base_spell(k).to_lowercase()).collect();
    let bard = cls_idx.contains(&7);
    // (index, where it comes from, level got, used, power)
    let mut cands: Vec<(usize, String, i32, bool, i64)> = Vec::new();
    let mut seen_names = HashSet::new();
    for (i, v) in d.list.iter().enumerate() {
        let sp = &v.sp;
        if sp.g == 0 || (sp.d < 10 && sp.bard == 0) || sp.d == 0 || ![3, 5, 6, 40, 41, 51, 56].contains(&sp.t) {
            continue;
        }
        // something worth having, nothing harmful, no illusions
        let mut power = 0i64;
        let mut bad = false;
        for e in &sp.e {
            let val = stackrules::calc_value(e.2, e.4, e.5, level.max(1));
            if e.1 == 58 || (e.1 == 0 && val < 0) || (e.1 == 3 && val < 0) {
                bad = true;
            }
            if USEFUL.contains(&e.1) && val > 0 {
                power += if e.1 == 11 { (val - 100).max(0) as i64 * 3 } else { val as i64 };
            }
        }
        if bad || power == 0 {
            continue;
        }
        let key = base_spell(&sp.n).to_lowercase();
        let is_used = used.contains(&key);
        let exalt = clickies.iter().find(|(spell, _)| base_spell(spell).to_lowercase() == key).map(|(_, from)| from.clone());
        // the class of yours that gets it earliest, at or under your level
        let mine = cls_idx.iter().filter_map(|c| sp.cl.get(*c).copied().filter(|l| *l <= level).map(|l| (*c, l))).min_by_key(|x| x.1);
        // with your spell book exported, a class spell you haven't scribed isn't yours (yet)
        let in_book = book.map(|b| b.contains(&spelltimers::base_key(&sp.n))).unwrap_or(true);
        if let (Some((c, l)), false, None) = (mine, in_book, &exalt) {
            if sp.bard == 0 || bard {
                if !unscribed.iter().any(|u| u.0 == i) && seen_names.insert(format!("unscribed:{key}")) {
                    unscribed.push((i, format!("{} {l}", character::CLASSES[c].1)));
                }
            }
            continue;
        }
        let (from, got) = match (mine, exalt) {
            (Some((c, l)), _) => (format!("{} {l}", character::CLASSES[c].1), l),
            (None, Some(f)) => (f, 50),
            // an item-only spell (no class gets it) that you've clicked: an item, clicky or Exaltation effect.
            // A class spell you cast on another loadout doesn't count.
            (None, None) if is_used && sp.cl.iter().all(|l| *l >= 255) => ("item / clicky you've used".to_string(), 50),
            (None, None) => continue,
        };
        if sp.bard != 0 && !bard {
            continue;
        }
        if !seen_names.insert(key) {
            continue;
        }
        cands.push((i, from, got, is_used, power));
    }
    // strongest first: higher level spells, then more stats
    cands.sort_by(|a, b| b.2.cmp(&a.2).then(b.4.cmp(&a.4)));
    let mut out = Plan::default();
    unscribed.sort_by_key(|u| u.0);
    out.unscribed = unscribed;
    for song in [false, true] {
        let mut chosen: Vec<(usize, String, bool)> = Vec::new();
        for (i, from, _, is_used, _) in cands.iter().filter(|c| (d.list[c.0].sp.bard != 0) == song) {
            let me = d.best(*i);
            let mut clash: Vec<(usize, stackrules::Why, stackrules::Why)> = Vec::new();
            for (k, (j, _, _)) in chosen.iter().enumerate() {
                let x = d.best(*j);
                // what your log has shown wins over the rules' prediction
                let a = match seen(&x.sp.n, &me.sp.n) {
                    Some(v) => stackrules::Why { verdict: v, reason: "seen in your log".into() },
                    None => stackrules::check(x, me, level, level), // mine cast over the chosen one
                };
                let b = match seen(&me.sp.n, &x.sp.n) {
                    Some(v) => stackrules::Why { verdict: v, reason: "seen in your log".into() },
                    None => stackrules::check(me, x, level, level), // the chosen one cast over mine
                };
                if a.verdict != stackrules::Verdict::Stacks || b.verdict != stackrules::Verdict::Stacks {
                    clash.push((k, a, b));
                }
            }
            if clash.is_empty() {
                chosen.push((*i, from.clone(), *is_used));
                continue;
            }
            // it beats everything it clashes with: it takes their place
            if clash.iter().all(|(_, a, b)| a.verdict == stackrules::Verdict::Overwrites && b.verdict == stackrules::Verdict::Blocked) {
                let mut gone: Vec<usize> = clash.iter().map(|c| c.0).collect();
                gone.sort_unstable();
                for k in gone.into_iter().rev() {
                    let (j, _, _) = chosen.remove(k);
                    out.left.push((j, *i, stackrules::check(me, &d.list[j], level, level).reason));
                }
                chosen.push((*i, from.clone(), *is_used));
            } else {
                let (k, a, _) = &clash[0];
                out.left.push((*i, chosen[*k].0, a.reason.clone()));
            }
        }
        let picks: Vec<Pick> = chosen.into_iter().map(|(i, from, used)| Pick { i, from, used }).collect();
        if song {
            out.songs = picks;
        } else {
            out.spells = picks;
        }
    }
    out
}

impl App {
    fn ui_buff_plan(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let classes = self.cur_classes();
        let level = self.cur_level() as i32;
        Self::card(ui, pal, "✨ Best buffs for your setup", pal.good, |ui| {
            if classes.is_empty() || level == 0 {
                ui.label(RichText::new("Type /who in game so the app knows your classes and level.").color(pal.weak));
                return;
            }
            let sb = self.spellbook();
            let book = (sb.time > 0).then(|| sb.have.clone());
            let key = format!("{}|{level}|{}|{}|{}|{}", classes.join("/"), self.stacking.casts.len(), self.stacking.rev, self.lookups.rev, sb.time);
            // Exaltation effects you have, looked up on the wiki: (spell, "Exaltation: item (click)")
            let mut ex_click: Vec<(String, String)> = Vec::new();
            let mut ex_all: Vec<(String, lookups::Fx, String)> = Vec::new();
            for (name, _) in self.exaltations() {
                if let Some(fx) = self.lookups.item(&name) {
                    for f in &fx.fx {
                        if f.kind == "click" {
                            ex_click.push((f.spell.clone(), format!("Exaltation: {} (click)", lookups::item_base(&name))));
                        }
                        ex_all.push((lookups::item_base(&name), f.clone(), fx.src.clone()));
                    }
                }
            }
            if self.stack_ui.plan.as_ref().map(|p| p.0 != key).unwrap_or(true) {
                let casts = self.stacking.casts.clone();
                let st = &mut self.stacking;
                let mut seen = |w: &str, c: &str| st.seen(w, c).map(|x| x.0);
                self.stack_ui.plan = Some((key, plan(&classes, level, &casts, &mut seen, &ex_click, book.as_ref())));
            }
            self.stack_ui.exalts = ex_all;
            let Some((_, p)) = self.stack_ui.plan.clone() else { return };
            let d = stackrules::db();
            ui.label(
                RichText::new(format!(
                    "{} at level {level}: the strongest buffs your classes get (plus clickies you've cast) that all stack together - by EverQuest's stacking rules on EQL's spell data. Buffs from other players can still be better; this is what you can do yourself.",
                    classes.iter().map(|c| character::class_name(c)).collect::<Vec<_>>().join(" / ")
                ))
                .small()
                .color(pal.weak),
            );
            let total = p.spells.len() + p.songs.len().min(self.settings.aura_songs.min(6) as usize);
            if total > 15 {
                crate::heraldry::label(ui, RichText::new(format!("⚠ That's {total} buffs - EQL has room for 15 (songs count too). Drop the ones you need least.")).small().color(pal.amber));
            }
            let row = |ui: &mut egui::Ui, pk: &Pick| {
                let v = &d.list[pk.i];
                let mins = v.sp.d as f32 * 6.0 / 60.0;
                let eff: Vec<String> = v
                    .sp
                    .e
                    .iter()
                    .filter(|e| USEFUL.contains(&e.1) && !e.6.is_empty())
                    .filter_map(|e| {
                        let val = stackrules::calc_value(e.2, e.4, e.5, level);
                        if val == 0 || (e.1 == 11 && val <= 100) {
                            return None;
                        }
                        Some(if e.1 == 11 { format!("{} {}%", e.6, val - 100) } else { format!("{} {val:+}", e.6) })
                    })
                    .collect();
                ui.label(RichText::new(&v.sp.n).strong().color(pal.quest));
                ui.label(RichText::new(&pk.from).small().color(pal.weak));
                let song = v.sp.bard != 0;
                ui.label(RichText::new(if song { "aura".to_string() } else if mins >= 60.0 { format!("{:.1} h", mins / 60.0) } else { format!("{mins:.0} min") }).small());
                ui.label(RichText::new(eff.join(" · ")).small());
                ui.label(if pk.used {
                    RichText::new("✔ you use it").small().color(pal.good)
                } else if song {
                    RichText::new("")
                } else {
                    RichText::new("not in your logs - scribed?").small().color(pal.amber)
                });
                ui.end_row();
            };
            egui::Grid::new("buff_plan").striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
                for h in ["Buff", "From", "Lasts", "Gives (at your level)", ""] {
                    ui.label(RichText::new(h).small().strong().color(pal.weak));
                }
                ui.end_row();
                for pk in &p.spells {
                    row(ui, pk);
                }
            });
            if !p.songs.is_empty() {
                ui.add_space(4.0);
                let mut n = self.settings.aura_songs.min(6);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("🎵 Bard songs - your Symphonic Aura keeps").strong().color(pal.violet));
                    if ui.add(egui::DragValue::new(&mut n).range(0..=6)).on_hover_text("How many songs your Symphonic Aura AA twists for you (0-6) - it's your AA rank").changed() {
                        self.settings.aura_songs = n;
                        self.save_settings();
                    }
                    ui.label(RichText::new("going all the time. These stack with each other (songs only clash with other songs):").small().color(pal.weak));
                });
                let n = n as usize;
                egui::Grid::new("buff_plan_songs").striped(true).spacing([12.0, 3.0]).show(ui, |ui| {
                    for pk in p.songs.iter().take(n) {
                        row(ui, pk);
                    }
                });
                if p.songs.len() > n {
                    ui.label(RichText::new(format!("Also stack, if you had more aura slots: {}", p.songs[n..].iter().map(|pk| d.list[pk.i].sp.n.clone()).collect::<Vec<_>>().join(", "))).small().color(pal.weak));
                }
            }
            // Exaltations: worn effects are always on; procs and focus effects for reference
            let ex = self.stack_ui.exalts.clone();
            if !ex.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new("💠 Your Exaltations").strong().color(pal.teal));
                ui.horizontal_wrapped(|ui| {
                    for kind in ["worn", "click", "proc", "focus"] {
                        let v: Vec<&(String, lookups::Fx, String)> = ex.iter().filter(|x| x.1.kind == kind).collect();
                        if v.is_empty() {
                            continue;
                        }
                        ui.label(RichText::new(match kind {
                            "worn" => "Worn (always on, no buff slot):",
                            "click" => "Click:",
                            "proc" => "Procs:",
                            _ => "Focus:",
                        }).small().strong());
                        for (item, f, src) in v {
                            ui.label(RichText::new(&f.spell).small().color(pal.item)).on_hover_text(format!("{item} (Exaltation) - from {src}"));
                        }
                        ui.add_space(8.0);
                    }
                });
            } else if !self.exaltations().is_empty() {
                ui.label(RichText::new("💠 Looking up your Exaltations on the EQL wiki...").small().color(pal.weak));
            }
            if !p.unscribed.is_empty() {
                egui::CollapsingHeader::new(RichText::new(format!("📖 Not in your spell book - {} buffs your classes could have at your level", p.unscribed.len())).small().color(pal.amber)).id_salt("plan_unscribed").show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (i, from) in &p.unscribed {
                            ui.label(RichText::new(format!("{} ({from})", d.list[*i].sp.n)).small().color(pal.amber));
                        }
                    });
                });
            }
            if !p.left.is_empty() {
                egui::CollapsingHeader::new(RichText::new(format!("Left out - {} buffs that clash with a better one above", p.left.len())).small()).id_salt("plan_left").show(ui, |ui| {
                    for (i, by, why) in p.left.iter().take(120) {
                        ui.label(RichText::new(format!("{} - clashes with {} ({why})", d.list[*i].sp.n, d.list[*by].sp.n)).small().color(pal.weak));
                    }
                });
            }
        });
    }
}

#[cfg(test)]
mod plan_tests {
    use super::*;
    #[test]
    fn plans_for_my_loadouts() {
        let d = stackrules::db();
        for (cls, lvl) in [(vec!["SHD", "BRD", "BER"], 41), (vec!["PAL", "MNK", "ENC"], 55)] {
            let c: Vec<String> = cls.iter().map(|s| s.to_string()).collect();
            let p = plan(&c, lvl, &BTreeMap::new(), &mut |_: &str, _: &str| None, &[], None);
            println!("== {cls:?} {lvl}: {} spells, {} songs, {} left out", p.spells.len(), p.songs.len(), p.left.len());
            for pk in p.spells.iter().chain(p.songs.iter()) {
                println!("   {} ({})", d.list[pk.i].sp.n, pk.from);
            }
            // nothing chosen clashes
            let all: Vec<&Pick> = p.spells.iter().collect();
            for a in &all {
                for b in &all {
                    if a.i != b.i {
                        assert_eq!(stackrules::check(d.best(a.i), d.best(b.i), lvl, lvl).verdict, stackrules::Verdict::Stacks, "{} vs {}", d.list[a.i].sp.n, d.list[b.i].sp.n);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod agree {
    use super::*;
    #[test]
    #[ignore]
    fn rules_vs_log() {
        let paths: Vec<PathBuf> = std::env::var("LOGS").unwrap().split('|').map(PathBuf::from).collect();
        let s = Stacking::rebuild(&paths, "Aylia");
        let d = stackrules::db();
        let (mut known, mut agree, mut unknown) = (0, 0, 0);
        let mut miss: BTreeMap<String, u32> = BTreeMap::new();
        for e in s.events.iter().filter(|e| e.kind == "blocked") {
            match (d.find(&e.other), d.find(&e.mine)) {
                (Some(w), Some(c)) => {
                    known += 1;
                    let v = stackrules::rank_check(&e.other, &e.mine).map(|x| x.verdict).unwrap_or_else(|| stackrules::check(w, c, 55, 55).verdict);
                    if v == stackrules::Verdict::Blocked {
                        agree += 1;
                    } else {
                        *miss.entry(format!("{} blocked by {} -> rules say {:?}", e.mine, e.other, v)).or_insert(0) += 1;
                    }
                }
                (w, c) => {
                    unknown += 1;
                    *miss.entry(format!("UNKNOWN: {}{} / {}{}", e.other, if w.is_none() { "?" } else { "" }, e.mine, if c.is_none() { "?" } else { "" })).or_insert(0) += 1;
                }
            }
        }
        println!("blocked in log: {} | both spells known {known} | rules agree {agree} | spells not in data {unknown}", known + unknown);
        let mut v: Vec<_> = miss.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        for x in v.iter().take(40) {
            println!("  {x:?}");
        }
    }
}
