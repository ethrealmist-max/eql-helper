#!/usr/bin/env python3
"""Build src/quests.json from the EQ Legends wiki.

For each quest page: split into stages (section headings), and for every stage work out
  - the NPC you talk to / hand in to (first NPC linked in the stage, else the page's quest giver)
  - items to collect (linked item pages that aren't the stage's reward), with drop zone + mobs
  - the stage reward (from the page's Rewards list / transcluded item boxes / "reward" wording)
plus waypoints: NPC page "location" = known; coordinates written in the quest text = guess.
Zone level ranges come from each zone page's "Level of Monsters".
"""
import difflib, json, os, re, sys, time, urllib.parse, urllib.request

API = "https://eqlwiki.com/api.php?"
OUT = sys.argv[1] if len(sys.argv) > 1 else "src/quests.json"

QUESTS = [
    # (id, display name, class, kind, wiki page)
    ("war_pikes", "Warrior Pike Quests", "Warrior", "class", "Warrior Pike Quests"),
    ("sk_greenmist", "Greenmist (Crusader's Tests)", "Shadow Knight", "class", "Crusader's Tests"),
    ("mnk_shackles", "Monk Shackle Quests", "Monk", "class", "Monk Shackle Quests"),
    ("nec_skullcaps", "Necromancer Skullcap Quests", "Necromancer", "class", "Necromancer Skullcap Quests"),
    ("shm_skulls", "Shaman Skull Quests", "Shaman", "class", "Shaman Skull Quests"),
    ("bst_claw", "Claw of the Spiritual Elder", "Beastlord", "class", "Claw of the Spiritual Elder Quest"),
    ("iks_penance", "The Penance (replace your starting robe/weapon)", "All Iksar", "class", "The Penance"),
    ("brd_rog_guise", "Guise of the Coercer (High Elf illusion mask)", "Bard/Rogue", "class", "Stanos' Head"),
    ("pal_sk_torrid", "The Torrid Corruptor", "Paladin/Shadow Knight", "class", "The Torrid Corruptor"),
    # Di'Zok ring line (Chardok), in order
    ("dz_1_signet", "Di'Zok Ring 1: Signet of Service", "Di'Zok Rings", "ring", "Di'Zok Signet of Service Quest"),
    ("dz_2_regal", "Di'Zok Ring 2: Regal Band of Bathezid", "Di'Zok Rings", "ring", "Regal Band of Bathezid Quest"),
    ("dz_3_cord", "Di'Zok Ring 3: Spirit Wracked Cord", "Di'Zok Rings", "ring", "Spirit Wracked Cord Quest"),
    # Nektropos Castle (EQL-only zone; not the EverQuest II one), in order
    ("nek_1_access", "Nektropos Castle 1: Access (Hate, Betrayal, and Trust)", "Nektropos Castle", "access", "Hate, Betrayal, and Trust"),
    ("nek_2_tragic", "Nektropos Castle 2: The Tragic Tale of House Everling", "Nektropos Castle", "access", "The Tragic Tale of House Everling"),
    ("nek_3_betrayer", "Nektropos Castle 3: The Betrayer", "Nektropos Castle", "access", "The Betrayer"),
]

ZONE_ABBR = {"loio": "Lake of Ill Omen", "sonh": "Swamp of No Hope", "fob": "Field of Bone", "ej": "The Emerald Jungle",
             "ot": "The Overthere", "fm": "Frontier Mountains", "ww": "Warsliks Woods", "kc": "Karnor's Castle",
             "com": "City of Mist", "tt": "Trakanon's Teeth", "dl": "Dreadlands", "bw": "Burning Woods",
             "pof": "Plane of Fear", "poh": "Plane of Hate", "pos": "Plane of Sky", "ec": "East Commonlands",
             "wc": "West Commonlands", "nk": "North Karana", "sk": "South Karana", "lgk": "Lower Guk", "ugk": "Upper Guk"}
BULLET = re.compile(r"^([*:#]+)\s*(.*)$")
BOLD_LINE = re.compile(r"^'''\s*(.+?)\s*'''\s*$")
BOLD_START = re.compile(r"^'''(.+?)'''")
ACT_TURNIN = re.compile(r"(?i)\b(give|hand(?:\s*in)?|turn\s*in)\b")
ACT_COLLECT = re.compile(r"(?i)\b(loot|kill|forage|buy|combine|procure|collect|obtain|craft|fish|purchase|pick up|pickup|ground ?spawn)\b")
GROUND_TXT = re.compile(r"(?i)ground ?spawn|pick(?:\s*|-)up|on the ground|spawns? on (?:a|the) (?:table|floor|shelf|ledge|ground)")
LOC_TPL = re.compile(r"\{\{Loc\|(?P<lz>[^|}]*)\|\s*\(?\s*([+-]?\d+(?:\.\d+)?)\s*,\s*([+-]?\d+(?:\.\d+)?)(?:\s*,\s*([+-]?\d+(?:\.\d+)?))?")
RESPAWN = re.compile(r"(?i)respawn(?:s| time)?[:\s]+(?:is\s+|every\s+|of\s+|about\s+)*([\d.]+\s*(?:-\s*[\d.]+\s*)?(?:hours?|hrs?|minutes?|mins?|days?))|(?:spawns?|up) (?:once )?every ([\d.]+\s*(?:hours?|hrs?|minutes?|mins?))")
RECV_LINK = re.compile(r"(?i)\b(?:receive|recieve|for)[:\s]+(?:an? |the )?\[\[([^\]|]+)")
RECV_TEXT = re.compile(r"\b[Rr]ece?i?e?ve[:\s]+(?:an? |the )?([A-Z][\w'`\- ]+?)(?:\s+and\b|\s*[(.,;]|$)")
GET_LINK = re.compile(r"(?i)\b(?:loot|procure|obtain|forage|buy|purchase|collect|pick up|pickup)\s+(?:an? |the |\d+x? )?\[\[([^\]|]+)")
GET_TEXT = re.compile(r"\b(?:[Ll]oot|[Pp]rocure|[Oo]btain|[Ff]orage|[Bb]uy|[Cc]ollect|[Pp]ick up)\s+(?:an? |the |\d+x? )?([A-Z][\w'`\- ]+?)(?:\s+(?:from|in|and|off)\b|\s*[(.,;]|$)")
LOCATED = re.compile(r"(?:\[\[)?([A-Z][\w'` ]{2,40}?)(?:\]\])?\s+(?:is\s+)?(?:located|found|standing|stands|spawns)\s+(?:at|near)\s+\(?\s*([+-]?\d+(?:\.\d+)?)\s*,\s*([+-]?\d+(?:\.\d+)?)(?:\s*,\s*([+-]?\d+(?:\.\d+)?))?")


def zone_norm(z):
    k = re.sub(r"[^a-z]", "", z.lower())
    k = re.sub(r"^the", "", k)
    return k[:-1] if k.endswith("s") else k
BOLD_NOTE = re.compile(r"\s*\('''.*?'''\)")
EPICS = ["Bard", "Beastlord", "Berserker", "Cleric", "Druid", "Enchanter", "Magician", "Monk", "Necromancer",
         "Paladin", "Ranger", "Rogue", "Shadow Knight", "Shaman", "Warrior", "Wizard"]
for c in EPICS:
    QUESTS.append(("epic_" + c.lower().replace(" ", "_"), f"{c} Epic 1.0", c, "epic", f"{c} Epic Quest"))

SKIP_HEAD = re.compile(r"^(rewards?|notes?|related quests?|reference links|see also|experience|exp gain|faction|"
                       r"summary|tips|trivia|history|lore|dialogue|credits|external links|gallery|comments?|"
                       r"checkbox|requirements?|prerequisites?|quest item drops by zone|iksar necromancer|subsequent pikes)$", re.I)
KUNARK = {"East Cabilis", "West Cabilis", "Cabilis", "Lake of Ill Omen", "Field of Bone", "Swamp of No Hope",
          "Warsliks Woods", "Kurn's Tower", "Kaesora", "Firiona Vie", "Tomar's Terrorfields", "The Overthere", "Overthere", "Timorous Deep",
          "Burning Woods", "Frontier Mountains", "Dreadlands", "Karnor's Castle", "Chardok", "City of Mist",
          "Crypt of Dalnir", "Dalnir", "Emerald Jungle", "Trakanon's Teeth", "Old Sebilis", "Sebilis",
          "Skyfire Mountains", "Howling Stones", "Charasis", "Droga", "Temple of Droga", "Mines of Nurga",
          "Lake Rathetear", "Veeshan's Peak", "Kurn's Tower", "The Hole", "Dreadlands", "Veksar", "Nurga",
          "Swamp of No Hope", "Firiona Vie", "Trakanon's Teeth"}


def api(**p):
    p.update(format="json", formatversion=2)
    for attempt in range(4):
        try:
            return json.load(urllib.request.urlopen(API + urllib.parse.urlencode(p), timeout=60))
        except Exception as e:
            time.sleep(2 * (attempt + 1))
            err = e
    raise err


def fetch_pages(titles):
    """title -> {title, content, cats}; follows redirects. Returns map for requested titles."""
    out = {}
    titles = list(dict.fromkeys(t for t in titles if t))
    for i in range(0, len(titles), 50):
        chunk = titles[i:i + 50]
        cont = {}
        pages, redir = {}, {}
        while True:
            j = api(action="query", titles="|".join(chunk), redirects=1, prop="revisions|categories",
                    rvprop="content", rvslots="main", cllimit="max", **cont)
            q = j.get("query", {})
            for k in ("normalized", "redirects"):
                for r in q.get(k, []):
                    redir[r["from"]] = r["to"]
            for p in q.get("pages", []):
                cur = pages.setdefault(p["title"], {"title": p["title"], "content": "", "cats": [], "missing": "missing" in p})
                if p.get("revisions"):
                    cur["content"] = p["revisions"][0]["slots"]["main"]["content"]
                cur["cats"] += [c["title"].split(":", 1)[1] for c in p.get("categories", [])]
            if "continue" in j:
                cont = j["continue"]
            else:
                break
        for t in chunk:
            f = t
            for _ in range(3):
                f = redir.get(f, f)
            if f in pages and not pages[f]["missing"]:
                out[t] = pages[f]
    return out


LINK = re.compile(r"\[\[\s*([^\]|#]+?)\s*(?:#[^\]|]*)?(?:\|([^\]]*))?\]\]")
TRANS = re.compile(r"\{\{\s*:\s*([^}|]+?)\s*\}\}")
HEAD = re.compile(r"(?m)^(={2,4})\s*(.+?)\s*\1\s*$")
COORD = re.compile(r"(?<![\w/])\(?\s*(?:loc\s*|about\s*|at\s*|near\s*)?([+-]?\d{2,5}(?:\.\d+)?)\s*,\s*([+-]?\d{2,5}(?:\.\d+)?)(?:\s*,\s*([+-]?\d{1,5}(?:\.\d+)?))?\s*\)?")
NUMWORD = {"two": 2, "three": 3, "four": 4, "five": 5, "six": 6, "seven": 7, "eight": 8, "nine": 9, "ten": 10, "twelve": 12, "2": 2, "3": 3, "4": 4, "5": 5, "6": 6, "8": 8, "10": 10}


def strip(s):
    s = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", s)
    s = re.sub(r"\{\{[^{}]*\}\}", "", s)
    s = re.sub(r"<[^>]+>", "", s)
    s = re.sub(r"'{2,}", "", s)
    return re.sub(r"\s+", " ", s).strip()


def clean_link(t):
    t = t.strip().replace("_", " ")
    if not t or ":" in t.split(" ")[0] and t.split(":")[0].lower() in ("file", "image", "category", "skill", "template"):
        return None
    return t[0].upper() + t[1:]


def sections(content):
    heads = [(m.start(), m.end(), len(m.group(1)), strip(m.group(2))) for m in HEAD.finditer(content)]
    intro = content[: heads[0][0]] if heads else content
    secs = []
    for i, (s, e, lvl, name) in enumerate(heads):
        end = heads[i + 1][0] if i + 1 < len(heads) else len(content)
        secs.append((lvl, name, content[e:end]))
    return intro, secs


GUILD_FACTION = {"Monk": "Swift Tails", "Necromancer": "Brood of Kotiz", "Shadow Knight": "Crusaders of Greenmist",
                 "Shaman": "Scaled Mystics", "Warrior": "Legion of Cabilis", "All Iksar": "Legion of Cabilis",
                 "Di'Zok Rings": "Brood of Di`Zok"}
FREQ = re.compile(r"(?i)\b(?P<hi>high(?:er)?\s+|low\s+)?(?P<con>ally|warmly|kindly|amiabl[ey]|indifferent|apprehensive|dubious)\b"
                  r"(?:\s+(?:\[\[)?faction|\s+or\s+(?:higher|better))")


def faction_reqs(body, cls, kind_q):
    """[(faction, con, high, sentence)] stated in a stage's text."""
    out = []
    for m in FREQ.finditer(body):
        a = max(body.rfind(".", 0, m.start()), body.rfind("\n", 0, m.start())) + 1
        e = min([x for x in (body.find(".", m.end()), body.find("\n", m.end())) if x >= 0] or [len(body)])
        sent = body[a:e]
        if re.search(r"(?i)got (better|worse)|lower|reduce", sent):
            continue
        fl = [clean_link(x.group(1)) for x in LINK.finditer(sent)]
        fl = [f for f in fl if f and f.lower() != "faction"]
        fac = next((f for f in fl if f and re.search(r"(?i)cabilis|greenmist|kotiz|swift|mystic|residents|guard|faction|order|circle|brood|legion|clan|council|knights|tribe", f)), None)
        if not fac:
            fac = GUILD_FACTION.get(cls) if kind_q != "epic" else None
        if not fac:
            continue
        con = m.group("con").lower()
        con = "amiable" if con.startswith("amiabl") else con
        hi = bool(m.group("hi") and m.group("hi").lower().startswith("high"))
        rank = ["dubious", "apprehensive", "indifferent", "amiable", "kindly", "warmly", "ally"]
        key = fac.lower().replace("`", "'")
        same = [i for i, (f, _, _, _) in enumerate(out) if f.lower().replace("`", "'") == key]
        entry = (fac, con, hi, strip(sent).strip(" '*:")[:200])
        if not same:
            out.append(entry)
        elif rank.index(con) > rank.index(out[same[0]][1]):  # keep the highest standing asked for
            out[same[0]] = entry
    return out


HAIL_RE = re.compile(r"You say,?\s*'Hail,?\s+(?:\[\[)?([A-Z][^'\]\n|]{2,40}?)(?:\]\])?\s*'")
# the first NPC who speaks in a stage's walkthrough (": Arch Duke Xog says, ...") is the one who gives it
SPEAKER_RE = re.compile(r"(?m)^:+\s*(?:\[\[)?([A-Z][\w'` ]{2,40}?)(?:\]\])?\s+(?:says|appears|becomes|looks|smiles|nods|grins|stares|whispers|growls|hisses|chuckles|laughs|exclaims|glares)\b")
TURNIN_TO_RE = re.compile(r"(?i)(?:turn(?:ed)? in|hand(?:ed)? in|give)\b[^\n]{0,160}?\bto\s+(?:an?\s+|the\s+)?\[\[([^\]|]+)")
def monk_extra_stages(quests, item_how, lp):
    """Append 'Shackle Quest No. 7 (Tynnonium)' and 'Whistling Fists' to the Monk Shackle quest."""
    import os as _os
    src = _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), "..", "src", "checklist_data.rs")
    try:
        rs = open(src, encoding="utf-8").read()
    except OSError:
        print("  (no checklist_data.rs - skipping Tynnonium / Whistling Fists)", file=sys.stderr)
        return
    m = re.search(r'pub const MONK: &str = r#"(.*?)"#;', rs, re.S)
    if not m:
        return
    ways = {}
    for wm in re.finditer(r'\("([^"|]+)\|([^"]+)", &\[([^\]]*)\]\)', rs):
        ways[(wm.group(1), wm.group(2))] = [w.strip().strip('"') for w in wm.group(3).split('",') if "=" in w]
    q = next((x for x in quests if x["id"] == "mnk_shackles"), None)
    if not q:
        return
    fix = lambda t: t.replace("’", "'").replace("‘", "'").replace("→", "->").strip()
    stages = {"#7 Tynnonium": {"name": "Shackle Quest No. 7 (Tynnonium)", "reward": "Shackle of Tynnonium"},
              "Whistling Fists": {"name": "Whistling Fists", "reward": "Whistling Fists"}}
    built = {k: {"name": v["name"], "giver": None, "reward": v["reward"], "factions": [], "steps": [],
                 "summary": "From your EQL Quest Drop Checklist (eqlwiki + Allakhazam). Classic-EQ details may differ in EQL."}
             for k, v in stages.items()}
    for line in m.group(1).splitlines():
        p = line.split("|")
        if len(p) < 3 or p[1] not in built:
            continue
        zone, tag, raw = fix(p[0]), p[1], p[2]
        note = fix(p[3]) if len(p) > 3 else ""
        text = fix(raw.replace(" {sh}", ""))
        if "(reward" in text:
            continue
        low = text.lower()
        way = None
        for w in ways.get((p[0], raw), []):
            lab, _, co = w.partition("=")
            way = [lab.strip(), co.strip().rstrip("!"), "guess"]
            break
        if not way:
            cm = COORD.search(text + " " + note)
            if cm and abs(float(cm.group(1))) > 9 and abs(float(cm.group(2))) > 9:
                way = [zone, ", ".join(x for x in cm.groups() if x), "guess"]
        npc = None
        nm = re.search(r"(?:Talk to|Tell|Charm|to|->|fight)\s+((?:[A-Z][\w'`]+\s?){1,4})", text)
        if nm:
            npc = nm.group(1).strip()
        drop = re.search(r"(?:Drops|Reward:|Receive)\s+((?:Mark|Shackle|Flayed|Ancient|Faintly|Resonant|Second)[\w' ]+?)(?:[.;,]|$)", note)
        if drop and re.match(r"(?i)trial", text):
            kind, item = "collect", drop.group(1).strip()  # the Trial's Mark - ticks when you loot it
        elif re.match(r"^(?!Give|Talk|Tell|Charm|Buy|Combine|Trial|Hand|Return)[A-Z][\w'` ]+ \(", text):
            kind, item = "talk", None  # "Gandan Tailfist (278,-15,-175): ..."
            npc = text.split(" (")[0]
        elif re.match(r"(?i)(give|.*turn in|.*return|.*->)", text) and not re.match(r"(?i)(buy|talk|tell)", text):
            kind, item = "turnin", None
        elif re.match(r"(?i)(talk|tell|charm|trial|combine)", text):
            kind, item = "talk", None
        elif low.startswith("buy "):
            kind, item = "collect", re.sub(r"(?i)^buy (?:an? |the )?", "", text)
        else:
            kind, item = "collect", re.sub(r"\s*\((?:optional)\)", "", text).strip()
        st = {"kind": kind, "text": text, "zone": zone, "note": note, "way": way, "npc": npc if kind != "collect" else None}
        if way:
            st["way_note"] = "From your EQL Quest Drop Checklist"
        if item:
            st["item"] = item
            st["count"] = 1
            st["how"] = item_how(item, [zone]) if item in lp else []
            if low.startswith("buy "):
                st["how"] = [{"how": "buy", "zone": zone, "detail": note}] + st["how"]
        built[tag]["steps"].append(st)
    for k in stages:
        if built[k]["steps"] and not any(s["name"] == built[k]["name"] for s in q["stages"]):
            q["stages"].append(built[k])
            print(f"  added {built[k]['name']}: {len(built[k]['steps'])} steps", file=sys.stderr)


FROM_ZONE = re.compile(r"^([A-Z][\w'` ]{2,40}?) from (?:the )?([A-Z][\w' ]{2,40}?)\.?$")
SUB_ACTION = re.compile(r"(?i)^(give|hand|kill|slay|loot|forage|speak|talk|hail|say|tell|ask|combine|buy|purchase|spawn|bring|return|turn in|travel|go to|find|collect|fish|pick up|summon|charm|acquire|obtain|craft|make)\b|^[A-Z][\w'` ]+ (?:from|in) [A-Z]")
FOLDED = []
LINE_HOW = re.compile(r"(?i)\bforag|\bdropped by\b|\bdrops? from\b|\blooted from\b|\bsold by\b|\bbought from\b|\bbuy (?:it )?from\b")


CONTAINER = re.compile(r"(?i)\[\[([^\]|]*(?:forge|oven|kiln|wheel|loom|kit|box|altar|cauldron|brew|barrel|sack|satchel|pouch|bag|chest|mold|anvil|table)[^\]|]*)(?:\|[^\]]*)?\]\]")
MAKE_RE = re.compile(r"(?i)\b(combin\w*|forge[ds]?|craft\w*)\b[^\n]{0,120}?\b(create|make|form|produce|craft|get|receive|yield)s?\b[^\n\[]{0,30}$")


def combine_how(body, pos, prev_zones):
    """{"how": "craft", ...} when the text right before an item says to combine something into it."""
    ls = body.rfind("\n", 0, pos) + 1
    before = body[ls:pos]
    if not MAKE_RE.search(before):
        return None
    # the container: on this line, else in the few lines above ("The [[Grand Forge]] is ... at -230, +30, -180")
    start = ls
    for _ in range(4):
        start = body.rfind("\n", 0, max(0, start - 1)) + 1
        if start <= 0:
            break
    ctx = body[start:pos]
    cont = None
    for m in CONTAINER.finditer(ctx):
        cont = m
    detail = "combine the items above"
    way = None
    if cont:
        cname = cont.group(1).strip()
        detail = f"combine the items above in the {cname}"
        cl_s = ctx.rfind("\n", 0, cont.start()) + 1
        cl_e = ctx.find("\n", cont.end())
        cm = COORD.search(ctx[cl_s:cl_e if cl_e > 0 else len(ctx)])
        if cm and abs(float(cm.group(1))) > 9:
            way = [cname, ", ".join(x for x in cm.groups() if x), "known"]
    elif re.search(r"(?i)\bforge\b", before):
        detail = "combine the items above in the forge"
    h = {"how": "craft", "zone": prev_zones[-1] if prev_zones else None, "detail": detail}
    if way:
        h["way"] = way
    return h


def apply_fixes(quests):
    """Hand-checked corrections from src/data/quest_fixes.json (also applied by the in-app updater)."""
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "src", "data", "quest_fixes.json")
    try:
        fixes = json.load(open(path, encoding="utf-8"))["fixes"]
    except (OSError, ValueError, KeyError):
        return
    for fx in fixes:
        q = next((x for x in quests if x["id"] == fx["quest"]), None)
        if not q:
            continue
        if "rewards" in fx:  # the quest's reward list, hand-checked
            q["rewards"] = list(fx["rewards"])
        if "stages" in fx:  # the whole quest, hand-checked
            q["stages"] = [dict(s, factions=s.get("factions", []), summary=s.get("summary", "")) for s in fx["stages"]]
            for s in q["stages"]:
                for st in s["steps"]:
                    st.setdefault("way", None)
                    st.setdefault("src", "fix")
            print(f"  fixed {q['name']} (all stages)", file=sys.stderr)
            continue
        if "stage" not in fx:
            continue
        stg = next((s for s in q["stages"] if fx["stage"].lower() in s["name"].lower()), None)
        if not stg:
            continue
        for k in ("name", "giver", "reward", "summary"):
            if k in fx.get("set_stage", {}):
                stg[k] = fx["set_stage"][k]
        if "steps" in fx:
            stg["steps"] = [dict(st) for st in fx["steps"]]
            for st in stg["steps"]:
                st.setdefault("way", None)
                st.setdefault("src", "fix")
        for op in fx.get("ops", []):
            steps = stg["steps"]
            if "match" in op:
                for st in steps:
                    if (st.get("item") or "") == op["match"] or st["text"].startswith(op["match"]):
                        st.update(op["set"])
                        break
                continue
            if any(st["text"] == op["step"]["text"] for st in steps):
                continue
            st = dict(op["step"])
            st.setdefault("way", None)
            st.setdefault("src", "fix")
            if op["after"] == "^":
                steps.insert(0, st)
                continue
            i = next((k for k, x in enumerate(steps) if x["text"].startswith(op["after"]) or (x.get("item") or "") == op["after"]), None)
            steps.insert(len(steps) - 1 if i is None else i + 1, st)
        print(f"  fixed {q['name']} / {stg['name']}", file=sys.stderr)


def line_hows(line):
    """Ways to get an item written right on its bullet."""
    out = []
    for m in re.finditer(r"(?i)foraged?\s+(?:in|at|from)\s+(?:the\s+)?\[\[([^\]|]+)(?:\|[^\]]*)?\]\]", line):
        out.append({"how": "forage", "zone": m.group(1).strip()})
    for m in re.finditer(r"(?i)(?:dropped by|drops? from|looted from)\s+(?:an?\s+|the\s+)?\[\[([^\]|]+)(?:\|[^\]]*)?\]\](?:[^\[]{0,40}?\bin\s+(?:the\s+)?\[\[([^\]|]+)(?:\|[^\]]*)?\]\])?", line):
        out.append({"how": "kill", "mobs": [m.group(1).strip()], "zone": (m.group(2) or "").strip() or None})
    for m in re.finditer(r"(?i)(?:sold by|bought from|buy (?:it )?from)\s+(?:an?\s+|the\s+)?\[\[([^\]|]+)(?:\|[^\]]*)?\]\](?:[^\[]{0,40}?\bin\s+(?:the\s+)?\[\[([^\]|]+)(?:\|[^\]]*)?\]\])?", line):
        out.append({"how": "buy", "npc": m.group(1).strip(), "zone": (m.group(2) or "").strip() or None})
    if not out and re.search(r"(?i)\bforag", line):
        zm = re.search(r"(?i)foraged?\s+in\s+(?:the\s+)?([A-Z][\w' ]+?)(?:[).,]|$)", re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", line))
        out.append({"how": "forage", "zone": zm.group(1).strip() if zm else None})
    return out
# low-level lines left out on purpose - and never folded into another quest either
REMOVED_PAGES = {"Dreadscale Armor", "Sparring Armor", "Cursed Wafers Quest", "Scaled Mystic Armor Quests",
                 "Curscale Armor Quest", "Marauder Armor"}
OWN_PAGES = {q[4] for q in QUESTS} | REMOVED_PAGES
# "complete the [[X]]", "complete quest for [[X]]", "perform the [[X]]", "requires [[X]]" ... just before the link
SUB_BEFORE = re.compile(r"(complete|completing|completed|finish|finishing|perform|performing|do|doing|requires?|required|after|complete quest for|bring back the|obtain the|following quests[^\n]*\n\*)\s*(?:the|your|a)?\s*(?:'+)?$")
# "[[X]] quest line" / "[[X]] sub-quest" / "[[X]] (see details in that quest)" / "* [[X]] to obtain" just after the link
SUB_AFTER = re.compile(r"\s*(?:'+)?\s*(quest ?line|questline|sub-?quest|\(see (?:details|that quest|the quest))")
SUB_LIST = re.compile(r"^\s*[*:]+\s*(?:'+)?\s*$")  # the link starts a bullet ...
SUB_LIST_AFTER = re.compile(r"\s*(?:'+)?\s*to (?:obtain|get|receive)\b")  # ... "* [[X]] to obtain [[Y]]"
# faction grinding, alternatives and conditional prerequisites are not part of the quest
SUB_NOT = re.compile(r"faction|you can also|alternative|optional|instead|through the|if you (?:didn't|did not|are not|aren't|lost|don't|do not)|lost your|replace")


def main():
    print("fetching quest pages...", file=sys.stderr)
    qpages = fetch_pages([q[4] for q in QUESTS])
    # collect every linked title
    linked = set()
    for p in qpages.values():
        for m in LINK.finditer(p["content"]):
            t = clean_link(m.group(1))
            if t:
                linked.add(t)
        for m in TRANS.finditer(p["content"]):
            linked.add(clean_link(m.group(1)))
    linked.discard(None)
    print(f"fetching {len(linked)} linked pages...", file=sys.stderr)
    lp = fetch_pages(sorted(linked))
    # one level deeper for linked sub-quests ("Complete [[Visceral Dagger]] quest line")
    sub_links = set()
    for t, pg in lp.items():
        if "Quests" in pg["cats"] or "questTopTable" in pg["content"]:
            for m in LINK.finditer(pg["content"]):
                c = clean_link(m.group(1))
                if c and c not in lp:
                    sub_links.add(c)
    if sub_links:
        print(f"fetching {len(sub_links)} pages linked from sub-quests...", file=sys.stderr)
        lp.update(fetch_pages(sorted(sub_links)))

    def kind(t):
        p = lp.get(t)
        if not p:
            return None
        c = set(p["cats"])
        if "Zones" in c:
            return "zone"
        if "NPCs" in c or "Named Mobs" in c or "{{namedmobpage" in p["content"].lower() or "{{npc" in p["content"].lower():
            return "npc"
        if "Items" in c or "Quest Items" in c or "{{itempage" in p["content"].lower():
            return "item"
        if "Quests" in c:
            return "quest"
        return None

    def npc_loc(t):
        p = lp.get(t)
        if not p:
            return None
        m = re.search(r"\|\s*location\s*=\s*(?:\d+(?:\.\d+)?\s*%\s*@\s*)?\(?\s*([+-]?\d+(?:\.\d+)?)\s*,\s*([+-]?\d+(?:\.\d+)?)(?:\s*,\s*([+-]?\d+(?:\.\d+)?))?", p["content"])
        if m:
            return ", ".join(x for x in m.groups() if x)
        m = re.search(r"/way\s+([+-]?\d+(?:\.\d+)?)\s*,?\s*([+-]?\d+(?:\.\d+)?)(?:\s*,?\s*([+-]?\d+(?:\.\d+)?))?", p["content"])
        if m:
            return ", ".join(x for x in m.groups() if x)
        return None

    def npc_zone(t):
        p = lp.get(t)
        if not p:
            return None
        m = re.search(r"\|\s*zone\s*=\s*(.+)", p["content"])
        if m:
            ls = [clean_link(x.group(2) or x.group(1)) for x in LINK.finditer(m.group(1))]
            ls = [x for x in ls if x]
            return ls[0] if ls else strip(m.group(1)) or None
        return None

    def item_drops(t):
        """[(zone, [mobs])] from the item page's dropsfrom block."""
        p = lp.get(t)
        if not p:
            return []
        m = re.search(r"\|\s*dropsfrom\s*=(.*?)(?=\n\s*\|\s*[a-z_]+\s*=|\n\}\})", p["content"], re.S)
        if not m:
            return []
        out, cur = [], None
        for line in m.group(1).splitlines():
            s = line.strip()
            if not s:
                continue
            links = [clean_link(x.group(1)) for x in LINK.finditer(s)]
            links = [x for x in links if x]
            if s.startswith("*") and cur is not None:
                cur[1].extend(links)
            elif links:
                disp = LINK.search(s)
                zname = clean_link(disp.group(2) or disp.group(1)) if disp else links[0]
                cur = (zname, [])
                out.append(cur)
        return out

    def zone_of_text_g(t_):
        for x in LINK.finditer(t_):
            c = clean_link(x.group(1))
            if c and kind(c) == "zone":
                return c
        return None

    def item_ground(t):
        """Ground spawn info from the item page: (zones, "x, y[, z]" or None, respawn text or None)."""
        p = lp.get(t)
        if not p:
            return [], None, None
        zs = []
        m = re.search(r"\|\s*dropsfrom\s*=(.*?)(?=\n\s*\|\s*[a-z_]+\s*=|\n\}\})", p["content"], re.S)
        if m:
            cur = None
            for line in m.group(1).splitlines():
                st_ = line.strip()
                links = [clean_link(x.group(1)) for x in LINK.finditer(st_)]
                if not st_.startswith("*") and links:
                    d = LINK.search(st_)
                    cur = clean_link(d.group(2) or d.group(1))
                elif st_.startswith("*") and re.search(r"(?i)ground ?spawn", st_) and cur:
                    zs.append(cur)
        notes = block(t, "notes")
        loc = None
        if zs or re.search(r"(?i)ground ?spawn", notes):
            tm = LOC_TPL.search(notes)
            lm = tm or COORD.search(strip(notes))
            if lm:
                nums = [x for x in lm.groups() if x and re.fullmatch(r"[+-]?\d+(?:\.\d+)?", x.strip())]
                if len(nums) >= 2 and abs(float(nums[0])) > 1 and abs(float(nums[1])) > 1:
                    loc = ", ".join(nums)
            if not zs:
                zs = [z for z, _ in item_drops(t)][:1]
            if not zs:
                # {{Loc|Dalnir|...}} names the zone; else a zone linked in the notes
                lz = tm.group("lz").strip() if tm else None
                zs = [lz or zone_of_text_g(notes)]
        rs = RESPAWN.search(strip(notes))
        respawn = (rs.group(1) or rs.group(2)).strip() if rs else None
        return zs, loc, respawn

    # zone level ranges
    zones_needed = set()
    item_titles = [t for t in lp if kind(t) == "item"]
    for t in item_titles:
        for z, _ in item_drops(t):
            zones_needed.add(z)
    for t in lp:
        if kind(t) == "zone":
            zones_needed.add(t)
        if kind(t) == "npc":
            z = npc_zone(t)
            if z:
                zones_needed.add(z)
    print(f"fetching {len(zones_needed)} zone pages...", file=sys.stderr)
    zp = fetch_pages(sorted(zones_needed))
    zones = {}
    for z in zones_needed:
        p = zp.get(z)
        lo = hi = None
        if p:
            m = re.search(r"Level of Monsters:\s*'*\s*\n\|\s*(\d+)\s*[-–]\s*(\d+)", p["content"])
            if m:
                lo, hi = int(m.group(1)), int(m.group(2))
        kun = z in KUNARK or (p is not None and "Kunark Era" in p["cats"] and "Zones" in p["cats"])
        zones[z] = {"min": lo, "max": hi, "kunark": kun}

    # fetch the drop mobs' own pages too (named mobs list a location)
    extra = set()
    for t in item_titles:
        for _, ms in item_drops(t):
            extra.update(m for m in ms[:6] if m not in lp)
    if extra:
        print(f"fetching {len(extra)} mob pages...", file=sys.stderr)
        lp.update(fetch_pages(sorted(extra)))

    def block(t, key):
        p = lp.get(t)
        if not p:
            return ""
        m = re.search(r"\|\s*%s\s*=(.*?)(?=\n\s*\|\s*[a-z_]+\s*=|\n\}\})" % key, p["content"], re.S)
        return m.group(1) if m else ""

    def item_how(t, prefer):
        """Every way to get an item, best first: kill / forage / buy / craft."""
        out = []
        gzones, gloc, grespawn = item_ground(t)
        for gz in gzones:
            g = {"how": "ground", "zone": gz, "detail": ("respawns " + grespawn) if grespawn else None}
            if gloc:
                g["way"] = [t, gloc, "known"]
            out.append(g)
        drops = [d for d in item_drops(t) if d[1] or d[0] not in gzones]
        drops.sort(key=lambda d: (d[0] not in prefer, not zones.get(d[0], {}).get("kunark")))
        for z, ms in drops[:4]:
            way = None
            for mob in ms[:6]:
                loc = npc_loc(mob)
                if loc:
                    way = [mob, loc, "known"]
                    break
            out.append({"how": "kill", "zone": z, "mobs": ms[:4], "way": way})
        for x in LINK.finditer(block(t, "foraged")):
            z = clean_link(x.group(1))
            if z:
                out.append({"how": "forage", "zone": z})
        seen = set()
        # [[Page|Label]] inside a row would split it on the wrong "|": keep just the page name
        soldby = re.sub(r"\[\[([^\]|]*)\|[^\]]*\]\]", r"[[\1]]", block(t, "soldby"))
        for row in re.finditer(r"\{\{ItemWhereRow\s*\|([^|]*)\|([^|]*)\|[^|]*\|([^}]*)\}\}", soldby):
            z = clean_link((LINK.search(row.group(1)) or [None, row.group(1)])[1] or "") or strip(row.group(1)).strip()
            npc = clean_link((LINK.search(row.group(2)) or [None, row.group(2)])[1] or "") or strip(row.group(2)).strip()
            c = re.search(r"([+-]?\d+(?:\.\d+)?)\s*,\s*([+-]?\d+(?:\.\d+)?)", row.group(3))
            if (z, npc) in seen:
                continue
            seen.add((z, npc))
            out.append({"how": "buy", "zone": z, "npc": npc, "way": [npc, f"{c.group(1)}, {c.group(2)}", "known"] if c else None})
        buys = [o for o in out if o["how"] == "buy"]
        if len(buys) > 3:
            buys.sort(key=lambda o: (not zones.get(o["zone"], {}).get("kunark") and "Cabilis" not in o["zone"],))
            keep = buys[:3]
            out = [o for o in out if o["how"] != "buy"] + keep
        pc = block(t, "playercrafted")
        m = re.search(r"\[\[([^\]|]+)\]\]\s*(\(Trivial:[^)]*\))?", pc)
        if m:
            parts = [clean_link(x.group(1)) for x in re.finditer(r"\d+ x \[\[([^\]|]+)", pc)]
            out.append({"how": "craft", "detail": f"{m.group(1)} {m.group(2) or ''}".strip()
                        + (f" - {', '.join(p for p in parts if p)}" if parts else "")})
        return out

    def zone_of_text(t):
        for x in LINK.finditer(t):
            c = clean_link(x.group(1))
            if c and kind(c) == "zone":
                return c
        return None

    def checklist_stages(content):
        """Stages and steps read straight from an EQL checklist page ({{CheckboxList}} bullets)."""
        start_zone = None
        m = re.search(r"Start Zone:\s*'*\s*\n\|\s*(.+)", content)
        if m:
            start_zone = zone_of_text(m.group(1)) or strip(m.group(1)).strip() or None
        stages = []
        state = {"cur": None, "zone": start_zone, "in_list": False, "ways": {}}
        known_zone = {zone_norm(z): z for z in list(zones) + list(KUNARK) + list(ZONE_ABBR.values())}
        # "Keras McArik is located at -110, -3400, +235" anywhere on the page
        for lm in LOCATED.finditer(strip(content) if False else content):
            nm = strip(lm.group(1)).strip()
            state["ways"][nm.lower()] = [nm, ", ".join(x.lstrip("+") for x in lm.groups()[1:] if x), "known"]

        def new_stage(name):
            state["cur"] = {"name": strip(name).strip(" :-—'"), "giver": None, "reward": None,
                            "summary": "", "steps": [], "body": ""}
            stages.append(state["cur"])

        for raw in content.splitlines():
            line = raw.rstrip()
            if "{{CheckboxList" in line:
                state["in_list"] = True
                continue
            if line.strip().startswith("{{End"):
                state["in_list"] = False
                continue
            if HEAD.match(line):
                state.pop("pending", None)
            h = HEAD.match(line)
            if h:
                lvl, name = len(h.group(1)), h.group(2)
                if lvl == 2 and not re.search(r"(?i)stage|checklist|step|part|trial|tier", name):
                    state["in_list"] = False
                    continue
                cz = clean_link(name) or name
                if kind(cz) == "zone" or cz in zones:
                    state["zone"] = cz
                elif not SKIP_HEAD.match(name) and not re.search(r"(?i)^(rewards?|checklist|quest details?|dialog)", name):
                    new_stage(name)
                continue
            if not state["in_list"]:
                continue
            bt = BOLD_LINE.match(line.strip())
            if bt:
                new_stage(bt.group(1))
                continue
            b = BULLET.match(line.strip())
            if not b:
                # a coordinates-only line belongs to the next step's NPC
                cm0 = re.fullmatch(r"\(?\s*([+-]?\d+(?:\.\d+)?)\s*,\s*([+-]?\d+(?:\.\d+)?)(?:\s*,\s*([+-]?\d+(?:\.\d+)?))?\s*\)?", line.strip())
                if cm0:
                    state["pending"] = ", ".join(x.lstrip("+") for x in cm0.groups() if x)
                continue
            depth, text = len(b.group(1)), b.group(2).strip()
            if not text:
                continue
            plain = strip(text).strip()
            if depth == 1 and plain.endswith(":") and len(plain) < 60:
                new_stage(plain[:-1])  # "*Trial of Hunting:"
                continue
            if state["cur"] is None:
                new_stage("Steps")
            cur = state["cur"]
            cur["body"] += "\n" + text
            # deeper bullets are details - unless they're an action of their own ("Give X ...", "Kill Y, loot Z")
            if depth >= 3 and cur["steps"] and not SUB_ACTION.match(plain):
                cur["steps"][-1]["note"] = ((cur["steps"][-1].get("note") or "") + " · " + plain[:160]).strip(" ·")
                continue
            szone = None
            pm = re.match(r"^([A-Za-z' ]{2,30}):\s*(.*)$", plain)
            if pm:
                k = pm.group(1).strip()
                if k.lower() in ZONE_ABBR:
                    szone, plain = ZONE_ABBR[k.lower()], pm.group(2)
                elif kind(k) == "zone" or k in zones:
                    szone, plain = k, pm.group(2)
                elif zone_norm(k) in known_zone:
                    szone, plain = known_zone[zone_norm(k)], pm.group(2)
            if szone:
                state["zone"] = szone  # following lines without a prefix stay in this zone
            szone = szone or zone_of_text(text) or state["zone"]
            links = [clean_link(x.group(1)) for x in LINK.finditer(text)]
            npcs = [l for l in links if l and kind(l) == "npc"]
            items = [l for l in links if l and kind(l) == "item"]
            coords = COORD.search(plain)
            title = BOLD_START.match(text)
            label = npcs[0] if npcs else (strip(title.group(1)) if title else (szone or "here"))
            way = None
            if coords and abs(float(coords.group(1))) > 5 and abs(float(coords.group(2))) > 5:
                way = [label, ", ".join(x for x in coords.groups() if x), "known"]
                if label and label != szone:
                    state["ways"][label.lower()] = way
            elif npcs and npc_loc(npcs[0]):
                way = [npcs[0], npc_loc(npcs[0]), "known"]
            if not way and state.get("pending") and not (title and not npcs):
                nm = npcs[0] if npcs else None
                if not nm:
                    fm = re.search(r"\b(?:Find|Hail|Talk to|Locate)\s+([A-Z][\w'`]+(?:\s+[A-Z][\w'`]+){0,3})", plain)
                    nm = fm.group(1) if fm else label
                way = [nm, state.pop("pending"), "known"]
                state["ways"][nm.lower()] = way
                # first name only too ("Hail Dumu.")
                if " " in nm:
                    state["ways"][nm.split()[-1].lower()] = way
            if not way:
                # an NPC whose spot we already know from this page
                pl = plain.lower()
                for nm, w in state["ways"].items():
                    if len(nm) > 4 and nm in pl:
                        way = w
                        break
                if not way and state.get("last_way") and depth >= 2 and re.match(r"(?i)^(give|hand|find|hail|say|kill|talk|return)\b.*\b(him|her|them|the scout|the npc)?", plain) and re.search(r"(?i)\b(him|her|them)\b", plain):
                    way = state["last_way"]
            if way and way[0] != szone:
                state["last_way"] = way
            k_ = "turnin" if ACT_TURNIN.search(plain) else "collect" if ACT_COLLECT.search(plain) else "talk"
            reward = None
            rm = RECV_LINK.search(text)
            if rm:
                reward = clean_link(rm.group(1))
            if not reward:
                rm = RECV_TEXT.search(plain)
                if rm:
                    reward = rm.group(1).strip()
            item = None
            lm = GET_LINK.search(text)
            if lm:
                item = clean_link(lm.group(1))
            else:
                lm = GET_TEXT.search(plain)
                if lm:
                    item = lm.group(1).strip()
            if item and re.search(r"(?i)\bfaction\b", item):
                item, k_ = None, "talk"  # "Obtain Ally faction with ..." is a requirement, not an item
            if k_ == "collect" and not item and items:
                item = items[-1]
            if k_ == "collect" and not item:
                k_ = "talk"  # "Kill X to spawn Y": an action, not an item to keep
            # "Chilled Tundra Root from Everfrost." under "Forage the following four items:"
            from_zone = None
            fm = FROM_ZONE.match(plain)
            if fm and k_ != "turnin" and (k_ == "talk" or (item or "").lower() == fm.group(1).strip().lower()):
                item, k_, from_zone = fm.group(1).strip(), "collect", fm.group(2).strip()
                szone = from_zone
            if k_ == "turnin" and reward:
                cur["reward"] = re.sub(r"\s*\((?:item|Item)\)$", "", reward)
            if depth >= 2 and plain.endswith(":") and len(plain) < 80 and not item:
                continue  # "Forage the following four items:" introduces the lines below
            st = {"kind": k_, "text": BOLD_NOTE.sub("", plain)[:220], "zone": szone, "way": way,
                  "npc": npcs[0] if npcs and k_ != "collect" else None, "note": ""}
            if item:
                item = re.sub(r"\s*\((?:item|Item)\)$", "", item)
                st["item"] = item
                st["count"] = 1
                cm = re.search(r"(\d+)\s*x\s", plain)
                if cm:
                    st["count"] = int(cm.group(1))
                st["how"] = item_how(item, [szone] if szone else [])
                if from_zone:
                    foraged = bool(re.search(r"(?i)\bforag", cur["body"][-600:]))
                    st["how"] = [{"how": "forage" if foraged else "kill", "zone": from_zone}] + [h for h in st["how"] if h.get("zone") != from_zone]
                if GROUND_TXT.search(plain) and not any(h["how"] == "ground" for h in st["how"]):
                    g = {"how": "ground", "zone": szone}
                    if way:
                        g["way"] = way
                    st["how"].insert(0, g)
            if reward:
                st["reward"] = reward
            cur["steps"].append(st)
        out = []
        for stg in stages:
            body = stg.pop("body")
            if not stg["steps"]:
                continue
            stg["summary"] = strip(body)[:240]
            stg["factions"] = []
            out.append(stg)
        return out

    # NPC page titles long enough to find safely in plain text
    NPC_TITLES = sorted({t for t in lp if kind(t) == "npc" and len(t) >= 8 and " " in t}, key=len, reverse=True)
    NPC_LOWER = {t.lower(): t for t in lp if kind(t) == "npc"}

    quests = []
    for qid, name, cls, kind_q, page in QUESTS:
        p = qpages.get(page)
        if not p:
            print("  missing page:", page, file=sys.stderr)
            continue
        content = p["content"]
        intro, secs = sections(content)
        # quest giver: top table, else first NPC in intro
        giver = None
        m = re.search(r"Quest Giver:\s*'*\s*\n\|\s*(.+)", content)
        if m:
            ls = [clean_link(x.group(1)) for x in LINK.finditer(m.group(1))]
            giver = next((x for x in ls if x), None) or strip(m.group(1))
        if not giver:
            giver = next((clean_link(x.group(1)) for x in LINK.finditer(intro) if kind(clean_link(x.group(1)) or "") == "npc"), None)
        # rewards list
        rewards = []
        for lvl, hname, body in secs:
            if re.match(r"^rewards?$", hname, re.I):
                # rewards the wiki greys out as not in the game ("NOT Classic - Gates of Discord") don't count
                body = "\n".join(l for l in body.split("\n") if "grayout" not in l and "NOT Classic" not in l)
                for x in list(TRANS.finditer(body)) + list(LINK.finditer(body)):
                    t = clean_link(x.group(1))
                    if t and kind(t) == "item" and t not in rewards:
                        rewards.append(t)
        # stage sections: every non-skipped heading is a stage, except helper sections
        # ("Checklist", "Walkthrough", ...) which are folded into the stage above them
        # "Pebbles checklist" and other item lists under a stage belong to that stage
        container = re.compile(r"^(walkthrough|checklist|details|quest|the quest|steps|quest details|summary|[\w' ]+ (?:checklist|list))$", re.I)
        stage_secs = []
        for lvl, hname, body in secs:
            if SKIP_HEAD.match(hname):
                continue
            # "drops by zone" reference sections are not stages
            if kind_q != "epic" and kind(clean_link(hname) or "") == "zone":
                continue
            if container.match(hname) and stage_secs and lvl > secs[0][0]:
                n, b = stage_secs[-1]
                stage_secs[-1] = (n, b + "\n" + body)
                continue
            stage_secs.append((hname, body))
        # "Complete [[Visceral Dagger]] quest line": fold the linked sub-quest's walkthrough into the stage
        expanded = []
        for hname, body in stage_secs:
            extra = ""
            for x in LINK.finditer(body):
                sub = clean_link(x.group(1))
                if not sub or sub == page or kind(sub) != "quest" or sub not in lp:
                    continue
                if sub in OWN_PAGES:
                    continue  # tracked as its own quest (rings, Penance, Cursed Wafers...)
                before = body[max(0, x.start() - 60):x.start()].lower().rstrip()
                after = body[x.end():x.end() + 25].lower()
                line_s = body.rfind("\n", 0, x.start()) + 1
                sentence = body[line_s:x.end() + 80].lower()
                if os.environ.get("FOLD_DEBUG"):
                    print(f"  CAND {name} / {hname} <- {sub} :: ...{before[-50:]!r} [[X]] {after!r}", file=sys.stderr)
                as_list = SUB_LIST.match(body[line_s:x.start()]) and SUB_LIST_AFTER.match(after)
                if not (SUB_BEFORE.search(before) or SUB_AFTER.match(after) or as_list) or SUB_NOT.search(sentence):
                    continue
                _, ssecs = sections(lp[sub]["content"])
                sub_body = "\n".join(b for _, n, b in ssecs if not re.match(r"(?i)^rewards?$", n))
                extra += f"\n<!--SUBQUEST-->\n'''{sub}'''\n" + sub_body
                FOLDED.append((name, hname, sub))
            expanded.append((hname, body + extra))
        stage_secs = expanded
        if not stage_secs:
            stage_secs = [("Quest", intro)]
        stages = []
        quest_seen = set()
        for si, (hname, body) in enumerate(stage_secs):
            links = []
            for x in LINK.finditer(body):
                t = clean_link(x.group(1))
                if t:
                    links.append((x.start(), t))
            trans = [(x.start(), clean_link(x.group(1))) for x in TRANS.finditer(body)]
            own_end = body.find("<!--SUBQUEST-->")
            own_end = len(body) if own_end < 0 else own_end
            # the stage's quest giver comes from its own text, not from a folded-in sub-quest
            npcs = [t for p_, t in links if kind(t) == "npc" and p_ < own_end]
            if not npcs:
                # NPC names written as plain text ("Lord Qyzar is standing on the parapet...")
                own_plain = body[:own_end]
                hits = []
                for t in NPC_TITLES:
                    i_ = own_plain.find(t)
                    if i_ >= 0:
                        hits.append((i_, t))
                npcs = [t for _, t in sorted(hits)]
            npcs = npcs or [t for _, t in links if kind(t) == "npc"]
            st_giver = None
            # strongest clues, from the stage's own text: "You say, 'Hail, Lord Gikzic'" then "turn in ... to [[NPC]]"
            own_txt = body[:own_end]
            for pat in (HAIL_RE, SPEAKER_RE, TURNIN_TO_RE):
                hm = pat.search(own_txt)
                if hm:
                    cand = clean_link(hm.group(1)) or hm.group(1)
                    cand = cand.strip(" ,.'\"")
                    real = NPC_LOWER.get(cand.lower())
                    if pat is SPEAKER_RE and not real:
                        # a known NPC spelled slightly differently ("Heirophant Oxyn"), else a proper name only
                        close = difflib.get_close_matches(cand.lower(), list(NPC_LOWER), n=1, cutoff=0.88)
                        if close:
                            real = NPC_LOWER[close[0]]
                        elif not all(w[:1].isupper() or w in ("of", "the", "de", "von") for w in cand.split()) or len(cand.split()) > 4:
                            continue
                    if real or (len(cand) > 3 and cand[0].isupper()):
                        st_giver = real or cand
                        break
            for t in ([] if st_giver else npcs):
                z = npc_zone(t) or ""
                if npc_loc(t) and ("Cabilis" in z or kind_q == "epic" or t == giver):
                    st_giver = t
                    break
            st_giver = st_giver or (npcs[0] if npcs and kind_q != "epic" else None) or giver
            # reward for this stage
            reward = None
            # stage named after its reward, e.g. "Militia's Pike (#1)"
            hn = re.sub(r"\s*\(.*?\)\s*", " ", hname).strip().lower()
            for r in rewards:
                if r.lower() in hname.lower() or (hn and hn in r.lower()):
                    reward = r
                    break
            # "(Bronze)" in the heading -> the reward with that word, e.g. Shackle of Bronze
            pm = re.search(r"\(([A-Za-z]+)\)", hname)
            if not reward and pm:
                w = pm.group(1).lower()
                cands = [r for r in rewards if re.search(r"\b" + w + r"\b", r.lower())]
                if cands:
                    reward = cands[0]
            # a heading that is itself an item (armor pieces) is the reward
            if not reward and kind(clean_link(hname) or "") == "item":
                reward = clean_link(hname)
            # armor piece headings ("Dreadscale Gauntlets") name their reward
            if not reward and kind_q == "armor" and re.search(r"(?i)\b(gauntlets|boots|vambraces|bracers?|greaves|mask|helm|breastplate|cloak|leggings|tunic|cap|sleeves|gloves|belt|skullcap|shield)\b", hname) and len(hname.split()) >= 2:
                reward = hname.strip()
            for pos, t in ([] if reward else trans):
                if t and kind(t) == "item":
                    reward = t
            if not reward:
                for pos, t in links:
                    if kind(t) != "item":
                        continue
                    before = body[max(0, pos - 80):pos].lower()
                    if re.search(r"reward|receive|for your|you get|you will get|gives you|hand you|become|in return", before):
                        reward = t
            if not reward and len(rewards) == len(stage_secs):
                reward = rewards[si]
            if not reward:
                for r in rewards:
                    if any(t == r for _, t in links):
                        reward = r
            # collect items
            steps = []
            seen = set()
            if st_giver:
                loc = npc_loc(st_giver)
                steps.append({"kind": "talk", "text": f"Talk to {st_giver}", "npc": st_giver,
                              "zone": npc_zone(st_giver), "way": [st_giver, loc, "known"] if loc else None})
            for pos, t in links:
                before_txt = body[max(0, pos - 40):pos]
                dropped_here = bool(re.search(r"(?i)\b(drops?|loot(?:s|ed)?|receive|obtain|get|find)\s+(?:an?\s+|the\s+|\d+x?\s+)?$", before_txt))
                ls0 = body.rfind("\n", 0, pos) + 1
                le0 = body.find("\n", pos)
                line0 = body[ls0:le0 if le0 > 0 else len(body)]
                # "* [[Radiant Meteorite]] (foraged in [[Burning Woods]])" - a list of items to get
                bullet_item = kind(t) in (None, "item") and re.match(r"^\s*[*:#]+\s*'*$", body[ls0:pos]) and LINE_HOW.search(line0)
                is_item = kind(t) == "item" or (kind(t) is None and dropped_here) or bool(bullet_item)
                if not is_item or t == reward or t in seen or (kind_q == "epic" and t in quest_seen):
                    continue
                seen.add(t)
                quest_seen.add(t)
                before = strip(body[max(0, pos - 40):pos]).lower().split()
                count = 1
                if before and before[-1] in NUMWORD:
                    count = NUMWORD[before[-1]]
                drops = item_drops(t)
                mentioned_zones = [z for _, z in links if kind(z) == "zone"]
                zone, mobs = None, []
                for z, ms in drops:
                    if z in mentioned_zones:
                        zone, mobs = z, ms
                        break
                if not zone and drops:
                    # prefer Kunark zones for Iksar class quests
                    kd = [d for d in drops if zones.get(d[0], {}).get("kunark")] if kind_q != "epic" else []
                    zone, mobs = (kd or drops)[0]
                if not zone and dropped_here:
                    # the last zone the walkthrough mentioned before this item
                    prev = [z for p_, z in links if p_ < pos and kind(z) == "zone"]
                    if prev:
                        zone = prev[-1]
                way = None
                for mob in mobs[:4]:
                    loc = npc_loc(mob)
                    if loc:
                        way = [mob, loc, "known"]
                        break
                if not way:
                    # coordinates written near the item in the quest text = guess
                    # only look in the same bullet / line as the item
                    ls = body.rfind("\n", 0, pos) + 1
                    le = body.find("\n", pos)
                    le = len(body) if le < 0 else le
                    cm = COORD.search(body[pos:min(le, pos + 400)])
                    if dropped_here:
                        # "...spawns at +205, -610, -190. He drops a [[Sharp Metal Shard]]": coordinates come first
                        back = list(COORD.finditer(body[max(ls, pos - 300):pos]))
                        cm = back[-1] if back else None
                    if cm and abs(float(cm.group(1))) > 9 and abs(float(cm.group(2))) > 9:
                        way = [mobs[0] if mobs else t, ", ".join(x for x in cm.groups() if x), "guess"]
                src = ", ".join(mobs[:3]) if mobs else ""
                note = (f"{src} in {zone}" if src and zone else (zone or "source not listed on the wiki"))
                game_name = re.sub(r"\s*\((?:item|Item|quest item|Quest Item)\)$", "", t)
                how = item_how(t, mentioned_zones)
                ls_ = body.rfind("\n", 0, pos) + 1
                le_ = body.find("\n", pos)
                line_txt = body[ls_:le_ if le_ > 0 else len(body)]
                if GROUND_TXT.search(line_txt) and not any(h["how"] == "ground" for h in how):
                    how.insert(0, {"how": "ground", "zone": zone_of_text_g(line_txt) or zone or (how[0].get("zone") if how else None)})
                for h in how:
                    if h["how"] == "ground" and not h.get("zone"):
                        h["zone"] = zone_of_text_g(line_txt) or zone
                # the bullet itself says where: "foraged in [[Zone]]", "dropped by [[mob]] in [[Zone]]"
                if bullet_item or LINE_HOW.search(line_txt):
                    lh = line_hows(line_txt)
                    if lh:
                        how = lh + [h for h in how if not any(h.get("how") == x["how"] and h.get("zone") == x.get("zone") for x in lh)]
                        zone = lh[0].get("zone") or zone
                        if note == "source not listed on the wiki" and zone:
                            note = zone
                # "combine them in the forge to create [[The Visceral Dagger]]": made here, in a special container
                if not any(h.get("how") == "craft" for h in how):
                    cr = combine_how(body, pos, [z for p_, z in links if p_ < pos and kind(z) == "zone"])
                    if cr:
                        how.insert(0, cr)
                        zone = zone or cr.get("zone")
                        if note == "source not listed on the wiki":
                            note = cr["detail"]
                if not zone:
                    zone = next((h["zone"] for h in how if h.get("zone")), None)
                if not zone:
                    zone = next((h["zone"] for h in how if h.get("zone")), None)
                    if zone and note == "source not listed on the wiki":
                        note = zone
                if not way:
                    way = next((h["way"] for h in how if h.get("way") and h.get("zone") == zone), None)
                steps.append({"kind": "collect", "text": game_name + (f" ×{count}" if count > 1 else ""), "item": game_name,
                              "count": count, "zone": zone, "note": note, "way": way, "how": how})
            # things you combine come after what goes into them
            first_c = next((i for i, x in enumerate(steps) if x["kind"] == "collect"), None)
            if first_c is not None:
                coll = steps[first_c:]
                made = [x for x in coll if any(h.get("how") == "craft" for h in x.get("how", [])) or re.search(r"(?i)^(full|filled)\b|\bfilled\b", x["text"])]
                steps = steps[:first_c] + [x for x in coll if x not in made] + made
            if reward:
                reward = re.sub(r"\s*\((?:item|Item)\)$", "", reward)
            if st_giver and (reward or len(steps) > 1):
                steps.append({"kind": "turnin", "text": f"Hand in to {st_giver}" + (f" → {reward}" if reward else ""),
                              "npc": st_giver, "zone": npc_zone(st_giver), "reward": reward,
                              "way": None})
            # summary text: first sentence of the stage
            summary = strip(re.sub(r"(?m)^[:;].*$", "", body))[:240]
            freqs = [{"faction": f, "con": c, "high": h, "text": t} for f, c, h, t in faction_reqs(body, cls, kind_q)]
            stages.append({"name": hname, "giver": st_giver, "reward": reward, "summary": summary, "steps": steps, "factions": freqs})
        overview = re.compile(r"^(checklist|walkthrough|summary|details|quest details|overview)$", re.I)

        def tidy(ss):
            # drop empty stages, and overview sections when the page has real numbered stages
            ss = [s for s in ss if s["steps"]]
            if sum(1 for s in ss if not overview.match(s["name"])) >= 2:
                ss = [s for s in ss if not overview.match(s["name"])]
            return ss
        # compare what each version would really show (the prose version can lose its "Checklist" section)
        stages = tidy(stages)
        # EQL epic pages are checklists: read those directly when that gives more steps
        if kind_q in ("epic", "ring") and "{{CheckboxList}}" in content:
            cl = tidy(checklist_stages(content))
            for stg in cl:
                stg["factions"] = [{"faction": f, "con": c, "high": h, "text": t}
                                   for f, c, h, t in faction_reqs(stg["summary"] + "\n" + "\n".join(x["text"] for x in stg["steps"]), cls, kind_q)]
            n_cl, n_ln = sum(len(x["steps"]) for x in cl), sum(len(x["steps"]) for x in stages)
            if (kind_q == "ring" and n_cl >= 0.65 * n_ln) or n_cl > n_ln:
                stages = cl
        stages = tidy(stages)
        lm = re.search(r"(?:Minimum|Recommended) Level:\s*'*\s*\n\|\s*(\d+)", content)
        min_level = int(lm.group(1)) if lm else (None if kind_q == "epic" else 1)  # epics: worked out per step in the app
        quests.append({"id": qid, "name": name, "class": cls, "kind": kind_q, "min_level": min_level,
                       "url": "https://eqlwiki.com/" + urllib.parse.quote(page.replace(" ", "_")),
                       "giver": giver, "rewards": rewards, "stages": stages})
        n = sum(len(s["steps"]) for s in stages)
        print(f"  {name}: {len(stages)} stages, {n} steps", file=sys.stderr)
    # merge zone spellings ("Warslik's Woods" / "Warsliks Woods" / "Warsliks Wood")
    def zkey(z):
        k = re.sub(r"[^a-z]", "", z.lower())
        k = re.sub(r"^the", "", k)
        return k[:-1] if k.endswith("s") else k
    names = {}
    for q in quests:
        for st in q["stages"]:
            for x in st["steps"]:
                if x.get("zone"):
                    names.setdefault(zkey(x["zone"]), []).append(x["zone"])
    canon = {}
    for k, vs in names.items():
        withlvl = [v for v in set(vs) if zones.get(v, {}).get("min") is not None]
        best = max(withlvl or set(vs), key=lambda v: (vs.count(v), len(v)))
        for v in set(vs):
            canon[v] = best
    for q in quests:
        for st in q["stages"]:
            for x in st["steps"]:
                if x.get("zone"):
                    x["zone"] = canon.get(x["zone"], x["zone"])
                    if x.get("note"):
                        x["note"] = x["note"].replace(" in " + (x["note"].split(" in ")[-1]), " in " + x["zone"]) if " in " in x["note"] else x["note"]
    for q in quests:
        for st in q["stages"]:
            for x in st["steps"]:
                if x.get("zone"):
                    z = x["zone"].replace("[[", "").replace("]]", "")
                    x["zone"] = z.split("|")[-1].strip() if "|" in z else z.strip()
    # eqlwiki's Monk Shackle page stops at Steel (#6). The last two parts - Shackle of Tynnonium (#7)
    # and the Whistling Fists - come from the user's "EQL Quest Drop Checklist" (eqlwiki + Allakhazam).
    monk_extra_stages(quests, item_how, lp)
    rewarded = {}
    for q in quests:
        for st in q["stages"]:
            if st.get("reward"):
                rewarded.setdefault(st["reward"].lower(), f"reward for {st['name']} ({q['name']})")
    for q in quests:
        for st in q["stages"]:
            for x in st["steps"]:
                for h in x.get("how", []):
                    if h.get("zone"):
                        h["zone"] = canon.get(h["zone"], h["zone"])
                r = rewarded.get((x.get("item") or "").lower())
                if r and x["kind"] == "collect":
                    x.setdefault("how", []).insert(0, {"how": "quest", "detail": r})
    apply_fixes(quests)
    json.dump({"zones": zones, "quests": quests}, open(OUT, "w"), indent=0, ensure_ascii=False)
    for qn, st, sub in FOLDED:
        print(f"  folded sub-quest: {qn} / {st} <- {sub}", file=sys.stderr)
    print("wrote", OUT, file=sys.stderr)


main()
