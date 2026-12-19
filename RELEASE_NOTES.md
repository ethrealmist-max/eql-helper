EQL Helper 1.5.3

- Spell timers use the spell's own duration (what the game's tooltip shows): Mesmerization VIII
  counts down 42 seconds. When that's up the timer says RECAST - it can drop any moment within the
  next server tick.
- Crowd-control spell ranks add 10% each (Mesmerization VIII = 42 s in game), not 7.5%.
- A mez, charm, root or fear that's broken early no longer teaches the app a short duration, and
  re-mezzing the same mob no longer ends the new timer. Durations learned wrongly before are fixed.
- The recast warning (red + chime) now covers slows, cripples, snares and other debuffs too.
- README: a full, easy-to-read feature list.
