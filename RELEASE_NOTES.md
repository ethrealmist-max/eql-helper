EQL Helper 2.3.3

New in 2.3.3:

- Search Wiki (Ctrl+Shift+K): look anything up on the EQL wiki without leaving the app. Type a name
  or topic, press Enter, and click a page in the list to open it in your browser. It uses your wiki
  username from Settings > Data & Updates.
- The app's own search is now called Find in App (Ctrl+K), so it's clear it only looks at what's
  already in EQL Helper. If it finds nothing, it offers to search the wiki instead.
- Fixed: the search results list only showed about one row at a time.
- Fixed: clicking inside the search window could close it.

Everything else since 2.3.0, in case you skipped a version:

From 2.3.2:

- Easier on the EQL wiki: the app now checks it for quest changes and patch notes once a day, instead
  of every 20 minutes and at every start. If a check fails, it tries again in an hour. Official patch
  notes are still checked every 20 minutes, and you can check the wiki yourself at any time.
- The top bar now shows when your in-game time and your quest data were last synced, with a Sync Now
  link that asks the wiki what changed and updates your quests if any of their pages did.

From 2.3.1:

- Fixed: the EQL wiki works again. Since December 31 the wiki only answers apps that say who is
  asking, so quest updates, item stats and wiki patch notes had stopped. Add a username in
  Settings > Data & Updates > EQL Wiki Sign-In (no password needed). The wiki sees that name, your
  IP address and the pages the app asks for; its administrators can see signed requests for 24 hours.
- Fixed: lookups the wiki refused were remembered as "nothing found". They're forgotten once and
  looked up again.
- Raid lockouts are redesigned: Raid Targets, Kill Log, Instances and Options each have their own
  page, with search, All / Remaining / Killed filters and a progress bar.
- Lockouts can be switched on and off with a click. Green ones come from your log, purple ones are
  marked by you, and one you untick stays off when your logs are read again.
- Quest checklists are redesigned: the current step is highlighted with where to go and a /way
  button, Jump to Step takes you to it, and the list can show All, My Classes or Tracked quests.
- Next Up and the overlay now agree: both show the earliest step you haven't finished.
- The overlay is redrawn, with a card for your current step: what to do, where, and the /way.
- Fixed: overlay text could look scrambled when the app opened.

From 2.3.0:

- Loot History is now a timeline of everything you loot: one row per drop, newest first, with when,
  which mob or chest, the zone, and what happened to it - kept in your bags, sold (and for how
  much), stored in your Tradeskill Depot or Dragon's Hoard, put in your collections or currency,
  merged into your collection, or destroyed. It updates when you sell or deposit something later.
  Filter by item, mob or zone, by what happened, or show quest items only. It's built from your
  logs, so it goes back as far as they do (the first start re-reads them once).
- "My Quest Items" is now just "Quest Items".
- Fixed: tables with an icon in them (like the reward column of your Dungeon Crawl runs) no longer
  push the rest of the row one column over.

EQL Helper 2.3.2

- Easier on the EQL wiki: the app now checks it for quest changes and patch notes once a day, instead
  of every 20 minutes and at every start. If a check fails, it tries again in an hour. Official patch
  notes are still checked every 20 minutes, and you can check the wiki yourself at any time.
- The top bar now shows when your in-game time and your quest data were last synced, with a Sync Now
  link that asks the wiki what changed and updates your quests if any of their pages did.

EQL Helper 2.3.1

- Fixed: the EQL wiki works again. Since December 31 the wiki only answers apps that say who is
  asking, so quest updates, item stats and wiki patch notes had stopped. Add a username in
  Settings > Data & Updates > EQL Wiki Sign-In (no password needed). The wiki sees that name, your
  IP address and the pages the app asks for; its administrators can see signed requests for 24 hours.
- Fixed: lookups the wiki refused were remembered as "nothing found". They're forgotten once and
  looked up again.
- Raid lockouts are redesigned: Raid Targets, Kill Log, Instances and Options each have their own
  page, with search, All / Remaining / Killed filters and a progress bar.
- Lockouts can be switched on and off with a click. Green ones come from your log, purple ones are
  marked by you, and one you untick stays off when your logs are read again.
- Quest checklists are redesigned: the current step is highlighted with where to go and a /way
  button, Jump to Step takes you to it, and the list can show All, My Classes or Tracked quests.
- Next Up and the overlay now agree: both show the earliest step you haven't finished.
- The overlay is redrawn, with a card for your current step: what to do, where, and the /way.
- Fixed: overlay text could look scrambled when the app opened.

EQL Helper 2.3.0

- Loot History is now a timeline of everything you loot: one row per drop, newest first, with when,
  which mob or chest, the zone, and what happened to it - kept in your bags, sold (and for how
  much), stored in your Tradeskill Depot or Dragon's Hoard, put in your collections or currency,
  merged into your collection, or destroyed. It updates when you sell or deposit something later.
  Filter by item, mob or zone, by what happened, or show quest items only. It's built from your
  logs, so it goes back as far as they do (the first start re-reads them once).
- "My Quest Items" is now just "Quest Items".
- Fixed: tables with an icon in them (like the reward column of your Dungeon Crawl runs) no longer
  push the rest of the row one column over.

EQL Helper 2.2.0

- Item hover cards: hover any item name to see its stats the way the game's item window shows
  them (slot, damage and delay, stats, effects, focus, classes and races), read from the item's
  EQL wiki page. The first hover fetches it, and after that it opens instantly. Upgraded tiers
  show the base item's stats.
- More of the app's buttons, labels and checkboxes use the new drawn icons in place of emoji:
  Quests, the map, the trip planner, spell stacking, combat, achievements, Settings and the overlay.
- A new screenshot on the GitHub page.

EQL Helper 2.1.0

- A new look throughout: hand-drawn icons replace the emoji on buttons, menus and right-click menus.
- A drawn "EQL HELPER" logo next to Zirael at the top left.
- The left-hand menu is redrawn, with the Back and Forward buttons now at its top.
- Headings have a short coloured underline, and titles use Title Case.
- The top bar rearranges itself neatly on narrow windows and at large text sizes, and Zirael
  always stands on its bottom line.
- Current objective: "Switch quest" shows how many quests you can switch to, and on narrow
  windows the field notes move below the objective instead of being squeezed beside it.
- Small text on Home is a little larger, and Recent Dungeon Crawls shows the last 10 runs.
- Night mode is a little brighter and easier to read.

EQL Helper 2.0.1

- The app icon now comes in every size Windows uses (16 to 256 pixels), so Zirael shows up sharp
  on the taskbar, in the tray, in Alt+Tab and in File Explorer. If you still see the old icon after
  updating, Windows is showing a saved copy: close the helper, press Windows+R and run
  ie4uinit.exe -show.

EQL Helper 2.0.0

- Meet Zirael, the helper's new guide. She stands in the top-left corner, and she's the app's icon.
- A new look: crimson and rose colours throughout.
- "Current objective" at the top of Home: the next step of the quest you're on, with buttons to
  complete it, open the quest, show its zone on the map or copy its /way. "Switch quest" picks
  another tracked quest, and the new Pin buttons on tracked quests choose which one shows here.
- Field notes beside it: where to go next and a quick way to your session details.
- On windows 1200 pixels or wider, the sections move to a menu down the left side.
- The tray icon now finds the right window when two copies of the helper are open.

EQL Helper 1.8.0

- Quest data rebuilt from the EQL wiki as it is today (December 29).
- All 16 Epic 1.0s now come straight from the wiki's new standard epic pages, step for step:
  - "Items you can get any time" first, each marked with the stage that needs it.
  - Then every stage of the wiki's checklist, with NPC spots from the walkthrough.
  - Each stage has a "How to do this stage" section with the wiki's walkthrough for it.
  - Each epic has a "Before you start" box with the wiki's warnings, the fights to plan for and
    who needs what faction. Factions the wiki names (Druid, Paladin, Ranger) are checked against
    your /outputfile faction export.
- Monk Epic: the Robe of the Lost Circle quests are now sub-quests under it - the headband quests
  up to the Purple Headband, the sash quests up to the Red Sash of Order, and the robe itself (Brother
  Qwinn, Brother Zephyl and the tailoring combine). They're listed under the Monk epic, its page
  shows their progress, and starring the epic stars them too, so their items are tracked.
- Monk Shackle #7 (Tynnonium) follows the wiki: the third mark is now the Mark of Clarity, from the
  item that matches your random tome (all ten tomes are listed in the stage's guide).
- Whistling Fists follows the rewritten wiki page: Marthor is optional (he can't be reached right
  now), Gandan Tailfist's new spot, and Brother Balatin is killed for the Ancient Thin Flute.
- Monk Shackles #5 and #6: Tektite is now in Cabilis, the Scarlet Stone comes from Tomar's
  Terrorfields, and the keys are A Nickel Key and A Copper Key (the optional Bronze Key is gone).
- Crusader's Tests: the wiki's new tips - the two things to say for the Test of the Zealot, the
  Scroll in a Bottle's 5-minute respawn, Pages of a Tome from the auction house, and the Mirror of
  Self-Loathing also dropping from Drusella Sathir.
- Warrior Pikes now include Champion's Mancatcher (#6), Warlord Mancatcher (#7) and Pride of the
  Legion (#8), which the wiki has added.
- Ticked steps carry over: the app re-finds each tick by its item or NPC when steps move.
- Monk Epic, the Kaiaren hand-ins: each step points at the right Kaiaren (mad in the ruins, sane in
  the hut by the lake), and red warnings spell out the exact order - the book alone to the mad one,
  that same book alone to the sane one for the Book of Celestial Fists, and only then the fangs with
  the new book.
- Quest data now looks one step deeper: every step is checked against the wiki pages of its NPCs
  and items. What those pages say that the quest page doesn't shows on the step as a "📖 check"
  (open its details), for example:
  - Red Sash of Order: both monks it drops from can't be attacked, so the sash quests are the way.
  - Necromancer Epic: the bone golem's page says it doesn't spawn on EQL servers.
  - Flowing Black Robe: Vekis is possibly not in game yet.
  - Di'Zok Ring 2: the hand-ins now name the right zones (Temple of Droga, Frontier Mountains,
    Warsliks Woods) instead of all Chardok.
- Steps can carry a red must-read warning that shows even when the step's details are folded.
- Quest steps are one line each now. "⏵ details" on a step opens how to do it (the plain-English
  line, /way buttons, what to kill, the wiki's notes), and "Show all details" at the top of a quest
  (or the trip planner) opens them all. Your own notes on a step always show.
- Dungeon Crawls: had to leave a crawl and go back in to finish it? Under Home > Dungeon Crawls >
  Your runs (and in This session), "🔗 Join with next run" adds the unfinished part to the run you
  finished, so kills, experience and loot count as one run and only the time inside counts. "✖ Split"
  undoes it. "Not a full run" keeps a run listed but out of the averages. The app now notes when
  you zone out of an unfinished crawl (your logs are read again once to pick this up).
- Plane of Sky always covers all 16 classes, since the goal is unlocking every primary class. The
  top shows how many classes are finished and the tests done across them all. Your classes come
  first, and finished classes (unlock done or every test done) fold away at the bottom.
- Plane of Sky: click ○ next to an item to mark that you have it - for things in a collection or
  anywhere /outputfile can't see. Your marks stay through new exports and count everywhere the app
  checks what you have; click the ✔ again to clear one.

EQL Helper 1.7.7

- Doing the Rogue Epic 1.0 and Guise of the Coercer together: track both and each quest's page shows
  one combined order (shared chain once, then the epic, then a second parchment run for the Guise),
  with why and what it costs. "Needed in this zone" counts for both - one Stanos' Pouch, two of each
  parchment half, four Bottles of Milk, two Books of Souls - and marks Lore items you have to do
  one at a time. Tracking just one shows a button to track the other.
- The app's own update section and buttons now say "Update EQL Helper", so they aren't mixed up with
  updating quest data.
- "What's new" (and each GitHub release) shows just the newest version; earlier ones are folded away.
- Fight history keeps your newest 500 fights, plus up to 5,000 from named and raid encounters (every
  fight in an encounter with a named mob or raid boss), so the file stays small.
- Fights: mobs healing themselves or each other are no longer in the Healing table or totals - they
  get their own "Enemies healed" line.
- Log search: change any line colour yourself (🎨 Change the colours); it starts from your game's.
- Exaltations: effects the game's spell data doesn't cover are grouped from their EQL wiki
  description (Sebilite Pox is damage over time, Soul Bond a life tap, and so on).
- Exaltations: "Only what my classes can use" hides Exaltations and locked effects whose item none
  of your current three classes can use (items for ALL classes always show).
- Exaltations: pick a slot (Shoulders, Legs, Arms...) to see only Exaltations whose item goes there.
  Each slot shows how many match, and it works with "Only what my classes can use" and the search.
- Tidier layout:
  - A slimmer header with a "Search everything (Ctrl+K)" box next to the game clock.
  - Every warning lives in the 🚨 list at the top. Home shows a short summary that opens it, and a
    quest's page only warns about items that quest needs.
  - Tradeskills moved to Items. Settings' parts are now sub-tabs like every other section.
  - Each screen's tip line shows the first few times you open it, then hides itself (✖ hides it
    straight away; ❓ more or the ❓ button at the top always has the full help).
  - Status bar messages fade out after a minute.
  - In a narrow window, the Exaltations, Dungeon Crawls and fight tables drop their less important
    columns into the hover, and long fight names are shortened.
  - Buttons use the same words everywhere (🔄 Reload, ✖ Clear, 🗑 Remove, 📋 Copy), and three
    symbols that showed as empty boxes were replaced.
  - Spare quest items, Exaltations, Loot history and Plane of Sky have their own tip lines.

EQL Helper 1.7.6

- "Needs your attention": every notice has "Dismiss" (it comes back only if it changes, e.g. a new
  item) and "Remind me in 24h". Dismissed ones can be shown and brought back from the top of the list.

EQL Helper 1.7.5

- Your whole fight history gets graphs and hit dots: the first time you open this version, the app
  rebuilds the history from your logs and archives once, in the background (about 10 seconds for
  5,000+ fights), the same as the "Rebuild from my logs" button.

EQL Helper 1.7.4

- Fight graph: hovering an attack or spell now puts a dot at the exact second of every hit (two in
  the same second stack up, so each one shows) as a small dot, and fights from before the dots were added say so
  instead of showing "0 hits".

EQL Helper 1.7.3

- Exaltations: search by an effect's name or by what it does - "spell haste", "life tap",
  "burning affliction", "damage proc", "rune"... - or click one of the "What they do" chips.
  Each effect shows what it does next to it.
- Exaltations: a new "Not unlocked yet" list - effects in your levelled items that can't come out
  yet, with the level that frees them (focus +1, click +2, worn +3, proc +4) and how many levels
  to go. The search covers these too.
- Fight graph: hover an attack or spell in the fight's tables (open a name with its arrow) and every
  time it landed shows as a dot on the graph - bigger dots for bigger hits. Hover a name to see all
  of their hits.

EQL Helper 1.7.2

- Overlay: a countdown when the server (or your zone) is going down, read from the game's
  "Server coming down in N minutes" messages, with a pop-up when it starts. The main window
  shows it too, in a box next to the compact-mode button (and in compact mode).
- Fights: a graph of damage done, damage taken and healing over the fight (hover to read a moment).
  Mobs healing themselves aren't counted in it.
- Destroying an item in EQL sells it: the money now shows on that loot line and counts in your
  session's coin.
- Lockouts: raid instances no longer count as using an instance charge, and a refunded charge
  (finishing a Dungeon Crawl) is shown as refunded.
- This session: motes and fragments for each recent Dungeon Crawl.
- Home: the two columns balance themselves (turn it off in Customize).

EQL Helper 1.7.1

- Reincarnation planner: as you pick your next run, it suggests classes that pair well. Pick a first
  class and the second slot shows suggestions; pick a second and the third does too (also as buttons
  under the picker). Suggestions always make a trio that heals and kills, keep the rest of your
  classes pairable, and favour classes at the same rank so there's no extra XP penalty. Hover one
  to see why.
- Fixed a case where the planner could take minutes to work out what still pairs up.

EQL Helper 1.7.0

- New Character > Reincarnation planner. It reads your reincarnations from your log and plans the
  rest: every class to rank 3 in as few, cheap runs as possible (classes at the same rank go
  together so none slows the others), never past rank 3, each with a trio that can heal and kill.
  Then, if you like, it keeps going for the races. Pick your own next runs and it adjusts the path,
  warns you if a choice leaves classes that can't make a working trio or pushes one past rank 3,
  and suggests other good trios. Race priorities start from a suggested order (damage and survival
  first) and are yours to change; you can also mark what's locked, fix counts with - / +, and choose
  whether Ranger and Beastlord heals count on their own.
- New Home > Log search: search every line of your logs, archived ones too - what someone said, a
  mob, an item. Filter by chat type, who said it, when, and which character. Click a line to read it
  in the log with the lines around it. Lines are coloured with your own in-game chat colours
  (from eqclient.ini).

EQL Helper 1.6.1

- The window title shows the character you're playing: name, level, classes and server
  (e.g. "EQL Helper - Aylia - Level 44 SHD/BRD/BER - Freeport"). It updates when you level,
  swap loadouts or switch characters.

EQL Helper 1.6.0

- Text size follows your Windows display scaling (100%, 125%, 150%...) for whichever monitor the
  app is on, and changes as you drag it between monitors. A sharp screen left at 100% gets a
  readable size anyway (4K is treated like 150%). "Fit to window" now only nudges it - up to 15%
  bigger in a big window - instead of blowing everything up on 4K screens. A+ / A- still adjust
  from there.
- The app remembers its size, place and whether it was maximized. On first start it opens at about
  three quarters of your screen. The right-hand panel and the quest list widen with the window.
- Cleaner Quests screen: the quest's name, rewards, progress and sources sit in one box, and the
  warnings are folded into one amber box. "Needed in this zone" shows one labelled line each for how,
  where, also, then and for.
- Dungeon Crawls: This session lists your recent crawls - how long each took, kills, experience
  from kills, and the reward experience. The game doesn't say how much the reward is, so the app
  guesses it (about 20% of the crawl's kill experience) and works out the real amount at your next
  level-up (marked ✔). The guess is also counted into your experience bar estimate.
- New Home > Dungeon Crawls: your crawls compared by zone and difficulty - experience per hour
  (kills plus reward), motes per hour, fragments and items per run - for runs near your level or all
  levels, and how many kills each one takes to finish (from zoning in to "You have completed the
  Dungeon Crawl"). Also your Dungeon Crawler's Reincarnation Token progress, read from the game's task lines.
- Experience from groups and bonus events now counts: "You gain party experience!" and "(with a
  bonus)" lines were being missed in experience totals, per-hour rates and your level estimate.
  Level-ups also count in This session again.
- Spell timers use the EQL wiki's duration whenever it states one (plus your rank); durations are
  only learned from your log for spells the wiki gives none for.
- This session: the Experience tile now says "Experience from kills", and a Crawl rewards tile
  shows the crawl reward experience.
- Exaltations: each one now shows only the effect it actually carries (the focus, click, worn or proc
  it was taken from), plus the classes and slots it brings with it from its source item.
- Home: "Needed here" puts each item on its own line with how to get it underneath, so long lines
  wrap. Cards and settings sections have clearer borders and a line under each title.
