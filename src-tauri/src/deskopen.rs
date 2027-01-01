//! What is open in the windows of a desk (desks.rs): the browser's tabs, the folder of an Explorer window, the paper in Word. Kept
//! with the desk when it is saved, and opened again with it. Windows of a private session are left out.

use crate::desks::Seat;
use crate::sticky::says;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

const TABS: usize = 40;
/// Programs that give every file a window of its own; one that shows another file is not the window that was meant.
const ONE_EACH: [&str; 7] = ["winword.exe", "excel.exe", "powerpnt.exe", "explorer.exe", "wordpad.exe", "soffice.bin", "acrobat.exe"];

fn exe(s: &Seat) -> String {
    s.exe.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase()
}
fn web(u: &str) -> bool {
    (u.starts_with("https://") || u.starts_with("http://")) && u.len() < 4096 && !u.chars().any(char::is_control)
}

/// A window of a private session, by what the browser adds to its title. Pure.
fn private(title: &str) -> bool {
    let n = crate::text::fold(title);
    let end: Vec<&str> = n.split([' ', '(', ')', '-', '—', '–']).filter(|w| !w.is_empty()).rev().take(6).collect();
    end.iter().any(|w| ["inprivate", "incognito", "gizli", "private"].iter().any(|p| crate::text::fold(p) == *w))
}

/// MoonBrowser's tabs (it leaves the private ones out itself); None when it does not answer.
fn moon_tabs() -> Option<Vec<String>> {
    let a = crate::shell::browser_ask("tabs\t200", Duration::from_millis(1500)).ok()?;
    let v: serde_json::Value = serde_json::from_str(&a).ok()?;
    let l = v.get("tabs").and_then(|t| t.as_array()).or(v.as_array())?;
    Some(l.iter().filter_map(|t| t["url"].as_str()).filter(|u| web(u)).map(String::from).collect())
}

/// The folders open in Explorer, by window.
fn folders() -> Vec<(isize, String)> {
    use windows::core::Interface;
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    use windows::Win32::UI::Shell::{IShellWindows, IWebBrowserApp, PathCreateFromUrlW, ShellWindows};
    let _com = crate::com::Com::sta();
    let mut out = Vec::new();
    unsafe {
        let Ok(all) = CoCreateInstance::<_, IShellWindows>(&ShellWindows, None, CLSCTX_ALL) else { return out };
        for i in 0..all.Count().unwrap_or(0) {
            let Some(w) = all.Item(&i.into()).ok().and_then(|d| d.cast::<IWebBrowserApp>().ok()) else { continue };
            let (Ok(h), Ok(url)) = (w.HWND(), w.LocationURL()) else { continue };
            let (mut buf, mut n) = ([0u16; 1024], 1024u32);
            if url.to_string().starts_with("file:") && PathCreateFromUrlW(&url, windows::core::PWSTR(buf.as_mut_ptr()), &mut n, 0).is_ok() {
                out.push((h.0, String::from_utf16_lossy(&buf[..n as usize])));
            }
        }
    }
    out
}

/// The names Windows remembers of what was opened lately, newest first, with the shortcut that leads there.
fn recent() -> Vec<(String, PathBuf)> {
    let Some(dir) = std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Recent")) else { return vec![] };
    let mut l: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).filter(|(_, p)| p.extension().is_some_and(|e| e == "lnk")).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    l.into_iter().filter_map(|(_, p)| Some((p.file_stem()?.to_string_lossy().into_owned(), p))).collect()
}

/// The files opened in a span of time (unix ms) that are still there, with when that was.
pub fn opened(span: (u64, u64)) -> Vec<(String, u64)> {
    let at = |p: &Path| p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_millis() as u64);
    let l = recent().into_iter().filter_map(|(_, p)| Some((at(&p)?, p))).filter(|(t, _)| *t >= span.0 && *t < span.1).take(300);
    l.filter_map(|(t, p)| Some((crate::taskbar::target(&p).filter(|p| Path::new(p).is_file())?, t))).collect()
}

/// Of the names, the one a title speaks of: the longest that stands in it. Pure.
fn named<'a>(title: &str, all: &'a [(String, PathBuf)]) -> Option<&'a PathBuf> {
    all.iter().rev().filter(|(n, _)| n.contains('.') && says(title, n)).max_by_key(|(n, _)| n.len()).map(|x| &x.1)
}

/// Writes down what is open in each of these windows.
pub fn gather(wins: &mut [(isize, Seat)]) {
    let (folders, recent) = (folders(), recent());
    let mut moon = None;
    for (h, s) in wins.iter_mut() {
        let e = exe(s);
        s.open = if crate::page::is_one(&s.exe) {
            if e == "moonbrowser.exe" && moon.is_none() {
                // (all of them with its first window: they are opened there again)
                moon = moon_tabs();
                moon.clone().unwrap_or_default().into_iter().take(TABS).collect()
            } else if e == "moonbrowser.exe" || private(&s.title) {
                vec![]
            } else {
                crate::page::of(*h, &s.exe, &s.title).map(|p| p.url).filter(|u| web(u)).into_iter().collect()
            }
        } else if e == "explorer.exe" {
            folders.iter().find(|f| f.0 == *h).map(|f| f.1.clone()).into_iter().collect()
        } else {
            let f = named(&s.title, &recent).and_then(|l| crate::taskbar::target(l));
            f.filter(|f| Path::new(f).is_file() && !f.eq_ignore_ascii_case(&s.exe)).into_iter().collect()
        };
    }
}

/// Whether this open window can be the seat's: one of a program with a window for every file has to show its file.
pub fn suits(s: &Seat, open: &Seat) -> bool {
    !ONE_EACH.contains(&exe(s).as_str()) || s.title == open.title || s.open.first().is_none_or(|f| says(&open.title, f.trim_end_matches('\\').rsplit('\\').next().unwrap_or_default()))
}

/// What of a seat's things can still be opened.
fn there(s: &Seat) -> Vec<String> {
    s.open.iter().filter(|o| web(o) || Path::new(o).exists()).cloned().collect()
}

/// Starts a program with what it had open. False when it had nothing and is to be started the plain way.
pub fn start(s: &Seat) -> Result<bool, String> {
    let l = there(s);
    if l.is_empty() {
        return Ok(false);
    }
    let program = Path::new(&s.exe);
    if exe(s) != "explorer.exe" && s.app.is_empty() && program.is_file() {
        let mut c = std::process::Command::new(program);
        // a window of its own, not more tabs in one that stands elsewhere
        if crate::page::is_one(&s.exe) && exe(s) != "moonbrowser.exe" {
            c.arg(if crate::page::fox(&s.exe) { "-new-window" } else { "--new-window" });
        }
        return c.args(&l).spawn().map(|_| true).map_err(|e| e.to_string());
    }
    for f in &l {
        crate::shell::open(f, "open")?;
    }
    Ok(true)
}

/// Opens in a window that is up already what it lacks: the tabs that were closed since, the file it no longer shows.
pub fn fill(h: isize, now: &Seat, s: &Seat) {
    let l = there(s);
    let lacks: Vec<String> = if exe(s) == "moonbrowser.exe" {
        let Some(have) = moon_tabs() else { return };
        let have: HashSet<String> = have.into_iter().collect();
        l.into_iter().filter(|u| !have.contains(u)).collect()
    } else if crate::page::is_one(&s.exe) {
        let here = crate::page::of(h, &now.exe, &now.title).map(|p| p.url);
        l.into_iter().filter(|u| Some(u) != here.as_ref()).filter(|_| !crate::controls::to_tab(h, &crate::page::title(&s.title))).collect()
    } else {
        l.into_iter().filter(|f| now.title != s.title && !says(&now.title, f.rsplit('\\').next().unwrap_or_default())).collect()
    };
    if lacks.is_empty() {
        return;
    }
    let r = if s.app.is_empty() && Path::new(&now.exe).is_file() { std::process::Command::new(&now.exe).args(&lacks).spawn().map(|_| ()).map_err(|e| e.to_string()) } else { lacks.iter().try_for_each(|f| crate::shell::open(f, "open")) };
    if let Err(e) = r {
        crate::logs::write("foolmoon", &format!("desk, what was open in {}: {e}", s.name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_private_window_is_known_by_the_end_of_its_title() {
        for t in ["Yeni sekme - Google Chrome (Gizli)", "News - [InPrivate] - Microsoft Edge".replace(['[', ']'], "").as_str(), "a — Firefox Private Browsing", "x - Google Chrome (Incognito)"] {
            assert!(private(t), "{t}");
        }
        assert!(!private("Gizli bahçenin yedi kapısı ve anahtarları üzerine bir yazı dizisi - Google Chrome"));
    }

    #[test]
    fn a_window_of_another_paper_is_not_the_one_that_was_meant() {
        let s = |exe: &str, title: &str, open: &[&str]| Seat { exe: format!("C:\\O\\{exe}"), title: title.into(), open: open.iter().map(|o| o.to_string()).collect(), ..Default::default() };
        let w = s("WINWORD.EXE", "Ödev.docx - Word", &["D:\\Okul\\Ödev.docx"]);
        assert!(suits(&w, &s("WINWORD.EXE", "Ödev.docx  -  Salt Okunur - Word", &[])) && !suits(&w, &s("WINWORD.EXE", "Başka.docx - Word", &[])));
        assert!(suits(&s("code.exe", "a", &["D:\\a.rs"]), &s("code.exe", "b", &[])), "an editor shows what it is told to");
        let l = [("rapor.docx".to_string(), PathBuf::from("1")), ("son rapor.docx".into(), "2".into()), ("Word".into(), "3".into())];
        assert_eq!(named("son rapor.docx - Word", &l), Some(&PathBuf::from("2")));
        assert_eq!(named("Belge1 - Word", &l), None);
    }

    /// What is open on this PC, only looked at: how many, never which.
    #[test]
    #[ignore]
    fn this_pc() {
        println!("{} folders in Explorer, {} remembered files", folders().len(), recent().len());
        let l = recent();
        let found = l.iter().take(20).filter(|(_, p)| crate::taskbar::target(p).is_some()).count();
        println!("{found} of the first {} lead somewhere", l.len().min(20));
        assert!(l.is_empty() || found > 0);
    }
}
