//! Quests > Plane of Sky: every class's Plane of Sky tests (from the EQL wiki's Plane of Sky page),
//! with what each test needs, what you already have, and what's done. A test is done when its
//! "Obtain <reward>" objective is complete in your "Primary Class Unlock - <class>" achievement
//! (EQL counts the Sky rewards toward class unlocks), when you hold the reward, or when you tick it.

use super::*;
use serde::Deserialize;

#[derive(Deserialize, Clone, Debug)]
pub struct SkyItem {
    pub name: String,
    /// "3-Gorga" = Island 3's named; "7-Trash" = any mob on island 7; "" = see the wiki
    #[serde(default)]
    pub src: String,
    /// No Drop: you have to loot it yourself
    #[serde(default, rename = "key")]
    pub nodrop: bool,
}

#[derive(Deserialize, Clone, Debug)]
pub struct SkyTest {
    pub reward: String,
    pub quest: String,
    pub phrase: String,
    #[serde(default)]
    pub runes: Vec<String>,
    #[serde(default)]
    pub items: Vec<SkyItem>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct SkyClass {
    pub class: String,
    pub giver: String,
    pub tests: Vec<SkyTest>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Island {
    pub name: String,
    pub boss: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct SkyData {
    pub source: String,
    #[serde(default)]
    pub islands: HashMap<String, Island>,
    pub classes: Vec<SkyClass>,
}

pub fn data() -> &'static SkyData {
    static D: std::sync::OnceLock<SkyData> = std::sync::OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("pos_tests.json")).expect("pos_tests.json"))
}

/// "3-Gorga" -> "Island 3 (Harpy Island): Gorgalosk"
pub fn where_from(src: &str, item: &str) -> String {
    let d = data();
    let (isl, who) = src.split_once('-').unwrap_or((src, ""));
    match d.islands.get(isl) {
        Some(i) => {
            let named = if who.eq_ignore_ascii_case("trash") { "any mob".to_string() } else if who.is_empty() { "the island".to_string() } else { i.boss.clone() };
            format!("Island {isl} ({}): {named}", i.name)
        }
        None if item.starts_with("Efreeti") => "the Efreeti cycle (Noble Dojorn on Island 1.5 starts it)".into(),
        None if !src.is_empty() => src.to_string(),
        None => "see the wiki".into(),
    }
}

fn key(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// Griffon / Griffin spellings differ between the wiki and the game
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (key(a).replace("griffin", "griffon"), key(b).replace("griffin", "griffon"));
    a == b
}


impl App {
    /// The "Primary Class Unlock - <class>" achievement objective for this reward, if your export has it.
    fn sky_ach(&self, class: &str, reward: &str) -> Option<bool> {
        let want = format!("primary class unlock - {}", class.to_lowercase().replace("shadow knight", "shadowknight"));
        for c in &self.ach {
            for a in &c.list {
                let an = a.name.to_lowercase().replace("shadow knight", "shadowknight");
                if an != want {
                    continue;
                }
                for o in &a.objectives {
                    let t = o.text.trim_start_matches("Obtain ").trim_end_matches('.');
                    if same(t, reward) || key(t).contains(&key(reward)) {
                        return Some(o.done);
                    }
                }
                if a.done {
                    return Some(true);
                }
            }
        }
        None
    }

    fn sky_id(class: &str, reward: &str) -> String {
        format!("sky:{}:{}", key(class), key(reward))
    }

    /// (done, why)
    pub(crate) fn sky_done(&self, class: &str, t: &SkyTest) -> (bool, String) {
        if self.cl_progress.is_done(&Self::sky_id(class, &t.reward)) {
            return (true, "ticked".into());
        }
        if self.sky_ach(class, &t.reward) == Some(true) {
            return (true, "achievement".into());
        }
        if self.holding(&t.reward) > 0 {
            return (true, "you have it".into());
        }
        (false, String::new())
    }

    fn sky_my_classes(&self) -> Vec<String> {
        self.chr.classes.iter().map(|c| character::class_name(c)).collect()
    }

    /// The class's "Primary Class Unlock" achievement is complete.
    fn sky_unlocked(&self, class: &str) -> bool {
        let want = format!("primary class unlock - {}", class.to_lowercase().replace("shadow knight", "shadowknight"));
        self.ach.iter().flat_map(|k| k.list.iter()).any(|a| a.done && a.name.to_lowercase().replace("shadow knight", "shadowknight") == want)
    }

    /// A class is finished when its unlock is done or every one of its Sky tests is.
    pub(crate) fn sky_class_done(&self, c: &SkyClass) -> bool {
        self.sky_unlocked(&c.class) || c.tests.iter().all(|t| self.sky_done(&c.class, t).0)
    }

    /// (tests done, tests) across all 16 classes - the point of Sky is unlocking every primary class.
    /// A finished class counts all its tests as done.
    pub(crate) fn sky_counts(&self) -> (usize, usize) {
        let mut d = 0;
        let mut t = 0;
        for c in &data().classes {
            let fin = self.sky_class_done(c);
            for x in &c.tests {
                t += 1;
                if fin || self.sky_done(&c.class, x).0 {
                    d += 1;
                }
            }
        }
        (d, t)
    }

    pub(crate) fn ui_sky(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let d = data();
        let mine = self.sky_my_classes();
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new("☁ Plane of Sky class tests").strong().size(16.0).color(pal.quest));
            let (dn, t) = self.sky_counts();
            let fin = d.classes.iter().filter(|c| self.sky_class_done(c)).count();
            ui.label(RichText::new(format!("{fin}/{} classes finished · {dn}/{t} tests", d.classes.len())).color(if dn == t && t > 0 { pal.good } else { pal.weak }));
            crate::sources::link_to(ui, RichText::new("📖 EQL wiki: Plane of Sky").small(), &d.source);
        });
        ui.label(
            RichText::new(
                "A test is done when your \"Primary Class Unlock\" achievement has its reward (EQL counts the Sky rewards toward class unlocks - /outputfile achievements keeps that current), \
                 when you hold the reward, or when you tick it. Items are checked against your last inventory scan plus what you've looted since. \
                 The quest givers are in the Efreeti room (buy an Efreeti's Key from the Key Master on Island 1, then the pad at the north point, /way 1600, 520).",
            )
            .small()
            .color(pal.weak),
        );
        ui.label(
            RichText::new("Click ○ next to an item to mark that you have it - for things in a collection or anywhere /outputfile can't see. Your marks stay through new exports; click ✔ again to clear one.")
                .small()
                .color(pal.weak),
        );
        ui.separator();
        // every class still to unlock (yours first), then the finished ones folded away at the bottom
        let is_mine = |c: &SkyClass| mine.iter().any(|m| m.eq_ignore_ascii_case(&c.class));
        let mut show: Vec<&SkyClass> = d.classes.iter().filter(|c| !self.sky_class_done(c)).collect();
        show.sort_by_key(|c| !is_mine(c));
        let finished: Vec<&SkyClass> = d.classes.iter().filter(|c| self.sky_class_done(c)).collect();
        // ---- shopping list: what's still needed, by island
        let mut by_island: BTreeMap<String, Vec<(String, String, bool, bool)>> = BTreeMap::new(); // where -> (item, test, have, nodrop)
        let mut runes: BTreeMap<String, (u32, Vec<String>)> = BTreeMap::new();
        for c in &show {
            for t in &c.tests {
                if self.sky_done(&c.class, t).0 {
                    continue;
                }
                for it in &t.items {
                    by_island.entry(where_from(&it.src, &it.name)).or_default().push((it.name.clone(), format!("{} {}", c.class, t.quest.split(" Test of ").nth(1).map(|x| format!("({x})")).unwrap_or_default()), self.holding(&it.name) > 0, it.nodrop));
                }
                for r in &t.runes {
                    let e = runes.entry(r.clone()).or_default();
                    e.0 += 1;
                    e.1.push(c.class.clone());
                }
            }
        }
        let mut toggles: Vec<(String, bool)> = Vec::new();
        let mut marks: Vec<(String, u32)> = Vec::new();
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            egui::CollapsingHeader::new(RichText::new("📋 Still needed, by island").strong().color(pal.amber)).default_open(true).show(ui, |ui| {
                if by_island.is_empty() {
                    ui.label(RichText::new("Nothing - every test shown here is done.").color(pal.good));
                }
                for (whr, items) in &by_island {
                    ui.label(RichText::new(whr).strong().color(pal.teal));
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(14.0);
                        for (it, test, have, nd) in items {
                            let col = if *have { pal.good } else { pal.item };
                            self.have_toggle(ui, &pal, it, 1, &mut marks);
                            self.ent(ui, it, sources::Ent::Item, RichText::new(it).color(col));
                            ui.label(RichText::new(format!("{test}{}   ", if *nd { " · No Drop" } else { "" })).small().color(pal.weak));
                        }
                    });
                }
                if !runes.is_empty() {
                    ui.label(RichText::new("Wind Runes (common drops all over Sky)").strong().color(pal.teal));
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(14.0);
                        for (r, (n, cls)) in &runes {
                            let have = self.holding(r);
                            let col = if have >= *n { pal.good } else { pal.item };
                            self.have_toggle(ui, &pal, r, *n, &mut marks);
                            self.ent(ui, r, sources::Ent::Item, RichText::new(format!("{r} {have}/{n}")).color(col)).on_hover_text(format!("for {}", cls.join(", ")));
                            ui.label("   ");
                        }
                    });
                }
            });
            ui.add_space(6.0);
            for c in &show {
                let (dn, tn) = (c.tests.iter().filter(|t| self.sky_done(&c.class, t).0).count(), c.tests.len());
                let cc = class_color(&c.class, &pal, self.settings.night_mode);
                let unlock = self.ach.iter().flat_map(|k| k.list.iter()).find(|a| a.name.to_lowercase().replace("shadow knight", "shadowknight") == format!("primary class unlock - {}", c.class.to_lowercase().replace("shadow knight", "shadowknight")));
                let head = format!("{} {}  {dn}/{tn}{}", icons::class(&c.class), c.class, if unlock.map(|a| a.done).unwrap_or(false) { "  · class unlock ✔" } else { "" });
                egui::CollapsingHeader::new(RichText::new(head).strong().color(if dn == tn { pal.good } else { cc }))
                    .id_salt(("sky", &c.class))
                    .default_open(mine.iter().any(|m| m.eq_ignore_ascii_case(&c.class)) && dn < tn)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Quest giver:").small().color(pal.weak));
                            self.ent(ui, &c.giver, sources::Ent::Npc, RichText::new(&c.giver).small().color(pal.teal));
                            ui.label(RichText::new("(Efreeti room - hail, then say the test's word)").small().color(pal.weak));
                        });
                        for t in &c.tests {
                            let (done, why) = self.sky_done(&c.class, t);
                            let id = Self::sky_id(&c.class, &t.reward);
                            ui.horizontal_wrapped(|ui| {
                                let mut on = done;
                                if ui.checkbox(&mut on, "").changed() {
                                    toggles.push((id.clone(), on));
                                }
                                self.item_icon(ui, &t.reward, 18.0);
                                self.ent(ui, &t.reward, sources::Ent::Item, RichText::new(&t.reward).strong().color(if done { pal.good } else { pal.item }));
                                ui.label(RichText::new(format!("{} · say \"{}\"", t.quest, t.phrase)).small().color(pal.weak));
                                if done {
                                    crate::heraldry::label(ui, RichText::new(format!("✔ {why}")).small().color(pal.good));
                                }
                            });
                            if done {
                                continue;
                            }
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(30.0);
                                for r in &t.runes {
                                    let have = self.holding(r) > 0;
                                    self.have_toggle(ui, &pal, r, 1, &mut marks);
                                    self.ent(ui, r, sources::Ent::Item, RichText::new(r).small().color(if have { pal.good } else { pal.amber }));
                                    ui.label(RichText::new("(any Sky mob)   ").small().color(pal.weak));
                                }
                                for it in &t.items {
                                    let have = self.holding(&it.name) > 0;
                                    self.have_toggle(ui, &pal, &it.name, 1, &mut marks);
                                    self.ent(ui, &it.name, sources::Ent::Item, RichText::new(&it.name).small().color(if have { pal.good } else { pal.amber }));
                                    ui.label(RichText::new(format!("({}{})   ", where_from(&it.src, &it.name), if it.nodrop { " · No Drop" } else { "" })).small().color(pal.weak));
                                }
                            });
                        }
                    });
            }
            if !finished.is_empty() {
                ui.add_space(6.0);
                egui::CollapsingHeader::new(RichText::new(format!("✔ Finished classes ({})", finished.len())).strong().color(pal.good)).id_salt("sky_finished").default_open(false).show(ui, |ui| {
                    for c in &finished {
                        let why = if self.sky_unlocked(&c.class) { "class unlock done" } else { "every test done" };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{} {}", icons::class(&c.class), c.class)).color(pal.good));
                            ui.label(RichText::new(format!("- {why}")).small().color(pal.weak));
                        });
                    }
                });
            }
        });
        if !marks.is_empty() {
            for (item, n) in marks {
                let k = checklist::norm(&item);
                if n == 0 {
                    self.settings.have_marked.remove(&k);
                } else {
                    self.settings.have_marked.insert(k, (item, n));
                }
            }
            self.save_settings();
        }
        for (id, on) in toggles {
            let m = self.cl_progress.marks.entry(id).or_default();
            m.done = on;
            m.auto = false;
            m.blocked = !on;
            self.cl_progress.save();
        }
    }
}

impl App {
    /// ✔ / ○ in front of an item: click to mark that you have it (somewhere no export shows), click a
    /// mark of yours again to clear it. An item your export or loot shows is just ✔.
    pub(crate) fn have_toggle(&self, ui: &mut egui::Ui, pal: &Palette, item: &str, need: u32, marks: &mut Vec<(String, u32)>) {
        let k = checklist::norm(item);
        let mine = self.settings.have_marked.get(&k).map(|m| m.1).unwrap_or(0);
        let seen = {
            let k2 = checklist::norm(&eql_quest_finder::base_name(item));
            let get = |k: &str| self.inv_have.get(k).copied().unwrap_or(0) + self.loot_since_scan.get(k).copied().unwrap_or(0);
            get(&k).max(get(&k2))
        };
        let (txt, col, tip) = if seen >= need {
            ("✔", pal.good, "In your last inventory export or looted since")
        } else if mine > 0 {
            ("✔", pal.violet, "You marked this as had - click to clear")
        } else {
            ("○", pal.amber, "Click if you have this somewhere /outputfile can't see (a collection...) - it stays marked through new exports")
        };
        let r = ui.add(egui::Label::new(RichText::new(txt).color(col)).sense(egui::Sense::click())).on_hover_text(tip);
        if r.clicked() && seen < need {
            marks.push((item.to_string(), if mine > 0 { 0 } else { need.max(1) }));
        }
    }
}
