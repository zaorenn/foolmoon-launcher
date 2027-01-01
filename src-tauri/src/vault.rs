//! FoolMoon's private files on disk: MoonAgent's chats and memory, the clipboard history and its
//! pictures, notes, and the undo journal. They are sealed with Windows' data protection for
//! the signed-in user, so another account on this PC, or the disk read from another machine, sees
//! only noise.
//! There is no password to remember: Windows ties the key to the user's own sign-in.
//!
//! Files written before this, or while sealing is switched off in Settings, are plain JSON and are
//! still read; the next save seals them. A sealed file Windows will not open (the profile was
//! copied to another PC, or an administrator reset the password) is moved aside rather than
//! overwritten, so it is never lost for good. Chat messages read from notifications never reach
//! the disk at all, and a backup made in Settings stays plain so it can be opened on another PC.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

/// What a sealed file starts with. Plain JSON never does.
const MAGIC: &[u8] = b"FoolMoon sealed\n";
/// Ties the seal to FoolMoon: another program running as the same user cannot open it with a bare
/// CryptUnprotectData call.
const ENTROPY: &[u8] = b"FoolMoon private file";

static PLAIN: AtomicBool = AtomicBool::new(false);
static WARNED: AtomicBool = AtomicBool::new(false);

/// Follows the setting: whether files are written plain from now on.
pub fn set_plain(on: bool) {
    PLAIN.store(on, Ordering::Relaxed);
}

fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
}

/// Copies what Windows handed back and frees its buffer.
fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    if out.pbData.is_null() {
        return Vec::new();
    }
    let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
    unsafe {
        let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
    }
    v
}

/// The bytes sealed for this user, or None when Windows refuses.
pub fn seal(plain: &[u8]) -> Option<Vec<u8>> {
    let (inp, ent) = (blob(plain), blob(ENTROPY));
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&inp, PCWSTR::null(), Some(&ent), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }.ok()?;
    let mut v = MAGIC.to_vec();
    v.extend(take(out));
    Some(v)
}

pub fn is_sealed(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

/// The plain bytes of a file's content: plain content as it is, sealed content opened. None when it
/// is sealed and Windows will not open it.
#[cfg(test)]
pub fn unseal(bytes: &[u8]) -> Option<Vec<u8>> {
    open_sealed(bytes).ok()
}

/// The same; the error says whether it is for good: this account never opens it.
fn open_sealed(bytes: &[u8]) -> Result<Vec<u8>, bool> {
    if !is_sealed(bytes) {
        return Ok(bytes.to_vec());
    }
    let (inp, ent) = (blob(&bytes[MAGIC.len()..]), blob(ENTROPY));
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&inp, None, Some(&ent), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }.map_err(|e| {
        // ERROR_INVALID_DATA, NTE_BAD_KEY_STATE, NTE_BAD_KEY, NTE_BAD_DATA
        matches!(e.code().0 as u32, 0x8007_000D | 0x8009_000B | 0x8009_0003 | 0x8009_0005)
    })?;
    Ok(take(out))
}

/// Reads one of FoolMoon's private files, sealed or plain. None when there is none; a sealed file
/// that cannot be opened is moved aside, noted in the log, and reads as none.
pub fn read(path: &Path) -> Option<Vec<u8>> {
    let bytes = crate::store::bytes(path)?;
    for wait in [0, 60, 250, 700] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        match open_sealed(&bytes) {
            Ok(v) => return Some(v),
            // another account or PC sealed it, or it is damaged: asking again does not help
            Err(true) => {
                set_aside(path);
                return None;
            }
            Err(false) => {}
        }
    }
    // Windows could not open anything just now (its service was still starting): the file stays where it is, and is not written over
    crate::store::hold(path, "Windows did not open it");
    None
}

/// Keeps a file Windows will not open next to where it was, so the next save does not replace it
/// and it can still be opened on the PC and account it came from.
fn set_aside(path: &Path) {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let to = path.with_file_name(format!("{name}.unreadable-{}", crate::chats::now_ms()));
    let moved = std::fs::rename(path, &to).is_ok();
    note(&format!("{name}: sealed for another Windows account or PC; {}", if moved { format!("kept as {}", to.display()) } else { "could not move it aside".into() }));
}

/// Into vault.log; tests leave the real log alone.
fn note(line: &str) {
    if !cfg!(test) {
        crate::logs::write("vault", line);
    }
}

/// Writes one of FoolMoon's private files whole, sealed unless sealing is switched off.
pub fn write(path: &Path, plain: &[u8]) -> std::io::Result<()> {
    if PLAIN.load(Ordering::Relaxed) {
        return crate::store::write(path, plain);
    }
    match seal(plain) {
        Some(sealed) => crate::store::write(path, &sealed),
        None => {
            // losing the user's data would be worse than keeping it as it was before sealing
            if !WARNED.swap(true, Ordering::Relaxed) {
                note("Windows would not seal a file; it is kept plain");
            }
            crate::store::write(path, plain)
        }
    }
}

/// Writes a file that is never plain, whatever the setting says: MoonCall's key, its friends and its
/// conversations. When Windows will not seal it nothing is written, and it stays in memory for the next try.
pub fn write_sealed(path: &Path, plain: &[u8]) -> std::io::Result<()> {
    match seal(plain) {
        Some(sealed) => crate::store::write(path, &sealed),
        None => {
            if !WARNED.swap(true, Ordering::Relaxed) {
                note("Windows would not seal a file that is never kept plain; it was not written");
            }
            Err(std::io::Error::other("not sealed"))
        }
    }
}

/// Seals a file of that kind an earlier version, or the setting, left plain.
pub fn seal_old(path: &Path) {
    if let Some(b) = crate::store::bytes(path) {
        if !b.is_empty() && !is_sealed(&b) {
            let _ = write_sealed(path, &b);
        }
    }
}

/// Rewrites every private file the way the setting now says, sealed or plain.
pub fn rewrite_all() {
    crate::chats::resave();
    crate::memory::resave();
    crate::keeps::resave();
    crate::notes::resave();
    crate::notices::resave();
    crate::meet::resave();
    crate::clipboard::resave();
    crate::undo::resave();
    crate::habits::resave();
    crate::sticky::resave();
    crate::teach::resave();
    crate::inside::resave();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_files_open_and_plain_ones_still_read() {
        let text = br#"{"facts":[{"text":"my sister is Elif"}]}"#;
        let sealed = seal(text).expect("Windows seals for the signed-in user");
        assert!(is_sealed(&sealed));
        assert!(!sealed.windows(4).any(|w| w == b"Elif"), "nothing readable is left");
        assert_eq!(unseal(&sealed).unwrap(), text);
        assert_eq!(unseal(text).unwrap(), text, "a file from before sealing reads as it is");
        assert_ne!(seal(text).unwrap(), sealed, "each seal is different");

        // another program as the same user, without FoolMoon's entropy, gets nothing
        let body = &sealed[MAGIC.len()..];
        let mut out = CRYPT_INTEGER_BLOB::default();
        assert!(unsafe { CryptUnprotectData(&blob(body), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out) }.is_err());
    }

    #[test]
    fn what_is_never_plain_is_sealed_also_when_it_was_left_plain() {
        let d = std::env::temp_dir().join(format!("foolmoon-vault-always-{}", std::process::id()));
        let f = d.join("book.json");
        std::fs::create_dir_all(&d).unwrap();
        // left plain by an earlier version
        std::fs::write(&f, br#"{"friends":["Elif"]}"#).unwrap();
        seal_old(&f);
        assert!(is_sealed(&std::fs::read(&f).unwrap()));
        assert_eq!(read(&f).unwrap(), br#"{"friends":["Elif"]}"#);
        let was = std::fs::read(&f).unwrap();
        seal_old(&f);
        assert_eq!(std::fs::read(&f).unwrap(), was, "a sealed one is left alone");
        write_sealed(&f, b"[1]").unwrap();
        assert!(is_sealed(&std::fs::read(&f).unwrap()));
        assert_eq!(read(&f).unwrap(), b"[1]");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_that_will_not_open_is_kept_not_overwritten() {
        let d = std::env::temp_dir().join(format!("foolmoon-vault-{}", std::process::id()));
        let f = d.join("chats.json");
        write(&f, b"[1,2,3]").unwrap();
        assert!(is_sealed(&std::fs::read(&f).unwrap()));
        assert_eq!(read(&f).unwrap(), b"[1,2,3]");

        // sealed somewhere else: the bytes are not this user's
        let mut broken = MAGIC.to_vec();
        broken.extend_from_slice(&[7; 200]);
        std::fs::write(&f, &broken).unwrap();
        assert_eq!(read(&f), None);
        assert!(!f.exists(), "moved out of the way of the next save");
        let kept: Vec<_> = std::fs::read_dir(&d).unwrap().filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().starts_with("chats.json.unreadable-")).collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read(kept[0].path()).unwrap(), broken);
        let _ = std::fs::remove_dir_all(&d);
    }
}
