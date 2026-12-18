#!/usr/bin/env python3
"""Every NPC's zone and location from the EQL wiki -> quests.json "npc_locs".

Reads every page in Category:NPCs and Category:Named Mobs, plus every NPC/mob name the
quest data mentions (some pages have no category). Stores
    npc_locs[name] = [zone, ["x, y[, z]", ...]]
where each location is in /way order exactly as the wiki writes it.

usage: python3 tools/npc_locs.py src/quests.json
"""
import json
import re
import sys
import time
import urllib.parse
import urllib.request

API = "https://eqlwiki.com/api.php?"
NUM = r"[+-]?\d+(?:\.\d+)?"
PAIR = re.compile(rf"\(?\s*({NUM})\s*,\s*({NUM})(?:\s*,\s*({NUM}))?\s*\)?")
ZONE = re.compile(r"^\|[ \t]*zone[ \t]*=[ \t]*(.*)$", re.M | re.I)
LOC = re.compile(r"^\|[ \t]*location[ \t]*=[ \t]*(.*)$", re.M | re.I)
LINK = re.compile(r"\[\[([^\]|]+)(?:\|([^\]]+))?\]\]")


def api(**p):
    p.update(format="json", formatversion=2)
    for attempt in range(5):
        try:
            req = urllib.request.Request(API + urllib.parse.urlencode(p), headers={"User-Agent": "eql-helper (personal quest helper)"})
            return json.load(urllib.request.urlopen(req, timeout=60))
        except Exception as e:  # noqa: BLE001
            print("  retry:", e)
            time.sleep(2 + attempt * 3)
    raise SystemExit("wiki not reachable")


def members(cat):
    out, cont = [], {}
    while True:
        r = api(action="query", list="categorymembers", cmtitle="Category:" + cat, cmlimit=500, cmnamespace=0, **cont)
        out += [m["title"] for m in r["query"]["categorymembers"]]
        if "continue" not in r:
            return out
        cont = {"cmcontinue": r["continue"]["cmcontinue"]}


def zone_of(raw):
    raw = raw.strip()
    m = LINK.search(raw)
    if m:
        # [[Cabilis|East Cabilis]] -> the shown name is what the game says
        return (m.group(2) or m.group(1)).strip()
    return re.sub(r"<[^>]+>|'''?", "", raw).split("<br")[0].strip()


def locs_of(raw):
    raw = re.sub(r"<[^>]+>", " ", raw)
    out = []
    for m in PAIR.finditer(raw):
        # skip the "100" of "100% @ (x, y)": a pair needs a comma, which PAIR already demands
        out.append(", ".join(x for x in m.groups() if x))
    return out


def main():
    path = sys.argv[1]
    d = json.load(open(path))
    names = set()
    for cat in ("NPCs", "Named Mobs"):
        ms = members(cat)
        print(f"Category:{cat}: {len(ms)} pages")
        names.update(ms)
    # names the quests use that may have no category
    for q in d["quests"]:
        for s in q["stages"]:
            for st in s["steps"]:
                if st.get("npc"):
                    names.add(st["npc"])
                for h in st.get("how") or []:
                    for m in h.get("mobs") or []:
                        names.add(m)
                    if h.get("npc"):
                        names.add(h["npc"])
    quest_names = set(names)
    for sp in (d.get("spawns") or {}).values():
        names.add(sp["name"])
    names = sorted(n for n in names if n and len(n) < 90)
    print(f"looking up {len(names)} names")
    out = {}
    for i in range(0, len(names), 50):
        batch = names[i:i + 50]
        r = api(action="query", prop="revisions", rvprop="content", rvslots="main", titles="|".join(batch), redirects=1)
        for p in r["query"].get("pages", []):
            if "revisions" not in p:
                continue
            c = p["revisions"][0]["slots"]["main"]["content"]
            lm = LOC.search(c)
            zm = ZONE.search(c)
            locs = locs_of(lm.group(1)) if lm else []
            zone = zone_of(zm.group(1)) if zm else ""
            if locs or zone:
                out[p["title"]] = [zone, locs[:6]]
        # a name the quests spell differently from the page title (redirects): keep both
        for rd in r["query"].get("redirects", []) or []:
            if rd["to"] in out:
                out[rd["from"]] = out[rd["to"]]
        if i % 1000 == 0:
            print(f"  {i}/{len(names)}  ({len(out)} with a zone or location)")
        time.sleep(0.2)
    # names the quests use that have no page of that exact name: ask the wiki's search
    # ("Zimor" -> "Librarian Zimor", "a lesser spirit" -> "A lesser spirit")
    def k(n):
        n = n.lower().replace("’", "'").replace("`", "'")
        for p in ("a ", "an ", "the "):
            if n.startswith(p):
                n = n[len(p):]
        return " ".join(n.split())
    known = {k(t) for t in out}
    extra = ["Zimor", "Oxyn", "Niska", "Rinmark", "Denkin Strongpick", "Tome Keeper", "Icebound Spirit"]
    unresolved = sorted({n for n in names if k(n) not in known} | set(extra))
    unresolved = [n for n in unresolved if n in extra or any(n == x for x in quest_names)]
    print(f"searching the wiki for {len(unresolved)} names with no page")
    alias = {}
    for n in unresolved:
        r = api(action="query", list="search", srsearch=n, srlimit=5, srnamespace=0)
        for hit in r["query"]["search"]:
            t = hit["title"]
            if k(t) == k(n) or k(t).endswith(" " + k(n)) or (k(n).endswith("strongpick") and "strongpick" in k(t)):
                alias[n] = t
                break
        time.sleep(0.2)
    need = sorted(set(alias.values()) - set(out))
    for i in range(0, len(need), 50):
        r = api(action="query", prop="revisions", rvprop="content", rvslots="main", titles="|".join(need[i:i + 50]), redirects=1)
        for p in r["query"].get("pages", []):
            if "revisions" not in p:
                continue
            c = p["revisions"][0]["slots"]["main"]["content"]
            lm, zm = LOC.search(c), ZONE.search(c)
            locs = locs_of(lm.group(1)) if lm else []
            zone = zone_of(zm.group(1)) if zm else ""
            if locs or zone:
                out[p["title"]] = [zone, locs[:6]]
    n_alias = 0
    for n, t in alias.items():
        if t in out and n not in out:
            out[n] = out[t]
            n_alias += 1
    print(f"matched {n_alias} names to wiki pages by search")
    d["npc_locs"] = out
    with_loc = sum(1 for v in out.values() if v[1])
    print(f"npc_locs: {len(out)} NPCs, {with_loc} with a location")
    json.dump(d, open(path, "w"), indent=0, ensure_ascii=False)


if __name__ == "__main__":
    main()
