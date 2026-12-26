//! Signing in through an account somebody already has (Google, Discord, GitHub), in their own browser. OpenRouter and ChatGPT are
//! connected through the same door (`router`, `chatgpt`).
//!
//! FoolMoon never sees that account's password. The browser comes back to a door on this PC alone (127.0.0.1), open only while it is
//! waited for, on an address nobody can guess. What it brings is a code that works once, and only with a secret that never left this
//! process (PKCE).

use crate::cloud::random;
use crate::tools::enc;
use sha2::Digest;
use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The ways there are, in the order they are shown.
pub const WAYS: [&str; 3] = ["google", "discord", "github"];
/// So long is the browser waited for.
const PATIENCE: Duration = Duration::from_secs(5 * 60);
/// Counts up when the wait is given up, or a new one begins.
static ROUND: AtomicU64 = AtomicU64::new(0);

/// base64 for addresses, without the filling at the end.
fn b64url(b: &[u8]) -> String {
    mooncall::look::b64(b).trim_end_matches('=').replace('+', "-").replace('/', "_")
}
fn challenge(secret: &str) -> String {
    b64url(&sha2::Sha256::digest(secret.as_bytes()))
}

/// A word nobody can guess.
pub fn word() -> String {
    b64url(&random::<18>())
}

pub struct Door {
    listener: TcpListener,
    path: String,
    /// Proves that whoever brings the code is who asked for it.
    pub secret: String,
    /// Comes back with the code, where the address itself is no secret. Empty: the address is.
    pub state: String,
    /// The name this PC was given on the other side, where one is given with the code.
    pub issued: RefCell<String>,
    round: u64,
}
#[derive(Debug, PartialEq)]
pub enum Came {
    Code(String),
    /// What the other side said went wrong.
    No(String),
    GivenUp,
    TooLate,
}

impl Door {
    pub fn open() -> std::io::Result<Door> {
        Door::make(format!("/foolmoon/{}", word()), String::new())
    }
    /// For a side that wants the same address every time: what cannot be guessed is then the word that comes back with the code.
    pub fn at(path: &str) -> std::io::Result<Door> {
        Door::make(path.into(), word())
    }
    fn make(path: String, state: String) -> std::io::Result<Door> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        Ok(Door { listener, path, secret: b64url(&random::<48>()), state, issued: RefCell::default(), round: ROUND.fetch_add(1, Ordering::SeqCst) + 1 })
    }
    pub fn port(&self) -> u16 {
        self.listener.local_addr().map_or(0, |a| a.port())
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    /// The address the browser comes back to.
    pub fn back(&self) -> String {
        format!("http://127.0.0.1:{}{}", self.port(), self.path)
    }
    /// What is told of the secret beforehand.
    pub fn challenge(&self) -> String {
        challenge(&self.secret)
    }
    /// The page to open in the browser.
    pub fn page(&self, base: &str, way: &str) -> String {
        format!("{base}/auth/v1/authorize?provider={way}&redirect_to={}&code_challenge={}&code_challenge_method=s256", enc(&self.back()), challenge(&self.secret))
    }
    pub fn wait(&self, tr: bool) -> Came {
        self.wait_for(PATIENCE, tr)
    }
    fn wait_for(&self, patience: Duration, tr: bool) -> Came {
        let end = Instant::now() + patience;
        while Instant::now() < end {
            if ROUND.load(Ordering::SeqCst) != self.round {
                return Came::GivenUp;
            }
            match self.listener.accept() {
                Ok((c, _)) => {
                    if let Some(came) = self.hear(c, tr) {
                        return came;
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(80)),
            }
        }
        Came::TooLate
    }
    /// One visit. Anything that is not the browser coming back is turned away, and the wait goes on.
    fn hear(&self, mut c: TcpStream, tr: bool) -> Option<Came> {
        c.set_nonblocking(false).ok()?;
        c.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
        c.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
        let (mut head, mut b) = (vec![], [0; 2048]);
        while head.len() < 16 * 1024 && !head.windows(4).any(|w| w == b"\r\n\r\n") {
            match c.read(&mut b) {
                Ok(n) if n > 0 => head.extend_from_slice(&b[..n]),
                _ => break,
            }
        }
        let head = String::from_utf8_lossy(&head);
        let target = head.strip_prefix("GET ")?.split(' ').next()?;
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        if path != self.path {
            let _ = c.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
            return None;
        }
        let of = |k: &str| query.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| String::from_utf8_lossy(&crate::packs::percent_decode(&p.1.replace('+', " "))).into_owned()).filter(|v| !v.is_empty());
        if !self.state.is_empty() && of("state").as_deref() != Some(&self.state) {
            let _ = c.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
            return None;
        }
        *self.issued.borrow_mut() = of("client_id").unwrap_or_default();
        let came = of("code").map(Came::Code).or_else(|| of("error_description").or_else(|| of("error")).map(Came::No));
        let (title, text) = match (&came, tr) {
            (Some(Came::Code(_)), true) => ("Tamam", "FoolMoon’a dönebilirsin. Bu sekmeyi kapat."),
            (Some(Came::Code(_)), false) => ("Done", "You can go back to FoolMoon and close this tab."),
            (_, true) => ("Giriş yapılamadı", "FoolMoon’a dönüp yeniden dene."),
            (_, false) => ("That did not work", "Go back to FoolMoon and try again."),
        };
        // some answers come behind a #, which only the page itself can read; it brings them once more
        let again = if came.is_none() { "<script>location.hash.length>1&&location.replace(location.pathname+'?'+location.hash.slice(1))</script>" } else { "" };
        let page = format!("<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'><title>FoolMoon</title><style>body{{margin:0;min-height:100vh;display:grid;place-items:center;font:16px 'Segoe UI Variable','Segoe UI',sans-serif;background:#171415;color:#f3eeec;text-align:center}}h1{{font-size:26px;margin:0 0 8px}}p{{margin:0;color:#b9afac}}</style>{again}<main><h1>{title}</h1><p>{text}</p></main>");
        let _ = write!(c, "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-store\r\nreferrer-policy: no-referrer\r\nconnection: close\r\n\r\n{page}", page.len());
        came
    }
}

/// A new door ends the wait at the one before, so the tests that open one take turns.
#[cfg(test)]
pub fn turn() -> std::sync::MutexGuard<'static, ()> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Stops waiting for the browser.
pub fn give_up() {
    ROUND.fetch_add(1, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(at: &str, path: &str) -> String {
        let mut c = TcpStream::connect(at).unwrap();
        write!(c, "GET {path} HTTP/1.1\r\nhost: x\r\n\r\n").unwrap();
        let mut s = String::new();
        let _ = c.read_to_string(&mut s);
        s
    }

    /// One test, because a new door ends the wait at the one before.
    #[test]
    fn the_browser_comes_back_to_a_door_of_its_own() {
        let _turn = turn();
        // the example of the standard itself (RFC 7636, appendix B)
        assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");

        let d = Door::open().unwrap();
        assert!((43..=128).contains(&d.secret.len()));
        let page = d.page("https://x.example", "discord");
        assert!(page.starts_with("https://x.example/auth/v1/authorize?provider=discord&redirect_to=http%3A%2F%2F127.0.0.1%3A") && !page.contains(&d.secret));
        let (at, path) = (d.listener.local_addr().unwrap().to_string(), d.path.clone());
        let t = std::thread::spawn(move || {
            // a visitor that says nothing, one that guesses, and an answer behind a # come first
            drop(TcpStream::connect(&at).unwrap());
            let guess = visit(&at, "/foolmoon/guess?code=evil");
            let hash = visit(&at, &path);
            (guess, hash, visit(&at, &format!("{path}?code=a%2Db+c")))
        });
        assert_eq!(d.wait_for(Duration::from_secs(20), false), Came::Code("a-b c".into()));
        let (guess, hash, done) = t.join().unwrap();
        assert!(guess.starts_with("HTTP/1.1 404") && hash.contains("location.hash") && done.contains("go back to FoolMoon") && !done.contains("<script"));

        let d = Door::open().unwrap();
        let (at, path) = (d.listener.local_addr().unwrap().to_string(), d.path.clone());
        let t = std::thread::spawn(move || visit(&at, &format!("{path}?error=access_denied&error_description=The+user+said+no%3Cb%3E")));
        assert_eq!(d.wait_for(Duration::from_secs(20), true), Came::No("The user said no<b>".into()));
        assert!(!t.join().unwrap().contains("said no"), "nothing of the address is put in the page");

        // an address that is always the same: only the word that went out opens it
        let d = Door::at("/auth/callback").unwrap();
        let (at, state) = (d.listener.local_addr().unwrap().to_string(), d.state.clone());
        let t = std::thread::spawn(move || (visit(&at, "/auth/callback?code=evil&state=guess"), visit(&at, "/auth/callback?code=evil"), visit(&at, &format!("/auth/callback?code=ok&client_id=mine&state={state}"))));
        assert_eq!(d.wait_for(Duration::from_secs(20), true), Came::Code("ok".into()));
        assert_eq!(*d.issued.borrow(), "mine");
        let (a, b, c) = t.join().unwrap();
        assert!(a.starts_with("HTTP/1.1 404") && b.starts_with("HTTP/1.1 404") && c.starts_with("HTTP/1.1 200"));

        let d = Door::open().unwrap();
        assert_eq!(d.wait_for(Duration::from_millis(50), true), Came::TooLate);
        give_up();
        assert_eq!(d.wait_for(Duration::from_secs(20), true), Came::GivenUp);
    }
}
