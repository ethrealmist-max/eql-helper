//! Items > 💎 Exaltations: every Exaltation you own from your newest /outputfile inventory - which
//! item it sits in (worn, in your Equipment collection, in a bag or the bank) or loose in your
//! Augmentation storage - with its effects from the EQL wiki.

use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Exalt {
    pub name: String,
    pub id: u32,
    /// the item it's slotted into (None = loose)
    pub host: Option<String>,
    /// where that is: "Worn: Chest", "Bank 3", "Equipment collection", "Augmentation storage"...
    pub place: String,
    /// 0 worn, 1 equipment collection, 2 bags, 3 bank, 4 loose
    pub order: u8,
}

fn place_name(loc: &str) -> (String, u8) {
    let l = loc.trim();
    if l.starts_with("Bank") || l.starts_with("SharedBank") {
        (l.replace("Bank", "Bank ").replace("Shared", "Shared ").replace("  ", " ").trim().to_string(), 3)
    } else if l.starts_with("General") {
        (format!("Bag slot {}", l.trim_start_matches("General").trim()), 2)
    } else if l == "Equipment" {
        ("Equipment collection".into(), 1)
    } else if l == "Augmentation" {
        ("Augmentation storage".into(), 4)
    } else if l == "Personal" || l.is_empty() {
        (l.to_string(), 2)
    } else {
        (format!("Worn: {l}"), 0)
    }
}

/// Read an inventory export (Location, Name, ID, Count, Slots).
pub fn parse(text: &str) -> Vec<Exalt> {
    let rows: Vec<Vec<&str>> = text.lines().skip(1).map(|l| l.split('\t').collect()).filter(|p: &Vec<&str>| p.len() >= 2).collect();
    // "General 3-Slot1-Slot7" sits in "General 3-Slot1". A parent with room for more than 11 things,
    // or with ordinary items inside, is a bag or box - not gear.
    let mut at: HashMap<&str, usize> = HashMap::new();
    for (i, p) in rows.iter().enumerate() {
        at.insert(p[0].trim(), i);
    }
    let parent_of: Vec<Option<usize>> = rows.iter().map(|p| p[0].trim().rsplit_once("-Slot").and_then(|(par, _)| at.get(par).copied())).collect();
    let mut container: HashSet<usize> = HashSet::new();
    for (i, p) in rows.iter().enumerate() {
        if p.get(4).and_then(|x| x.trim().parse::<u32>().ok()).map(|n| n > 11).unwrap_or(false) {
            container.insert(i);
        }
        let n = p[1].trim();
        if let Some(pi) = parent_of[i] {
            if !n.eq_ignore_ascii_case("empty") && !n.ends_with("(Exaltation)") {
                container.insert(pi);
            }
        }
    }
    let mut out = Vec::new();
    for (i, p) in rows.iter().enumerate() {
        let name = p[1].trim();
        if !name.ends_with("(Exaltation)") {
            continue;
        }
        let id = p.get(2).and_then(|x| x.trim().parse().ok()).unwrap_or(0);
        let base_loc = p[0].split("-Slot").next().unwrap_or("");
        let (mut place, mut order) = place_name(base_loc);
        let host = match parent_of[i] {
            Some(pi) if !container.contains(&pi) => Some(rows[pi][1].trim().to_string()),
            _ => None,
        };
        if host.is_none() && order != 4 {
            place = format!("{place} (loose)");
            order = 4;
        }
        out.push(Exalt { name: name.to_string(), id, host, place, order });
    }
    out.sort_by(|a, b| a.order.cmp(&b.order).then(a.place.cmp(&b.place)).then(a.name.cmp(&b.name)));
    out
}

impl App {
    /// Exaltations from your newest inventory export (with the file's time).
    pub(crate) fn my_exalts(&self) -> (Vec<Exalt>, i64) {
        self.memo("exalts", 5000, |a| {
            let Some(eq) = game::find_eq_dir(&a.settings.eq_dir) else { return (Vec::new(), 0) };
            let prefix = a.gear_prefix().unwrap_or_default().to_lowercase();
            let mut files: Vec<(i64, PathBuf)> = game::find_inventory_files(&eq)
                .into_iter()
                .filter(|f| prefix.is_empty() || f.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with(&prefix)).unwrap_or(false))
                .filter_map(|f| Some((factions::secs(std::fs::metadata(&f).ok()?.modified().ok()?) as i64, f)))
                .collect();
            files.sort();
            let Some((t, f)) = files.pop() else { return (Vec::new(), 0) };
            (parse(&std::fs::read_to_string(f).unwrap_or_default()), t)
        })
    }

    pub(crate) fn ui_exalts(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let (list, t) = self.my_exalts();
        ui.add_space(6.0);
        if t == 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label("No inventory export yet. Open your bank, then type /outputfile inventory in game.");
                if ui.button("📋 Copy /outputfile inventory").clicked() {
                    let ctx = ui.ctx().clone();
                    self.copy_command(&ctx, "/outputfile inventory");
                }
            });
            return;
        }
        let slotted = list.iter().filter(|e| e.host.is_some()).count();
        ui.label(RichText::new(format!("{} Exaltations - {} slotted into items, {} loose. From your inventory export {}. Open your bank before exporting so bank items count.", list.len(), slotted, list.len() - slotted, ago(t))).small().color(pal.weak));
        ui.add_space(4.0);
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            egui::Grid::new("exalts").striped(true).num_columns(4).spacing([14.0, 4.0]).show(ui, |ui| {
                for h in ["Exaltation", "In item", "Where", "Effects (EQL wiki)"] {
                    ui.label(RichText::new(h).strong().small());
                }
                ui.end_row();
                for e in &list {
                    let base = e.name.trim_end_matches("(Exaltation)").trim().to_string();
                    ui.horizontal(|ui| {
                        self.item_icon(ui, &base, 18.0);
                        crate::sources::link_to(ui, RichText::new(&base).color(pal.item), format!("https://eqlwiki.com/index.php?search={}", urlencoding::encode(&base)));
                    });
                    ui.label(e.host.clone().unwrap_or_else(|| "-".into()));
                    ui.label(RichText::new(&e.place).color(if e.order == 0 { pal.good } else { ui.visuals().text_color() }));
                    let fx = match self.lookups.item_fx(&e.name) {
                        Some(s) => tidy_fx(s.strip_prefix(&format!("{base}: ")).unwrap_or(&s)),
                        None if self.lookups.item(&e.name).is_some() => "none listed on the wiki".into(),
                        None => "not looked up yet".into(),
                    };
                    ui.label(RichText::new(fx).small().color(pal.weak));
                    ui.end_row();
                }
            });
        });
    }
}

/// "focus Pet_Guide#Lesser_Elemental_Foci" -> "focus Lesser Elemental Foci" (wiki link targets)
fn tidy_fx(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let w = w.rsplit('#').next().unwrap_or(w);
            if w.contains('_') { w.replace('_', " ") } else { w.to_string() }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn where_they_are() {
        let t = "Location\tName\tID\tCount\tSlots\nChest\tPlate +1\t1\t1\t11\nChest-Slot7\tFishbone Earring (Exaltation)\t10313\t1\t11\nBank3\tStorage Trunk\t2\t1\t50\nBank3-Slot1\tTorch\t3\t1\t11\nBank3-Slot2\tRuned Cowl (Exaltation)\t10141\t1\t11\nEquipment\tBeetle Stinger +5\t7229\nAugmentation\tMinotaur Horn (Exaltation)\t13077\n";
        let v = parse(t);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].host.as_deref(), Some("Plate +1"));
        assert_eq!(v[0].place, "Worn: Chest");
        assert!(v.iter().any(|e| e.name.starts_with("Runed") && e.host.is_none() && e.place == "Bank 3 (loose)"));
        assert!(v.iter().any(|e| e.name.starts_with("Minotaur") && e.place == "Augmentation storage"));
        assert_eq!(tidy_fx("click Reclaim Energy, focus Pet_Guide#Lesser_Elemental_Foci"), "click Reclaim Energy, focus Lesser Elemental Foci");
    }
}
