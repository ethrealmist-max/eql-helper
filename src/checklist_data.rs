//! Data from the "EQL Quest Drop Checklist" (Greenmist, Monk shackles + Whistling Fists,
//! Epic 1.0, Di'Zok rings). Line format: zone|tag|text|note  (epic lines start with a
//! continent code: C|zone|tag|text|note). {x2} = needed twice, {sh} = shared with another quest.
//! Sources: eqlwiki.com (Epic 1.0 Checklist by Zones, Crusader's Tests, Monk Shackle Quests,
//! Visceral Dagger) plus Allakhazam for Tynnonium, Whistling Fists and some Dalnir details.

pub const GREEN: &str = r#"East Cabilis|Newbie|Turn in Guild Summons to Arch Duke Xog|Receive Pawn’s Khukri
East Cabilis|Newbie|Pawn’s Khukri (reward; needed for #1)|
East Cabilis|#1 Pawn|Get Sarnak Head Pack from Lord Gikzic|Combine the 4 heads in the pack BEFORE turning in
Lake of Ill Omen|#1 Pawn|Sarnak Whelp Head (1 of 4)|Drop from a Sarnak Hatchling
Lake of Ill Omen|#1 Pawn|Sarnak Whelp Head (2 of 4)|Drop from a Sarnak Hatchling
Lake of Ill Omen|#1 Pawn|Sarnak Whelp Head (3 of 4)|Drop from a Sarnak Hatchling
Lake of Ill Omen|#1 Pawn|Sarnak Whelp Head (4 of 4)|Drop from a Sarnak Hatchling
East Cabilis|#1 Pawn|Turn in Full Pack of Sarnak Heads + Pawn’s Khukri|Receive Knave’s Khukri
East Cabilis|#1 Pawn|Knave’s Khukri (reward; needed for #2)|
East Cabilis|#2 Pain|Get Page Ten from Lord Gikzic|Accept the "retrieve the tome" task
Swamp of No Hope|#2 Pain|Tome Binder|Froglok Raiders at the bandit camp; spawn about 8pm game time. Spawns near 2275,-193 and 2390,293
Swamp of No Hope|#2 Pain|Page One of a Tome (Origins of Pain)|Froglok Raider
Swamp of No Hope|#2 Pain|Page Two of a Tome (Origins of Pain)|Froglok Raider
Swamp of No Hope|#2 Pain|Page Three of a Tome (Origins of Pain)|Froglok Raider
Swamp of No Hope|#2 Pain|Page Four of a Tome (Origins of Pain)|Froglok Raider
Swamp of No Hope|#2 Pain|Page Five of a Tome (Origins of Pain)|Froglok Raider
Swamp of No Hope|#2 Pain|Page Six of a Tome (Origins of Pain)|Froglok Raider
Swamp of No Hope|#2 Pain|Page Seven of a Tome (Origins of Pain)|Froglok Raider
Swamp of No Hope|#2 Pain|Page Eight of a Tome (Origins of Pain)|Froglok Raider
Swamp of No Hope|#2 Pain|Page Nine of a Tome (Origins of Pain)|Froglok Raider
East Cabilis|#2 Pain|Combine 10 pages in binder, turn in Magically Locked Tome + Knave’s Khukri|Receive Squire’s Khukri
East Cabilis|#2 Pain|Squire’s Khukri (reward; needed for #3)|
Kurn’s Tower|#3 Suffering|Glowing Skull|Greater Scalebone, Lesser Charbone or Lesser Icebone Skeleton. Temporary item: lost on logout. Hand in to Lord Korzin
East Cabilis|#3 Suffering|Turn in Glowing Skull + Squire’s Khukri to Lord Korzin|Receive Knight’s Khukri
East Cabilis|#3 Suffering|Knight’s Khukri (reward; needed for #4)|
Warsliks Wood|#4 Zealot|Find the iksar knight (Grizzle)|If not at Cabilis gate, kill "a forest giant" at the fort (about -960,1090) to release him
Warsliks Wood|#4 Zealot|Misscribed Gate|A Forest Giant Sapling
Warsliks Wood|#4 Zealot|Misscribed Lifetap|A Forest Giant Sapling
Warsliks Wood|#4 Zealot|Scroll in a Bottle (ground spawn)|Swim in the NW corner near 4235,4220
Vendor / Any Zone|#4 Zealot|Shovel (buy)|Give all four items to the knight for the Chalp Diagram
East Cabilis|#4 Zealot|Turn in Chalp Diagram + Knight’s Khukri to Lord Qyzar|Receive Zealot’s Khukri
East Cabilis|#4 Zealot|Zealot’s Khukri (reward; needed for #5)|
East Cabilis|#5 Betrayal|Talk to Lord Qyzar, then the Iksar crusader (bottom of west tower, about 1010,-100)|Receive Coin
Firiona Vie|#5 Betrayal|Give Coin to Tracker Azeal when he kneels at the boulder|He walks out about 9pm game time; kneels near -2560,-1520. Turns into Hero Goxnok
Firiona Vie|#5 Betrayal|Charasis Tome|Kill a drachnid spy near the Drolvarg tunnel (667,-1769)
Firiona Vie|#5 Betrayal|Charasis Tome Copy|Kill Hero Goxnok (he harm-touches; bring a pet)
East Cabilis|#5 Betrayal|Turn in both tomes + Zealot’s Khukri to Lord Qyzar|Receive Crusader’s Khukri
East Cabilis|#5 Betrayal|Crusader’s Khukri (reward; needed for #6)|
East Cabilis|#6 Hero|Ask Lord Qyzar "What of the visceral dagger?"|Qyzar stands on the parapet one level up (about +1005,-150). Dagger steps below use Allakhazam names and locations; verify in-game
Dalnir|#6 Hero|Dagger Hilt|A wry kly imprecator, 2nd-floor shackle room (EQL wiki: about 259,-887). Each imprecator drops only its own piece
Dalnir|#6 Hero|Sharp Metal Shard|A shy kly imprecator at the church altar, 3rd floor (about +205,-610,-190). Rare; can take hours
Dalnir|#6 Hero|Jagged Metal Shard|A sly kly imprecator in the lab room, 3rd floor (about +10,-155,-180). Placeholder stands near the lab table
Dalnir|#6 Hero|Forged Hammer of Dalnir|Undead Blacksmith, 3rd floor (common)
Dalnir|#6 Hero|Combine 3 dagger pieces + hammer in the forge just before the Kly Overseer room|Makes The Visceral Dagger; parts are consumed
East Cabilis|#6 Hero|Turn in The Visceral Dagger + Crusader’s Khukri|Receive Hero’s Khukri
East Cabilis|#6 Hero|Hero’s Khukri (reward; needed for #7)|
Kaesora|#7 Lord|Scroll I {sh}|Failed crypt raider. Needed again for Whistling Fists (it has its own box).
City of Mist|#7 Lord|Scroll II {sh}|Spectral Courier. Needed again for Whistling Fists (it has its own box).
City of Mist|#7 Lord|Scroll III {sh}|Spectral Courier. Needed again for Whistling Fists (it has its own box).
City of Mist|#7 Lord|Scroll IV {sh}|Spectral Courier. Needed again for Whistling Fists (it has its own box).
Castle Mistmoore|#7 Lord|Scroll V {sh}|A dark librarian (room 19). Needed again for Whistling Fists (it has its own box).
Castle Mistmoore|#7 Lord|Scroll VI {sh}|A dark ass’t librarian (room 23). Needed again for Whistling Fists (it has its own box).
Temple of Droga|#7 Lord|A Bone Key {sh}|Goblin penkeeper / penmaster (also in Frontier Mountains). Needed again for Whistling Fists (it has its own box).
Temple of Droga|#7 Lord|A Bone Necklace {sh}|Goblin penkeeper / penmaster (also in Frontier Mountains). Needed again for Whistling Fists (it has its own box).
Temple of Droga|#7 Lord|A Stone Key {sh}|Goblin penkeeper / penmaster (also in Frontier Mountains). Needed again for Whistling Fists (it has its own box).
Temple of Droga|#7 Lord|Give 3 keys to an enslaved iksar {sh}|Receive Coarse Iron Needle. Placeholder: "an iksar slave". Needed again for Whistling Fists (it has its own box).
Temple of Droga|#7 Lord|Combine 6 scrolls + needle at the pottery wheel {sh}|Wheel at about -197,1114,-249. Makes the Stupendous Tome. Needed again for Whistling Fists (it has its own box).
East Cabilis|#7 Lord|Turn in Stupendous Tome + Hero’s Khukri to Arch Duke Xog|Receive Lord of Pain’s Khukri
East Cabilis|#7 Lord|Lord of Pain’s Khukri (reward; needed for the final forge)|
Chardok|#8 Greenmist|The History of the Greenmist|Loremaster Piza’tak or Grand Lorekeeper Kino Shai’din in the Library. Walkthrough also names Grand LoreMaster Di’Korr
East Cabilis|#8 Greenmist|Zimor → Oxyn hand-ins|History → Note to Oxyn → Bottle of Liquid Deklium
The Overthere|#8 Greenmist|Give Liquid Deklium to Alchemist Granika|Outpost, outside east wall. Spawns a Glowing Cliff Golem
The Overthere|#8 Greenmist|Chunk of Tynnonium|A Glowing Cliff Golem (pull it away from its skeleton guards)
East Cabilis|#8 Greenmist|Chunk → Oxyn → Note to Zimor → Notes from the Greenmist Tome|Hand-ins only
Lake of Ill Omen|#8 Greenmist|Hammer of 1406|Weaponsmith Ko’Zirr, hall near chancellor’s room (3 imperial escorts)
Chardok|#8 Greenmist|Greenish Metal Shard|Alchemist’s Acolyte in lower caves (walkthrough text says Apprentice Herbalist; wiki is inconsistent)
Karnor’s Castle|#8 Greenmist|Rile’s Shattered Blade|Ground item on a large wooden box by the jail area (map loc 12)
Howling Stones|#8 Greenmist|Mirror of Self-loathing|Drusella Sathir
West Cabilis|#8 Greenmist|Buy Piece of Parchment + Quill|Visar Glolith, necromancer guild
Dalnir|#8 Greenmist|Clear Forge room until a tormented tradesman spawns, give him the Mirror|Spawns Haggle Baron Dalnir
Dalnir|#8 Greenmist|Give Parchment, Quill, Rile’s Shattered Blade to Haggle Baron Dalnir|Receive Greenmist Design Pattern
Dalnir|#8 Greenmist|Forge 1: Pattern + Chunk + Hammer + Notes → Greenmist Khukri Blade|Dalnir Grand Forge
Dalnir|#8 Greenmist|Forge 2: Lord of Pain’s Khukri + Shard + Blade + Notes + Hammer → GREENMIST|Dalnir Grand Forge"#;

pub const MONK: &str = r#"East Cabilis|Dust|Turn in Guild Summons to Grand Master Glox|Lost it? The Penance quest replaces it
East Cabilis|Dust|Shackle of Dust (reward; needed for Stone)|
East Cabilis|#1 Clay|Get First Rite Pack from Master Raska|Needs Amiable Swift Tails faction
Lake of Ill Omen|#1 Clay|Goblin Scout Beads|Also Warsliks Woods or Lavastorm
Field of Bone|#1 Clay|Large Scorpion Pincer|
Swamp of No Hope|#1 Clay|Skipping Stone|From a froglok skipper; may be on player merchants
Lake of Ill Omen|#1 Clay|Sabertooth Cub Canine|
East Cabilis|#1 Clay|Combine and turn in Full First Rite Pack|Receive Shackle of Clay
East Cabilis|#1 Clay|Shackle of Clay (reward; needed for Stone)|
Field of Bone|#2 Stone|Iksar Bandit Mask (1 of 2)|Iksar bandits in the central pit or near the Kaesora entrance
Field of Bone|#2 Stone|Iksar Bandit Mask (2 of 2)|Iksar bandits in the central pit or near the Kaesora entrance
East Cabilis|#2 Stone|Turn in Dust + Clay + 2 Masks to Master Raska|Receive Shackle of Stone
East Cabilis|#2 Stone|Shackle of Stone (reward; needed for Copper)|
East Cabilis|#3 Rock|Buy Talon Southpaw book from the Court Chronicler|Optional lore (363,48)
Timorous Deep|#3 Rock|Talk to an Iksar master (Rinmark) at -5055,2790|Say "I will return the hand to Cabilis" for the Tattered Sack
Kurn’s Tower|#3 Rock|Excavator Claws|Burynai. Also Field of Bone
Warsliks Wood|#3 Rock|Intact Brutling Choppers|Skulking brutling
Oasis of Marr|#3 Rock|Torn Sash|A young ronin
Warsliks Wood|#3 Rock|Goblin Sparring Gloves|A goblin pit fighter
Timorous Deep|#3 Rock|Combine in sack, turn in to Rinmark|Receive Iksar Right Hand
Timorous Deep|#3 Rock|Give The Great Oowomp 5 gold (+5725,3120)|Spawns a dancing skeleton; say "return the hand to Cabilis" for Hand With Only a Thumb
Kurn’s Tower|#3 Rock|Withered 2.5 Inch Finger|Fingered skeleton. Combine all four in the Hand With Only a Thumb → Iksar Left Hand
Kurn’s Tower|#3 Rock|Withered 3 Inch Finger|Fingered skeleton. Combine all four in the Hand With Only a Thumb → Iksar Left Hand
Kurn’s Tower|#3 Rock|Withered 3.1 Inch Finger|Fingered skeleton. Combine all four in the Hand With Only a Thumb → Iksar Left Hand
Kurn’s Tower|#3 Rock|Withered 4 Inch Finger|Fingered skeleton. Combine all four in the Hand With Only a Thumb → Iksar Left Hand
Lake of Ill Omen|#3 Rock|Iksar Left Hand (second)|A Sarnak courier
East Cabilis|#3 Rock|Turn in 3 hands to Master Niska (not an Iksar master)|Receive Shackle of Rock
East Cabilis|#3 Rock|Shackle of Rock (reward; needed for Copper)|
Firiona Vie|#4 Copper|An Outlander’s Head|Kwinn the Outlander, rare spawn that froglogs often kill
East Cabilis|#4 Copper|Turn in Stone + Rock + Head to Master Niska|Receive Shackle of Copper
East Cabilis|#4 Copper|Shackle of Copper (reward; needed for Steel)|
East Cabilis|#5 Bronze|Talk to Niska for Tin Box (optional)|Take to Rinmark for the Empty Tin Box
Burning Woods|#5 Bronze|Radiant Meteorite|Forage
Frontier Mountains|#5 Bronze|Frontier Fool’s Gold (Gold Nugget)|Forage. The stackable, unsellable nugget is the right one
Timorous Deep|#5 Bronze|Rile’s Sand Coin|Forage
Karana (plains)|#5 Bronze|Plains Pebble|Forage
The Overthere|#5 Bronze|Petrified Redwood|Succulents, or forage in Warsliks Woods
Firiona Vie|#5 Bronze|Sulfur Stone (A Scarlet Stone)|A drolvarg scavenger
Frontier Mountains|#5 Bronze|Jade Magma|A burynai miner
Swamp of No Hope|#5 Bronze|Heart of Ice|Icebone Skeleton; also Lake of Ill Omen
Permafrost|#5 Bronze|Unholy Coldstone|A goblin priest
The Overthere|#5 Bronze|Tektite Fragment|Buy 2 Carnelians (gem vendor) for the Tektite gargoyle inside the outpost
Timorous Deep|#5 Bronze|Combine in Empty Tin Box, turn in to Rinmark|Receive Shackle of Bronze
Timorous Deep|#5 Bronze|Shackle of Bronze (reward; needed for Steel)|
Timorous Deep|#6 Steel|Talk to Rinmark for Part of a Large Key|
Dalnir|#6 Steel|Nickel Key|A coerced penkeeper, third level
Temple of Droga|#6 Steel|Copper Key|A goblin interrogator in the jail area
Temple of Droga|#6 Steel|Bronze Key (optional)|A goblin penkeeper, opens the slave cell
Frontier Mountains|#6 Steel|Combine keys in the base, turn in with Copper + Bronze Shackles to Veltar|Iksar slave in goblin caves (-2196,1664). Hail first; KOS "crazed iksar slave" eats items. Receive Shackle of Steel
Frontier Mountains|#6 Steel|Shackle of Steel (reward; needed for Tynnonium)|Also needed to hand to the Tome Keeper in Kaesora
East Cabilis|#7 Tynnonium|Trial of Agility: fight Grand Master Glox|Say "I am ready for the Trial of Agility". Drops Mark of Agility
Timorous Deep|#7 Tynnonium|Trial of Patience: Rinmark|Say "I am ready for the Trial of Patience"; kill when he becomes plain "Rinmark". Drops Mark of Patience
Kaesora|#7 Tynnonium|Trial of Mind: hand Shackle of Steel to Tome Keeper (library, 2nd floor)|Book varies; do what it asks. Reward: Mark of Mind
Dreadlands|#7 Tynnonium|Give 3 Marks to Veltar (near the Firiona Vie zoneline, ruins)|Receive Shackle of Tynnonium. Allakhazam source (classic EQ); EQL may differ
Dreadlands|#7 Tynnonium|Shackle of Tynnonium (reward; needed for Whistling Fists)|Consumed at the Old Sebilis fallen monk step
West Cabilis|Whistling Fists|Talk to Marthor (-352,-119,-52, tunnels), show Tynnonium|Shackle is returned
Howling Stones|Whistling Fists|Gandan Tailfist (278,-15,-175): Flayed Skin Tome + Satchel of Flayed Skin|Show Tynnonium; returned. Drop in from the entrance
Plane of Fear|Whistling Fists|Tell Cazic Thule "Gandan has failed in his task" → 2nd Flayed Skin Tome|Shade of Cazic Thule or a harbinger of Fear also works
The Feerrott|Whistling Fists|Human Blood|Source not listed on the wiki; try vendors or the Bazaar. Give all four to Annaelia Wylassi
The Feerrott|Whistling Fists|Jade Inlaid Coffin|Source not listed on the wiki. Give to Annaelia Wylassi (not the Crusader’s Coffin)
The Feerrott|Whistling Fists|Vial of Clear Mana|Source not listed on the wiki. Give to Annaelia Wylassi
The Feerrott|Whistling Fists|Essence Emerald|Source not listed on the wiki. Give to Annaelia Wylassi
The Feerrott|Whistling Fists|Give the 4 items to Annaelia Wylassi|Receive Resonant Bone Chips (Remains of Zan-Fi)
Field of Bone|Whistling Fists|First Half of Torn Note|Iksar bandit. Turn both halves in to Master Raska for the Ancient Thin Flute
Field of Bone|Whistling Fists|Second Half of Torn Note|Iksar bandit
Dreadlands|Whistling Fists|Charm Brother Balatin, hand him the Ancient Thin Flute|Kill the lvl 61 version: drops the second flute
Old Sebilis|Whistling Fists|Give Tynnonium to a fallen monk, kill the fallen iksar master|Drops Faintly Glowing Fist. You LOSE the shackle, so do this last
West Cabilis|Whistling Fists|Buy a Crusader’s Coffin|Sold by the mortician. Jade Inlaid Coffin is a different item
Kaesora|Whistling Fists|Scroll I {sh}|Failed crypt raider. Second set: Whistling Fists needs its own Stupendous Tome (Greenmist has its own box).
City of Mist|Whistling Fists|Scroll II {sh}|Spectral Courier. Second set: Whistling Fists needs its own Stupendous Tome (Greenmist has its own box).
City of Mist|Whistling Fists|Scroll III {sh}|Spectral Courier. Second set: Whistling Fists needs its own Stupendous Tome (Greenmist has its own box).
City of Mist|Whistling Fists|Scroll IV {sh}|Spectral Courier. Second set: Whistling Fists needs its own Stupendous Tome (Greenmist has its own box).
Castle Mistmoore|Whistling Fists|Scroll V {sh}|A dark librarian (room 19). Second set: Whistling Fists needs its own Stupendous Tome (Greenmist has its own box).
Castle Mistmoore|Whistling Fists|Scroll VI {sh}|A dark ass’t librarian (room 23). Second set: Whistling Fists needs its own Stupendous Tome (Greenmist has its own box).
Temple of Droga|Whistling Fists|A Bone Key {sh}|Goblin penkeeper / penmaster (also in Frontier Mountains). Second set: Whistling Fists needs its own Stupendous Tome (Greenmist has its own box).
Temple of Droga|Whistling Fists|A Bone Necklace {sh}|Goblin penkeeper / penmaster (also in Frontier Mountains). Second set: Whistling Fists needs its own Stupendous Tome (Greenmist has its own box).
Temple of Droga|Whistling Fists|A Stone Key {sh}|Goblin penkeeper / penmaster (also in Frontier Mountains). Second set: Whistling Fists needs its own Stupendous Tome (Greenmist has its own box).
Temple of Droga|Whistling Fists|Give 3 keys to an enslaved iksar {sh}|Receive Coarse Iron Needle. Placeholder: "an iksar slave". Second set: Whistling Fists needs its own Stupendous Tome (Greenmist has its own box).
Temple of Droga|Whistling Fists|Combine 6 scrolls + needle at the pottery wheel {sh}|Wheel at about -197,1114,-249. Makes the Stupendous Tome. Second set: Whistling Fists needs its own Stupendous Tome (Greenmist has its own box).
Trakanon’s Teeth|Whistling Fists|Stupendous Tome + Crusader’s Coffin → Crusader Vragor {sh}|Same Stupendous Tome as Greenmist #7. Each quest consumes one, so you need 2 in total. Spawns Zhaoku (lvl 59)
Trakanon’s Teeth|Whistling Fists|Thule Touched Bones|Zhaoku, east of Old Sebilis
Plane of Fear|Whistling Fists|Combine 4 items in the satchel, return satchel + 2 tomes to Cazic Thule|Items: original fists, Zan-Fi flute, Tynn bones, Zan-Fi remains. Receive Whistling Fists"#;

pub const EPIC: &str = r#"A|Cazic-Thule|MAG|4× Torn Pages of Mastery|Alligators. Alt: A Magician / Goblin Magician in Najena
A|East Karana|DRU|Fleshbound Tome {sh}|Dark Elf Corruptor (spawned enemies run fast). Ranger needs it too
A|East Karana|MAG|Rain of Karana|Tarbul Earthstrider
A|Everfrost Peaks|DRU|Chilled Tundra Root (forage) {sh}|Ranger needs it too
A|Everfrost Peaks|DRU|Chunk of Tundra|Corrupted wooly mammoth
A|Everfrost Peaks|RNG|Chilled Tundra Root (forage) {sh}|Druid needs it too
A|Everfrost Peaks|ROG|Gigantic Zweihander|Karg Icebear (roaming rare, east side). One of the 4 weapons for the Jagged Diamond Dagger (Renux no longer drops it)
A|Lake Rathetear|DRU|Clean Lakewater|A corrupted aqua goblin shaman. Placeholders are the left and right goblins of the 3 swimming at the top of the underwater tower
A|Lake Rathetear|NEC|Sir Edwin Motte QH’s Head → Kazen Fecae|Gives Symbol of the Apprentice
A|Lake Rathetear|WAR|Unjeweled Dragon Head Hilt|Ground spawn on lake floor
A|Lake Rathetear|WAR|Diamond, Jacinth, Black Sapphire|Tradeable; usually bought
A|Lavastorm Mountains|MNK|Charred Scale|Say "I challenge Eejag" to a fire sprite, kill Eejag
A|Lower Guk|MAG|Torn Page of Magi’kot pg. 3|Bloodthirsty ghoul
A|Lower Guk|ENC|Ink of the Dark|Charm a ghoul scribe, use ink vial step
A|Lower Guk|ENC|Shining Metallic Robes {x2} {sh}|The ghoul arch magus. Enchanter needs 2; the Rogue epic needs one too (3 total if you do both)
A|Lower Guk|MNK|The Idol|Raster of Guk
A|Lower Guk|ROG|Mithril Two-Handed Sword|The froglok king. One of the 4 weapons for the Jagged Diamond Dagger
A|Nektulos Forest|PAL|Tainted Darksteel Shield|Kirak Vil
A|Neriak Third Gate|ROG|Stained Parchment Bottom|Pickpocket Tani N’Mar
A|Ocean of Tears|BRD|Alluring Horn|Quag Maelstrom on seafury island (any cyclops can be the placeholder). The wiki calls it optional; EQProgression lists it as a required step (leads to the Note to Forpar Fizfla)
A|Ocean of Tears|DRU|Ocean of Tears Seavines|Corrupted seafury cyclops
A|Ocean of Tears|ROG|Robe of the Oracle|Oracle of K’Arnon (lvl 40, always drops, 2 hr respawn; tradable)
A|Ocean of Tears|WAR|Ancient Sword Blade (Option 1, recommended)|Kill Denkin Strongpick (about 30K HP, lvl 55, always drops). Skips the Block, Keg and Rebreathers
A|Ocean of Tears|WAR|Option 2: turn in Block of Permafrost, Keg of Vox Tail Ale, 2 Rebreathers|To Denken Strongpick
A|Permafrost|BST|Totem of the Ice Bear|Trigger and kill the Icebound Spirit
A|Permafrost|WAR|Block of Permafrost (Option 2 only)|Ice Giants. Only needed if you hand items to Denken Strongpick instead of killing him
A|Permafrost|WAR|Heart of Frost|Goblin wizards
A|Qeynos Catacombs|ENC|Empty Ink Vial|Reania Jukle (quest supply, not a drop)
A|Rathe Mountains|SHD|Drake Spine|Rharzar
A|Rathe Mountains|BRD|Onyx Drake Gut|Blackwing
A|Rathe Mountains|DRU|Ancient Rock|Corrupted hill giant
A|Rathe Mountains|SHM|Envy + Woe|Glaron the Wicked
A|Rathe Mountains|SHM|Marr’s Promise|Tabien the Goodly
A|South Karana|MAG|Pegasus Feather Cloak|Quillmane. Alt: Keeper of Souls, Plane of Sky
A|South Karana|BRD|Solusek Mining Company Invoice|Ask Baenar Swiftsong "what doll"
A|South Ro|BRD|(No drop needed in this zone)|Torch of Ro comes from the quest sequence
K|Old Sebilis|BRD|Undead Dragongut Strings|Trakanon (Trakanon’s lair). Or give the Mystical Lute Body to An Undead Bard if one spawns there after Trakanon dies, kill the bard, then kill the Trakanon it spawns (always drops the strings)
A|Lake Rathetear|CLR|Lord Bergurgle’s Crown|Lord Bergurgle: rare, in an underwater tunnel at the top of the tower; placeholder is the middle of three goblins; 24 min respawn; always drops
A|Lake Rathetear|CLR|Damaged Goblin Crown|A spirit of flame, which spawns when Shmendrik Lavawalker (north-center) dies. Natasha Whitewater roams out and attacks him after you give him Bergurgle’s Crown. Give the crown to Natasha for an Ornate Sea Shell
A|Temple of Solusek Ro|CLR|Blood Soaked Plasmatic Priest Robe|A plasmatic priest (lvl 55, 14K HP, casts Complete Heal). Give the Coral Statue of Tarew to the male seeker (2nd floor, daytime 7am–9pm only)
A|Kithicor Forest|MAG|Torn Page of Magi’kot pg. 1|Dread wolf, dreaded wolf or enraged dread wolf. They spawn at night between the Commonlands and Rivervale; common drop
A|Najena|MAG|Torn Page of Mastery (Earth, Water, Wind, Fire) {x4}|A magician or goblin magician, or the named in the jail/basement (Ekeros, Linara Parlone, an injured halfling). Very rare. The wiki lists Cazic-Thule alligators instead
A|Najena|MAG|Shovel|Magician mobs (rare). Needed for the Shovel of Ponz
A|Najena|MAG|Broom|Magician mobs (rare). Needed for the Broom of Trilon
F|Castle Mistmoore|MAG|Gargoyle Eye|Gargoyles (common). For the Shovel of Ponz
A|Rathe Mountains|MAG|Hill Giant Toes|Hill Giants (common). For the Shovel of Ponz
A|Ocean of Tears|MAG|Cyclops Toes|Cyclops (common). For the Broom of Trilon
A|North Karana|MAG|Griffon Feathers|Griffons (common). For the Broom of Trilon
S|Vendor / Tradeskill|MAG|Ruby|Jewelcrafting vendors (e.g. Audri Deepfacet, Plane of Knowledge). For the Shovel of Ponz
S|Vendor / Tradeskill|MAG|Star Ruby|Jewelcrafting vendors. For the Broom of Trilon
A|Temple of Solusek Ro|MAG|Vira: make the Shovel of Ponz and Broom of Trilon|Hug left from the zone-in and go up the stairs. Shovel: Gargoyle Eye, Hill Giant Toes, Ruby, Shovel. Broom: Cyclops Toes, Griffon Feathers, Star Ruby, Broom
A|Innothule Swamp|RNG|Speckled Molded Mushroom (forage) {sh}|One of the 4 foraged items for the Hardened Mixture. Druid needs it too
A|Innothule Swamp|DRU|Speckled Molded Mushroom (forage) {sh}|One of the 4 foraged items for the Hardened Mixture. Ranger needs it too
A|Misty Thicket|RNG|Sweetened Mudroot (forage) {sh}|Can be foraged while visiting Ella Foodcrafter. Druid needs it too
A|Misty Thicket|DRU|Sweetened Mudroot (forage) {sh}|Can be foraged while visiting Ella Foodcrafter. Ranger needs it too
A|East Karana|RNG|Fleshbound Tome {sh}|Dark Elf Corruptor (and 2 Reavers) after the Teloa gathering-spot step. Druid needs it too
K|City of Mist|RNG|Jade Reaver {sh}|A black reaver behind the locked door (rare, tradable). Druid needs it too
K|Karnor’s Castle|RNG|Pulsing Green Stone {sh}|Triggered Venril Sathir. Drops two, you need one; it is lore. Druid needs it too
K|Karnor’s Castle|RNG|Summoned: Firefly Globe (temporary item) {sh}|Cast Dance of the Fireflies at night (Druid L1 / Ranger L10). Give it to Venril Sathir’s remains (respawns about 20 hr after Venril dies) to spawn the Spirit of Venril Sathir
K|Karnor’s Castle|RNG|Spell: Resurrection scroll (level 47 cleric) {sh}|Buy from a cleric spell vendor. Give to the Spirit of Venril Sathir to spawn the triggered Venril Sathir
K|Karnor’s Castle|DRU|Summoned: Firefly Globe (temporary item) {sh}|Same trigger as the Ranger epic: Dance of the Fireflies at night, give to Venril Sathir’s remains
K|Karnor’s Castle|DRU|Spell: Resurrection scroll (level 47 cleric) {sh}|Give to the Spirit of Venril Sathir to spawn the triggered Venril Sathir
K|The Hole|RNG|Soulbound Hammer|Give the Shiny Tin Bowl to Jaeil the Wretched (tunnels) to spawn Jaeil the Insane, then kill him (easy, 1 group)
S|Vendor / Tradeskill|RNG|Batwing ×3000 (buy) {sh}|Give to Niola Impholder in South Felwithe for Keepers of the Art faction (must be Indifferent first; Amiable is enough). Druid needs it too
S|Vendor / Tradeskill|DRU|Batwing ×3000 (buy) {sh}|Keepers of the Art faction for Alrik Farsight. Ranger needs it too
A|Greater Faydark|RNG|Faelin Bloodbriar (kill orc pawns until she spawns)|Spawns at +1535, +570, 2.5 min respawn. Give her the Worn Note for Faelin’s Ring
K|Burning Woods|RNG|Telin Darkforest: start (say "action") and the Swiftwind turn-in|Worn Note at the start. Final: Refined Ancient Sword → Faelin → Swiftwind. May need the Muffin for Pandos quest for faction
A|North Karana|RNG|Xanuusus: Earthcaller turn-in|Give Shattered Emerald of Corruption + Refined Mithril Blade
A|Nagafen’s Lair|ROG|Fleshripper|A kobold king (no trade). One of the 4 weapons for the Jagged Diamond Dagger
A|Nagafen’s Lair|ROG|Painbringer|A kobold champion (no trade). One of the 4 weapons for the Jagged Diamond Dagger
A|Kithicor Forest|ROG|General’s Pouch|General V’ghera: give the Sealed Box to any dark elf at the cabin ruins at night (sneak; you are KoS). About 32K HP, hits 500+; the cabin assists
A|Highpass Hold|ROG|Anson McBale (spawn him, say "I need to see Stanos")|Kill the smuggler placeholder at +34, +327; he spawns about 13.5 min later in the underwater-tunnel area. Stanos takes the parchments, Cazic Quill, General’s Pouch and Jagged Diamond Dagger
A|Lake Rathetear|ROG|Eldreth: give Combined Parchment, 2 Bottles of Milk, 100pp|Eldreth (+2621, -556) gives the Scribbled Parchment
F|Steamfont Mountains|ROG|Translated Parchment|Give Yendar Starpyre (roams; 4.5–5 hr respawn) the Scribbled Parchment, then the Book of Souls + Tattered Parchment; that spawns Renux Herkanor (lvl 50). Kill her
F|Steamfont Mountains|ROG|Shining Metallic Robe (alternative source)|Yendar Starpyre (common drop; strong group, resists spells)
A|Western Plains of Karana|ROG|Vilnius the Small: give the 4 robes (Cazic Quill) and the 4 weapons (Jagged Diamond Dagger)|Barbarian on a small hill; a brigand holds the spot by day, Vilnius spawns at night
S|Vendor / Tradeskill|ROG|Bottle of Milk ×2 (buy)|Baking vendor (Klen Ironstove, Plane of Knowledge). Do not drink them
S|Vendor / Tradeskill|ROG|100 platinum|For Eldreth
A|Rathe Mountains|NEC|Head of Sir Edwin Motte|Spawns in an inn in the Hill Giant area as part of an NPC spawn cycle (placeholders pop and despawn about every minute). The wiki lists West Freeport instead
K|Overthere|NEC|Flowing Black Robe|Utandar Rizndown (lvl 40), Vaean the Night (49) or Siladdarae N’Riese (49) always drop it; tradable. Or a long easy camp in Najena
A|Lake Rathetear|NEC|Symbol of Insanity|A tortured soul. Give Symbol of Testing to Kazen Fecae to spawn a bone golem (Twisted Bone Earring), a failed apprentice and the tortured soul, one at a time. Bring a group if you are in your 50s
P|Plane of Sky|NEC|Silver Disc|Azaracks on Island 2 (tradable)
P|Plane of Sky|NEC|Spiroc Feathers|Various mobs on Island 3 (tradable)
P|Plane of Sky|NEC|Give 1 platinum to the thunder spirit princess (Island 1)|Spawns Gkzzallk in the hut on Island 3; give him the Tome of Instruction
A|North Qeynos|PAL|Priests of Life faction (High Kindly)|Lashun Novashine roams: 2 gold or 2 Bone Chips per +1 faction (Bone Chips stack). Or a Koalindl Fish (kill a Koalindl under the Temple of Life with an alt) to Enic Ruklin for +100 (needs Amiable)
F|Castle Mistmoore|PAL|Glowing Sword Hilt|Xicotl in the spa room (-190, +95). Placeholder is a Mistmoore guard; they respawn about every minute
A|North Ro|PAL|Spider Venom Sac|Tarantula-type mobs (dune tarantulas)
A|Commonlands|PAL|Cloth Shirt (buy)|Germe Threadspinner (hut on the north wall). Give it to Altunic Jartin (wanders) for the Token of Generosity; needs Amiable Knights of Truth
A|Commonlands|PAL|Rat Ears|A large rat (Commonlands or West Freeport). For Edible Goo (Baking, trivial 21)
A|Commonlands|PAL|Fire Beetle Eye|A fire beetle. For Edible Goo (Baking, trivial 21)
A|Commonlands|PAL|Snake Scales|A large rattlesnake. For Bog Juice (Brewing, trivial 21: Water Flask + Bottle + Snake Scales)
A|West Freeport|PAL|Token of Truth|Guard Willia (lvl 6, spawns at about +850, -220 after the Merko Quetalis turn-in in the Halls of Truth)
A|East Freeport|PAL|Drom’s Champagne ×4 (buy)|Gregor Nasin. Give them one at a time to Tykar Renlin (he spawns on his own from 4 placeholders at the bar) for Bunker Cell #1
A|East Freeport|PAL|Testimony of Truth|Sir Lucan D’Lere (lvl 46–48, makes you KoS in Freeport) and then his undead version
A|South Karana|PAL|Brother Hayle: SoulFire final turn-in|Needs Kindly Priests of Life. Pre-LDoN he is in a cell in Splitpaw Lair (+382, +327)
O|The Hole|PAL|Deepwater Knights faction (Ally)|Kill Atdehim Sqonci in Paineel (Cleric Guild, +1000 each, about 5 min respawn)
K|Dreadlands|PAL|Torn, Frost-Covered Book|Gorenaire. Also Lady Vox (Permafrost) or Faydedar (Timorous Deep). Tradable once turned into Book of Scale
K|Skyfire Mountains|PAL|Torn, Burnt Book|Talendor. Also Lord Nagafen (Nagafen’s Lair) or Severilous (Emerald Jungle)
S|Vendor / Tradeskill|PAL|1000pp + 500pp|1000pp with both books to Rineval Talyas (North Qeynos, -160, -345) for the Book of Scale; 500pp for Dason Goldblade in Plane of Sky
A|Ocean of Tears|PAL|Give Book of Scale to Oracle of K’Arnon|Gives Miragul’s Phylactery (2 hr respawn)
A|Everfrost Peaks|PAL|Miragul’s Head + Miragul’s Robe|Give the Phylactery to the Lich of Miragul (roams the underwater caves) to spawn Miragul, then kill him
P|Plane of Sky|PAL|Fiery Avenger: Dason Goldblade → Inte Akera|Efreeti’s Key from the Key Master (Island 1) for the quest room; keyed for Island 4. Inte Akera is up only about 3.5 min: give SoulFire, Ghoulbane, then both Blessings + Miragul’s Head and Robe
A|The Feerrott|SHD|Decayed Helm|A Tae Ew crusader / a Tae Ew Spiritualist (rare spawn, rare drop). For the Darkforge Helm
A|The Feerrott|SHD|Decayed Visor|A Tae Ew crusader / a Tae Ew Spiritualist (rare). For the Darkforge Helm
A|The Feerrott|SHD|Decayed Left Legplate|A Tae Ew crusader / a Tae Ew Spiritualist (rare). For the Darkforge Greaves
A|The Feerrott|SHD|Decayed Right Legplate|A Tae Ew crusader / a Tae Ew Spiritualist (rare). For the Darkforge Greaves
A|The Feerrott|SHD|Decayed Breastplate|A Tae Ew crusader / a Tae Ew Spiritualist (rare). For the Darkforge Breastplate
A|The Feerrott|SHD|Decayed Chainmail|A Tae Ew crusader / a Tae Ew Spiritualist (rare). For the Darkforge Breastplate
A|East Freeport|SHD|Damaged Militia Helm {x2}|Freeport guards (common). For the Darkforge Helm
A|Solusek’s Eye|SHD|Melatite {x2}|"CWG" gnomes (uncommon). For the Darkforge Greaves
A|Temple of Solusek Ro|SHD|Turn in the Darkforge pieces to an undead knight|Helm and Breastplate go to the NORTH skeleton; Greaves go to the SOUTH one. They are tradable once made
K|Overthere|SHD|Kurron Ni: give the 3 Darkforge pieces + 900pp, then kill him|He respawns after the turn-in (about 4 hr), resists spells; likely needs a group. Loot the Letter to Duriek
S|Vendor / Tradeskill|SHD|1,900 platinum|900pp for Kurron Ni and 1,000pp for Smaka (Neriak Foreign Quarter) for the Cough Elixir
O|The Hole|SHD|Dusty Tome|A ratman guard (always drops). Placeholder: a ratman warrior in the jail area (+365, -90) on the 1.0 Hole, or a ratman inhabitant on the 2.0 Hole
K|City of Mist|SHD|Lhranc (final fight): give Corrupted Ghoulbane, Heart of the Innocent, Head of the Valiant, Will of Innoruuk|Raid boss, about 32K HP with a 500 lifetap; respawns 13 hr. Then give Lhranc’s Token to Marl Kastane
A|Ocean of Tears|SHM|Tiny Gem (start the epic)|Kill Captain Surestout on Cyclops Island (+2500, -3000) to spawn a lesser spirit; say "I wish to know more". Other starts: Peg Leg (Butcherblock), an iksar manslayer (Field of Bone) or Blinde the Cutpurse (Rathe Mountains). Only one is needed
K|City of Mist|SHM|Key of Torsis (temporary, optional)|Neh’Ashiir. Opens the City of Mist elevator for the last fight; a pick lock class works too
A|Halas|WIZ|Ro’s Breath (buy)|Dargon outside the shaman guild (+350, +350), about 800–1200pp. Give it to her to spawn Arantir Karondor
F|Butcherblock Mountains|WIZ|Kandin Firepot: Gnome Sprocket → Green Oil → Staff of Gabstik|Kandin at -1500, +2840. Give him the Note from Arantir and say "oil" for the Gnome Sprocket; return the Green Oil (from the PoF enraged golem) for the Staff of Gabstik
A|Temple of Solusek Ro|WIZ|Solomen: start the epic and final turn-in|Solomen at +425, +80. Final: Magically Sealed Bag (from Arantir with all 3 staves) → Staff of the Four
A|Neriak Third Gate|ENC|Innoruuk’s Word|Verina Tomb (Cleric Guild Master area, first section; 13 hr respawn)
A|Oggok|ENC|Large Muddy Sandals|Ground spawn at +220, +370. Give to Bozlum Blossom → Scribbled Parchment → Brokk Boxtripper → Gift to Bozlum → Snow Blossoms
A|South Ro|ENC|Spoon|Cazel (roams the desert; always drops; regenerates fast; no trade)
K|Dalnir|ENC|Lost Scroll|Ground spawn (drop down a tomb and go through a fake wall); 5 hr respawn
P|Plane of Sky|ENC|Charm and Sacrifice|Ground spawn on a table in the corner of the Quest Island room; 5 hr respawn
K|Firiona Vie|ENC|Nadia Starfeast: Dull Diamond, Dull Sapphire, Dull Emerald, Dull Ruby|Give her Jeb’s Seal, then say each gem. Dock/port on Kunark-Gates servers, east side on Omens+
K|Kaesora|ENC|Enchanted Diamond: charm a spectral librarian and give it the Dull Diamond|Kill ground-floor mobs until it spawns (placeholders: Guardian of Xalgoz, tortured librarian)
K|Skyfire Mountains|ENC|Enchanted Sapphire: charm Felia Goldwing and give her the Dull Sapphire|Rare; any named in the zone can be the placeholder; bring a tracker
K|Overthere|ENC|Enchanted Emerald: charm Impaler Tzilug and give him the Dull Emerald|24 hr respawn, no placeholder, in the canyon tunnels
K|City of Mist|ENC|Enchanted Ruby: charm Wraith of Jaxion and give him the Dull Ruby|End of the floating islands (pick lock); 16 min respawn
A|Rathe Mountains|MNK|Robe of the Lost Circle (drop option)|Brother Zephyl (rare). Also Brother Qwinn in South Karana. Skips the Headband, Sash and robe-pattern sub-quests; a major bottleneck
A|Nagafen’s Lair|MNK|Code of Zan Fi|Targin the Rock in the king room. Only needed if you make the Robe of the Lost Circle through the sub-quests
K|Field of Bone|BER|Axe of Lost Souls|Berserker’s Image (lvl 46, solo): give the Sealed Note for Mardic to Mardic Crimsonsteel (+2100, +3600) to be ported in. Say "return" afterward and hail Mardic for the Image Essence
K|Plane of Fear|BER|Burning Essence of Rage|Ireblind Imp (strong group; PBAE mez, spawns adds). Kill scarlings until an Enraged Imp spawns, then kill it
K|Emerald Jungle|BER|Decaying Liver|Disease-Ridden Gorilla (always drops). Placeholder: a tottering ape that spawns at -1530, -90 then roams; bring a tracker
K|Warsliks Woods|BER|Raving Goblinmaster: pay Lurking Hopeful 1000pp, say "I am a berserker and i am ready"|Lurking Hopeful (+180, +620) is only up 11 PM–7 AM game time. En route kill 3 packs of 5 frantic goblins and 1 pack of 3 ferocious goblins; he hits about 500
S|Vendor / Tradeskill|BER|1,000 platinum|For Lurking Hopeful in Warsliks Woods
K|Lake of Ill Omen|BER|Keras McArik: start, hand-ins and final turn-in|Keras McArik at -100, -3400. Say "great stride" to start
A|The Feerrott|BST|Totem of the Spider|Give the Official Seal of the Khati Sha to Scout Ahlikal (about 24 hr respawn) to spawn the Spirit of Decay, then kill it
A|Nagafen’s Lair|CLR|Zordak Ragefire (give him the Shimmering Pearl)|Gives Zordak’s Box of Bindings + Swirling Pearl. Back in the fire giant area on a ledge under a banner; 24 hr respawn
K|Skyfire Mountains|CLR|Pearlescent Fragment {x4}|Random trash mobs. Combine all 4 in Zordak’s Box of Bindings → Assembled Pearlescent Shard
K|Skyfire Mountains|CLR|Pearlescent Seal|Give the Assembled Pearlescent Shard to Warder Cecilia (NE Skyfire); she also spawns the human Zordak Ragefire to kill
K|Skyfire Mountains|CLR|Impure Heart of Zordak Ragefire|Zordakalicus Ragefire (dragon, fears), spawns after the human Zordak dies. Combine Pearlescent Seal + Swirling Pearl in it
K|Timorous Deep|CLR|Cleric hand-ins: Omat Vastsea, Natasha Whitewater, Jhassad Oceanson|Orbs of Frozen Water, Clear Water and Vapor → Orb of the Triumvirate → Avatar of Water gives the Sprinkler
K|Frontier Mountains|WAR|Give Giant Sized Monocle to Mentrax Mountainbone|Receive Rejesiam Ore. Back of the cave in the giant fort in the middle of the zone
A|Nagafen’s Lair|WAR|Red Dragon Scales {sh}|Lord Nagafen. Also Echo of Nortlav (The Hole) and Talendor (Skyfire). Bard needs a set too
A|Nagafen’s Lair|BRD|Red Dragon Scales {sh}|Lord Nagafen. You only need one set. The wiki also lists The Hole and Skyfire Mountains; EQProgression also lists Talendor and Echo of Nortlav
A|Permafrost|BRD|White Dragon Scales|Lady Vox. You only need one set. The wiki also lists Dreadlands; EQProgression also lists Gorenaire
A|Solusek’s Eye|MAG|Power of Fire|Lava or Blazing Elemental
A|Solusek’s Eye|CLR|Lord Gimblox’s Signet Ring|Lord Gimblox
A|Splitpaw Lair|ROG|Robe of the Ishva|Ishva Mal (Splitpaw before LDoN, roams South Karana after). Also Jinalis Andir in Dagnor’s Cauldron (common) or Coercer Q’ioul in Kithicor
A|Toxxulia Forest|BER|Scent Gland|Reeking Skunk
A|Upper Guk|PAL|Ghoulbane {sh}|The froglok shin lord. Shadow Knight needs one too
A|Upper Guk|SHD|Ghoulbane {sh}|The froglok shin lord (rare). Alternative: Joren Nobleheart in Felwithe B (lvl 60, always drops). Paladin needs one too
A|West Freeport|NEC|Sir Edwin Motte’s Head|Several spawn spots; East Freeport is common
A|Western Plains of Karana|BRD|Torch of Misty run|Konia Swiftfoot (guard tower 4). Visit Misty Thicket (-130,-54), South Ro (-3045,1211), Lake Rathetear (2430,2580), return
A|Western Plains of Karana|ENC|Quill + Piece of Parchment (buy)|Use to spawn Thrackin Griften
A|Western Plains of Karana|ENC|White Paper|Thrackin Griften
F|Butcherblock Mountains|SHM|Tiny Gem (optional start)|Lesser spirit spawned after a qualifying kill; talk to it
F|Dagnor’s Cauldron|BER|Treanik’s Tarnished Axe|Praklion of the Cauldron (lvl 60, swims off at 70% and 30% HP; let him run or the axe may not drop; spawns 11 PM game time; casts a PBAE mez)
F|Greater Faydark|DRU|Ripened Heartfruit (forage) {sh}|Ranger needs it too
F|Greater Faydark|RNG|Ripened Heartfruit (forage) {sh}|Druid needs it too
F|Kedge Keep|BRD|Kedge Backbone|Phinigel Autropos
F|Kedge Keep|DRU|Kedge Cave Crystals|Corrupted seahorse
F|Kedge Keep|MAG|Blazing Wand|Undertow
F|Kedge Keep|MAG|Staff of Elemental Mastery: Water|Phinigel Autropos
F|Kedge Keep|ROG|Robe of the Kedge|Phinigel Autropos (12 hr). Also Advisor C’zatl or Coercer Q’ioul in Kithicor (rare)
F|Kedge Keep|WIZ|Blue Crystal Staff|Phinigel Autropos
F|Lesser Faydark|MAG|Power of Earth|A Fairy Guard / faerie guard
F|Lesser Faydark|DRU|Green Heartwood Branch|Corrupted brownie
F|Lesser Faydark|BST|Totem of the Wolf|Spirit of Malevolence (triggered)
F|Mistmoore|MAG|Power of Wind|Gypsy dancer
F|Mistmoore|SHM|Black Dire Pelt|Black Dire
F|North Kaladim|ROG|Stained Parchment Top|Pickpocket Founy Jestands
F|Steamfont Mountains|BRD|(No drop needed in this zone)|
F|Estate of Unrest|MAG|Torn Page of Magi’kot pg. 2|Tentacle Terrors
O|Erudin|ENC|(No drop here)|Xolion Rod comes from Cabilis
O|Stonebrunt Mountains|BER|Gnashing Kobold Paw|Gnashing Kobold
O|Stonebrunt Mountains|BST|Totem of the Watcher|Spirit of Torment (triggered)
O|The Hole|MAG|Elemental Binder|Appropriate mobs in The Hole
O|The Hole|ENC|Essence of a Ghost|The Ghost of Kindle
O|The Hole|PAL|Tainted Darksteel Sword|Keeper of the Tombs
O|The Hole|SHD|Cell Key|A chest in The Hole (rare drop, per EQProgression) or a mimic in the bank area (per the wiki)
O|The Hole|SHD|Blood of Kyrenna + Heart of Kyrenna|Give the Cell Key to Caradon (jail cell, +420, -190; 8 hr respawn). He attacks and Kyrenna spawns; kill both. Loot from Kyrenna’s corpse (lvl 55)
O|The Hole|SHD|Head of Glohnor + Glohnor Wrappings|Give the Dark Shroud to the Ghost of Glohnor (revenant tower; placeholder is a fallen heretic) to spawn the Mummy of Glohnor (lvl 56)
O|The Hole|SHM|Ring from High Scale Kirn|Triggered encounter
K|Burning Woods|BRD|Red Wurm Gut|Nezekezena or Phurzikon
K|Burning Woods|MAG|Burning Embers|Gylton, Phurzikon or Nezekezena
K|Burning Woods|MAG|Dirt of Underfoot|Slixin Klex
K|Burning Woods|CLR|Sceptre of Ixiblat Fer|Give Ornate Sea Shell to Naxot Deepwater to spawn Ixiblat Fer (mini boss, 27K HP, hits 550+). Also gives Message to Natasha
K|Cabilis|ENC|Xolion Rod|Vessel Drozlin
K|Chardok|CLR|Singed Scroll|Overking Bathezid per EQProgression (the wiki checklist says Queen Velazul Di’zok). 2 hr respawn, always drops; needs lockpick for the royals door
K|Chardok|ENC|Head of a Prince|Prince Selrach Di’zok (raid)
K|Chardok|MNK|A Metal Pipe (Fi)|Iksar betrayer
K|Chardok|NEC|Manisi Herb|Grand Herbalist Mak’ha or Royal Sarnak Herbalist
K|Chardok|WAR|Ancient Blade|Queen Velazul Di’zok (raid)
K|City of Mist|MAG|Torch of the Elements|Neh’Ashiir
K|City of Mist|DRU|Jade Reaver {sh}|A black reaver behind the locked door (rare, tradable). Ranger needs it too
K|City of Mist|SHM|Icon of the High Scale|Ground spawn in the temple
K|City of Mist|SHM|Crier’s Scroll|Trash mobs in City of Mist. One of 6 reports combined in the Ancient Journal
K|City of Mist|SHM|Merchant’s Letter|Trash mobs in City of Mist
K|City of Mist|SHM|Personal Diary Page|Trash mobs in City of Mist
K|City of Mist|SHM|Priest’s Diary Page|Trash mobs in City of Mist
K|City of Mist|SHM|Written Announcement|Trash mobs in City of Mist
K|City of Mist|SHM|Student’s Log|A spectral courier (stables or courtyard)
K|City of Mist|SHM|Crusades of the High Scale|Lord Ghiosk (spawns after you kill a black reaver behind the first locked door; pick the lock or use the Stone Key from the Captain of the Guard)
K|City of Mist|SHM|Head Housekeeper’s Log|Lord Ghiosk
K|City of Mist|SHM|Historic Article|Lord Ghiosk
K|City of Mist|SHM|Neh’Ashiir’s Diary|Triggered Neh’Ashiir encounter
K|City of Mist|SHM|Iksar Scale|Lord Rak’Ashiir. Needs max Ally faction
K|Dreadlands|MNK|A Metal Pipe (Zan)|Drolvarg pawbuster
K|Dreadlands|WAR|Giant Sized Monocle|A mountain giant patriarch
K|Emerald Jungle|DRU|Green Tree Bark|Corrupted Gorilla
K|Emerald Jungle|WAR|Green Dragon Scales|Severilous. Alt: Hoshkar, Veeshan’s Peak
K|Emerald Jungle|BST|Totem of the Gorilla|Spirit of Rage (kill Totem Fiendling if it appears)
K|Field of Bone|ENC|Sands of the Mystics|The Tangrin
K|Field of Bone|SHM|Tiny Gem (optional start)|Lesser spirit after a qualifying kill
K|Field of Bone|BST|Speak to Grand Animist|Island on the north side
K|Karnor’s Castle|BRD|Petrified Werewolf Skull|Drolvarg Warlord
K|Karnor’s Castle|DRU|Pulsing Green Stone {sh}|Triggered Venril Sathir (see the two items below). Drops two, you need one; it is lore. Ranger needs it too
K|Karnor’s Castle|MNK|A Metal Pipe (Zan)|Drolvarg pawbuster
K|Karnor’s Castle|WIZ|Gnarled Staff|Venril Sathir per EQProgression (uncommon drop, 3 day respawn); the wiki checklist says Drusella Sathir
K|Kaesora|MAG|Power of Water|Famished, Hungered or Gorged Ravener
K|Lake of Ill Omen|BER|Bloodbeast Tooth|Impervious Bloodbeast. Give the Throwing Axe of the Spirit to Lingering Axefall (+84, +2500), say "defeat", and use the thrown axes (3 at a time) on the Bloodbeast; keep Axefall alive
K|Lake of Ill Omen|DRU|Pure Lakewater|Corrupted barracuda
K|Lake of Ill Omen|MNK|Demon Fangs|Xenevorash (after Vorash and Deep encounter)
K|Overthere|MAG|Tears of Erollisi|Captain Rottgrime
K|Overthere|ENC|The One Key|Ground spawn
K|Skyfire Mountains|BRD|Chromodrac Gut|Eldrig the Old
K|Skyfire Mountains|MNK|Immortals (book)|Any named mob
K|Swamp of No Hope|DRU|Froglok Essence|Ulump Pujluk
K|Swamp of No Hope|BST|Totem of the Alligator|Spirit of Sorrow (triggered)
K|Timorous Deep|DRU|Pod of Seawater|Faydedar (triggered)
K|Timorous Deep|WAR|Severely Damaged Dragon Head Hilt|Ground spawn, chessboard area
K|Timorous Deep|BST|6× Shards of Broken Glass|Spawned enemies from Scout Sihmoj / Draz Nurakk encounter
K|Tomar’s Terrorfields (Firiona Vie)|DRU|Rose of Firiona (forage) {sh}|Ranger needs it too
K|Tomar’s Terrorfields (Firiona Vie)|RNG|Rose of Firiona (forage) {sh}|Druid needs it too
K|Veeshan’s Peak|WAR|Green Dragon Scales|Hoshkar. Alt: Severilous, Emerald Jungle
K|Warsliks Woods|BER|Maniac’s Garbled Tome|Raving Goblinmaster (triggered)
L|Fungus Grove|BST|Draz Nurakk’s Head|Draz Nurakk via Scout Halmia. Needs Jagged Claw of Rending bane weapons
L|Grimling Forest|BST|Copper Medal of War|Grimling camp event; repeat until it drops
L|Maiden’s Eye|BST|2× Gem of the Void|Xi Xaui and Akhevan "death" mobs; uncommon
L|The Deep|BST|Chunk of Dense Fungal Padding|Ancient shrieker
L|The Grey|BST|Large Chunk of Perfect Acrylia Ore|Trap-spawned golems only
P|Plane of Air|WAR|Spiroc Wingblade|Spiroc Lord
P|Plane of Fear|BRD|Amygdalan Tendril|Amygdalan warrior
P|Plane of Fear|ENC|Head of the Serpent|Wraith of a Shissir
P|Plane of Fear|PAL|Tainted Darksteel Breastplate|Thought destroyer
P|Plane of Fear|SHD|Soul Leech, Dark Sword of Blood|Fright, Dread or Terror
P|Plane of Fear|SHM|Child’s Tear|Iksar Broodling (triggered by Fright/Dread/Terror)
P|Plane of Fear|WAR|Ball of Everliving Golem|Fright, Dread or Terror
P|Plane of Fear|WIZ|Green Oil|Enraged golem (give Golem Sprocket to a broken golem)
P|Plane of Fear|NEC|Slime Blood of Cazic Thule|Cazic Thule or PoF golems
P|Plane of Hate|MAG|Staff of Elemental Mastery: Earth|Magi P’Tasa or a forsaken revenant (male). Uncommon to rare
P|Plane of Hate|ENC|Essence of a Vampire|Forsaken revenant
P|Plane of Hate|NEC|Eye of Innoruuk|PoH mini-bosses
P|Plane of Hate|PAL|Final encounter here|Fiery Avenger + Mark of Atonement are quest items
P|Plane of Hate|RNG|Shattered Emerald of Corruption|Mini-bosses or Innoruuk
P|Plane of Hate|ROG|Book of Souls|Ground spawn at about -60,325,56 (long respawn)
P|Plane of Hate|SHD|Decrepit Hide|Ashenbone drake
P|Plane of Hate|WAR|Hand of the Maestro|Maestro
P|Plane of Sky|MAG|Crown of Elemental Mastery|Seventh island
P|Plane of Sky|MNK|Breath of Gwan|Gwan on Dojorn’s Island (1.5), triggered by presence
P|Plane of Sky|NEC|Black Silk Cape|Keeper of Souls
P|Plane of Sky|RNG|Swirling Sphere of Color|Essence tamers
P|Plane of Sky|SHD|Blade of Abrogation|Appropriate Plane of Sky mobs
S|Vendor / Tradeskill|BRD|Metal Bits (Smithing), Red + White Dragon Scales|Red: Nagafen’s Lair, The Hole, Skyfire. White: Permafrost, Dreadlands
S|Vendor / Tradeskill|BER|Philter of Major Translocation|Alchemy
S|Vendor / Tradeskill|ENC|Quill, Piece of Parchment, Empty Ink Vial|Vendors / Reania Jukle
S|Vendor / Tradeskill|MNK|Silk Swatch + Song: Jonthan’s Whistling Warsong|Robe of the Lost Circle combine
S|Vendor / Tradeskill|MNK|Spell: Gather Shadows|Shadow Silk combine
S|Vendor / Tradeskill|PAL|SoulFire + Fiery Avenger|Separate prerequisite quests
S|Vendor / Tradeskill|SHD|Enchanted Platinum Bar {x3}|Platinum Bars enchanted by an Enchanter: 2 for the Darkforge Breastplate plus 1 for Teydar
S|Vendor / Tradeskill|WAR|Keg of Vox Tail Ale + 2 Rebreathers|Vendor / Tinkering (trivial 175)
S|Vendor / Tradeskill|BST|Polished Acrylia Sphere|Vendor in Grimling Forest"#;

pub const REGAL: &str = r#"Temple of Droga|Signet|Mt. Death Mineral Salt|Goblins in the Temple of Droga and Frontier Mountains (tradable). Turn in 2 at a time to Herald Telcha for 3 Brood of Di’Zok faction each. Turn-ins work even while KoS to the Herald. From neutral it takes about 600 skins (31 stacks) to reach Warmly and about 36 stacks for Ally
Temple of Droga|Signet|Green Goblin Skin|Goblins in Droga and Frontier Mountains (tradable). Turn in 1 at a time to Herald Telcha for 3 faction each
Chardok|Signet|Herald Telcha: say "I serve the Sarnak" for the Di’Zok Signet of Service|Telcha stands just inside the Chardok zone-in. Needs Warmly Brood of Di’Zok and level 51+. You get this ring back at the end
Temple of Droga|Band|Drogan Warlord’s Insignia|Uncommon drop from goblin-type mobs (Droga is best; also Mines of Nurga or Frontier Mountains). Save one if it drops while you farm faction
Frontier Mountains|Band|Traitor’s Note (say "evidence" to a goblin traitor)|Cave at about -1550, +2000; 2–3 hr spawn. Do NOT kill "an angry goblin" in that room: you need him in a later step (3 day respawn if you do)
Frontier Mountains|Band|Forged Note to Courier|Give the Traitor’s Note to a sarnak spy (+1900, +3600) and say "get the report"
Warsliks Woods|Band|Report to Skargus|Give a shady goblin the Forged Note to Courier + Drogan Warlord’s Insignia. He is on the 2nd floor of the ruins (-1650, +1120), despawns, and may take 16–24 hr to respawn
Frontier Mountains|Band|Head of Skargus|Give the Report to Skargus to "an angry goblin" (same cave as the traitor; 16 min respawn) to spawn Warlord Skargus, then kill him. He harmtouches; bring a small group
Chardok|Band|Give Head of Skargus + Di’Zok Signet of Service to Herald Telcha|Receive the Regal Band of Bathezid (5 charges, 25-point damage shield; recharge at Telcha) and your Signet back. This is the prerequisite for the Spirit Wracked Cord quest
Temple of Droga|Cord|Brood of Di’Zok faction up to Ally|The Spirit Wracked Cord needs Ally (higher than the Signet). Keep turning skins and salts in to Herald Telcha
Old Sebilis|Cord|Undead Dragon Sinew|Trakanon drops it about 1 in 3 kills (sometimes two); very rare from sebilite juggernauts
Howling Stones|Cord|Spirit Wracked Urn|Drusella Sathir (drops sometimes)
Chardok|Cord|Give Undead Dragon Sinew + Spirit Wracked Urn + Regal Band of Bathezid to Queen Velazul Di’zok|Needs level 55+ and Ally faction. Receive the Spirit Wracked Cord (shoulders/arms/wrist, AC 12, Aura of Battle) and your ring back. Multi-questable, but the original ring’s owner loses the ring"#;

pub const CLASSES: &[(&str, &str, [u8; 3])] = &[
    ("BRD", "Bard", [0xff, 0x7e, 0xb6]),
    ("BER", "Berserker", [0xff, 0x8a, 0x65]),
    ("BST", "Beastlord", [0xc4, 0x9a, 0x6c]),
    ("CLR", "Cleric", [0xec, 0xef, 0xf4]),
    ("DRU", "Druid", [0x3d, 0xdc, 0x84]),
    ("ENC", "Enchanter", [0x8c, 0x9e, 0xff]),
    ("MAG", "Magician", [0x64, 0xb5, 0xf6]),
    ("MNK", "Monk", [0xff, 0x9f, 0x43]),
    ("NEC", "Necromancer", [0x26, 0xc6, 0xa6]),
    ("PAL", "Paladin", [0xfd, 0xf0, 0xa6]),
    ("RNG", "Ranger", [0xa5, 0xd6, 0x3f]),
    ("ROG", "Rogue", [0x9a, 0xa5, 0xb1]),
    ("SHD", "Shadow Knight", [0xd8, 0x1b, 0x60]),
    ("SHM", "Shaman", [0x00, 0xe5, 0xff]),
    ("WAR", "Warrior", [0xff, 0x52, 0x52]),
    ("WIZ", "Wizard", [0x95, 0x75, 0xcd]),
];

pub const NORM: &[(&str, &str)] = &[
    ("Cabilis", "East Cabilis"),
    ("Mistmoore", "Castle Mistmoore"),
    ("Warsliks Wood", "Warsliks Woods"),
    ("Overthere", "The Overthere"),
    ("Tomar’s Terrorfields (Firiona Vie)", "Firiona Vie (Tomar’s Terrorfields)"),
    ("Firiona Vie", "Firiona Vie (Tomar’s Terrorfields)"),
    ("Karana (plains)", "Plains of Karana (any)"),
    ("Vendor / Any Zone", "Vendors & Tradeskill"),
    ("Vendor / Tradeskill", "Vendors & Tradeskill"),
];

pub const CONTINENTS: &[(&str, &str, &[&str])] = &[
    ("K", "Kunark", &[]),
    ("A", "Antonica", &["Cazic-Thule","East Karana","Everfrost Peaks","Lake Rathetear","Lavastorm Mountains","Lower Guk","Nektulos Forest","Neriak Third Gate","Ocean of Tears","Permafrost","Qeynos Catacombs","Rathe Mountains","South Karana","South Ro","Solusek’s Eye","Splitpaw Lair","Toxxulia Forest","Upper Guk","West Freeport","Western Plains of Karana","Plains of Karana (any)","The Feerrott","Oasis of Marr","Nagafen’s Lair","Temple of Solusek Ro","Kithicor Forest","Najena","North Karana","Innothule Swamp","Misty Thicket","North Qeynos","North Ro","Commonlands","East Freeport","Halas","Oggok","Highpass Hold"]),
    ("F", "Faydwer", &["Butcherblock Mountains","Dagnor’s Cauldron","Greater Faydark","Kedge Keep","Lesser Faydark","Castle Mistmoore","North Kaladim","Steamfont Mountains","Estate of Unrest"]),
    ("O", "Odus", &["Erudin","Stonebrunt Mountains","The Hole"]),
    ("L", "Luclin", &["Fungus Grove","Grimling Forest","Maiden’s Eye","The Deep","The Grey"]),
    ("P", "The Planes", &["Plane of Air","Plane of Fear","Plane of Hate","Plane of Sky"]),
    ("S", "Supplies", &["Vendors & Tradeskill"]),
];

/// "zone|item text" -> waypoints "label=x, y[, z]" (a trailing ! = copied verbatim from an eqlwiki /way line)
pub const WAYS: &[(&str, &[&str])] = &[
    ("Rathe Mountains|Drake Spine", &["Rharzar=1412, 1993, 1!", "Rharzar (NPC page)=-1146, 1046"]),
    ("Rathe Mountains|Onyx Drake Gut", &["Blackwing=1412, 1993, 1!"]),
    ("Rathe Mountains|Envy + Woe", &["Glaron the Wicked=2870, -1905!"]),
    ("Rathe Mountains|Marr’s Promise", &["Tabien the Goodly=6325, 1570!"]),
    ("Plane of Hate|Book of Souls", &["Book of Souls=-60, 325, 56"]),
    ("Solusek’s Eye|Lord Gimblox’s Signet Ring", &["Lord Gimblox=-800, -365"]),
    ("Burning Woods|Sceptre of Ixiblat Fer", &["Naxot Deepwater=3385, -2125", "Ixiblat Fer=-2050, 1250"]),
    ("Temple of Solusek Ro|Blood Soaked Plasmatic Priest Robe", &["Seeker=330, 40"]),
    ("Timorous Deep|Cleric hand-ins: Omat Vastsea, Natasha Whitewater, Jhassad Oceanson", &["Omat Vastsea=-11570, -2230"]),
    ("Greater Faydark|Faelin Bloodbriar (kill orc pawns until she spawns)", &["Faelin Bloodbriar=1535, 570"]),
    ("The Hole|Blood of Kyrenna + Heart of Kyrenna", &["Caradon=420, -190"]),
    ("Halas|Ro’s Breath (buy)", &["Dargon=350, 350"]),
    ("Butcherblock Mountains|Kandin Firepot: Gnome Sprocket → Green Oil → Staff of Gabstik", &["Kandin Firepot=-1500, 2840"]),
    ("Temple of Solusek Ro|Solomen: start the epic and final turn-in", &["Solomen=425, 80"]),
    ("Oggok|Large Muddy Sandals", &["Sandals=220, 370"]),
    ("Field of Bone|Axe of Lost Souls", &["Mardic Crimsonsteel=2100, 3600"]),
    ("Emerald Jungle|Decaying Liver", &["Ape spawn point=-1530, -90"]),
    ("Warsliks Woods|Raving Goblinmaster: pay Lurking Hopeful 1000pp, say \"I am a berserker and i am ready\"", &["Lurking Hopeful=180, 620"]),
    ("Lake of Ill Omen|Keras McArik: start, hand-ins and final turn-in", &["Keras McArik=-100, -3400"]),
    ("Dagnor’s Cauldron|Treanik’s Tarnished Axe", &["Praklion=-550, -1500", "Treanik Ireblade=-1600, 200"]),
    ("Stonebrunt Mountains|Gnashing Kobold Paw", &["Gnashing Kobold=1900, 2350"]),
    ("Frontier Mountains|Traitor’s Note (say \"evidence\" to a goblin traitor)", &["Goblin traitor=-1550, 2000"]),
    ("Frontier Mountains|Forged Note to Courier", &["Sarnak spy=1900, 3600"]),
    ("Warsliks Woods|Report to Skargus", &["Shady goblin=-1650, 1120"]),
    ("City of Mist|Icon of the High Scale", &["Icon=130, -366"]),
    ("The Hole|Ring from High Scale Kirn", &["High Scale Kirn=-20, 260"]),
    ("City of Mist|Lhranc (final fight): give Corrupted Ghoulbane, Heart of the Innocent, Head of the Valiant, Will of Innoruuk", &["Lhranc=0, 90"]),
    ("Lake Rathetear|Eldreth: give Combined Parchment, 2 Bottles of Milk, 100pp", &["Eldreth=2621, -556"]),
    ("Castle Mistmoore|Glowing Sword Hilt", &["Xicotl=-190, 95"]),
    ("South Karana|Brother Hayle: SoulFire final turn-in", &["Brother Hayle=-1500, 2250"]),
    ("Highpass Hold|Anson McBale (spawn him, say \"I need to see Stanos\")", &["Smuggler placeholder=34, 327"]),
    ("Burning Woods|Telin Darkforest: start (say \"action\") and the Swiftwind turn-in", &["Telin Darkforest=3240, 2880"]),
    ("North Karana|Xanuusus: Earthcaller turn-in", &["Xanuusus=1340, 500"]),
    ("East Cabilis|Get First Rite Pack from Master Raska", &["Master Raska=390.29, 113.16"]),
    ("East Cabilis|Turn in Dust + Clay + 2 Masks to Master Raska", &["Master Raska=390.29, 113.16"]),
    ("East Cabilis|Turn in 3 hands to Master Niska (not an Iksar master)", &["Master Niska=456, 32"]),
    ("East Cabilis|Buy Talon Southpaw book from the Court Chronicler", &["Court Chronicler=363, 48"]),
    ("Western Plains of Karana|Torch of Misty run", &["Misty Thicket=-130, -54", "South Ro=-3045, 1211", "Lake Rathetear=2430, 2580"]),
    ("East Cabilis|Talk to Lord Qyzar, then the Iksar crusader (bottom of west tower, about 1010,-100)", &["Iksar crusader=1010, -100, -24"]),
    ("East Cabilis|Turn in Glowing Skull + Squire’s Khukri to Lord Korzin", &["Lord Korzin=1061, -172, 45"]),
    ("East Cabilis|Ask Lord Qyzar \"What of the visceral dagger?\"", &["Lord Qyzar=1005, -150"]),
    ("Warsliks Woods|Find the iksar knight (Grizzle)", &["Forest giant=-960, 1090"]),
    ("Warsliks Woods|Scroll in a Bottle (ground spawn)", &["Scroll=4235, 4220"]),
    ("Swamp of No Hope|Tome Binder", &["Raider spawn 1=2275, -193, 15", "Raider spawn 2=2390, 293"]),
    ("Firiona Vie (Tomar’s Terrorfields)|Give Coin to Tracker Azeal when he kneels at the boulder", &["Boulder=-2560, -1520"]),
    ("Firiona Vie (Tomar’s Terrorfields)|Charasis Tome", &["Drachnid spy=667, -1769"]),
    ("Temple of Droga|Give 3 keys to an enslaved iksar", &["Enslaved iksar=-198, 1307, -252"]),
    ("Temple of Droga|Combine 6 scrolls + needle at the pottery wheel", &["Pottery wheel=-197, 1114, -249"]),
    ("Dalnir|Dagger Hilt", &["Wry imprecator=259, -887"]),
    ("Dalnir|Sharp Metal Shard", &["Shy imprecator=205, -610, -190"]),
    ("Dalnir|Jagged Metal Shard", &["Sly imprecator=10, -155, -180"]),
    ("Frontier Mountains|Combine keys in the base, turn in with Copper + Bronze Shackles to Veltar", &["Veltar=-2196, 1664"]),
    ("Timorous Deep|Talk to an Iksar master (Rinmark) at -5055,2790", &["Rinmark=-5055, 2790"]),
    ("Timorous Deep|Give The Great Oowomp 5 gold (+5725,3120)", &["The Great Oowomp=5725, 3120"]),
    ("West Cabilis|Talk to Marthor (-352,-119,-52, tunnels), show Tynnonium", &["Marthor=-352, -119, -52"]),
    ("Howling Stones|Gandan Tailfist (278,-15,-175): Flayed Skin Tome + Satchel of Flayed Skin", &["Gandan Tailfist=278, -15, -175"]),
];
