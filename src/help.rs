//! ❓ Help & glossary: what every source, word, icon and colour in the app means, and what each
//! screen is for. Opened with the ❓ button, F1, or the "?" on any screen.

use super::*;

pub struct Entry {
    pub icon: &'static str,
    pub term: &'static str,
    pub text: &'static str,
}

const fn e(icon: &'static str, term: &'static str, text: &'static str) -> Entry {
    Entry { icon, term, text }
}

pub const SECTIONS: &[(&str, &[Entry])] = &[
    (
        "Where the information comes from",
        &[
            e("📖", "EQL Wiki (eqlwiki.com)", "The fan-run wiki for EverQuest Legends itself. The main source: quests, items, NPCs, raids. Players add and fix pages all the time, and this app checks it for changes once a day."),
            e("⚒", "TAKP", "The Al'Kabor Project - a fan server that recreates classic EverQuest. Its database (AllaClone) lists where every mob spawns and what it drops in the original game. EQL is a rebuilt version of classic EQ, so TAKP is a good backup when the EQL wiki doesn't say - but EQL changed some zones and loot, so a TAKP-only location is shown in amber."),
            e("🌀", "ZAM (Allakhazam)", "The oldest EverQuest database site, covering the live game. Good for item details, quest write-ups and player comments. Item pictures in this app come from ZAM (they are built into the program, nothing is downloaded while you play)."),
            e("🏰", "P99 Wiki", "The Project 1999 wiki - another classic-EverQuest fan server. Very detailed write-ups of classic quests and zones. Links open the faster mirror at p99.funcamp.net (same pages as wiki.project1999.com)."),
            e("🐸", "EQProgression", "eqprogression.com - written guides for every 1.0 epic, Kunark quests and an EverQuest Legends section (quests, AAs, systems). Quests link straight to their guide; other names open a search there. The helper also checks it for updated guides."),
            e("🔗", "Source buttons (site icons)", "The little site icons next to a quest, item or NPC open it on that site. Boxed and full-colour: the helper knows the exact page. Faded with no box: it opens a search there instead. Right-click any name for the same list with words."),
            e("☑", "Checklist", "A community quest checklist built into this app."),
            e("📊", "Your own log", "What you've actually seen in game: what you looted, from whom, your drop rates, kills and experience. Read from your EverQuest log file."),
            e("✔", "Sources agree / disagree", "When the EQL wiki and TAKP both give a location and they're close together, it's shown green (\"agree\"). When they're far apart you get \"⚠ sources disagree\" - the EQL wiki spot is used and the other is shown dashed on the map."),
        ],
    ),
    (
        "Game words",
        &[
            e("📍", "/way", "A waypoint command: paste \"/way 123, -456\" in the game's chat box and an arrow points you there. Buttons with 📍 copy one for you."),
            e("📍", "/loc", "Type /loc in game to print where you are. With your log watched, the app puts you on the map."),
            e("📜", "/log on", "Turns on the game's log file (it stays on). Almost everything this app knows comes from the log."),
            e("👤", "/who", "Lists players in the zone - including yourself, with your level and classes. The app reads your level and class combo from it."),
            e("📋", "/outputfile inventory", "Writes a file listing everything in your bags, bank, Dragon's Hoard and Tradeskill Depot. The app reads it to know what you're carrying."),
            e("📋", "/outputfile faction", "Writes your faction standings to a file, so quests can check their faction requirements."),
            e("🐉", "Dragon's Hoard / Tradeskill Depot", "Extra EQL storage. Open them before /outputfile inventory, or items in them don't show up in the file."),
            e("🎁", "Loot filter", "The game's rules for each item: keep, never loot, sell, or store. Saved per character in your userdata folder. The app warns you if a quest item is set to be sold or left behind, and can write a merge file to fix that."),
            e("✨", "Motes / Fragments of Potential", "EQL upgrade currency. Ten ranks, from Infinitesimal up to Infinite. Spent to raise an item's tier (+1, +2 ...). Fragments are worth more points per rank."),
            e("➕", "Item tiers (+1 ... +10)", "How far an item has been upgraded with motes. Merging duplicate copies also adds upgrade points."),
            e("⚔", "Awakened / Adaptive / Fused / Refined", "EQL difficulty tiers for zone instances (1 to 4). Harder tiers drop better gear."),
            e("⏳", "Lockout", "After killing a raid boss you can't loot it again until the weekly reset (Tuesday 8 AM Pacific). Personal instances have their own timers."),
            e("🏆", "Achievements", "Type /outputfile achievements in game - the Achievements & keys tab reads the file it writes. Zone keys (Plane of Sky islands, Charasis, Veeshan's Peak, Sebilis...) are achievements in EQL, so they are listed there too. Achievements you finish later show up from your log with ✨ until you export again."),
            e("🚪", "Instance (Solo / Multiplayer / door)", "How a raid or zone instance was started. Some start by hailing a voidling and saying \"danger\", others by clicking the zone's instance door. The helper spots both from your log (\"creating instance ...\" then \"You have entered ...\") and tags boss kills with Solo, Multiplayer or Instance."),
            e("⚒", "Trivial", "The skill at which a recipe stops giving skill-ups. Below it you can still fail; at or above it you almost always succeed but learn nothing."),
            e("🎓", "Success chance", "EverQuest's formula: below trivial 68 it's skill - trivial + 66 %, otherwise skill - 0.75 x trivial + 51.5 %, always between 5% and 95%. Stats don't change success; INT or WIS (STR for smithing, DEX for fletching) raise the chance of a skill-up."),
            e("👑", "Epic 1.0", "Each class's long, famous quest for its signature weapon."),
            e("🎯", "Class combo", "EQL lets you combine classes (e.g. Shadow Knight / Bard / Berserker). Quests for any of your classes get a 🎯."),
        ],
    ),
    (
        "Steps, icons and colours",
        &[
            e("💬", "TALK", "Find the NPC, target them and say Hail (press H). Click the [words in brackets] in their reply."),
            e("✋", "GET", "Collect an item. The line below says how: kill, buy, forage, craft or reward."),
            e("🎁", "HAND IN", "Give items to the NPC: drag the item onto them (or open trade), add up to 4 items, click Give."),
            e("⚔", "KILL", "A mob to kill. Its spawn point and your own drop rate are shown when known."),
            e("👉", "What to do", "The plain-English line under each step: the whole step in one sentence."),
            e("✔", "Ticked automatically", "Steps tick themselves when you loot the item, it shows up in an inventory scan, or the NPC speaks to you or hands you something (from your log)."),
            e("🎨", "Green / amber / red", "Green = confirmed or ready. Amber = probably right but only one source, or needs a look. Red = a problem or a guess."),
            e("📝", "Notes", "Your own notes on any quest or step. Only you see them."),
            e("📌", "My pins", "Your own map markers. Right-click the map to add one."),
            e("👤", "Your spot", "Right-click an NPC or mob > \"I'm standing at it\" saves your last /loc as its location. Your spot then wins over every source - on the map, in steps and on the overlay."),
            e("✏", "Fix a step", "Right-click a step's text > Fix this step: reword it, hide it if it isn't needed, or report what's wrong. Reports go to eql_step_reports.txt next to the program."),
            e("↶", "Undo", "Steps ticked automatically show \"undo\" next to them, in case the log fooled the app."),
            e("◀", "Back / forward", "The ◀ ▶ buttons, your mouse's side buttons or Alt+arrow keys step back through the screens and quests you looked at."),
            e("🖥", "Overlay", "The see-through window over the game: your current step for each tracked quest, exactly what to get in this zone with waypoints, experience per hour, timers and your next tradeskill combine. Pick what it shows under Settings > Overlay."),
            e("✨", "Spell timers", "On the overlay: mez, charm, root, snare, fear, stun, DoTs, debuffs and buffs you cast, counting down. Durations come from the EQL wiki (scaled to your level where it gives a range) and are corrected by what your log shows when a spell wears off. Red + chime when a mez/charm/root is about to break or was resisted. Turn kinds or single spells off under Settings > Overlay."),
            e("⏱", "Ticks", "EverQuest counts buffs down on a server-wide 6-second tick, not from when your spell landed - an N-tick spell ends on the N-th tick after it lands, so between (N-1)x6 and Nx6 seconds. The app learns the tick rhythm from DoT damage and wear-off messages and snaps timers to it; until then a timer shows ~ (could be up to 3 seconds off)."),
            e("🖱", "Right-click", "Right-click any item, NPC, mob, zone or quest name to open it in the EQL Wiki, ZAM, P99, TAKP or EQProgression, copy it, or find it in this app. Hover for a quick summary."),
        ],
    ),
    (
        "What the little icons mean",
        &[
            e("🏦", "Take out of storage", "The item is in your bank, Dragon's Hoard or Tradeskill Depot - get it out before the hand-in."),
            e("📦", "Get / inventory export", "On a step: collect this item. Elsewhere: your /outputfile inventory file."),
            e("✋", "Get", "Collect this item (loot, buy or make it)."),
            e("💬", "Talk", "Hail the NPC and say the words in the step."),
            e("🎁", "Hand in", "Give the item(s) to the NPC."),
            e("⚔", "Kill", "Hunt the mob (or what drops the item) and loot it. Also the Warrior class icon."),
            e("🌿", "Forage", "Use the Forage skill in that zone. Also the Druid class icon."),
            e("✨", "Ground spawn", "Pick it up off the ground at set spots."),
            e("💰", "Buy / coin", "A vendor sells it - or coin you looted or got from selling."),
            e("⚒", "Craft / Tradeskill Depot", "Make it with a tradeskill combine - or it's in your Tradeskill Depot."),
            e("🎒", "Bags", "Carried in your bags."),
            e("🏰", "Bank / town", "In your bank. On a trip plan: a town errand. Also zone access & key quests."),
            e("🐉", "Dragon's Hoard", "In your Dragon's Hoard. Also the Iksar class quests."),
            e("🗝", "Key ring", "On your key ring."),
            e("🌟", "New", "The first time you've looted this item."),
            e("★", "Named / tracked", "A named mob, or a quest you're tracking."),
            e("👑", "Epic", "An epic quest."),
            e("💎", "Ring / Exaltation", "Di'Zok ring quests, or Exaltations."),
            e("⚠", "Problem", "Something needs fixing: loot filter, storage or missing data."),
            e("📍", "Location", "Click to copy the /way command."),
        ],
    ),
    (
        "The screens",
        &[
            e("🏠", "Home", "Everything at a glance (who you are, tracked quests, where to go next, what's needed in your zone, problems), plus the EQL patch notes."),
            e("📜", "Quests", "Every quest step by step with what to do, where, and links; quest drops by zone; the trip planner; Plane of Sky; achievements and keys. ★ Track a quest to follow it everywhere."),
            e("🎒", "Items", "Quest items you're holding (from your /outputfile inventory), spare quest items you can sell or bank, your loot history, and drop rates from your own kills."),
            e("👤", "Character", "Level, experience and AAs; gear loadouts and the gear optimizer; buffs & spell stacking; Motes and Fragments of Potential; factions; tradeskills."),
            e("⚔", "Combat", "Damage meter, fight history with full breakdowns, kill tracker, and raid/instance lockouts."),
            e("🗺", "World", "Your game's own zone maps with quest pins, the 1-55 leveling route, and game time & timers."),
            e("⚒", "Tradeskills", "Your skill in each tradeskill (from your log, or type it in), the best next combines using what you already carry, where to buy, forage or farm the rest, and the classic skill-up route. Kunark-era recipes only."),
            e("⚙", "Settings", "Game folders, the setup checklist, look and feel, alerts and quest-data updates."),
            e("🔍", "Ctrl+K", "Find in App: search what's already in EQL Helper - quests, items, NPCs, mobs, zones, spells, every screen."),
            e("📖", "Ctrl+Shift+K", "Search Wiki: look something up on eqlwiki.com without leaving the app. You get a list of matching pages; click one to open it in your browser."),
        ],
    ),
];

impl App {
    /// A small "?" that opens the help at a topic.
    pub(crate) fn help_q(&self, ui: &mut egui::Ui, topic: &str, short: &str) {
        let r = ui.add(egui::Button::new(RichText::new("❓").small()).frame(false)).on_hover_text(format!("{short}\n\nClick for the full help & glossary"));
        if r.clicked() {
            *self.ent_jump.borrow_mut() = Some(home::Jump::Help(topic.to_string()));
        }
    }

    pub(crate) fn ui_help_window(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.help_open = !self.help_open;
        }
        if !self.help_open {
            return;
        }
        let pal = self.pal;
        let mut open = true;
        egui::Window::new(RichText::new("❓ Help & glossary").strong().size(17.0))
            .open(&mut open)
            .default_size([640.0, 560.0])
            .default_pos(ctx.screen_rect().center() - egui::vec2(320.0, 290.0))
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("🔍");
                    let te = ui.add(egui::TextEdit::singleline(&mut self.help_topic).hint_text("type to search: TAKP, /way, motes...").desired_width(260.0));
                    // ready to type as soon as it opens
                    if self.help_focus {
                        te.request_focus();
                        self.help_focus = false;
                    }
                    if !self.help_topic.is_empty() && ui.small_button("✖ Clear").clicked() {
                        self.help_topic.clear();
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Everything here is read from files the game writes and from public websites - nothing touches the game itself.").small().color(pal.weak));
                    if ui.small_button("🐞 Report a problem").on_hover_text("Opens a new GitHub issue with your app version and recent errors filled in - you can edit it all before sending").clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(errlog::report_url()));
                    }
                });
                ui.separator();
                let needle = self.help_topic.trim().to_lowercase();
                egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                    let mut any = false;
                    for (title, entries) in SECTIONS {
                        let shown: Vec<&Entry> = entries.iter().filter(|e| needle.is_empty() || e.term.to_lowercase().contains(&needle) || e.text.to_lowercase().contains(&needle) || title.to_lowercase().contains(&needle)).collect();
                        if shown.is_empty() {
                            continue;
                        }
                        any = true;
                        ui.add_space(4.0);
                        ui.label(RichText::new(*title).strong().size(15.0).color(pal.accent));
                        for en in shown {
                            // the entry for the screen you came from: highlighted and scrolled to
                            let here = self.help_jump.as_deref().map(|j| !j.is_empty() && (en.term.eq_ignore_ascii_case(j) || title.eq_ignore_ascii_case(j))).unwrap_or(false) && needle.is_empty();
                            let frame = if here { egui::Frame::none().fill(pal.accent.linear_multiply(0.15)).rounding(6.0).inner_margin(4.0) } else { egui::Frame::none() };
                            let r = frame.show(ui, |ui| ui.horizontal_top(|ui| {
                                match sources::site_by_label(en.term) {
                                    Some(src) => {
                                        ui.add(sources::site_image(ui.ctx(), src, 18.0, true));
                                    }
                                    None => {
                                        ui.label(RichText::new(en.icon).size(15.0));
                                    }
                                }
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(en.term).strong().color(pal.item));
                                    ui.label(en.text);
                                });
                            }));
                            if here && !self.help_scrolled {
                                r.response.scroll_to_me(Some(egui::Align::TOP));
                                self.help_scrolled = true;
                            }
                            ui.add_space(3.0);
                        }
                    }
                    if !any {
                        ui.label(RichText::new("Nothing matches - try a shorter word.").color(pal.weak));
                    }
                });
            });
        if !open {
            self.help_open = false;
            self.help_jump = None;
        }
    }
}

/// How many times a screen's tip shows before it hides itself.
pub const TIP_VIEWS: u32 = 5;

impl App {
    /// One line under the tabs saying what this screen is for, with a "?" into the glossary.
    pub(crate) fn screen_help(&mut self, ui: &mut egui::Ui) {
        if !self.settings.tips {
            return;
        }
        // each screen's tip shows the first few times you open it, then gets out of the way
        // (the ❓ button at the top always has the full help)
        let key = format!("{:?}", self.tab);
        if self.settings.tip_views.get(&key).copied().unwrap_or(0) > TIP_VIEWS {
            return;
        }
        let (t, topic) = match self.tab {
            Tab::Home => ("Your session at a glance. Hover any name for a summary; right-click it to open it in the wiki or other sources.", "Home"),
            Tab::Quests => ("Pick a quest on the left. Each step has a 👉 plain-English line; 📍 copies a /way; right-click any name for the wiki, ZAM, TAKP...", "Steps"),
            Tab::Route => ("A leveling route through your quests, zone by zone.", "Leveling"),
            Tab::Trip => ("Everything your tracked quests need, ordered as one trip.", "Trip"),
            Tab::Map => ("Your game's own maps. Click to copy a /way, right-click to add your own 📌 pin, drag to move, wheel to zoom.", "pins"),
            Tab::Drops => ("Drop rates counted from your own log - by item (every mob that drops it, best first), by mob or by zone.", "Your own log"),
            Tab::Stacking => ("Your spells (cast, procs, clickies, songs) that were blocked by another spell or overwritten by one - and which pairings keep happening.", "Spells"),
            Tab::Fight => ("Live damage meter: who did what to the mob you're fighting, with every attack and spell. Your stay in this zone is summed up on top.", "DPS"),
            Tab::Fights => ("Every fight you've had, with the full breakdown. Rebuild from your logs to fill in the past.", "DPS"),
            Tab::Kills => ("Every mob you've fought: kills, deaths, time to kill, your DPS and what they dropped.", "DPS"),
            Tab::Session => ("What you've earned since you logged in: coin, motes, fragments, experience, AA, kills and the last things you looted - plus your earlier sessions.", "session"),
            Tab::Spawns => ("When the named mobs you've killed can be back: the wiki's respawn time, the shortest gap you've seen, or your own. Click a time to change it.", "DPS"),
            Tab::Optimizer => ("The best gear you own for the classes you're on, slot by slot, scored with your own stat weights. Hover an item for its stats.", "Inventory"),
            Tab::Gear => ("What each loadout wears. Swap loadout in game, /who, then /outputfile inventory and it's recorded here.", "Inventory"),
            Tab::Potential => ("Motes and Fragments of Potential: what you've looted, how fast, where from, and the upgrades you've made.", "Motes"),
            Tab::Lockouts => ("Raid and instance lockouts. Weekly raids reset Tuesday 8 AM Pacific.", "Lockout"),
            Tab::Reincarnation => ("Plan your reincarnations: every class to rank 3 in as few, cheap runs as possible, each with a trio that can heal and kill. Your history comes from your log (fix it with − / + if logging was off); race priorities, unlocks and what counts as healing are yours to change.", "Reincarnation"),
            Tab::LogSearch => ("Search everything in your logs, archives too: what someone said, a mob, an item. Filter by chat type, who said it and when; click a line to read the lines around it. Coloured like your game's chat.", "Log search"),
            Tab::Crawls => ("Your Dungeon Crawls compared: experience, motes and loot per hour by zone and difficulty, near your level - plus your Reincarnation Token progress.", "session"),
            Tab::Tradeskills => ("Pick a tradeskill: what to make next at your skill using what you have, where to get the rest, and the classic skill-up route.", "Tradeskills"),
            Tab::Character => ("Your level, classes, experience, motes and gear - from your log (/who) and inventory export.", "Motes"),
            Tab::Factions => ("Your faction standings from /outputfile faction, plus changes seen in your log.", "faction"),
            Tab::Achievements => ("Your achievements and zone keys (EQL stores keys as achievements) from /outputfile achievements, plus new ones from your log. Right-click one to look it up.", "Achievements"),
            Tab::Timers => ("Norrath time and alarms for day/night spawns.", "Timers"),
            Tab::Checklist => ("The community quest checklist.", "Checklist"),
            Tab::Log => ("Settings. Start with the setup checklist - every line has a fix button.", "Settings"),
            Tab::Spares => ("Quest items you hold that no quest of yours still needs: safe to sell, destroy or give away.", "Inventory"),
            Tab::Exalts => ("Your Exaltations and the effects still locked in your items. Search by name or by what it does (spell haste, life tap...).", "Exaltation"),
            Tab::History => ("Everything you've looted, newest first: when, from what, where, and what happened to it - kept, sold, stored, merged into a collection or destroyed.", "Inventory"),
            Tab::Sky => ("Plane of Sky: the islands, keys and the class tests, with what you have.", "Sky"),
            _ => ("Quest items you're holding: which quest uses each, who to give it to. Right-click an item for the wiki and other sources.", "Inventory"),
        };
        let pal = self.pal;
        ui.horizontal_wrapped(|ui| {
            crate::heraldry::label(ui, RichText::new(format!("💡 {t}")).small().color(pal.weak));
            if ui.add(egui::Button::new(RichText::new("❓ more").small().color(pal.accent)).frame(false)).on_hover_text("Help for this screen, and what everything means (also the ❓ button at the top)").clicked() {
                // everything listed, this screen's entry highlighted; the search box starts empty
                self.help_topic.clear();
                self.help_jump = Some(topic.to_string());
                self.help_scrolled = false;
                self.help_focus = true;
                self.help_open = true;
            }
            if ui.add(egui::Button::new(RichText::new("✖").small().color(pal.weak)).frame(false)).on_hover_text("Hide this screen's tip").clicked() {
                self.settings.tip_views.insert(key.clone(), TIP_VIEWS + 1);
                self.save_settings();
            }
            if ui.add(egui::Button::new(RichText::new("hide all tips").small().color(pal.weak)).frame(false)).on_hover_text("Turn back on in Settings > Display").clicked() {
                self.settings.tips = false;
                self.save_settings();
            }
        });
    }
}

impl App {
    /// "What's new" - this version's release notes; opens by itself once after an update.
    pub(crate) fn ui_whatsnew(&mut self, ctx: &egui::Context) {
        if !self.whatsnew_open {
            return;
        }
        let pal = self.pal;
        let mut open = true;
        let mut ok = false;
        egui::Window::new(RichText::new(format!("✨ What's new in EQL Helper {}", selfupdate::VERSION)).strong().size(17.0))
            .open(&mut open)
            .collapsible(false)
            .default_width(560.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    // just this version's notes; earlier versions folded away below
                    let (latest, earlier) = release_sections(include_str!("../RELEASE_NOTES.md"));
                    // a bullet's wrapped lines start with two spaces: join them back up
                    let mut paras: Vec<String> = Vec::new();
                    for l in latest.lines().skip(1) {
                        if l.starts_with("  ") && !l.trim().is_empty() {
                            if let Some(last) = paras.last_mut() {
                                last.push(' ');
                                last.push_str(l.trim());
                                continue;
                            }
                        }
                        paras.push(l.trim_end().to_string());
                    }
                    for t in paras {
                        if t.is_empty() {
                            ui.add_space(4.0);
                        } else if let Some(b) = t.strip_prefix("- ") {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("•").color(pal.accent));
                                ui.label(b);
                            });
                        } else {
                            ui.label(RichText::new(t).strong());
                        }
                    }
                    if !earlier.trim().is_empty() {
                        ui.add_space(6.0);
                        egui::CollapsingHeader::new(RichText::new("Earlier versions").small().color(pal.weak)).id_salt("whatsnew_earlier").show(ui, |ui| {
                            for l in earlier.lines() {
                                if l.starts_with("EQL Helper ") {
                                    ui.add_space(4.0);
                                    ui.label(RichText::new(l).strong());
                                } else if !l.trim().is_empty() {
                                    ui.label(RichText::new(l.trim()).small().color(pal.weak));
                                }
                            }
                        });
                    }
                });
                ui.separator();
                if ui.button(RichText::new("Got it").strong()).clicked() {
                    ok = true;
                }
            });
        if !open || ok {
            self.whatsnew_open = false;
            if self.settings.seen_version != selfupdate::VERSION {
                self.settings.seen_version = selfupdate::VERSION.to_string();
                self.save_settings();
            }
        }
    }
}

/// The release notes split into the newest version's section and everything older.
/// Each version starts with a line "EQL Helper x.y.z".
pub fn release_sections(notes: &str) -> (String, String) {
    let mut starts: Vec<usize> = Vec::new();
    let mut pos = 0;
    for l in notes.split_inclusive('\n') {
        if l.starts_with("EQL Helper ") {
            starts.push(pos);
        }
        pos += l.len();
    }
    match starts.get(1) {
        Some(&second) => (notes[..second].trim_end().to_string(), notes[second..].to_string()),
        None => (notes.trim_end().to_string(), String::new()),
    }
}

#[cfg(test)]
mod notes_tests {
    #[test]
    fn newest_section_only() {
        let (a, b) = super::release_sections("EQL Helper 1.2\n\n- new\n\nEQL Helper 1.1\n\n- old\n");
        assert_eq!(a, "EQL Helper 1.2\n\n- new");
        assert!(b.starts_with("EQL Helper 1.1"));
        let (a, b) = super::release_sections("EQL Helper 1.0\n- only\n");
        assert!(a.contains("only") && b.is_empty());
    }
}
