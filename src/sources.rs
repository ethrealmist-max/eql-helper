//! The five places you can open anything in, best first.
//! A known page is used when the data has one (from any quest, not just the step you clicked);
//! otherwise the address is built from each site's own URL rules, using the clean in-game name.

use eframe::egui;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};
use urlencoding::encode;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ent {
    Npc,
    Item,
    Quest,
    Zone,
}

pub struct Src {
    pub name: &'static str,
    /// the site's own icon (favicon), 32x32 PNG
    pub png: &'static [u8],
    #[allow(dead_code)]
    pub icon: &'static str,
    pub label: &'static str,
    pub site: &'static str,
}

pub const SOURCES: [Src; 5] = [
    Src { name: "eqlwiki", png: include_bytes!("site_icons/eqlwiki.png"), icon: "📖", label: "EQL Wiki", site: "EverQuest Legends wiki - the main source" },
    Src { name: "Allakhazam", png: include_bytes!("site_icons/zam.png"), icon: "🌀", label: "ZAM", site: "Allakhazam - live EverQuest database" },
    Src { name: "P99", png: include_bytes!("site_icons/p99.png"), icon: "🏰", label: "P99 Wiki", site: "Project 1999 wiki - classic EverQuest" },
    Src { name: "TAKP", png: include_bytes!("site_icons/takp.png"), icon: "⚒", label: "TAKP", site: "The Al'Kabor Project AllaClone - classic spawns and drops" },
    Src { name: "EQProgression", png: include_bytes!("site_icons/eqp.png"), icon: "🐸", label: "EQProgression", site: "eqprogression.com - quest and epic guides, with an EverQuest Legends section" },
];

/// The source a label means: "EQL Wiki (eqlwiki.com)", "EQL wiki", "TAKP", "ZAM (Allakhazam)", "P99 Wiki"...
pub fn site_by_label(label: &str) -> Option<&'static Src> {
    let l = label.to_lowercase();
    let name = if l.starts_with("eql wiki") || l.starts_with("eqlwiki") {
        "eqlwiki"
    } else if l.starts_with("zam") || l.starts_with("allakhazam") {
        "Allakhazam"
    } else if l.starts_with("p99") {
        "P99"
    } else if l.starts_with("takp") {
        "TAKP"
    } else if l.starts_with("eqprogression") {
        "EQProgression"
    } else {
        return None;
    };
    SOURCES.iter().find(|s| s.name == name)
}

/// Small pictures for a list of source labels (site icons where there is one, else the emoji).
pub fn source_badges(ui: &mut egui::Ui, labels: &[&str], size: f32, fallback: impl Fn(&str) -> &'static str) {
    ui.spacing_mut().item_spacing.x = 2.0;
    for l in labels {
        match site_by_label(l) {
            Some(src) => {
                ui.add(site_image(ui.ctx(), src, size, true)).on_hover_text(src.label);
            }
            None => {
                ui.label(egui::RichText::new(fallback(l)).small()).on_hover_text(*l);
            }
        }
    }
    ui.spacing_mut().item_spacing.x = 6.0;
}

/// The site's icon as a texture (decoded once, kept by egui).
pub fn site_texture(ctx: &egui::Context, src: &Src) -> egui::TextureHandle {
    let id = egui::Id::new(("site_icon", src.name));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let img = image::load_from_memory(src.png).map(|i| i.to_rgba8()).ok();
    let ci = match img {
        Some(i) => egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw()),
        None => egui::ColorImage::new([1, 1], egui::Color32::TRANSPARENT),
    };
    let t = ctx.load_texture(format!("site_{}", src.name), ci, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// The site's icon at `size` points - faded when we only have a search there, not the exact page.
pub fn site_image(ctx: &egui::Context, src: &Src, size: f32, exact: bool) -> egui::Image<'static> {
    let t = site_texture(ctx, src);
    egui::Image::new(egui::load::SizedTexture::new(t.id(), egui::vec2(size, size))).tint(if exact { egui::Color32::WHITE } else { egui::Color32::from_white_alpha(110) })
}

/// A menu entry: site icon + name, bold when it's the exact page.
pub fn site_button(ui: &mut egui::Ui, src: &Src, exact: bool, search_word: &str, weak: egui::Color32) -> egui::Response {
    let txt = format!("{}{}", src.label, if exact { String::new() } else { format!("   ({search_word})") });
    let rt = if exact { egui::RichText::new(txt).strong() } else { egui::RichText::new(txt).color(weak) };
    ui.add(egui::Button::image_and_text(site_image(ui.ctx(), src, 16.0, exact), rt))
}

const EQP: &str = "https://www.eqprogression.com";

/// EQProgression guide pages for the quests in this app (by quest id or name).
pub fn eqp_quest(id_or_name: &str) -> Option<String> {
    let l = id_or_name.to_lowercase();
    let epic = |c: &str| -> Option<&'static str> {
        Some(match c {
            "bard" => "bard-1-0-epic-quest",
            "beastlord" => "beastlord-1-0-epic-quest",
            "berserker" => "berserker-1-0-epic-guide",
            "cleric" => "cleric-epic-1-0",
            "druid" => "druid-1-0-epic-quest",
            "enchanter" => "enchanter-1-0-epic-quest",
            "magician" => "magician-1-0-epic-quest",
            "monk" => "monk-1-0-epic-quest",
            "necromancer" => "necromancer-1-0-epic-quest",
            "paladin" => "paladin-1-0-epic-quest",
            "ranger" => "ranger-1-0-epic-quest",
            "rogue" => "rogue-1-0-epic-quest",
            "shadow knight" | "shadow_knight" => "shadow-knight-1-0-epic-quest",
            "shaman" => "shaman-1-0-epic-quest",
            "warrior" => "warrior-1-0-epic-quest",
            "wizard" => "wizard-1-0-epic-quest",
            _ => return None,
        })
    };
    let slug = if let Some(c) = l.strip_prefix("epic_") {
        epic(c)?
    } else if let Some(c) = l.strip_suffix(" epic 1.0").or_else(|| l.strip_suffix(" epic quest")).or_else(|| l.strip_suffix(" epic")) {
        epic(c)?
    } else if l == "dz_2_regal" || l.contains("regal band of bathezid") {
        "regal-band-of-bathezid-guide"
    } else if l == "dz_3_cord" || l.contains("spirit wracked cord") {
        "spirit-wracked-cord-quest-guide"
    } else if l == "brd_rog_guise" || l.contains("guise of the coercer") || l.contains("stanos") {
        // Stanos and the general are part of the rogue epic guide
        "rogue-1-0-epic-quest"
    } else {
        return None;
    };
    Some(format!("{EQP}/{slug}/"))
}

fn re(p: &str) -> regex::Regex {
    regex::Regex::new(p).unwrap()
}

/// The plain in-game name: no wiki markup, drop-rate notes, "(NPC)" tags, counts, "+N" tiers or stray punctuation.
///   "***Cazic Thule (7.7%, 0.23 avg drops per kill)" -> "Cazic Thule"
///   "an Iksar bandit (7.5%)" -> "an Iksar bandit",  "Najena (NPC)" -> "Najena"
///   "4× Torn Pages of Mastery" -> "Torn Pages of Mastery",  "Raw Pike Head ×3" -> "Raw Pike Head"
///   "Blackened Wand +4" -> "Blackened Wand",  "Note from  Arantir" -> "Note from Arantir"
pub fn clean_name(s: &str) -> String {
    static R: OnceLock<[regex::Regex; 6]> = OnceLock::new();
    let r = R.get_or_init(|| {
        [
            re(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]"),
            re(r"^[\s*#:;'\-•]+"),
            re(r"^\d+\s*[×x]\s*"),
            re(r"(?i)\s*\((?:npc|item|items|zone|mob|named|quest item|optional|book|rare|\d[^)]*|[^)]*%[^)]*|[^)]*drops? per kill[^)]*|[^)]*;[^)]*|(?:reward|needed|need|used|keep|kept|see|from|for|not|turn|given|get|optional|also|only|if|or|and|via|in)\b[^)]*)\)\s*$"),
            re(r"\s*(?:×\s*\d+|\+\d+)\s*$"),
            re(r"\s+"),
        ]
    });
    let mut t = r[0].replace_all(s, "$1").to_string();
    t = t.replace(['[', ']', '{', '}'], "").replace(['’', '‘'], "'").replace(['“', '”'], "\"");
    t = r[1].replace(&t, "").to_string();
    t = r[2].replace(&t, "").to_string();
    // trailing notes can stack: "Najena (NPC) (rare)"
    for _ in 0..3 {
        let n = r[3].replace(&t, "").to_string();
        let n = r[4].replace(&n, "").to_string();
        if n == t {
            break;
        }
        t = n;
    }
    t = r[5].replace_all(&t, " ").to_string();
    t.trim().trim_end_matches(|c: char| ".,;:!".contains(c)).trim().to_string()
}

/// Lookup key: clean name, any case, ` and ' the same.
pub fn key(s: &str) -> String {
    clean_name(s).to_lowercase().replace('`', "'")
}

#[derive(Default)]
struct Registry {
    /// key -> [(source name, url)] exact pages known anywhere in the quest data
    links: HashMap<String, Vec<(String, String)>>,
    kinds: HashMap<String, Ent>,
    /// key -> best display/search name (as the game spells it)
    names: HashMap<String, String>,
    /// key -> classic EverQuest item ID (TAKP)
    item_ids: HashMap<String, u32>,
    /// key -> Allakhazam item ID, only where ZAM's page really is that item
    /// (modern EQ reused some classic numbers for other items)
    zam_ids: HashMap<String, u32>,
}

/// Remember an item's Allakhazam ID (checked against ZAM's page title).
pub fn register_zam_id(name: &str, id: u32) {
    let k = key(name);
    if k.is_empty() || id == 0 {
        return;
    }
    if let Ok(mut r) = reg().write() {
        r.zam_ids.insert(k, id);
    }
}

/// Remember an item's game ID, so ZAM and TAKP links can go straight to its page.
pub fn register_item_id(name: &str, id: u32) {
    let k = key(name);
    if k.is_empty() || id == 0 {
        return;
    }
    if let Ok(mut r) = reg().write() {
        r.item_ids.entry(k).or_insert(id);
    }
}

fn reg() -> &'static RwLock<Registry> {
    static R: OnceLock<RwLock<Registry>> = OnceLock::new();
    R.get_or_init(|| RwLock::new(Registry::default()))
}

/// Forget everything (quest data was reloaded).
#[allow(dead_code)]
pub fn reset() {
    if let Ok(mut r) = reg().write() {
        *r = Registry::default();
    }
}

/// Remember what `name` is, and any exact pages for it (labels like "Name (TAKP)").
pub fn register(name: &str, kind: Ent, links: &[(String, String)]) {
    let k = key(name);
    if k.is_empty() {
        return;
    }
    let Ok(mut r) = reg().write() else { return };
    r.kinds.entry(k.clone()).or_insert(kind);
    r.names.entry(k.clone()).or_insert_with(|| clean_name(name));
    for (l, u) in links {
        let Some(i) = l.rfind(" (") else { continue };
        if key(&l[..i]) != k {
            continue;
        }
        let src = l[i + 2..].trim_end_matches(')').to_string();
        // an NPC's wiki link that lands on a zone page ("Cazic Thule (Zone)") is the wrong page
        let low = urlencoding::decode(u).map(|s| s.to_lowercase()).unwrap_or_default();
        if kind == Ent::Npc && (low.contains("(zone)") || low.contains("/db/item") || low.contains("item.php")) {
            continue;
        }
        if kind == Ent::Item && (low.contains("/db/npc") || low.contains("npc.php")) {
            continue;
        }
        let v = r.links.entry(k.clone()).or_default();
        if !v.iter().any(|(s, _)| *s == src) {
            v.push((src, u.clone()));
        }
    }
}

pub fn kind_of(name: &str) -> Option<Ent> {
    reg().read().ok()?.kinds.get(&key(name)).copied()
}

/// (url, exact page?) for one source. `known` are [label, url] pairs like ["Iksar Head (TAKP)", ...].
pub fn url_for(src: &Src, name: &str, kind: Ent, known: &[(String, String)]) -> (String, bool) {
    let k = key(name);
    if let Some((_, u)) = known.iter().find(|(l, _)| l.rfind(" (").map(|i| key(&l[..i]) == k && &l[i + 2..l.len().saturating_sub(1)] == src.name).unwrap_or(false)) {
        let low = urlencoding::decode(u).map(|s| s.to_lowercase()).unwrap_or_default();
        let wrong = (kind == Ent::Npc && (low.contains("(zone)") || low.contains("/db/item") || low.contains("item.php"))) || (kind == Ent::Item && (low.contains("/db/npc") || low.contains("npc.php")));
        if !wrong {
            return (u.clone(), true);
        }
    }
    if let Ok(r) = reg().read() {
        if let Some((_, u)) = r.links.get(&k).and_then(|v| v.iter().find(|(s, _)| s == src.name)) {
            return (u.clone(), true);
        }
    }
    // an item whose ID we know on that site: straight to its page
    if kind == Ent::Item {
        let r = reg().read().ok();
        let id = r.as_ref().and_then(|r| match src.name {
            "Allakhazam" => r.zam_ids.get(&k).copied(),
            "TAKP" => r.item_ids.get(&k).copied(),
            _ => None,
        });
        if let Some(id) = id {
            match src.name {
                "Allakhazam" => return (format!("https://everquest.allakhazam.com/db/item/{id}"), true),
                "TAKP" => return (format!("https://allaclone.takproject.net/item.php?id={id}"), true),
                _ => {}
            }
        }
    }
    let clean = reg().read().ok().and_then(|r| r.names.get(&k).cloned()).unwrap_or_else(|| clean_name(name));
    let q = encode(&clean).to_string();
    let url = match src.name {
        "eqlwiki" => format!("https://eqlwiki.com/index.php?search={q}"),
        // ZAM leaves out "A"/"An": "An Outlander's Head" is "Outlander's Head" there
        "Allakhazam" => format!("https://everquest.allakhazam.com/db/search?q={}", encode(no_article(&clean))),
        "P99" => format!("https://p99.funcamp.net/{}", encode(&p99_page(&clean))),
        "TAKP" => match kind {
            Ent::Npc => format!("https://allaclone.takproject.net/advnpcs.php?iname={q}&isearch=Search"),
            Ent::Item => format!("https://allaclone.takproject.net/items.php?iname={q}&isearch=Search"),
            Ent::Quest | Ent::Zone => format!("https://allaclone.takproject.net/fullsearch.php?iname={q}&isearchtype=name"),
        },
        "EQProgression" => match (kind, eqp_quest(&clean)) {
            (_, Some(u)) => return (u, true),
            _ => format!("{EQP}/?s={q}"),
        },
        _ => format!("https://eqlwiki.com/index.php?search={q}"),
    };
    (url, false)
}

/// MediaWiki page name: first letter capital, spaces as underscores.
fn p99_page(n: &str) -> String {
    let t = n.trim().replace(' ', "_");
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => t,
    }
}

/// NPC or item: from the quest data first, then from what the known links point at.
pub fn guess_kind(name: &str, known: &[(String, String)]) -> Ent {
    if let Some(k) = kind_of(name) {
        return k;
    }
    let k = key(name);
    for (l, u) in known {
        if l.rfind(" (").map(|i| key(&l[..i]) != k).unwrap_or(true) {
            continue;
        }
        if u.contains("npc") {
            return Ent::Npc;
        }
        if u.contains("item") {
            return Ent::Item;
        }
    }
    Ent::Item
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clean() {
        assert_eq!(clean_name("***Cazic Thule (7.7%, 0.23 avg drops per kill)"), "Cazic Thule");
        assert_eq!(clean_name("***Rinmark (100%)"), "Rinmark");
        assert_eq!(clean_name("Shackle of Steel (reward; needed for Tynnonium)"), "Shackle of Steel");
        assert_eq!(clean_name("Knight's Khukri (reward; needed for #4)"), "Knight's Khukri");
        assert_eq!(clean_name("Bottle of Milk (needed twice)"), "Bottle of Milk");
        assert_eq!(clean_name("Race Unlock - Human (Freeport)"), "Race Unlock - Human (Freeport)");
        assert_eq!(clean_name("A Metal Pipe (Fi)"), "A Metal Pipe (Fi)");
        assert_eq!(clean_name("an Iksar bandit (7.5%)"), "an Iksar bandit");
        assert_eq!(clean_name("Najena (NPC)"), "Najena");
        assert_eq!(clean_name("4× Torn Pages of Mastery"), "Torn Pages of Mastery");
        assert_eq!(clean_name("Raw Pike Head ×3"), "Raw Pike Head");
        assert_eq!(clean_name("Blackened Wand +4"), "Blackened Wand");
        assert_eq!(clean_name("Note from  Arantir"), "Note from Arantir");
        assert_eq!(clean_name("[[Cabilis East|East Cabilis]]"), "East Cabilis");
        assert_eq!(clean_name("East Cabilis]]"), "East Cabilis");
        assert_eq!(clean_name("Grand Herbalist Mak`ha"), "Grand Herbalist Mak`ha");
        assert_eq!(clean_name("Iksar Skull with an 'X' (Caste)"), "Iksar Skull with an 'X' (Caste)");
        assert_eq!(key("Words of Magi`kot"), key("words of magi'kot"));
    }
    #[test]
    fn registry() {
        register("Zzq Testnpc", Ent::Npc, &[("Zzq Testnpc (eqlwiki)".into(), "https://eqlwiki.com/Zzq_Testnpc".into())]);
        assert_eq!(guess_kind("zzq testnpc", &[]), Ent::Npc);
        let (u, exact) = url_for(&SOURCES[0], "Zzq Testnpc (NPC)", Ent::Npc, &[]);
        assert!(exact && u.ends_with("Zzq_Testnpc"));
        let (u, exact) = url_for(&SOURCES[3], "Zzq Testnpc", Ent::Npc, &[]);
        assert!(!exact && u.contains("advnpcs.php"));
    }
}

/// A web link that looks like a link (link colour, hand cursor) but is never underlined.
pub fn link_to(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>, url: impl ToString) -> egui::Response {
    let url = url.to_string();
    let col = ui.visuals().hyperlink_color;
    let text: egui::WidgetText = text.into();
    let text = match text {
        egui::WidgetText::RichText(rt) => egui::WidgetText::RichText(rt.color(col)),
        other => other,
    };
    let r = ui.add(egui::Label::new(text).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&url);
    if r.clicked() || r.middle_clicked() {
        ui.ctx().open_url(egui::OpenUrl { url, new_tab: true });
    }
    r
}

/// "An Outlander's Head" -> "Outlander's Head" (ZAM's item names have no article)
pub fn no_article(s: &str) -> &str {
    for p in ["A ", "An ", "a ", "an "] {
        if let Some(r) = s.strip_prefix(p) {
            if r.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                return r;
            }
        }
    }
    s
}

#[cfg(test)]
mod zam_tests {
    use super::*;

    #[test]
    fn zam_links_use_zam_numbers() {
        let zam = SOURCES.iter().find(|s| s.name == "Allakhazam").unwrap();
        let takp = SOURCES.iter().find(|s| s.name == "TAKP").unwrap();
        register_item_id("An Outlander's Head", 12821);
        // a TAKP (game) number never becomes a ZAM link
        let (u, _) = url_for(zam, "An Outlander's Head", Ent::Item, &[]);
        assert_eq!(u, "https://everquest.allakhazam.com/db/search?q=Outlander%27s%20Head");
        assert_eq!(url_for(takp, "An Outlander's Head", Ent::Item, &[]).0, "https://allaclone.takproject.net/item.php?id=12821");
        register_zam_id("Coarse Iron Needle", 22916);
        assert_eq!(url_for(zam, "Coarse Iron Needle", Ent::Item, &[]).0, "https://everquest.allakhazam.com/db/item/22916");
    }
}
