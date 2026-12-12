//! Real app icons, taken from the Windows shell exactly as the Start menu shows them (Win32
//! shortcuts and Store apps alike). Rendered once to PNG and cached on disk; the launcher gets
//! them as data URLs.

use std::path::{Path, PathBuf};
use windows::core::{HSTRING, Interface};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{DeleteObject, GetDIBits, GetObjectW, CreateCompatibleDC, DeleteDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ};
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY};

pub const PX: i32 = 64;

fn file(dir: &Path, id: &str) -> PathBuf {
    let mut h: u64 = 1469598103934665603;
    for b in id.bytes() {
        h = (h ^ b as u64).wrapping_mul(1099511628211);
    }
    dir.join(format!("{h:016x}.png"))
}

fn render(id: &str) -> Option<Vec<u8>> {
    render_name(&format!("shell:AppsFolder\\{id}"), PX, true)
}

/// Icon (or, with `icon_only` false, a real thumbnail for images and videos) of any shell item.
pub fn render_name(name: &str, px: i32, icon_only: bool) -> Option<Vec<u8>> {
    let _com = crate::com::Com::sta();
    unsafe {
        let path = HSTRING::from(name);
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&path, None).ok()?;
        let flags = if icon_only { SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK } else { SIIGBF_BIGGERSIZEOK };
        let hbm = f.GetImage(SIZE { cx: px, cy: px }, flags).ok()?;
        let mut bm = BITMAP::default();
        GetObjectW(HGDIOBJ(hbm.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _));
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || h <= 0 || w > 4096 || h > 4096 {
            let _ = DeleteObject(HGDIOBJ(hbm.0));
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut px = vec![0u8; w as usize * h as usize * 4];
        let dc = CreateCompatibleDC(None);
        let got = GetDIBits(dc, hbm, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(HGDIOBJ(hbm.0));
        if got == 0 {
            return None;
        }
        // BGRA, premultiplied -> RGBA, straight. Old icons without alpha get it from the colour.
        let has_alpha = px.chunks(4).any(|p| p[3] != 0);
        for p in px.chunks_mut(4) {
            let (b, g, r, a) = (p[0], p[1], p[2], if has_alpha { p[3] } else { 255 });
            let un = |c: u8| if a == 0 { 0 } else { ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8 };
            p[0] = un(r);
            p[1] = un(g);
            p[2] = un(b);
            p[3] = a;
        }
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().ok()?;
            wr.write_image_data(&px).ok()?;
        }
        let _ = IShellItemImageFactory::IID;
        Some(out)
    }
}

/// Returns the cached icon, rendering it on first use.
pub fn get(dir: &Path, id: &str) -> Option<Vec<u8>> {
    let f = file(dir, id);
    if let Ok(b) = std::fs::read(&f) {
        return Some(b);
    }
    let png = render(id)?;
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(&f, &png);
    Some(png)
}

pub fn data_url(png: &[u8]) -> String {
    data_url_as("image/png", png)
}

pub fn data_url_as(mime: &str, png: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(mime.len() + 13 + png.len() * 4 / 3 + 4);
    s.push_str("data:");
    s.push_str(mime);
    s.push_str(";base64,");
    for c in png.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(A[(n >> 18) as usize & 63] as char);
        s.push(A[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { A[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { A[n as usize & 63] as char } else { '=' });
    }
    s
}
