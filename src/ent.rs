//! Right-click anything: every item, NPC, mob, zone and quest name in the app opens the same menu -
//! copy the name, find it in this app, show it on the map, open the quest, or open it in any of the
//! five sources. Hovering shows a quick summary so you rarely need to leave the app at all.

use super::*;
use sources::Ent;

impl App {
    /// A name you can hover for a summary and right-click for every source.
    pub(crate) fn ent(&self, ui: &mut egui::Ui, name: &str, kind: Ent, rt: RichText) -> egui::Response {
        // every item link shows its icon (unless the icon was drawn just before it)
        if kind == Ent::Item {
            let k = name.trim().to_lowercase();
            let drawn = self.icons.just_drew.borrow_mut().take().map(|d| d == k).unwrap_or(false);
            if !drawn {
                let h = (ui.text_style_height(&egui::TextStyle::Body) + 2.0).clamp(14.0, 20.0);
                self.item_icon(ui, name, h);
                self.icons.just_drew.borrow_mut().take();
            }
        }
        let r = ui.add(egui::Label::new(rt).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
        self.ent_menu(r, name, kind, &[])
    }

    /// Give any widget (a label, an icon, a button) the hover summary and the right-click menu.
    pub(crate) fn ent_menu(&self, r: egui::Response, name: &str, kind: Ent, known: &[(String, String)]) -> egui::Response {
        let name = sources::clean_name(name);
        if name.is_empty() {
            return r;
        }
        let r = r.on_hover_ui(|ui| {
            ui.set_max_width(420.0);
            self.quick_info(ui, &name, kind);
            ui.label(RichText::new("Right-click: open in EQL Wiki, ZAM, P99, TAKP, EQProgression - or copy the name").small().italics().color(ui.visuals().weak_text_color()));
        });
        r.context_menu(|ui| self.ent_menu_body(ui, &name, kind, known));
        r
    }

    pub(crate) fn ent_menu_body(&self, ui: &mut egui::Ui, name: &str, kind: Ent, known: &[(String, String)]) {
        let pal = self.pal;
        let what = match kind {
            Ent::Item => "item",
            Ent::Npc => "NPC / mob",
            Ent::Quest => "quest",
            Ent::Zone => "zone",
        };
        ui.horizontal(|ui| {
            if kind == Ent::Item {
                self.item_icon(ui, name, 22.0);
            }
            ui.label(RichText::new(name).strong());
            ui.label(RichText::new(what).small().color(pal.weak));
        });
        ui.separator();
        if crate::heraldry::Icon::Copy.button(ui, "Copy name").clicked() {
            ui.ctx().copy_text(name.to_string());
            ui.close_menu();
        }
        if crate::heraldry::Icon::Search.button(ui, "Find everything about it in this app").clicked() {
            *self.ent_jump.borrow_mut() = Some(home::Jump::Search(name.to_string()));
            ui.close_menu();
        }
        match kind {
            Ent::Zone => {
                if crate::heraldry::Icon::Section(crate::Section::World).button(ui, "Show this zone's map").clicked() {
                    *self.ent_jump.borrow_mut() = Some(home::Jump::Zone(name.to_string()));
                    ui.close_menu();
                }
            }
            Ent::Item => {
                if crate::heraldry::Icon::Section(crate::Section::Items).button(ui, "Find it in my inventory").clicked() {
                    *self.ent_jump.borrow_mut() = Some(home::Jump::Item(name.to_string()));
                    ui.close_menu();
                }
            }
            Ent::Npc => {
                let tip = match &self.my_loc {
                    Some((z, y, x, _)) => format!("Uses your last /loc: {y:.0}, {x:.0} in {z}"),
                    None => "Type /loc in game next to them first".to_string(),
                };
                if crate::heraldry::Icon::Pin.button(ui, "I'm standing at it - save my /loc as its spot").on_hover_text(tip).clicked() {
                    *self.spot_save.borrow_mut() = Some(name.to_string());
                    ui.close_menu();
                }
                if self.settings.my_spots.contains_key(&sources::key(name)) {
                    crate::heraldry::label(ui, RichText::new("👤 using the spot you saved").small().color(pal.good));
                }
                if let Some(z) = self.qdata.spawn_of(name, None).and_then(|s| s.zone.clone()) {
                    if crate::heraldry::button(ui, format!("🗺  Map of {z}")).clicked() {
                        *self.ent_jump.borrow_mut() = Some(home::Jump::Zone(z));
                        ui.close_menu();
                    }
                }
            }
            Ent::Quest => {}
        }
        let qs = self.quests_mentioning(name, kind);
        if kind == Ent::Quest {
            if let Some(qi) = self.quest_index(name) {
                if crate::heraldry::button(ui, RichText::new("📜  Open this quest here").strong()).clicked() {
                    self.jump_q.set(Some(qi));
                    ui.close_menu();
                }
            }
        } else if !qs.is_empty() {
            ui.menu_button(format!("📜  Quests that use it ({})", qs.len()), |ui| {
                for (qi, why) in qs.iter().take(15) {
                    let q = &self.qdata.quests[*qi];
                    if ui.button(format!("{} {}  -  {why}", icons::class(&q.class), q.name)).clicked() {
                        self.jump_q.set(Some(*qi));
                        ui.close_menu();
                    }
                }
            });
        }
        ui.separator();
        ui.label(RichText::new("Open in...").small().strong());
        let mut known: Vec<(String, String)> = known.to_vec();
        if kind == Ent::Quest {
            if let Some(qi) = self.quest_index(name) {
                let q = &self.qdata.quests[qi];
                let page = sourcing::quest_page(q);
                known.push((format!("{name} (eqlwiki)"), q.url.clone()));
                known.push((format!("{page} (eqlwiki)"), q.url.clone()));
                if let Some(z) = &q.zam {
                    known.push((format!("{name} (Allakhazam)"), z.clone()));
                }
            }
        }
        if let Some(sp) = (kind == Ent::Npc).then(|| self.qdata.spawn_of(name, None)).flatten() {
            if !sp.url.is_empty() {
                known.push((format!("{name} (TAKP)"), sp.url.clone()));
            }
        }
        for src in sources::SOURCES.iter() {
            let (url, exact) = sources::url_for(src, name, kind, &known);
            if sources::site_button(ui, src, exact, "search", pal.weak).on_hover_text(format!("{}\n{url}", src.site)).clicked() {
                let _ = open::that(&url);
                ui.close_menu();
            }
        }
    }

    /// Quests whose steps name this item / NPC / zone: (quest index, what for).
    pub(crate) fn quests_mentioning(&self, name: &str, kind: Ent) -> Vec<(usize, String)> {
        let k = sources::key(name);
        let mut v: Vec<(usize, String)> = Vec::new();
        for (qi, q) in self.qdata.quests.iter().enumerate() {
            let mut why: Option<String> = None;
            'q: for s in &q.stages {
                if kind == Ent::Npc && s.giver.as_deref().map(|g| sources::key(g) == k).unwrap_or(false) {
                    why = Some(format!("gives \"{}\"", s.name));
                    break;
                }
                if kind == Ent::Item && s.reward.as_deref().map(|g| sources::key(g) == k).unwrap_or(false) {
                    why = Some(format!("reward of \"{}\"", s.name));
                    break;
                }
                for st in &s.steps {
                    let hit = match kind {
                        Ent::Item => st.item.as_deref().map(|i| sources::key(i) == k).unwrap_or(false),
                        Ent::Npc => st.npc.as_deref().map(|i| sources::key(i) == k).unwrap_or(false) || st.kill_list().iter().any(|(m, _)| sources::key(m) == k) || st.how.iter().any(|h| h.npc.as_deref().map(|n| sources::key(n) == k).unwrap_or(false)),
                        Ent::Zone => st.zones().iter().any(|z| game::same_zone(z, name)),
                        Ent::Quest => false,
                    };
                    if hit {
                        why = Some(match (kind, st.kind.as_str()) {
                            (Ent::Item, "turnin") => format!("handed in ({})", s.name),
                            (Ent::Item, _) => format!("needed in \"{}\"", s.name),
                            (Ent::Npc, "talk") => format!("talk to them ({})", s.name),
                            (Ent::Npc, "turnin") => format!("hand in to them ({})", s.name),
                            (Ent::Npc, _) => format!("kill / buy from ({})", s.name),
                            _ => s.name.clone(),
                        });
                        break 'q;
                    }
                }
            }
            if let Some(w) = why {
                v.push((qi, w));
            }
        }
        v
    }

    /// The hover summary: everything the app knows, in a few lines.
    pub(crate) fn quick_info(&self, ui: &mut egui::Ui, name: &str, kind: Ent) {
        let pal = self.pal;
        match kind {
            Ent::Item => {
                ui.horizontal(|ui| {
                    self.item_icon(ui, name, 36.0);
                    ui.label(RichText::new(name).strong().size(15.0).color(pal.item));
                });
                self.item_card(ui, name);
                let have = self.holding(name);
                ui.label(if have > 0 { RichText::new(format!("✔ You have {have}")).color(pal.good) } else { RichText::new("You don't have it (as of your last inventory scan)").color(pal.weak) });
                // where it comes from
                let mut shown = 0;
                for q in &self.qdata.quests {
                    for s in &q.stages {
                        for st in &s.steps {
                            if shown == 0 && st.item.as_deref().map(|i| sources::key(i) == sources::key(name)).unwrap_or(false) && !st.how.is_empty() {
                                for h in st.how.iter().take(3) {
                                    ui.label(RichText::new(format!("{}  {}", icons::how(&h.how).0, how_words(h))).color(pal.teal));
                                }
                                shown = 1;
                            }
                        }
                    }
                }
                if shown == 0 {
                    if let Some(Some(d)) = self.qdata.takp_drops.get(name) {
                        for (zone, mobs) in d.iter().take(3) {
                            crate::heraldry::label(ui, RichText::new(format!("⚔  Drops from {} in {zone} (TAKP, classic)", mobs.iter().take(3).cloned().collect::<Vec<_>>().join(", "))).color(pal.teal));
                        }
                    }
                }
                if let Some(w) = self.lf_warn(name) {
                    ui.label(RichText::new(w).small().strong().color(pal.warn));
                }
            }
            Ent::Npc => {
                crate::heraldry::label(ui, RichText::new(format!("👤 {name}")).strong().size(15.0));
                if let Some(sp) = self.qdata.spawn_of(name, None) {
                    if let Some(z) = &sp.zone {
                        ui.label(RichText::new(format!("Found in {z}")).color(pal.teal));
                    }
                    if let Some(p) = sp.points.first() {
                        ui.label(RichText::new(format!("/way {:.0}, {:.0}, {:.0}{}  (TAKP spawn point)", p[0], p[1], p[2], if sp.n > 1 { format!(" - 1 of {}", sp.n) } else { String::new() })).small().color(pal.amber));
                    }
                }
                let k = self.drops.kills_of(name);
                if k > 0 {
                    ui.label(RichText::new(format!("You've killed {k}")).small().color(pal.violet));
                }
            }
            Ent::Zone => {
                crate::heraldry::label(ui, RichText::new(format!("🗺 {name}")).strong().size(15.0).color(pal.teal));
                if let Some(zi) = self.qdata.zones.iter().find(|(z, _)| game::same_zone(z, name)).map(|x| x.1) {
                    if let (Some(a), Some(b)) = (zi.min, zi.max) {
                        let mine = self.chr.level.map(|l| if l + 5 < a { "  - too high for you yet" } else if l > b + 8 { "  - easy for you now" } else { "  - about right for you" }).unwrap_or("");
                        ui.label(format!("Levels {a}-{b}{mine}"));
                    }
                }
                if self.current_zone.as_deref().map(|c| game::same_zone(c, name)).unwrap_or(false) {
                    crate::heraldry::label(ui, RichText::new("📍 You are here").strong().color(pal.reward));
                }
            }
            Ent::Quest => {
                if let Some(qi) = self.quest_index(name) {
                    let q = &self.qdata.quests[qi];
                    ui.label(RichText::new(format!("{} {}", icons::class(&q.class), q.name)).strong().size(15.0));
                    let (d, t) = self.qdata.counts(q, &self.cl_progress);
                    ui.label(format!("{} · {d}/{t} steps done{}", q.class, q.min_level.map(|m| format!(" · level {m}+")).unwrap_or_default()));
                    if let Some(g) = &q.giver {
                        ui.label(RichText::new(format!("Starts with {g}")).small().color(pal.weak));
                    }
                }
            }
        }
        let qs = if kind == Ent::Quest { vec![] } else { self.quests_mentioning(name, kind) };
        if !qs.is_empty() {
            ui.label(RichText::new(format!("Used in {} quest(s):", qs.len())).small().strong());
            for (qi, why) in qs.iter().take(4) {
                ui.label(RichText::new(format!("   {} - {why}", self.qdata.quests[*qi].name)).small().color(pal.weak));
            }
        }
    }
}

impl App {
    /// The item's window from its EQL wiki page, styled like the game's. Looked up the first time it's shown.
    pub(crate) fn item_card(&self, ui: &mut egui::Ui, name: &str) {
        let pal = self.pal;
        let base = lookups::item_base(name);
        let key = base.to_lowercase();
        let Some(card) = self.lookups.cards.get(&key) else {
            if self.settings.offline {
                return;
            }
            if !wikisign::ready() {
                ui.label(RichText::new("Add a wiki username in Settings > Data & Updates to see item stats").small().color(pal.weak));
                return;
            }
            self.card_want.borrow_mut().push(base);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Getting the item's stats from the EQL wiki...").small().color(pal.weak));
            });
            return;
        };
        // the wiki gets corrected now and then: look again after a month
        if history::now_secs() - card.t > 30 * 86400 && !self.settings.offline {
            self.card_want.borrow_mut().push(base.clone());
        }
        if !card.found || card.lines.is_empty() {
            ui.label(RichText::new("No item stats on the EQL wiki").small().color(pal.weak));
            return;
        }
        egui::Frame::none()
            .fill(Color32::from_rgb(12, 12, 16))
            .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(92, 86, 74)))
            .rounding(4.0)
            .inner_margin(egui::Margin::symmetric(10.0, 8.0))
            .show(ui, |ui| {
                ui.set_max_width(340.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                for (i, l) in card.lines.iter().enumerate() {
                    let low = l.to_lowercase();
                    let col = if low.starts_with("effect:") || low.starts_with("focus") || low.starts_with("worn") {
                        Color32::from_rgb(120, 200, 235)
                    } else if i == 0 && !l.contains(':') {
                        Color32::from_rgb(230, 200, 120)
                    } else if low.starts_with("class:") || low.starts_with("race:") || low.starts_with("value:") || low.starts_with("size:") {
                        Color32::from_rgb(175, 175, 165)
                    } else {
                        Color32::from_rgb(235, 235, 225)
                    };
                    ui.label(RichText::new(l).size(13.0).color(col));
                }
            });
        if !base.eq_ignore_ascii_case(name.trim()) {
            ui.label(RichText::new("Stats of the base item - upgraded tiers are higher").small().color(pal.weak));
        }
        ui.label(RichText::new("From the EQL wiki").small().color(pal.weak));
    }
}

/// "kill a ratman guard in The Hole" - one way to get an item, in words.
pub fn how_words(h: &quests::How) -> String {
    let z = h.zone.as_deref().map(|z| format!(" in {z}")).unwrap_or_default();
    match h.how.as_str() {
        "kill" if !h.mobs.is_empty() => format!("Kill {}{z} and loot it", list_or(&h.mobs, 3)),
        "kill" => format!("Drops from mobs{z}"),
        "buy" => format!("Buy it from {}{z}", h.npc.as_deref().unwrap_or("a vendor")),
        "forage" => format!("Forage it{z} (Forage skill)"),
        "craft" => {
            let at = h.way.as_ref().map(|w| format!(" (/way {})", w.1)).unwrap_or_default();
            match h.detail.as_deref() {
                Some(d) if d.starts_with("combine") => format!("Make it: {d}{z}{at}"),
                Some(d) => format!("Make it with a combine: {d}{at}"),
                None => format!("Make it with a tradeskill combine{z}{at}"),
            }
        }
        "quest" => format!("Reward from another quest{}", h.detail.as_deref().map(|d| format!(": {d}")).unwrap_or_default()),
        "ground" => format!("Pick it up off the ground{z}"),
        other => format!("{other}{z}"),
    }
}

/// "A, B or C" (and "+N more")
pub fn list_or(v: &[String], max: usize) -> String {
    let names: Vec<String> = v.iter().map(|m| sources::clean_name(m)).filter(|m| !m.is_empty()).collect();
    let n = names.len().min(max);
    let mut s = match n {
        0 => String::new(),
        1 => names[0].clone(),
        _ => format!("{} or {}", names[..n - 1].join(", "), names[n - 1]),
    };
    if names.len() > max {
        s.push_str(&format!(" (or {} others)", names.len() - max));
    }
    s
}

impl App {
    /// Right-click on a step's text: a sub-menu for every item, NPC, mob and zone it names.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step_text_menu(&self, r: egui::Response, id: &str, text: &str, item: Option<&str>, zone: Option<&str>, kills: &[(String, Option<String>)], links: &[(String, String)]) {
        let mut names: Vec<(String, Ent)> = Vec::new();
        let mut add = |n: &str, k: Ent| {
            let c = sources::clean_name(n);
            if !c.is_empty() && !names.iter().any(|(x, _)| sources::key(x) == sources::key(&c)) {
                names.push((c, k));
            }
        };
        if let Some(i) = item {
            add(i, Ent::Item);
        }
        for (m, _) in kills {
            add(m, Ent::Npc);
        }
        for (l, _) in links {
            if let Some(i) = l.rfind(" (") {
                add(&l[..i], sources::guess_kind(&l[..i], links));
            }
        }
        if let Some(z) = zone {
            add(z, Ent::Zone);
        }
        let plain = self.plain_step(id);
        let tip = match &plain {
            Some(p) => format!("{p}\n\nRight-click: open any name in this step in the wiki or other sources"),
            None => "Right-click: open any name in this step in the wiki or other sources".to_string(),
        };
        let r = r.on_hover_text(tip);
        r.context_menu(|ui| {
            if crate::heraldry::Icon::Copy.button(ui, "Copy this step").clicked() {
                ui.ctx().copy_text(plain.clone().unwrap_or_else(|| text.to_string()));
                ui.close_menu();
            }
            if ui.button("✏  Fix this step (reword, hide, report a problem)").clicked() {
                self.open_correction(id, text);
                ui.close_menu();
            }
            ui.separator();
            for (n, k) in &names {
                let icon = match k {
                    Ent::Item => "🎁",
                    Ent::Npc => "👤",
                    Ent::Zone => "🗺",
                    Ent::Quest => "📜",
                };
                ui.menu_button(format!("{icon}  {n}"), |ui| self.ent_menu_body(ui, n, *k, links));
            }
        });
    }
}

fn ix_key(s: &str) -> String {
    let l = s.trim().to_lowercase().replace(['’', '`'], "'");
    let l = l.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != ')');
    let l = l.strip_prefix("a ").or_else(|| l.strip_prefix("an ")).or_else(|| l.strip_prefix("the ")).unwrap_or(l);
    l.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl App {
    fn name_index(&self) -> &HashMap<String, (String, Ent)> {
        self.name_ix.get_or_init(|| {
            let mut m: HashMap<String, (String, Ent)> = HashMap::new();
            let mut add = |n: &str, k: Ent| {
                let n = sources::clean_name(n);
                let key = ix_key(&n);
                if key.len() >= 4 && !key.contains("->") {
                    m.entry(key).or_insert((n, k));
                }
            };
            for z in self.qdata.zones.keys() {
                add(z, Ent::Zone);
            }
            for z in ["Firiona Vie", "Temple of Droga", "Cabilis"] {
                add(z, Ent::Zone);
            }
            for q in &self.qdata.quests {
                for s in &q.stages {
                    for st in &s.steps {
                        if let Some(n) = &st.npc {
                            add(n, Ent::Npc);
                        }
                        if let Some(i) = &st.item {
                            add(i, Ent::Item);
                        }
                        if let Some(z) = &st.zone {
                            add(z, Ent::Zone);
                        }
                        if let Some(r) = &st.reward {
                            add(r, Ent::Item);
                        }
                    }
                }
            }
            for sp in self.qdata.spawns.values() {
                add(&sp.name, Ent::Npc);
            }
            for i in self.qdata.item_ids.keys().chain(self.qdata.wiki_icons.keys()) {
                add(i, Ent::Item);
            }
            m
        })
    }

    /// Free text with every known item, NPC/mob and zone name in it clickable:
    /// left-click finds it in this app (zones open the map), right-click opens the sources.
    /// Returns true if the plain (non-name) text was clicked.
    pub(crate) fn linked_text(&self, ui: &mut egui::Ui, text: &str, style: impl Fn(&str) -> RichText, link: egui::Color32) -> bool {
        self.linked_text_r(ui, text, style, link).map(|r| r.clicked()).unwrap_or(false)
    }

    /// The same, inside a wrapping row of its own.
    pub(crate) fn linked_row(&self, ui: &mut egui::Ui, text: &str, style: impl Fn(&str) -> RichText) -> bool {
        let link = self.pal.teal;
        ui.horizontal_wrapped(|ui| self.linked_text(ui, text, style, link)).inner
    }

    /// linked_text, returning the plain parts' response (for a click or a right-click menu of its own).
    pub(crate) fn linked_text_r(&self, ui: &mut egui::Ui, text: &str, style: impl Fn(&str) -> RichText, link: egui::Color32) -> Option<egui::Response> {
        let ix = self.name_index();
        // word spans
        let mut words: Vec<(usize, usize)> = Vec::new();
        let mut start: Option<usize> = None;
        for (i, c) in text.char_indices() {
            let w = c.is_alphanumeric() || c == '\'' || c == '’' || c == '-' || c == '.';
            match (w, start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    words.push((s, i));
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(s) = start {
            words.push((s, text.len()));
        }
        words.retain(|&(a, b)| text[a..b].chars().any(|c| c.is_alphanumeric()));
        // longest known name starting at each word
        let mut parts: Vec<(usize, usize, Option<(String, Ent)>)> = Vec::new();
        let mut i = 0;
        let mut last = 0;
        while i < words.len() {
            let mut hit = None;
            for j in (i..words.len().min(i + 7)).rev() {
                let (a, b) = (words[i].0, words[j].1);
                let seg = text[a..b].trim_end_matches('.');
                let b = a + seg.len();
                let k = ix_key(seg);
                let found = ix.get(&k).or_else(|| k.strip_suffix('s').and_then(|k| ix.get(k)));
                if let Some(f) = found {
                    hit = Some((a, b, j, f.clone()));
                    break;
                }
            }
            if let Some((a, b, j, f)) = hit {
                if a > last {
                    parts.push((last, a, None));
                }
                parts.push((a, b, Some(f)));
                last = b;
                i = j + 1;
            } else {
                i += 1;
            }
        }
        if last < text.len() {
            parts.push((last, text.len(), None));
        }
        let mut plain: Option<egui::Response> = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (a, b, f) in parts {
                let seg = &text[a..b];
                match f {
                    Some((name, kind)) => {
                        let r = self.ent(ui, &name, kind, style(seg).color(link));
                        let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
                        if r.clicked() {
                            *self.ent_jump.borrow_mut() = Some(match kind {
                                Ent::Zone => home::Jump::Zone(name.clone()),
                                _ => home::Jump::Search(name.clone()),
                            });
                        }
                    }
                    None => {
                        let r = ui.add(egui::Label::new(style(seg)).sense(egui::Sense::click()));
                        plain = Some(match plain.take() {
                            Some(p) => p | r,
                            None => r,
                        });
                    }
                }
            }
        });
        plain
    }
}
