#!/usr/bin/env python3
"""Build src/tradeskills.json: recipes, skill-up paths and where to get every ingredient (Kunark era).

Sources
  * EQL wiki skill pages (eqlwiki.com/Skill_Baking ...): every recipe with ingredients, container, yield,
    trivial; plus each page's "Quick Leveling Guide".
  * Almar's Guides classic tradeskill guides (almarsguides.com/eq/tradeskills/<skill>/classic/): the
    skill-up route (recipe, skill range, preferred / alternate). Only names, ranges and ingredients are kept.
  * TAKP AllaClone: vendors and drops per item, forage lists per zone, zones per era.

Usage: python3 tools/build_tradeskills.py [out.json]
"""
import html, json, os, re, sys, time, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor

OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src", "tradeskills.json")
CACHE = os.environ.get("TS_CACHE", "/tmp/ts_cache")
os.makedirs(CACHE, exist_ok=True)
TAKP = "https://allaclone.takproject.net"
UA = {"User-Agent": "Mozilla/5.0 (EQL Helper tradeskill builder)"}

# skill -> (EQL wiki page, Almar guide slug, container words)
SKILLS = {
    "Alchemy": ("Skill Alchemy", "alchemy", "Medicine Bag (shaman only)"),
    "Baking": ("Skill Baking", "baking", "Oven, Spit or Mixing Bowl"),
    "Blacksmithing": ("Skill Blacksmithing", "smithing", "Forge"),
    "Brewing": ("Skill Brewing", "brewing", "Brew Barrel"),
    "Fletching": ("Skill Fletching", "fletching", "Fletching Kit"),
    "Jewelcrafting": ("Jewelcrafting", "jewelcrafting", "Jeweler's Kit"),
    "Make Poison": (None, "poisonmaking", "Mortar and Pestle (rogue only)"),
    "Pottery": ("Skill Pottery", "pottery", "Pottery Wheel, then Kiln"),
    "Research": (None, "research", "Spell research kit (casters)"),
    "Tailoring": ("Skill Tailoring", "tailoring", "Sewing Kit or Loom"),
    "Tinkering": ("Skill Tinkering", "tinkering", "Toolbox (gnome only)"),
}

TAKP_SKILL = {"Alchemy": 59, "Baking": 60, "Blacksmithing": 63, "Brewing": 65, "Fletching": 64, "Jewelcrafting": 68,
              "Make Poison": 56, "Pottery": 69, "Research": 58, "Tailoring": 61, "Tinkering": 57}
MAX_TRIVIAL = 300

ZONE_PAGES = {"antonica": "classic", "odus": "classic", "faydwer": "classic", "planes": "classic", "kunark": "kunark",
              "velious": "velious", "luclin": "luclin", "power": "power"}
NOT_CLASSIC = {"jaggedpine", "nedaria", "stonebrunt", "warrens"}


def get(url, tries=3):
    key = re.sub(r"[^\w.-]+", "_", url)[-180:]
    path = os.path.join(CACHE, key)
    if os.path.exists(path):
        return open(path, encoding="utf-8", errors="ignore").read()
    for i in range(tries):
        try:
            req = urllib.request.Request(url, headers=UA)
            with urllib.request.urlopen(req, timeout=40) as r:
                t = r.read().decode("utf-8", errors="ignore")
            open(path, "w", encoding="utf-8").write(t)
            return t
        except Exception as e:  # noqa
            if i == tries - 1:
                print("  fetch failed:", url, e, file=sys.stderr)
                return ""
            time.sleep(1.5 * (i + 1))


def wiki_raw(page):
    return get("https://eqlwiki.com/index.php?title=" + urllib.parse.quote(page.replace(" ", "_")) + "&action=raw")


LINK = re.compile(r"\[\[([^\]|]+)(?:\|([^\]]*))?\]\]")
TMPL = re.compile(r"\{\{:([^}|]+)\}\}")


def clean(t):
    t = TMPL.sub(r"\1", t)
    t = LINK.sub(lambda m: m.group(2) or m.group(1), t)
    t = re.sub(r"<[^>]+>", " ", t)
    t = html.unescape(t).replace("&nbsp;", " ")
    return re.sub(r"\s+", " ", t).strip()


def key(n):
    n = re.sub(r"\s*\((?:item|Item)\)$", "", n or "")
    return re.sub(r"[^a-z0-9]", "", n.lower().replace("filet", "fillet"))


# ------------------------------------------------------------------ EQL wiki recipes

def cells(row):
    return [c for c in re.findall(r"<t[dh][^>]*>(.*?)(?=<t[dh][^>]*>|</tr>|$)", row, re.S)]


def ingredients(cell):
    out = []
    # bullets "* 1 [[Bat Wing]]" / "2 [[X]]" / "[[X]] x2" / "[[X]] (returned)"
    for m in LINK.finditer(cell):
        name = m.group(1).strip()
        before = cell[max(0, m.start() - 12):m.start()]
        after = cell[m.end():m.end() + 14]
        cnt = 1
        bm = re.search(r"(\d+)\s*[x×]?\s*$", before)
        am = re.match(r"\s*[x×]\s*(\d+)", after)
        if bm:
            cnt = int(bm.group(1))
        elif am:
            cnt = int(am.group(1))
        ret = bool(re.match(r"\s*\(returned\)", after, re.I))
        out.append({"name": re.sub(r"\s*\((?:item|Item)\)$", "", name), "n": cnt, **({"returned": True} if ret else {})})
    return out


def wiki_recipes(skill, page):
    raw = wiki_raw(page)
    recipes = []
    quick = []
    for tm in re.finditer(r"<table[^>]*>(.*?)</table>", raw, re.S | re.I):
        tbl = tm.group(1)
        rows = re.split(r"<tr[^>]*>", tbl)
        head = [clean(c).lower() for c in cells(rows[1])] if len(rows) > 1 else []
        if not head or "item" not in head[0]:
            continue
        hi = {h: i for i, h in enumerate(head)}
        for row in rows[2:]:
            cs = cells(row)
            if len(cs) < 2:
                continue
            name = clean(cs[0])
            if not name:
                continue
            ings = ingredients(cs[1])
            triv = None
            tcol = hi.get("trivial")
            tsrc = cs[tcol] if tcol is not None and tcol < len(cs) else cs[-1]
            tm2 = re.search(r"\d{1,3}", clean(tsrc))
            if tm2:
                triv = int(tm2.group(0))
            r = {"name": name, "skill": skill, "ingredients": ings, "trivial": triv}
            if "implements" in hi and hi["implements"] < len(cs):
                r["container"] = clean(cs[hi["implements"]])
            if "yield" in hi and hi["yield"] < len(cs):
                ym = re.search(r"\d+", clean(cs[hi["yield"]]))
                r["yield"] = int(ym.group(0)) if ym else 1
            if "use" in hi and hi["use"] < len(cs):
                u = clean(cs[hi["use"]])
                if u:
                    r["use"] = u[:120]
            if len(head) == 3 and head[1].startswith("ingredient"):
                quick.append({"name": name, "trivial": triv, "ingredients": ings})
            else:
                recipes.append(r)
    # MediaWiki tables: {| ... |- | [[Item]] || 2x [[Ore]], [[Water Flask]] (Yield: 2) || 21 || 21 || {{Classic Short}} |}
    for tm in re.finditer(r"\{\|(.*?)\n\|\}", raw, re.S):
        tbl = tm.group(1)
        parts = re.split(r"\n\|-[^\n]*", tbl)
        hl = next((ln for ln in parts[0].splitlines() if ln.strip().startswith("!")), "")
        head = [clean(h).lower() for h in re.split(r"!!|\|\|", hl.strip().lstrip("!"))]
        if not head or "item" not in head[0]:
            continue
        hi = {h: i for i, h in enumerate(head)}
        for row in parts[1:]:
            body = "\n".join(ln for ln in row.splitlines() if not ln.strip().startswith("!"))
            body = body.strip()
            if not body.startswith("|"):
                continue
            cs = [c.strip() for c in re.split(r"\|\||\n\|", body.lstrip("|"))]
            if len(cs) < 2:
                continue
            name = clean(cs[0])
            if not name:
                continue
            ci = next((i for h, i in hi.items() if h.startswith("component") or h.startswith("ingredient")), 1)
            ings = ingredients(cs[ci]) if ci < len(cs) else []
            triv = None
            for col in ("classic trivial", "trivial", "p99 trivial"):
                i = hi.get(col)
                if i is not None and i < len(cs):
                    m2 = re.search(r"\d{1,3}", clean(cs[i]))
                    if m2:
                        triv = int(m2.group(0))
                        break
            r = {"name": name, "skill": skill, "ingredients": ings, "trivial": triv}
            ym = re.search(r"\(Yield:\s*(\d+)\)", cs[ci] if ci < len(cs) else "")
            r["yield"] = int(ym.group(1)) if ym else 1
            ei = hi.get("era")
            if ei is not None and ei < len(cs):
                em = re.search(r"\{\{\s*(\w+)", cs[ei])
                if em:
                    r["era"] = em.group(1).lower()
            for col in ("container", "implements", "combine in"):
                i = hi.get(col)
                if i is not None and i < len(cs) and clean(cs[i]):
                    r["container"] = clean(cs[i])
            recipes.append(r)
    return recipes, quick


# ------------------------------------------------------------------ Almar's classic routes

FOOTER = {"next", "previous", "home", "about", "contact", "privacy policy", "privacy", "terms", "menu", "search", "top", "comments", "share"}
RANGE = re.compile(r"^\s*(?:\*\*[A-Z ]+\*\*\s*)?(?:\(([^)]*)\)\s*)?(.+?)\s+(\d{1,3})\s*-\s*(\d{1,3})(?:\s*\((\d{1,3})\))?\s*$")
LABEL = re.compile(r"^\s*\(([^)]{3,60})\)\s*$")


def page_text(s):
    t = re.sub(r"<script.*?</script>", "", s, flags=re.S)
    t = re.sub(r"<style.*?</style>", "", t, flags=re.S)
    t = re.sub(r"<(br|/p|/h\d|/tr|/li|/div|/td)[^>]*>", "\n", t)
    t = re.sub(r"<[^>]+>", " ", t)
    t = html.unescape(t).replace("\xa0", " ")
    t = re.sub(r"[ \t]+", " ", t)
    return [l.strip() for l in t.splitlines() if l.strip()]


def almar_route(slug, skill):
    lines = page_text(get(f"https://www.almarsguides.com/eq/tradeskills/{slug}/classic/"))
    steps = []
    label = None
    cur = None
    for l in lines:
        lm = LABEL.match(l)
        if lm:
            label = lm.group(1).strip()
            cur = None
            continue
        rm = RANGE.match(l)
        if rm and len(l) < 90:
            route = (rm.group(1) or label or "").strip()
            name = rm.group(2).strip()
            if name.lower() in (skill.lower(), "smithing", "spell research", "alchemy") and rm.group(3) == "1":
                cur = None
                steps.append({"name": "Train at your guildmaster", "from": 1, "to": int(rm.group(4)), "route": "Start", "ingredients": [], "trainer": True})
                label = None
                continue
            cur = {"name": name, "from": int(rm.group(3)), "to": int(rm.group(4)), "route": route or "Route", "ingredients": []}
            if rm.group(5):
                cur["max"] = int(rm.group(5))
            steps.append(cur)
            label = None
            continue
        if cur is not None:
            # ingredient lines: short, Title Case, no sentence punctuation
            if len(l) <= 42 and not re.search(r"[.!?:]$", l) and re.match(r"^[A-Z0-9][\w' ,\-`()]+$", l) and len(l.split()) <= 6:
                if l.lower() in FOOTER:
                    cur = None
                    continue
                if l not in cur["ingredients"]:
                    cur["ingredients"].append(l)
            elif len(l) > 60:
                pass  # description - not kept
            if len(cur["ingredients"]) >= 9:
                cur = None
    return [s for s in steps if s.get("trainer") or s["ingredients"] or s["to"] > s["from"]]


# ------------------------------------------------------------------ TAKP sources

def zones_by_era():
    era = {}
    names = {}
    for page, e in ZONE_PAGES.items():
        s = get(f"{TAKP}/static/{page}.php")
        for short, long_ in re.findall(r"zone\.php\?name=(\w+)['\"]?[^>]*>([^<]+)<", s):
            if short in NOT_CLASSIC:
                era[short] = "luclin"
            else:
                era.setdefault(short, e)
            names[short] = html.unescape(long_.strip())
        for short in re.findall(r"zone\.php\?name=(\w+)", s):
            era.setdefault(short, "luclin" if short in NOT_CLASSIC else e)
    return era, names


def forage_lists(era):
    out = {}

    def one(z):
        s = get(f"{TAKP}/zone.php?name={z}&mode=forage")
        i = s.find("Forageable Items")
        body = s[i:s.find("zone-resources", i)] if i >= 0 else ""
        return z, [html.unescape(x.strip()) for x in re.findall(r"item\.php\?id=\d+['\"][^>]*>([^<]+)<", body)]

    zs = [z for z, e in era.items() if e in ("classic", "kunark")]
    with ThreadPoolExecutor(6) as ex:
        for z, items in ex.map(one, zs):
            for it in items:
                out.setdefault(key(it), []).append(z)
    return out


def takp_recipe_list(skill_id):
    """[(recipe id, name, trivial)] for a tradeskill, searched in trivial windows (results stop at 50)."""
    out = {}

    def win(lo, hi):
        s = get(f"{TAKP}/recipes.php?iname=&iskill={skill_id}&minskill={lo}&maxskill={hi}&isearch=Search")
        found = re.findall(r"recipe\.php\?id=(\d+)'\s*>([^<]+?) \(\d+\)</a> - [^,]+, trivial at level (\d+)", s)
        if "query limit" in s and hi - lo > 1:
            mid = (lo + hi) // 2
            return win(lo, mid) + win(mid + 1, hi)
        return found

    lo = 0
    while lo <= MAX_TRIVIAL:
        for rid, name, triv in win(lo, lo + 9):
            out[int(rid)] = (int(rid), html.unescape(name.strip()), int(triv))
        lo += 10
    return list(out.values())


ITEM_LINK = re.compile(r"item\.php\?id=(\d+)[^>]*>([^<]+)</a>\s*(?:x\s*(\d+))?")


def takp_recipe(rid):
    s = get(f"{TAKP}/recipe.php?id={rid}")

    def block(title):
        i = s.find(title)
        if i < 0:
            return ""
        j = s.find("</td>", i)
        return s[i:j]

    cont = block("Containers needed")
    cont_names = [html.unescape(x).strip() for x in re.findall(r"<ul>([^<]+)<br", cont)]
    cont_names += [html.unescape(m.group(2)).strip() for m in ITEM_LINK.finditer(cont)]
    succ = [(int(m.group(1)), html.unescape(m.group(2)).strip(), int(m.group(3) or 1)) for m in ITEM_LINK.finditer(block("successfull combine"))]
    comps = [(int(m.group(1)), html.unescape(m.group(2)).strip(), int(m.group(3) or 1)) for m in ITEM_LINK.finditer(block("Components needed"))]
    return cont_names, succ, comps


def takp_item_id(iid):
    """Vendors and drops for an item by its TAKP id."""
    s = get(f"{TAKP}/item.php?id={iid}")
    return parse_item_page(s, iid)


def section(s, title):
    i = s.find(f"<h3>{title}")
    if i < 0:
        return ""
    j = s.find("<h3>", i + 4)
    return s[i:j if j > 0 else len(s)]


def takp_item(name):
    s = get(f"{TAKP}/items.php?iname={urllib.parse.quote_plus(name)}&isearch=Search")
    t = re.search(r"<title>TAKP AllaClone :: ([^<]+)", s)
    if not (t and key(html.unescape(t.group(1))) == key(name)):
        # pick the exact-name result from the list
        m = None
        for mm in re.finditer(r"item\.php\?id=(\d+)['\"][^>]*>([^<]+)<", s):
            if key(html.unescape(mm.group(2))) == key(name):
                m = mm
                break
        if not m:
            return None
        s = get(f"{TAKP}/item.php?id={m.group(1)}")
    idm = re.search(r"item\.php\?id=(\d+)", s) or re.search(r"[?&]id=(\d+)", s)
    return parse_item_page(s, int(idm.group(1)) if idm else None)


def parse_item_page(s, iid):
    out = {"vendors": [], "drops": []}
    sold = section(s, "Sold by")
    zone = None
    for m in re.finditer(r"zone\.php\?name=(\w+)['\"][^>]*>([^<]+)<|npc\.php\?id=\d+['\"][^>]*>([^<]+)</a>\s*\(([^)]*)\)", sold):
        if m.group(1):
            zone = m.group(1)
        elif zone:
            out["vendors"].append([html.unescape(m.group(3).strip()), zone, m.group(4).strip()])
    drop = section(s, "Dropped by")
    zone = None
    for m in re.finditer(r"zone\.php\?name=(\w+)['\"][^>]*>[^<]+<|npc\.php\?id=\d+['\"][^>]*>([^<]+)</a>\s*(?:\(([\d.]+)%)?", drop):
        if m.group(1):
            zone = m.group(1)
            out["drops"].append([zone, []])
        elif zone and out["drops"] and len(out["drops"][-1][1]) < 4:
            mob = html.unescape(m.group(2).strip()).lstrip("*")
            pct = m.group(3)
            if mob not in [x[0] for x in out["drops"][-1][1]]:
                out["drops"][-1][1].append([mob, float(pct) if pct else None])
    out["id"] = iid
    ic = re.search(r"item_(\d+)\.(?:gif|png)", s or "")
    if ic:
        out["icon"] = int(ic.group(1))  # the game's icon number (pictures are bundled into the app)
    return out


def main():
    t0 = time.time()
    era, znames = zones_by_era()
    skills = {}
    recipes = {}  # key(name) -> recipe (lowest trivial version per name+skill)
    wiki_era = {}
    for sk, (page, slug, cont) in SKILLS.items():
        rs, quick = wiki_recipes(sk, page) if page else ([], [])
        for r in rs:
            if r.get("era"):
                wiki_era[key(r["name"])] = r["era"]
        lst = takp_recipe_list(TAKP_SKILL[sk])
        print(f"  {sk}: {len(lst)} TAKP recipes up to trivial {MAX_TRIVIAL}", file=sys.stderr)

        def one(t):
            rid, name, triv = t
            try:
                return t, takp_recipe(rid)
            except Exception as e:  # noqa
                print("  recipe failed", rid, e, file=sys.stderr)
                return t, None

        with ThreadPoolExecutor(6) as ex:
            for (rid, name, triv), got in ex.map(one, lst):
                if not got:
                    continue
                conts, succ, comps = got
                comp_ids = {c[0] for c in comps}
                made = next((x for x in succ if x[0] not in comp_ids), None)
                ings = []
                for cid, cname, n in comps:
                    returned = any(x[0] == cid for x in succ)
                    d = {"name": cname, "n": n, "id": cid}
                    if returned:
                        d["returned"] = True
                    ings.append(d)
                r = {"name": name, "skill": sk, "trivial": triv, "takp": rid, "container": ", ".join(dict.fromkeys(conts)) or None,
                     "ingredients": ings, "yield": made[2] if made else 1, "makes": made[1] if made else name, "makes_id": made[0] if made else None}
                k = key(name) + "|" + sk
                if k not in recipes or (triv or 999) < (recipes[k]["trivial"] or 999):
                    recipes[k] = r
        route = almar_route(slug, sk)
        skills[sk] = {
            "container": cont,
            "wiki": f"https://eqlwiki.com/{page.replace(' ', '_')}" if page else None,
            "guide": f"https://www.almarsguides.com/eq/tradeskills/{slug}/classic/",
            "route": route,
            "quick": quick,
        }
    by_name = {}
    for k, r in recipes.items():
        by_name.setdefault(key(r["name"]), r)
        by_name.setdefault(key(r["makes"]), r)
    for sk, d in skills.items():
        for st in d["route"]:
            r = by_name.get(key(st["name"]))
            if r:
                st["recipe"] = r["name"]
                st["trivial"] = r["trivial"]
    # ingredients: by TAKP id
    ids = {}
    for r in recipes.values():
        for i in r["ingredients"]:
            ids[i["id"]] = i["name"]
    print(f"  looking up {len(ids)} ingredients on TAKP...", file=sys.stderr)
    items = {}

    def look(t):
        iid, n = t
        try:
            return n, takp_item_id(iid)
        except Exception as e:  # noqa
            print("  item failed", n, e, file=sys.stderr)
            return n, {"vendors": [], "drops": [], "id": iid}

    with ThreadPoolExecutor(6) as ex:
        for n, info in ex.map(look, sorted(ids.items())):
            items[n] = info
    forage = forage_lists(era)
    made_keys = {key(r["makes"]) for r in recipes.values()}
    for n, it in items.items():
        it["forage"] = forage.get(key(n), [])
        eras = {era.get(z, "?") for z in [v[1] for v in it["vendors"]] + [d[0] for d in it["drops"]] + it["forage"]}
        if eras & {"classic", "kunark"}:
            it["era"] = "classic" if "classic" in eras else "kunark"
        elif key(n) in made_keys:
            it["era"] = "made"
        elif eras - {"?"}:
            it["era"] = sorted(eras - {"?"})[0]
        else:
            it["era"] = "unknown"
        it["vendors"] = sorted(it["vendors"], key=lambda v: era.get(v[1], "z") not in ("classic", "kunark"))[:10]
        it["drops"] = sorted(it["drops"], key=lambda d: era.get(d[0], "z") not in ("classic", "kunark"))[:6]
    makes = {}
    for r in recipes.values():
        makes.setdefault(key(r["makes"]), r)

    memo = {}

    def ok(rk, depth=0):
        if rk in memo:
            return memo[rk]
        if depth > 6:
            return False
        memo[rk] = False
        r = recipes[rk]
        good = True
        for i in r["ingredients"]:
            it = items.get(i["name"])
            if it and it["era"] in ("classic", "kunark"):
                continue
            sub = makes.get(key(i["name"]))
            if sub and ok(key(sub["name"]) + "|" + sub["skill"], depth + 1):
                continue
            good = False
            break
        memo[rk] = good
        return good

    for rk, r in recipes.items():
        we = wiki_era.get(key(r["name"]))
        if we in ("velious", "luclin", "pop", "planes"):
            r["kunark"] = False
        else:
            r["kunark"] = ok(rk)
    for d in skills.values():
        for st in d["route"]:
            r = by_name.get(key(st["name"]))
            if r:
                st["kunark"] = r["kunark"]
    out = {
        "built": int(time.time()),
        "era": "kunark",
        "zones": {z: [znames.get(z, z), e] for z, e in era.items()},
        "skills": skills,
        "recipes": sorted(recipes.values(), key=lambda r: (r["skill"], r["trivial"] or 0, r["name"])),
        "items": items,
        "sources": ["https://allaclone.takproject.net/recipes.php", "https://eqlwiki.com/Tradeskills", "https://www.almarsguides.com/EQ/Navigation/Kunark/", "https://www.eqtraders.com/"],
    }
    json.dump(out, open(OUT, "w", encoding="utf-8"), ensure_ascii=False, separators=(",", ":"))
    n_ok = sum(1 for r in recipes.values() if r["kunark"])
    print(f"wrote {OUT}: {len(recipes)} recipes ({n_ok} doable in Kunark), {len(items)} ingredients, {time.time() - t0:.0f}s", file=sys.stderr)


if __name__ == "__main__":
    main()
