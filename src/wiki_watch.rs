//! Keep quest data current: ask the EQL wiki what changed since the last check, and rebuild
//! when any page the quests use (quest pages, NPCs, items, mobs, zones) was edited or created.

use super::*;
use eql_quest_finder::Fetch;
use std::collections::HashSet;

/// When the built-in quest data was made (unix secs) - the first check looks back to here.
pub const BUILT_AT: i64 = 1798658667; // built-in data made (unix seconds)

const API: &str = "https://eqlwiki.com/api.php?";
/// The wiki is run by volunteers: ask it by ourselves only once a day, however often the app is started.
const DAY: i64 = 86400;

/// Has it been a day? (Also when the PC's clock was set back.)
pub fn due(asked: i64, now: i64) -> bool {
    !(asked..asked + DAY).contains(&now)
}

/// The "last asked" time after a failed check: it's tried again in an hour.
pub fn retry_soon(now: i64) -> i64 {
    now - DAY + 3600
}

/// Seconds until the next automatic check.
pub fn next_in(asked: i64, now: i64) -> i64 {
    if due(asked, now) { 0 } else { asked + DAY - now }
}

fn tkey(t: &str) -> String {
    t.replace('_', " ").trim().to_lowercase().replace('`', "'")
}

/// Unix seconds -> "2026-12-14T16:00:00Z"
pub fn iso(secs: i64) -> String {
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Every wiki page title the quest data depends on.
pub fn watched_titles(d: &quests::Data) -> HashSet<String> {
    let mut t: HashSet<String> = HashSet::new();
    for (_, _, _, _, page) in updater::quest_list() {
        t.insert(tkey(&page));
    }
    for q in &d.quests {
        t.insert(tkey(&sourcing::quest_page(q)));
        for s in &q.stages {
            if let Some(r) = &s.reward {
                t.insert(tkey(r));
            }
            for st in &s.steps {
                for n in st.npc.iter().chain(st.item.iter()).chain(st.zone.iter()).chain(st.reward.iter()) {
                    t.insert(tkey(n));
                }
                for x in &st.targets {
                    t.insert(tkey(&x.name));
                }
                for h in &st.how {
                    for n in h.mobs.iter().chain(h.npc.iter()).chain(h.zone.iter()) {
                        t.insert(tkey(n));
                    }
                }
                for (l, u) in &st.links {
                    if u.contains("eqlwiki.com") {
                        if let Some(i) = l.rfind(" (") {
                            t.insert(tkey(&l[..i]));
                        }
                        if let Some(p) = u.rsplit('/').next() {
                            t.insert(tkey(&urlencoding::decode(p).map(|s| s.to_string()).unwrap_or_default()));
                        }
                    }
                }
            }
        }
    }
    // the achievement list (how-to info for the Achievements tab)
    t.insert(tkey(ACH_PAGE));
    t.retain(|x| x.len() > 2);
    t
}

pub const ACH_PAGE: &str = "Category:Achievements";

/// EQProgression (WordPress) pages and posts changed since `since`: (title, link, modified).
/// Only guides that matter here: the EverQuest Legends section, epics, Kunark, our quests' guides.
pub fn eqp_changes(http: &dyn Fetch, since: i64) -> Result<Vec<(String, String, String)>, String> {
    let after = iso(since).trim_end_matches('Z').to_string();
    let ours: HashSet<String> = updater::quest_list().iter().filter_map(|q| sources::eqp_quest(&q.0)).chain(["epic_monk", "epic_rogue"].iter().filter_map(|q| sources::eqp_quest(q))).collect();
    let mut out = Vec::new();
    for kind in ["pages", "posts"] {
        let url = format!("https://www.eqprogression.com/wp-json/wp/v2/{kind}?modified_after={after}&per_page=100&orderby=modified&_fields=link,modified_gmt,title");
        let j: serde_json::Value = serde_json::from_str(&http.get(&url)?).map_err(|e| e.to_string())?;
        for p in j.as_array().into_iter().flatten() {
            let (Some(link), Some(when)) = (p["link"].as_str(), p["modified_gmt"].as_str()) else { continue };
            let title = html_escape::decode_html_entities(p["title"]["rendered"].as_str().unwrap_or("")).to_string();
            let l = format!("{} {}", link.to_lowercase(), title.to_lowercase());
            let relevant = link.contains("/legends/") || ours.contains(link) || l.contains("epic") || l.contains("kunark") || l.contains("legends") || l.contains("achievement") || l.contains("hunter of") || l.contains("illusion") || l.contains(" key");
            if relevant {
                out.push((title, link.to_string(), when.to_string()));
            }
        }
    }
    Ok(out)
}

/// Pages edited or created on the wiki since `since` (unix secs): (title, when).
pub fn changes_since(http: &dyn Fetch, since: i64) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let mut cont = String::new();
    for _ in 0..10 {
        let url = format!(
            "{API}action=query&list=recentchanges&rcend={}&rcnamespace=0%7C14&rctype=edit%7Cnew&rcprop=title%7Ctimestamp&rclimit=500&format=json&formatversion=2{cont}",
            urlencoding::encode(&iso(since))
        );
        let j: serde_json::Value = serde_json::from_str(&http.get(&url)?).map_err(|e| e.to_string())?;
        for c in j["query"]["recentchanges"].as_array().into_iter().flatten() {
            if let (Some(t), Some(ts)) = (c["title"].as_str(), c["timestamp"].as_str()) {
                out.push((t.to_string(), ts.to_string()));
            }
        }
        match j["continue"]["rccontinue"].as_str() {
            Some(c) => cont = format!("&rccontinue={}&continue=-%7C%7C", urlencoding::encode(c)),
            None => break,
        }
    }
    Ok(out)
}

impl App {
    /// Once a day: did the wiki change anything our quests use? Then rebuild in the background.
    pub(crate) fn wiki_tick(&mut self, ctx: &egui::Context) {
        if self.settings.offline || (!self.settings.wiki_auto && !self.wiki_force) || self.wiki_busy || self.qd_busy {
            return;
        }
        if !self.wiki_force {
            // a little after start-up, not in the middle of it
            let from = *self.wiki_next.get_or_insert_with(|| Instant::now() + Duration::from_secs(15));
            if Instant::now() < from || !due(self.settings.wiki_asked, history::now_secs()) {
                return;
            }
        }
        self.settings.wiki_asked = history::now_secs();
        self.save_settings();
        self.wiki_force = false;
        self.wiki_busy = true;
        let since = self.wiki_since();
        let watched = watched_titles(&self.qdata);
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        let eqp_since = if self.settings.eqp_checked > 0 { self.settings.eqp_checked } else { history::now_secs() - 14 * 86400 };
        std::thread::spawn(move || {
            let http = eql_quest_finder::HttpFetch::new();
            let started = history::now_secs();
            let _ = tx.send(Ev::Eqp(eqp_changes(&http, eqp_since - 60).map(|v| (started, v))));
            let res = changes_since(&http, since).map(|all| {
                let mut hits: Vec<String> = Vec::new();
                for (t, _) in all {
                    if watched.contains(&tkey(&t)) && !hits.contains(&t) {
                        hits.push(t);
                    }
                }
                (started, hits)
            });
            let _ = tx.send(Ev::WikiChanges(res));
            ctx.request_repaint();
        });
    }

    /// Look back to the last check, or to when the data we're using was made.
    fn wiki_since(&self) -> i64 {
        let data_time = quests::override_age().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(BUILT_AT);
        self.settings.wiki_checked.max(data_time) - 60
    }

    pub(crate) fn on_wiki_changes(&mut self, ctx: &egui::Context, res: Result<(i64, Vec<String>), String>) {
        self.wiki_busy = false;
        match res {
            // no username yet: nothing was asked, and signing in starts a check
            Err(_) if !wikisign::ready() => {}
            Err(e) => {
                self.settings.wiki_asked = retry_soon(history::now_secs());
                self.save_settings();
                self.status = format!("Couldn't check the EQL wiki for quest changes: {e}");
                self.feed_dim(&format!("Couldn't reach the EQL wiki to check for updates ({e}) - will try again later"));
            }
            Ok((started, mut hits)) => {
                // the achievement list: refresh just that, no quest rebuild needed
                if let Some(i) = hits.iter().position(|h| tkey(h) == tkey(ACH_PAGE)) {
                    hits.remove(i);
                    let (tx, ctx2) = (self.tx.clone(), ctx.clone());
                    std::thread::spawn(move || {
                        let http = eql_quest_finder::HttpFetch::new();
                        let _ = tx.send(Ev::AchHow(achievements::refresh_from_wiki(&http)));
                        ctx2.request_repaint();
                    });
                }
                if hits.is_empty() {
                    self.status = "Quest data is up to date with the EQL wiki.".into();
                    self.settings.wiki_checked = started;
                    self.save_settings();
                    return;
                }
                self.feed_dim(&format!("EQL wiki: {} page(s) your quests use changed - updating: {}", hits.len(), hits.iter().take(6).cloned().collect::<Vec<_>>().join(", ")));
                self.wiki_changed = hits;
                self.wiki_started = started;
                self.start_quest_update(ctx);
            }
        }
    }
}

impl App {
    pub(crate) fn on_eqp(&mut self, res: Result<(i64, Vec<(String, String, String)>), String>) {
        match res {
            Err(e) => self.feed_dim(&format!("Couldn't reach EQProgression to check for updated guides ({e})")),
            Ok((at, list)) => {
                let first = self.settings.eqp_checked == 0;
                let mut new = Vec::new();
                for (t, l, m) in list {
                    if !self.settings.eqp_seen.iter().any(|(_, l2, m2)| l2 == &l && m2 == &m) {
                        self.settings.eqp_seen.retain(|(_, l2, _)| l2 != &l);
                        self.settings.eqp_seen.insert(0, (t.clone(), l, m));
                        new.push(t);
                    }
                }
                self.settings.eqp_seen.truncate(25);
                self.settings.eqp_checked = at;
                self.save_settings();
                if !new.is_empty() && !first {
                    self.feed_dim(&format!("EQProgression updated: {}", new.join(", ")));
                    self.toast(ToastKind::Info, "🐸", "EQProgression guide updated".into(), new.iter().take(4).cloned().collect());
                }
            }
        }
    }

    /// "Sync Now" in the top bar.
    pub(crate) fn sync_quest_data(&mut self) {
        if wikisign::ready() {
            self.check_sources_now();
        } else {
            self.status = format!("Can't sync quest data: {}.", wikisign::NO_NAME);
            self.set_sec = 3;
            self.tab = Tab::Log;
        }
    }

    /// Run the wiki / EQProgression check now.
    pub(crate) fn check_sources_now(&mut self) {
        self.wiki_force = true;
    }
}

#[cfg(test)]
mod live {
    #[test]
    #[ignore]
    fn live_checks() {
        let http = eql_quest_finder::HttpFetch::new();
        let since = crate::history::now_secs() - 30 * 86400;
        let e = super::eqp_changes(&http, since).expect("eqp");
        eprintln!("eqp {}: {:?}", e.len(), e.iter().take(5).collect::<Vec<_>>());
        let w = super::changes_since(&http, since).expect("wiki");
        eprintln!("wiki {} changes, achievements page: {}", w.len(), w.iter().any(|(t, _)| t == super::ACH_PAGE));
        let n = crate::achievements::refresh_from_wiki(&http).expect("ach");
        eprintln!("ach {n}");
        let _ = std::fs::remove_file(crate::achievements::override_path());
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn iso_time() {
        assert_eq!(super::iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(super::iso(1_797_264_000), "2026-12-14T16:00:00Z");
        assert_eq!(super::iso(951_782_400), "2000-02-29T00:00:00Z");
    }
}

#[cfg(test)]
mod daily_tests {
    use super::*;
    #[test]
    fn once_a_day() {
        let t = 1_798_850_000;
        assert!(due(0, t));
        assert!(!due(t, t) && !due(t, t + DAY - 1));
        assert!(due(t, t + DAY));
        assert!(due(t, t - 60), "clock set back");
        // a failed check waits an hour
        assert!(!due(retry_soon(t), t + 3599) && due(retry_soon(t), t + 3600));
        assert_eq!((next_in(t, t + 3600), next_in(0, t)), (DAY - 3600, 0));
    }
}
