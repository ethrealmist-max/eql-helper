# EQL Helper

A desktop helper for **EverQuest Legends** (Windows). It reads the files the game already writes - your
log file and `/outputfile` exports - and turns them into quest checklists, loot and drop tracking,
a damage meter, an in-game overlay and more.

**It never touches the game.** No memory reading, no injection, no automation: only files on disk
and public websites (mainly the [EQL wiki](https://eqlwiki.com)).

![EQL Helper's Home screen: the current objective, tracked quests with their next steps, game exports, things that need your attention and where to go next](docs/screenshot.png)

## Get it

1. Download `EQL-Helper.exe` from the newest [release](../../releases/latest).
2. Put it in its own folder (it keeps its settings and data next to itself) and run it.
3. Windows may say "Windows protected your PC" because the program isn't code-signed: click
   **More info**, then **Run anyway**.
4. Follow the setup checklist: point it at your EverQuest Legends folder and turn on `/log on` in game.

New versions: the app checks GitHub for updates and tells you when one is out. Nothing is installed until you
click Update now (Settings > Data & updates).

## What's in it

Everything is read from your log file, your `/outputfile` exports and public sites. Hover almost anything
in the app for an explanation, or press **F1** for the full glossary.

### 🏠 Home
- **At a glance** - your character, level and experience rate, the zone you're in, tracked quests with
  their next step, what's needed in this zone, problems to fix (quest items in storage, loot filter, missing
  exports), where to go next, raid lockouts and recent quest loot.
- **This session** - coin, Motes and Fragments of Potential, experience, AA, kills and deaths since you
  logged in, and the last things you looted with what happened to each (kept, sold and for how much,
  Tradeskill Depot, Dragon's Hoard, currency, collection). Earlier sessions are listed too, and so are
  your recent Dungeon Crawls with a guess at each reward's experience (worked out for real at your next
  level-up).
- **🏰 Dungeon Crawls** - your crawls compared by zone and difficulty: experience per hour (kills plus
  reward), kills to finish, average time, motes per hour, fragments and items per run, for runs near
  your level or all levels. Plus your Dungeon Crawler's Reincarnation Token progress.
- **📜 Log search** - search every line of your logs, archived ones too: what someone said, a mob, an item.
  Filter by chat type, who said it and when, click a line to read the lines around it. Coloured with your
  own in-game chat colours.
- **Patch notes** - the latest EQL patch notes, with new ones marked.
- **Your game exports** - which `/outputfile` files the app has and how old they are, with one-click copy
  of each command.

### 📜 Quests
- Iksar class quests, the Di'Zok rings, every Epic 1.0, Nektropos Castle access and more, step by step from
  the EQL wiki (plus TAKP and Allakhazam for spawn points and drops). Each epic follows the wiki's
  checklist stage by stage, with the walkthrough for each stage and a "Before you start" box. The Monk
  epic includes the headband, sash and Robe of the Lost Circle quests as sub-quests.
- Every step has a plain-English line, 📍 buttons that copy a `/way`, and right-click links to the wiki,
  Allakhazam and TAKP.
- Steps tick themselves off from your log: items looted, hand-ins, NPC replies.
- **Trip planner** - everything your tracked quests need, ordered as one trip.
- **Quest checklist** (the community checklist), **Plane of Sky** and **Achievements** (zone keys included).
- Hover an icon (🏦, 📦, ⚔...) to see what it means.

### 🎒 Items
- **Quest items** you're holding: which quest uses each and who to give it to.
- **Spares** - quest items you no longer need.
- **💎 Exaltations** - every Exaltation you own, which item it's in (worn, Equipment collection, bags,
  bank) or whether it's loose, with its effects from the wiki.
- **Loot history** and **drop rates** counted from your own kills - by item, by mob or by zone.

### 🧝 Character
- Level, classes and experience per class trio (with a ✏ to correct it).
- **♻ Reincarnation planner** - reads your reincarnations from your log and plans every class to rank 3 in
  the fewest, cheapest runs, each with a trio that can heal and kill, then the races. Pick your own next
  runs and it adjusts and warns you; race priorities, unlocks and healer rules are yours to set.
- **Gear loadouts** and a **gear optimizer** - the best gear you own for your classes, slot by slot,
  scored with your own stat weights (tiers and Exaltations included).
- **Buffs & spell stacking** - which of your spells got blocked or overwritten, and a checker that
  predicts what stacks (game spell data, with the wiki's slots for spells it lacks - still being researched).
- **Spell ranks** read from your log, and the spells you're still missing with where to get them.
- **Potential** - Motes and Fragments looted, how fast, where from; a sortable rates table.
- **Factions** and **Tradeskills** (what to make next at your skill, from what you have).

### ⚔ Combat
- **Damage meter** - live, per attacker and per spell; pets are shown with their owner. Copy a summary
  for `/gsay` or Discord.
- **Fight history** and a **kill tracker** (kills, time to kill, your DPS, drops).
- **Spawn timers** for named mobs - the wiki's respawn time, the shortest gap you've seen, or your own.
- **Raid and instance lockouts.**

### 🗺 World
- Your game's own zone maps with quest pins and your own 📌 pins.
- A leveling route through your quests.
- **Norrath time** and alarms for day/night spawns (Malka Rale, Tracker Azeal, Lurking Hopeful and more).

### 🪟 Overlay
An optional always-on-top window over the game that sizes itself to what it shows:
- your next quest steps and what's needed in this zone
- spell timers (mez, charm, root, slows, debuffs, clickies) with a warning so you can recast in time
- info on the mob you're fighting, named respawns here, game-time alarms
- the last three alerts (quest items looted, steps done, timers)

### ⚙ Settings & data
- A **setup checklist** with a fix button on every line.
- **Update quest data** pulls the newest quests from the wiki and from this repository - no new app version
  needed - and logs which quests changed.
- **Offline Only Mode** - one switch that stops all internet use.
- **Fits your screen** - text follows your Windows display scaling for whichever monitor the app is on
  (a sharp screen left at 100% gets a readable size anyway), grows a little in a big window, and A+ / A-
  adjust it. The window reopens where you left it.
- **Backups** when you ask (or once a day if you turn it on), a **character picker** for more than one
  character, a **Report a problem** button, sounds and night mode.

## Building it yourself

Rust, cross-compiled from Linux: `cargo build --release --target x86_64-pc-windows-gnu`
(needs `mingw-w64`). Raising the version in `Cargo.toml` on `main` makes GitHub build and publish a release
(notes from `RELEASE_NOTES.md`).

Not affiliated with Daybreak Game Company. EverQuest is a registered trademark of Daybreak Game Company LLC.
