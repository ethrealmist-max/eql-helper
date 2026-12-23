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
