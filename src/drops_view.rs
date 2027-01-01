//! Items > Drop rates: by item, by mob and by zone, from your own kills.

use super::*;

impl App {
    pub(crate) fn ui_drops(&mut self, ui: &mut egui::Ui, pal: Palette) {
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new("📊 Your drop rates").strong().size(16.0).color(pal.orange));
            let kills: u32 = self.drops.mobs.values().map(|m| m.kills).sum();
            ui.label(RichText::new(format!("{kills} kills of {} different mobs · counted from your own log, updates live", self.drops.mobs.len())).small().color(pal.weak));
            if ui.small_button("⟳ Rebuild from my logs").on_hover_text("Re-count every kill and loot in all your eqlog files and archives (also picks up which zone each kill was in)").clicked() {
                let logs = self.all_logs_full();
                let refs: Vec<&Path> = logs.iter().map(|p| p.as_path()).collect();
                let (k, d) = self.drops.rebuild(&refs);
                self.drops.save();
                self.status = format!("Drop rates rebuilt from {} log file(s): {k} kills, {d} loots.", logs.len());
            }
        });
        // ---- view + filters
        ui.horizontal_wrapped(|ui| {
            for (i, (t, tip)) in [
                ("📦 By item", "One line per item, with every mob that dropped it folded underneath - best place to farm it first"),
                ("👹 By mob", "One line per mob: how many you killed, where, and everything it dropped"),
                ("🗺 By zone", "One line per zone: kills, the mobs there, and what dropped most"),
            ]
            .iter()
            .enumerate()
            {
                if ui.selectable_label(self.drops_view == i as u8, RichText::new(*t).strong()).on_hover_text(*tip).clicked() {
                    self.drops_view = i as u8;
                }
            }
            ui.separator();
            ui.add(egui::TextEdit::singleline(&mut self.drops_search).hint_text("search item, mob or zone...").desired_width(190.0));
            let mut zones: Vec<String> = self.drops.mobs.values().flat_map(|m| m.zones.keys().cloned()).collect::<HashSet<_>>().into_iter().collect();
            zones.sort();
            egui::ComboBox::from_id_salt("drops_zone")
                .selected_text(if self.drops_zone.is_empty() { "all zones".to_string() } else { self.drops_zone.clone() })
                .width(170.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.drops_zone, String::new(), "all zones");
                    for z in zones {
                        ui.selectable_value(&mut self.drops_zone, z.clone(), z);
                    }
                });
            crate::heraldry::checkbox(ui, &mut self.drops_quest_only, "📜 quest items only");
            crate::heraldry::checkbox(ui, &mut self.drops_show_cur, "✨ show motes").on_hover_text("Motes and Fragments of Potential drop from almost everything - they have their own tab (Character > Potential)");
            ui.label(RichText::new("min kills").small().color(pal.weak));
            ui.add(egui::DragValue::new(&mut self.drops_min).range(0..=500).speed(0.3)).on_hover_text("Hide mobs you've killed fewer times than this - their rates are guesses");
        });
        ui.separator();
        if self.drops.mobs.is_empty() {
            ui.label(RichText::new("Nothing yet. Click 'Rebuild from my logs' to count your whole history, or start watching the log.").color(pal.weak));
            return;
        }
        if self.drops.mobs.values().all(|m| m.zones.is_empty()) {
            ui.label(RichText::new("ℹ Click '⟳ Rebuild from my logs' once so the app learns which zone each kill was in.").small().color(pal.amber));
        }
        let needle = self.drops_search.trim().to_lowercase();
        let zf = self.drops_zone.clone();
        let min = self.drops_min;
        let mob_ok = |m: &dropstats::MobStat| m.kills >= min && (zf.is_empty() || m.zones.contains_key(&zf));
        // only what you search for (or the quest items you still need) - listing everything you've ever looted is slow
        let searching = needle.chars().count() >= 2 || !zf.is_empty();
        if self.drops_view == 1 && !searching {
            ui.add_space(10.0);
            crate::heraldry::label(ui, RichText::new("🔍 Type a mob, item or zone in the search box (2+ letters), or pick a zone, to see what dropped.").size(15.0).color(pal.accent));
            return;
        }
        match self.drops_view {
            0 => self.drops_by_item(ui, &pal, if searching { &needle } else { "" }, &mob_ok, searching),
            1 => {
                let qkeys = self.quest_item_keys();
                self.drops_by_mob(ui, &pal, &needle, &qkeys, &mob_ok)
            }
            _ => {
                let qkeys = self.quest_item_keys();
                self.drops_by_zone(ui, &pal, &needle, &qkeys)
            }
        }
    }

    pub(crate) fn drops_by_item(&mut self, ui: &mut egui::Ui, pal: &Palette, needle: &str, mob_ok: &dyn Fn(&dropstats::MobStat) -> bool, searching: bool) {
        // work the list out only when something it depends on changed
        let inv_ver = self.scan_info.as_ref().map(|s| s.scanned_at).unwrap_or(0) + self.inv_raw.len() as i64 + self.loot_since_scan.len() as i64;
        let ticks = self.cl_progress.marks.values().filter(|m| m.done).count();
        let ck = format!("{needle}|{}|{}|{}|{}|{}|{}|{inv_ver}|{ticks}", self.drops_zone, self.drops_min, self.drops_show_cur, self.drops_quest_only, searching, self.drops.rev);
        if self.drops_cache.as_ref().map(|c| c.0 != ck).unwrap_or(true) {
            let qkeys = self.quest_item_keys();
            let mut rows = self.drops.by_item();
            let ok_mobs: HashSet<String> = self.drops.mobs.values().filter(|m| mob_ok(m)).map(|m| m.name.clone()).collect();
            for r in &mut rows {
                r.mobs.retain(|m| ok_mobs.contains(&m.0));
                r.looted = r.mobs.iter().map(|m| m.1).sum();
            }
            rows.retain(|r| {
                !r.mobs.is_empty()
                    && self.drop_item_ok(&r.item, &qkeys)
                    && (needle.is_empty() || r.item.to_lowercase().contains(needle) || r.mobs.iter().any(|m| m.0.to_lowercase().contains(needle) || m.3.to_lowercase().contains(needle)))
            });
            let mut v: Vec<(dropstats::ItemRow, Option<u32>)> = rows
                .into_iter()
                .map(|r| {
                    let q = qkeys.contains(&r.item.to_lowercase()).then(|| self.need_open(&r.item).saturating_sub(self.holding(&r.item)));
                    (r, q)
                })
                .collect();
            if !searching {
                // nothing searched: just the quest items you still need
                v.retain(|(_, q)| q.unwrap_or(0) > 0);
            }
            // quest items you still need first, then most looted
            v.sort_by_key(|(r, q)| (std::cmp::Reverse(q.unwrap_or(0) > 0), std::cmp::Reverse(r.looted), r.item.to_lowercase()));
            v.truncate(150);
            self.drops_cache = Some((ck, v));
        }
        let cached = self.drops_cache.as_ref().map(|c| c.1.clone()).unwrap_or_default();
        if !searching {
            crate::heraldry::label(ui, RichText::new("🔍 Search an item, mob or zone (2+ letters) to see its drop rates. Until then, here are the quest items you still need that you've seen drop:").color(pal.accent));
        }
        let rows = cached;
        ui.label(RichText::new(format!("{} item{} · click the arrow to see every mob that dropped one, best rate first · hover a rate for the exact numbers", rows.len(), if rows.len() == 1 { "" } else { "s" })).small().color(pal.weak));
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            egui::Grid::new("drops_items").num_columns(6).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for h in ["", "Item", "Looted", "Dropped by", "Best place you've seen", "All those mobs together"] {
                    ui.label(RichText::new(h).small().strong().color(pal.weak));
                }
                ui.end_row();
                for (r, need) in rows.iter() {
                    let key = r.item.to_lowercase();
                    let open = self.drops_open.contains(&key) || (!needle.is_empty() && rows.len() <= 3);
                    let _ = &key;
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
                    egui::collapsing_header::paint_default_icon(ui, if open { 1.0 } else { 0.0 }, &resp.clone().with_new_rect(rect));
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        if !self.drops_open.remove(&key) {
                            self.drops_open.insert(key.clone());
                        }
                    }
                    ui.horizontal(|ui| {
                        self.ent(ui, &r.item, sources::Ent::Item, RichText::new(&r.item).strong().color(pal.item));
                        if let Some(n) = need {
                            let (t, c) = if *n > 0 { (format!("📜 need {n}"), pal.amber) } else { ("📜".to_string(), pal.weak) };
                            ui.label(RichText::new(t).small().color(c)).on_hover_ui(|ui| {
                                let q = self.needed_by(&r.item);
                                ui.label(if q.is_empty() { "quest item".to_string() } else { format!("Used in: {}", q.join(", ")) });
                            });
                        }
                    });
                    ui.label(r.looted.to_string());
                    ui.label(RichText::new(if r.mobs.len() == 1 { "1 mob".to_string() } else { format!("{} mobs", r.mobs.len()) }).color(pal.weak));
                    match r.best(10) {
                        Some((mob, n, k, z)) => {
                            ui.horizontal(|ui| {
                                self.ent(ui, mob, sources::Ent::Npc, RichText::new(mob).color(pal.orange));
                                if !z.is_empty() {
                                    self.ent(ui, z, sources::Ent::Zone, RichText::new(format!("({z})")).small().color(pal.weak));
                                }
                                Self::rate_label(ui, pal, *n, *k, true);
                            });
                        }
                        None => {
                            ui.label("");
                        }
                    }
                    let (n, k) = r.pooled();
                    Self::rate_label(ui, pal, n, k, false);
                    ui.end_row();
                    if open {
                        for (mob, n, k, z) in &r.mobs {
                            ui.label("");
                            ui.horizontal(|ui| {
                                ui.add_space(18.0);
                                self.ent(ui, mob, sources::Ent::Npc, RichText::new(mob).color(pal.orange));
                            });
                            ui.label(RichText::new(n.to_string()).small());
                            if z.is_empty() {
                                ui.label("");
                            } else {
                                self.ent(ui, z, sources::Ent::Zone, RichText::new(z).small().color(pal.weak));
                            }
                            ui.horizontal(|ui| {
                                Self::rate_label(ui, pal, *n, *k, true);
                                ui.label(RichText::new(format!("{k} kills · {}", dropstats::confidence(*n, *k))).small().color(pal.weak));
                            });
                            ui.label("");
                            ui.end_row();
                        }
                    }
                }
            });
        });
    }

    pub(crate) fn drops_by_mob(&mut self, ui: &mut egui::Ui, pal: &Palette, needle: &str, qkeys: &HashSet<String>, mob_ok: &dyn Fn(&dropstats::MobStat) -> bool) {
        let mut mobs: Vec<dropstats::MobStat> = self
            .drops
            .mobs
            .values()
            .filter(|m| mob_ok(m))
            .filter(|m| needle.is_empty() || m.name.to_lowercase().contains(needle) || m.zones.keys().any(|z| z.to_lowercase().contains(needle)) || m.drops.keys().any(|i| i.to_lowercase().contains(needle)))
            .cloned()
            .collect();
        mobs.sort_by(|a, b| b.kills.cmp(&a.kills).then(a.name.cmp(&b.name)));
        ui.label(RichText::new(format!("{} mobs, most killed first", mobs.len())).small().color(pal.weak));
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            for (n, m) in mobs.iter().take(100).enumerate() {
                let fill = if n % 2 == 0 { ui.visuals().faint_bg_color } else { Color32::TRANSPARENT };
                egui::Frame::none().fill(fill).inner_margin(egui::Margin::symmetric(6.0, 4.0)).rounding(4.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        self.ent(ui, &m.name, sources::Ent::Npc, RichText::new(&m.name).strong().color(pal.orange));
                        ui.label(RichText::new(format!("{} kill{}", m.kills, if m.kills == 1 { "" } else { "s" })).strong());
                        let mut zs: Vec<(&String, &u32)> = m.zones.iter().collect();
                        zs.sort_by(|a, b| b.1.cmp(a.1));
                        for (z, k) in zs.iter().take(4) {
                            ui.label(RichText::new("·").color(pal.weak));
                            self.ent(ui, z, sources::Ent::Zone, RichText::new(z.as_str()).small().color(pal.teal));
                            if zs.len() > 1 {
                                ui.label(RichText::new(format!("×{k}")).small().color(pal.weak));
                            }
                        }
                    });
                    let mut d: Vec<(&String, &u32)> = m.drops.iter().filter(|(i, _)| self.drop_item_ok(i, qkeys)).collect();
                    d.sort_by(|a, b| b.1.cmp(a.1));
                    let key = format!("mob:{}", m.name.to_lowercase());
                    let open = self.drops_open.contains(&key);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(14.0);
                        if d.is_empty() {
                            ui.label(RichText::new("nothing you looted (with these filters)").small().color(pal.weak));
                        }
                        for (i, n) in d.iter().take(if open { 200 } else { 10 }) {
                            self.ent(ui, i, sources::Ent::Item, RichText::new(i.as_str()).small().color(pal.item));
                            Self::rate_label(ui, pal, **n, m.kills, true);
                            ui.add_space(8.0);
                        }
                        if d.len() > 10 && ui.small_button(if open { "less".to_string() } else { format!("+{} more", d.len() - 10) }).clicked() {
                            if !self.drops_open.remove(&key) {
                                self.drops_open.insert(key.clone());
                            }
                        }
                    });
                });
            }
        });
    }

    pub(crate) fn drops_by_zone(&mut self, ui: &mut egui::Ui, pal: &Palette, needle: &str, qkeys: &HashSet<String>) {
        struct Z {
            kills: u32,
            mobs: Vec<(String, u32)>,
            items: BTreeMap<String, u32>,
        }
        let mut zones: BTreeMap<String, Z> = BTreeMap::new();
        for m in self.drops.mobs.values() {
            let total: u32 = m.zones.values().sum();
            for (z, k) in &m.zones {
                let e = zones.entry(z.clone()).or_insert(Z { kills: 0, mobs: Vec::new(), items: BTreeMap::new() });
                e.kills += k;
                e.mobs.push((m.name.clone(), *k));
                // split the mob's drops over its zones by kills there
                for (i, n) in &m.drops {
                    if !self.drop_item_ok(i, qkeys) {
                        continue;
                    }
                    let share = if total == 0 { *n } else { ((*n as f32) * (*k as f32) / total as f32).round() as u32 };
                    if share > 0 {
                        *e.items.entry(i.clone()).or_insert(0) += share;
                    }
                }
            }
        }
        let mut v: Vec<(String, Z)> = zones.into_iter().filter(|(z, d)| needle.is_empty() || z.to_lowercase().contains(needle) || d.items.keys().any(|i| i.to_lowercase().contains(needle))).collect();
        v.sort_by(|a, b| b.1.kills.cmp(&a.1.kills));
        if v.is_empty() {
            ui.label(RichText::new("No zones yet - click '⟳ Rebuild from my logs' so the app learns where each kill was.").color(pal.weak));
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            for (n, (z, d)) in v.iter_mut().enumerate() {
                let fill = if n % 2 == 0 { ui.visuals().faint_bg_color } else { Color32::TRANSPARENT };
                egui::Frame::none().fill(fill).inner_margin(egui::Margin::symmetric(6.0, 5.0)).rounding(4.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        self.ent(ui, z, sources::Ent::Zone, RichText::new(z.as_str()).strong().size(15.0).color(pal.teal));
                        ui.label(RichText::new(format!("{} kills", d.kills)).strong());
                        if ui.small_button("only this zone").on_hover_text("Show this zone's items in the 'By item' view").clicked() {
                            self.drops_zone = z.clone();
                            self.drops_view = 0;
                        }
                    });
                    d.mobs.sort_by(|a, b| b.1.cmp(&a.1));
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(14.0);
                        ui.label(RichText::new("Killed:").small().color(pal.weak));
                        for (m, k) in d.mobs.iter().take(8) {
                            self.ent(ui, m, sources::Ent::Npc, RichText::new(m).small().color(pal.orange));
                            ui.label(RichText::new(format!("×{k}")).small().color(pal.weak));
                        }
                        if d.mobs.len() > 8 {
                            ui.label(RichText::new(format!("+{} more", d.mobs.len() - 8)).small().color(pal.weak));
                        }
                    });
                    let mut it: Vec<(&String, &u32)> = d.items.iter().collect();
                    it.sort_by(|a, b| b.1.cmp(a.1));
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(14.0);
                        ui.label(RichText::new("Dropped most:").small().color(pal.weak));
                        for (i, n) in it.iter().take(10) {
                            self.ent(ui, i, sources::Ent::Item, RichText::new(i.as_str()).small().color(pal.item));
                            ui.label(RichText::new(format!("×{n}")).small().color(pal.weak));
                        }
                    });
                });
            }
        });
    }
}
