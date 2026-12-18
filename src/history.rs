//! Permanent loot history: every item you loot, how often, when, on which
//! character, and the quests it's for - so repeat drops need no lookup at all.

use eql_quest_finder::{base_name, LookupResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    pub item: String,
    pub times: u32,
    pub first_seen: i64,
    pub last_seen: i64,
    pub characters: Vec<String>,
    /// when the quest info was last fetched from the wiki
    pub checked: i64,
    /// how many you've sold to merchants
    #[serde(default)]
    pub sold: u32,
    pub result: LookupResult,
}

impl Entry {
    pub fn is_quest(&self) -> bool {
        self.result.is_questy() && !self.result.reward_only()
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct History {
    /// canonical item name (lowercase) -> entry
    pub entries: BTreeMap<String, Entry>,
    /// looted spelling (lowercase, e.g. "bone chip") -> canonical key
    pub aliases: BTreeMap<String, String>,
    /// entries checked before this time are re-looked-up on their next drop
    pub refresh_before: i64,
    #[serde(skip)]
    path: Option<PathBuf>,
}

pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl History {
    pub fn load(path: PathBuf) -> Self {
        let mut h: History = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        h.path = Some(path);
        h
    }

    pub fn save(&self) {
        if let (Some(p), Ok(json)) = (&self.path, serde_json::to_string(self)) {
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, p);
            }
        }
    }

    fn key_for(&self, name: &str) -> Option<String> {
        let l = base_name(name).to_lowercase();
        if self.entries.contains_key(&l) {
            return Some(l);
        }
        self.aliases.get(&l).cloned()
    }

    /// Stored answer for a looted name, if we have one that's still current.
    pub fn known(&self, raw: &str) -> Option<LookupResult> {
        let k = self.key_for(raw)?;
        let e = self.entries.get(&k)?;
        (e.checked >= self.refresh_before).then(|| e.result.clone())
    }

    /// Record a drop. `fresh` = the result was just fetched (not from history).
    pub fn record(&mut self, raw: &str, character: &str, res: &LookupResult, fresh: bool) -> Entry {
        let now = now_secs();
        let base = base_name(raw);
        let key = if res.item.is_empty() { base.to_lowercase() } else { res.item.to_lowercase() };
        let e = self.entries.entry(key.clone()).or_insert_with(|| Entry {
            item: if res.item.is_empty() { base.clone() } else { res.item.clone() },
            times: 0,
            first_seen: now,
            last_seen: now,
            characters: Vec::new(),
            checked: now,
            sold: 0,
            result: res.clone(),
        });
        e.times += 1;
        e.last_seen = now;
        if fresh {
            e.result = res.clone();
            e.checked = now;
        }
        let ch = character.trim();
        if !ch.is_empty() && !e.characters.iter().any(|c| c.eq_ignore_ascii_case(ch)) {
            e.characters.push(ch.to_string());
        }
        let out = e.clone();
        let raw_l = base.to_lowercase();
        if raw_l != key {
            self.aliases.insert(raw_l, key);
        }
        out
    }

    /// Record a sale (doesn't count as a drop).
    pub fn record_sale(&mut self, raw: &str, res: &LookupResult, qty: u32) {
        let base = base_name(raw);
        let key = if res.item.is_empty() { base.to_lowercase() } else { res.item.to_lowercase() };
        let now = now_secs();
        let e = self.entries.entry(key).or_insert_with(|| Entry {
            item: if res.item.is_empty() { base.clone() } else { res.item.clone() },
            times: 0,
            first_seen: now,
            last_seen: now,
            characters: Vec::new(),
            checked: now,
            sold: 0,
            result: res.clone(),
        });
        e.sold += qty.max(1);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.aliases.clear();
    }
}

/// "2026-12-13 18:31" in local time.
pub fn fmt_local(secs: i64, offset: i64) -> String {
    let t = secs + offset;
    let days = t.div_euclid(86_400);
    let sod = t.rem_euclid(86_400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", sod / 3600, (sod / 60) % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn date_format() {
        assert_eq!(fmt_local(1_765_679_460, 0), "2025-12-14 02:31");
        assert_eq!(fmt_local(0, 0), "1970-01-01 00:00");
    }
    #[test]
    fn record_and_alias() {
        let mut h = History::default();
        let r = LookupResult { item: "Bone Chips".into(), quest_item: true, ..Default::default() };
        let e = h.record("Bone Chip", "Bob", &r, true);
        assert_eq!(e.times, 1);
        assert!(h.known("bone chip").is_some());
        let e = h.record("Bone Chips", "Sue", &r, false);
        assert_eq!(e.times, 2);
        assert_eq!(e.characters, vec!["Bob", "Sue"]);
        h.refresh_before = now_secs() + 10;
        assert!(h.known("Bone Chips").is_none());
    }
}
