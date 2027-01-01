//! Trip planner: pick quests -> one errand list grouped by zone (bank first), copyable for Discord / printable.

use super::*;

#[derive(Clone)]
#[allow(dead_code)]
pub struct TripLine {
    pub icon: &'static str,
    pub verb: &'static str,
    pub text: String,
    pub way: Option<String>,
    pub sure: String,
    pub quest: String,
    pub class: String,
    pub links: Vec<(String, String)>,
}

#[derive(Clone)]
pub struct TripZone {
    pub zone: String,
    pub level: u32,
    pub lines: Vec<TripLine>,
    /// zones you pass through to get here from the previous stop (empty = next door, or unknown)
    pub via: Vec<String>,
    /// zone lines from the previous stop (None = no known way)
    pub hops: Option<usize>,
}

/// Zone connections from the game's own map files ("to_Lake_of_Ill_Omen" labels): zone key -> neighbours.
pub fn read_zone_links(dir: &Path) -> HashMap<String, (String, Vec<String>)> {
    let mut g: HashMap<String, (String, Vec<String>)> = HashMap::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return g };
    let mut stems: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_lowercase();
        let Some(stem) = n.strip_suffix(".txt") else { continue };
        let base = stem.split('_').next().unwrap_or(stem).to_string();
        stems.entry(base).or_default().push(e.path());
    }
    let paren = regex::Regex::new(r"\s*\([^)]*\)").unwrap();
    for (short, files) in stems {
        let name = crate::maps::long_name(&short).map(|s| s.to_string()).unwrap_or_else(|| short.clone());
        let k = game::zone_key(&name);
        // labels usually live in the small layer files; read the big base map only when there are none
        let mut files = files;
        files.sort_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0));
        let mut found = false;
        for f in files {
            if found && f.file_name().map(|n| !n.to_string_lossy().contains('_')).unwrap_or(false) {
                break;
            }
            let Ok(t) = std::fs::read_to_string(&f) else { continue };
            for line in t.lines().filter(|l| l.starts_with('P')) {
                let Some(label) = line.splitn(8, ',').nth(7) else { continue };
                let l = label.trim().replace('_', " ");
                let Some(to) = l.strip_prefix("to ").or_else(|| l.strip_prefix("To ")) else { continue };
                let to = paren.replace_all(to, "").trim().to_string();
                let tk = game::zone_key(&to);
                if tk.is_empty() || tk == k {
                    continue;
                }
                found = true;
                let e = g.entry(k.clone()).or_insert_with(|| (name.clone(), vec![]));
                if !e.1.contains(&tk) {
                    e.1.push(tk.clone());
                }
                let back = g.entry(tk.clone()).or_insert_with(|| (to.clone(), vec![]));
                if !back.1.contains(&k) {
                    back.1.push(k.clone());
                }
            }
        }
    }
    g
}

/// Shortest path (zone keys) from a to b.
pub(crate) fn path(g: &HashMap<String, (String, Vec<String>)>, a: &str, b: &str) -> Option<Vec<String>> {
    if a == b {
        return Some(vec![a.to_string()]);
    }
    let mut prev: HashMap<String, String> = HashMap::new();
    let mut q = std::collections::VecDeque::from([a.to_string()]);
    let mut seen: HashSet<String> = HashSet::from([a.to_string()]);
    while let Some(x) = q.pop_front() {
        for y in g.get(&x).map(|e| e.1.clone()).unwrap_or_default() {
            if seen.insert(y.clone()) {
                prev.insert(y.clone(), x.clone());
                if y == b {
                    let mut p = vec![y.clone()];
                    let mut c = y;
                    while let Some(px) = prev.get(&c) {
                        p.push(px.clone());
                        c = px.clone();
                    }
                    p.reverse();
                    return Some(p);
                }
                q.push_back(y);
            }
        }
    }
    None
}

fn way_txt(w: &Option<(String, String, String)>) -> (Option<String>, String) {
    match w {
        Some((_, c, k)) => (Some(format!("/way {c}")), k.clone()),
        None => (None, String::new()),
    }
}

impl App {
    pub(crate) fn trip_plan(&self) -> (Vec<TripLine>, Vec<TripZone>) {
        let mut bank: Vec<TripLine> = Vec::new();
        let mut zones: Vec<TripZone> = Vec::new();
        let put = |zones: &mut Vec<TripZone>, zone: &str, line: TripLine| {
            let z = game::clean_zone(zone);
            match zones.iter_mut().find(|t| game::same_zone(&t.zone, &z)) {
                Some(t) => {
                    if !t.lines.iter().any(|l| l.text == line.text && l.verb == line.verb) {
                        t.lines.push(line)
                    }
                }
                None => zones.push(TripZone { zone: z.clone(), level: self.qdata.zone(&z).and_then(|i| i.min).unwrap_or(99), lines: vec![line], via: vec![], hops: None }),
            }
        };
        for id in &self.settings.trip {
            let Some(q) = self.qdata.quests.iter().find(|q| &q.id == id) else { continue };
            let first = self.next_step(q).map(|(si, _)| si);
            let Some(first) = first else { continue };
            let last = if self.settings.trip_next_only { first } else { q.stages.len() - 1 };
            for si in first..=last {
                let s = &q.stages[si];
                for f in self.stage_fetches(q, si) {
                    bank.push(TripLine {
                        icon: "🏦",
                        verb: "TAKE OUT",
                        text: format!("{}  (from {})", f.item, f.from.join(", ")),
                        way: None,
                        sure: String::new(),
                        quest: q.name.clone(),
                        class: q.class.clone(),
                        links: vec![],
                    });
                }
                let started = (0..s.steps.len()).any(|ti| self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)));
                for (ti, st) in s.steps.iter().enumerate() {
                    if self.cl_progress.is_done(&quests::step_id(&q.id, si, ti)) || (started && st.kind == "talk") {
                        continue;
                    }
                    let qn = format!("{} · {}", q.name, s.name);
                    let mk = |icon: &'static str, verb: &'static str, text: String, way: (Option<String>, String)| TripLine {
                        icon,
                        verb,
                        text,
                        way: way.0,
                        sure: way.1,
                        quest: qn.clone(),
                        class: q.class.clone(),
                        links: st.links.clone(),
                    };
                    match st.kind.as_str() {
                        "talk" | "turnin" => {
                            let (icon, verb) = if st.kind == "talk" { ("💬", "TALK") } else { ("🎁", "HAND IN") };
                            let who = st.npc.clone().unwrap_or_else(|| st.text.clone());
                            let text = if st.kind == "turnin" { format!("{who} - {}", st.text.replace('→', "->")) } else { who };
                            put(&mut zones, st.zone.as_deref().unwrap_or("Anywhere / unknown"), mk(icon, verb, text, way_txt(&st.way)));
                        }
                        _ => {
                            let item = st.item.clone().unwrap_or_else(|| st.text.clone());
                            let n = st.count.filter(|c| *c > 1).map(|c| format!(" ×{c}")).unwrap_or_default();
                            if st.item.is_some() && self.holding(&item) >= st.count.unwrap_or(1).max(1) {
                                continue; // already in your bags
                            }
                            let kills = st.kill_list();
                            let mut placed = false;
                            for h in &st.how {
                                let z = h.zone.clone().or_else(|| st.zone.clone()).unwrap_or_else(|| "Anywhere / unknown".into());
                                let (icon, _) = icons::how(&h.how);
                                let verb = match h.how.as_str() {
                                    "kill" => "KILL",
                                    "buy" => "BUY",
                                    "forage" => "FORAGE",
                                    "ground" => "PICK UP",
                                    "craft" => "CRAFT",
                                    "quest" => "QUEST",
                                    _ => "GET",
                                };
                                let text = if h.how == "kill" {
                                    let mobs: Vec<String> = if h.mobs.is_empty() { kills.iter().map(|k| k.0.clone()).collect() } else { h.mobs.clone() };
                                    if mobs.is_empty() { format!("something for {item}{n}") } else { format!("{} -> {item}{n}", mobs.iter().take(4).cloned().collect::<Vec<_>>().join(" / ")) }
                                } else if h.how == "buy" {
                                    format!("{item}{n}{}", h.npc.as_ref().map(|v| format!(" from {v}")).unwrap_or_default())
                                } else {
                                    format!("{item}{n}")
                                };
                                let mut way = way_txt(&h.way);
                                if way.0.is_none() && h.how == "kill" {
                                    if let Some(sp) = h.mobs.first().and_then(|m| self.qdata.spawn_of(m, Some(&z))) {
                                        if let Some(p) = sp.points.first() {
                                            way = (Some(format!("/way {:.0}, {:.0}, {:.0}", p[0], p[1], p[2])), "takp".into());
                                        }
                                    }
                                }
                                if way.0.is_none() {
                                    way = way_txt(&st.way);
                                }
                                put(&mut zones, &z, mk(icon, verb, text, way));
                                placed = true;
                                break; // the first (best) way is enough for a trip list
                            }
                            if !placed {
                                if !kills.is_empty() {
                                    let (m, z) = &kills[0];
                                    let way = self
                                        .qdata
                                        .spawn_of(m, z.as_deref())
                                        .and_then(|sp| sp.points.first().map(|p| (Some(format!("/way {:.0}, {:.0}, {:.0}", p[0], p[1], p[2])), "takp".to_string())))
                                        .unwrap_or_else(|| way_txt(&st.way));
                                    let names = kills.iter().take(4).map(|k| k.0.clone()).collect::<Vec<_>>().join(" / ");
                                    let text = if st.item.is_some() { format!("{names} -> {item}{n}") } else { names };
                                    put(&mut zones, z.as_deref().or(st.zone.as_deref()).unwrap_or("Anywhere / unknown"), mk("⚔", "KILL", text, way));
                                } else {
                                    put(&mut zones, st.zone.as_deref().unwrap_or("Anywhere / unknown"), mk("📦", "GET", format!("{item}{n}"), way_txt(&st.way)));
                                }
                            }
                        }
                    }
                }
            }
        }
        // where you are first, unknown last, the rest by zone level
        let here = self.current_zone.clone();
        zones.sort_by_key(|z| {
            let h = here.as_deref().map(|c| game::same_zone(c, &z.zone)).unwrap_or(false);
            (!h, z.zone.starts_with("Anywhere"), z.level, z.zone.clone())
        });
        if self.settings.trip_by_travel {
            zones = self.order_by_travel(zones);
        }
        (bank, zones)
    }

    pub(crate) fn zone_graph(&self) -> std::cell::Ref<'_, HashMap<String, (String, Vec<String>)>> {
        if self.zone_links.borrow().is_none() {
            let g = game::find_eq_dir(&self.settings.eq_dir).map(|d| read_zone_links(&d.join("maps"))).unwrap_or_default();
            *self.zone_links.borrow_mut() = Some(g);
        }
        std::cell::Ref::map(self.zone_links.borrow(), |o| o.as_ref().unwrap())
    }

    /// Nearest stop next (fewest zone lines, from the zone map files). Stops that are only hand-ins wait
    /// until everything is gathered; "anywhere" stays last.
    fn order_by_travel(&self, zones: Vec<TripZone>) -> Vec<TripZone> {
        let g = self.zone_graph();
        if g.is_empty() {
            return zones;
        }
        let start = self.current_zone.clone().unwrap_or_else(|| "Cabilis".into());
        let mut at = game::zone_key(&start);
        let (anywhere, mut rest): (Vec<TripZone>, Vec<TripZone>) = zones.into_iter().partition(|z| z.zone.starts_with("Anywhere"));
        let handin_only = |z: &TripZone| z.lines.iter().all(|l| l.verb == "HAND IN" || l.verb == "TALK");
        let mut out: Vec<TripZone> = Vec::new();
        while !rest.is_empty() {
            let gathering_left = rest.iter().any(|z| !handin_only(z));
            let mut best: Option<(usize, usize, Option<Vec<String>>)> = None;
            for (i, z) in rest.iter().enumerate() {
                if gathering_left && handin_only(z) {
                    continue;
                }
                let p = path(&g, &at, &game::zone_key(&z.zone));
                let d = p.as_ref().map(|p| p.len() - 1).unwrap_or(999);
                if best.as_ref().map(|b| d < b.1).unwrap_or(true) {
                    best = Some((i, d, p));
                }
            }
            let Some((i, d, p)) = best else { break };
            let mut z = rest.remove(i);
            z.hops = (d < 999).then_some(d);
            z.via = p.map(|p| if p.len() > 2 { p[1..p.len() - 1].iter().map(|k| g.get(k).map(|e| e.0.clone()).unwrap_or_else(|| k.clone())).collect() } else { vec![] }).unwrap_or_default();
            at = game::zone_key(&z.zone);
            out.push(z);
        }
        out.extend(rest);
        out.extend(anywhere);
        out
    }

    pub(crate) fn trip_text(&self, discord: bool) -> String {
        let (bank, zones) = self.trip_plan();
        let mut s = String::new();
        let b = |t: &str| if discord { format!("**{t}**") } else { t.to_uppercase() };
        s.push_str(&if discord { "## EQL trip plan\n".to_string() } else { "EQL TRIP PLAN\n=============\n".to_string() });
        let qs: Vec<String> = self.settings.trip.iter().filter_map(|id| self.qdata.quests.iter().find(|q| &q.id == id).map(|q| q.name.clone())).collect();
        s.push_str(&format!("Quests: {}\n\n", qs.join(", ")));
        if !bank.is_empty() {
            s.push_str(&format!("{}\n", b("Before you leave - bank / hoard / depot")));
            for l in &bank {
                s.push_str(&format!("- [ ] {} {}  ({})\n", l.verb, l.text, l.quest));
            }
            s.push('\n');
        }
        for z in &zones {
            let via = if z.via.is_empty() { String::new() } else { format!("  (via {})", z.via.join(" -> ")) };
            s.push_str(&format!("{}{via}\n", b(&z.zone)));
            for l in &z.lines {
                let way = l.way.as_ref().map(|w| if discord { format!("  `{w}`") } else { format!("  {w}") }).unwrap_or_default();
                s.push_str(&format!("- [ ] {} {}{}  ({})\n", l.verb, l.text, way, l.quest));
            }
            s.push('\n');
        }
        if discord && s.len() > 1900 {
            s.push_str("(long list - Discord may split it)\n");
        }
        s
    }

    pub(crate) fn ui_trip(&mut self, ui: &mut egui::Ui, pal: Palette) {
        let night = self.settings.night_mode;
        let mut copied: Option<String> = None;
        let mut changed = false;
        let h = ui.available_height();
        ui.horizontal_top(|ui| {
            // ---------- quest picker
            ui.vertical(|ui| {
                ui.set_width(270.0);
                ui.label(RichText::new("Pick quests for this trip").strong());
                ui.horizontal(|ui| {
                    if crate::heraldry::small_button(ui, "★ tracked").on_hover_text("Use your starred quests").clicked() {
                        self.settings.trip = self.settings.tracked.clone();
                        changed = true;
                    }
                    if ui.small_button("in progress").clicked() {
                        self.settings.trip = self.qdata.quests.iter().filter(|q| {
                            let (d, t) = self.qdata.counts(q, &self.cl_progress);
                            d > 0 && d < t
                        }).map(|q| q.id.clone()).collect();
                        changed = true;
                    }
                    if ui.small_button("✖ Clear").clicked() {
                        self.settings.trip.clear();
                        changed = true;
                    }
                });
                if ui.checkbox(&mut self.settings.trip_next_only, "only the next stage of each quest").changed() {
                    changed = true;
                }
                if ui.checkbox(&mut self.settings.trip_by_travel, "order by travel (nearest zone next)").on_hover_text("Uses the zone lines in your maps folder. Hand-ins wait until everything is gathered.").changed() {
                    changed = true;
                }
                ui.separator();
                egui::ScrollArea::vertical().id_salt("trip_q").max_height(h - 90.0).show(ui, |ui| {
                    let mut order: Vec<usize> = (0..self.qdata.quests.len()).collect();
                    order.sort_by_key(|i| {
                        let q = &self.qdata.quests[*i];
                        let (d, t) = self.qdata.counts(q, &self.cl_progress);
                        (!self.is_tracked(&q.id), !(d > 0 && d < t), t > 0 && d >= t, q.name.clone())
                    });
                    for i in order {
                        let q = &self.qdata.quests[i];
                        let (d, t) = self.qdata.counts(q, &self.cl_progress);
                        let mut on = self.settings.trip.contains(&q.id);
                        let star = if self.is_tracked(&q.id) { "★ " } else { "" };
                        let txt = RichText::new(format!("{star}{} {}  {d}/{t}", icons::class(&q.class), q.name)).color(if t > 0 && d >= t { pal.weak } else { class_color(&q.class, &pal, night) });
                        if ui.checkbox(&mut on, txt).changed() {
                            if on {
                                self.settings.trip.push(q.id.clone());
                            } else {
                                self.settings.trip.retain(|x| x != &q.id);
                            }
                            changed = true;
                        }
                    }
                });
            });
            ui.separator();
            // ---------- the plan
            ui.vertical(|ui| {
                let (bank, zones) = self.trip_plan();
                ui.horizontal(|ui| {
                    crate::heraldry::label(ui, RichText::new("🚩 Trip plan").strong().size(17.0));
                    let n: usize = bank.len() + zones.iter().map(|z| z.lines.len()).sum::<usize>();
                    ui.label(RichText::new(format!("{n} errands in {} zone(s)", zones.len())).color(pal.weak));
                    if crate::heraldry::Icon::Copy.button(ui, "Copy for Discord").clicked() {
                        ui.ctx().copy_text(self.trip_text(true));
                        self.status = "Trip plan copied - paste it in Discord.".into();
                    }
                    if crate::heraldry::button(ui, "💾 Save & open (print)").on_hover_text("Saves eql_trip_plan.txt next to the program and opens it").clicked() {
                        let p = app_dir().join("eql_trip_plan.txt");
                        if std::fs::write(&p, self.trip_text(false)).is_ok() {
                            let _ = open::that(&p);
                        }
                    }
                });
                ui.separator();
                if self.settings.trip.is_empty() {
                    ui.label(RichText::new("Tick quests on the left (or press ★ tracked) to build a list of everything to do, zone by zone.").color(pal.weak));
                    return;
                }
                egui::ScrollArea::vertical().id_salt("trip_plan").auto_shrink([false, false]).max_height(h - 40.0).show(ui, |ui| {
                    if !bank.is_empty() {
                        egui::Frame::none().fill(pal.amber.linear_multiply(0.1)).rounding(6.0).inner_margin(egui::Margin::same(8.0)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("🏦 Before you leave - bank / Dragon's Hoard / Tradeskill Depot").strong().color(pal.amber));
                            for l in &bank {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(l.verb).small().strong().color(pal.amber));
                                    let ic = pal.item;
                                    self.linked_text(ui, &l.text, |s| RichText::new(s).color(ic), pal.teal);
                                    self.quest_link(ui, &pal, &l.quest, RichText::new(&l.quest).small().color(pal.weak));
                                });
                            }
                        });
                        ui.add_space(6.0);
                    }
                    for z in &zones {
                        let here = self.current_zone.as_deref().map(|c| game::same_zone(c, &z.zone)).unwrap_or(false);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(if here { format!("📍 {} (you are here)", z.zone) } else { format!("🗺 {}", z.zone) }).strong().size(15.0).color(if here { pal.reward } else { pal.teal }));
                            if z.level < 99 {
                                ui.label(RichText::new(format!("level {}+", z.level)).small().color(pal.weak));
                            }
                            match z.hops {
                                Some(0) => {}
                                Some(1) => {
                                    ui.label(RichText::new("next door").small().color(pal.good));
                                }
                                Some(h) => {
                                    ui.label(RichText::new(format!("{h} zones on, via {}", z.via.join(" -> "))).small().color(pal.weak));
                                }
                                None if self.settings.trip_by_travel && !z.zone.starts_with("Anywhere") => {
                                    ui.label(RichText::new("no zone-line route known (boat, port or teleport?)").small().color(pal.weak));
                                }
                                None => {}
                            }
                            if !z.zone.starts_with("Anywhere") && ui.small_button("map").clicked() {
                                self.map_zone = Some(z.zone.clone());
                                self.set_tab(Tab::Map);
                            }
                        });
                        for l in &z.lines {
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(14.0);
                                let col = match l.verb {
                                    "KILL" => pal.warn,
                                    "HAND IN" => pal.pink,
                                    "TALK" => pal.orange,
                                    "BUY" => pal.amber,
                                    _ => pal.item,
                                };
                                ui.label(RichText::new(format!("{} {}", l.icon, l.verb)).small().strong().color(col)).icon_tip(&format!("{} {}", l.icon, l.verb));
                                self.linked_text(ui, &l.text, |s: &str| RichText::new(s), pal.teal);
                                if let Some(w) = &l.way {
                                    let wc = match l.sure.as_str() {
                                        "known" => pal.good,
                                        "takp" => pal.amber,
                                        _ => pal.warn,
                                    };
                                    if crate::heraldry::small_button(ui, RichText::new(format!("📍 {w}")).color(wc)).on_hover_text("Click to copy").clicked() {
                                        copied = Some(w.clone());
                                    }
                                }
                                self.quest_link(ui, &pal, &l.quest, RichText::new(format!("{} {}", icons::class(&l.class), l.quest)).small().color(class_color(&l.class, &pal, night)));
                            });
                        }
                        ui.add_space(6.0);
                    }
                });
            });
        });
        if changed {
            self.save_settings();
        }
        if let Some(c) = copied {
            let ctx = ui.ctx().clone();
            self.copy_command(&ctx, &c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// cargo test zone_paths -- --ignored --nocapture   (needs the staged maps folder)
    #[test]
    #[ignore]
    fn zone_paths() {
        let g = read_zone_links(Path::new("/mnt/user-data/uploads/Everquest Legends/maps"));
        println!("{} zones linked", g.len());
        for (a, b) in [("Cabilis", "Dreadlands"), ("Cabilis", "Crypt of Dalnir"), ("Oasis of Marr", "Cabilis"), ("Cabilis", "Karnor's Castle"), ("The Field of Bone", "Kurn's Tower"), ("Lake of Ill Omen", "Chardok")] {
            let p = path(&g, &game::zone_key(a), &game::zone_key(b));
            println!("{a} -> {b}: {:?}", p.map(|p| p.iter().map(|k| g.get(k).map(|e| e.0.clone()).unwrap_or(k.clone())).collect::<Vec<_>>()));
        }
        println!("cabilis neighbours: {:?}", g.get("cabilis").map(|e| &e.1));
    }
}
