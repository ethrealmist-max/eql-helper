//! Weekly tradeskill refresh: asks TAKP for recipes this build doesn't have yet (and the vendors/drops
//! for their new ingredients), and re-reads Almar's classic skill-up routes. Saved next to the program
//! as eql_tradeskills_extra.json and merged in at start-up.

use super::*;
use eql_quest_finder::Fetch;
use regex::Regex;
use serde_json::{json, Value};
use std::sync::OnceLock;

const TAKP: &str = "https://allaclone.takproject.net";
pub const EVERY_SECS: i64 = 7 * 86400;

pub fn extra_path() -> PathBuf {
    app_dir().join("eql_tradeskills_extra.json")
}

fn re(p: &str) -> Regex {
    Regex::new(p).unwrap()
}

fn rx() -> &'static [Regex; 8] {
    static R: OnceLock<[Regex; 8]> = OnceLock::new();
    R.get_or_init(|| {
        [
            re(r"recipe\.php\?id=(\d+)'\s*>([^<]+?) \(\d+\)</a> - [^,]+, trivial at level (\d+)"),
            re(r"item\.php\?id=(\d+)[^>]*>([^<]+)</a>\s*(?:x\s*(\d+))?"),
            re(r"<ul>([^<]+)<br"),
            re(r"zone\.php\?name=(\w+)['\x22]?[^>]*>[^<]+<|npc\.php\?id=\d+['\x22]?[^>]*>([^<]+)</a>\s*(?:\(([^)]*)\))?"),
            re(r"(?m)^\s*(?:\*\*[A-Z ]+\*\*\s*)?(?:\(([^)]*)\)\s*)?(.+?)\s+(\d{1,3})\s*-\s*(\d{1,3})(?:\s*\((\d{1,3})\))?\s*$"),
            re(r"^\s*\(([^)]{3,60})\)\s*$"),
            re(r"(?s)<script.*?</script>|<style.*?</style>"),
            re(r"<[^>]+>"),
        ]
    })
}

fn block<'a>(s: &'a str, title: &str) -> &'a str {
    let Some(i) = s.find(title) else { return "" };
    let j = s[i..].find("</td>").map(|j| i + j).unwrap_or(s.len());
    &s[i..j]
}

fn h3<'a>(s: &'a str, title: &str) -> &'a str {
    let Some(i) = s.find(&format!("<h3>{title}")) else { return "" };
    let j = s[i + 4..].find("<h3>").map(|j| i + 4 + j).unwrap_or(s.len());
    &s[i..j]
}

fn unesc(s: &str) -> String {
    html_escape::decode_html_entities(s.trim()).to_string()
}

/// One recipe page -> recipe JSON (same shape as tradeskills.json).
fn recipe(http: &dyn Fetch, id: u64, name: &str, triv: u32, skill: &str) -> Option<Value> {
    let s = http.get(&format!("{TAKP}/recipe.php?id={id}")).ok()?;
    let r = rx();
    let cont = block(&s, "Containers needed");
    let mut conts: Vec<String> = r[2].captures_iter(cont).map(|c| unesc(&c[1])).collect();
    conts.extend(r[1].captures_iter(cont).map(|c| unesc(&c[2])));
    conts.dedup();
    let succ: Vec<(u64, String, u32)> = r[1].captures_iter(block(&s, "successfull combine")).map(|c| (c[1].parse().unwrap_or(0), unesc(&c[2]), c.get(3).and_then(|m| m.as_str().parse().ok()).unwrap_or(1))).collect();
    let comps: Vec<(u64, String, u32)> = r[1].captures_iter(block(&s, "Components needed")).map(|c| (c[1].parse().unwrap_or(0), unesc(&c[2]), c.get(3).and_then(|m| m.as_str().parse().ok()).unwrap_or(1))).collect();
    let made = succ.iter().find(|x| !comps.iter().any(|c| c.0 == x.0));
    let ings: Vec<Value> = comps.iter().map(|(cid, n, k)| json!({"name": n, "n": k, "id": cid, "returned": succ.iter().any(|x| x.0 == *cid)})).collect();
    Some(json!({"name": name, "skill": skill, "trivial": triv, "takp": id, "container": if conts.is_empty() { Value::Null } else { json!(conts.join(", ")) },
        "ingredients": ings, "yield": made.map(|m| m.2).unwrap_or(1), "makes": made.map(|m| m.1.clone()).unwrap_or_else(|| name.to_string()), "kunark": true}))
}

fn item(http: &dyn Fetch, id: u64) -> Value {
    let Ok(s) = http.get(&format!("{TAKP}/item.php?id={id}")) else { return json!({"vendors": [], "drops": [], "forage": [], "era": "unknown"}) };
    let r = rx();
    let mut vendors: Vec<Value> = Vec::new();
    let mut zone = String::new();
    for c in r[3].captures_iter(h3(&s, "Sold by")) {
        if let Some(z) = c.get(1) {
            zone = z.as_str().to_string();
        } else if !zone.is_empty() {
            vendors.push(json!([unesc(&c[2]), zone, c.get(3).map(|m| m.as_str().trim()).unwrap_or("")]));
        }
    }
    let mut drops: Vec<Value> = Vec::new();
    for c in r[3].captures_iter(h3(&s, "Dropped by")) {
        if let Some(z) = c.get(1) {
            drops.push(json!([z.as_str(), []]));
        } else if let Some(last) = drops.last_mut() {
            if last[1].as_array().map(|a| a.len() < 4).unwrap_or(false) {
                let pct = c.get(3).and_then(|m| m.as_str().split('%').next().and_then(|x| x.trim().parse::<f64>().ok()));
                last[1].as_array_mut().unwrap().push(json!([unesc(&c[2]).trim_start_matches('*'), pct]));
            }
        }
    }
    json!({"vendors": vendors, "drops": drops, "forage": [], "era": "classic"})
}

/// Almar's classic route for a skill (names, ranges, ingredients only).
fn route(http: &dyn Fetch, slug: &str, skill: &str) -> Vec<Value> {
    let Ok(s) = http.get(&format!("https://www.almarsguides.com/eq/tradeskills/{slug}/classic/")) else { return vec![] };
    let r = rx();
    let t = r[6].replace_all(&s, "");
    let t = Regex::new(r"<(br|/p|/h\d|/tr|/li|/div|/td)[^>]*>").unwrap().replace_all(&t, "\n");
    let t = r[7].replace_all(&t, " ");
    let t = html_escape::decode_html_entities(&t).replace('\u{a0}', " ");
    let footer = ["next", "previous", "home", "about", "contact", "privacy policy", "privacy", "terms", "menu", "search", "top", "comments", "share"];
    let mut out: Vec<Value> = Vec::new();
    let mut label = String::new();
    let mut cur: Option<usize> = None;
    for l in t.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()) {
        if let Some(c) = r[5].captures(&l) {
            label = c[1].to_string();
            cur = None;
            continue;
        }
        if l.len() < 90 {
            if let Some(c) = r[4].captures(&l) {
                let name = c[2].trim().to_string();
                let (a, b): (u32, u32) = (c[3].parse().unwrap_or(0), c[4].parse().unwrap_or(0));
                if a == 1 && (name.eq_ignore_ascii_case(skill) || ["smithing", "spell research"].contains(&name.to_lowercase().as_str())) {
                    out.push(json!({"name": "Train at your guildmaster", "from": 1, "to": b, "route": "Start", "ingredients": [], "trainer": true}));
                    cur = None;
                    continue;
                }
                let route = c.get(1).map(|m| m.as_str().to_string()).unwrap_or_else(|| label.clone());
                let mut st = json!({"name": name, "from": a, "to": b, "route": if route.is_empty() { "Route".into() } else { route }, "ingredients": []});
                if let Some(m) = c.get(5) {
                    st["max"] = json!(m.as_str().parse::<u32>().unwrap_or(0));
                }
                out.push(st);
                cur = Some(out.len() - 1);
                label.clear();
                continue;
            }
        }
        if let Some(i) = cur {
            if footer.contains(&l.to_lowercase().as_str()) {
                cur = None;
                continue;
            }
            let ingr_like = l.len() <= 42 && !l.ends_with(['.', '!', '?', ':']) && l.split_whitespace().count() <= 6 && l.chars().next().map(|c| c.is_ascii_uppercase() || c.is_ascii_digit()).unwrap_or(false);
            if ingr_like {
                let a = out[i]["ingredients"].as_array_mut().unwrap();
                if !a.iter().any(|x| x == &json!(l)) && a.len() < 9 {
                    a.push(json!(l));
                }
            }
        }
    }
    out
}

/// The whole refresh (runs on a background thread). Returns (new recipes, message).
pub fn refresh(known: &std::collections::HashSet<u64>, progress: &dyn Fn(String)) -> Result<(usize, Value), String> {
    let http = eql_quest_finder::HttpFetch::new();
    let r = rx();
    let skills: [(&str, u32, &str); 11] = [
        ("Alchemy", 59, "alchemy"),
        ("Baking", 60, "baking"),
        ("Blacksmithing", 63, "smithing"),
        ("Brewing", 65, "brewing"),
        ("Fletching", 64, "fletching"),
        ("Jewelcrafting", 68, "jewelcrafting"),
        ("Make Poison", 56, "poisonmaking"),
        ("Pottery", 69, "pottery"),
        ("Research", 58, "research"),
        ("Tailoring", 61, "tailoring"),
        ("Tinkering", 57, "tinkering"),
    ];
    let mut recipes: Vec<Value> = Vec::new();
    let mut items = serde_json::Map::new();
    let mut routes = serde_json::Map::new();
    for (sk, sid, slug) in skills {
        progress(format!("Tradeskills: checking {sk}..."));
        let mut found: Vec<(u64, String, u32)> = Vec::new();
        let mut stack: Vec<(u32, u32)> = (0..30).rev().map(|i| (i * 10, i * 10 + 9)).collect();
        while let Some((lo, hi)) = stack.pop() {
            let Ok(s) = http.get(&format!("{TAKP}/recipes.php?iname=&iskill={sid}&minskill={lo}&maxskill={hi}&isearch=Search")) else { continue };
            if s.contains("query limit") && hi > lo {
                let mid = (lo + hi) / 2;
                stack.push((mid + 1, hi));
                stack.push((lo, mid));
                continue;
            }
            for c in r[0].captures_iter(&s) {
                found.push((c[1].parse().unwrap_or(0), unesc(&c[2]), c[3].parse().unwrap_or(0)));
            }
        }
        for (id, name, triv) in found.into_iter().filter(|f| !known.contains(&f.0)).take(150) {
            if let Some(rec) = recipe(&http, id, &name, triv, sk) {
                for i in rec["ingredients"].as_array().into_iter().flatten() {
                    let n = i["name"].as_str().unwrap_or("").to_string();
                    if !n.is_empty() && !tradeskills::data().items.contains_key(&n) && !items.contains_key(&n) {
                        items.insert(n, item(&http, i["id"].as_u64().unwrap_or(0)));
                    }
                }
                recipes.push(rec);
            }
        }
        let rt = route(&http, slug, sk);
        if !rt.is_empty() {
            routes.insert(sk.to_string(), json!(rt));
        }
    }
    let n = recipes.len();
    Ok((n, json!({"checked": history::now_secs(), "recipes": recipes, "items": items, "routes": routes})))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn live() {
        let http = eql_quest_finder::HttpFetch::new();
        let r = super::recipe(&http, 1527, "Batwing Pie", 142, "Baking").unwrap();
        println!("{r}");
        assert_eq!(r["yield"], 4);
        let rt = super::route(&http, "baking", "Baking");
        println!("{} steps: {}", rt.len(), rt.iter().map(|x| x["name"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join(", "));
        assert!(rt.len() > 8);
        let it = super::item(&http, 13427);
        println!("{it}");
        assert!(!it["vendors"].as_array().unwrap().is_empty());
    }
}
