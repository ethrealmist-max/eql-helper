#!/usr/bin/env python3
"""Cross-reference every quest item across the EQL wiki's own pages:
  - which NPCs drop it in EverQuest Legends (the loot list on each NPC page, with the NPC's zone)
  - which quests its item page says it's for, and what that page calls it
Writes quests.json "item_xref": {item: {"npcs": [[npc, zone], ...], "quests": [page, ...], "page": title}}
and prints the items whose sites disagree with the quest data.

usage: python3 tools/item_xref.py src/quests.json      (after eql_item_names.py)
"""
import json
import re
import sys
import time

import npc_locs as N
from eql_item_names import k

LINK = re.compile(r"\[\[([^\]|#]+)(?:\|[^\]]*)?\]\]")


def field(c, name):
    m = re.search(r"\|\s*" + name + r"\s*=(.*?)(?:\n\|\s*\w+\s*=|\}\}\s*</onlyinclude>|\n\}\})", c, re.S)
    return m.group(1) if m else ""


def main():
    path = sys.argv[1]
    d = json.load(open(path))
    names = d.get("item_names") or {}
    # items the quests use (by the game's name)
    uses = {}
    for q in d["quests"]:
        page = q.get("url", "").rsplit("/", 1)[-1].replace("_", " ")
        for s in q["stages"]:
            for st in s["steps"]:
                for it in (st.get("item"), st.get("reward")):
                    if it:
                        it = names.get(it, it)
                        uses.setdefault(it, set()).add((q["id"], page))
    # 1. EQL NPC loot lists
    pages = sorted(set(N.members("NPCs")) | set(N.members("Named Mobs")))
    loot = {}
    for i in range(0, len(pages), 50):
        r = N.api(action="query", prop="revisions", rvprop="content", rvslots="main", titles="|".join(pages[i:i + 50]))
        for p in r["query"].get("pages", []):
            if "revisions" not in p:
                continue
            c = p["revisions"][0]["slots"]["main"]["content"]
            zone = N.zone_of(field(c, "zone")) if field(c, "zone") else ""
            for x in LINK.findall(field(c, "known_loot")):
                loot.setdefault(k(x), []).append([p["title"], zone])
        time.sleep(0.15)
    print(f"EQL NPC loot lists: {len(loot)} items")
    # 2. the item pages
    items = sorted(uses)
    info = {}
    for i in range(0, len(items), 50):
        b = items[i:i + 50]
        r = N.api(action="query", prop="revisions", rvprop="content", rvslots="main", titles="|".join(b), redirects=1)
        q = r["query"]
        norm = {x["from"]: x["to"] for x in q.get("normalized", [])}
        red = {x["from"]: x["to"] for x in q.get("redirects", []) or []}
        got = {p["title"]: p for p in q.get("pages", [])}
        for n in b:
            t = red.get(norm.get(n, n), norm.get(n, n))
            p = got.get(t)
            if not p or "revisions" not in p:
                continue
            c = p["revisions"][0]["slots"]["main"]["content"]
            info[n] = {
                "page": t,
                "quests": sorted({x.strip() for x in LINK.findall(field(c, "relatedquests"))}),
                "dropsfrom": sorted({x.strip() for x in LINK.findall(field(c, "dropsfrom"))}),
            }
        time.sleep(0.2)
    xref = {}
    odd_quest, no_link = [], 0
    for n in items:
        e = {"npcs": loot.get(k(n), [])[:12], "quests": (info.get(n) or {}).get("quests", []), "page": (info.get(n) or {}).get("page", "")}
        if e["npcs"] or e["quests"] or e["page"]:
            xref[n] = e
        if not e["page"]:
            no_link += 1
        # is the item page linked to the quest that uses it?
        if e["quests"]:
            ours = {pg.lower() for _, pg in uses[n]}
            theirs = {x.lower() for x in e["quests"]}
            if not ours & theirs:
                odd_quest.append((n, sorted(uses[n])[:2], e["quests"][:3]))
    d["item_xref"] = xref
    json.dump(d, open(path, "w"), indent=0, ensure_ascii=False)
    with_npcs = sum(1 for v in xref.values() if v["npcs"])
    print(f"{len(items)} quest items: {with_npcs} have EQL drop NPCs, {len(info)} have an EQL wiki page, {no_link} have none")
    print(f"items whose wiki page names other quests than ours: {len(odd_quest)}")
    for o in odd_quest:
        print("  ", o)


if __name__ == "__main__":
    main()
