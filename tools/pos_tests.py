#!/usr/bin/env python3
"""Plane of Sky class tests from the EQL wiki's "Plane of Sky" page -> src/pos_tests.json

For every class: the quest giver, and each test's reward, name, trigger phrase, Wind Rune(s) and
quest items (with where each drops: "3-Gorga" = Island 3's named, Gorgalosk, etc.).

usage: python3 tools/pos_tests.py src/pos_tests.json
"""
import json
import re
import sys
import time
import urllib.parse
import urllib.request

API = "https://eqlwiki.com/api.php?"
LINK = re.compile(r"\[\[([^\]|#]+)(?:\|[^\]]*)?\]\]")


def api(**p):
    p.update(format="json", formatversion=2)
    for a in range(4):
        try:
            req = urllib.request.Request(API + urllib.parse.urlencode(p), headers={"User-Agent": "eql-helper"})
            return json.load(urllib.request.urlopen(req, timeout=60))
        except Exception as e:  # noqa: BLE001
            print("retry", e)
            time.sleep(3)
    raise SystemExit("wiki down")


def lis(cell):
    out = []
    for li in re.findall(r"<li>(.*?)</li>", cell, re.S):
        nodrop = "SkyNoDrop" in li
        names = LINK.findall(li)
        if not names:
            continue
        tag = re.search(r"\(([^()]*)\)\s*$", re.sub(r"<[^>]+>", "", li).strip())
        out.append({"name": names[0].strip(), "src": tag.group(1).strip() if tag else "", "key": nodrop})
    if not out:  # plain links, no list
        out = [{"name": n.strip(), "src": "", "key": False} for n in LINK.findall(cell)]
    return out


def main():
    out_path = sys.argv[1]
    c = api(action="query", prop="revisions", rvprop="content|timestamp", rvslots="main", titles="Plane of Sky")["query"]["pages"][0]["revisions"][0]
    text, ts = c["slots"]["main"]["content"], c["timestamp"]
    islands = {}
    for m in re.finditer(r"== Island (\d(?:\.5)?): ([^=]+?) ==\s*\n\s*\* Boss: \[\[([^\]|]+)", text):
        islands[m.group(1)] = {"name": m.group(2).strip(), "boss": m.group(3).strip()}
    classes = []
    for m in re.finditer(r"=== \[\[([^\]]+)\]\] Tests ===(.*?)(?=\n=== |\n= |\Z)", text, re.S):
        cls, body = m.group(1), m.group(2)
        g = re.search(r"Quest Giver:'''\s*\[\[([^\]|]+)", body)
        tests = []
        for row in body.split("\n|-")[1:]:
            cells = [x for x in re.split(r"\n\|\s?", "\n" + row.strip()) if x.strip()]
            if len(cells) < 5 or cells[0].startswith("!"):
                continue
            rew = re.search(r"\{\{:([^}]+)\}\}", cells[0]) or LINK.search(cells[0])
            if not rew:
                continue
            tests.append({
                "reward": rew.group(1).strip(),
                "quest": re.sub(r"<[^>]+>|'''", "", cells[1]).strip(),
                "phrase": re.sub(r"<[^>]+>|'''", "", cells[2]).strip(),
                "runes": [x["name"] for x in lis(cells[3])],
                "items": lis(cells[4]),
            })
        classes.append({"class": cls, "giver": g.group(1).strip() if g else "", "tests": tests})
    json.dump({"source": "https://eqlwiki.com/Plane_of_Sky", "revision": ts, "islands": islands, "classes": classes}, open(out_path, "w"), indent=1, ensure_ascii=False)
    print(f"{len(classes)} classes, {sum(len(c['tests']) for c in classes)} tests")
    for c in classes:
        print(f"  {c['class']:14} {c['giver']:24} {len(c['tests'])} tests: " + ", ".join(t["reward"] for t in c["tests"]))


if __name__ == "__main__":
    main()
