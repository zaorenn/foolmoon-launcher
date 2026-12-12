//! Downloads and installs that run in the background, kept in one place: components, models and
//! the update. Each has an id ("component:whisper", "model:qwen3-4b", "update"), a title, its
//! progress and its own Cancel. The same id never runs twice, Settings lists what is running, and
//! a job leaves the list by itself when the code that started it is done, however it ends.

use serde::Serialize;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct Info {
    pub id: String,
    pub title: String,
    pub done: u64,
    pub total: u64,
    pub note: String,
    pub secs: u64,
    pub cancelling: bool,
}

struct Entry {
    id: String,
    title: String,
    done: u64,
    total: u64,
    note: String,
    started: Instant,
    told: Option<Instant>,
    cancel: Arc<AtomicBool>,
}

static JOBS: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

fn jobs() -> std::sync::MutexGuard<'static, Vec<Entry>> {
    JOBS.lock().unwrap_or_else(|e| e.into_inner())
}

/// A running job. Dropping it takes the job off the list.
pub struct Job {
    id: String,
    cancel: Arc<AtomicBool>,
}

/// Starts a job, or gives None when one with this id is already running.
pub fn start(id: &str, title: &str) -> Option<Job> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut j = jobs();
        if j.iter().any(|e| e.id == id) {
            return None;
        }
        j.push(Entry { id: id.into(), title: title.into(), done: 0, total: 0, note: String::new(), started: Instant::now(), told: None, cancel: cancel.clone() });
    }
    tell();
    Some(Job { id: id.into(), cancel })
}

impl Job {
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// The flag downloads check between chunks.
    pub fn flag(&self) -> &AtomicBool {
        &self.cancel
    }

    pub fn shared(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    pub fn progress(&self, done: u64, total: u64) {
        progress(&self.id, done, total);
    }

    pub fn note(&self, msg: &str) {
        note(&self.id, msg);
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        jobs().retain(|e| e.id != self.id);
        tell();
    }
}

/// Progress for a running job. The list goes out at most four times a second per job.
pub fn progress(id: &str, done: u64, total: u64) {
    let due = {
        let mut j = jobs();
        let Some(e) = j.iter_mut().find(|e| e.id == id) else { return };
        e.done = done;
        e.total = total;
        let due = e.told.is_none_or(|t| t.elapsed() >= Duration::from_millis(250)) || (total > 0 && done >= total);
        if due {
            e.told = Some(Instant::now());
        }
        due
    };
    if due {
        tell();
    }
}

/// What a running job is doing now, in words ("Unpacking…", "Queued…").
pub fn note(id: &str, msg: &str) {
    {
        let mut j = jobs();
        let Some(e) = j.iter_mut().find(|e| e.id == id) else { return };
        if e.note == msg {
            return;
        }
        e.note = msg.into();
    }
    tell();
}

/// Cancels the job with this id, or every job whose id starts with `prefix` when it ends in ':'
/// ("model:" cancels all model downloads), or every job when None.
pub fn cancel(which: Option<&str>) -> usize {
    let mut n = 0;
    for e in jobs().iter() {
        let hit = match which {
            None => true,
            Some(w) if w.ends_with(':') => e.id.starts_with(w),
            Some(w) => e.id == w,
        };
        if hit {
            e.cancel.store(true, Ordering::Relaxed);
            n += 1;
        }
    }
    tell();
    n
}

/// Ids of running jobs under a prefix, without it: `ids("model:")` gives the models coming down.
pub fn ids(prefix: &str) -> Vec<String> {
    jobs().iter().filter_map(|e| e.id.strip_prefix(prefix).map(str::to_string)).collect()
}

pub fn list() -> Vec<Info> {
    jobs()
        .iter()
        .map(|e| Info {
            id: e.id.clone(),
            title: e.title.clone(),
            done: e.done,
            total: e.total,
            note: e.note.clone(),
            secs: e.started.elapsed().as_secs(),
            cancelling: e.cancel.load(Ordering::Relaxed),
        })
        .collect()
}

fn tell() {
    crate::moon::emit("jobs", json!(list()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_job_per_id_and_it_leaves_when_done() {
        let a = start("test:a", "A").unwrap();
        assert!(start("test:a", "A again").is_none(), "the same id cannot run twice");
        let b = start("test:b", "B").unwrap();
        a.progress(5, 10);
        a.note("Unpacking…");
        let mine: Vec<Info> = list().into_iter().filter(|i| i.id.starts_with("test:")).collect();
        assert_eq!(mine.len(), 2);
        assert_eq!((mine[0].done, mine[0].total, mine[0].note.as_str()), (5, 10, "Unpacking…"));
        let mut got = ids("test:");
        got.sort();
        assert_eq!(got, ["a", "b"]);

        assert_eq!(cancel(Some("test:b")), 1);
        assert!(b.cancelled() && !a.cancelled());
        assert_eq!(cancel(Some("test:")), 2, "a prefix reaches every job under it");
        assert!(a.cancelled());

        drop(a);
        assert_eq!(ids("test:"), ["b"]);
        assert!(start("test:a", "A").is_some(), "free again once the first is done");
        drop(b);
        assert!(ids("test:").is_empty());
    }
}
