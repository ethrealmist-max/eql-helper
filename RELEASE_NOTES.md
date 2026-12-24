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
