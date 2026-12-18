#!/usr/bin/env python3
"""Cross-reference with TAKP: look up the classic spawn of every NPC/mob the quests or the
Drops-by-zone list mention (in steps, notes and free text), not only a step's own NPC.
Adds them to quests.json "spawns" so the app can compare the EQL wiki spot with TAKP's.

usage: python3 tools/takp_xref.py src/quests.json   (after npc_locs.py)
"""
import json
import re
import sys

sys.argv = [sys.argv[0], sys.argv[1] if len(sys.argv) > 1 else "src/quests.json"]
import takp_enrich as T  # noqa: E402


def key(n):
    n = n.strip().lower().replace("’", "'").replace("`", "'").replace("_", " ")
    for p in ("a ", "an "):
        if n.startswith(p):
            n = n[len(p):]
    return " ".join(n.split())


def main():
    path = T.PATH
    d = json.load(open(path))
    locs = d.get("npc_locs") or {}
    spawns = d.setdefault("spawns", {})
    have = {key(v["name"]) for v in spawns.values()}
    # all the text a player reads
    texts = []
    for q in d["quests"]:
        for s in q["stages"]:
            texts.append(s.get("summary") or "")
            for st in s["steps"]:
                texts += [st.get("text") or "", st.get("note") or "", st.get("npc") or ""]
                for h in st.get("how") or []:
                    texts += h.get("mobs") or []
                    texts.append(h.get("npc") or "")
    texts.append(open(__import__("os").path.join(__import__("os").path.dirname(__file__), "..", "src", "checklist_data.rs"), encoding="utf-8").read())
    blob = " \n ".join(texts).lower().replace("’", "'").replace("`", "'")
    wanted = []
    for page, (zone, _) in locs.items():
        k = key(page)
        if len(k) < 5 or k in have:
            continue
        if re.search(r"(?<![\w'])" + re.escape(k) + r"s?(?![\w'])", blob):
            wanted.append((page, zone))
    print(f"{len(wanted)} NPCs mentioned in quests/checklist without TAKP data yet")
    added = 0
    for i, (name, zone) in enumerate(wanted):
        r = T.pick_npc(name, zone)
        if r:
            nid, z, pts = r
            z = T.ZONE_FIX.get(z, z) if z else zone
            spawns[f"{name.lower()}@{T.zkey(z or zone or '')}"] = {
                "name": name, "zone": z, "n": len(pts),
                "points": [[float(a), float(b), float(c)] for a, b, c in pts[:60]],
                "url": f"{T.BASE}/npc.php?id={nid}",
            }
            added += 1
        if i % 100 == 0:
            print(f"  {i}/{len(wanted)} (+{added})")
            json.dump(T.cache, open(T.CACHE, "w"))
    json.dump(T.cache, open(T.CACHE, "w"))
    print(f"TAKP: added {added} NPCs ({len(spawns)} total)")

    # ---- items with no source in the quest data: who sells it / which quest gives it (TAKP)
    td = d.get("takp_drops") or {}
    items = set()
    for q in d["quests"]:
        for s in q["stages"]:
            for st in s["steps"]:
                it = st.get("item")
                if st.get("kind") == "collect" and it and not (st.get("how") or []) and td.get(it) in ([], None):
                    items.add(it)
    srcs = {}
    for it in sorted(items):
        ids = T.search_all("item", it)
        for iid in ids[:4]:
            b = T.get(f"{T.BASE}/item.php?id={iid}") or ""
            sold, reward = [], []
            i = b.find("Sold by")
            if i > 0:
                j = b.find("</ul></div>", i)
                cur = None
                for m in re.finditer(r"(zone|npc)\.php\?(?:name|id)=[^'\"]+['\"]>([^<]+)<", b[i:j if j > 0 else i + 6000]):
                    kind, name = m.group(1), T.html.unescape(m.group(2)).strip()
                    if kind == "zone":
                        cur = [T.ZONE_FIX.get(name, name), []]
                        sold.append(cur)
                    elif cur is not None and name not in cur[1]:
                        cur[1].append(name)
            i = b.find("Quest reward from:")
            if i > 0:
                j = b.find("</div>", i)
                for m in re.finditer(r"npc_id=\d+[^>]*>([^<]+)</a>.*?zone\.php\?name=[^'\"]+['\"]>([^<]+)</a>.*?<strong>Give:</strong>\s*(.*?)\s*·", b[i:j], re.S):
                    give = re.sub(r"<[^>]+>", "", m.group(3)).strip()
                    reward.append([T.html.unescape(m.group(1)).strip(), T.html.unescape(m.group(2)).strip(), T.html.unescape(give)])
            if sold or reward:
                srcs[it] = {"sold": sold[:5], "reward": reward[:4]}
                break
    d["takp_sources"] = srcs
    print(f"TAKP: {len(items)} quest items with no source; vendors or quest rewards found for {len(srcs)}")
    json.dump(T.cache, open(T.CACHE, "w"))
    json.dump(d, open(path, "w"), indent=0, ensure_ascii=False)


if __name__ == "__main__":
    main()
