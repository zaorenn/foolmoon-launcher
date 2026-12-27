//! A model comes as a pack: a folder with `pack.json` (what is in it), its signature and the files. Here it is fetched, looked at from
//! every side, tried, and only then put in the place of the one before, which is kept to go back to.
//!
//! - Whoever hands it over is not trusted. The list is signed with a key of its own; every file has its size and its SHA-256 in that
//!   list; a list older than one seen before is refused, and so is a name that is more than a file's name.
//! - What the list names is all there is. A list for a later app or engine is passed over in silence, and the old model goes on.
//! - A pack brings sentences with their answers. The new model is asked all of them on this PC; one miss and it is thrown away.

use crate::updater;
use moonluna::{Answer, Job, Model, Part, SURE};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The kind of list this app can read.
const PACK: u32 = 1;
/// What the signature speaks of, next to the sum of the list: a signature for something else is none for a model.
pub const SIGNED: &str = "luna-model";
/// A file is no larger than this, and a pack no larger than that.
const FILE: u64 = 64 << 20;
const WHOLE: u64 = 700 << 20;
/// Left free on the disk after the download.
const ROOM: u64 = 400 << 20;

/// Whatever answers what a sentence asks for: the engine, or a stand-in where a test needs none.
pub trait Mind: Send + Sync {
    fn ask(&self, say: &str, before: &[Job]) -> Answer;
}
impl Mind for Model {
    fn ask(&self, say: &str, before: &[Job]) -> Answer {
        Model::ask(self, say, before)
    }
}
pub fn open(dir: &Path) -> Result<Arc<dyn Mind>, String> {
    // (a mistake in the engine is a pack that does not open, not an app that ends)
    std::panic::catch_unwind(|| Model::open(dir)).unwrap_or_else(|_| Err("the engine gave up".into())).map(|m| Arc::new(m) as Arc<dyn Mind>)
}

#[derive(Clone, Debug, Deserialize)]
pub struct Listed {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes {
    pub tr: String,
    pub en: String,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Pack {
    pub version: u32,
    pub files: Vec<Listed>,
    #[serde(default)]
    pub notes: Notes,
}

/// Why there is no new model. None of them touches the one in use.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// The list is not signed by whoever makes FoolMoon.
    Signature,
    /// The list or a file is not what it should be.
    Broken(String),
    /// It answered a sentence of its own otherwise than it should.
    Failed(String),
    /// So many bytes are missing on the disk.
    Room(u64),
    /// Not now: a game, a film, a connection that costs by the megabyte, or Luna ended.
    Later,
    /// The store did not answer, or not with what was asked for.
    Away(String),
}

/// Where packs come from.
pub trait Source {
    /// The newest list, letter for letter, and its signature; None when there is none.
    fn latest(&self) -> Result<Option<(String, String)>, String>;
    /// The file with this sum, put at `to`; `go` hears how many bytes are there and says whether to go on. One that was broken off is
    /// gone on with the next time.
    fn file(&self, sha: &str, to: &Path, go: &mut dyn FnMut(u64) -> bool) -> Result<(), String>;
}

/// What is kept about the models of this PC, next to them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The one in use and the one before it; 0 is none.
    pub now: u32,
    pub before: u32,
    /// The highest number ever signed for this PC: nothing below it is taken any more.
    pub highest: u32,
    /// Did not pass here, or broke down later: not fetched again by itself.
    pub bad: BTreeSet<u32>,
    /// The user went back from it.
    pub left: u32,
    /// The user deleted the models: none comes by itself.
    pub off: bool,
    /// How often in a row the app ended while the one in use was being opened or asked for the first time.
    pub strikes: u32,
}
impl Kept {
    pub fn read(root: &Path) -> Kept {
        std::fs::read(root.join("state.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, root: &Path) -> Result<(), String> {
        let (new, to) = (root.join("state.new"), root.join("state.json"));
        std::fs::create_dir_all(root).and_then(|_| std::fs::write(&new, serde_json::to_vec(self).unwrap_or_default())).and_then(|_| std::fs::rename(&new, &to)).map_err(|e| e.to_string())
    }
    /// Whether this one is taken. `asked`: the user wants it, also one they went back from or that did not pass here before.
    fn wants(&self, v: u32, asked: bool) -> bool {
        v >= self.highest && v != self.now && (asked || !(self.off || self.bad.contains(&v) || self.left == v))
    }
    /// The one in use does not work: it goes, and the one before is back.
    pub fn broke(&mut self, root: &Path) {
        let bad = std::mem::replace(&mut self.now, std::mem::take(&mut self.before));
        self.strikes = 0;
        if bad != 0 {
            self.bad.insert(bad);
            let _ = std::fs::remove_dir_all(home(root, bad));
        }
    }
    /// The user wants the one before. The other stays, to change their mind.
    pub fn back(&mut self) -> bool {
        if self.before == 0 {
            return false;
        }
        std::mem::swap(&mut self.now, &mut self.before);
        self.left = if self.now < self.before { self.before } else { 0 };
        self.strikes = 0;
        true
    }
}
pub fn home(root: &Path, version: u32) -> PathBuf {
    root.join(version.to_string())
}

/// A file's name and nothing more: no folder, no drive, nothing Windows keeps for itself.
fn plain(n: &str) -> bool {
    let stem = n.split('.').next().unwrap_or("").to_ascii_lowercase();
    let kept = matches!(stem.as_str(), "con" | "prn" | "aux" | "nul") || (stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")));
    !n.is_empty() && n.len() < 64 && !n.starts_with('.') && !n.ends_with('.') && !n.contains("..") && !kept && !n.eq_ignore_ascii_case("pack.json") && !n.to_ascii_lowercase().ends_with(".part") && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// A list whose signature is right: what is in it. None when it is for a later app or engine.
pub fn read(text: &str, sig: &str, key: &str, app: &str) -> Result<Option<Pack>, Why> {
    if !updater::verify_with(key, SIGNED, &updater::sha256_hex(text.as_bytes()), sig) {
        return Err(Why::Signature);
    }
    let broken = |e: &str| Why::Broken(format!("pack.json: {e}"));
    // the numbers first: the rest of a later kind of list may look otherwise
    let v: Value = serde_json::from_str(text).map_err(|e| broken(&e.to_string()))?;
    let n = |k: &str| v[k].as_u64().ok_or_else(|| broken(k));
    if n("pack")? > PACK as u64 || n("engine")? > moonluna::ENGINE as u64 || v["minApp"].as_str().is_some_and(|m| updater::compare(m, app).is_gt()) {
        return Ok(None);
    }
    let p: Pack = serde_json::from_value(v).map_err(|e| broken(&e.to_string()))?;
    let mut names = BTreeSet::new();
    for f in &p.files {
        if !plain(&f.name) || !names.insert(f.name.to_ascii_lowercase()) {
            return Err(broken(&format!("a name that is none: {:?}", f.name)));
        }
        if f.size > FILE || f.sha256.len() != 64 || !f.sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(broken(&f.name));
        }
    }
    if p.version == 0 || p.files.iter().any(|f| f.size == 0) || p.files.iter().map(|f| f.size).sum::<u64>() > WHOLE || !["words.bin", "weights-1.bin", "check.jsonl"].iter().all(|n| names.contains(*n)) {
        return Err(broken("not whole"));
    }
    Ok(Some(p))
}

pub fn is(p: &Path, f: &Listed) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == f.size) && updater::sha256_file(p).is_ok_and(|s| s.eq_ignore_ascii_case(&f.sha256))
}

/// A job as the packs write it down: `{"job": "app.close", "parts": {"app": "Spotify'ı"}}`, a part pointed at as `{"ref": "…"}`.
fn job(v: &Value) -> Option<Job> {
    let parts = match v.get("parts") {
        None => vec![],
        Some(p) => p.as_object()?.iter().map(|(n, p)| Some((n.clone(), match p { Value::String(s) => Part::Said(s.clone()), p => Part::Ref(p["ref"].as_str()?.into()) }))).collect::<Option<_>>()?,
    };
    Some(Job { id: v["job"].as_str()?.into(), parts })
}
/// The same jobs in the same order; in which order the parts of one are told says nothing.
fn same(a: &[Job], b: &[Job]) -> bool {
    let sorted = |j: &Job| { let mut p = j.parts.clone(); p.sort_by(|x, y| x.0.cmp(&y.0)); p };
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.id == b.id && sorted(a) == sorted(b))
}

/// The model answers every sentence its pack brought the way it did where it was made.
pub fn passes(m: &dyn Mind, sentences: &str) -> Result<(), String> {
    let mut asked = 0;
    for l in sentences.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(l).map_err(|e| format!("check.jsonl: {e}"))?;
        let list = |k: &str| v[k].as_array().map(|a| a.iter().map(job).collect::<Option<Vec<_>>>()).unwrap_or(Some(vec![])).ok_or("check.jsonl: a job that is none");
        let (say, before, want) = (v["say"].as_str().ok_or("check.jsonl: nothing said")?, list("before")?, list("jobs")?);
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.ask(say, &before))).map_err(|_| format!("gave up at: {say}"))?;
        if !same(&got.jobs, &want) || (!want.is_empty() && got.sure < SURE) {
            return Err(format!("{say}: {got:?}"));
        }
        asked += 1;
    }
    if asked == 0 { Err("check.jsonl: empty".into()) } else { Ok(()) }
}

/// Makes a model ready from its folder.
pub type Open<'a> = &'a dyn Fn(&Path) -> Result<Arc<dyn Mind>, String>;

/// Everything a look for a new model needs to know.
pub struct Shelf<'a> {
    pub root: &'a Path,
    pub key: &'a str,
    pub app: &'a str,
    pub from: &'a dyn Source,
    pub open: Open<'a>,
    pub free: &'a dyn Fn() -> u64,
    /// Whether it may go on now.
    pub may: &'a dyn Fn() -> bool,
    /// How much of the download is there: (bytes, of).
    pub tell: &'a dyn Fn(u64, u64),
}

/// Whether a newer model lies in the store, by its list alone; nothing is fetched or kept.
pub fn peek(root: &Path, key: &str, app: &str, from: &dyn Source) -> Result<Option<Pack>, Why> {
    let Some((text, sig)) = from.latest().map_err(Why::Away)? else { return Ok(None) };
    Ok(read(&text, &sig, key, app)?.filter(|p| Kept::read(root).wants(p.version, false)))
}

impl Shelf<'_> {
    /// Looks for a newer model and puts it in place. `asked`: the user wants it now, also one they went back from or that did not
    /// pass here before. Some(version) when there is a new one.
    pub fn renew(&self, asked: bool) -> Result<Option<u32>, Why> {
        let kept = Kept::read(self.root);
        if kept.off && !asked {
            return Ok(None);
        }
        if !(self.may)() {
            return Err(Why::Later);
        }
        let Some((text, sig)) = self.from.latest().map_err(Why::Away)? else { return Ok(None) };
        let Some(p) = read(&text, &sig, self.key, self.app)? else { return Ok(None) };
        if !kept.wants(p.version, asked) {
            return Ok(None);
        }
        // the user may have pressed something meanwhile: what is kept is read again before it is changed
        let change = |f: &mut dyn FnMut(&mut Kept)| { let mut k = Kept::read(self.root); f(&mut k); k.save(self.root).map(|_| k).map_err(Why::Broken) };
        change(&mut |k| k.highest = k.highest.max(p.version))?;

        let dir = self.root.join(format!("{}.part", p.version));
        std::fs::create_dir_all(&dir).map_err(|e| Why::Broken(e.to_string()))?;
        self.fetch(&p, &dir, &kept)?;
        for (n, b) in [("pack.json", &text), ("pack.json.sig", &sig)] {
            std::fs::write(dir.join(n), b).map_err(|e| Why::Broken(e.to_string()))?;
        }
        // nothing lies there that the list does not name
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if !n.starts_with("pack.json") && !p.files.iter().any(|f| f.name == n) {
                let _ = std::fs::remove_file(e.path()).or_else(|_| std::fs::remove_dir_all(e.path()));
            }
        }
        let tried = (self.open)(&dir).and_then(|m| passes(&*m, &std::fs::read_to_string(dir.join("check.jsonl")).map_err(|e| e.to_string())?));
        if let Err(e) = tried {
            let _ = std::fs::remove_dir_all(&dir);
            change(&mut |k| { k.bad.insert(p.version); })?;
            return Err(Why::Failed(e));
        }
        self.place(&dir, p.version)?;
        let k = change(&mut |k| {
            if k.now != 0 && k.now != p.version {
                k.before = k.now;
            }
            k.now = p.version;
            k.bad.remove(&p.version);
            (k.left, k.off, k.strikes) = (0, false, 0);
        })?;
        tidy(self.root, &k);
        Ok(Some(p.version))
    }

    /// Every file of the list lies in `dir` afterwards, each looked at.
    fn fetch(&self, p: &Pack, dir: &Path, kept: &Kept) -> Result<(), Why> {
        let have: Vec<(PathBuf, Listed)> = [kept.now, kept.before].iter().filter(|v| **v != 0).flat_map(|v| {
            let d = home(self.root, *v);
            let files = std::fs::read(d.join("pack.json")).ok().and_then(|b| serde_json::from_slice::<Pack>(&b).ok()).map(|p| p.files).unwrap_or_default();
            files.into_iter().filter(|f| plain(&f.name)).map(move |f| (d.join(&f.name), f)).collect::<Vec<_>>()
        }).collect();
        let mut missing: Vec<&Listed> = vec![];
        for f in &p.files {
            let to = dir.join(&f.name);
            if is(&to, f) {
                continue;
            }
            // the same piece in a model that is here is not fetched again
            let _ = std::fs::remove_file(&to);
            if let Some((old, _)) = have.iter().find(|(_, h)| h.sha256 == f.sha256) {
                if (std::fs::hard_link(old, &to).is_ok() || std::fs::copy(old, &to).is_ok()) && is(&to, f) {
                    continue;
                }
                let _ = std::fs::remove_file(&to);
            }
            missing.push(f);
        }
        let begun = |f: &Listed| std::fs::metadata(part_of(&dir.join(&f.name))).map_or(0, |m| m.len().min(f.size));
        let all: u64 = missing.iter().map(|f| f.size).sum();
        let need = missing.iter().map(|f| f.size - begun(f)).sum::<u64>() + ROOM;
        let free = (self.free)();
        if !missing.is_empty() && free < need {
            return Err(Why::Room(need - free));
        }
        let mut done = 0;
        for f in missing {
            let to = dir.join(&f.name);
            let mut fine = false;
            for _ in 0..2 {
                if !(self.may)() {
                    return Err(Why::Later);
                }
                let mut stopped = false;
                let got = self.from.file(&f.sha256, &to, &mut |n| {
                    (self.tell)(done + n.min(f.size), all);
                    // (one that sends more than there is would fill the disk)
                    stopped = !(self.may)();
                    !stopped && n <= f.size
                });
                if stopped {
                    return Err(Why::Later);
                }
                if let Err(e) = got {
                    if begun(f) == f.size {
                        let _ = std::fs::remove_file(part_of(&to));
                    }
                    return Err(Why::Away(e));
                }
                fine = is(&to, f);
                if fine {
                    break;
                }
                // begun by one version and ended by another, or spoilt on the way: once more, from the start
                let _ = std::fs::remove_file(&to);
            }
            if !fine {
                return Err(Why::Broken(f.name.clone()));
            }
            done += f.size;
            (self.tell)(done, all);
        }
        Ok(())
    }

    /// The folder gets its name. Something that looks at new files may hold one of them for a moment.
    fn place(&self, dir: &Path, version: u32) -> Result<(), Why> {
        let to = home(self.root, version);
        let _ = std::fs::remove_dir_all(&to);
        let mut last = String::new();
        for i in 0..20 {
            match std::fs::rename(dir, &to) {
                Ok(()) => return Ok(()),
                Err(e) => last = e.to_string(),
            }
            std::thread::sleep(std::time::Duration::from_millis(50 * (i + 1).min(6)));
        }
        Err(Why::Broken(last))
    }
}

/// Where a download that is not whole yet lies (components.rs).
pub fn part_of(to: &Path) -> PathBuf {
    match to.extension().and_then(|e| e.to_str()) {
        Some(x) => to.with_extension(format!("{x}.part")),
        None => to.with_extension("part"),
    }
}

/// Models that are neither in use nor the one to go back to are deleted, and so is what was begun of one that is too old by now.
pub fn tidy(root: &Path, k: &Kept) {
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let old = match n.strip_suffix(".part") {
            Some(v) => v.parse::<u32>().is_ok_and(|v| v <= k.now),
            None => n.parse::<u32>().is_ok_and(|v| v != k.now && v != k.before),
        };
        if old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

#[cfg(test)]
#[path = "pack_tests.rs"]
mod tests;
