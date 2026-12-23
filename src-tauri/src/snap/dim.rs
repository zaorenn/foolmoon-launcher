//! A screen that Windows makes darker by itself (a brightness set in software, a colour tool) is as dark on every picture
//! taken of it: what is copied is what went out to it. So it is measured, and the picture made as bright as it was meant to be.
//! Two dots in a corner, one white and one grey, are shown for two frames and read back.

use super::over::{grab, Back};
use foolmoon_core::paint::Pic;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How much of red, green and blue is left on a screen.
pub type Left = [f32; 3];
const GREY: u32 = 0x80;

/// What two dots say that were white and grey. None when the screen is as it should be, or something else was read.
fn left(white: u32, grey: u32) -> Option<Left> {
    let of = |p: u32, full: f32| [16, 8, 0].map(|s| (p >> s & 255) as f32 / full);
    let (w, g) = (of(white, 255.), of(grey, GREY as f32));
    // darker, and by the same share where it is bright and where it is not
    let sane = w.iter().zip(&g).all(|(w, g)| (0.12..=1.01).contains(w) && (w - g).abs() < 0.05);
    (sane && w.iter().any(|v| *v < 0.96)).then_some(w)
}

/// Every one of these screens, measured at once.
pub fn left_on(screens: &[RECT]) -> Vec<Option<Left>> {
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        DefWindowProcW(h, m, w, l)
    }
    unsafe {
        let Ok(inst) = GetModuleHandleW(None) else { return vec![None; screens.len()] };
        let class = w!("FoolMoonDim");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
        let Some(mut dots) = Back::new(4, 2) else { return vec![None; screens.len()] };
        dots.canvas().px.iter_mut().enumerate().for_each(|(i, p)| *p = if i % 4 < 2 { 0xFFFF_FFFF } else { 0xFF00_0000 | GREY << 16 | GREY << 8 | GREY });
        let all: Vec<Option<HWND>> = screens
            .iter()
            .map(|r| {
                let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT, class, w!(""), WS_POPUP, r.right - 4, r.bottom - 2, 4, 2, None, None, Some(inst.into()), None).ok()?;
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
                let _ = UpdateLayeredWindow(h, None, Some(&POINT { x: r.right - 4, y: r.bottom - 2 }), Some(&SIZE { cx: 4, cy: 2 }), Some(dots.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
                Some(h)
            })
            .collect();
        // a slower screen beside a fast one shows it a little later
        for _ in 0..3 {
            let _ = DwmFlush();
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
        let out = screens.iter().map(|r| grab(r.right - 4, r.bottom - 2, 4, 2).and_then(|p| left(p.at(0, 1), p.at(3, 1)))).collect();
        all.into_iter().flatten().for_each(|h| {
            let _ = DestroyWindow(h);
        });
        out
    }
}

/// The part `x, y, w, h` of a picture as bright as it was meant to be.
pub fn lift(pic: &mut Pic, at: [i32; 4], l: Left) {
    let table = l.map(|l| std::array::from_fn::<u32, 256, _>(|v| ((v as f32 / l).round() as u32).min(255)));
    let (x0, x1) = (at[0].clamp(0, pic.w) as usize, (at[0] + at[2]).clamp(0, pic.w) as usize);
    let w = pic.w as usize;
    for y in at[1].clamp(0, pic.h) as usize..(at[1] + at[3]).clamp(0, pic.h) as usize {
        for p in &mut pic.px[y * w + x0..y * w + x1] {
            *p = 0xFF00_0000 | table[0][(*p >> 16 & 255) as usize] << 16 | table[1][(*p >> 8 & 255) as usize] << 8 | table[2][(*p & 255) as usize];
        }
    }
}

/// A whole screen as it is now, and as it was meant to be.
pub fn shot(r: RECT) -> Option<Pic> {
    let mut pic = grab(r.left, r.top, r.right - r.left, r.bottom - r.top)?;
    if let Some(l) = left_on(&[r])[0] {
        let all = [0, 0, pic.w, pic.h];
        lift(&mut pic, all, l);
    }
    Some(pic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_darkened_screen_is_told_from_everything_else() {
        assert_eq!(left(0xFFFF_FFFF, 0xFF80_8080), None);
        let l = left(0xFF8C_8D8E, 0xFF46_4647).unwrap();
        assert!((l[0] - 0.549).abs() < 0.01 && l[2] > l[0]);
        // only one colour less: evening light
        assert!(left(0xFFFF_E0B0, 0xFF80_7058).is_some());
        // something lay over the dots, or nothing was there
        assert_eq!(left(0xFF20_2020, 0xFF20_2020), None);
        assert_eq!(left(0xFF00_0000, 0xFF00_0000), None);
        assert_eq!(left(0xFF80_8080, 0xFFFF_FFFF), None);
    }

    #[test]
    fn a_part_is_lifted_and_the_rest_left() {
        let mut p = Pic { w: 4, h: 2, px: vec![0xFF1D_6E3C; 8] };
        lift(&mut p, [2, 0, 9, 1], [0.549, 0.553, 0.555]);
        assert_eq!((p.px[1], p.px[4]), (0xFF1D_6E3C, 0xFF1D_6E3C));
        assert_eq!(p.px[2], 0xFF35_C76C);
    }

    #[test]
    #[ignore]
    fn every_screen_is_measured() {
        let all: Vec<RECT> = super::super::over::monitors().iter().map(|m| m.0).collect();
        for _ in 0..3 {
            let t = std::time::Instant::now();
            println!("{:?} in {:?}", left_on(&all), t.elapsed());
        }
    }
}
