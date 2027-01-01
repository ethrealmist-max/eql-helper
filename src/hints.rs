//! Filling gaps in quest steps from the EQL wiki while the app runs: an NPC step with no waypoint
//! gets the NPC's zone and location from its wiki page; an item step with no zone gets where the
//! item comes from (dropped by / sold in / crafted with / the page's notes).
//! Looked up in the background through lookups.rs, one page at a time, saved, never fetched twice.

use super::*;
use lookups::{Hint, Job};

/// Remove wiki markup: [[a|b]] -> b, [[a]] -> a, {{...}} and <tags> dropped, '''bold''' kept as text.
pub fn plain(w: &str) -> String {
    let mut out = String::new();
    let mut s = w;
    while !s.is_empty() {
        if let Some(r) = s.strip_prefix("[[") {
            let end = r.find("]]").unwrap_or(r.len());
            let inner = &r[..end];
            out.push_str(inner.rsplit('|').next().unwrap_or(inner));
            s = r.get(end + 2..).unwrap_or("");
        } else if let Some(r) = s.strip_prefix("{{") {
            // nested templates
            let mut depth = 1;
            let mut i = 0;
            let b = r.as_bytes();
            while i < b.len() && depth > 0 {
                if b[i..].starts_with(b"{{") {
                    depth += 1;
                    i += 2;
                } else if b[i..].starts_with(b"}}") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            s = r.get(i..).unwrap_or("");
        } else if s.starts_with('<') {
            let end = s.find('>').map(|i| i + 1).unwrap_or(s.len());
            s = &s[end..];
        } else {
            let c = s.chars().next().unwrap();
            out.push(c);
            s = &s[c.len_utf8()..];
        }
    }
    let out = out.replace("'''", "").replace("''", "");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The value of "| key = ..." in a template, up to the next "\n|" field.
pub fn field<'a>(w: &'a str, key: &str) -> Option<&'a str> {
    for (i, _) in w.match_indices('|') {
        let rest = &w[i + 1..];
        let r = rest.trim_start_matches([' ', '\t']);
        if let Some(after) = r.strip_prefix(key) {
            let after = after.trim_start_matches([' ', '\t']);
            if let Some(v) = after.strip_prefix('=') {
                // ends at a new line that starts the next field, or the template end
                let mut end = v.len();
                let mut pos = 0;
                for line in v.split_inclusive('\n') {
                    let t = line.trim_start();
                    if pos > 0 && (t.starts_with('|') || t.starts_with("}}")) {
                        end = pos;
                        break;
                    }
                    pos += line.len();
                }
                return Some(v[..end].trim());
            }
        }
    }
    None
}

/// An NPC page: its zone and location.
pub fn parse_npc(w: &str) -> Option<Hint> {
    let zone = field(w, "zone").map(plain).unwrap_or_default();
    let respawn = field(w, "respawn_time").map(plain).unwrap_or_default();
    if zone.is_empty() && respawn.is_empty() {
        return None;
    }
    let loc = field(w, "location").map(plain).unwrap_or_default();
    let mut lines = vec![];
    if !loc.is_empty() {
        lines.push(format!("{zone} · loc {loc}"));
    } else if !zone.is_empty() {
        lines.push(zone.clone());
    }
    Some(Hint { zone, loc, lines, respawn, src: "wiki".into(), t: 0 })
}

/// An item page: where it comes from.
pub fn parse_item(w: &str) -> Hint {
    let mut lines = Vec::new();
    let mut zone = String::new();
    if let Some(d) = field(w, "dropsfrom").filter(|d| !d.is_empty()) {
        // "[[Zone]]" lines, each followed by "* [[mob]]" lines
        let mut groups: Vec<(String, Vec<String>)> = Vec::new();
        for line in d.lines() {
            let t = line.trim();
            if let Some(m) = t.strip_prefix('*') {
                let m = plain(m);
                if let Some(g) = groups.last_mut() {
                    if !m.is_empty() {
                        g.1.push(m);
                    }
                } else if !m.is_empty() {
                    groups.push((String::new(), vec![m]));
                }
            } else if t.starts_with("[[") {
                groups.push((plain(t), vec![]));
            }
        }
        if let Some(g) = groups.first() {
            zone = g.0.clone();
        }
        let n = groups.len();
        for (z, mobs) in groups.into_iter().take(4) {
            let ms = if mobs.len() > 3 { format!("{} +{} more", mobs[..3].join(", "), mobs.len() - 3) } else { mobs.join(", ") };
            lines.push(if z.is_empty() { format!("Dropped by {ms}") } else { format!("Dropped in {z} by {ms}") });
        }
        if n > 4 {
            lines.push(format!("...and {} more zones", n - 4));
        }
    }
    if let Some(s) = field(w, "soldby").filter(|d| !d.is_empty()) {
        let mut zones: Vec<String> = Vec::new();
        for row in s.split("ItemWhereRow").skip(1) {
            if let Some(z) = row.split('|').nth(1).map(plain).filter(|z| !z.is_empty()) {
                if !zones.contains(&z) {
                    zones.push(z);
                }
            }
        }
        if !zones.is_empty() {
            if zone.is_empty() {
                zone = zones[0].clone();
            }
            let more = if zones.len() > 5 { format!(" +{} more", zones.len() - 5) } else { String::new() };
            lines.push(format!("Sold in {}{more}", zones.into_iter().take(5).collect::<Vec<_>>().join(", ")));
        }
    }
    if let Some(c) = field(w, "playercrafted").filter(|d| !d.is_empty()) {
        let skill = c.lines().find_map(|l| l.trim().strip_prefix('*').filter(|x| !x.starts_with('*')).map(plain)).unwrap_or_default();
        let skill = skill.split(" (").next().unwrap_or("").to_string();
        lines.push(if skill.is_empty() { "Player crafted".to_string() } else { format!("Crafted ({skill})") });
    }
    for k in ["groundspawn", "foraged", "fished"] {
        if let Some(g) = field(w, k).filter(|d| !d.is_empty()) {
            let p = plain(g);
            if !p.is_empty() {
                lines.push(format!("{}: {}", k[..1].to_uppercase() + &k[1..], short(&p, 120)));
            }
        }
    }
    if let Some(n) = field(w, "notes").map(plain).filter(|n| !n.is_empty()) {
        lines.push(short(&n, 180));
    }
    Hint { zone, loc: String::new(), lines, src: "wiki".into(), t: 0, respawn: String::new() }
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let cut: String = s.chars().take(n).collect();
    let cut = cut.rsplit_once(' ').map(|x| x.0).unwrap_or(&cut);
    format!("{cut}...")
}

pub fn npc_key(n: &str) -> String {
    format!("npc:{}", n.to_lowercase())
}
/// A spell's page: where to get it ("where_to_obtain"), as one short line.
pub fn parse_spell_source(w: &str) -> Hint {
    let raw = field(w, "where_to_obtain").unwrap_or("");
    // list items -> "a; b"
    let parts: Vec<String> = raw
        .replace("<li>", "\n* ")
        .lines()
        .map(|l| plain(l.trim().trim_start_matches(['*', '#']).trim()))
        .filter(|l| !l.is_empty())
        .collect();
    let lines = if parts.is_empty() { vec![] } else { vec![short(&parts.join("; "), 220)] };
    Hint { lines, src: "wiki".into(), ..Default::default() }
}

pub fn spell_key(n: &str) -> String {
    format!("spell:{}", n.to_lowercase())
}

/// A named mob you've killed (its respawn time); its own key so older NPC lookups are asked again.
pub fn named_key(n: &str) -> String {
    format!("named:{}", n.to_lowercase())
}
pub fn item_key(n: &str) -> String {
    format!("item:{}", n.to_lowercase())
}

impl App {
    /// Steps worth asking the wiki about.
    pub(crate) fn hint_jobs(&self) -> Vec<Job> {
        let mut v = Vec::new();
        // named mobs you've killed: their respawn time (spawn timers)
        let mut named: HashSet<String> = HashSet::new();
        for f in &self.combat.history {
            if f.killed && spawns::is_named(&f.enemy) && named.insert(f.enemy.clone()) {
                v.push(Job::Hint(named_key(&f.enemy), f.enemy.clone()));
            }
        }
        for q in &self.qdata.quests {
            for s in &q.stages {
                for st in &s.steps {
                    if let Some(n) = st.npc.as_deref().filter(|_| st.way.is_none()) {
                        v.push(Job::Hint(npc_key(n), n.to_string()));
                    }
                    if st.zone.is_none() && st.kind == "collect" {
                        if let Some(i) = st.item.as_deref() {
                            v.push(Job::Hint(item_key(i), i.to_string()));
                        }
                    }
                }
            }
        }
        v
    }

    /// Under a quest step: what the wiki says, for the gaps the app's own data has.
    pub(crate) fn hint_line(&self, ui: &mut egui::Ui, pal: &Palette, st: &quests::Step, done: bool) {
        if done {
            return;
        }
        let mut show: Vec<(String, &Hint)> = Vec::new();
        if let Some(n) = st.npc.as_deref().filter(|_| st.way.is_none()) {
            if let Some(h) = self.lookups.hints.get(&npc_key(n)).filter(|h| !h.lines.is_empty()) {
                show.push((n.to_string(), h));
            }
        }
        if st.zone.is_none() && st.kind == "collect" {
            if let Some(i) = st.item.as_deref() {
                if let Some(h) = self.lookups.hints.get(&item_key(i)).filter(|h| !h.lines.is_empty()) {
                    show.push((i.to_string(), h));
                }
            }
        }
        for (what, h) in show {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(30.0);
                crate::heraldry::label(ui, RichText::new("📚 wiki:").small().strong().color(pal.teal)).on_hover_text(format!("Not in the app's quest data - looked up on the EQL wiki page for {what}"));
                let weak = pal.weak;
                self.linked_text(ui, &h.lines.join(" · "), |s| RichText::new(s).small().color(weak), pal.teal);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_wiki_pages() {
        let npc = "{{Namedmobpage\n| name = Drill Master Kyg\n| zone              = [[Cabilis|East Cabilis]]\n| location          = (-425, -317)\n\n| AC = 415\n}}";
        let h = parse_npc(npc).unwrap();
        assert_eq!(h.zone, "East Cabilis");
        assert_eq!(h.loc, "(-425, -317)");
        let h = parse_npc("{{Namedmobpage\n| zone              = [[Velketor's Labyrinth]]\n| respawn_time      = 3 Days +/- 12 Hours\n| AC = 1\n}}").unwrap();
        assert_eq!(h.respawn, "3 Days +/- 12 Hours");
        let sp = parse_spell_source("| where_to_obtain =\n\n<ul>\n<li>[[Necromancer#Spell Vendors|Necromancer Spell Vendors]]</li>\n<li>[[Shadow Knight#Spell Vendors|Shadow Knight Spell Vendors]]</li>\n</ul>\n}}");
        assert_eq!(sp.lines, vec!["Necromancer Spell Vendors; Shadow Knight Spell Vendors".to_string()]);
        let item = "{{Itempage\n|notes       = Recieved from [[Drill Master Kyg]] in return for the full Footman's Pack.\n|itemname = X\n|dropsfrom = \n\n[[West Commonlands]]\n\n* [[a hill giant]]\n* [[a nightfall giant]]\n\n[[Dreadlands]]\n\n* [[a mountain giant brae]]\n\n|soldby = \n{{ItemWhereTable|\n{{ItemWhereRow   | [[Ak'Anon]]   | [[a clockwork baker]] | | (891, -301) }}\n}}\n|playercrafted = \n\n* [[Blacksmithing]] (Trivial: ??)\n** '''Yield: A Ruby'''\n}}";
        let h = parse_item(item);
        assert_eq!(h.zone, "West Commonlands");
        assert_eq!(h.lines[0], "Dropped in West Commonlands by a hill giant, a nightfall giant");
        assert_eq!(h.lines[1], "Dropped in Dreadlands by a mountain giant brae");
        assert_eq!(h.lines[2], "Sold in Ak'Anon");
        assert_eq!(h.lines[3], "Crafted (Blacksmithing)");
        assert!(h.lines[4].starts_with("Recieved from Drill Master Kyg"));
    }
}

#[cfg(test)]
mod live {
    use super::*;
    use eql_quest_finder::Fetch;
    #[test]
    #[ignore]
    fn live_hints() {
        let http = eql_quest_finder::HttpFetch::new();
        for (p, npc) in [("Drill_Master_Kyg", true), ("Brother_Balatin", true), ("Footman_Head_Plans", false), ("Hill_Giant_Toes", false), ("Bottle_of_Milk", false), ("A_Ruby", false)] {
            let t = http.get(&format!("{}?action=parse&page={p}&prop=wikitext&format=json&redirects=1", lookups::WIKI_API)).unwrap();
            let v: serde_json::Value = serde_json::from_str(&t).unwrap();
            let w = v["parse"]["wikitext"]["*"].as_str().unwrap();
            let h = if npc { parse_npc(w).unwrap() } else { parse_item(w) };
            println!("{p}: zone={:?} {:?}", h.zone, h.lines);
        }
    }
}
