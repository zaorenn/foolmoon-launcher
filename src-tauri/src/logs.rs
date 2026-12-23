//! A small log on disk, in %APPDATA%\app.foolmoon\logs (a folder in %TEMP% for tests). foolmoon.log has starts and what went
//! wrong (a crash, with the thread and the line it happened on); agent.log has one line for each
//! step MoonAgent took, by its title only, so it shows what was read and changed without keeping
//! what was in it; ui.log has what failed in a window with nothing there to catch it. A file is
//! moved aside at 1 MB, keeping the one before, so the folder stays at a few megabytes.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

const MAX: u64 = 1 << 20;
static WRITING: Mutex<()> = Mutex::new(());

pub fn dir() -> PathBuf {
    crate::store::dir().join("logs")
}

fn stamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// What the glass has to say (how it looks at the screen, why it gave up) goes into foolmoon.log too.
struct Said;
impl log::Log for Said {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info && m.target().starts_with("rf_glass")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            write("foolmoon", &r.args().to_string());
        }
    }
    fn flush(&self) {}
}

/// One line, newlines folded, into `<name>.log`.
pub fn write(name: &str, line: &str) {
    let _g = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let d = dir();
    let _ = std::fs::create_dir_all(&d);
    let p = d.join(format!("{name}.log"));
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > MAX) {
        let _ = std::fs::rename(&p, d.join(format!("{name}.1.log")));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{} {}", stamp(), one_line(line));
    }
}

fn one_line(s: &str) -> String {
    s.trim().replace("\r\n", " / ").replace(['\n', '\r'], " / ").chars().take(600).collect()
}

/// Writes every panic to foolmoon.log (thread, file and line, message) before the usual handling.
/// With panics unwinding, a panic ends only the thread or task it happened in, and this line says
/// which one it was.
pub fn catch_panics() {
    if log::set_logger(&Said).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let name = std::thread::current().name().unwrap_or("unnamed").to_string();
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let msg = info.payload_as_str().unwrap_or("");
        write("foolmoon", &format!("panic in thread '{name}' at {at}: {msg}"));
        usual(info);
    }));
    write("foolmoon", &format!("FoolMoon {} started", env!("CARGO_PKG_VERSION")));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_line_on_one_line() {
        assert_eq!(one_line(" a\r\nb\nc "), "a / b / c");
        assert_eq!(one_line(&"x".repeat(900)).len(), 600);
    }
}
