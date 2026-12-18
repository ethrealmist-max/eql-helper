//! Item icons: the game's own icon numbers (from your loot filter, the EQL wiki and TAKP), pictures
//! downloaded once from Allakhazam and kept next to the program (icons\item_<n>.png).

use super::*;
use std::cell::RefCell;
use std::sync::OnceLock;

pub enum IconState {
    Loading(Instant),
    Ready(egui::TextureHandle),
    Missing,
}

#[derive(Default)]
pub struct Icons {
    pub tex: RefCell<HashMap<u32, IconState>>,
    /// item name (lowercase) -> icon id
    pub by_name: RefCell<HashMap<String, Option<u32>>>,
    /// the item whose icon was just drawn - an item link right after it doesn't draw a second one
    pub just_drew: RefCell<Option<String>>,
    /// item name -> icon, from the game's own hotbar files (loadout .ini) - exact in-game icons
    pub game: RefCell<HashMap<String, u32>>,
}

/// Every item's icon number from the EQL wiki's item pages (tools/wiki_item_icons.py).
fn wiki_item_icons() -> &'static HashMap<String, u32> {
    static M: std::sync::OnceLock<HashMap<String, u32>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let raw: HashMap<String, u32> = serde_json::from_str(include_str!("data/wiki_item_icons.json")).unwrap_or_default();
        raw.into_iter().map(|(k, v)| (icon_key(&k), v)).collect()
    })
}

/// "An Outlander's Head", "Outlander's Head", "outlanders head" -> the same key
fn icon_key(n: &str) -> String {
    let l = n.trim().to_lowercase().replace(['’', '`'], "'");
    let l = l.strip_prefix("a ").or_else(|| l.strip_prefix("an ")).or_else(|| l.strip_prefix("the ")).unwrap_or(&l).to_string();
    l.chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The item picture pack (src/item_icons.bin: "EQIC", count, then id/len/png each) - every icon from
/// Classic through Velious plus anything a quest or recipe uses. It isn't built into the program (that
/// kept the download small): it's fetched once from the app's GitHub page the first time an icon is
/// needed, and kept next to the program as eql_item_icons.bin.
static PACK: OnceLock<&'static [u8]> = OnceLock::new();
static PACK_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PACK_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn pack_path() -> PathBuf {
    app_dir().join("eql_item_icons.bin")
}

fn pack_ok(b: &[u8]) -> bool {
    b.len() > 1_000_000 && &b[..4] == b"EQIC"
}

/// The picture pack, once it's on disk (starts the one-time download otherwise).
fn pack() -> Option<&'static [u8]> {
    use std::sync::atomic::Ordering;
    if let Some(p) = PACK.get() {
        return Some(p);
    }
    if let Ok(b) = std::fs::read(pack_path()) {
        if pack_ok(&b) {
            return Some(PACK.get_or_init(|| Box::leak(b.into_boxed_slice())));
        }
    }
    if !eql_quest_finder::offline() && !PACK_STARTED.swap(true, Ordering::SeqCst) {
        std::thread::spawn(|| {
            let url = format!("https://raw.githubusercontent.com/{}/main/src/item_icons.bin", crate::selfupdate::REPO);
            let got = ureq::get(&url).timeout(Duration::from_secs(120)).call().ok().and_then(|r| {
                let mut b = Vec::new();
                std::io::Read::read_to_end(&mut r.into_reader(), &mut b).ok()?;
                pack_ok(&b).then_some(b)
            });
            let saved = got.map(|b| {
                let tmp = pack_path().with_extension("part");
                std::fs::write(&tmp, b).is_ok() && std::fs::rename(&tmp, pack_path()).is_ok()
            });
            if saved != Some(true) {
                crate::errlog::note("couldn't download the item picture pack from GitHub - icons come one by one from Allakhazam instead");
                PACK_FAILED.store(true, Ordering::SeqCst);
            }
        });
    }
    None
}

/// The pack is being downloaded right now (icons wait for it rather than fetching one by one).
fn pack_pending() -> bool {
    PACK.get().is_none() && !PACK_FAILED.load(std::sync::atomic::Ordering::SeqCst) && !eql_quest_finder::offline()
}

fn bundled(id: u32) -> Option<&'static [u8]> {
    let bundle: &'static [u8] = pack()?;
    static IX: OnceLock<HashMap<u32, (usize, usize)>> = OnceLock::new();
    let ix = IX.get_or_init(|| {
        let mut m = HashMap::new();
        if bundle.len() < 8 || &bundle[..4] != b"EQIC" {
            return m;
        }
        let rd = |o: usize| u32::from_le_bytes([bundle[o], bundle[o + 1], bundle[o + 2], bundle[o + 3]]) as usize;
        let n = rd(4);
        let mut o = 8;
        for _ in 0..n {
            if o + 8 > bundle.len() {
                break;
            }
            let (id, len) = (rd(o) as u32, rd(o + 4));
            m.insert(id, (o + 8, len));
            o += 8 + len;
        }
        m
    });
    ix.get(&id).and_then(|(o, l)| bundle.get(*o..*o + *l))
}

/// Icons looked up by hand (ZAM item pages) for quest rewards no other source has.
const MANUAL_ICONS: &[(&str, u32)] = &[
    ("Medal of Strategy", 1002),
    ("Medal of Fervid Rage", 1002),
    ("Medal of Mastery", 1002),
    ("Medal of Hunting", 1002),
    ("McArik-Crafted Bandage", 812),
    ("McArik-Crafted Bandage x3", 812),
];

fn decode_bytes(b: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(b).ok()?.to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    Some(egui::ColorImage::from_rgba_unmultiplied([w, h], img.as_raw()))
}

fn dir() -> PathBuf {
    app_dir().join("icons")
}

fn decode(path: &Path) -> Option<egui::ColorImage> {
    let img = image::open(path).ok()?.to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    Some(egui::ColorImage::from_rgba_unmultiplied([w, h], img.as_raw()))
}

impl App {
    /// The game's icon number for an item name, from anything we know.
    pub(crate) fn icon_id(&self, name: &str) -> Option<u32> {
        let key = name.trim().to_lowercase();
        if let Some(v) = self.icons.by_name.borrow().get(&key) {
            return *v;
        }
        let base = eql_quest_finder::base_name(name);
        let game = {
            let g = self.icons.game.borrow();
            g.get(&key).or_else(|| g.get(&base.to_lowercase())).copied()
        };
        let id = game
            .or_else(|| {
                self.lf
            .entries
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(name) || e.name.eq_ignore_ascii_case(&base))
            .map(|e| e.icon)
            })
            .or_else(|| self.qdata.wiki_icons.get(name).or_else(|| self.qdata.wiki_icons.get(&base)).copied())
            .or_else(|| self.qdata.item_ids.get(name).or_else(|| self.qdata.item_ids.get(&base)).and_then(|v| v.first()).map(|x| x.1))
            .or_else(|| MANUAL_ICONS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name) || n.eq_ignore_ascii_case(&base)).map(|x| x.1))
            .or_else(|| {
                let ts = &crate::tradeskills::data().items;
                ts.get(name).or_else(|| ts.get(&base)).and_then(|i| i.icon)
            })
            .or_else(|| {
                // the EQL wiki's item pages; also without a note in brackets ("Bixie Stinger (Bixie God's Stinger)")
                // or a count ("Bore Axes of the Spirit x3")
                let w = wiki_item_icons();
                let plain = base.split(" (").next().unwrap_or(&base).trim().to_string();
                let plain = plain.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches(" x").trim_end_matches(" ×").to_string();
                [name.to_string(), base.clone(), plain.clone(), plain.trim_end_matches('s').to_string()]
                    .iter()
                    .find_map(|n| w.get(&icon_key(n)).copied())
            })
            .or_else(|| type_icon(name))
            .filter(|i| *i > 0);
        self.icons.by_name.borrow_mut().insert(key, id);
        id
    }

    /// Small item picture, if we know its icon (downloads it the first time).
    pub(crate) fn item_icon(&self, ui: &mut egui::Ui, name: &str, size: f32) {
        if !self.settings.show_icons {
            return;
        }
        let Some(id) = self.icon_id(name) else { return };
        *self.icons.just_drew.borrow_mut() = Some(name.trim().to_lowercase());
        if let Some(t) = self.icon_tex(ui.ctx(), id) {
            ui.add(egui::Image::new((t, egui::vec2(size, size)))).on_hover_text(name);
        }
    }

    /// The picture for an icon number, once it's loaded (downloads it the first time).
    pub(crate) fn icon_tex(&self, ctx: &egui::Context, id: u32) -> Option<egui::TextureId> {
        let mut tex = self.icons.tex.borrow_mut();
        let png = dir().join(format!("item_{id}.png"));
        if !tex.contains_key(&id) && bundled(id).is_none() && !png.exists() && eql_quest_finder::offline() {
            // offline: no picture yet (asked again once you're back online)
            return None;
        }
        if !tex.contains_key(&id) && bundled(id).is_none() && pack_pending() && !png.exists() {
            // the picture pack is on its way: wait for it
            ctx.request_repaint_after(Duration::from_millis(1000));
            return None;
        }
        let state = tex.entry(id).or_insert_with(|| {
            if let Some(img) = bundled(id).and_then(decode_bytes) {
                return IconState::Ready(ctx.load_texture(format!("item_{id}"), img, egui::TextureOptions::LINEAR));
            }
            if png.exists() {
                IconState::Loading(Instant::now() - Duration::from_secs(10))
            } else {
                let _ = std::fs::create_dir_all(dir());
                let (p, miss) = (png.clone(), dir().join(format!("item_{id}.none")));
                if miss.exists() {
                    return IconState::Missing;
                }
                std::thread::spawn(move || {
                    let url = format!("https://everquest.allakhazam.com/pgfx/item_{id}.png");
                    let ok = ureq::get(&url).timeout(Duration::from_secs(15)).call().ok().and_then(|r| {
                        let mut b = Vec::new();
                        std::io::Read::read_to_end(&mut r.into_reader(), &mut b).ok()?;
                        (b.starts_with(&[0x89, b'P', b'N', b'G'])).then_some(b)
                    });
                    match ok {
                        Some(b) => {
                            let tmp = p.with_extension("part");
                            if std::fs::write(&tmp, b).is_ok() {
                                let _ = std::fs::rename(tmp, &p);
                            }
                        }
                        None => {
                            let _ = std::fs::write(miss, b"");
                        }
                    }
                });
                IconState::Loading(Instant::now())
            }
        });
        if let IconState::Loading(since) = state {
            if png.exists() {
                *state = match decode(&png) {
                    Some(img) => IconState::Ready(ctx.load_texture(format!("item_{id}"), img, egui::TextureOptions::LINEAR)),
                    None => IconState::Missing,
                };
            } else if since.elapsed() > Duration::from_secs(30) || dir().join(format!("item_{id}.none")).exists() {
                *state = IconState::Missing;
            } else {
                ctx.request_repaint_after(Duration::from_millis(400));
            }
        }
        match state {
            IconState::Ready(t) => Some(t.id()),
            _ => None,
        }
    }
}

/// Items no site has an icon for (mostly EQL-only quest items): the icon of a similar item, by type,
/// so every item still has a picture. Checked last - a real icon always wins.
fn type_icon(name: &str) -> Option<u32> {
    let n = name.to_lowercase();
    const BY_TYPE: &[(&str, u32)] = &[
        ("griffon wing spauldors", 668), // TAKP
        ("medal", 1002),
        ("soul", 1084),         // Burning Embers
        ("tome", 789),          // Book of Souls
        ("book", 789),
        ("scroll", 863),        // Illegible Scroll
        ("sealed note", 866),
        ("note", 504),
        ("letter", 504),
        ("page", 504),
        ("axe", 573),           // Throwing Axe
        ("bandage", 812),
        ("reagent bag", 539),
        ("bag", 539),           // Small Bag
        ("box", 609),           // Small Box
        ("water", 584),         // Water Flask
        ("breastplate", 624),   // Bronze Breastplate
        ("shield", 542),        // Small Shield
        ("tooth", 803),         // Shark Tooth
        ("fang", 803),
        ("paw", 793),           // Rat Ears (body part)
        ("liver", 793),
        ("ear", 793),
        ("gland", 813),         // Snake Scales
        ("blood", 1157),        // Blood of Kyrenna
        ("fragment", 963),      // Tektite
        ("shard", 963),
        ("essence", 823),       // Bixie Essence
        ("dust", 823),
        ("trinket", 804),       // Bone Chips
        ("bone", 804),
        ("monocle", 964),       // a lens / gem
        ("lens", 964),
        ("totem", 804),
        ("key", 1077),          // A Bronze Key
        ("potion", 705),
        ("gem", 964),
        ("ruby", 964),
    ];
    BY_TYPE.iter().find(|(k, _)| n.contains(k)).map(|x| x.1)
}
