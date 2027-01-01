//! Tradeskills: your skill levels (from "You have become better at Baking! (34)" in your log, or typed in),
//! the best next combines for each skill using what you already have, where to buy / forage / farm the
//! rest, and the classic skill-up route - Kunark era. Data: tools/build_tradeskills.py -> tradeskills.json.

use super::*;
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize, Default)]
pub struct TsData {
    #[serde(default)]
    pub skills: BTreeMap<String, SkillInfo>,
    #[serde(default)]
    pub recipes: Vec<Recipe>,
    #[serde(default)]
    pub items: HashMap<String, ItemSrc>,
    /// TAKP short name -> (long name, era)
    #[serde(default)]
    pub zones: HashMap<String, (String, String)>,
}

#[derive(Deserialize, Default, Clone)]
pub struct SkillInfo {
    #[serde(default)]
    pub container: String,
    #[serde(default)]
    pub wiki: Option<String>,
    #[serde(default)]
    pub guide: String,
    #[serde(default)]
    pub route: Vec<RouteStep>,
}

#[derive(Deserialize, Default, Clone)]
pub struct RouteStep {
    pub name: String,
    pub from: u32,
    pub to: u32,
    #[serde(default)]
    pub max: Option<u32>,
    #[serde(default)]
    pub route: String,
    #[serde(default)]
    pub ingredients: Vec<String>,
    #[serde(default)]
    pub recipe: Option<String>,
    #[serde(default)]
    pub trainer: bool,
    /// false = needs items from Velious or later
    #[serde(default)]
    pub kunark: Option<bool>,
}

#[derive(Deserialize, Default, Clone)]
pub struct Recipe {
    pub name: String,
    pub skill: String,
    #[serde(default)]
    pub trivial: Option<u32>,
    #[serde(default)]
    pub takp: u32,
    #[serde(default)]
    pub container: Option<String>,
    #[serde(default)]
    pub ingredients: Vec<Ing>,
    #[serde(default, rename = "yield")]
    pub yields: u32,
    #[serde(default)]
    pub makes: String,
    #[serde(default)]
    pub kunark: bool,
}

#[derive(Deserialize, Default, Clone)]
pub struct Ing {
    pub name: String,
    #[serde(default)]
    pub n: u32,
    #[serde(default)]
    pub returned: bool,
}

#[derive(Deserialize, Default, Clone)]
pub struct ItemSrc {
    #[serde(default)]
    pub vendors: Vec<(String, String, String)>,
    #[serde(default)]
    pub drops: Vec<(String, Vec<(String, Option<f32>)>)>,
    #[serde(default)]
    pub forage: Vec<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub era: String,
    /// EverQuest item ID (TAKP = the original game's IDs, which ZAM uses too)
    #[serde(default)]
    pub id: Option<u32>,
    /// the game's icon number
    #[serde(default)]
    pub icon: Option<u32>,
}

pub const SKILLS: [(&str, &str); 11] = [
    ("Baking", "🍞"),
    ("Blacksmithing", "⚒"),
    ("Brewing", "🍺"),
    ("Fletching", "🎯"),
    ("Jewelcrafting", "💎"),
    ("Pottery", "🍶"),
    ("Tailoring", "✂"),
    ("Tinkering", "⚙"),
    ("Alchemy", "🔮"),
    ("Make Poison", "☠"),
    ("Research", "📜"),
];

pub fn data() -> &'static TsData {
    static D: OnceLock<TsData> = OnceLock::new();
    D.get_or_init(|| {
        let mut d: TsData = serde_json::from_str(include_str!("tradeskills.json")).unwrap_or_default();
        merge_extra(&mut d);
        d
    })
}

/// Recipes / items / routes found by the weekly refresh (eql_tradeskills_extra.json).
fn merge_extra(d: &mut TsData) {
    #[derive(Deserialize, Default)]
    struct Extra {
        #[serde(default)]
        recipes: Vec<Recipe>,
        #[serde(default)]
        items: HashMap<String, ItemSrc>,
        #[serde(default)]
        routes: BTreeMap<String, Vec<RouteStep>>,
    }
    let Some(x) = std::fs::read_to_string(tsupdate::extra_path()).ok().and_then(|t| serde_json::from_str::<Extra>(&t).ok()) else { return };
    let ok_zone = |z: &str, zones: &HashMap<String, (String, String)>| zones.get(z).map(|e| e.1 == "classic" || e.1 == "kunark").unwrap_or(false);
    for (n, mut it) in x.items {
        let good = it.vendors.iter().any(|v| ok_zone(&v.1, &d.zones)) || it.drops.iter().any(|v| ok_zone(&v.0, &d.zones));
        it.era = if good { "classic".into() } else { "later".into() };
        d.items.entry(n).or_insert(it);
    }
    let known: std::collections::HashSet<u32> = d.recipes.iter().map(|r| r.takp).collect();
    let makes: std::collections::HashSet<String> = d.recipes.iter().filter(|r| r.kunark).map(|r| k(&r.makes)).collect();
    for mut r in x.recipes.into_iter().filter(|r| !known.contains(&r.takp)) {
        r.kunark = r.ingredients.iter().all(|i| d.items.get(&i.name).map(|it| it.era == "classic" || it.era == "kunark").unwrap_or(false) || makes.contains(&k(&i.name)));
        d.recipes.push(r);
    }
    for (sk, rt) in x.routes {
        if let Some(s) = d.skills.get_mut(&sk) {
            if rt.len() >= s.route.len() / 2 {
                s.route = rt;
            }
        }
    }
}

/// "You have become better at Baking! (34)" -> ("Baking", 34). The game's own names are mapped to ours.
pub fn skill_up(body: &str) -> Option<(String, u32)> {
    let rest = body.strip_prefix("You have become better at ")?;
    let (name, n) = rest.split_once("! (")?;
    let n: u32 = n.trim_end_matches([')', '.', ' ']).parse().ok()?;
    let name = match name.trim().to_lowercase().as_str() {
        "baking" => "Baking",
        "blacksmithing" | "smithing" => "Blacksmithing",
        "brewing" => "Brewing",
        "fletching" => "Fletching",
        "jewelry making" | "jewelcrafting" | "jewelcraft" => "Jewelcrafting",
        "pottery" => "Pottery",
        "tailoring" => "Tailoring",
        "tinkering" => "Tinkering",
        "alchemy" => "Alchemy",
        "make poison" | "poison making" => "Make Poison",
        "research" | "spell research" => "Research",
        _ => return None,
    };
    Some((name.to_string(), n))
}

/// Chance a combine works at your skill (EQ formula, 5%..95%).
pub fn success(skill: u32, trivial: u32) -> u32 {
    let (s, t) = (skill as f32, trivial as f32);
    let c = if trivial >= 68 { s - 0.75 * t + 51.5 } else { s - t + 66.0 };
    c.clamp(5.0, 95.0).round() as u32
}

fn k(n: &str) -> String {
    n.to_lowercase().replace("filet", "fillet").chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// "1p 8g", "2s 5c" -> copper
pub fn price_cp(p: &str) -> Option<u64> {
    let mut total = 0u64;
    let mut any = false;
    for part in p.split_whitespace() {
        let (num, unit) = part.split_at(part.find(|c: char| !c.is_ascii_digit()).unwrap_or(part.len()));
        let n: u64 = num.parse().ok()?;
        total += n * match unit {
            "p" => 1000,
            "g" => 100,
            "s" => 10,
            "c" => 1,
            _ => return None,
        };
        any = true;
    }
    any.then_some(total)
}

pub fn coin(cp: u64) -> String {
    if cp == 0 {
        return "free".into();
    }
    let (p, g, s, c) = (cp / 1000, cp / 100 % 10, cp / 10 % 10, cp % 10);
    let mut v = Vec::new();
    if p > 0 {
        v.push(format!("{p}p"));
    }
    if g > 0 {
        v.push(format!("{g}g"));
    }
    if s > 0 && p == 0 {
        v.push(format!("{s}s"));
    }
    if c > 0 && p == 0 && g == 0 {
        v.push(format!("{c}c"));
    }
    if v.is_empty() {
        v.push(format!("{cp}c"));
    }
    v.join(" ")
}

/// How you'd get one ingredient - the cheapest-effort way first.
#[derive(Clone)]
pub enum Get {
    Have(u32),
    Buy(String, String, Option<u64>),
    Forage(String),
    Make(String, String, Option<u32>),
    Drop(String, String),
    Unknown,
}

impl Get {
    fn cost(&self) -> u32 {
        match self {
            Get::Have(_) => 0,
            Get::Buy(..) => 1,
            Get::Make(..) => 2,
            Get::Forage(_) => 3,
            Get::Drop(..) => 5,
            Get::Unknown => 8,
        }
    }
}

pub struct Pick {
    pub recipe: Recipe,
    pub chance: u32,
    pub gets: Vec<(Ing, Get)>,
    pub score: f32,
    pub on_route: Option<String>,
    pub can_now: bool,
    /// copper per combine for the bought parts (kept tools left out)
    pub cost: u64,
}

impl App {
    pub(crate) fn ts_level(&self, skill: &str) -> u32 {
        let a = self.settings.ts_levels.get(skill).copied().unwrap_or(0);
        let b = self.chr.tradeskills.get(skill).copied().unwrap_or(0);
        a.max(b)
    }

    fn zone_name(&self, short: &str) -> String {
        data().zones.get(short).map(|z| z.0.clone()).unwrap_or_else(|| short.to_string())
    }

    /// Best way to get an ingredient, nearest zone first where it matters.
    pub(crate) fn ts_get(&self, name: &str, need: u32) -> Get {
        let have = self.holding(name);
        if have >= need.max(1) {
            return Get::Have(have);
        }
        let d = data();
        let src = d.items.get(name);
        let ok_zone = |z: &str| d.zones.get(z).map(|x| x.1 == "classic" || x.1 == "kunark").unwrap_or(true);
        let here = self.current_zone.clone().unwrap_or_default();
        let near = |z: &str| -> i32 { if game::same_zone(&self.zone_name(z), &here) { 0 } else if d.zones.get(z).map(|x| x.1 == "kunark").unwrap_or(false) { 1 } else { 2 } };
        if let Some(s) = src {
            if let Some(v) = s.vendors.iter().filter(|v| ok_zone(&v.1)).min_by_key(|v| near(&v.1)) {
                return Get::Buy(v.0.clone(), self.zone_name(&v.1), price_cp(&v.2));
            }
        }
        if let Some(r) = d.recipes.iter().find(|r| k(&r.makes) == k(name) && r.kunark) {
            return Get::Make(r.name.clone(), r.skill.clone(), r.trivial);
        }
        if let Some(s) = src {
            if let Some(z) = s.forage.iter().filter(|z| ok_zone(z)).min_by_key(|z| near(z)) {
                return Get::Forage(self.zone_name(z));
            }
            if let Some((z, mobs)) = s.drops.iter().filter(|d| ok_zone(&d.0)).min_by_key(|d| near(&d.0)) {
                let m = mobs.iter().max_by(|a, b| a.1.unwrap_or(0.0).total_cmp(&b.1.unwrap_or(0.0))).map(|m| m.0.clone()).unwrap_or_default();
                return Get::Drop(m, self.zone_name(z));
            }
        }
        Get::Unknown
    }

    /// The best things to make next for a skill at your level.
    pub(crate) fn ts_picks(&self, skill: &str, level: u32) -> Vec<Pick> {
        let d = data();
        let route = d.skills.get(skill).map(|s| s.route.clone()).unwrap_or_default();
        let mut out = Vec::new();
        for r in d.recipes.iter().filter(|r| r.skill == skill && r.kunark) {
            let Some(t) = r.trivial else { continue };
            if self.settings.ts_learned.get(&r.name).map(|l| *l <= level).unwrap_or(false) {
                continue; // the game told you it's trivial
            }
            if t <= level || (level + 60 < t && t > 40) {
                continue; // trivial already, or far too hard
            }
            let chance = success(level, t);
            let gets: Vec<(Ing, Get)> = r.ingredients.iter().map(|i| (i.clone(), self.ts_get(&i.name, i.n))).collect();
            let effort: u32 = gets.iter().filter(|(i, _)| !i.returned).map(|(_, g)| g.cost()).sum::<u32>() + gets.iter().filter(|(i, _)| i.returned).map(|(_, g)| g.cost().min(2)).sum::<u32>() / 2;
            if gets.iter().any(|(i, g)| matches!(g, Get::Unknown) && !i.returned) {
                continue;
            }
            let on_route = route.iter().find(|s| k(&s.name) == k(&r.name) || s.recipe.as_deref().map(|x| k(x) == k(&r.name)).unwrap_or(false)).map(|s| s.route.clone());
            let can_now = gets.iter().all(|(_, g)| matches!(g, Get::Have(_)));
            // likely to work, lots of room before it goes trivial, little effort, a guide recommends it
            let room = (t - level).min(40) as f32;
            let mut score = chance as f32 * 0.8 + room * 1.2 - effort as f32 * 5.0;
            if t - level < 5 {
                score -= 30.0; // only a few points left in it
            }
            if on_route.is_some() {
                score += 15.0;
            }
            if can_now {
                score += 15.0;
            }
            let cost_: u64 = gets.iter().filter(|(i, _)| !i.returned).map(|(i, g)| match g {
                Get::Buy(_, _, Some(p)) => p * i.n as u64,
                Get::Make(name, _, _) => self.ts_make_cost(name, 2) * i.n as u64,
                _ => 0,
            }).sum();
            let cost = cost_;
            // dearer combines rank lower (1 point per platinum, up to 20)
            let score = score - (cost as f32 / 1000.0).min(20.0);
            out.push(Pick { recipe: r.clone(), chance, gets, score, on_route, can_now, cost });
        }
        out.sort_by(|a, b| b.score.total_cmp(&a.score));
        out.truncate(8);
        out
    }

    /// Copper to make one of a recipe's results from bought parts (per item made).
    pub(crate) fn ts_make_cost(&self, recipe: &str, depth: u32) -> u64 {
        let Some(r) = data().recipes.iter().find(|r| r.name == recipe) else { return 0 };
        let total: u64 = r.ingredients.iter().filter(|i| !i.returned).map(|i| match self.ts_get(&i.name, i.n) {
            Get::Buy(_, _, Some(p)) => p * i.n as u64,
            Get::Make(n, _, _) if depth > 0 => self.ts_make_cost(&n, depth - 1) * i.n as u64,
            _ => 0,
        }).sum();
        total / r.yields.max(1) as u64
    }

    /// Items your open quest steps need that a tradeskill recipe makes: (item, quest, recipe).
    pub(crate) fn ts_quest_needs(&self) -> Vec<(String, String, Recipe)> {
        let mut out: Vec<(String, String, Recipe)> = Vec::new();
        for q in self.qdata.quests.iter().filter(|q| self.quest_in_scope(q)) {
            for (si, s) in q.stages.iter().enumerate() {
                for (ti, st) in s.steps.iter().enumerate() {
                    if st.kind != "collect" || self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) {
                        continue;
                    }
                    let Some(item) = &st.item else { continue };
                    if self.holding(item) >= st.count.unwrap_or(1) || out.iter().any(|x| &x.0 == item) {
                        continue;
                    }
                    if let Some(r) = data().recipes.iter().find(|r| k(&r.makes) == k(item)) {
                        out.push((item.clone(), q.name.clone(), r.clone()));
                    }
                }
            }
        }
        out
    }

    fn get_label(&self, g: &Get) -> (String, Color32) {
        let pal = self.pal;
        match g {
            Get::Have(n) => (format!("✔ you have {n}"), pal.good),
            Get::Buy(v, z, p) => (format!("💰 buy from {v} ({z}){}", p.map(|p| format!(" - {} each", coin(p))).unwrap_or_default()), pal.amber),
            Get::Forage(z) => (format!("🌿 forage in {z}"), pal.reward),
            Get::Make(r, s, t) => (format!("⚒ make it: {r} ({s}{})", t.map(|t| format!(", trivial {t}")).unwrap_or_default()), pal.violet),
            Get::Drop(m, z) => (format!("⚔ drops from {m} ({z})"), pal.warn),
            Get::Unknown => ("? source unknown".into(), pal.weak),
        }
    }

    pub(crate) fn ui_tradeskills(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let d = data();
        if d.recipes.is_empty() {
            ui.label(RichText::new("No tradeskill data in this build.").color(pal.warn));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new("⚒ Tradeskills").strong().size(18.0).color(pal.accent));
            ui.label(RichText::new("Kunark era · levels update by themselves from \"You have become better at...\" in your log, or type yours in").small().color(pal.weak));
            self.help_q(ui, "Tradeskills", "Pick a skill: the best next combines for your level (using what you already have), where to buy, forage or farm the rest, and the classic skill-up route.");
        });
        // ---- skill cards
        let mut pick: Option<String> = None;
        let mut changed = false;
        let per_row = ((ui.available_width() / 172.0).floor() as usize).max(1);
        egui::Grid::new("ts_cards").spacing([6.0, 6.0]).show(ui, |ui| {
            for (n, (sk, icon)) in SKILLS.iter().enumerate() {
                let (sk, icon) = (*sk, *icon);
                if n > 0 && n % per_row == 0 {
                    ui.end_row();
                }
                let lvl = self.ts_level(sk);
                let sel = self.settings.ts_focus.as_deref() == Some(sk);
                egui::Frame::none()
                    .fill(if sel { pal.accent.linear_multiply(0.18) } else { pal.accent.linear_multiply(0.05) })
                    .stroke(egui::Stroke::new(if sel { 2.0_f32 } else { 1.0_f32 }, if sel { pal.accent } else { pal.weak.linear_multiply(0.4) }))
                    .rounding(8.0)
                    .inner_margin(egui::Margin::same(6.0))
                    .show(ui, |ui| {
                        ui.set_width(150.0);
                        ui.vertical(|ui| {
                            if ui.add(egui::Button::new(RichText::new(format!("{icon} {sk}")).strong().color(if sel { pal.accent } else { ui.visuals().text_color() })).frame(false)).clicked() {
                                pick = Some(sk.to_string());
                            }
                            ui.horizontal(|ui| {
                                let mut v = lvl;
                                if ui.add(egui::DragValue::new(&mut v).range(0..=300).prefix("skill ")).on_hover_text("Your skill - drag or type. Updates itself when the log shows a skill-up.").changed() {
                                    self.settings.ts_levels.insert(sk.to_string(), v);
                                    changed = true;
                                }
                                let cap = 200.0;
                                ui.add(egui::ProgressBar::new((lvl as f32 / cap).min(1.0)).desired_width(60.0).desired_height(8.0));
                            });
                        });
                    });
            }
        });
        if changed {
            self.save_settings();
        }
        if self.ts_jump.take() {
            pick = self.ts_jump_to.take();
        }
        if let Some(p) = pick {
            self.settings.ts_focus = Some(p);
            self.save_settings();
        }
        let Some(skill) = self.settings.ts_focus.clone() else {
            ui.add_space(8.0);
            ui.label(RichText::new("👆 Pick a tradeskill to see what to make next.").color(pal.weak));
            return;
        };
        let level = self.ts_level(&skill);
        let info = d.skills.get(&skill).cloned().unwrap_or_default();
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let icon = SKILLS.iter().find(|s| s.0 == skill).map(|s| s.1).unwrap_or("⚒");
            ui.label(RichText::new(format!("{icon} {skill} - skill {level}")).strong().size(17.0));
            if !info.container.is_empty() {
                ui.label(RichText::new(format!("combine in: {}", info.container)).small().color(pal.teal));
            }
            if let Some(w) = &info.wiki {
                if crate::heraldry::small_button(ui, "📖 EQL wiki").on_hover_text(w).clicked() {
                    let _ = open::that(w);
                }
            }
            if crate::heraldry::small_button(ui, "🗺 skill-up guide").on_hover_text(&info.guide).clicked() {
                let _ = open::that(&info.guide);
            }
            if level < 21 {
                ui.label(RichText::new("Tip: your guildmaster can train you to 21 with practice points - no combines needed.").small().color(pal.amber));
            }
        });
        egui::ScrollArea::vertical().id_salt("ts_scroll").auto_shrink([false; 2]).show(ui, |ui| {
            let qn = self.ts_quest_needs();
            if !qn.is_empty() {
                Self::card(ui, &pal, "📜 Your quests need these - a tradeskill makes them", pal.pink, |ui| {
                    let all = self.ts_all.get();
                    for (item, quest, r) in qn.iter().take(if all { 99 } else { 4 }) {
                        let lvl = self.ts_level(&r.skill);
                        let t = r.trivial.unwrap_or(0);
                        ui.horizontal_wrapped(|ui| {
                            self.item_icon(ui, item, 18.0);
                            self.ent(ui, item, sources::Ent::Item, RichText::new(item).strong().color(pal.item));
                            ui.label(RichText::new(format!("for {quest}")).small().color(pal.weak));
                            ui.label(RichText::new(format!("{} trivial {t} - you: {lvl} ({}% success)", r.skill, success(lvl, t))).small().color(if lvl >= t { pal.good } else if success(lvl, t) >= 50 { pal.amber } else { pal.warn }));
                            if self.settings.ts_focus.as_deref() != Some(r.skill.as_str()) && ui.small_button(format!("open {}", r.skill)).clicked() {
                                self.ts_jump.set(true);
                                *self.ts_jump_to.borrow_mut() = Some(r.skill.clone());
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(24.0);
                            let parts: Vec<String> = r.ingredients.iter().map(|i| format!("{}{}", if i.n > 1 { format!("{} × ", i.n) } else { String::new() }, i.name)).collect();
                            ui.label(RichText::new(format!("{}{}", parts.join(" + "), r.container.as_deref().map(|c| format!("  in {c}")).unwrap_or_default())).small().color(pal.weak));
                        });
                    }
                });
                if qn.len() > 4 {
                    let all = self.ts_all.get();
                    if ui.small_button(if all { "show fewer".to_string() } else { format!("show all {}", qn.len()) }).clicked() {
                        self.ts_all.set(!all);
                    }
                }
                ui.add_space(8.0);
            }
            // ---- best next combines
            Self::card(ui, &pal, "👉 Make next", pal.reward, |ui| {
                let picks = self.ts_picks(&skill, level);
                if picks.is_empty() {
                    ui.label(RichText::new("Nothing known that still gives skill-ups at this level in the Kunark era. Check the skill-up guide.").color(pal.weak));
                }
                for (i, p) in picks.iter().enumerate() {
                    let r = &p.recipe;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("{}.", i + 1)).strong().color(if i == 0 { pal.reward } else { pal.weak }));
                        self.item_icon(ui, &r.makes, 20.0);
                        self.ent(ui, &r.makes, sources::Ent::Item, RichText::new(&r.name).strong().size(if i == 0 { 15.0 } else { 13.5 }).color(pal.item));
                        ui.label(RichText::new(format!("trivial {}", r.trivial.unwrap_or(0))).small());
                        let cc = if p.chance >= 70 { pal.good } else if p.chance >= 40 { pal.amber } else { pal.warn };
                        ui.label(RichText::new(format!("{}% success", p.chance)).small().strong().color(cc)).on_hover_text("EQ's success formula at your skill. Stats don't change success - INT/WIS (STR for smithing, DEX for fletching) raise your chance of a skill-up.");
                        if r.yields > 1 {
                            ui.label(RichText::new(format!("makes {}", r.yields)).small().color(pal.weak));
                        }
                        if p.cost > 0 {
                            ui.label(RichText::new(format!("≈ {} a combine", coin(p.cost))).small().color(pal.amber)).on_hover_text("Vendor prices from TAKP for the parts you'd buy (before Charisma discounts). Kept tools aren't counted.");
                        }
                        if p.can_now {
                            crate::heraldry::label(ui, RichText::new("✔ you have everything").small().strong().color(pal.good));
                        }
                        if let Some(rt) = &p.on_route {
                            crate::heraldry::label(ui, RichText::new(format!("🗺 guide: {}", if rt.is_empty() { "route" } else { rt })).small().color(pal.violet));
                        }
                        if let Some(c) = &r.container {
                            ui.label(RichText::new(format!("in: {c}")).small().color(pal.teal));
                        }
                        if r.takp > 0 && ui.small_button("TAKP").on_hover_text("This recipe on TAKP AllaClone").clicked() {
                            let _ = open::that(format!("https://allaclone.takproject.net/recipe.php?id={}", r.takp));
                        }
                    });
                    for (ing, g) in &p.gets {
                        let (txt, col) = self.get_label(g);
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(28.0);
                            self.item_icon(ui, &ing.name, 16.0);
                            self.ent(ui, &ing.name, sources::Ent::Item, RichText::new(format!("{}{}{}", if ing.n > 1 { format!("{} × ", ing.n) } else { String::new() }, ing.name, if ing.returned { " (kept)" } else { "" })).small());
                            ui.label(RichText::new(txt).small().color(col));
                        });
                        // what goes into an ingredient you'd make yourself
                        if let Get::Make(sub, _, _) = g {
                            if let Some(sr) = data().recipes.iter().find(|r| &r.name == sub) {
                                for si in &sr.ingredients {
                                    let sg = self.ts_get(&si.name, si.n);
                                    let (stxt, scol) = self.get_label(&sg);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.add_space(52.0);
                                        ui.label(RichText::new(format!("└ {}{}{}", if si.n > 1 { format!("{} × ", si.n) } else { String::new() }, si.name, if si.returned { " (kept)" } else { "" })).small().color(pal.weak));
                                        ui.label(RichText::new(stxt).small().color(scol));
                                    });
                                }
                            }
                        }
                    }
                    if i == 0 {
                        // rough shopping list for 20 combines
                        let mut need: Vec<String> = Vec::new();
                        for (ing, g) in &p.gets {
                            if ing.returned || matches!(g, Get::Have(n) if *n >= ing.n * 20) {
                                continue;
                            }
                            need.push(format!("{} {}", ing.n * 20, ing.name));
                        }
                        if !need.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(28.0);
                                crate::heraldry::label(ui, RichText::new(format!("💰 For 20 combines: {}{}", need.join(", "), if p.cost > 0 { format!("  (≈ {})", coin(p.cost * 20)) } else { String::new() })).small().color(pal.amber));
                                if crate::heraldry::small_button(ui, "📋 Copy").clicked() {
                                    ui.ctx().copy_text(format!("{} x20: {}", r.name, need.join(", ")));
                                }
                            });
                        }
                    }
                    ui.add_space(4.0);
                }
            });
            ui.add_space(8.0);
            // ---- route
            Self::card(ui, &pal, "🗺 Classic skill-up route", pal.violet, |ui| {
                ui.label(RichText::new("From Almar's classic guides - where each recipe stops giving skill-ups. Several lines over the same range are alternatives.").small().color(pal.weak));
                for st in &info.route {
                    let now = level >= st.from && level < st.to;
                    let done = level >= st.to;
                    ui.horizontal_wrapped(|ui| {
                        let mark = if done { "✔" } else if now { "▶" } else { "·" };
                        ui.label(RichText::new(mark).strong().color(if done { pal.good } else if now { pal.reward } else { pal.weak }));
                        ui.label(RichText::new(format!("{:>3}-{:<3}", st.from, st.to)).monospace().small());
                        if let Some(m) = st.max {
                            ui.label(RichText::new(format!("(trivial {m})")).small().color(pal.weak));
                        }
                        let t = RichText::new(&st.name).strong().color(if done { pal.weak } else { pal.item });
                        if st.trainer {
                            ui.label(t);
                        } else {
                            self.ent(ui, &st.name, sources::Ent::Item, t);
                        }
                        if !st.route.is_empty() && st.route != "Route" && st.route != "Start" {
                            ui.label(RichText::new(&st.route).small().color(pal.violet));
                        }
                        if !st.ingredients.is_empty() {
                            ui.label(RichText::new(st.ingredients.join(" + ")).small().color(pal.weak));
                        }
                        if st.kunark == Some(false) {
                            crate::heraldry::label(ui, RichText::new("⚠ needs Velious-or-later items").small().color(pal.amber));
                        }
                    });
                }
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new("Recipes and trivials: TAKP AllaClone (classic EverQuest) · routes: Almar's Guides · era notes: EQL wiki. Recipes that need Velious-or-later items are left out. EQL may have changed some - check the EQL wiki when in doubt.")
                    .small()
                    .color(pal.weak),
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_and_formula() {
        assert_eq!(skill_up("You have become better at Baking! (34)"), Some(("Baking".into(), 34)));
        assert_eq!(skill_up("You have become better at Jewelry Making! (101)"), Some(("Jewelcrafting".into(), 101)));
        assert_eq!(skill_up("You have become better at Offense! (101)"), None);
        assert_eq!(success(100, 100), 77);
        assert_eq!(success(21, 31), 56);
        assert_eq!(success(10, 200), 5);
        assert_eq!(price_cp("1p 8g"), Some(1800));
        assert_eq!(price_cp("2s 5c"), Some(25));
        assert_eq!(coin(1800), "1p 8g");
        assert_eq!(coin(25), "2s 5c");
    }
}
