//! What a sentence said in no fixed way asks for, by the small model in crates/moonmean. It is asked only after the fixed rules
//! of `intent`; what it is not sure of is left to the chosen model. It is in memory only while it is used.

use crate::Lock;
pub use moonmean::Meant;
use moonmean::Model;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How sure it has to be before something is done.
pub const SURE: f32 = 0.7;
/// Kept in memory for this long after it was last asked.
const KEEP: Duration = Duration::from_secs(45);

static HELD: Mutex<Option<(Arc<Model>, Instant)>> = Mutex::new(None);

fn file() -> Option<std::path::PathBuf> {
    let by = std::env::current_exe().ok()?.parent()?.join("moon-meaning.bin");
    if by.is_file() {
        return Some(by);
    }
    // (while building and testing it is read from the sources)
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/moonmean/model/moon-meaning.bin");
    (cfg!(debug_assertions) && src.is_file()).then_some(src)
}

fn held() -> Option<Arc<Model>> {
    let mut h = HELD.guard();
    if let Some((m, at)) = h.as_mut() {
        *at = Instant::now();
        return Some(m.clone());
    }
    let m = Arc::new(Model::read(&std::fs::read(file()?).ok()?)?);
    *h = Some((m.clone(), Instant::now()));
    std::thread::spawn(|| loop {
        std::thread::sleep(KEEP);
        let mut h = HELD.guard();
        if h.as_ref().is_none_or(|(_, at)| at.elapsed() >= KEEP) {
            *h = None;
            return;
        }
    });
    Some(m)
}

/// Read into memory ahead of a question: when the user begins to speak or type to MoonAgent.
pub fn wake() {
    std::thread::spawn(held);
}

/// What `text` most likely asks for, sure or not.
pub fn guess(text: &str) -> Option<Meant> {
    held()?.ask(text)
}

/// What `text` asks for, when it is sure of it and it is something FoolMoon can do.
pub fn of(text: &str) -> Option<Meant> {
    held()?.ask(text).filter(|m| m.sure >= SURE && m.what != "chat")
}

