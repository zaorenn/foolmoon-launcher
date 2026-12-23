//! "That was the old one": a file that was given away (to a site in MoonBrowser, to a friend in MoonCall) and changed afterwards. The
//! other side still has it as it was; the notch says so once, and a press leads back to the page, or offers the new one to the friend.
//!
//! MoonBrowser writes what a site took into `sent.moonbrowser.json` in the shared folder (its `sent.sys.mjs`: only files really sent off,
//! none of a private window); what went to a friend is noted here, in `sent.mooncall.json`, sealed for this Windows account. Of a file only its place, size, time and a sum
//! of its content are kept, on this PC, for thirty days. Off with the family's list of what was done (`timeline`).
//!
//! Looked at every twenty seconds, which costs a look at the time of each file on the list and nothing more; the content is read
//! only when size and time say it changed (a program that saves the same thing again did not change it).

use crate::messages::Message;
use crate::Lock;
use foolmoon_core::shared;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use tauri::AppHandle;

const EVERY: Duration = Duration::from_secs(20);
/// Somebody who saves every minute is still at work: it is said when the file has been left alone for this long.
const CALM_MS: u64 = 90_000;
const KEEP_MS: u64 = 30 * 86_400_000;
const MOST: usize = 200;
/// Larger ones are told apart by size and time alone.
const SUM_UP_TO: u64 = 256 << 20;
const SITES: &str = "sent.moonbrowser.json";
const FRIENDS: &str = "sent.mooncall.json";
/// What was said already, and which sites are not to be asked about.
const SAID: &str = "sent.said.json";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Sent {
    pub path: String,
    pub size: u64,
    /// Unix milliseconds, as the file's own time.
    pub mtime: u64,
    /// SHA-256 of its content; empty when it was not taken.
    pub sum: String,
    /// The site ("okul.edu.tr"), or the friend's name.
    pub site: String,
    pub title: String,
    pub url: String,
    /// The MoonCall conversation it went to.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub conv: String,
    pub at: u64,
}

#[derive(Serialize, Deserialize, Default, Debug)]
#[serde(default)]
struct Said {
    /// key of a sending → when it was sent
    told: BTreeMap<String, u64>,
    mute: Vec<String>,
}

impl Sent {
    fn key(&self) -> String {
        format!("{}\n{}", if self.conv.is_empty() { &self.site } else { &self.conv }, self.path.to_lowercase())
    }
    fn to(&self) -> &str {
        if self.conv.is_empty() { &self.site } else { &self.conv }
    }
}

/// A file on a drive of this PC, by its whole name: the list lies where every program of the user's may write.
fn ours(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\" && !path[2..].contains([':', '"', '*', '?', '<', '>', '|'])
}

/// (size, time) of a file; nothing for one that is not there now.
fn stamp(path: &str) -> Option<(u64, u64)> {
    let m = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    Some((m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64))
}

fn sum(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 1 << 16]);
    loop {
        match std::io::Read::read(&mut f, &mut buf).ok()? {
            0 => break,
            n => h.update(&buf[..n]),
        }
    }
    Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Whether a file as it is now (`size`, `mtime`) is worth reading: another than was sent, and left alone for a while. Pure.
fn turned(s: &Sent, (size, mtime): (u64, u64), now: u64) -> bool {
    (size != s.size || mtime.abs_diff(s.mtime) > 2_000) && mtime > s.mtime && now.saturating_sub(mtime) >= CALM_MS && size > 0
}

/// Those that were changed since they were sent and are not told yet, the latest sending of each. Reads only what `turned`.
fn stale(list: &[Sent], said: &Said, now: u64) -> Vec<Sent> {
    list.iter()
        .filter(|s| now.saturating_sub(s.at) < KEEP_MS && ours(&s.path) && said.told.get(&s.key()) != Some(&s.at) && !said.mute.iter().any(|m| m == s.to()))
        .filter(|s| stamp(&s.path).is_some_and(|f| turned(s, f, now) && (s.sum.is_empty() || f.0 != s.size || f.0 > SUM_UP_TO || sum(Path::new(&s.path)).is_some_and(|x| x != s.sum))))
        .cloned()
        .collect()
}

/// The list with one more on top; the same file to the same place is kept once. Pure.
fn with(mut list: Vec<Sent>, new: Sent) -> Vec<Sent> {
    list.retain(|s| s.key() != new.key() && new.at.saturating_sub(s.at) < KEEP_MS);
    list.insert(0, new);
    list.truncate(MOST);
    list
}

/// What MoonBrowser writes is plain; the launcher's own two say who a friend is and what they were given, and are always sealed.
fn read<T: serde::de::DeserializeOwned + Default>(name: &str) -> T {
    if name == SITES {
        return shared::read(&shared::path(name)).unwrap_or_default();
    }
    crate::vault::read(&shared::path(name)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn write<T: Serialize>(name: &str, v: &T) {
    if let Err(e) = serde_json::to_vec(v).map_err(std::io::Error::other).and_then(|b| crate::vault::write_sealed(&shared::path(name), &b)) {
        crate::logs::write("foolmoon", &format!("{name}: {e}"));
    }
}

/// One at a time writes the two files of the launcher's own.
static WRITING: Mutex<()> = Mutex::new(());
/// What each notification shown is about.
static SHOWN: Mutex<Option<HashMap<u64, Sent>>> = Mutex::new(None);

/// A file went to a friend.
pub fn note(path: &str, conv: &str, name: &str) {
    if !foolmoon_core::recent::on() || !ours(path) {
        return;
    }
    let (path, conv, name) = (path.to_string(), conv.to_string(), name.to_string());
    std::thread::spawn(move || {
        let Some((size, mtime)) = stamp(&path) else { return };
        let sum = if size <= SUM_UP_TO { sum(Path::new(&path)).unwrap_or_default() } else { String::new() };
        let _one = WRITING.guard();
        write(FRIENDS, &with(read(FRIENDS), Sent { path, size, mtime, sum, site: name, conv, at: shared::now_ms(), ..Default::default() }));
    });
}

pub fn watch(app: AppHandle) {
    let _ = std::thread::Builder::new().name("foolmoon-sent".into()).spawn(move || {
        let (mut seen, mut list) = (None, Vec::<Sent>::new());
        loop {
            std::thread::sleep(EVERY);
            let is = [SITES, FRIENDS].map(|n| stamp(&shared::path(n).to_string_lossy()));
            if seen != Some(is) {
                seen = Some(is);
                list = read::<Vec<Sent>>(SITES);
                list.extend(read::<Vec<Sent>>(FRIENDS));
            }
            if list.is_empty() || !foolmoon_core::recent::on() {
                continue;
            }
            let _one = WRITING.guard();
            let mut said: Said = read(SAID);
            let l = stale(&list, &said, shared::now_ms());
            if l.is_empty() {
                continue;
            }
            for s in l {
                said.told.insert(s.key(), s.at);
                tell(&app, s);
            }
            said.told.retain(|_, at| shared::now_ms().saturating_sub(*at) < KEEP_MS);
            write(SAID, &said);
        }
    });
}

fn tell(app: &AppHandle, s: Sent) {
    let t = crate::tools::t;
    let friend = !s.conv.is_empty();
    let m = Message {
        id: crate::messages::next_id(),
        app: if friend { "MoonCall" } else { "MoonBrowser" }.into(),
        from: Path::new(&s.path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        text: if friend {
            t(&format!("{} kişisine gönderdikten sonra değiştirdin. Ondaki eski hali.", s.site), &format!("You changed it after sending it to {}. They have the old one.", s.site))
        } else {
            t(&format!("{} sitesine yükledikten sonra değiştirdin. Oradaki eski hali.", s.site), &format!("You changed it after uploading it to {}. The site has the old one.", s.site))
        },
        time: shared::now_ms(),
        buttons: vec![
            if friend { t("Yenisini gönder", "Send the new one") } else { t("Sayfayı aç", "Open the page") },
            if friend { t("Bu kişi için sorma", "Not for this friend") } else { t("Bu site için sorma", "Not for this site") },
        ],
        ..Default::default()
    };
    let id = m.id;
    SHOWN.guard().get_or_insert_default().insert(id, s);
    crate::inbox::add(app, m, crate::inbox::Way::Sent, true);
}

/// Button `index` of notification `id`: on to where it went, or never again for that place.
pub fn press(id: u64, index: usize) -> Result<(), String> {
    let s = SHOWN.guard().as_ref().and_then(|m| m.get(&id).cloned()).ok_or("gone")?;
    if index == 1 {
        let _one = WRITING.guard();
        let mut said: Said = read(SAID);
        if !said.mute.iter().any(|m| m == s.to()) {
            said.mute.push(s.to().to_string());
        }
        write(SAID, &said);
        return Ok(());
    }
    if !s.conv.is_empty() {
        return crate::call::offer(&s.conv, &s.path);
    }
    let args = [s.url.clone()];
    if !crate::flow::safe("moonbrowser", &args) {
        return Err("refused".into());
    }
    let exe = foolmoon_core::apps::find("moonbrowser").map(|a| a.exe).filter(|e| Path::new(e).is_file()).ok_or("missing")?;
    std::process::Command::new(exe).args(&args).spawn().map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(path: &str, at: u64) -> Sent {
        Sent { path: path.into(), size: 10, mtime: 1_000_000, site: "okul.edu.tr".into(), url: "https://okul.edu.tr/odev".into(), at, ..Default::default() }
    }

    #[test]
    fn who_a_friend_is_does_not_stand_there_in_plain() {
        let name = "sent.test-sealed.json";
        write(name, &vec![Sent { site: "Elif".into(), conv: "abc123".into(), ..sent("C:\\a.txt", 1) }]);
        let raw = std::fs::read(shared::path(name)).unwrap();
        let back: Vec<Sent> = read(name);
        let _ = std::fs::remove_file(shared::path(name));
        assert!(crate::vault::is_sealed(&raw) && !raw.windows(4).any(|w| w == b"Elif"));
        assert_eq!((back.len(), back[0].site.as_str()), (1, "Elif"));
    }

    #[test]
    fn only_a_later_one_left_alone_for_a_while_counts() {
        let s = sent("C:\\a.txt", 1);
        let now = 2_000_000;
        assert!(!turned(&s, (10, 1_000_000), now), "as it was");
        assert!(!turned(&s, (10, 1_001_000), now), "a clock that rounds");
        assert!(turned(&s, (12, 1_500_000), now));
        assert!(turned(&s, (10, 1_500_000), now), "as long as before: its content is looked at");
        assert!(!turned(&s, (12, now - 5_000), now), "still being worked on");
        assert!(!turned(&s, (12, 900_000), now), "an older one put back is not a newer one");
        assert!(!turned(&s, (0, 1_500_000), now), "just being written");
    }

    #[test]
    fn a_changed_file_is_told_once_and_the_same_words_saved_again_are_no_change() {
        let d = std::env::temp_dir().join(format!("foolmoon-sent-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("ödev.txt");
        std::fs::write(&p, "bir").unwrap();
        let path = p.to_string_lossy().into_owned();
        let (size, mtime) = stamp(&path).unwrap();
        // (as if it had been sent an hour ago, and saved since)
        let mut s = Sent { size, mtime: mtime - 3_600_000, sum: sum(&p).unwrap(), ..sent(&path, 5) };
        let (now, mut said) = (mtime + CALM_MS, Said::default());
        s.at = now - 3_600_000;
        assert_eq!(stale(&[s.clone()], &said, now), [], "the same content");
        std::fs::write(&p, "iki").unwrap();
        let now = stamp(&path).unwrap().1 + CALM_MS;
        assert_eq!(stale(&[s.clone()], &said, now), [s.clone()]);
        assert_eq!(stale(&[s.clone()], &said, s.at + KEEP_MS), [], "a month later nobody waits for it");
        said.told.insert(s.key(), s.at);
        assert_eq!(stale(&[s.clone()], &said, now), [], "once is enough");
        let again = Sent { at: s.at + 1, ..s.clone() };
        assert_eq!(stale(std::slice::from_ref(&again), &said, now), std::slice::from_ref(&again), "sent again, it is asked about again");
        said.mute.push("okul.edu.tr".into());
        assert_eq!(stale(&[again], &said, now), []);
        std::fs::remove_dir_all(d).unwrap();
        assert_eq!(stale(&[Sent { at: s.at + 2, ..s }], &Said::default(), now), [], "a file that is gone");
    }

    #[test]
    fn a_file_is_on_the_list_once_for_each_place() {
        let l = with(with(vec![], sent("C:\\A.txt", 1)), sent("C:\\a.txt", 2));
        assert_eq!(l.iter().map(|s| s.at).collect::<Vec<_>>(), [2]);
        let l = with(l, Sent { site: "baska.com".into(), ..sent("C:\\a.txt", 3) });
        assert_eq!(l.len(), 2);
        assert!(ours("C:\\Belgeler\\ödev.docx"));
        for bad in ["\\\\pc\\x\\a.txt", "a.txt", "C:a.txt", "C:\\a.txt:gizli", ""] {
            assert!(!ours(bad), "{bad}");
        }
    }

    #[test]
    fn what_the_browser_writes_is_understood() {
        let l: Vec<Sent> = serde_json::from_str(r#"[{"path":"C:\\a.txt","size":3,"mtime":1000,"sum":"ab","site":"x.org","title":"T","url":"https://x.org/","at":7}]"#).unwrap();
        assert_eq!((l[0].site.as_str(), l[0].at, l[0].conv.as_str()), ("x.org", 7, ""));
    }
}
