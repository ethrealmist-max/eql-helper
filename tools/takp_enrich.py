#!/usr/bin/env python3
"""Second source after eqlwiki: TAKP AllaClone (allaclone.takproject.net), a classic-EverQuest
database with exact NPC spawn points and drop tables.

Run after build_quests.py and before zam_enrich.py:
    python3 tools/takp_enrich.py [src/quests.json]

eqlwiki always wins. TAKP only fills what eqlwiki left empty, and never touches the epics
(EverQuest Legends reworked every epic, TAKP has the classic versions):
  * quest NPCs with no location     -> TAKP spawn point   (way kind "takp")
  * kill sources with no location   -> TAKP spawn point, for mobs with 1-2 spawn points
  * items with no known source      -> TAKP "Dropped by" (zone + NPCs)
  * every item / NPC                -> a link to its TAKP page
Results are cached in tools/takp_cache.json.
"""
import html
import json
import os
import re
import sys
import time
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor

PATH = sys.argv[1] if len(sys.argv) > 1 else "src/quests.json"
CACHE = os.path.join(os.path.dirname(__file__), "takp_cache.json")
BASE = "https://allaclone.takproject.net"
UA = {"User-Agent": "EQL-Quest-Finder/1.0 (quest helper)"}
cache = json.load(open(CACHE)) if os.path.exists(CACHE) else {}

ZONE_FIX = {"Cabilis East": "East Cabilis", "Cabilis West": "West Cabilis", "The Overthere": "The Overthere"}


def get(url):
    if url in cache:
        return cache[url]
    for attempt in range(3):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=30) as r:
                body = r.read().decode("utf-8", "ignore")
            cache[url] = body
            return body
        except Exception as e:  # noqa
            if attempt == 2:
                print("  fetch failed", url, e, file=sys.stderr)
            time.sleep(1 + attempt)
    return None


def norm(s):
    return re.sub(r"[^a-z0-9]", "", s.lower().replace("_", " ").replace("`", "'"))


def search_all(kind, name):
    """every exact-name match -> [id] (same-named NPCs live in many zones)"""
    page = "advnpcs.php" if kind == "npc" else "items.php"
    b = get(f"{BASE}/{page}?iname={urllib.parse.quote_plus(name)}&isearch=Search")
    if not b:
        return []
    pat = r"npc\.php\?id=(\d+)>([^<]+)<" if kind == "npc" else r"item\.php\?id=(\d+)'[^>]*>([^<]+)<"
    return [m.group(1) for m in re.finditer(pat, b) if norm(html.unescape(m.group(2))) == norm(name)]


ZALIAS = {"eastcabilis": "cabilis", "westcabilis": "cabilis", "cabiliseast": "cabilis", "cabiliswest": "cabilis",
          "cryptofdalnir": "dalnir", "templeofdroga": "droga", "minesofnurga": "nurga", "oldsebilis": "sebilis",
          "ruinsofsebilis": "sebilis", "kurnstower": "kurnstower", "warslikswoods": "warslikswood", "frontiermountain": "frontiermountains"}


def zkey(z):
    k = re.sub(r"[^a-z0-9]", "", (z or "").lower())
    k = k[3:] if k.startswith("the") else k
    k = ZALIAS.get(k, k)
    return k[:-1] if k.endswith("s") else k


def pick_npc(name, zone):
    """(id, zone, points) for this name, preferring the one in `zone`"""
    ids = search_all("npc", name)
    if not ids:
        return None
    best = None
    for i in ids[:8]:
        z, pts = npc_spawns(i)
        if best is None:
            best = (i, z, pts)
        if zone and z and zkey(z) == zkey(zone):
            return (i, z, pts)
    return best


def search(kind, name):
    """exact-name match -> id"""
    page = "advnpcs.php" if kind == "npc" else "items.php"
    b = get(f"{BASE}/{page}?iname={urllib.parse.quote_plus(name)}&isearch=Search")
    if not b:
        return None
    pat = r"npc\.php\?id=(\d+)>([^<]+)<" if kind == "npc" else r"item\.php\?id=(\d+)'[^>]*>([^<]+)<"
    for m in re.finditer(pat, b):
        if norm(html.unescape(m.group(2))) == norm(name):
            return m.group(1)
    return None


def npc_spawns(npc_id):
    """(zone name, [(y, x, z) spawn points])"""
    b = get(f"{BASE}/npc.php?id={npc_id}")
    if not b:
        return None, []
    i = b.find("This NPC spawns in")
    if i < 0:
        return None, []
    j = b.find("Consider faction", i)
    sec = b[i:j if j > 0 else i + 20000]
    zm = re.search(r"zone\.php\?name=[^'\"]+['\"]>([^<]+)<", sec)
    zone = ZONE_FIX.get(html.unescape(zm.group(1)).strip(), html.unescape(zm.group(1)).strip()) if zm else None
    pts = re.findall(r"\(\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*\)", sec)
    return zone, pts


def item_drops(item_id):
    """[(zone, [npc names])] from the item page's 'Dropped by' section"""
    b = get(f"{BASE}/item.php?id={item_id}")
    if not b:
        return []
    i = b.find("Dropped by")
    if i < 0:
        return []
    j = min([x for x in (b.find("Handed in", i), b.find("Sold by", i), b.find("Reward", i), b.find("<footer", i)) if x > 0] or [len(b)])
    out, cur = [], None
    for m in re.finditer(r"(zone|npc)\.php\?(?:name|id)=[^'\"]+['\"]>([^<]+)<", b[i:j]):
        kind, name = m.group(1), html.unescape(m.group(2)).strip()
        if kind == "zone":
            cur = (ZONE_FIX.get(name, name), [])
            out.append(cur)
        elif cur is not None and name not in cur[1]:
            cur[1].append(name)
    return out


def main():
    d = json.load(open(PATH))
    live = [q for q in d["quests"] if q["kind"] != "epic"]
    steps = [x for q in live for s in q["stages"] for x in s["steps"]]
    npcs = sorted({x["npc"] for x in steps if x.get("npc")})
    mobs = sorted({m for x in steps for h in x.get("how", []) if h.get("how") == "kill" and not h.get("way") for m in h.get("mobs", [])[:2]})
    items = sorted({x["item"] for x in steps if x.get("item")})
    print(f"TAKP: {len(npcs)} quest NPCs, {len(mobs)} mobs, {len(items)} items", file=sys.stderr)
    with ThreadPoolExecutor(4) as ex:
        npc_ids = dict(zip(npcs + mobs, ex.map(lambda n: search("npc", n), npcs + mobs)))
        item_ids = dict(zip(items, ex.map(lambda n: search("item", n), items)))
        ids = sorted({v for v in npc_ids.values() if v})
        spawns = dict(zip(ids, ex.map(npc_spawns, ids)))
        need = sorted({item_ids[x["item"]] for x in steps if x.get("item") and item_ids.get(x["item"]) and not x.get("how") and x["kind"] == "collect"})
        drops = dict(zip(need, ex.map(item_drops, need)))

    def spawn_way(name, max_points):
        nid = npc_ids.get(name)
        if not nid or nid not in spawns:
            return None
        zone, pts = spawns[nid]
        if not pts or len(pts) > max_points:
            return None
        y, x, z = pts[0]
        return [name, f"{y}, {x}, {z}", "takp"], zone, len(pts)

    filled_npc = filled_mob = filled_src = 0
    for q in live:
        for s in q["stages"]:
            for x in s["steps"]:
                links = x.setdefault("links", [])
                for ent, table, kind in ((x.get("item"), item_ids, "item"), (x.get("npc"), npc_ids, "npc")):
                    if ent and table.get(ent):
                        url = f"{BASE}/{kind}.php?id={table[ent]}"
                        if [f"{ent} (TAKP)", url] not in links:
                            links.append([f"{ent} (TAKP)", url])
                # quest NPC spawn point
                if x.get("npc") and not x.get("way"):
                    r = spawn_way(x["npc"], 3)
                    if r:
                        x["way"], zone, n = r
                        x["way_note"] = "Spawn point from TAKP (classic EverQuest database)" + (f" - {n} spawn points" if n > 1 else "")
                        if not x.get("zone"):
                            x["zone"] = zone
                        filled_npc += 1
                # kill sources: one waypoint per mob with only 1-2 spawn points (named / rare mobs)
                for h in x.get("how", []):
                    if h.get("how") == "kill" and not h.get("way"):
                        for m in h.get("mobs", [])[:2]:
                            r = spawn_way(m, 2)
                            if r:
                                h["way"] = r[0]
                                filled_mob += 1
                                break
                # drop source for items eqlwiki has nothing on
                iid = item_ids.get(x.get("item") or "")
                if x["kind"] == "collect" and not x.get("how") and iid and drops.get(iid):
                    ds = drops[iid]
                    x["how"] = [{"how": "kill", "zone": z, "mobs": ms[:4], "src": "takp"} for z, ms in ds[:4]]
                    if not x.get("zone"):
                        x["zone"] = ds[0][0]
                        x["note"] = f"{', '.join(ds[0][1][:3])} in {ds[0][0]} (TAKP)"
                    filled_src += 1
    # ---- kill steps: who to kill, where they spawn (all quests, epics included - zones are the same)
    KILL = re.compile(r"\b(?:[Kk]ill(?:ing)?|[Ss]lay|[Dd]efeat|[Ff]ight|[Hh]unt(?:ing)?|[Ee]ngage)\s+(?:and loot\s+|off\s+)?(?:an?\s+|the\s+|\d+\s+)?([A-Za-z`'][\w`'-]*(?:\s+[\w`'-]+){0,4})")
    spawns = {}

    def add_spawn(name, zone):
        r = pick_npc(name, zone)
        if not r:
            return None
        nid, z, pts = r
        key = f"{name.lower()}@{zkey(z or zone or '')}"
        if key not in spawns:
            spawns[key] = {"name": name, "zone": ZONE_FIX.get(z, z) if z else zone, "n": len(pts),
                           "points": [[float(a), float(b), float(c)] for a, b, c in pts[:60]],
                           "url": f"{BASE}/npc.php?id={nid}"}
        return spawns[key]

    def target_names(text):
        out = []
        chunks = []
        for m in KILL.finditer(text):
            tail = text[m.start(1):].split(".")[0]
            for c in re.split(r",|\band\b|\bor\b|/|\bin\b|\bto\b|\bfor\b|\bwith\b", tail):
                c = re.sub(r"^\s*(?:an?|the|\d+)\s+", "", c.strip())
                if c:
                    chunks.append(c)
        for c in chunks:
            words = c.split()[:5]
            # longest prefix that is a real NPC on TAKP
            for n in range(len(words), 0, -1):
                cand = " ".join(words[:n]).strip(" ,.;:'")
                if len(cand) < 3 or cand.lower() in ("him", "her", "them", "it", "mobs", "the mob", "it to", "these"):
                    continue
                if search_all("npc", cand) or search_all("npc", "a " + cand) or search_all("npc", "an " + cand):
                    if not search_all("npc", cand):
                        cand = ("an " if cand[0].lower() in "aeiou" else "a ") + cand
                    out.append(cand)
                    break
        return list(dict.fromkeys(out))

    jobs_t, jobs_mobs = [], []
    for q in d["quests"]:
        for s in q["stages"]:
            for x in s["steps"]:
                if KILL.search(x.get("text", "")):
                    jobs_t.append(x)
                for h in x.get("how", []):
                    if h.get("how") == "kill":
                        jobs_mobs.append((x, h))
    print(f"TAKP kill data: {len(jobs_t)} steps with kill wording, {len(jobs_mobs)} kill sources", file=sys.stderr)
    with ThreadPoolExecutor(4) as ex:
        found = list(ex.map(lambda x: target_names(x["text"]), jobs_t))
    n_t = 0
    for x, names in zip(jobs_t, found):
        if names:
            x["targets"] = [{"name": n, "zone": x.get("zone")} for n in names[:3]]
            n_t += 1
    # kill sources without mob names: TAKP's drop table for that zone
    n_m = 0
    for x, h in jobs_mobs:
        if not h.get("mobs") and x.get("item"):
            iid = search("item", x["item"])
            if iid:
                for z, ms in item_drops(iid):
                    if zkey(z) == zkey(h.get("zone")):
                        h["mobs"] = ms[:4]
                        n_m += 1
                        break
    # spawn points for every target and drop mob
    pairs = set()
    for x in jobs_t:
        for t in x.get("targets", []):
            pairs.add((t["name"], t.get("zone") or ""))
    for x, h in jobs_mobs:
        for m in h.get("mobs", [])[:4]:
            pairs.add((m, h.get("zone") or ""))
    # TAKP is the second source for every map pin: quest NPCs and vendors too (epics included -
    # the zones are the same even where EQL changed the quest), so the app can cross-check eqlwiki
    for q in d["quests"]:
        for s in q["stages"]:
            for x in s["steps"]:
                if x.get("npc"):
                    pairs.add((x["npc"], x.get("zone") or ""))
                w = x.get("way")
                if w and w[0] and w[0] != x.get("zone") and w[0] != x.get("item"):
                    pairs.add((w[0], x.get("zone") or ""))
                for h in x.get("how", []):
                    if h.get("npc"):
                        pairs.add((h["npc"], h.get("zone") or ""))
                    if h.get("way") and h["way"][0]:
                        pairs.add((h["way"][0], h.get("zone") or ""))
    pairs = {(n.strip(), z) for n, z in pairs if n and len(n.strip()) > 2}
    print(f"TAKP spawn lookups: {len(pairs)} names", file=sys.stderr)
    with ThreadPoolExecutor(4) as ex:
        list(ex.map(lambda p: add_spawn(p[0], p[1]), sorted(pairs)))
    # one waypoint for named / rare mobs (1-3 spawn points)
    for x, h in jobs_mobs:
        if not h.get("way"):
            for m in h.get("mobs", [])[:3]:
                sp = spawns.get(f"{m.lower()}@{zkey(h.get('zone') or '')}")
                if sp and 0 < sp["n"] <= 3:
                    a, b, c = sp["points"][0]
                    h["way"] = [m, f"{a:g}, {b:g}, {c:g}", "takp"]
                    break
    d["spawns"] = spawns

    # ---- cross-check: TAKP's drop table for every quest item, so the app can compare it with eqlwiki
    all_items = sorted({x["item"] for q in d["quests"] for s in q["stages"] for x in s["steps"] if x.get("item")}
                       # rewards too, so every quest can show its reward's picture
                       | {r for q in d["quests"] for r in q.get("rewards", []) if r}
                       | {s["reward"] for q in d["quests"] for s in q["stages"] if s.get("reward")}
                       | {x["reward"] for q in d["quests"] for s in q["stages"] for x in s["steps"] if x.get("reward")})
    def drops_for(item):
        ids = search_all("item", item)
        if not ids:
            return item, None  # not an item in classic EverQuest
        # several classic items can share a name (e.g. Bone Chips): use the one that drops in the most places
        best = max((item_drops(i) for i in ids[:6]), key=lambda ds: sum(len(m) for _, m in ds))
        return item, [[z, ms[:8]] for z, ms in best]
    with ThreadPoolExecutor(4) as ex:
        td = dict(ex.map(drops_for, all_items))
    d["takp_drops"] = td

    # ---- for the loot filter merge file: every classic item ID + icon with exactly that name
    IDS = re.compile(r"item_(\d+)\.(?:gif|png).{0,400}?item\.php\?id=(\d+)'[^>]*>([^<]+)<", re.S)
    def ids_for(item):
        b = get(f"{BASE}/items.php?iname={urllib.parse.quote_plus(item)}&isearch=Search")
        out = []
        # one match: TAKP jumps straight to the item page
        t = re.search(r"<title>TAKP AllaClone :: ([^<]+)", b or "")
        if t and "item.php?id=" not in (b or "")[:0] and norm(html.unescape(t.group(1)).strip()) == norm(item) and "items.php" not in t.group(1):
            ic, iid = re.search(r"item_(\d+)\.(?:gif|png)", b), re.search(r"[?&]id=(\d+)", b)
            if ic and iid and "Search Results" not in b:
                return item, [[int(iid.group(1)), int(ic.group(1))]]
        for m in IDS.finditer(b or ""):
            if norm(html.unescape(m.group(3))) == norm(item) and [int(m.group(2)), int(m.group(1))] not in out:
                out.append([int(m.group(2)), int(m.group(1))])
        return item, out
    with ThreadPoolExecutor(4) as ex:
        d["item_ids"] = {k: v for k, v in ex.map(ids_for, all_items) if v}
    # icons from the EQL wiki (lucy_img_ID) - also covers EQL-only items
    icons = {}
    for i in range(0, len(all_items), 50):
        chunk = all_items[i:i + 50]
        url = "https://eqlwiki.com/api.php?" + urllib.parse.urlencode({"action": "query", "titles": "|".join(chunk), "redirects": 1, "prop": "revisions",
                                                                         "rvprop": "content", "rvslots": "main", "format": "json", "formatversion": 2})
        try:
            j = json.loads(urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "EQL-Quest-Finder"}), timeout=60).read())
        except Exception as e:
            print("wiki icons:", e, file=sys.stderr)
            continue
        back = {r["to"]: r["from"] for k in ("normalized", "redirects") for r in j["query"].get(k, [])}
        for p in j["query"].get("pages", []):
            c = (p.get("revisions") or [{}])[0].get("slots", {}).get("main", {}).get("content", "")
            m = re.search(r"\|\s*lucy_img_ID\s*=\s*(\d+)", c)
            if m:
                t = p["title"]
                for _ in range(3):
                    t = back.get(t, t)
                icons[t] = int(m.group(1))
    d["wiki_icons"] = icons
    print(f"Loot filter data: IDs for {len(d['item_ids'])} items, wiki icons for {len(icons)}", file=sys.stderr)
    print(f"TAKP drop tables: {sum(1 for v in td.values() if v)} items drop in classic, "
          f"{sum(1 for v in td.values() if v == [])} exist but don't drop, {sum(1 for v in td.values() if v is None)} not in classic", file=sys.stderr)
    print(f"TAKP kill data: targets on {n_t} steps, mob names for {n_m} sources, spawn points for {len(spawns)} mobs", file=sys.stderr)

    # monster levels (for the leveling route: when a kill step is doable)
    nl = 0
    for v in d.get("spawns", {}).values():
        page = get(v["url"]) if v.get("url") else None
        m = re.search(r"Level:\s*(\d+)(?:\s*-\s*(\d+))?", page or "")
        if m:
            v["lvl"] = [int(m.group(1)), int(m.group(2) or m.group(1))]
            nl += 1
    print(f"TAKP monster levels for {nl} spawns", file=sys.stderr)
    json.dump(d, open(PATH, "w"), indent=0, ensure_ascii=False)
    json.dump(cache, open(CACHE, "w"))
    print(f"TAKP filled {filled_npc} NPC locations, {filled_mob} mob spawn points, {filled_src} drop sources", file=sys.stderr)


if __name__ == "__main__":
    main()
