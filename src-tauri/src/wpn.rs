//! Windows' own record of the notifications it shows (the notification centre), read from its
//! database without changing it.
//!
//! Windows hands its notification listener only to apps installed from a package, and a popup read
//! off the screen is missed while Do Not Disturb holds it back or once it is gone. The record has
//! every notification, from every app, in any Windows language. It is an SQLite file, read here
//! with Windows' own copy of SQLite (winsqlite3.dll), so FoolMoon brings no database of its own.

use std::ffi::{c_char, c_int, c_void, CString};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use windows::core::{s, w};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

const SQLITE_OPEN_READONLY: c_int = 0x1;
const SQLITE_OPEN_URI: c_int = 0x40;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;

type Raw = *mut c_void;

type OpenFn = unsafe extern "system" fn(*const c_char, *mut Raw, c_int, *const c_char) -> c_int;
type OneFn = unsafe extern "system" fn(Raw) -> c_int;
type IntFn = unsafe extern "system" fn(Raw, c_int) -> c_int;
type PrepareFn = unsafe extern "system" fn(Raw, *const c_char, c_int, *mut Raw, *mut *const c_char) -> c_int;
type BindFn = unsafe extern "system" fn(Raw, c_int, i64) -> c_int;
type Int64Fn = unsafe extern "system" fn(Raw, c_int) -> i64;
type TextFn = unsafe extern "system" fn(Raw, c_int) -> *const u8;
type BlobFn = unsafe extern "system" fn(Raw, c_int) -> *const c_void;

struct Api {
    open: OpenFn,
    close: OneFn,
    busy: IntFn,
    prepare: PrepareFn,
    bind_int64: BindFn,
    step: OneFn,
    int64: Int64Fn,
    text: TextFn,
    blob: BlobFn,
    bytes: IntFn,
    finalize: OneFn,
}

/// Windows' SQLite, loaded once from System32 only.
fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let lib = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        macro_rules! f {
            ($name:expr, $ty:ty) => {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(GetProcAddress(lib, $name)?)
            };
        }
        Some(Api {
            open: f!(s!("sqlite3_open_v2"), OpenFn),
            close: f!(s!("sqlite3_close"), OneFn),
            busy: f!(s!("sqlite3_busy_timeout"), IntFn),
            prepare: f!(s!("sqlite3_prepare_v2"), PrepareFn),
            bind_int64: f!(s!("sqlite3_bind_int64"), BindFn),
            step: f!(s!("sqlite3_step"), OneFn),
            int64: f!(s!("sqlite3_column_int64"), Int64Fn),
            text: f!(s!("sqlite3_column_text"), TextFn),
            blob: f!(s!("sqlite3_column_blob"), BlobFn),
            bytes: f!(s!("sqlite3_column_bytes"), IntFn),
            finalize: f!(s!("sqlite3_finalize"), OneFn),
        })
    })
    .as_ref()
}

/// Where Windows keeps the record for the signed-in user.
pub fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}

/// The record, open for reading only.
pub struct Db(Raw);

// one connection, used by one thread at a time
unsafe impl Send for Db {}

impl Drop for Db {
    fn drop(&mut self) {
        if let Some(a) = api() {
            unsafe { (a.close)(self.0) };
        }
    }
}

/// One notification as Windows shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    /// Increases with every new notification.
    pub id: i64,
    /// The app that sent it, as Windows knows it (an app id, a name or a program path).
    pub app_id: String,
    /// Its lines: title first, then the text.
    pub texts: Vec<String>,
    /// When it arrived, Unix milliseconds.
    pub time: u64,
    /// Its buttons, its reply box and what a click on it says.
    pub acts: crate::toast::Toast,
}

pub fn open(file: &Path) -> Result<Db, String> {
    open_as(file, &file.to_string_lossy(), SQLITE_OPEN_READONLY)
}

/// A record another program holds for itself, as it lies on the disk: no lock is asked for and nothing is written beside it. What
/// that program has not put into the file yet is not seen.
pub fn open_still(file: &Path) -> Result<Db, String> {
    let p = file.to_string_lossy().replace('\\', "/").replace('%', "%25").replace('?', "%3f").replace('#', "%23");
    open_as(file, &format!("file:///{p}?immutable=1"), SQLITE_OPEN_READONLY | SQLITE_OPEN_URI)
}

fn open_as(file: &Path, name: &str, how: c_int) -> Result<Db, String> {
    let a = api().ok_or("winsqlite3.dll is not available")?;
    if !file.is_file() {
        return Err("no notification record".into());
    }
    let name = CString::new(name).map_err(|e| e.to_string())?;
    let mut raw: Raw = null_mut();
    let rc = unsafe { (a.open)(name.as_ptr(), &mut raw, how, null()) };
    if rc != 0 {
        if !raw.is_null() {
            unsafe { (a.close)(raw) };
        }
        return Err(format!("the notification record did not open ({rc})"));
    }
    // Windows writes to it now and then; a read waits a moment instead of failing
    unsafe { (a.busy)(raw, 1000) };
    Ok(Db(raw))
}

/// A prepared statement, finalized when dropped.
struct Stmt<'a>(Raw, &'a Api);

impl Drop for Stmt<'_> {
    fn drop(&mut self) {
        unsafe { (self.1.finalize)(self.0) };
    }
}

impl Db {
    fn prepare(&self, sql: &std::ffi::CStr) -> Result<Stmt<'static>, String> {
        let a = api().ok_or("winsqlite3.dll is not available")?;
        let mut st: Raw = null_mut();
        let rc = unsafe { (a.prepare)(self.0, sql.as_ptr(), -1, &mut st, null_mut()) };
        if rc != 0 || st.is_null() {
            return Err(format!("the notification record could not be read ({rc})"));
        }
        Ok(Stmt(st, a))
    }

    /// What a query gives, as text, `n` columns wide. (Other programs' records are read with this too: play/shops.rs.)
    pub fn rows(&self, sql: &std::ffi::CStr, n: c_int) -> Result<Vec<Vec<String>>, String> {
        let st = self.prepare(sql)?;
        let mut out = Vec::new();
        unsafe {
            while (st.1.step)(st.0) == SQLITE_ROW {
                let word = |i| {
                    let p = (st.1.text)(st.0, i);
                    if p.is_null() { String::new() } else { std::ffi::CStr::from_ptr(p.cast()).to_string_lossy().into_owned() }
                };
                out.push((0..n).map(word).collect());
            }
        }
        Ok(out)
    }

    /// The notifications after `after` (an id), oldest first, at most `limit`.
    pub fn toasts_after(&self, after: i64, limit: i64) -> Result<Vec<Toast>, String> {
        let st = self.prepare(
            c"SELECT n.Id, h.PrimaryId, n.Payload, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Type = 'toast' AND n.Id > ?1 ORDER BY n.Id LIMIT ?2",
        )?;
        let a = st.1;
        let mut out = Vec::new();
        unsafe {
            (a.bind_int64)(st.0, 1, after);
            (a.bind_int64)(st.0, 2, limit);
            loop {
                match (a.step)(st.0) {
                    SQLITE_ROW => {
                        let id = (a.int64)(st.0, 0);
                        let app = (a.text)(st.0, 1);
                        let app_id = if app.is_null() { String::new() } else { std::ffi::CStr::from_ptr(app.cast()).to_string_lossy().into_owned() };
                        let (p, n) = ((a.blob)(st.0, 2), (a.bytes)(st.0, 2));
                        let xml = if p.is_null() || n <= 0 { String::new() } else { String::from_utf8_lossy(std::slice::from_raw_parts(p.cast::<u8>(), n as usize)).into_owned() };
                        out.push(Toast { id, app_id, texts: texts(&xml), time: unix_ms((a.int64)(st.0, 3)), acts: crate::toast::parse(&xml) });
                    }
                    SQLITE_DONE => break,
                    rc => return Err(format!("the notification record could not be read ({rc})")),
                }
            }
        }
        Ok(out)
    }
}

/// A Windows file time (100 ns steps since 1601) as Unix milliseconds.
fn unix_ms(filetime: i64) -> u64 {
    (filetime / 10_000).saturating_sub(11_644_473_600_000).max(0) as u64
}

/// The lines of a notification: its `<text>` elements, in order, without the small caption some
/// apps add under them ("via WhatsApp").
pub fn texts(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<text") {
        let after = &rest[i + 5..];
        rest = after;
        if !after.starts_with(['>', ' ', '\t', '\r', '\n', '/']) {
            continue;
        }
        let Some(gt) = after.find('>') else { break };
        let attrs = &after[..gt];
        if attrs.ends_with('/') {
            rest = &after[gt + 1..];
            continue;
        }
        let body = &after[gt + 1..];
        let Some(end) = body.find("</text>") else { break };
        let line = unescape(body[..end].trim());
        if !line.is_empty() && !attrs.contains("\"attribution\"") {
            out.push(line);
        }
        rest = &body[end + 7..];
    }
    out
}

pub(crate) fn unescape(s: &str) -> String {
    let s = s.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")).unwrap_or(s);
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let Some(semi) = tail.find(';').filter(|&k| k <= 10) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let name = &tail[1..semi];
        let c = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .map(|h| u32::from_str_radix(h, 16))
                .or_else(|| name.strip_prefix('#').map(|d| d.parse::<u32>()))
                .and_then(|r| r.ok())
                .and_then(char::from_u32),
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &tail[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A readable name for the app an id stands for, when Windows' app list does not have it:
/// "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App" is WhatsAppDesktop, "com.squirrel.Discord.Discord"
/// Discord, a program path its file name.
pub fn name_from_id(id: &str) -> String {
    let id = id.split('!').next().unwrap_or(id);
    if id.contains('\\') || id.contains('/') {
        return Path::new(id).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    }
    // a package's family name ends in "_" and a publisher id
    let id = id.rsplit_once('_').filter(|(_, p)| p.len() == 13 && p.chars().all(|c| c.is_ascii_alphanumeric())).map_or(id, |x| x.0);
    id.rsplit('.')
        .find(|p| !p.is_empty() && !p.eq_ignore_ascii_case("exe") && !p.eq_ignore_ascii_case("app") && !p.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or(id)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_lines_of_a_notification() {
        let generic = r#"<toast launch="x"><visual><binding template="ToastGeneric"><text hint-maxLines="1">Ayşe &amp; Can</text><text>Yarın 10'da &lt;ofis&gt;
ikinci satır</text><text placement="attribution">via SMS</text><text/></binding></visual></toast>"#;
        assert_eq!(texts(generic), ["Ayşe & Can", "Yarın 10'da <ofis>\nikinci satır"]);
        let legacy = r#"<toast><visual><binding template="ToastText02"><text id="1">Başlık</text><text id="2">&#304;stanbul &#x1F319;</text></binding></visual></toast>"#;
        assert_eq!(texts(legacy), ["Başlık", "İstanbul 🌙"]);
        // other elements that start the same, broken or empty input
        assert!(texts("<toast><texts>no</texts><text>").is_empty());
        assert!(texts("").is_empty());
        assert_eq!(texts("<text><![CDATA[a < b]]></text>"), ["a < b"]);
        assert_eq!(unescape("AT&T & co &unknown; &#xZZ;"), "AT&T & co &unknown; &#xZZ;");
    }

    #[test]
    fn names_an_app_from_its_id() {
        assert_eq!(name_from_id("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"), "WhatsAppDesktop");
        assert_eq!(name_from_id("com.squirrel.Discord.Discord"), "Discord");
        assert_eq!(name_from_id("Microsoft.Office.OUTLOOK.EXE.15"), "OUTLOOK");
        assert_eq!(name_from_id(r"{6D809377-6AF0-444B-8957-A3773F02200E}\Telegram Desktop\Telegram.exe"), "Telegram");
        assert_eq!(name_from_id("Chrome"), "Chrome");
        assert_eq!(unix_ms(134_413_446_683_310_962), 1_796_871_068_331);
        assert_eq!(unix_ms(0), 0);
    }

    #[test]
    fn a_missing_record_is_an_error_not_a_crash() {
        assert!(open(Path::new(r"C:\no\such\wpndatabase.db")).is_err());
    }

    /// Run by hand: `cargo test real_notification_record -- --ignored --nocapture`. Reads this
    /// PC's record and prints only counts and times, never an app or a word of a notification.
    #[test]
    #[ignore]
    fn real_notification_record() {
        let t = std::time::Instant::now();
        let db = open(&path().unwrap()).expect("open");
        let all = db.toasts_after(0, 10_000).expect("read");
        let with_text = all.iter().filter(|t| !t.texts.is_empty()).count();
        println!("{} notifications, {with_text} with text, read in {:?}", all.len(), t.elapsed());
        let last = all.last().map_or(0, |t| t.id);
        assert!(db.toasts_after(last, 10).expect("read").is_empty(), "nothing after the newest");
        assert!(all.windows(2).all(|w| w[0].id < w[1].id), "oldest first");
    }
}
