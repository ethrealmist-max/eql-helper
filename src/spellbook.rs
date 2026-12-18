//! /outputfile spellbook and /outputfile missingspells.
//! EQL writes <Name>_<server>-<CLASS>-Spellbook.txt: "level<TAB>spell" for every spell in your book
//! (one book for all your loadouts; 255 = a spell the loadout you were on can't use). It has no ranks -
//! those come from your casts in the log. MissingSpells lists what that loadout's classes can still get.

use super::*;

#[derive(Default, Clone)]
pub struct Book {
    /// every spell in your book, lower case, without rank
    pub have: HashSet<String>,
    /// (level, spell) you can't get yet / haven't got, from the newest MissingSpells file
    pub missing: Vec<(u32, String)>,
    /// the class the newest files were written on ("SHD")
    pub class: String,
    pub time: i64,
    pub missing_time: i64,
}

fn parse(text: &str) -> Vec<(u32, String)> {
    text.lines()
        .filter_map(|l| {
            let (lv, n) = l.trim_end_matches('\r').split_once('\t')?;
            Some((lv.trim().parse().ok()?, n.trim().to_string()))
        })
        .filter(|x| !x.1.is_empty())
        .collect()
}

/// The newest file "<prefix>-<CLASS>-<ending>" in the game folder: (path, class, time).
pub fn newest(eq: &Path, prefix: &str, ending: &str) -> Option<(PathBuf, String, i64)> {
    let pre = format!("{}-", prefix.to_lowercase());
    let end = format!("-{}", ending.to_lowercase());
    std::fs::read_dir(eq)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            let l = n.to_lowercase();
            // "<prefix>-<ending>" (no class) or "<prefix>-<CLASS>-<ending>"
            let class = if l == format!("{pre}{}", ending.to_lowercase()) {
                String::new()
            } else if l.starts_with(&pre) && l.ends_with(&end) && l.len() > pre.len() + end.len() {
                n[pre.len()..n.len() - end.len()].to_string()
            } else {
                return None;
            };
            let t = e.metadata().ok()?.modified().ok().map(factions::secs)? as i64;
            Some((e.path(), class, t))
        })
        .max_by_key(|x| x.2)
}

pub fn read(eq: &Path, prefix: &str) -> Book {
    let mut b = Book::default();
    if let Some((p, class, t)) = newest(eq, prefix, "spellbook.txt") {
        if let Ok(text) = std::fs::read_to_string(p) {
            b.have = parse(&text).into_iter().map(|x| spelltimers::base_key(&x.1)).collect();
            b.class = class;
            b.time = t;
        }
    }
    if let Some((p, _, t)) = newest(eq, prefix, "missingspells.txt") {
        if let Ok(text) = std::fs::read_to_string(p) {
            b.missing = parse(&text);
            b.missing_time = t;
        }
    }
    b
}

/// The game exports the app reads: (command, file ending, what it's for, stale after days).
pub const EXPORTS: &[(&str, &str, &str, i64)] = &[
    ("/outputfile inventory", "Inventory.txt", "quest items, gear, optimizer", 1),
    ("/outputfile spellbook", "Spellbook.txt", "buff planner", 7),
    ("/outputfile missingspells", "MissingSpells.txt", "spells still to get", 7),
    ("/outputfile achievements", "Achievements.txt", "achievements, zone keys, quests done", 7),
    ("/outputfile faction", "Factions.txt", "faction standings", 7),
];

impl App {
    /// How fresh each export is, newest file of each kind.
    pub(crate) fn ui_exports_card(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let (Some(eq), Some(prefix)) = (game::find_eq_dir(&self.settings.eq_dir), self.gear_prefix()) else { return };
        let rows: Vec<(&str, &str, Option<(String, i64)>, i64)> = self.memo("exports_fresh", 5000, move |_| {
            EXPORTS.iter().map(|(cmd, end, what, stale)| (*cmd, *what, newest(&eq, &prefix, end).map(|x| (x.1, x.2)), *stale)).collect::<Vec<_>>()
        });
        let now = history::now_secs();
        let mut copy: Option<&str> = None;
        Self::card(ui, pal, "📋 Your game exports", pal.accent, |ui| {
            ui.label(RichText::new("The app reads these files. Click a command to copy it, paste it in game, and the app picks the new file up by itself.").small().color(pal.weak));
            egui::Grid::new("exports_grid").num_columns(3).spacing([12.0, 4.0]).show(ui, |ui| {
                for (cmd, what, f, stale) in &rows {
                    if cmd_button(ui, pal, cmd) {
                        copy = Some(cmd);
                    }
                    match f {
                        Some((class, t)) => {
                            let old = now - t > stale * 86400;
                            ui.label(RichText::new(format!("{}{}", ago(*t), if class.is_empty() { String::new() } else { format!(" ({class})") })).small().color(if old { pal.warn } else { pal.good }));
                        }
                        None => {
                            ui.label(RichText::new("never").small().color(pal.warn));
                        }
                    }
                    ui.label(RichText::new(*what).small().color(pal.weak));
                    ui.end_row();
                }
            });
        });
        if let Some(c) = copy {
            let ctx = ui.ctx().clone();
            self.copy_command(&ctx, c);
        }
    }

    /// Your spell book from the newest export (re-read when a new one is written; checked every few seconds).
    pub(crate) fn spellbook(&self) -> Book {
        self.memo("spellbook", 5000, |a| {
            let (Some(eq), Some(prefix)) = (game::find_eq_dir(&a.settings.eq_dir), a.gear_prefix()) else { return Book::default() };
            read(&eq, &prefix)
        })
    }

    /// The "spells you could still get" card (Buffs & stacking).
    pub(crate) fn ui_missing_spells(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let b = self.spellbook();
        if b.time == 0 && b.missing_time == 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Tip: type /outputfile spellbook in game so the planner only suggests spells you really have scribed.").small().color(pal.weak));
                if cmd_button(ui, pal, "/outputfile spellbook") {
                    let ctx = ui.ctx().clone();
                    self.copy_command(&ctx, "/outputfile spellbook");
                }
            });
            return;
        }
        let lvl = self.cur_level();
        Self::card(ui, pal, "📖 Your spell book", pal.teal, |ui| {
            ui.label(RichText::new(format!("{} spells in your book (export {}){}", b.have.len(), ago(b.time), if b.class.is_empty() { String::new() } else { format!(", written on your {} loadout", b.class) })).small().color(pal.weak));
            if b.missing_time == 0 {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("/outputfile missingspells lists the spells you can still get.").small().color(pal.weak));
                    if cmd_button(ui, pal, "/outputfile missingspells") {
                        let ctx = ui.ctx().clone();
                        self.copy_command(&ctx, "/outputfile missingspells");
                    }
                });
                return;
            }
            let now: Vec<&(u32, String)> = b.missing.iter().filter(|x| x.0 <= lvl).collect();
            // ask the wiki where to get them (once each)
            if self.spell_src_asked != b.missing_time {
                self.spell_src_asked = b.missing_time;
                for (_, n) in &b.missing {
                    self.lookups.want(lookups::Job::Hint(hints::spell_key(n), n.clone()));
                }
            }
            let later = b.missing.len() - now.len();
            ui.label(RichText::new(format!("Missing for {}: {} you could use now, {later} for later levels (export {})", b.class, now.len(), ago(b.missing_time))).strong());
            egui::Grid::new("missing_now").num_columns(2).spacing([12.0, 3.0]).show(ui, |ui| {
                for (l, n) in &now {
                    ui.label(RichText::new(format!("{n} ({l})")).color(pal.amber));
                    let src = self.lookups.hints.get(&hints::spell_key(n));
                    match src {
                        Some(h) if !h.lines.is_empty() => {
                            let weak = pal.weak;
                            self.linked_text(ui, &h.lines.join(" "), |s| RichText::new(s).small().color(weak), pal.teal);
                        }
                        Some(_) => {
                            ui.label(RichText::new("the wiki doesn't say where - often a rare drop for Kunark-era spells").small().color(pal.weak));
                        }
                        None => {
                            ui.label(RichText::new("looking it up...").small().color(pal.weak));
                        }
                    }
                    ui.end_row();
                }
            });
            if later > 0 {
                egui::CollapsingHeader::new(RichText::new(format!("Later ({later})")).small()).id_salt("missing_later").show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (l, n) in b.missing.iter().filter(|x| x.0 > lvl) {
                            let r = ui.label(RichText::new(format!("{n} ({l})")).small().color(pal.weak));
                            if let Some(h) = self.lookups.hints.get(&hints::spell_key(n)).filter(|h| !h.lines.is_empty()) {
                                r.on_hover_text(h.lines.join(" "));
                            }
                        }
                    });
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_exports() {
        let v = parse("1\tLifetap\r\n43\tDenon's Desperate Dirge\n255\tZephyr: Toxxulia\n");
        assert_eq!(v.len(), 3);
        assert_eq!(v[1], (43, "Denon's Desperate Dirge".to_string()));
        let d = std::env::temp_dir().join(format!("eqlbook_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("Aylia_freeport-SHD-Spellbook.txt"), "1\tLifetap\n43\tDenon's Desperate Dirge VIII\n").unwrap();
        std::fs::write(d.join("Aylia_freeport-SHD-MissingSpells.txt"), "47\tLife Leech\n").unwrap();
        let b = read(&d, "Aylia_freeport");
        assert_eq!(b.class, "SHD");
        assert!(b.have.contains("denon's desperate dirge"));
        assert_eq!(b.missing, vec![(47, "Life Leech".to_string())]);
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod live {
    #[test]
    #[ignore]
    fn plan_with_real_book() {
        let b = super::read(std::path::Path::new("/mnt/user-data/uploads/Everquest Legends"), "Aylia_freeport");
        let c: Vec<String> = ["SHD", "BRD", "BER"].iter().map(|s| s.to_string()).collect();
        let with = crate::stacking::plan(&c, 51, &Default::default(), &mut |_: &str, _: &str| None, &[], Some(&b.have));
        let without = crate::stacking::plan(&c, 51, &Default::default(), &mut |_: &str, _: &str| None, &[], None);
        let d = crate::stackrules::db();
        println!("book {} spells; plan {} spells/{} songs with book vs {}/{} without", b.have.len(), with.spells.len(), with.songs.len(), without.spells.len(), without.songs.len());
        println!("unscribed: {:?}", with.unscribed.iter().map(|u| format!("{} ({})", d.list[u.0].sp.n, u.1)).collect::<Vec<_>>());
    }
}
