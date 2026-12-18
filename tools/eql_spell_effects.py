"""Build src/data/eql_spell_effects.json from Amerzel's eql-info (MIT, https://github.com/amerzel/eql-info):
its docs/data/spells.json is the EverQuest Legends client spell file (spells_us.txt) parsed and verified.
Only what the stacking rules need is kept. Usage: python3 tools/eql_spell_effects.py <path to eql-info>"""
import json, sys, os
root = sys.argv[1] if len(sys.argv) > 1 else "/tmp/eqlinfo"
src = json.load(open(os.path.join(root, "docs/data/spells.json")))
out = []
for s in src["spells"]:
    eff = [[e["slot"], e["effect_id"], e["base_value"], e["limit_value"], e["formula"], e["max_value"], e.get("effect_name", "")] for e in s.get("effects", [])]
    out.append({
        "id": s["id"], "n": s["name"], "g": s.get("good_effect", 0), "d": s.get("buff_duration", 0), "f": s.get("buff_duration_formula", 0),
        "t": s.get("target_type", 0), "bard": 1 if (s.get("classes") or [255] * 16)[7] < 255 and not s.get("is_discipline") else 0,
        "u": 1 if s.get("unstackable_dot") else 0, "p": 1 if any(x < 255 for x in (s.get("classes") or [])) else 0, "cl": s.get("classes") or [255] * 16, "c": s.get("category", "") or "", "k": s.get("effect_description", "") or "", "e": eff,
    })
json.dump({"source": "Amerzel/eql-info (MIT) - EverQuest Legends client spells_us.txt", "spells": out}, open("src/data/eql_spell_effects.json", "w"), separators=(",", ":"))
print(len(out), "spells", os.path.getsize("src/data/eql_spell_effects.json"), "bytes")
