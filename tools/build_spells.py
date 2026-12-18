#!/usr/bin/env python3
"""Build src/spells.json from the EQL wiki: every spell with a duration (mez, charm, root, snare, DoTs,
debuffs, buffs) - duration, cast time, target type, and the exact landing / wear-off messages the
log shows, so the overlay can time them. Usage: python3 tools/build_spells.py [out.json]"""
import json, os, re, sys, time, urllib.parse, urllib.request

OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src", "spells.json")
API = "https://eqlwiki.com/api.php"
UA = {"User-Agent": "EQL Helper spell builder"}


def api(**p):
    p["format"] = "json"
    url = API + "?" + urllib.parse.urlencode(p)
    for i in range(4):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
                return json.loads(r.read().decode("utf-8", "ignore"))
        except Exception as e:  # noqa
            if i == 3:
                raise
            time.sleep(2 * (i + 1))


def titles_using(tmpl):
    out, cont = [], {}
    while True:
        d = api(action="query", list="embeddedin", eititle=tmpl, eilimit=500, einamespace=0, **cont)
        out += [x["title"] for x in d["query"]["embeddedin"]]
        if "continue" not in d:
            return out
        cont = {"eicontinue": d["continue"]["eicontinue"]}


def contents(titles):
    out = {}
    for i in range(0, len(titles), 50):
        d = api(action="query", prop="revisions", rvprop="content", rvslots="main", titles="|".join(titles[i:i + 50]), formatversion=2)
        for p in d["query"]["pages"]:
            try:
                out[p["title"]] = p["revisions"][0]["slots"]["main"]["content"]
            except (KeyError, IndexError):
                pass
        print(f"  {min(i + 50, len(titles))}/{len(titles)} pages", file=sys.stderr)
    return out


def field(c, name):
    m = re.search(r"\|\s*" + name + r"\s*=([^|]*?)(?=\n\s*\||\n\}\})", c, re.S)
    return re.sub(r"\s+", " ", m.group(1)).strip() if m else ""


def plain(t):
    t = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", t)
    t = re.sub(r"\{\{[^}]*\}\}", "", t)
    return re.sub(r"\s+", " ", t).strip()


def seconds(d):
    """'4 ticks' -> 24, '3 minutes' -> 180, '1 hour 30 minutes' ... ; None for instant / unknown."""
    l = d.lower()
    if not l or "instant" in l or l in ("0", "none", "n/a"):
        return None
    cm = re.match(r"^\s*(\d+):(\d{2})(?::(\d{2}))?", l)  # "2:24:00 (3:36:00)" h:mm:ss, "0:54" m:ss
    if cm:
        a, b, c = int(cm.group(1)), int(cm.group(2)), cm.group(3)
        return a * 3600 + b * 60 + int(c) if c is not None else a * 60 + b
    total = 0
    for n, unit in re.findall(r"(\d+(?:\.\d+)?)\s*(ticks?|hours?|hrs?|minutes?|mins?|m\b|seconds?|secs?|s\b)", l):
        v = float(n)
        if unit.startswith("tick"):
            total += v * 6
        elif unit.startswith("h"):
            total += v * 3600
        elif unit.startswith("m"):
            total += v * 60
        else:
            total += v
    return int(total) if total > 0 else None


def level_pairs(d):
    """'1.8 minutes @L4 to 13 minutes @L60' -> [[4, 108], [60, 780]] (duration grows with the caster's level)."""
    out = []
    for n, unit, lvl in re.findall(r"(\d+(?:\.\d+)?)\s*(ticks?|hours?|hrs?|minutes?|mins?|seconds?|secs?|m|s)\s*(?:@|at)\s*l(?:evel|vl)?\s*(\d+)", d.lower()):
        v = float(n)
        mult = 6 if unit.startswith("tick") else 3600 if unit.startswith("h") else 60 if unit.startswith("m") else 1
        out.append([int(lvl), int(v * mult)])
    return sorted(out) if len(out) >= 2 else None


def kind_of(sp):
    d = (sp["desc"] + " " + sp["name"]).lower()
    det = sp["type"].lower().startswith("det")
    for words, k in [(("mesmeriz", "enchanted sleep", "mesmerize", "dazzle", "entrance", "glamour of kintaz", "fascinat"), "mez"),
                     (("charm", "beguile", "allure", "cajol", "dominat", "boltran"), "charm"),
                     (("root", "grasping", "immobil", "entangle", "paralyz"), "root"),
                     (("snare", "slows the movement", "movement speed", "ensnare", "darkness"), "snare"),
                     (("stun",), "stun"),
                     (("fear", "terror", "panic", "scare", "flee"), "fear")]:
        if det and any(w in d for w in words):
            return k
    if det:
        if re.search(r"over time|per tick|damage over|each tick|poison|plague|disease|fester|drain", d) or "Decrease Hitpoints by" in sp.get("slots", ""):
            return "dot"
        return "debuff"
    return "buff"


def main():
    t0 = time.time()
    titles = sorted(set(titles_using("Template:Spellpage") + titles_using("Template:Spellpagesmart")))
    print(f"  {len(titles)} spell pages", file=sys.stderr)
    pages = contents(titles)
    spells = {}
    durations_seen = {}
    for title, c in pages.items():
        name = plain(field(c, "spellname")) or title
        dur = plain(field(c, "duration"))
        durations_seen[dur] = durations_seen.get(dur, 0) + 1
        secs = seconds(dur)
        lv = level_pairs(dur)
        if lv:
            secs = lv[-1][1]
        if not secs:
            continue
        classes = []
        for m in re.finditer(r"\[\[([A-Za-z ]+?)\]\]\s*-\s*Level\s*(\d+)", field(c, "classes")):
            classes.append([m.group(1).strip(), int(m.group(2))])
        era = re.search(r"\{\{\s*(Classic|Kunark|Velious|Luclin|Planes|PoP)[ _]Era", c, re.I)
        slots = " ".join(re.findall(r"SpellSlotRow\w*\s*\|\s*[^|]*\|\s*([^|}]+)", c))
        sp = {
            "name": name,
            "duration": secs,
            "dur_text": dur,
            "cast": float(re.sub(r"[^\d.]", "", field(c, "casting_time")) or 0),
            "target": plain(field(c, "target_type")),
            "type": plain(field(c, "spell_type")),
            "desc": plain(field(c, "description"))[:200],
            "on_other": plain(field(c, "msg_cast_on_other")).replace("Someone", "").strip(),
            "on_you": plain(field(c, "msg_cast_on_you")),
            "fades": plain(field(c, "msg_wears_off")),
            "classes": classes,
            "slots": slots[:200],
        }
        if era:
            sp["era"] = era.group(1).lower()
        if lv:
            sp["dur_lv"] = lv
        sp["kind"] = kind_of(sp)
        del sp["slots"]
        spells[name.lower()] = sp
    json.dump({"built": int(time.time()), "spells": spells}, open(OUT, "w", encoding="utf-8"), ensure_ascii=False, separators=(",", ":"))
    kinds = {}
    for s in spells.values():
        kinds[s["kind"]] = kinds.get(s["kind"], 0) + 1
    print(f"wrote {OUT}: {len(spells)} timed spells {kinds}, {time.time() - t0:.0f}s", file=sys.stderr)
    odd = sorted(((n, d) for d, n in durations_seen.items() if d and not seconds(d) and "instant" not in d.lower()), reverse=True)[:25]
    print("  durations not understood:", odd, file=sys.stderr)


if __name__ == "__main__":
    main()
