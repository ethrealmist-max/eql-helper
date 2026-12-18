#!/usr/bin/env python3
"""NOTE (Dec 2026): Allakhazam's item numbers are its own, NOT game item numbers - this check found
no TAKP number that matches. The app now only links straight to a ZAM item page for numbers taken
from ZAM's own search results (zam_enrich's cache); everything else opens a ZAM search.

Allakhazam (ZAM) uses modern EverQuest item numbers; TAKP uses classic ones, and modern EQ has
reused some classic numbers for other items (TAKP 12821 "An Outlander's Head" is ZAM's
"Chipped Obsidian Shard"). Check every item number we know against ZAM's page title and keep
only the ones that really are that item -> quests.json "zam_ids". Others fall back to a ZAM search.

usage: python3 tools/zam_verify.py src/quests.json
"""
import html
import json
import re
import sys
from concurrent.futures import ThreadPoolExecutor

import zam_enrich as Z

TITLE = re.compile(r"<title>(.*?)</title>", re.S)


def norm(s):
    s = html.unescape(s).lower().replace("’", "'").replace("`", "'")
    s = re.sub(r"\s*\(.*?\)\s*", " ", s)
    for p in ("a ", "an ", "the "):
        if s.startswith(p):
            s = s[len(p):]
    return " ".join(re.sub(r"[^a-z0-9' ]", " ", s).split())


def zam_name(iid):
    r = Z.get(f"{Z.ZAM}/db/item/{iid}")
    if not r:
        return None
    m = TITLE.search(r["body"])
    return html.unescape(m.group(1).split("::")[0]).strip() if m else None


def main():
    path = sys.argv[1]
    d = json.load(open(path))
    want = {}
    for name, ids in d.get("item_ids", {}).items():
        if ids:
            want[name] = ids[0][0]
    ts = json.load(open(sys.argv[2])) if len(sys.argv) > 2 else {}
    for name, it in ((ts.get("items") or {}) if isinstance(ts.get("items"), dict) else {}).items():
        if it.get("id") and name not in want:
            want[name] = it["id"]
    names = sorted(want)
    with ThreadPoolExecutor(8) as ex:
        got = dict(zip(names, ex.map(lambda n: zam_name(want[n]), names)))
    ok, bad, fail = {}, [], 0
    for n in names:
        z = got[n]
        if z is None:
            fail += 1
        elif norm(z) == norm(n):
            ok[n] = want[n]
        else:
            bad.append((n, want[n], z))
    d["zam_ids"] = ok
    json.dump(d, open(path, "w"), indent=0, ensure_ascii=False)
    json.dump(Z.cache, open(Z.CACHE, "w"))
    print(f"ZAM item numbers: {len(ok)} confirmed, {len(bad)} are a different item on ZAM, {fail} not reachable")
    for b in bad:
        print("  different on ZAM:", b)


if __name__ == "__main__":
    main()
