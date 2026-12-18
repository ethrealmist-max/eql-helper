//! A small error log next to the program (eql_errors.log): crashes and failed updates go here,
//! so a "Report a problem" can include what went wrong.

use std::io::Write;

pub fn path() -> std::path::PathBuf {
    crate::app_dir().join("eql_errors.log")
}

/// Add a line (keeps the file under ~200 KB).
pub fn note(msg: &str) {
    let p = path();
    if std::fs::metadata(&p).map(|m| m.len() > 200_000).unwrap_or(false) {
        let keep: Vec<String> = tail(200);
        let _ = std::fs::write(&p, keep.join("\n") + "\n");
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{} v{} {}", crate::history::fmt_local(crate::history::now_secs(), crate::local_offset_secs()), crate::selfupdate::VERSION, msg.replace('\n', " | "));
    }
}

/// The newest `n` lines.
pub fn tail(n: usize) -> Vec<String> {
    let t = std::fs::read_to_string(path()).unwrap_or_default();
    let v: Vec<String> = t.lines().map(|l| l.to_string()).collect();
    v[v.len().saturating_sub(n)..].to_vec()
}

/// Crashes are written to the log before the program closes.
pub fn install() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let at = info.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown".into());
        note(&format!("CRASH{at}: {msg}"));
        prev(info);
    }));
}

/// Hide the Windows user name in paths before anything is shared.
pub fn scrub(s: &str) -> String {
    let re = regex::Regex::new(r"(?i)([a-z]:\\users\\)[^\\]+").unwrap();
    re.replace_all(s, "${1}<you>").to_string()
}

/// A new GitHub issue, filled in with the version, system and recent errors. Nothing is sent
/// until you press Submit on GitHub, and you can edit all of it first.
pub fn report_url() -> String {
    let errs = tail(15).iter().map(|l| scrub(l)).collect::<Vec<_>>().join("\n");
    let body = format!(
        "**What happened?**\n\n\n**What did you expect?**\n\n\n**Steps to make it happen again**\n1. \n\n---\nEQL Helper {} on {} ({})\n\nRecent errors (from eql_errors.log):\n```\n{}\n```\n",
        crate::selfupdate::VERSION,
        std::env::consts::OS,
        std::env::consts::ARCH,
        if errs.is_empty() { "(none)".to_string() } else { errs }
    );
    let mut url = format!("https://github.com/{}/issues/new?title={}&body={}", crate::selfupdate::REPO, urlencoding::encode("Problem: "), urlencoding::encode(&body));
    if url.len() > 7000 {
        url.truncate(7000);
        // don't cut a %XX escape in half
        while url.ends_with('%') || url[url.len().saturating_sub(2)..].starts_with('%') {
            url.pop();
        }
    }
    url
}

#[cfg(test)]
mod tests {
    #[test]
    fn hides_user_name() {
        assert_eq!(super::scrub(r"C:\Users\Bob\Desktop\x"), r"C:\Users\<you>\Desktop\x");
    }
}
