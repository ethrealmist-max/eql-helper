#!/usr/bin/env python3
"""Second pass over src/quests.json (after build_quests.py).

eqlwiki stays the primary source. Allakhazam fills only what the wiki is missing:
  * collect steps with no drop source -> Allakhazam "Drops" (zone + NPCs)
  * NPCs with no wiki location      -> coordinates mentioned in Allakhazam comments ("guess")
and every step gets links: eqlwiki page first, Allakhazam page as fallback.

Usage: python3 tools/zam_enrich.py [src/quests.json]
Results are cached in tools/zam_cache.json so re-runs are quick.
"""
import html
import json
import os
import re
import sys
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor

PATH = sys.argv[1] if len(sys.argv) > 1 else "src/quests.json"
CACHE = os.path.join(os.path.dirname(__file__), "zam_cache.json")
ZAM = "https://everquest.allakhazam.com"
WIKI = "https://eqlwiki.com"
UA = {"User-Agent": "EQL-Quest-Finder/1.0 (quest helper; contact via eqlwiki)"}

cache = json.load(open(CACHE)) if os.path.exists(CACHE) else {}


def get(url):
    if url in cache:
        return cache[url]
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=30) as r:
            body = r.read().decode("utf-8", "ignore")
            final = r.geturl()
    except Exception as e:  # noqa
        print("  fetch failed", url, e, file=sys.stderr)
        return None
    cache[url] = {"url": final, "body": body}
    return cache[url]


def text(s):
    s = re.sub(r"<script.*?</script>|<style.*?</style>|<svg.*?</svg>", "", s, flags=re.S)
    return html.unescape(re.sub(r"<[^>]+>", "\n", s))


def norm(s):
    return re.sub(r"[^a-z0-9]", "", s.lower().replace("`", "'"))


# Allakhazam zone names -> the names our data uses
ZONE_MAP = {
    "Cabilis East": "East Cabilis", "Cabilis West": "West Cabilis",
    "Warsliks Woods": "Warsliks Wood", "The Overthere": "The Overthere",
    "Lake of Ill Omen": "Lake of Ill Omen",
}


def zam_search(name, kind):
    """Exact-name match for an item or npc -> (id, url) or None."""
    r = get(f"{ZAM}/db/search?q={urllib.parse.quote_plus(name)}")
    if not r:
        return None
    best = None
    for m in re.finditer(r'href="/db/%s/(\d+)"[^>]*>([^<]+)</a>' % kind, r["body"]):
        if norm(html.unescape(m.group(2))) == norm(name):
            best = (m.group(1), f"{ZAM}/db/{kind}/{m.group(1)}")
            break
    return best


def zam_drops(item_url):
    """[(zone, [npc names])] from the item page's Drops section."""
    r = get(item_url)
    if not r:
        return []
    b = r["body"]
    i = b.find('<section id="drop"')
    if i < 0:
        return []
    j = b.find("<section", i + 10)
    sec = b[i:j if j > 0 else len(b)]
    out = []
    for chunk in sec.split("<strong")[1:]:
        zm = re.search(r">([^<]+)</strong>", chunk)
        if not zm:
            continue
        zone = html.unescape(zm.group(1)).strip()
        npcs = [html.unescape(m.group(1)).strip() for m in re.finditer(r'href="/db/npc/\d+"[^>]*>([^<]+)</a>', chunk)]
        npcs = list(dict.fromkeys(npcs))
        out.append((ZONE_MAP.get(zone, zone), npcs))
    return out


COORD = re.compile(r"(?<![\w.])\(?\s*(-?\d{2,5}(?:\.\d+)?)\s*,\s*(-?\d{2,5}(?:\.\d+)?)(?:\s*,\s*(-?\d{1,5}(?:\.\d+)?))?\s*\)?")


def zam_npc(npc_url):
    """(habitat zone, coords-from-comments or None, comment snippet)"""
    r = get(npc_url)
    if not r:
        return None, None, None
    t = [l.strip() for l in text(r["body"]).split("\n") if l.strip()]
    zone = None
    if "Known Habitats" in t:
        k = t.index("Known Habitats")
        if k + 1 < len(t):
            zone = ZONE_MAP.get(t[k + 1], t[k + 1])
    coords = snippet = None
    b = r["body"]
    ci = b.find('<section id="comments"')
    if ci >= 0:
        for m in re.finditer(r'class="prose-legacy bbcode"[^>]*>(.*?)</div>', b[ci:], re.S):
            c = html.unescape(re.sub(r"<[^>]+>", " ", m.group(1)))
            for cm in COORD.finditer(c):
                x, y = float(cm.group(1)), float(cm.group(2))
                before = c[max(0, cm.start() - 12):cm.start()]
                # skip dates ("Feb 28, 2008") and list numbers ("pages 1,2, and 3")
                if re.search(r"(?i)(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.?\s*$", before) or 1990 <= y <= 2035 and x <= 31:
                    continue
                if abs(x) > 20 and abs(y) > 20 and abs(x) < 6000 and abs(y) < 6000:
                    coords = ", ".join(g for g in cm.groups() if g)
                    snippet = re.sub(r"\s+", " ", c).strip()[:140]
                    break
            if coords:
                break
    return zone, coords, snippet


def wiki_exists(titles):
    """Which titles exist on eqlwiki (following redirects). -> {title: canonical}"""
    out = {}
    titles = list(titles)
    for i in range(0, len(titles), 50):
        batch = titles[i:i + 50]
        q = urllib.parse.urlencode({"action": "query", "titles": "|".join(batch), "redirects": 1, "format": "json"})
        r = get(f"{WIKI}/api.php?{q}")
        if not r:
            continue
        d = json.loads(r["body"])["query"]
        norm_map = {x["from"]: x["to"] for x in d.get("normalized", [])}
        redir = {x["from"]: x["to"] for x in d.get("redirects", [])}
        good = {p["title"] for p in d.get("pages", {}).values() if "missing" not in p and "invalid" not in p}
        for t in batch:
            c = norm_map.get(t, t)
            c = redir.get(c, c)
            if c in good:
                out[t] = c
    return out


def wiki_url(t):
    return f"{WIKI}/" + urllib.parse.quote(t.replace(" ", "_"))


def main():
    d = json.load(open(PATH))
    steps = [x for q in d["quests"] for s in q["stages"] for x in s["steps"]]
    items = sorted({x["item"] for x in steps if x.get("item")})
    npcs = sorted({x["npc"] for x in steps if x.get("npc")})
    print(f"{len(items)} items, {len(npcs)} npcs", file=sys.stderr)

    on_wiki = wiki_exists(items + npcs)
    with ThreadPoolExecutor(8) as ex:
        zi = dict(zip(items, ex.map(lambda n: zam_search(n, "item"), items)))
        zn = dict(zip(npcs, ex.map(lambda n: zam_search(n, "npc"), npcs)))
        need_drops = sorted({x["item"] for x in steps if x.get("item") and not x.get("zone") and zi.get(x["item"])})
        drops = dict(zip(need_drops, ex.map(lambda n: zam_drops(zi[n][1]), need_drops)))
        need_loc = sorted({x["npc"] for x in steps if x.get("npc") and not x.get("way") and zn.get(x["npc"])})
        npcinfo = dict(zip(need_loc, ex.map(lambda n: zam_npc(zn[n][1]), need_loc)))

    kun = {z for z, v in d["zones"].items() if v.get("kunark")}
    filled_src = filled_way = 0
    new_zones = set()
    for q in d["quests"]:
        for s in q["stages"]:
            for x in s["steps"]:
                links = [l for l in x.get("links", []) if not l[0].endswith(("(eqlwiki)", "(Allakhazam)"))]
                for ent in [x.get("item"), x.get("npc")]:
                    if not ent:
                        continue
                    if ent in on_wiki:
                        links.append([f"{ent} (eqlwiki)", wiki_url(on_wiki[ent])])
                    hit = (zi if ent == x.get("item") else zn).get(ent)
                    if hit:
                        links.append([f"{ent} (Allakhazam)", hit[1]])
                order = {"eqlwiki": 0, "TAKP": 1, "Allakhazam": 2}
                links.sort(key=lambda l: order.get(l[0].rsplit("(", 1)[-1].rstrip(")"), 9))
                x["links"] = links
                x.setdefault("src", "eqlwiki")
                # Allakhazam tracks live EverQuest; EQL reworked every epic, so its
                # drops/locations are only used for the Cabilis class quests
                live_ok = q["kind"] != "epic"
                # drop source from Allakhazam
                if live_ok and x.get("item") and not x.get("zone") and drops.get(x["item"]):
                    ds = drops[x["item"]]
                    pick = None
                    if q["kind"] != "epic":
                        pick = next((z for z in ds if z[0] in kun or "Cabilis" in z[0]), None)
                    pick = pick or ds[0]
                    x["zone"] = pick[0]
                    mobs = pick[1][:3]
                    x["note"] = (f"{', '.join(mobs)} in {pick[0]}" if mobs else pick[0]) + " (Allakhazam)"
                    x["src"] = "allakhazam"
                    new_zones.add(pick[0])
                    filled_src += 1
                # NPC location from Allakhazam comments
                if live_ok and x.get("npc") and not x.get("way") and npcinfo.get(x["npc"]):
                    z, c, snip = npcinfo[x["npc"]]
                    if c:
                        x["way"] = [x["npc"], c, "guess"]
                        x["way_note"] = f"From an Allakhazam comment: “{snip}”"
                        filled_way += 1
                    if z and not x.get("zone"):
                        x["zone"] = z
                        new_zones.add(z)
    # level ranges for zones we hadn't seen yet (from eqlwiki zone pages)
    missing = sorted(z for z in new_zones if z not in d["zones"])
    if missing:
        ex_t = wiki_exists(missing)
        for z in missing:
            lo = hi = None
            kunark = False
            t = ex_t.get(z)
            if t:
                q = urllib.parse.urlencode({"action": "parse", "page": t, "prop": "wikitext", "format": "json"})
                r = get(f"{WIKI}/api.php?{q}")
                if r:
                    try:
                        wt = json.loads(r["body"])["parse"]["wikitext"]["*"]
                        m = re.search(r"Level of Monsters:\s*'*\s*\n\|\s*(\d+)\s*[-–]\s*(\d+)", wt)
                        if m:
                            lo, hi = int(m.group(1)), int(m.group(2))
                        kunark = "Kunark Era" in wt
                    except Exception:  # noqa
                        kunark = False
            d["zones"][z] = {"min": lo, "max": hi, "kunark": z in kun or bool(t and lo is not None and kunark)}
    for q in d["quests"]:
        if q["kind"] == "epic":
            continue  # live-EQ epic pages describe a different quest
        q["zam"] = f"{ZAM}/db/search?q=" + urllib.parse.quote_plus(q["name"].replace(" Epic Quest", " Epic"))
    json.dump(d, open(PATH, "w"), indent=0, ensure_ascii=False)
    json.dump(cache, open(CACHE, "w"))
    print(f"filled {filled_src} drop sources and {filled_way} npc locations from Allakhazam; "
          f"{sum(1 for x in steps if x.get('links'))} steps have links", file=sys.stderr)


if __name__ == "__main__":
    main()
