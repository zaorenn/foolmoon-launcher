//! What MoonAgent changed in its last tasks, and how to put it back.
//!
//! Every tool that changes something on the PC writes down here how to undo it, grouped by task.
//! The notch offers "Undo" after a task that changed something, and "geri al" / "undo" (or the
//! undo_last tool) puts the last task's changes back in reverse order. Deleted things go to the
//! Recycle Bin and come back from there; a file about to be overwritten is copied aside first.
//! Mouse and keyboard work, sent messages and connected services cannot be undone this way; those
//! ask before they act.

use crate::text::Fold;
use crate::Lock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// One change and how to reverse it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// Moved or renamed: goes back to `from`.
    Moved { from: PathBuf, to: PathBuf },
    /// Made by the task (a file, folder or copy): goes to the Recycle Bin.
    Created { path: PathBuf },
    /// Sent to the Recycle Bin: comes back from it.
    Trashed { path: PathBuf },
    /// Overwritten: the copy taken before is put back.
    Overwrote { path: PathBuf, backup: PathBuf },
    /// Text added at the end: cut back to the old length.
    Appended { path: PathBuf, len: u64 },
    /// A remembered fact or lesson: forgotten again.
    Fact { text: String },
    /// Forgotten facts or lessons: remembered again.
    Forgot { facts: Vec<crate::memory::Fact> },
    /// Kept on purpose (keeps.rs): a habit, a sum, a birthday, a piece of the screen. Taken out again.
    Kept { ids: Vec<u64> },
    /// Taken out of what was kept: there again.
    Dropped { ids: Vec<u64> },
    Note { id: String },
    Todo { id: String },
    TodoDone { id: String },
    /// How MoonAgent talks, before set_persona changed it.
    Persona { before: Value },
    DarkMode { was: bool },
    Clipboard { was: Option<String> },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub task: u64,
    /// What the user asked for.
    pub title: String,
    pub at: u64,
    /// What was done (as the notch said it) and how to reverse it, in order.
    pub ops: Vec<(String, Op)>,
}

const KEEP: usize = 20;
/// Files larger than this are not copied aside before an overwrite (the overwrite still asks).
const MAX_BACKUP: u64 = 64 * 1024 * 1024;

static TASK: AtomicU64 = AtomicU64::new(0);
static TITLE: Mutex<String> = Mutex::new(String::new());
static LOG: Mutex<Option<Vec<Entry>>> = Mutex::new(None);
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

fn tr() -> bool {
    crate::tools::tr()
}
fn t(a: &str, b: &str) -> String {
    if tr() { a.into() } else { b.into() }
}

fn dir() -> PathBuf {
    DIR.guard().clone().unwrap_or_else(|| crate::store::dir().join("undo"))
}

fn with<R>(write: bool, f: impl FnOnce(&mut Vec<Entry>) -> R) -> R {
    let mut g = LOG.guard();
    let file = dir().join("journal.json");
    let log = g.get_or_insert_with(|| crate::store::parse(&file, crate::vault::read(&file)).unwrap_or_default());
    let r = f(log);
    if write {
        // drop the oldest tasks and the copies they kept
        while log.len() > KEEP {
            let old = log.remove(0);
            for (_, op) in old.ops {
                if let Op::Overwrote { backup, .. } = op {
                    let _ = std::fs::remove_file(backup);
                }
            }
        }
        // what the user asked for, facts remembered or forgotten and clipboard text: sealed like
        // the chats and the memory they come from
        let _ = std::fs::create_dir_all(dir());
        let _ = crate::vault::write(&file, &serde_json::to_vec_pretty(&*log).unwrap_or_default());
    }
    r
}

/// Writes the journal again, sealed or plain as the setting now says.
pub fn resave() {
    if dir().join("journal.json").exists() {
        with(true, |_| ());
    }
}

/// A new task starts: what it changes is grouped under the user's request.
pub fn begin(request: &str) {
    #[cfg(test)]
    {
        *BY.guard() = Some(std::thread::current().id());
    }
    TASK.fetch_add(1, Ordering::SeqCst);
    *TITLE.guard() = request.chars().take(120).collect();
}

/// The number of the task that runs.
pub fn task() -> u64 {
    current()
}

fn current() -> u64 {
    TASK.load(Ordering::SeqCst)
}

/// Writes down a change of the running task.
pub fn record(what: &str, op: Op) {
    record_all(vec![(what.to_string(), op)]);
}
/// The same for many at once, written in one go.
pub fn record_all(ops: Vec<(String, Op)>) {
    if ops.is_empty() {
        return;
    }
    // (tests run side by side, and there is one journal)
    #[cfg(test)]
    if BY.guard().is_some_and(|t| t != std::thread::current().id()) {
        return;
    }
    let task = current();
    let title = TITLE.guard().clone();
    with(true, |log| {
        if log.last().is_none_or(|e| e.task != task || task == 0) {
            log.push(Entry { task, title, at: crate::notes::now(), ops: Vec::new() });
        }
        if let Some(e) = log.last_mut() {
            e.ops.extend(ops);
        }
    });
}

/// Copies a file aside before it is overwritten; None when it is too big to keep.
pub fn backup(path: &Path) -> Option<PathBuf> {
    let len = std::fs::metadata(path).ok()?.len();
    if len > MAX_BACKUP {
        return None;
    }
    let d = dir().join("files");
    std::fs::create_dir_all(&d).ok()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let to = d.join(format!("{}-{}-{name}", current(), crate::notes::now()));
    std::fs::copy(path, &to).ok()?;
    Some(to)
}

/// The topmost folder of `p` that does not exist yet: what making `p` will create.
pub fn first_missing(p: &Path) -> Option<PathBuf> {
    let mut top = None;
    for a in p.ancestors() {
        if a.exists() {
            break;
        }
        top = Some(a.to_path_buf());
    }
    top
}

/// The task just finished: tells the notch whether it can offer to undo it.
pub fn finish() {
    let task = current();
    let what: Vec<String> = with(false, |log| log.last().filter(|e| e.task == task).map(|e| e.ops.iter().map(|o| o.0.clone()).collect()).unwrap_or_default());
    crate::moon::emit("moon-undo", if what.is_empty() { Value::Null } else { json!({"task": task, "what": what}) });
}

/// What puts back the small things of one task that have no place in the journal: the sound, a timer, a paused song.
struct Small {
    task: u64,
    back: Vec<Box<dyn FnOnce() + Send>>,
}

static SMALL: Mutex<Option<Small>> = Mutex::new(None);

/// How to put back a small thing the running task does. Only until another task does one, and only for `undo_this`.
pub fn back(how: impl FnOnce() + Send + 'static) {
    let mut s = SMALL.guard();
    let task = current();
    if s.as_ref().is_none_or(|s| s.task != task) {
        *s = Some(Small { task, back: Vec::new() });
    }
    if let Some(s) = s.as_mut() {
        s.back.push(Box::new(how));
    }
}

/// Takes back what `request` changed, if it was the task before this one and changed something.
pub fn undo_this(request: &str) -> bool {
    let (title, before) = (request.chars().take(120).collect::<String>(), current().wrapping_sub(1));
    let small = SMALL.guard().take_if(|s| s.task == before);
    let any = small.is_some();
    small.into_iter().flat_map(|s| s.back.into_iter().rev()).for_each(|f| f());
    (with(false, |log| log.last().is_some_and(|e| e.title == title && e.task == before)) && undo_last(true).is_ok()) || any
}

/// Takes back only the last change of the last task that changed something. The ones before it stay, and can be taken back after it:
/// backwards, one by one, none is undone from under a later one.
pub fn undo_step() -> Result<String, String> {
    let last = with(true, |log| {
        let e = log.last_mut()?;
        let op = e.ops.pop()?;
        let (task, left) = (e.task, e.ops.iter().map(|o| o.0.clone()).collect::<Vec<_>>());
        if left.is_empty() {
            log.pop();
        }
        Some((op, task, left))
    });
    let Some(((what, op), task, left)) = last else {
        return Err(t("Geri alınacak bir şey yok.", "There is nothing to undo."));
    };
    crate::moon::emit("moon-undo", if left.is_empty() { Value::Null } else { json!({"task": task, "what": left}) });
    match reverse(&op) {
        Ok(()) => Ok(t(&format!("Tamam, geri aldım: {}.", undone(&op)), &format!("Done, undone: {}.", undone(&op)))),
        Err(e) => Err(t(&format!("Geri alamadım: {what}: {e}"), &format!("Could not undo: {what}: {e}"))),
    }
}

/// Undoes the last task that changed something, in reverse order. `earlier` skips the running
/// task (the user is asking to undo the one before).
pub fn undo_last(earlier: bool) -> Result<String, String> {
    let now = current();
    let entry = with(true, |log| {
        let i = log.iter().rposition(|e| !earlier || e.task != now)?;
        Some(log.remove(i))
    });
    let Some(entry) = entry else {
        return Err(t("Geri alınacak bir şey yok.", "There is nothing to undo."));
    };
    let mut done = Vec::new();
    let mut failed = Vec::new();
    for (what, op) in entry.ops.iter().rev() {
        match reverse(op) {
            Ok(()) => done.push(undone(op)),
            Err(e) => failed.push(format!("{what}: {e}")),
        }
    }
    crate::moon::emit("moon-undo", Value::Null);
    done.dedup();
    if failed.is_empty() {
        Ok(t(&format!("Tamam, geri aldım: {}.", done.join(", ")), &format!("Done, undone: {}.", done.join(", "))))
    } else if done.is_empty() {
        Err(t(&format!("Geri alamadım: {}", failed.join("; ")), &format!("Could not undo: {}", failed.join("; "))))
    } else {
        Ok(t(&format!("Geri aldım: {}. Geri alamadığım: {}", done.join(", "), failed.join("; ")), &format!("Undone: {}. Could not undo: {}", done.join(", "), failed.join("; "))))
    }
}

/// Is this message just asking to undo the last task ("geri al", "undo that")?
pub fn is_request(text: &str) -> bool {
    // "Moon, geri al": the name it is called by is not part of the ask
    if crate::intent::called(text).is_some_and(|r| is_request(&r)) {
        return true;
    }
    let low = text.trim().trim_end_matches(['.', '!', '?']).fold();
    if low.split_whitespace().count() > 6 {
        return false;
    }
    let tr_ask = ["geri al", "geriye al", "geri alır mısın", "geri alabilir misin"].iter().any(|p| low.contains(p));
    let en_ask = low == "undo" || ["undo that", "undo it", "undo this", "undo the last", "undo what you did", "please undo", "can you undo"].iter().any(|p| low.contains(p));
    tr_ask || en_ask
}

/// What undoing a change did, as said to the user.
fn undone(op: &Op) -> String {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
    match op {
        Op::Moved { from, .. } => t(&format!("{} eski yerine döndü", name(from)), &format!("{} is back where it was", name(from))),
        Op::Created { path } => t(&format!("{} geri dönüşüm kutusuna gitti", name(path)), &format!("{} went to the Recycle Bin", name(path))),
        Op::Trashed { path } => t(&format!("{} geri geldi", name(path)), &format!("{} is back", name(path))),
        Op::Overwrote { path, .. } | Op::Appended { path, .. } => t(&format!("{} eski haline döndü", name(path)), &format!("{} is as it was", name(path))),
        Op::Fact { text } => t(&format!("“{text}” unutuldu"), &format!("forgot “{text}”")),
        Op::Forgot { facts } => match facts.as_slice() {
            [f] => t(&format!("“{}” yeniden hatırlanıyor", f.text), &format!("remembering “{}” again", f.text)),
            _ => t(&format!("{} bilgi yeniden hatırlanıyor", facts.len()), &format!("remembering {} things again", facts.len())),
        },
        Op::Kept { .. } => t("yazdığım silindi", "what I noted is gone"),
        Op::Dropped { .. } => t("ekrandan saklanan geri geldi", "what was kept from the screen is back"),
        Op::Note { .. } => t("not silindi", "the note is gone"),
        Op::Todo { .. } => t("görev listeden çıktı", "the to-do is gone"),
        Op::TodoDone { .. } => t("görev yeniden açıldı", "the to-do is open again"),
        Op::Persona { .. } => t("konuşma tarzım eski haline döndü", "I talk the way I did before"),
        Op::DarkMode { was } => if *was { t("koyu mod geri geldi", "dark mode is back") } else { t("açık mod geri geldi", "light mode is back") },
        Op::Clipboard { .. } => t("pano eski haline döndü", "the clipboard is as it was"),
    }
}

fn move_back(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // another drive: copy, then take away the moved copy
    if from.is_dir() {
        copy_dir(from, to)?;
        std::fs::remove_dir_all(from)
    } else {
        std::fs::copy(from, to)?;
        std::fs::remove_file(from)
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() { copy_dir(&e.path(), &target)? } else { std::fs::copy(e.path(), target).map(|_| ())? }
    }
    Ok(())
}

fn reverse(op: &Op) -> Result<(), String> {
    let gone = |p: &Path| t(&format!("{} artık yok", p.display()), &format!("{} is no longer there", p.display()));
    match op {
        Op::Moved { from, to } => {
            if !to.exists() {
                return Err(gone(to));
            }
            if from.exists() {
                return Err(t(&format!("{} yerinde artık başka bir şey var", from.display()), &format!("something else is at {} now", from.display())));
            }
            move_back(to, from).map_err(|e| e.to_string())
        }
        Op::Created { path } => {
            if !path.exists() {
                return Ok(()); // already gone
            }
            crate::files::trash(&path.to_string_lossy())
        }
        Op::Trashed { path } => restore(path),
        Op::Overwrote { path, backup } => {
            std::fs::copy(backup, path).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(backup);
            Ok(())
        }
        Op::Appended { path, len } => {
            let f = std::fs::OpenOptions::new().write(true).open(path).map_err(|e| e.to_string())?;
            f.set_len(*len).map_err(|e| e.to_string())
        }
        Op::Fact { text } => {
            crate::memory::delete(text, "");
            Ok(())
        }
        Op::Forgot { facts } => {
            crate::memory::put_back(facts);
            Ok(())
        }
        Op::Kept { ids } => crate::keeps::take_out(ids),
        Op::Dropped { ids } => crate::keeps::put_back(ids),
        Op::Note { id } => {
            crate::notes::delete_note(id);
            Ok(())
        }
        Op::Todo { id } => {
            crate::notes::delete_todo(id);
            Ok(())
        }
        Op::TodoDone { id } => {
            let todo = crate::notes::todos().into_iter().find(|x| &x.id == id).ok_or_else(|| t("görev artık yok", "the to-do is gone"))?;
            crate::notes::save_todo(crate::notes::Todo { done: false, ..todo });
            Ok(())
        }
        Op::Persona { before } => {
            crate::moon::restore_persona(before);
            Ok(())
        }
        Op::DarkMode { was } => crate::system::set_dark_mode(*was),
        Op::Clipboard { was } => {
            if crate::snippets::set_clipboard(was.as_deref().unwrap_or("")) { Ok(()) } else { Err(t("pano meşgul", "the clipboard is busy")) }
        }
    }
}

/* ---------- the Recycle Bin ---------- */

/// Where an item in the Recycle Bin came from and when it was deleted, from its $I file.
fn bin_info(bytes: &[u8]) -> Option<(u64, String)> {
    let u64_at = |i: usize| bytes.get(i..i + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()));
    let version = u64_at(0)?;
    let when = u64_at(16)?;
    let (start, chars) = match version {
        2 => (28, u32::from_le_bytes(bytes.get(24..28)?.try_into().ok()?) as usize),
        1 => (24, 260),
        _ => return None,
    };
    let units: Vec<u16> = bytes.get(start..start + chars * 2)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&c| c != 0).collect();
    Some((when, String::from_utf16_lossy(&units)))
}

/// Puts the most recently deleted item that came from `path` back where it was.
fn restore(path: &Path) -> Result<(), String> {
    if path.exists() {
        return Err(t(&format!("{} yerinde artık başka bir şey var", path.display()), &format!("something else is at {} now", path.display())));
    }
    let want = path.to_string_lossy().fold();
    let root: PathBuf = path.components().take(1).collect::<PathBuf>().join("\\");
    let mut best: Option<(u64, PathBuf)> = None;
    for sid in std::fs::read_dir(root.join("$Recycle.Bin")).map_err(|e| e.to_string())?.flatten() {
        let Ok(items) = std::fs::read_dir(sid.path()) else { continue };
        for f in items.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if !name.starts_with("$I") {
                continue;
            }
            let Some((when, from)) = std::fs::read(f.path()).ok().and_then(|b| bin_info(&b)) else { continue };
            if from.fold() == want && best.as_ref().is_none_or(|b| when > b.0) {
                best = Some((when, f.path()));
            }
        }
    }
    let Some((_, info)) = best else {
        return Err(t("Geri dönüşüm kutusunda bulunamadı", "not found in the Recycle Bin"));
    };
    let name = info.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let item = info.with_file_name(format!("$R{}", &name[2..]));
    move_back(&item, path).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(info);
    Ok(())
}

#[cfg(test)]
pub(crate) fn use_dir(d: PathBuf) {
    *DIR.guard() = Some(d);
    *LOG.guard() = None;
}

/// Held by a test that uses the journal or the notes: there is one of each.
#[cfg(test)]
pub(crate) static TEST_LOCK: Mutex<()> = Mutex::new(());
/// Whose task runs, among tests.
#[cfg(test)]
static BY: Mutex<Option<std::thread::ThreadId>> = Mutex::new(None);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_where_a_deleted_item_came_from() {
        let path = "C:\\Users\\me\\Desktop\\a.txt";
        let units: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut b = Vec::new();
        b.extend(2u64.to_le_bytes());
        b.extend(12u64.to_le_bytes());
        b.extend(133_000_000_000_000_000u64.to_le_bytes());
        b.extend((units.len() as u32).to_le_bytes());
        for u in units {
            b.extend(u.to_le_bytes());
        }
        assert_eq!(bin_info(&b), Some((133_000_000_000_000_000, path.to_string())));
    }

    #[test]
    fn knows_an_undo_request() {
        for s in ["geri al", "Bunu geri al.", "son yaptığını geri al", "undo", "Undo that!", "can you undo it", "Moon, geri al", "hey moon undo that"] {
            assert!(is_request(s), "{s}");
        }
        for s in ["dosyayı masaüstüne geri al ve sonra klasörü sıkıştırıp maile ekle", "undone tasks", "geri gel"] {
            assert!(!is_request(s), "{s}");
        }
    }

    #[test]
    fn puts_moved_and_written_files_back() {
        let root = std::env::temp_dir().join(format!("fm-undo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let _l = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use_dir(root.join("undo"));
        begin("tidy up");
        let a = root.join("a.txt");
        let b = root.join("sub").join("b.txt");
        std::fs::write(&a, "one").unwrap();
        std::fs::create_dir_all(b.parent().unwrap()).unwrap();
        std::fs::rename(&a, &b).unwrap();
        record("moved", Op::Moved { from: a.clone(), to: b.clone() });
        let kept = backup(&b).unwrap();
        std::fs::write(&b, "two").unwrap();
        record("wrote", Op::Overwrote { path: b.clone(), backup: kept });
        let len = std::fs::metadata(&b).unwrap().len();
        std::fs::write(&b, "two and more").unwrap();
        record("appended", Op::Appended { path: b.clone(), len });
        // the journal on disk is sealed: what the user asked for is not readable text
        let raw = std::fs::read(root.join("undo").join("journal.json")).unwrap();
        assert!(crate::vault::is_sealed(&raw) && !String::from_utf8_lossy(&raw).contains("tidy up"));
        begin("next task");
        assert!(undo_last(true).is_ok());
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "one");
        assert!(!b.exists());
        assert!(undo_last(false).is_err());
        // step by step: the later change first, the earlier one stays until its turn
        begin("two notes");
        for n in ["1.txt", "2.txt"] {
            std::fs::write(root.join(n), "x").unwrap();
            record(n, Op::Moved { from: root.join(format!("was-{n}")), to: root.join(n) });
        }
        assert!(undo_step().is_ok());
        assert!(root.join("1.txt").exists() && root.join("was-2.txt").exists());
        assert!(undo_step().is_ok());
        assert!(root.join("was-1.txt").exists());
        assert!(undo_step().is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
