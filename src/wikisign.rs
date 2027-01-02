//! Signed requests to the EQL wiki's API (https://eqlwiki.com/API_Documentation, "Signed app requests").
//!
//! Since December 31, 2026 the wiki only answers apps that say who they are. Each installation makes
//! its own key pair and signs every read with the app's name and a username the player picked. The
//! username goes nowhere but the wiki, and nothing is asked of the wiki until there is one.

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

const API: &str = "https://eqlwiki.com/api.php";
const APP: &str = "eql-helper";
/// A P-256 public key in DER (SubjectPublicKeyInfo) is these bytes, then the 65-byte point.
const SPKI: [u8; 26] = [0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00];

pub const NO_NAME: &str = "the EQL wiki needs a username - add one in Settings > Data & Updates";
const BLOCKED: &str = "the EQL wiki has blocked this app, so it has stopped asking until you restart it";

struct Key {
    pair: EcdsaKeyPair,
    public: String,
}

struct State {
    user: String,
    key_file: PathBuf,
    key: Option<Arc<Key>>,
    /// this connection's address as the wiki sees it
    ip: Option<String>,
    blocked: bool,
}

static STATE: Mutex<State> = Mutex::new(State { user: String::new(), key_file: PathBuf::new(), key: None, ip: None, blocked: false });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Use this username (empty = none: wiki requests are refused here, before they're sent).
pub fn set_user(user: &str, key_file: PathBuf) {
    let mut s = state();
    s.user = check_name(user).unwrap_or_default();
    if s.key_file != key_file {
        s.key = None;
        s.key_file = key_file;
    }
}

/// Is there a username, so the wiki can be asked things?
pub fn ready() -> bool {
    let s = state();
    !s.user.is_empty() && !s.blocked
}

/// Does this address need signing?
pub fn covers(url: &str) -> bool {
    url.strip_prefix(API).is_some_and(|r| r.is_empty() || r.starts_with('?'))
}

/// The wiki's rules for a username: a real handle, up to 255 bytes, no odd characters, not an address.
pub fn check_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("Type a username first.".into());
    }
    if n.len() > 255 {
        return Err("That username is too long.".into());
    }
    let hidden = |c: char| c.is_control() || matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    if n.chars().any(hidden) {
        return Err("That username has hidden characters in it.".into());
    }
    if !n.chars().any(char::is_alphanumeric) {
        return Err("A username needs at least one letter or number.".into());
    }
    if n.parse::<std::net::IpAddr>().is_ok() {
        return Err("Use a name, not an IP address.".into());
    }
    Ok(n.to_string())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Key {
    fn from_pkcs8(der: &[u8]) -> Result<Key, String> {
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, der, &SystemRandom::new()).map_err(|e| e.to_string())?;
        let mut spki = SPKI.to_vec();
        spki.extend_from_slice(pair.public_key().as_ref());
        Ok(Key { public: STANDARD.encode(spki), pair })
    }

    /// This installation's key, made the first time it's needed.
    fn load_or_make(file: &Path) -> Result<Key, String> {
        if let Some(k) = std::fs::read(file).ok().and_then(|b| protect::open(&b)).and_then(|d| Key::from_pkcs8(&d).ok()) {
            return Ok(k);
        }
        let der = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &SystemRandom::new()).map_err(|_| "couldn't make a key for the EQL wiki".to_string())?;
        let sealed = protect::seal(der.as_ref()).ok_or("couldn't protect the EQL wiki key")?;
        protect::write(file, &sealed).map_err(|e| format!("couldn't save the EQL wiki key: {e}"))?;
        Key::from_pkcs8(der.as_ref())
    }

    /// The X-EQL-Device header for one GET of exactly this address.
    fn proof(&self, user: &str, ip: &str, url: &str, time: u64, nonce: &str) -> Result<String, String> {
        let (user, ip) = (URL_SAFE_NO_PAD.encode(user), URL_SAFE_NO_PAD.encode(ip));
        let body = hex(ring::digest::digest(&ring::digest::SHA256, b"").as_ref());
        let message = format!("EQL-APP-2\n{APP}\n{user}\n{ip}\n-\n{time}\n{nonce}\nGET\n{url}\n{body}");
        let sig = self.pair.sign(&SystemRandom::new(), message.as_bytes()).map_err(|_| "couldn't sign the EQL wiki request".to_string())?;
        Ok(format!("v2.{APP}.{user}.{ip}.-.{}.{time}.{nonce}.{}", self.public, STANDARD.encode(sig)))
    }
}

/// Ask the wiki which address it sees us at (signatures include it).
fn ask_ip(agent: &ureq::Agent, key: &Key) -> Result<String, String> {
    let res = agent
        .get(&format!("{API}?action=query&meta=userinfo&format=json"))
        .set("X-EQL-Device", &format!("context.{APP}.{}", key.public))
        .call();
    match res {
        Ok(r) => r.header("X-EQL-Device-IP").map(str::to_string).ok_or_else(|| "the EQL wiki didn't confirm the connection".into()),
        Err(ureq::Error::Status(code, _)) => Err(format!("the EQL wiki answered HTTP {code}")),
        Err(e) => Err(format!("Could not reach the EQL wiki: {e}")),
    }
}

/// One signed read. `agent` must not follow redirects: a signature is good for one address only.
pub fn get(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    let (user, key) = {
        let mut s = state();
        if s.blocked {
            return Err(BLOCKED.into());
        }
        if s.user.is_empty() {
            return Err(NO_NAME.into());
        }
        if s.key.is_none() {
            s.key = Some(Arc::new(Key::load_or_make(&s.key_file)?));
        }
        (s.user.clone(), s.key.clone().ok_or("no EQL wiki key")?)
    };
    // sign the address just as it's sent (ureq tidies up the escapes)
    let url = agent.get(url).request_url().map_err(|e| e.to_string())?.as_url().to_string();
    let mut last = String::new();
    for attempt in 0..3u64 {
        let known = state().ip.clone();
        let ip = match known {
            Some(ip) => ip,
            None => {
                let ip = ask_ip(agent, &key)?;
                state().ip = Some(ip.clone());
                ip
            }
        };
        let time = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let mut nonce = [0u8; 16];
        SystemRandom::new().fill(&mut nonce).map_err(|_| "no random numbers".to_string())?;
        let proof = key.proof(&user, &ip, &url, time, &hex(&nonce))?;
        let (code, r) = match agent.get(&url).set("X-EQL-Device", &proof).call() {
            Ok(r) if r.status() < 300 => return r.into_string().map_err(|e| e.to_string()),
            Ok(r) => (r.status(), r),
            Err(ureq::Error::Status(code, r)) => (code, r),
            Err(e) => {
                last = format!("Could not reach the EQL wiki: {e}");
                std::thread::sleep(std::time::Duration::from_millis(1200 * (attempt + 1)));
                continue;
            }
        };
        let status = r.header("X-EQL-Device-Status").unwrap_or("").to_string();
        let why = r.header("MediaWiki-API-Error").unwrap_or("").to_string();
        let wait = r.header("Retry-After").and_then(|v| v.parse::<u64>().ok());
        let body = r.into_string().unwrap_or_default();
        if why == "eql-app-blocked" || body.contains("\"eql-app-blocked\"") {
            state().blocked = true;
            return Err(BLOCKED.into());
        }
        last = match status.as_str() {
            "invalid" => "the EQL wiki didn't accept the signature - check that your PC's clock is right".into(),
            "" => format!("the EQL wiki answered HTTP {code} {why}").trim_end().to_string(),
            s => format!("the EQL wiki answered HTTP {code} ({s})"),
        };
        match status.as_str() {
            // the network changed since we last asked
            "ip-changed" | "stale-link" => state().ip = None,
            "replayed" => {}
            _ if [429, 500, 502, 503, 504].contains(&code) => match wait {
                // told to wait longer than is sensible here: give up, the caller tries again later
                Some(s) if s > 10 => return Err(last),
                s => std::thread::sleep(std::time::Duration::from_secs(s.unwrap_or(2 * (attempt + 1)))),
            },
            _ => return Err(last),
        }
    }
    Err(last)
}

/// The private key is kept encrypted for this Windows user, so a copied file is no use to anyone else.
#[cfg(windows)]
mod protect {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    fn run(data: &[u8], seal: bool) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB { cbData: u32::try_from(data.len()).ok()?, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: `input` points at `data` for the whole call and is only read; Windows allocates
        // `out`, which is copied and then freed once with LocalFree, as documented.
        unsafe {
            let (n, no) = (std::ptr::null(), std::ptr::null());
            let ok = if seal {
                CryptProtectData(&input, std::ptr::null(), n, no, std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            } else {
                CryptUnprotectData(&input, std::ptr::null_mut(), n, no, std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            };
            if ok == 0 || out.pbData.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(out.pbData as _);
            Some(v)
        }
    }
    pub fn seal(data: &[u8]) -> Option<Vec<u8>> {
        run(data, true)
    }
    pub fn open(data: &[u8]) -> Option<Vec<u8>> {
        run(data, false)
    }
    pub fn write(file: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
        std::fs::write(file, data)
    }
}

/// Elsewhere: a file only you can read.
#[cfg(not(windows))]
mod protect {
    pub fn seal(data: &[u8]) -> Option<Vec<u8>> {
        Some(data.to_vec())
    }
    pub fn open(data: &[u8]) -> Option<Vec<u8>> {
        Some(data.to_vec())
    }
    pub fn write(file: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(file)?.write_all(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("eqlh-{name}-{}.bin", std::process::id()))
    }

    #[test]
    fn names() {
        assert_eq!(check_name("  Aylia ").as_deref(), Ok("Aylia"));
        for bad in ["", "   ", "---", "127.0.0.1", "::1", "a\u{200b}b", "a\nb"] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
        assert!(check_name(&"a".repeat(256)).is_err());
    }

    #[test]
    fn only_the_wiki_api_is_signed() {
        assert!(covers("https://eqlwiki.com/api.php?action=query"));
        for no in ["https://eqlwiki.com/index.php?title=X&action=raw", "https://eqlwiki.com.evil.example/api.php?x", "https://eqlwiki.com/api.phpx", "https://example.com/?u=https://eqlwiki.com/api.php"] {
            assert!(!covers(no), "{no}");
        }
    }

    #[test]
    fn key_is_kept_and_signs_what_the_wiki_checks() {
        let f = temp("key");
        let _ = std::fs::remove_file(&f);
        let a = Key::load_or_make(&f).unwrap();
        let b = Key::load_or_make(&f).unwrap();
        assert_eq!(a.public, b.public, "the same key after a restart");
        let url = "https://eqlwiki.com/api.php?action=query&titles=A%7CB";
        let h = b.proof("Aylia", "203.0.113.9", url, 1_798_000_000, &"ab".repeat(16)).unwrap();
        let p: Vec<&str> = h.split('.').collect();
        assert_eq!(p.len(), 9, "{h}");
        assert_eq!((p[0], p[1], p[4]), ("v2", APP, "-"));
        assert!(h.len() <= 1024);
        // rebuild the message the way the documentation lists it, and verify with the public key sent
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let msg = ["EQL-APP-2", p[1], p[2], p[3], p[4], p[6], p[7], "GET", url, empty].join("\n");
        let spki = STANDARD.decode(p[5]).unwrap();
        ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_ASN1, &spki[SPKI.len()..]).verify(msg.as_bytes(), &STANDARD.decode(p[8]).unwrap()).unwrap();
        if let Ok(dir) = std::env::var("EQLH_SIGN_DUMP") {
            let d = PathBuf::from(dir);
            std::fs::write(d.join("msg.txt"), &msg).unwrap();
            std::fs::write(d.join("pub.der"), &spki).unwrap();
            std::fs::write(d.join("sig.der"), STANDARD.decode(p[8]).unwrap()).unwrap();
        }
        // a damaged file (or one from another PC) is replaced, not fatal
        std::fs::write(&f, b"junk").unwrap();
        assert_ne!(Key::load_or_make(&f).unwrap().public, a.public);
        let _ = std::fs::remove_file(&f);
    }

    /// Asks the real wiki to recognise a new key. Sends no username.
    #[test]
    #[ignore]
    fn live_context() {
        let f = temp("live");
        let agent = ureq::AgentBuilder::new().redirects(0).user_agent("EQLQuestFinder/1.0 (personal inventory helper)").build();
        let ip = ask_ip(&agent, &Key::load_or_make(&f).unwrap()).unwrap();
        assert!(ip.parse::<std::net::IpAddr>().is_ok());
        let _ = std::fs::remove_file(&f);
    }
}
