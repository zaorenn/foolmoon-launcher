//! One place on the screen that is watched until it changes or until a word stands there: a render's percentage, a build, a queue,
//! a ticket page. What is watched is the window under the place, not the screen over it, so it may lie behind others meanwhile.
//! The pictures stay in memory for the one look at them; only how bright each little square was is kept until the next one.

use super::over::{grab, Back};
use crate::Lock;
use foolmoon_core::paint::Pic;
use std::collections::HashMap;
use std::sync::Mutex;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetClassNameW, GetCursorPos, GetDesktopWindow, GetWindowRect, IsHungAppWindow, IsIconic, IsWindow, WindowFromPoint, GA_ROOT};

#[link(name = "user32")]
extern "system" {
    // (in the windows crate it belongs to printing, a part that is not built in)
    fn PrintWindow(h: HWND, dc: HDC, flags: u32) -> BOOL;
}
/// What is drawn by the graphics card is in the picture too.
const FULL: u32 = 2;

/// The window that was meant by `r`, and the part of it that lies in `r`. None: the desktop itself.
pub fn under(r: RECT) -> Option<(HWND, [i32; 4])> {
    unsafe {
        // a window that was clicked is the one below the pointer; one that was framed lies in the middle of the frame
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        if p.x < r.left + 4 || p.x > r.right - 4 || p.y < r.top + 4 || p.y > r.bottom - 4 {
            p = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
        }
        let h = GetAncestor(WindowFromPoint(p), GA_ROOT);
        let mut name = [0u16; 32];
        let n = GetClassNameW(h, &mut name) as usize;
        if h.is_invalid() || h == GetDesktopWindow() || matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Progman" | "WorkerW") {
            return None;
        }
        let mut w = RECT::default();
        GetWindowRect(h, &mut w).ok()?;
        let (l, t) = (r.left.max(w.left), r.top.max(w.top));
        Some((h, [l - w.left, t - w.top, r.right.min(w.right) - l, r.bottom.min(w.bottom) - t]))
    }
}

/// What is looked at from now on: the window there, or the screen itself where a window cannot be read on its own
/// (the desktop, or a program that gives no picture of itself).
pub fn place(r: RECT) -> (i64, [i32; 4]) {
    let screen = (0, [r.left, r.top, r.right - r.left, r.bottom - r.top]);
    let Some((h, at)) = under(r) else { return screen };
    let on_it = unsafe {
        let mut w = RECT::default();
        let _ = GetWindowRect(h, &mut w);
        grab(w.left + at[0], w.top + at[1], at[2], at[3])
    };
    match (window(h, at), on_it) {
        (Some(a), Some(b)) => {
            let (a, b) = (print(&a), print(&b));
            let off = a.iter().zip(&b).filter(|(a, b)| a.abs_diff(**b) > 40).count();
            if same_size(&a, &b) && off * 4 < a.len() { (h.0 as i64, at) } else { screen }
        }
        _ => screen,
    }
}

/// That part of a window as it is now, wherever the window lies; `None` while it cannot be seen (minimised, or not answering).
fn window(h: HWND, at: [i32; 4]) -> Option<Pic> {
    unsafe {
        if IsIconic(h).as_bool() || IsHungAppWindow(h).as_bool() {
            return None;
        }
        let mut w = RECT::default();
        GetWindowRect(h, &mut w).ok()?;
        let mut back = Back::new(w.right - w.left, w.bottom - w.top)?;
        if !PrintWindow(h, back.dc, FULL).as_bool() {
            return None;
        }
        let (bw, bh) = (back.w, back.h);
        cut(back.canvas().px, (bw, bh), at)
    }
}
fn cut(px: &[u32], (bw, bh): (i32, i32), [x, y, w, h]: [i32; 4]) -> Option<Pic> {
    let (x0, y0, x1, y1) = (x.clamp(0, bw), y.clamp(0, bh), (x + w).clamp(0, bw), (y + h).clamp(0, bh));
    if x1 - x0 < 4 || y1 - y0 < 4 {
        return None;
    }
    let px = (y0..y1).flat_map(|y| px[(y * bw + x0) as usize..(y * bw + x1) as usize].iter().map(|p| p | 0xFF00_0000)).collect();
    Some(Pic { w: x1 - x0, h: y1 - y0, px })
}

/// How bright each square of a picture is; the squares are small enough for a digit, and never more than 64 by 48.
fn print(p: &Pic) -> Vec<u8> {
    let (cols, rows) = ((p.w / 8).clamp(1, 64) as usize, (p.h / 8).clamp(1, 48) as usize);
    let (mut sum, mut n) = (vec![0u32; cols * rows], vec![0u32; cols * rows]);
    for (i, c) in p.px.iter().enumerate() {
        let (x, y) = (i % p.w as usize, i / p.w as usize);
        let at = y * rows / p.h as usize * cols + x * cols / p.w as usize;
        sum[at] += ((c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255)) / 10;
        n[at] += 1;
    }
    // (its shape goes first: another size is another picture, not a change in this one)
    [cols as u8, rows as u8].into_iter().chain(sum.iter().zip(&n).map(|(s, n)| (s / n.max(&1)) as u8)).collect()
}

/// Whether something else stands there. A caret that blinks is no change: that is a square or two.
pub fn differs(a: &[u8], b: &[u8]) -> bool {
    let n = a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 10).count();
    // (in a small place a digit is all there is to see)
    n > (a.len() / 60).clamp(2, 4)
}
pub fn same_size(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a[..2.min(a.len())] == b[..2.min(b.len())]
}

/// What one look saw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saw {
    /// The window is closed: there is nothing left to watch.
    pub gone: bool,
    pub print: Vec<u8>,
    /// The word stands there.
    pub says: bool,
}

/// What stood there when it was last read: nothing is read twice.
type Read = HashMap<String, (Vec<u8>, bool)>;
static READ: Mutex<Option<Read>> = Mutex::new(None);

/// One look. `None` while the window cannot be seen.
pub fn look(hwnd: i64, at: [i32; 4], word: &str) -> Option<Saw> {
    let h = HWND(hwnd as _);
    if hwnd != 0 && !unsafe { IsWindow(Some(h)) }.as_bool() {
        return Some(Saw { gone: true, ..Saw::default() });
    }
    let pic = if hwnd == 0 { grab(at[0], at[1], at[2], at[3]) } else { window(h, at) }?;
    let print = print(&pic);
    if word.is_empty() {
        return Some(Saw { print, ..Saw::default() });
    }
    let key = format!("{hwnd} {at:?} {word}");
    if let Some((was, says)) = READ.guard().as_ref().and_then(|m| m.get(&key).cloned()) {
        if was == print {
            return Some(Saw { print, says, gone: false });
        }
    }
    let shot = crate::computer::Shot { w: pic.w as u32, h: pic.h as u32, bgra: pic.px.iter().flat_map(|p| p.to_le_bytes()).collect() };
    let text = crate::computer::ocr(&shot).map(|l| l.iter().map(|l| l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(" ")).unwrap_or_default();
    let says = crate::intent::norm(&text).contains(&crate::intent::norm(word));
    let mut g = READ.guard();
    let m = g.get_or_insert_with(HashMap::new);
    if m.len() > 24 {
        m.clear();
    }
    m.insert(key, (print.clone(), says));
    Some(Saw { print, says, gone: false })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A white window of our own with words, a button and a menu, for the tests that look at this PC: its handle and the button's.
    pub(crate) fn window(words: &'static str) -> (isize, isize) {
        use windows::core::{w, HSTRING};
        use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
        use windows::Win32::Graphics::Gdi::{GetStockObject, HBRUSH, WHITE_BRUSH};
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            match m {
                // the button and the menu's line both write what was pressed into the words
                WM_COMMAND => {
                    let _ = SetDlgItemTextW(h, 1, &HSTRING::from(if w.0 & 0xFFFF == 3 { "Menu 73" } else { "Done 91" }));
                    LRESULT(0)
                }
                WM_DESTROY => {
                    PostQuitMessage(0);
                    LRESULT(0)
                }
                _ => DefWindowProcW(h, m, w, l),
            }
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let class = w!("FoolMoonTried");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0), lpszClassName: class, ..Default::default() });
            let (bar, file) = (CreateMenu().unwrap(), CreatePopupMenu().unwrap());
            AppendMenuW(file, MF_STRING, 3, w!("&Finish\tCtrl+F")).unwrap();
            AppendMenuW(bar, MF_POPUP, file.0 as usize, w!("&File")).unwrap();
            let h = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, w!("FoolMoon try"), WS_OVERLAPPEDWINDOW, 60, 60, 420, 260, None, Some(bar), None, None).unwrap();
            CreateWindowExW(Default::default(), w!("STATIC"), &HSTRING::from(words), WS_CHILD | WS_VISIBLE, 30, 30, 300, 40, Some(h), Some(HMENU(1 as _)), None, None).unwrap();
            let b = CreateWindowExW(Default::default(), w!("BUTTON"), w!("Export now"), WS_CHILD | WS_VISIBLE, 30, 100, 140, 36, Some(h), Some(HMENU(2 as _)), None, None).unwrap();
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            tx.send((h.0 as isize, b.0 as isize)).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                DispatchMessageW(&m);
            }
        });
        let got = rx.recv().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(700));
        got
    }

    #[test]
    #[ignore = "shows a small window on this PC for a moment"]
    fn this_pc() {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SendMessageW, ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE, WM_CLOSE, WM_COMMAND};
        let (win, _) = window("Rendering 48");
        let h = HWND(win as _);
        let mut r = RECT::default();
        unsafe { GetWindowRect(h, &mut r).unwrap() };
        let (on, at) = place(r);
        assert_eq!(on, win as i64, "it is the window that is watched, not the screen");
        let t0 = std::time::Instant::now();
        let a = look(on, at, "").unwrap();
        eprintln!("one look: {:?}", t0.elapsed());
        assert!(!differs(&a.print, &look(on, at, "").unwrap().print));
        let t0 = std::time::Instant::now();
        assert!(look(on, at, "rendering").unwrap().says);
        eprintln!("read: {:?}", t0.elapsed());
        assert!(!look(on, at, "done 91").unwrap().says);
        unsafe { SendMessageW(h, WM_COMMAND, Some(WPARAM(2)), Some(LPARAM(0))) };
        assert!(differs(&a.print, &look(on, at, "").unwrap().print) && look(on, at, "done 91").unwrap().says);
        // behind another window it is seen as well
        let (over, _) = window("Something else");
        assert!(look(on, at, "done 91").unwrap().says && !look(on, at, "something else").unwrap().says);
        unsafe {
            let _ = ShowWindow(h, SW_HIDE);
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            PostMessageW(Some(HWND(over as _)), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
            PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(look(on, at, "").unwrap().gone);
    }

    fn page(ink: impl Fn(i32, i32) -> bool) -> Pic {
        let (w, h) = (160, 80);
        Pic { w, h, px: (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| if ink(x, y) { 0xFF11_1111 } else { 0xFFEE_EEEE }).collect() }
    }

    #[test]
    fn a_word_that_changes_is_seen_and_a_blinking_caret_is_not() {
        let words = |x: i32, y: i32| (20..60).contains(&x) && (30..46).contains(&y) && x % 4 < 2;
        let was = print(&page(words));
        assert!(!differs(&was, &print(&page(|x, y| words(x, y) || (x == 64 && (30..46).contains(&y))))));
        assert!(differs(&was, &print(&page(|x, y| words(x, y) || ((70..100).contains(&x) && (30..46).contains(&y) && x % 4 < 2)))));
        assert!(!same_size(&was, &print(&Pic::new(80, 80))));
    }

    #[test]
    fn a_part_is_cut_to_the_window_it_lies_in() {
        let px: Vec<u32> = (0..100).collect();
        let p = cut(&px, (10, 10), [6, 6, 20, 20]).unwrap();
        assert_eq!((p.w, p.h, p.px[0]), (4, 4, 0xFF00_0000 | 66));
        assert!(cut(&px, (10, 10), [9, 9, 20, 20]).is_none());
    }
}
