//! Where a location comes from, and opening anything in any source.
//!
//! Every waypoint is cross-checked against TAKP (classic spawn points) when it can be:
//! EQL wiki wins; TAKP backs it up or fills the gap; when they disagree you're told.

use super::*;

/// Further apart than this (in /loc units) and two sources "disagree".
pub const AGREE_DIST: f32 = 200.0;

#[derive(Clone, Debug)]
pub struct WayPick {
    pub label: String,
    pub coords: String,
    /// the sources behind `coords` ("EQL wiki", "TAKP", "ZAM", "checklist", "quest text")
    pub srcs: Vec<&'static str>,
    /// 0 = EQL wiki or two sources agree, 1 = TAKP only, 2 = a guess only
    pub level: u8,
    /// set when the sources disagree: what the other one says
    pub conflict: Option<String>,
    pub other: Option<String>,
    /// more TAKP spawn points (mobs with several spawns)
    pub alts: Vec<String>,
}

pub fn xy(coords: &str) -> Option<(f32, f32)> {
    let v: Vec<f32> = coords.split(|c| c == ',' || c == ' ').filter(|s| !s.trim().is_empty()).filter_map(|s| s.trim().trim_start_matches('+').parse().ok()).collect();
    (v.len() >= 2).then(|| (v[0], v[1]))
}

fn fmt_pt(p: &[f32; 3]) -> String {
    format!("{:.0}, {:.0}, {:.0}", p[0], p[1], p[2])
}

pub fn src_icon(s: &str) -> &'static str {
    match s {
        "EQL wiki" => "📖",
        "TAKP" => "⚒",
        "ZAM" => "🌀",
        "checklist" => "☑",
        "you" => "👤",
        _ => "📜",
    }
}

impl App {
    /// Best location for `name` in `zone`, from the step's own waypoint (if any) and TAKP.
    pub(crate) fn best_way(&self, name: &str, zone: Option<&str>, given: Option<&(String, String, String)>, note: Option<&str>) -> Option<WayPick> {
        // a spot you saved yourself beats every source
        if !name.trim().is_empty() {
            if let Some((z, c)) = self.settings.my_spots.get(&sources::key(name)) {
                if zone.map(|zz| game::same_zone(zz, z)).unwrap_or(true) {
                    return Some(WayPick { label: name.to_string(), coords: c.clone(), srcs: vec!["you"], level: 0, conflict: None, other: None, alts: vec![] });
                }
            }
        }
        let sp = if name.trim().is_empty() { None } else { self.qdata.spawn_of(name, zone).filter(|s| !s.points.is_empty()) };
        let given_src: Option<&'static str> = given.map(|g| match g.2.as_str() {
            "known" => "EQL wiki",
            "takp" => "TAKP",
            _ => {
                let n = note.unwrap_or("").to_lowercase();
                if n.contains("allakhazam") {
                    "ZAM"
                } else if n.contains("checklist") {
                    "checklist"
                } else {
                    "quest text"
                }
            }
        });
        // nearest TAKP spawn to a point
        let nearest = |c: &str| -> Option<(f32, [f32; 3])> {
            let (y, x) = xy(c)?;
            sp.and_then(|s| s.points.iter().map(|p| (((p[0] - y).powi(2) + (p[1] - x).powi(2)).sqrt(), *p)).min_by(|a, b| a.0.total_cmp(&b.0)))
        };
        let alts = |skip: Option<[f32; 3]>| -> Vec<String> { sp.map(|s| s.points.iter().filter(|p| Some(**p) != skip).take(8).map(fmt_pt).collect()).unwrap_or_default() };
        match (given, given_src) {
            (Some(g), Some(src)) if src != "TAKP" => {
                let mut pick = WayPick { label: g.0.clone(), coords: g.1.clone(), srcs: vec![src], level: if src == "EQL wiki" { 0 } else { 2 }, conflict: None, other: None, alts: vec![] };
                if let Some((d, p)) = nearest(&g.1) {
                    if d <= AGREE_DIST {
                        pick.srcs.push("TAKP");
                        pick.level = 0;
                        pick.alts = alts(Some(p));
                    } else if src == "EQL wiki" {
                        pick.conflict = Some(format!(
                            "TAKP (classic EverQuest) puts {name} at /way {} - {:.0} away. EQL rebuilt some zones (Cabilis, for one), so the EQL wiki spot is used.",
                            fmt_pt(&p),
                            d
                        ));
                        pick.other = Some(fmt_pt(&p));
                    } else {
                        // a guess vs a real spawn point: trust the spawn point, mention the guess
                        pick.conflict = Some(format!("The {src} guess was /way {} - TAKP's spawn point is {:.0} away, so TAKP is used.", g.1, d));
                        pick.other = Some(g.1.clone());
                        pick.coords = fmt_pt(&p);
                        pick.srcs = vec!["TAKP"];
                        pick.level = 1;
                        pick.alts = alts(Some(p));
                    }
                }
                Some(pick)
            }
            _ => {
                if let Some(s) = sp {
                    let p = s.points[0];
                    let label = given.map(|g| g.0.clone()).unwrap_or_else(|| name.to_string());
                    return Some(WayPick { label, coords: fmt_pt(&p), srcs: vec!["TAKP"], level: 1, conflict: None, other: None, alts: alts(Some(p)) });
                }
                given.map(|g| WayPick { label: g.0.clone(), coords: g.1.clone(), srcs: vec![given_src.unwrap_or("TAKP")], level: 1, conflict: None, other: None, alts: vec![] })
            }
        }
    }

    pub(crate) fn quest_index(&self, name_or_id: &str) -> Option<usize> {
        let n = name_or_id.split(" · ").next().unwrap_or(name_or_id).trim();
        self.qdata.quests.iter().position(|q| q.id == n || q.name.eq_ignore_ascii_case(n))
    }

    /// A quest name you can click: open it here, or in any of the five sources. Returns the quest to open in the app.
    pub(crate) fn quest_link(&self, ui: &mut egui::Ui, pal: &Palette, name_or_id: &str, text: RichText) -> Option<usize> {
        let Some(qi) = self.quest_index(name_or_id) else {
            ui.label(text);
            return None;
        };
        let open = quest_menu(ui, pal, &self.qdata.quests[qi], text);
        if open {
            self.jump_q.set(Some(qi));
            ui.ctx().request_repaint();
        }
        open.then_some(qi)
    }
}

/// The wiki page title behind a quest (e.g. "Necromancer Epic Quest") - the best name to look up elsewhere.
pub fn quest_page(q: &quests::Quest) -> String {
    q.url
        .rsplit('/')
        .next()
        .map(|t| urlencoding::decode(t).map(|s| s.to_string()).unwrap_or_else(|_| t.to_string()).replace('_', " "))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| q.name.clone())
}

/// Menu on a quest name. True when "Open in this app" was picked.
pub fn quest_menu(ui: &mut egui::Ui, pal: &Palette, q: &quests::Quest, text: RichText) -> bool {
    let page = quest_page(q);
    let mut known = vec![(format!("{page} (eqlwiki)"), q.url.clone())];
    if let Some(z) = &q.zam {
        known.push((format!("{page} (Allakhazam)"), z.clone()));
    }
    if let Some(u) = sources::eqp_quest(&q.id) {
        known.push((format!("{page} (EQProgression)"), u));
    }
    let mut open_here = false;
    let body = |ui: &mut egui::Ui, open_here: &mut bool| {
        ui.label(RichText::new(&q.name).strong());
        if crate::heraldry::button(ui, RichText::new("📜  Open in this app").strong()).clicked() {
            *open_here = true;
            ui.close_menu();
        }
        if crate::heraldry::Icon::Copy.button(ui, "Copy name").clicked() {
            ui.ctx().copy_text(q.name.clone());
            ui.close_menu();
        }
        ui.separator();
        for src in sources::SOURCES.iter() {
            let (url, exact) = sources::url_for(src, &page, sources::Ent::Quest, &known);
            if sources::site_button(ui, src, exact, "search / guess", pal.weak).on_hover_text(format!("{}\n{url}", src.site)).clicked() {
                let _ = open::that(&url);
                ui.close_menu();
            }
        }
    };
    let r = egui::menu::menu_custom_button(ui, egui::Button::new(text).frame(false), |ui| body(ui, &mut open_here)).response;
    r.context_menu(|ui| body(ui, &mut open_here));
    r.on_hover_text("Click or right-click: open this quest here or in EQL Wiki, ZAM, P99, TAKP or EQProgression");
    open_here
}

/// One tiny button per source - bright when we know the exact page, dim when it's a search.
pub fn source_icons(ui: &mut egui::Ui, pal: &Palette, name: &str, kind: sources::Ent, known: &[(String, String)]) {
    ui.spacing_mut().item_spacing.x = 2.0;
    for src in sources::SOURCES.iter() {
        let (url, exact) = sources::url_for(src, name, kind, known);
        let _ = pal;
        let b = egui::Button::image(sources::site_image(ui.ctx(), src, 14.0, exact)).frame(exact).min_size(egui::vec2(20.0, 18.0));
        if ui.add(b).on_hover_text(format!("{name} on {}{}\n{url}", src.label, if exact { "" } else { " (search)" })).clicked() {
            let _ = open::that(&url);
        }
    }
    ui.spacing_mut().item_spacing.x = 6.0;
}

/// "📍 label: /way ..." with where it came from, and a warning when the sources disagree.
pub fn way_pick_ui(ui: &mut egui::Ui, pal: &Palette, pick: &WayPick, copied: &mut Option<String>) {
    let col = match pick.level {
        0 => pal.good,
        1 => pal.amber,
        _ => pal.warn,
    };
    let cmd = format!("/way {}", pick.coords);
    let mut tip = format!("Click to copy, then paste in game.\nFrom: {}", pick.srcs.join(" + "));
    if pick.srcs.len() > 1 {
        tip.push_str(" - they agree");
    } else if pick.srcs == ["TAKP"] {
        tip.push_str(" (classic EverQuest spawn point - EQL may have moved it)");
    }
    if !pick.alts.is_empty() {
        tip.push_str("\nOther TAKP spawn points:");
        for a in &pick.alts {
            tip.push_str(&format!("\n  /way {a}"));
        }
    }
    if crate::heraldry::small_button(ui, RichText::new(format!("📍 {}: {cmd}", pick.label)).color(col)).on_hover_text(tip).clicked() {
        *copied = Some(cmd);
    }
    sources::source_badges(ui, &pick.srcs, 12.0, src_icon);
    let words = if pick.srcs.len() > 1 { "agree" } else { pick.srcs[0] };
    ui.label(RichText::new(words).small().color(if pick.srcs.len() > 1 { pal.good } else { pal.weak }));
    if let Some(c) = &pick.conflict {
        let r = ui.add(egui::Button::new(RichText::new("⚠ sources disagree").small().strong().color(pal.amber)).frame(false)).on_hover_text(format!("{c}\nClick to copy the other location."));
        if r.clicked() {
            if let Some(o) = &pick.other {
                *copied = Some(format!("/way {o}"));
            }
        }
    }
}
