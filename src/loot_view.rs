//! Items > Loot History: every drop, newest first, once each - when, what, from what, where,
//! and what happened to it (kept, sold, stored, merged into a collection, destroyed).
//! Built from your log (character.rs keeps the drops), so it goes back as far as your logs do.

use super::*;
use session::{went_look, Loot};

/// What happened to a drop, for the filter.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Went {
    #[default]
    All,
    Kept,
    Sold,
    Stored,
    Collection,
    Destroyed,
}

impl Went {
    const ALL: [Went; 6] = [Went::All, Went::Kept, Went::Sold, Went::Stored, Went::Collection, Went::Destroyed];
    fn label(self) -> &'static str {
        match self {
            Went::All => "Anything",
            Went::Kept => "Kept in bags",
            Went::Sold => "Sold",
            Went::Stored => "Stored (depot, hoard, bank)",
            Went::Collection => "Collections",
            Went::Destroyed => "Destroyed",
        }
    }
    fn fits(self, went: &str) -> bool {
        let w = went.to_lowercase();
        match self {
            Went::All => true,
            Went::Kept => w.is_empty() || w == "bags",
            Went::Sold => w.starts_with("sold") || w.starts_with("destroyed, sold"),
            Went::Stored => w.contains("depot") || w.contains("hoard") || w == "bank",
            Went::Collection => w.contains("collection") || w == "currency",
            Went::Destroyed => w.starts_with("destroyed"),
        }
    }
}

/// "3 Fragment of X" -> (3, "Fragment of X"); "X -> Y" keeps both names for showing, the first for looking up.
pub(crate) fn split_drop(item: &str) -> (u32, &str) {
    match item.split_once(' ') {
        Some((n, rest)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => (n.parse().unwrap_or(1), rest),
        _ => (1, item),
    }
}

const PAGE: usize = 200;

impl App {
    pub(crate) fn ui_loot_timeline(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let chr = self.chr.clone();
        let log: &[Loot] = &chr.loot_log;
        // is it a quest item (from the quest lookups kept for everything you've looted)
        let quest_item = |name: &str| -> bool {
            self.history.lock().map(|h| h.known(name).map(|r| r.is_questy() && !r.reward_only()).unwrap_or(false)).unwrap_or(false)
        };

        // ---- filters
        ui.horizontal_wrapped(|ui| {
            ui.label("Filter:");
            let r = ui.add(egui::TextEdit::singleline(&mut self.loot_q).hint_text("item, mob, zone...").desired_width(220.0));
            if r.changed() {
                self.loot_show = PAGE;
            }
            ui.add_space(8.0);
            ui.label("What happened:");
            egui::ComboBox::from_id_salt("loot_went").selected_text(self.loot_went.label()).show_ui(ui, |ui| {
                for w in Went::ALL {
                    if ui.selectable_value(&mut self.loot_went, w, w.label()).changed() {
                        self.loot_show = PAGE;
                    }
                }
            });
            ui.add_space(8.0);
            if ui.checkbox(&mut self.loot_quest_only, "Quest items only").changed() {
                self.loot_show = PAGE;
            }
        });

        let q = self.loot_q.trim().to_lowercase();
        let shown: Vec<&Loot> = log
            .iter()
            .rev()
            .filter(|l| self.loot_went.fits(&l.went))
            .filter(|l| q.is_empty() || l.item.to_lowercase().contains(&q) || l.from.to_lowercase().contains(&q) || l.zone.to_lowercase().contains(&q) || l.went.to_lowercase().contains(&q))
            .filter(|l| !self.loot_quest_only || quest_item(split_drop(l.item.split(" -> ").next().unwrap_or(&l.item)).1))
            .collect();
        let total = shown.len();
        ui.label(
            RichText::new(if total == log.len() {
                format!("{} drops{}", total, if let Some(f) = log.first() { format!(" since {}", history::fmt_local(f.t, local_offset_secs()).split(' ').next().unwrap_or("")) } else { String::new() })
            } else {
                format!("{total} of {} drops", log.len())
            })
            .small()
            .color(pal.weak),
        );
        ui.separator();

        if log.is_empty() {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Nothing looted yet").size(18.0));
                ui.label(RichText::new("Everything you loot shows up here, with what you did with it. Make sure the log is being watched (top right) - your older logs are read too.").color(pal.weak));
            });
            return;
        }

        let off = local_offset_secs();
        let mut more = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("loot_timeline").num_columns(6).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                for h in ["When", "Item", "Qty", "From", "Zone", "What happened"] {
                    ui.label(RichText::new(h).small().strong());
                }
                ui.end_row();
                for l in shown.iter().take(self.loot_show) {
                    ui.label(RichText::new(history::fmt_local(l.t, off)).small().color(pal.weak)).on_hover_text(ago(l.t));
                    let first = l.item.split(" -> ").next().unwrap_or(&l.item);
                    let (n, base) = split_drop(first);
                    let col = if character::mote_rank(base).is_some() { pal.reward } else if quest_item(base) { pal.quest } else { pal.item };
                    ui.horizontal(|ui| {
                        self.item_icon(ui, base, 18.0);
                        let shown_name = match l.item.split_once(" -> ") {
                            Some((_, made)) => format!("{base} -> {made}"),
                            None => base.to_string(),
                        };
                        self.ent(ui, base, sources::Ent::Item, RichText::new(shown_name).color(col));
                    });
                    ui.label(RichText::new(if n > 1 { n.to_string() } else { String::new() }).small());
                    let from = if l.from.is_empty() { "-".to_string() } else { l.from.clone() };
                    ui.label(RichText::new(from).small());
                    ui.label(RichText::new(if l.zone.is_empty() { "-" } else { &l.zone }).small().color(pal.teal));
                    let (icon, col, words) = went_look(&l.went, &pal);
                    ui.label(RichText::new(format!("{icon} {words}")).small().color(col));
                    ui.end_row();
                }
            });
            if total > self.loot_show {
                ui.add_space(6.0);
                if ui.button(format!("Show {} more ({} left)", PAGE.min(total - self.loot_show), total - self.loot_show)).clicked() {
                    more = true;
                }
            }
        });
        if more {
            self.loot_show += PAGE;
        }
    }
}
