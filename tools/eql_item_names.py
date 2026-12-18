#!/usr/bin/env python3
"""The item names EverQuest Legends itself uses: the loot lists on every NPC page of the EQL wiki
(e.g. Kwinn the Outlander drops "Outlander's Head", while the item's own page still has the
classic "An Outlander's Head"), plus /outputfile inventory exports if given.
Writes quests.json "item_names": {name the quests use: name the game uses} for every quest item
whose name differs only by an article ("A"/"An"/"The"), capitals or punctuation.

usage: python3 tools/eql_item_names.py src/quests.json [Inventory.txt ...]
"""
import json
import re
import sys
import time

import npc_locs as N

LINK = re.compile(r"\[\[([^\]|#]+)(?:\|[^\]]*)?\]\]")


def k(n):
    n = n.lower().replace("’", "'").replace("`", "'")
    for p in ("a ", "an ", "the "):
        if n.startswith(p):
            n = n[len(p):]
    return " ".join(re.sub(r"[^a-z0-9' ]", " ", n).split())


def main():
    path = sys.argv[1]
    d = json.load(open(path))
    pages = sorted(set(N.members("NPCs")) | set(N.members("Named Mobs")))
    print(f"reading the loot lists of {len(pages)} NPC pages")
    game = {}  # key -> name as the game spells it
    for i in range(0, len(pages), 50):
        r = N.api(action="query", prop="revisions", rvprop="content", rvslots="main", titles="|".join(pages[i:i + 50]))
        for p in r["query"].get("pages", []):
            if "revisions" not in p:
                continue
            c = p["revisions"][0]["slots"]["main"]["content"]
            m = re.search(r"\|\s*known_loot\s*=(.*?)(?:\n\|\s*\w+\s*=|\}\})", c, re.S)
            if not m:
                continue
            for x in LINK.findall(m.group(1)):
                x = x.strip()
                if x and not x.lower().startswith(("category:", "file:")):
                    game.setdefault(k(x), x)
        if i % 2000 == 0:
            print(f"  {i}/{len(pages)} ({len(game)} item names)")
        time.sleep(0.15)
    # the player's own inventory exports: names straight from the game
    for f in sys.argv[2:]:
        for line in open(f, encoding="utf-8", errors="ignore"):
            parts = line.rstrip("\n").split("\t")
            if len(parts) > 1 and parts[1] and parts[1] != "Empty" and parts[0] != "Location":
                game[k(parts[1])] = parts[1]
    used = set()
    for q in d["quests"]:
        for r in q.get("rewards") or []:
            used.add(r if isinstance(r, str) else r.get("name"))
        for s in q["stages"]:
            for st in s["steps"]:
                used.update(x for x in (st.get("item"), st.get("reward")) if x)
    fixes = {}
    for n in sorted(x for x in used if x):
        g = game.get(k(n))
        if g and g != n:
            fixes[n] = g
    d["item_names"] = fixes
    json.dump(d, open(path, "w"), indent=0, ensure_ascii=False)
    print(f"{len(game)} item names the game uses; {len(fixes)} quest item names corrected:")
    for a, b in fixes.items():
        print(f"  {a!r} -> {b!r}")


if __name__ == "__main__":
    main()
