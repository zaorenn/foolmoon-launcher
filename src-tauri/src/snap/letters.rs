//! Words as masks for the painter, drawn by Windows with its own font, each kept once made.

use foolmoon_core::paint::Mask;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, SIZE};
use windows::Win32::Graphics::Gdi::*;

pub struct Letters {
    dc: HDC,
    fonts: HashMap<(i32, i32), HFONT>,
    made: HashMap<(String, i32, i32), Rc<Mask>>,
}

impl Letters {
    pub fn new() -> Letters {
        Letters { dc: unsafe { CreateCompatibleDC(None) }, fonts: HashMap::new(), made: HashMap::new() }
    }

    fn font(&mut self, px: i32, weight: i32) -> HFONT {
        let dc = self.dc;
        *self.fonts.entry((px, weight)).or_insert_with(|| unsafe {
            let make = |face: PCWSTR| CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, face);
            let f = make(w!("Segoe UI Variable Text"));
            // Windows 10 has only the older one, and would hand out Arial instead of saying so
            let old = SelectObject(dc, f.into());
            let mut name = [0u16; 64];
            let n = GetTextFaceW(dc, Some(&mut name)).max(1) as usize;
            SelectObject(dc, old);
            if String::from_utf16_lossy(&name[..n]).starts_with("Segoe UI") {
                return f;
            }
            let _ = DeleteObject(f.into());
            make(w!("Segoe UI"))
        })
    }

    pub fn get(&mut self, s: &str, px: f32, weight: i32) -> Rc<Mask> {
        let px = px.round().max(6.) as i32;
        let key = (s.to_string(), px, weight);
        if let Some(m) = self.made.get(&key) {
            return m.clone();
        }
        let m = Rc::new(self.draw(s, px, weight).unwrap_or_default());
        if self.made.len() > 400 {
            self.made.clear();
        }
        self.made.insert(key, m.clone());
        m
    }

    fn draw(&mut self, s: &str, px: i32, weight: i32) -> Option<Mask> {
        let text: Vec<u16> = s.encode_utf16().collect();
        if text.is_empty() {
            return None;
        }
        let font = self.font(px, weight);
        unsafe {
            let old = SelectObject(self.dc, font.into());
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(self.dc, &text, &mut size);
            let (w, h) = (size.cx + 2, size.cy);
            let mut out = None;
            if size.cx > 0 && h > 0 {
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                    ..Default::default()
                };
                let mut bits = std::ptr::null_mut();
                if let Ok(bmp) = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                    let was = SelectObject(self.dc, bmp.into());
                    SetBkMode(self.dc, TRANSPARENT);
                    SetTextColor(self.dc, COLORREF(0x00FF_FFFF));
                    let _ = TextOutW(self.dc, 1, 0, &text);
                    let _ = GdiFlush();
                    let px = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize);
                    out = Some(Mask { w, h, a: px.iter().map(|p| (p >> 8) as u8).collect() });
                    SelectObject(self.dc, was);
                    let _ = DeleteObject(bmp.into());
                }
            }
            SelectObject(self.dc, old);
            out
        }
    }
}

impl Drop for Letters {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            for f in self.fonts.values() {
                let _ = DeleteObject((*f).into());
            }
        }
    }
}
