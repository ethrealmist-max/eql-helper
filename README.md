# EQL Helper

A desktop helper for **EverQuest Legends** (Windows). It reads the files the game already writes - your
log file and `/outputfile` exports - and turns them into quest checklists, loot and drop tracking,
a damage meter, an in-game overlay and more.

**It never touches the game.** No memory reading, no injection, no automation: only files on disk
and public websites (mainly the [EQL wiki](https://eqlwiki.com)).

![EQL Helper's Home screen: tracked quests with their next steps, game exports, problems to fix and where to go next](docs/screenshot.png)

## Get it

1. Download `EQL-Helper.exe` from the newest [release](../../releases/latest).
2. Put it in its own folder (it keeps its settings and data next to itself) and run it.
3. Windows may say "Windows protected your PC" because the program isn't code-signed: click
   **More info**, then **Run anyway**.
4. Follow the setup checklist: point it at your EverQuest Legends folder and turn on `/log on` in game.

New versions: the app checks GitHub for updates and tells you when one is out. Nothing is installed until you
click Update now (Settings > Data & updates).

## What's in it

- **Quests** - Iksar class quests, the Di'Zok rings, every Epic 1.0 and Nektropos Castle, step by step
  from the EQL wiki (as well as other sources), with /way buttons, what's needed in your zone, a trip planner and Plane of Sky.
- **Items** - your quest items (from `/outputfile inventory`), spare quest items, loot history, drop rates
  from your own kills.
- **Character** - experience per loadout, gear loadouts, a gear optimizer, buffs & spell stacking,
  Motes & Fragments of Potential, factions, tradeskills.
- **Combat** - damage meter, fight history, kill tracker, named spawn timers, raid lockouts.
- **World** - your game's zone maps with quest pins, a leveling route, Norrath time.
- An optional **overlay** on top of the game.

## Building it yourself

Rust, cross-compiled from Linux: `cargo build --release --target x86_64-pc-windows-gnu`
(needs `mingw-w64`). Raising the version in `Cargo.toml` on `main` makes GitHub build and publish a release
(notes from `RELEASE_NOTES.md`).

Not affiliated with Daybreak Game Company. EverQuest is a registered trademark of Daybreak Game Company LLC.
