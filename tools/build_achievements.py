#!/usr/bin/env python3
"""How-to info for achievements, from the EQL wiki's Category:Achievements page.

Writes src/achievements.json:
  {"built": unix, "list": {key: {"name", "id", "points", "desc", "reqs": [{"text", "links": [[page, label]]}],
                                 "notes": [...], "rewards": [...]}},
   "guides": [page titles tagged Category:Achievements]}
key = lower-case name with curly quotes/dashes made plain.
"""
import html, json, re, sys, time, urllib.parse, urllib.request

OUT = sys.argv[1] if len(sys.argv) > 1 else "src/achievements.json"
UA = {"User-Agent": "EQL-Helper/1.0 (achievement how-to builder)"}


def get(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60).read().decode("utf-8", "replace")


def key(name):
    n = name.replace("’", "'").replace("‘", "'").replace("—", "-").replace("–", "-")
    n = re.sub(r"\s+", " ", n).strip().lower()
    return n


LINK = re.compile(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|([^\]]+))?\]\]")


def clean(s):
    links = []

    def lk(m):
        page, label = m.group(1).strip(), (m.group(2) or m.group(1)).strip()
        if not page.lower().startswith(("file:", "category:", "image:")):
            links.append([page, label])
            return label
        return ""

    s = LINK.sub(lk, s)
    s = re.sub(r"\[https?://\S+\s+([^\]]+)\]", r"\1", s)
    s = re.sub(r"<[^>]+>", "", s)
    s = s.replace("'''", "").replace("''", "").replace("☐", "").replace("&nbsp;", " ")
    s = html.unescape(s)
    return re.sub(r"\s+", " ", s).strip(), links


def section(body, title):
    """Items of a '''Title''' block: <li> lines or plain lines until the next bold heading."""
    m = re.search(r"'''\s*" + title + r"\s*'''", body)
    if not m:
        return []
    rest = body[m.end():]
    nxt = re.search(r"\n'''[A-Z][\w ]{2,20}'''|\n\|\}|\n\{\|", rest)
    rest = rest[: nxt.start()] if nxt else rest
    items = re.findall(r"<li[^>]*>(.*?)</li>", rest, re.S)
    if not items:
        items = [l for l in rest.split("\n") if l.strip() and not l.strip().startswith(("<ul", "</ul", "<div", "</div"))]
    out = []
    for it in items:
        t, links = clean(it)
        if t:
            out.append({"text": t, "links": links})
    return out


def main():
    raw = get("https://eqlwiki.com/index.php?title=Category:Achievements&action=raw")
    # each achievement is a collapsible table: {| ... id="x" ... title="Expand or collapse NAME" ... |}
    parts = re.split(r"(?=\{\| class=\"eoTable2 mw-collapsible)", raw)
    out = {}
    for p in parts:
        m = re.search(r'title="Expand or collapse ([^"]+)"', p)
        if not m:
            continue
        name = html.unescape(m.group(1)).strip()
        if "'''Requirements'''" not in p and "Points</div>" not in p:
            continue  # a group heading
        idm = re.search(r'\bid="([^"]+)"', p.split("\n", 1)[0])
        pts = re.search(r"(\d+)\s*Points?</div>", p)
        body = p.split("\n|-\n|", 1)[1] if "\n|-\n|" in p else p
        # description: bold lines before Requirements that aren't the name itself
        head = body.split("'''Requirements'''")[0]
        desc = []
        for l in head.split("\n"):
            t, _ = clean(l)
            if t and key(t) != key(name) and not t.startswith(("{|", "|", "!")):
                desc.append(t)
        reqs = section(body, "Requirements")
        notes = [n["text"] for n in section(body, "Notes")]
        rewards = [n["text"] for n in section(body, "Rewards?")]
        e = {"name": name, "id": idm.group(1) if idm else None, "points": int(pts.group(1)) if pts else None,
             "desc": desc[:4], "reqs": reqs, "notes": notes, "rewards": rewards}
        k = key(name)
        if k not in out or (not out[k]["reqs"] and reqs):
            out[k] = e
    # guides tagged with the category
    guides = []
    try:
        j = json.loads(get("https://eqlwiki.com/api.php?action=query&list=categorymembers&cmtitle=Category:Achievements&cmlimit=500&format=json"))
        guides = [m["title"] for m in j["query"]["categorymembers"] if m["ns"] == 0]
    except Exception as ex:  # optional
        print("guides:", ex, file=sys.stderr)
    json.dump({"built": int(time.time()), "list": out, "guides": guides}, open(OUT, "w"), indent=0, ensure_ascii=False)
    print(f"{len(out)} achievements with how-to info, {len(guides)} guides -> {OUT}", file=sys.stderr)


if __name__ == "__main__":
    main()
