//! Quests that share a chain and can be done together. When you track both, the quest pages show
//! one combined order, and "Needed in this zone" counts things right (a shared item once, a repeated
//! one twice, with a note when it's Lore and has to be done one at a time).
//!
//! The steps are worked out from the EQL wiki walkthroughs of both quests; the wiki doesn't describe
//! doing them together, so the order is our reading of the two pages.

use eframe::egui::{self, RichText};

use crate::{App, Palette};

pub struct Combo {
    /// the two quest ids
    pub a: &'static str,
    pub b: &'static str,
    pub title: &'static str,
    /// short names for the tags on each step
    pub a_short: &'static str,
    pub b_short: &'static str,
    /// (which quest: 0 both, 1 a, 2 b, step text)
    pub steps: &'static [(u8, &'static str)],
    pub notes: &'static [&'static str],
    /// items both quests list, but that you only need once when doing both
    pub once: &'static [&'static str],
    /// items you need more than one of but can only carry one at a time (Lore on the EQL wiki)
    pub lore: &'static [&'static str],
}

pub const COMBOS: &[Combo] = &[Combo {
    a: "epic_rogue",
    b: "brd_rog_guise",
    title: "Rogue Epic 1.0 + Guise of the Coercer",
    a_short: "Rogue epic",
    b_short: "Guise",
    steps: &[
        (0, "Qeynos Aqueducts at night: Malka Rale (+380, -210) - say \"I can help\" -> Stanos' Pouch. One pouch does for both."),
        (0, "Pickpocket the Stained Parchment Top (Founy Jestands, North Kaladim) and Bottom (Tani N`Mar, Neriak Third Gate). They're Lore: one of each for now."),
        (0, "Highpass Hold: give Stanos' Pouch to Anson McBale (or say \"I need to see Stanos\") -> Stanos Herkanor. Give him both halves -> Combined Parchment."),
        (0, "Lake Rathetear: Eldreth gets the Combined Parchment, 100pp and 2 unstacked Bottles of Milk -> Scribbled Parchment."),
        (0, "Steamfont: Yendar Starpyre gets the Scribbled Parchment -> Tattered Parchment."),
        (0, "Plane of Hate: Book of Souls (ground spawn, 10 hours, -60, +325)."),
        (0, "Yendar: the Tattered Parchment, then the Book of Souls -> Renux Herkanor spawns. Kill her -> Translated Parchment (and maybe the Jagged Diamond Dagger)."),
        (0, "Stanos: the Translated Parchment -> Sealed Box (#1). Don't kill Stanos yet - the epic's last hand-in is to him."),
        (1, "Kithicor Forest at night: Sealed Box to a dark elf at the burned cabin (sneak, don't hide) -> General V`ghera. KILL him -> General's Pouch (maybe a Cazic Quill)."),
        (1, "If they didn't drop: the four robes to Vilnius the Small -> Cazic Quill; the four blades -> Jagged Diamond Dagger."),
        (1, "Stanos: General's Pouch + Jagged Diamond Dagger + Cazic Quill -> Ragebringer. Epic done."),
        (2, "Second run for the Guise (the Sealed Box is Lore, so the next one only after the first is used): pickpocket both halves again -> Stanos -> Combined Parchment -> Eldreth (another 100pp + 2 milk) -> Yendar -> Book of Souls again -> Renux -> Translated Parchment."),
        (2, "Stanos: the Translated Parchment -> Sealed Box (#2). THEN kill Stanos -> Head of Stanos."),
        (2, "Kithicor Forest at night: Sealed Box #2 to a dark elf -> General V`ghera. This time GIVE him the Head of Stanos -> Guise of the Coercer (he despawns)."),
    ],
    notes: &[
        "Why two runs: the epic needs General V`ghera killed, the Guise needs him alive to take the head, and each spawn uses a Sealed Box (Lore). The epic also ends with Stanos alive, the Guise needs him dead - so epic first.",
        "Doing both costs: 2 of each parchment half, 200pp, 4 Bottles of Milk, 2 Books of Souls (10-hour spawn) and Renux twice. Only one Stanos' Pouch.",
        "If Stanos isn't up when you need him, spawn him again at Anson McBale.",
    ],
    once: &["Stanos' Pouch"],
    lore: &["Stained Parchment Top", "Stained Parchment Bottom", "Translated Parchment", "Book of Souls", "Sealed Box"],
}];

/// Combos where both quests are tracked.
pub fn active<'a>(tracked: &'a [String]) -> impl Iterator<Item = &'static Combo> + 'a {
    COMBOS.iter().filter(move |c| tracked.iter().any(|t| t == c.a) && tracked.iter().any(|t| t == c.b))
}

/// The combo this quest is part of, if any.
pub fn for_quest(id: &str) -> Option<&'static Combo> {
    COMBOS.iter().find(|c| c.a == id || c.b == id)
}

impl App {
    /// On a quest's page: the combined order when you track both, or a hint when you track one.
    pub(crate) fn ui_combo(&mut self, ui: &mut egui::Ui, pal: &Palette, quest_id: &str) {
        let Some(c) = for_quest(quest_id) else { return };
        let tracked: Vec<String> = self.settings.tracked.clone();
        let both = tracked.iter().any(|t| t == c.a) && tracked.iter().any(|t| t == c.b);
        let other = if quest_id == c.a { c.b } else { c.a };
        let other_name = self.qdata.quests.iter().find(|q| q.id == other).map(|q| q.name.clone()).unwrap_or_else(|| other.to_string());
        if !both {
            ui.horizontal_wrapped(|ui| {
                crate::heraldry::label(ui, RichText::new(format!("🔗 This shares most of its steps with {other_name}.")).small().color(pal.teal));
                if crate::heraldry::small_button(ui, format!("⭐ Track {other_name} too")).on_hover_text("Shows one combined order for both, and counts what you need for both").clicked() {
                    if !self.settings.tracked.iter().any(|t| t == other) {
                        self.settings.tracked.push(other.to_string());
                    }
                    self.save_settings();
                }
            });
            return;
        }
        let id = egui::Id::new(("combo_open", c.a));
        egui::CollapsingHeader::new(RichText::new(format!("🔗 Doing both: {}", c.title)).strong().color(pal.teal)).id_salt(id).default_open(true).show(ui, |ui| {
            ui.label(RichText::new("You're tracking both, so here's one order for them (worked out from both EQL wiki walkthroughs - the wiki doesn't cover doing them together).").small().color(pal.weak));
            egui::Grid::new(("combo_steps", c.a)).num_columns(3).spacing([8.0, 4.0]).striped(true).show(ui, |ui| {
                for (n, (who, text)) in c.steps.iter().enumerate() {
                    ui.label(RichText::new(format!("{}.", n + 1)).strong().color(pal.weak));
                    let (tag, col) = match who {
                        1 => (c.a_short, pal.violet),
                        2 => (c.b_short, pal.pink),
                        _ => ("both", pal.teal),
                    };
                    ui.label(RichText::new(tag).small().strong().color(col));
                    ui.add(egui::Label::new(RichText::new(*text).small()).wrap());
                    ui.end_row();
                }
            });
            for n in c.notes {
                ui.label(RichText::new(format!("• {n}")).small().color(pal.amber));
            }
        });
    }
}

/// Fix the counts in "Needed in this zone" for combos you're doing: shared items once.
/// Returns a note for an item you need more than one of but can only carry one at a time.
pub fn lore_note(tracked: &[String], item: &str, count: u32) -> Option<&'static str> {
    if count < 2 {
        return None;
    }
    active(tracked)
        .find(|c| c.lore.iter().any(|l| crate::checklist::norm(l) == crate::checklist::norm(item)))
        .map(|_| "Lore: one at a time - get the next after you've used the first")
}

pub fn once(tracked: &[String], item: &str) -> bool {
    active(tracked).any(|c| c.once.iter().any(|l| crate::checklist::norm(l) == crate::checklist::norm(item)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combo_found_only_when_both_tracked() {
        let both = vec!["epic_rogue".to_string(), "brd_rog_guise".to_string()];
        let one = vec!["epic_rogue".to_string()];
        assert_eq!(active(&both).count(), 1);
        assert_eq!(active(&one).count(), 0);
        assert!(once(&both, "Stanos' Pouch") && !once(&one, "Stanos' Pouch"));
        assert!(lore_note(&both, "Translated Parchment", 2).is_some());
        assert!(lore_note(&both, "Translated Parchment", 1).is_none());
        assert!(lore_note(&both, "Bottle of Milk", 4).is_none());
        assert!(for_quest("brd_rog_guise").is_some() && for_quest("epic_monk").is_none());
    }
}
