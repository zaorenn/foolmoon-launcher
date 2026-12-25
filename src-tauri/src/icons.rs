//! Real app icons, taken from the Windows shell exactly as the Start menu shows them (Win32
//! shortcuts and Store apps alike). Rendered once to PNG and cached on disk; the launcher gets
//! them as data URLs.

use std::path::{Path, PathBuf};
use windows::core::{HSTRING, Interface};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{DeleteObject, GetDIBits, GetObjectW, CreateCompatibleDC, DeleteDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ};
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY};

pub const PX: i32 = 64;

fn hash(s: &str) -> u64 {
    s.bytes().fold(1469598103934665603, |h, b| (h ^ b as u64).wrapping_mul(1099511628211))
}

/// The kept picture of `id`. Its name also holds what the program's file looked like (`stamp`): an updated program gets its picture
/// drawn anew. Until 0.9.0-beta.20 a picture was kept for good, and MoonNotes and MoonTask showed their old logos in the search.
fn file(dir: &Path, id: &str, stamp: &str) -> PathBuf {
    dir.join(format!("{:016x}-{:016x}.png", hash(id), hash(stamp)))
}

/// Where the program of a Start menu entry is; none for Store apps, whose pictures come and go with their packages.
fn target(id: &str) -> Option<PathBuf> {
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::UI::Shell::IShellItem2;
    // System.Link.TargetParsingPath
    const TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };
    let _com = crate::com::Com::sta();
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{id}")), None).ok()?;
        let p = item.GetString(&TARGET).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s.filter(|s| !s.is_empty()).map(PathBuf::from)
    }
}

/// What the file looks like now: its size and times (an installer may keep the old time of change, so the time it came counts too).
fn stamp_of(file: &Path) -> String {
    let t = |t: std::io::Result<std::time::SystemTime>| t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    std::fs::metadata(file).map(|m| format!("{} {} {}", m.len(), t(m.modified()), t(m.created()))).unwrap_or_default()
}

static STAMPS: std::sync::Mutex<Option<std::collections::HashMap<String, String>>> = std::sync::Mutex::new(None);

fn stamp(id: &str, look_again: bool) -> String {
    use crate::Lock;
    let known = STAMPS.guard().as_ref().and_then(|m| m.get(id).cloned());
    if let Some(s) = known.filter(|_| !look_again) {
        return s;
    }
    let s = target(id).map(|t| stamp_of(&t)).unwrap_or_default();
    STAMPS.guard().get_or_insert_with(Default::default).insert(id.to_string(), s.clone());
    s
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

/// Returns the cached icon, rendering it on first use and when the program changed since the list was last read.
pub fn get(dir: &Path, id: &str) -> Option<Vec<u8>> {
    keep(dir, id, &stamp(id, false), || render(id))
}

/// As [`get`], for every app of a list just read: the programs are looked at again.
pub fn renew(dir: &Path, id: &str) {
    keep(dir, id, &stamp(id, true), || render(id));
}

fn keep(dir: &Path, id: &str, stamp: &str, draw: impl FnOnce() -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    let f = file(dir, id, stamp);
    if let Ok(b) = std::fs::read(&f) {
        return Some(b);
    }
    let png = draw()?;
    let _ = std::fs::create_dir_all(dir);
    // the pictures of this app from before, the ones named the old way too
    let own = format!("{:016x}", hash(id));
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(&own) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let _ = std::fs::write(&f, &png);
    Some(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_updated_program_gets_its_new_picture_and_the_old_one_goes() {
        let d = std::env::temp_dir().join(format!("fm-icons-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(format!("{:016x}.png", hash("a"))), b"from before").unwrap();
        let exe = d.join("a.exe");
        std::fs::write(&exe, b"one").unwrap();
        let first = stamp_of(&exe);
        assert_eq!(keep(&d, "a", &first, || Some(b"old logo".to_vec())).unwrap(), b"old logo");
        assert_eq!(keep(&d, "a", &first, || panic!("kept")).unwrap(), b"old logo");
        std::fs::write(&exe, b"three").unwrap();
        assert_eq!(keep(&d, "a", &stamp_of(&exe), || Some(b"new logo".to_vec())).unwrap(), b"new logo");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "the program and one picture");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[ignore = "looks at this PC's own Start menu"]
    fn look() {
        let out = PathBuf::from(std::env::var("OUT").unwrap());
        let _com = crate::com::Com::sta();
        for id in std::env::var("IDS").unwrap().split(';') {
            println!("{id}: {:?}", target(id));
            if let Some(p) = render(id) {
                std::fs::write(out.join(format!("{id}.png")), p).unwrap();
            }
        }
    }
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
