//! What changed in the quest data on each update: quests added, removed or edited (steps,
//! stages, rewards). Kept in eql_quest_changes.json next to the program (newest 30 updates).

use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Update {
    pub t: i64,
    pub lines: Vec<String>,
}

pub fn path() -> std::path::PathBuf {
    crate::app_dir().join("eql_quest_changes.json")
}

pub fn load() -> Vec<Update> {
    std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn record(lines: Vec<String>) {
    let mut all = load();
    all.insert(0, Update { t: crate::history::now_secs(), lines });
    all.truncate(30);
    if let Ok(t) = serde_json::to_string_pretty(&all) {
        let _ = std::fs::write(path(), t);
    }
}

/// The quest data the app is using now, as JSON.
pub fn current() -> Value {
    let newer = std::fs::metadata(crate::quests::override_path())
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64 >= crate::wiki_watch::BUILT_AT)
        .unwrap_or(false);
    if newer {
        if let Some(v) = std::fs::read_to_string(crate::quests::override_path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
            if v["quests"].as_array().map(|a| a.len() >= 10).unwrap_or(false) {
                return v;
            }
        }
    }
    serde_json::from_str(crate::quests::BUILTIN).unwrap_or(Value::Null)
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}

/// A step as the reader sees it (extras such as spawn points or item IDs don't count).
fn step_key(st: &Value) -> String {
    format!("{}|{}|{}", s(&st["text"]), s(&st["item"]), s(&st["npc"]))
}

fn rewards(q: &Value) -> Vec<String> {
    let mut r: Vec<String> = q["rewards"].as_array().into_iter().flatten().map(|x| if x.is_string() { s(x) } else { s(&x["name"]) }).collect();
    r.sort();
    r
}

/// One line per changed quest, plus a summary line first.
pub fn diff(old: &Value, new: &Value) -> Vec<String> {
    let index = |v: &Value| -> HashMap<String, Value> { v["quests"].as_array().into_iter().flatten().filter_map(|q| Some((q["id"].as_str()?.to_string(), q.clone()))).collect() };
    let (a, b) = (index(old), index(new));
    let name = |q: &Value| s(&q["name"]);
    let mut added: Vec<String> = b.iter().filter(|(k, _)| !a.contains_key(*k)).map(|(_, q)| format!("+ New: {}", name(q))).collect();
    let mut removed: Vec<String> = a.iter().filter(|(k, _)| !b.contains_key(*k)).map(|(_, q)| format!("- Gone: {}", name(q))).collect();
    let mut changed = Vec::new();
    for (k, nq) in &b {
        let Some(oq) = a.get(k) else { continue };
        let mut what = Vec::new();
        let stages = |q: &Value| -> Vec<(String, Vec<String>)> { q["stages"].as_array().into_iter().flatten().map(|st| (s(&st["name"]), st["steps"].as_array().into_iter().flatten().map(step_key).collect())).collect() };
        let (os, ns) = (stages(oq), stages(nq));
        let on: HashSet<&String> = os.iter().map(|x| &x.0).collect();
        let nn: HashSet<&String> = ns.iter().map(|x| &x.0).collect();
        let st_add = nn.difference(&on).count();
        let st_del = on.difference(&nn).count();
        if st_add > 0 {
            what.push(format!("{st_add} new stage(s)"));
        }
        if st_del > 0 {
            what.push(format!("{st_del} stage(s) removed"));
        }
        let osteps: HashSet<String> = os.iter().flat_map(|x| x.1.clone()).collect();
        let nsteps: HashSet<String> = ns.iter().flat_map(|x| x.1.clone()).collect();
        let (plus, minus) = (nsteps.difference(&osteps).count(), osteps.difference(&nsteps).count());
        let edited = plus.min(minus);
        if edited > 0 {
            what.push(format!("{edited} step(s) reworded"));
        }
        if plus > edited {
            what.push(format!("{} step(s) added", plus - edited));
        }
        if minus > edited {
            what.push(format!("{} step(s) removed", minus - edited));
        }
        if rewards(oq) != rewards(nq) {
            what.push("rewards changed".into());
        }
        if name(oq) != name(nq) {
            what.push(format!("renamed from {}", name(oq)));
        }
        if !what.is_empty() {
            changed.push(format!("~ {}: {}", name(nq), what.join(", ")));
        }
    }
    added.sort();
    removed.sort();
    changed.sort();
    let mut out = vec![if added.is_empty() && removed.is_empty() && changed.is_empty() {
        "No quest changes - everything was already up to date.".to_string()
    } else {
        format!("{} new, {} changed, {} removed", added.len(), changed.len(), removed.len())
    }];
    out.extend(added);
    out.extend(changed);
    out.extend(removed);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn finds_changes() {
        let old = json!({"quests":[{"id":"a","name":"A","stages":[{"name":"S","steps":[{"text":"x"},{"text":"y"}]}]},{"id":"b","name":"B","stages":[]}]});
        let new = json!({"quests":[{"id":"a","name":"A","stages":[{"name":"S","steps":[{"text":"x"},{"text":"y2"},{"text":"z"}]}],"rewards":["Sword"]},{"id":"c","name":"C","stages":[]}]});
        let d = diff(&old, &new);
        assert_eq!(d[0], "1 new, 1 changed, 1 removed");
        assert!(d.contains(&"+ New: C".to_string()));
        assert!(d.contains(&"- Gone: B".to_string()));
        assert!(d.iter().any(|l| l == "~ A: 1 step(s) reworded, 1 step(s) added, rewards changed"), "{d:?}");
        assert_eq!(diff(&old, &old)[0], "No quest changes - everything was already up to date.");
    }
}
