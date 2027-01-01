//! Luna's own model: what a sentence asks for, up to three jobs in the order they were said (crates/moonluna). It is asked after the
//! fixed rules of `intent` and before the small model everybody has; what it is not sure of goes on the way it always went.
//!
//! - It is no part of the installer: it comes as a signed pack (mind/pack.rs) from the store (mind/store.rs), for as long as Luna is
//!   open. A newer one takes its place while the app runs, and one that does not work makes way for the one before it.
//! - It is in memory only while it is used, and it runs on this PC: nothing said goes anywhere.

mod pack;
mod store;

use crate::{luna, Lock};
pub use moonluna::{Answer, Job, Part, SURE};
use pack::{Kept, Mind, Shelf, Why};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, WebviewWindow};

/// Kept in memory for this long after it was last asked.
const KEEP: Duration = Duration::from_secs(45);
/// "Close it" is about something said within this time.
const RECENT: Duration = Duration::from_secs(180);
/// So often in a row the app may end while the model is opened or first asked, before the model is taken for the reason.
const STRIKES: u32 = 2;

fn root() -> PathBuf {
    if cfg!(test) { std::env::temp_dir().join("foolmoon-tests").join("luna") } else { crate::tools::bin_dir().join("luna") }
}

/* ---- the one in use ---- */

struct Held {
    version: u32,
    mind: Arc<dyn Mind>,
    at: Instant,
    /// It has answered since it was opened.
    answered: bool,
}
static HELD: Mutex<Option<Held>> = Mutex::new(None);
static BEFORE: Mutex<Vec<(Job, Instant)>> = Mutex::new(vec![]);

/// The model in use, opened when it is not. One that does not open makes way for the one before.
fn held() -> Option<(u32, Arc<dyn Mind>, bool)> {
    let mut h = HELD.guard();
    if let Some(x) = h.as_mut() {
        x.at = Instant::now();
        return Some((x.version, x.mind.clone(), x.answered));
    }
    let root = root();
    loop {
        let mut k = Kept::read(&root);
        if k.now == 0 {
            return None;
        }
        let version = k.now;
        let opened = if k.strikes >= STRIKES {
            Err(format!("the app ended {} times with it", k.strikes))
        } else {
            k.strikes += 1;
            let _ = k.save(&root);
            let m = pack::open(&pack::home(&root, version));
            k.strikes -= 1;
            let _ = k.save(&root);
            m
        };
        match opened {
            Ok(mind) => {
                *h = Some(Held { version, mind: mind.clone(), at: Instant::now(), answered: false });
                let _ = std::thread::Builder::new().name("luna-model-rest".into()).spawn(rest);
                return Some((version, mind, false));
            }
            Err(e) => {
                crate::logs::write("foolmoon", &format!("luna's model {version}: {e}"));
                k.broke(&root);
                let _ = k.save(&root);
            }
        }
    }
}
fn rest() {
    loop {
        std::thread::sleep(KEEP);
        let mut h = HELD.guard();
        if h.as_ref().is_none_or(|x| x.at.elapsed() >= KEEP) {
            *h = None;
            return;
        }
    }
}
fn drop_held() {
    *HELD.guard() = None;
}

/// Read into memory ahead of a question: when the user begins to speak or type to MoonAgent.
pub fn wake() {
    if luna::has() {
        std::thread::spawn(held);
    }
}

/// What `say` asks for, by Luna's model; None without Luna or a model.
pub fn ask(say: &str) -> Option<Answer> {
    if !luna::has() {
        return None;
    }
    let before: Vec<Job> = BEFORE.guard().iter().filter(|(_, at)| at.elapsed() < RECENT).map(|(j, _)| j.clone()).collect();
    loop {
        let (version, m, answered) = held()?;
        let root = root();
        let count = |f: fn(u32) -> u32| { let mut k = Kept::read(&root); if k.now == version { k.strikes = f(k.strikes); let _ = k.save(&root); } };
        if !answered {
            count(|s| s + 1);
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.ask(say, &before))) {
            Ok(a) => {
                if !answered {
                    count(|_| 0);
                    if let Some(h) = HELD.guard().as_mut().filter(|h| h.version == version) {
                        h.answered = true;
                    }
                }
                return Some(a);
            }
            // a mistake in it: the one before answers this very question
            Err(_) => {
                crate::logs::write("foolmoon", &format!("luna's model {version} gave up on a question"));
                drop_held();
                let mut k = Kept::read(&root);
                if k.now == version {
                    k.broke(&root);
                    let _ = k.save(&root);
                }
                show();
            }
        }
    }
}
/// These were done just now: "close it" may be about them.
pub fn done(jobs: &[Job]) {
    let mut b = BEFORE.guard();
    b.extend(jobs.iter().map(|j| (j.clone(), Instant::now())));
    let n = b.len().saturating_sub(2);
    b.drain(..n);
}

/* ---- a newer one ---- */

static APP: OnceLock<AppHandle> = OnceLock::new();
static WATCH: OnceLock<std::thread::Thread> = OnceLock::new();
/// Goes up when Luna opens or ends.
static CHANGED: AtomicU64 = AtomicU64::new(0);
/// One look at a time, and what it is at: (bytes, of).
static LOOKING: Mutex<()> = Mutex::new(());
static BUSY: AtomicBool = AtomicBool::new(false);
static DONE: AtomicU64 = AtomicU64::new(0);
static OF: AtomicU64 = AtomicU64::new(0);
/// When it was last looked, and what stood in the way (nothing: it went well).
static LAST: Mutex<(u64, String)> = Mutex::new((0, String::new()));

/// The maker's own account sees what is being tried, everybody else with Luna what was given out.
fn channel() -> &'static str {
    if luna::maker() { "deneme" } else { "herkes" }
}
/// A connection that is paid for by the megabyte, or roams.
fn metered() -> bool {
    use windows::Networking::Connectivity::{NetworkCostType, NetworkInformation};
    let cost = NetworkInformation::GetInternetConnectionProfile().and_then(|p| p.GetConnectionCost());
    cost.is_ok_and(|c| c.NetworkCostType().is_ok_and(|t| t == NetworkCostType::Fixed || t == NetworkCostType::Variable) || c.Roaming().unwrap_or(false))
}

fn look(asked: bool) -> Result<Option<u32>, Why> {
    if !store::there() || !luna::has() {
        return Ok(None);
    }
    let Ok(_one) = LOOKING.try_lock() else { return Err(Why::Later) };
    crate::veil::shut().map_err(Why::Away)?;
    // (looked at a few times a second while bytes come in)
    let last = Mutex::new((Instant::now() - Duration::from_secs(9), true));
    let may = || {
        let mut l = last.guard();
        if l.0.elapsed() > Duration::from_secs(2) {
            *l = (Instant::now(), luna::has() && (asked || !(crate::notch::fills_a_screen(false) || metered())));
        }
        l.1
    };
    let root = root();
    let tell = |n: u64, of: u64| {
        DONE.store(n, Relaxed);
        OF.store(of, Relaxed);
        show();
    };
    BUSY.store(true, Relaxed);
    show();
    let got = Shelf { root: &root, key: &store::key(), app: crate::updater::CURRENT, from: &*store::source(channel()), open: &pack::open, free: &|| crate::engine::free_bytes(&root), may: &may, tell: &tell }.renew(asked);
    BUSY.store(false, Relaxed);
    DONE.store(0, Relaxed);
    OF.store(0, Relaxed);
    if let Ok(Some(v)) = got {
        // the next sentence goes to the new one; a question being answered ends with the old
        drop_held();
        crate::logs::write("foolmoon", &format!("luna's model {v} is in use"));
    }
    *LAST.guard() = (crate::chats::now_ms(), match &got {
        Ok(_) | Err(Why::Later) => String::new(),
        Err(e) => {
            crate::logs::write("foolmoon", &format!("luna's model: {e:?}"));
            words(e)
        }
    });
    show();
    got
}
fn words(e: &Why) -> String {
    use crate::tools::t;
    match e {
        Why::Signature => t("İnen modelin imzası tutmadı, kullanılmadı. Eskisi çalışıyor.", "The signature of the model was not right, so it was not used. The old one goes on."),
        Why::Broken(_) => t("İnen model eksik ya da bozuktu, kullanılmadı. Eskisi çalışıyor.", "The model came incomplete or damaged, so it was not used. The old one goes on."),
        Why::Failed(_) => t("Yeni model denetimden geçemedi, kullanılmadı. Eskisi çalışıyor.", "The new model did not pass its check, so it was not used. The old one goes on."),
        Why::Room(n) => t(&format!("Diskte yer yok: {} MB daha gerekiyor.", n.div_ceil(1 << 20)), &format!("The disk is full: {} MB more are needed.", n.div_ceil(1 << 20))),
        Why::Later => t("Şimdi olmadı, birazdan kendiliğinden sürecek.", "Not now; it goes on by itself in a while."),
        Why::Away(e) => e.clone(),
    }
}

/// So often it is asked whether the maker has given out a newer one, while somebody is at the PC; the answer is a page of text.
const PEEK: Duration = Duration::from_secs(300);
/// It takes a newer one by itself after so long, told of it or not.
const TAKE: Duration = Duration::from_secs(6 * 3600);

/// A model that was given out a moment ago is told in the notch, where one press brings it. The first one of a PC comes without asking.
fn peek(told: &mut u32) -> Result<(), Why> {
    if !store::there() || !luna::has() || BUSY.load(Relaxed) || crate::notch::fills_a_screen(false) {
        return Ok(());
    }
    crate::veil::shut().map_err(Why::Away)?;
    let Some(p) = pack::peek(&root(), &store::key(), crate::updater::CURRENT, &*store::source(channel()))? else { return Ok(()) };
    if Kept::read(&root()).now == 0 {
        return look(false).map(drop);
    }
    if p.version != *told {
        *told = p.version;
        if let Some(a) = APP.get() {
            let _ = a.emit("luna-model-new", json!({"version": p.version, "notes": p.notes}));
        }
    }
    Ok(())
}
/// Looks a minute after the start, every six hours and when Luna opens, and asks every few minutes in between; what a game or a costly
/// connection held up is tried again soon.
pub fn watch(app: AppHandle) {
    let _ = APP.set(app);
    if !store::there() {
        return;
    }
    let _ = std::thread::Builder::new().name("luna-model".into()).spawn(|| {
        let _ = WATCH.set(std::thread::current());
        std::thread::park_timeout(Duration::from_secs(60));
        let mut told = 0;
        loop {
            let later = look(false) == Err(Why::Later);
            let (since, until) = (Instant::now(), if later { Duration::from_secs(600) } else { TAKE });
            // (a store that does not answer is not asked again for half an hour)
            let every = store::hurry().unwrap_or(PEEK);
            let mut wait = every;
            while since.elapsed() < until {
                let before = CHANGED.load(Relaxed);
                std::thread::park_timeout(wait.min(until));
                if CHANGED.load(Relaxed) != before {
                    break;
                }
                if since.elapsed() < until && (every != PEEK || crate::away::idle_ms() < PEEK.as_millis() as u64) {
                    wait = if matches!(peek(&mut told), Err(Why::Away(_))) { every * 6 } else { every };
                }
            }
        }
    });
}
/// Luna opened or ended: looked at again now.
pub fn luna_changed() {
    if !luna::has() {
        drop_held();
    }
    // the last minutes are held with Luna alone: dropped when it ends, held again when it is back
    if luna::has() != crate::snap::replay_on() {
        crate::snap::hold_as_set();
    }
    CHANGED.fetch_add(1, Relaxed);
    if let Some(t) = WATCH.get() {
        t.unpark();
    }
    show();
}

/* ---- Settings ▸ Luna ---- */

fn state() -> Value {
    let root = root();
    let k = Kept::read(&root);
    let of = |v: u32| std::fs::read(pack::home(&root, v).join("pack.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or_default();
    let (now, before) = (of(k.now), of(k.before));
    // pieces the two share lie on the disk once
    let mut seen = std::collections::BTreeSet::new();
    let size: u64 = [&now, &before].iter().flat_map(|p| p["files"].as_array().into_iter().flatten()).filter(|f| seen.insert(f["sha256"].as_str())).filter_map(|f| f["size"].as_u64()).sum();
    let (checked, err) = LAST.guard().clone();
    json!({
        "there": store::there(), "version": k.now, "before": k.before, "notes": now["notes"], "size": size, "off": k.off,
        "busy": BUSY.load(Relaxed), "done": DONE.load(Relaxed), "of": OF.load(Relaxed), "checked": checked, "err": err, "maker": luna::maker(),
    })
}
fn show() {
    if let Some(a) = APP.get() {
        let _ = a.emit("luna-model", state());
    }
}
#[tauri::command]
pub async fn mind_state() -> Value {
    tauri::async_runtime::spawn_blocking(state).await.unwrap_or_default()
}
async fn work<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}
/// "Look now"; also brings back a model that was deleted or gone back from. Whether there was a new one.
#[tauri::command]
pub async fn mind_look() -> Result<bool, String> {
    work(|| look(true).map(|v| v.is_some()).map_err(|e| words(&e))).await
}
#[tauri::command]
pub async fn mind_back() -> Result<Value, String> {
    work(|| {
        let _one = LOOKING.guard();
        let mut k = Kept::read(&root());
        if k.back() {
            k.save(&root())?;
            drop_held();
        }
        show();
        Ok(state())
    })
    .await
}
#[tauri::command]
pub async fn mind_delete() -> Result<Value, String> {
    work(|| {
        let _one = LOOKING.guard();
        drop_held();
        let k = Kept { now: 0, before: 0, left: 0, strikes: 0, off: true, ..Kept::read(&root()) };
        k.save(&root())?;
        for e in std::fs::read_dir(root()).into_iter().flatten().flatten().filter(|e| e.path().is_dir()) {
            std::fs::remove_dir_all(e.path()).map_err(|e| e.to_string())?;
        }
        show();
        Ok(state())
    })
    .await
}
/// For the maker: a folder is chosen, looked through and shown to the maker's own account. The number of the model, or None when nothing was chosen.
#[tauri::command]
pub async fn mind_bring(window: WebviewWindow) -> Result<Option<u32>, String> {
    let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    work(move || {
        if !luna::maker() {
            return Err(crate::tools::t("Modelleri yalnız FoolMoon'u yapan yükleyebilir.", "Only whoever makes FoolMoon can bring models."));
        }
        let Some(dir) = crate::dialog::pick_folder(owner, &crate::tools::t("Model paketinin klasörü", "The folder of the model's pack"), None) else { return Ok(None) };
        let _one = LOOKING.guard();
        BUSY.store(true, Relaxed);
        let r = store::bring(&dir, &|n, of| { DONE.store(n, Relaxed); OF.store(of, Relaxed); show(); });
        BUSY.store(false, Relaxed);
        DONE.store(0, Relaxed);
        OF.store(0, Relaxed);
        show();
        if let Err(e) = &r {
            crate::logs::write("foolmoon", &format!("luna's model could not go out: {e}"));
        }
        r.map(Some)
    })
    .await
}
/// For the maker: the model in use here goes out to everybody with Luna.
#[tauri::command]
pub async fn mind_share() -> Result<u32, String> {
    work(|| {
        let v = Kept::read(&root()).now;
        if !luna::maker() || v == 0 {
            return Err(crate::tools::t("Önce modeli yükleyip burada dene.", "Bring the model and try it here first."));
        }
        store::share(v).map(|_| v)
    })
    .await
}
