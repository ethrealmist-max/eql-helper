#!/usr/bin/env python3
"""Every item's icon number from the EQL wiki (the lucy_img_ID on each item page)
-> src/data/wiki_item_icons.json {item name: icon number}, plus redirect names.

usage: python3 tools/wiki_item_icons.py src/data/wiki_item_icons.json
"""
import json
import re
import sys
import time

import npc_locs as N

ICON = re.compile(r"\|\s*lucy_img_ID\s*=\s*(\d+)")
NAME = re.compile(r"\|\s*itemname\s*=\s*([^\n|]+)")


def main():
    out_path = sys.argv[1]
    pages = sorted(set(N.members("Items")) | set(N.members("Quest Items")))
    print(f"{len(pages)} item pages")
    icons = {}
    for i in range(0, len(pages), 50):
        r = N.api(action="query", prop="revisions", rvprop="content", rvslots="main", titles="|".join(pages[i:i + 50]))
        for p in r["query"].get("pages", []):
            if "revisions" not in p:
                continue
            c = p["revisions"][0]["slots"]["main"]["content"]
            m = ICON.search(c)
            if not m or int(m.group(1)) <= 0:
                continue
            ic = int(m.group(1))
            icons[p["title"]] = ic
            n = NAME.search(c)
            if n and n.group(1).strip() and n.group(1).strip() != p["title"]:
                icons.setdefault(n.group(1).strip(), ic)
        if i % 2000 == 0:
            print(f"  {i}/{len(pages)} ({len(icons)} icons)")
        time.sleep(0.15)
    # names that redirect to item pages ("Outlander's Head" -> "An Outlander's Head")
    reds = []
    cont = {}
    while True:
        r = N.api(action="query", list="allredirects", arnamespace=0, arprop="title", arlimit=500, arunique=0, **cont)
        reds += r["query"].get("allredirects", [])
        if "continue" not in r or len(reds) > 60000:
            break
        cont = {"arcontinue": r["continue"]["arcontinue"]}
    json.dump(dict(sorted(icons.items())), open(out_path, "w"), indent=0, ensure_ascii=False)
    print(f"{len(icons)} item icons")


if __name__ == "__main__":
    main()
