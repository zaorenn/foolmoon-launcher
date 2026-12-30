//! How much of this PC the outside sees: four levels, named after the moon as it hides.
//!
//! - Full moon: as everything else is set. Half moon: nobody finds you, friends only. Crescent: friends do not see what you do or
//!   where you are, and no file comes in. New moon: nothing leaves this PC through FoolMoon, and nobody reaches it.
//! - The new moon is one door: every request of the app goes through `gate`, which lets it reach this PC alone. What does not go
//!   that way (MoonCall, other programs that go online, the browser, scripts) asks `shut` first. A test looks that none goes past it.

use crate::settings;
use crate::Lock;
use crate::tools::t;
use serde_json::{json, Value};
use std::cell::Cell;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Full,
    Half,
    Crescent,
    New,
}
impl Level {
    /// Settings hold a word. One that is not known is the most private: never more open than was asked for.
    fn of(word: &str) -> Level {
        match word {
            "" | "full" => Level::Full,
            "half" => Level::Half,
            "crescent" => Level::Crescent,
            _ => Level::New,
        }
    }
    fn word(self) -> &'static str {
        match self {
            Level::Full => "",
            Level::Half => "half",
            Level::Crescent => "crescent",
            Level::New => "new",
        }
    }
}

pub fn level() -> Level {
    Level::of(&settings::stored().privacy)
}
pub fn closed() -> bool {
    level() == Level::New
}
pub fn words() -> String {
    t("Yeni Ay açık: bu bilgisayardan dışarı hiçbir şey çıkmıyor. Ayarlar ▸ Gizlilik'ten değiştirebilirsin.", "New Moon is on: nothing leaves this PC. You can change it in Settings ▸ Privacy.")
}
/// For what goes out by another way than `gate`.
pub fn shut() -> Result<(), String> {
    if closed() { Err(words()) } else { Ok(()) }
}
/// Whether opening this shows something to the internet.
pub fn outward(target: &str) -> bool {
    let t = target.trim().to_ascii_lowercase();
    ["http:", "https:", "www.", "mailto:"].iter().any(|p| t.starts_with(p))
}

fn here(host: &str) -> bool {
    let h = host.trim_start_matches('[').trim_end_matches(']');
    h.eq_ignore_ascii_case("localhost") || h.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback())
}
thread_local! {
    /// Taking the profile off the server is the one thing that still goes out, on the way into the new moon.
    static LAST: Cell<bool> = const { Cell::new(false) };
}

struct LastGuard;
impl LastGuard {
    fn enter() -> Self {
        LAST.set(true);
        Self
    }
}
impl Drop for LastGuard {
    fn drop(&mut self) {
        LAST.set(false);
    }
}

/// Every connection of the app is made with this (`.middleware(crate::veil::gate)`).
pub fn gate(req: ureq::http::Request<ureq::SendBody>, next: ureq::middleware::MiddlewareNext) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    if closed() && !LAST.get() && !req.uri().host().is_some_and(here) {
        return Err(ureq::Error::Other(words().into()));
    }
    next.handle(req)
}

static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn choose(app: &AppHandle, to: Level) -> Result<Value, String> {
    let _turn = TURN.guard();
    let was = level();
    // MoonCall starts again to hide or show where this PC is
    let again = (was >= Level::Crescent) != (to >= Level::Crescent);
    if again && to != Level::New && crate::call::busy() {
        return Err(t("Önce görüşmeyi bitir, sonra değiştir.", "End the call first, then change it."));
    }
    let mut s = settings::stored();
    s.privacy = to.word().into();
    settings::put(s);
    if to == Level::New {
        crate::call::stop();
        crate::player::stop(app);
        crate::mcp::stop_all();
        let acp = app.state::<std::sync::Arc<crate::acp::Acp>>().inner().clone();
        tauri::async_runtime::block_on(acp.stop_all());
    } else if again {
        crate::call::again(app)?;
    }
    if was == Level::New && to != Level::New {
        // the connected services stood still in the new moon
        crate::mcp::start();
    }
    let _ = app.emit("call", json!({"t": "state"}));
    let _ = app.emit("veil", to.word());
    let left = {
        let _last = LastGuard::enter();
        crate::cloud::people::follow(to).is_err()
    };
    Ok(json!({"level": to.word(), "left": left}))
}

#[tauri::command]
pub fn veil_get() -> &'static str {
    level().word()
}
/// `left`: the profile could not be taken off the server, for it was not reached.
#[tauri::command]
pub async fn veil_set(app: AppHandle, level: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || choose(&app, Level::of(&level))).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_that_is_not_known_is_never_more_open() {
        assert_eq!([Level::of(""), Level::of("half"), Level::of("crescent"), Level::of("new"), Level::of("?")], [Level::Full, Level::Half, Level::Crescent, Level::New, Level::New]);
        for l in [Level::Full, Level::Half, Level::Crescent, Level::New] {
            assert_eq!(Level::of(l.word()), l);
        }
    }

    #[test]
    fn only_this_pc_is_here() {
        for h in ["127.0.0.1", "127.8.0.1", "localhost", "[::1]"] {
            assert!(here(h), "{h}");
        }
        for h in ["192.168.1.20", "10.0.0.1", "0.0.0.0", "example.com", "localhost.example.com", "127.0.0.1.example.com", ""] {
            assert!(!here(h), "{h}");
        }
        assert!(outward(" HTTPS://a.test") && outward("mailto:a@b.c") && !outward("C:\\a.txt") && !outward("ms-settings:privacy"));
    }

    #[test]
    fn last_bypass_flag_resets_even_on_panic() {
        assert!(!LAST.get());
        let r = std::panic::catch_unwind(|| {
            let _g = LastGuard::enter();
            assert!(LAST.get());
            panic!("boom");
        });
        assert!(r.is_err());
        assert!(!LAST.get(), "LAST must never stay true after a panic");
    }

    /// Nothing new may go past the door.
    #[test]
    fn every_connection_goes_through_the_gate() {
        fn files(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() { files(&p, out) } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("veil.rs") { out.push(p) }
            }
        }
        let mut all = vec![];
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        let mut seen = 0;
        for f in all {
            let text = std::fs::read_to_string(&f).unwrap();
            for part in text.split("config_builder()").skip(1) {
                seen += 1;
                assert!(part.trim_start().starts_with(".middleware(crate::veil::gate)"), "{}", f.display());
            }
            for past in ["ureq::get(", "ureq::post(", "ureq::agent(", "new_with_defaults(", "reqwest", "HttpClient"] {
                assert!(!text.contains(past), "{past} in {}", f.display());
            }
        }
        assert!(seen > 15);
    }
}
