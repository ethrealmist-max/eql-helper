//! "Search the EQL Wiki" in the Ctrl+K window: asks the wiki for matching pages and lists them.
//! The browser only ever opens when something is clicked.
//! It only asks when you press Enter (never while you type), and remembers the answers until the app closes.

use super::*;
use eql_quest_finder::Fetch;

const SITE: &str = "https://eqlwiki.com/";
const MOST: usize = 25;

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub title: String,
    /// the page has exactly the name that was typed
    pub exact: bool,
    /// the other name that leads here
    pub aka: Option<String>,
}

#[derive(Default)]
pub struct WikiFind {
    /// the Ctrl+K window is on its wiki side
    pub on: bool,
    /// search as soon as the window shows (picked from the app side)
    pub start: bool,
    /// being looked up right now
    pub busy: Option<String>,
    /// the search the list below belongs to
    pub asked: String,
    pub error: Option<String>,
    pub found: HashMap<String, Vec<Page>>,
}

/// A page's address.
pub fn page_url(title: &str) -> String {
    let t = urlencoding::encode(&title.replace(' ', "_")).replace("%2F", "/").replace("%3A", ":").replace("%28", "(").replace("%29", ")").replace("%2C", ",");
    format!("{SITE}{t}")
}

/// The wiki's own search page.
pub fn browser_search(q: &str) -> String {
    format!("{SITE}index.php?title=Special:Search&fulltext=1&search={}", urlencoding::encode(q.trim()))
}

fn key(s: &str) -> String {
    s.replace('_', " ").replace(['`', '\u{2019}'], "'").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// "whistling fists" the ways a page could be titled (page names care about capitals).
fn spellings(q: &str) -> Vec<String> {
    let q: String = q.chars().map(|c| if "[]{}|<>#".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let words: Vec<&str> = q.split_whitespace().collect();
    let cap = |w: &str| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    };
    let small = ["a", "an", "and", "at", "by", "for", "from", "in", "of", "on", "the", "to", "with"];
    let mut out: Vec<String> = Vec::new();
    for t in [
        words.join(" "),
        words.iter().enumerate().map(|(i, w)| if i > 0 && small.contains(&w.to_lowercase().as_str()) { w.to_lowercase() } else { cap(w) }).collect::<Vec<_>>().join(" "),
        words.iter().map(|w| cap(w)).collect::<Vec<_>>().join(" "),
    ] {
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// "Epic Quests" -> "Epic* Quest*", so "Monk Epic Quest" is found too.
fn loose(q: &str) -> String {
    let words: Vec<String> = q
        .replace(['\'', '`', '\u{2019}'], " ")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 1)
        .map(|w| {
            let w = if w.len() > 3 && !w.ends_with("ss") { w.strip_suffix('s').unwrap_or(w) } else { w };
            format!("{w}*")
        })
        .collect();
    if words.is_empty() { q.trim().to_string() } else { words.join(" ") }
}

/// `rest` = the encoded search text, then anything else for the address.
fn ask(http: &dyn Fetch, lists: &str, what: &str, rest: &str) -> Result<serde_json::Value, String> {
    let url = format!("{}?action=query&list={lists}&srwhat={what}&srnamespace=0&srlimit={MOST}&srprop=&format=json&formatversion=2&srsearch={rest}", lookups::WIKI_API);
    let j: serde_json::Value = serde_json::from_str(&http.get(&url)?).map_err(|_| "the wiki's answer couldn't be read".to_string())?;
    match j["error"]["info"].as_str() {
        Some(e) => Err(e.to_string()),
        None => Ok(j),
    }
}

/// Ask the wiki: the page with that very name first, then titles that start with it, then titles with
/// those words. Pages that only mention the words are added when there's little else.
pub fn search(http: &dyn Fetch, q: &str) -> Result<Vec<Page>, String> {
    let enc = |s: &str| urlencoding::encode(s).into_owned();
    let first = format!("{}&psnamespace=0&pslimit=10&pssearch={}&titles={}&redirects=1", enc(&loose(q)), enc(q.trim()), enc(&spellings(q).join("|")));
    let j = ask(http, "search%7Cprefixsearch", "title", &first)?;
    let j = &j["query"];
    let mut out: Vec<Page> = Vec::new();
    let add = |title: &str, aka: Option<String>, exact: bool, out: &mut Vec<Page>| {
        let exact = exact || key(title) == key(q);
        if !title.is_empty() && !out.iter().any(|p| p.title == title || p.aka.as_deref() == Some(title)) {
            out.push(Page { title: title.into(), exact, aka });
        }
    };
    for p in j["pages"].as_array().into_iter().flatten().filter(|p| p["pageid"].is_u64()) {
        let t = p["title"].as_str().unwrap_or("");
        let aka = j["redirects"].as_array().into_iter().flatten().find(|r| r["to"] == p["title"]).and_then(|r| r["from"].as_str()).map(String::from);
        add(t, aka, true, &mut out);
    }
    for list in ["prefixsearch", "search"] {
        for p in j[list].as_array().into_iter().flatten() {
            add(p["title"].as_str().unwrap_or(""), None, false, &mut out);
        }
    }
    if out.len() < 5 {
        // a failure here still leaves what was found above
        match ask(http, "search", "text", &enc(q.trim())) {
            Ok(j) => {
                for p in j["query"]["search"].as_array().into_iter().flatten() {
                    add(p["title"].as_str().unwrap_or(""), None, false, &mut out);
                }
            }
            Err(e) if out.is_empty() => return Err(e),
            Err(_) => {}
        }
    }
    out.sort_by_key(|p| !p.exact);
    out.truncate(MOST);
    Ok(out)
}

impl App {
    /// Open the search window on its app or wiki side.
    pub(crate) fn open_search(&mut self, wiki: bool) {
        self.cmdk_open = true;
        self.cmdk_focus = true;
        self.cmdk_sel = 0;
        self.cmdk_cache.1 = None;
        self.wiki_find.on = wiki;
    }

    pub(crate) fn wiki_find_go(&mut self, ctx: &egui::Context) {
        let q = self.cmdk_q.trim().to_string();
        if q.is_empty() || self.settings.offline || !wikisign::ready() || self.wiki_find.busy.is_some() {
            return;
        }
        self.wiki_find.asked = q.clone();
        self.wiki_find.error = None;
        if self.wiki_find.found.contains_key(&key(&q)) {
            return;
        }
        self.wiki_find.busy = Some(q.clone());
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let res = search(&eql_quest_finder::HttpFetch::new(), &q);
            let _ = tx.send(Ev::WikiFound(q, res));
            ctx.request_repaint();
        });
    }

    pub(crate) fn on_wiki_found(&mut self, q: String, res: Result<Vec<Page>, String>) {
        self.wiki_find.busy = None;
        match res {
            Err(e) => {
                if self.wiki_find.asked == q {
                    self.wiki_find.error = Some(e);
                }
            }
            Ok(l) => {
                self.wiki_find.found.insert(key(&q), l);
            }
        }
    }

    /// The wiki side of the search window, under the text box.
    pub(crate) fn ui_wiki_find(&mut self, ui: &mut egui::Ui, pal: Palette, w: f32, search: bool) {
        let q = self.cmdk_q.trim().to_string();
        let weak = |t: &str| RichText::new(t).color(pal.weak);
        if self.settings.offline {
            ui.label(weak("Offline Only Mode is on, so the app can't ask the wiki. You can turn it off in Settings > Data & Updates."));
            return;
        }
        if !wikisign::ready() {
            ui.label(weak("The wiki only answers apps that say who is asking. Add a username once (no password needed), then search from here."));
            ui.horizontal(|ui| {
                if ui.button("Add a Username").clicked() {
                    self.cmdk_open = false;
                    self.set_sec = 3;
                    self.set_tab(Tab::Log);
                }
                if !q.is_empty() && ui.button("Search in Browser Instead").clicked() {
                    self.cmdk_open = false;
                    let _ = open::that(browser_search(&q));
                }
            });
            return;
        }
        let current = !q.is_empty() && self.wiki_find.asked == q;
        let pages = if current { self.wiki_find.found.get(&key(&q)).cloned() } else { None };
        let mut go = None;
        if search {
            self.wiki_find_go(ui.ctx());
        }
        if self.wiki_find.busy.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(weak("Asking the EQL wiki..."));
            });
        } else if let (true, Some(e)) = (current, self.wiki_find.error.clone()) {
            ui.label(RichText::new(format!("Couldn't search the wiki: {e}")).color(pal.warn));
        } else if let Some(l) = &pages {
            ui.label(weak(if l.is_empty() { "The wiki has no page like that. Check the spelling, or try fewer words." } else { "Click a page to open it in your browser:" }));
        } else if q.is_empty() {
            ui.label(weak("Type a name or topic and press Enter, like Whistling Fists or Epic Quests."));
            ui.label(weak("You get a list of matching pages. Click one to open it in your browser.").small());
        } else {
            ui.label(weak("Press Enter to search the wiki."));
        }
        home::results_area(ui).id_salt("wiki_find").show(ui, |ui| {
            for p in pages.iter().flatten() {
                let mut sub = page_url(&p.title).trim_start_matches("https://").to_string();
                if let Some(a) = &p.aka {
                    sub = format!("\"{a}\" leads here · {sub}");
                }
                if p.exact {
                    sub = format!("Exact match · {sub}");
                }
                let r = home::result_row(ui, pal, Some(heraldry::Icon::Link), &p.title, &sub, p.exact, w).on_hover_text("Open in your browser");
                if r.clicked() {
                    go = Some(p.title.clone());
                }
            }
        });
        if current && self.wiki_find.busy.is_none() && ui.link(RichText::new("See the wiki's full search results in your browser").small().color(pal.teal)).clicked() {
            let _ = open::that(browser_search(&q));
        }
        if let Some(t) = go {
            let _ = open::that(page_url(&t));
            self.cmdk_open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake(Vec<&'static str>, Mutex<Vec<String>>);
    impl Fetch for Fake {
        fn get(&self, url: &str) -> Result<String, String> {
            let mut l = self.1.lock().unwrap();
            l.push(url.into());
            self.0.get(l.len() - 1).map(|s| s.to_string()).ok_or("no more answers".into())
        }
    }

    #[test]
    fn exact_page_comes_first() {
        let f = Fake(
            vec![r#"{"query":{"pages":[{"ns":0,"title":"Whistling fists","missing":true},{"pageid":7,"ns":0,"title":"Whistling Fists"}],
            "prefixsearch":[{"title":"Whistling Fists"},{"title":"Whistling Fists Quest"}],
            "search":[{"title":"Whistling Fist Brotherhood"},{"title":"Whistling Fists"},{"title":"Robe of the Whistling Fists"},{"title":"Monks of The Whistling Fist"}]}}"#],
            Default::default(),
        );
        let l = search(&f, "whistling fists").unwrap();
        assert_eq!(l.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["Whistling Fists", "Whistling Fists Quest", "Whistling Fist Brotherhood", "Robe of the Whistling Fists", "Monks of The Whistling Fist"]);
        assert_eq!(l.iter().filter(|p| p.exact).count(), 1);
        let urls = f.1.lock().unwrap();
        assert_eq!(urls.len(), 1, "one request is enough");
        assert!(urls[0].contains("srsearch=whistling%2A%20fist%2A&") && urls[0].contains("Whistling%20Fists") && urls[0].matches("list=").count() == 1, "{}", urls[0]);
    }

    #[test]
    fn other_names_and_thin_results() {
        let f = Fake(
            vec![
                r#"{"query":{"redirects":[{"from":"Epic Quests","to":"Class Epic Quest List"}],"pages":[{"pageid":3,"title":"Class Epic Quest List"}],"search":[{"title":"Monk Epic Quest"}]}}"#,
                r#"{"query":{"search":[{"title":"Receipt"}]}}"#,
            ],
            Default::default(),
        );
        let l = search(&f, "Epic Quests").unwrap();
        assert_eq!(l[0], Page { title: "Class Epic Quest List".into(), exact: true, aka: Some("Epic Quests".into()) });
        assert_eq!((l[1].title.as_str(), l[2].title.as_str(), l.len()), ("Monk Epic Quest", "Receipt", 3));
        // no match at all, and a refusal
        let none = Fake(vec![r#"{"query":{"search":[]}}"#; 2], Default::default());
        assert_eq!(search(&none, "zzqq").unwrap(), vec![]);
        assert!(search(&Fake(vec![r#"{"error":{"info":"no"}}"#], Default::default()), "x").is_err());
    }

    #[test]
    fn wording() {
        assert_eq!(loose("Epic Quests"), "Epic* Quest*");
        assert_eq!(loose("Trakanon's Teeth"), "Trakanon* Teeth*");
        assert_eq!(spellings("eye of zomm"), ["eye of zomm", "Eye of Zomm", "Eye Of Zomm"]);
        assert_eq!(page_url("Eye of Zomm (Tool)"), "https://eqlwiki.com/Eye_of_Zomm_(Tool)");
        assert_eq!(page_url("What? & Why"), "https://eqlwiki.com/What%3F_%26_Why");
    }
}
