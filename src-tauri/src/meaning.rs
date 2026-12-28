//! What a sentence said in no fixed way asks for, by the small model in crates/moonmean. It is asked only after the fixed rules
//! of `intent`; what it is not sure of is left to the chosen model. It is in memory only while it is used.

use crate::Lock;
pub use moonmean::Meant;
use moonmean::Model;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How sure it has to be before something is done.
pub const SURE: f32 = 0.7;
/// Kept in memory for this long after it was last asked.
const KEEP: Duration = Duration::from_secs(45);

static HELD: Mutex<Option<(Arc<Model>, Instant)>> = Mutex::new(None);

fn file() -> Option<std::path::PathBuf> {
    let by = std::env::current_exe().ok()?.parent()?.join("moon-meaning.bin");
    if by.is_file() {
        return Some(by);
    }
    // (while building and testing it is read from the sources)
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/moonmean/model/moon-meaning.bin");
    (cfg!(debug_assertions) && src.is_file()).then_some(src)
}

#[cfg(windows)]
mod mmap {
    use std::ffi::c_void;
    use std::fs::File;
    use std::os::windows::io::AsRawHandle;

    type Handle = *mut c_void;
    const PAGE_READONLY: u32 = 0x02;
    const FILE_MAP_READ: u32 = 0x04;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileMappingW(file: Handle, attrs: *const c_void, protect: u32, max_hi: u32, max_lo: u32, name: *const u16) -> Handle;
        fn MapViewOfFile(mapping: Handle, access: u32, off_hi: u32, off_lo: u32, bytes: usize) -> *const c_void;
        fn UnmapViewOfFile(base: *const c_void) -> i32;
        fn CloseHandle(h: Handle) -> i32;
    }

    pub struct Map {
        ptr: *const u8,
        len: usize,
    }
    unsafe impl Send for Map {}
    unsafe impl Sync for Map {}
    impl AsRef<[u8]> for Map {
        fn as_ref(&self) -> &[u8] {
            unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
        }
    }
    impl Drop for Map {
        fn drop(&mut self) {
            unsafe { UnmapViewOfFile(self.ptr.cast()) };
        }
    }

    pub fn open(path: &std::path::Path) -> Option<Map> {
        let file = File::open(path).ok()?;
        let len = file.metadata().ok()?.len();
        if len == 0 || len > usize::MAX as u64 {
            return None;
        }
        unsafe {
            let h = CreateFileMappingW(file.as_raw_handle().cast(), std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
            if h.is_null() {
                return None;
            }
            let ptr = MapViewOfFile(h, FILE_MAP_READ, 0, 0, len as usize);
            CloseHandle(h);
            if ptr.is_null() {
                return None;
            }
            Some(Map { ptr: ptr.cast(), len: len as usize })
        }
    }
}

fn load_model(path: &std::path::Path) -> Option<Model> {
    #[cfg(windows)]
    if let Some(m) = mmap::open(path) {
        return Model::read_shared(Arc::new(m));
    }
    Model::read(&std::fs::read(path).ok()?)
}

fn held() -> Option<Arc<Model>> {
    let mut h = HELD.guard();
    if let Some((m, at)) = h.as_mut() {
        *at = Instant::now();
        return Some(m.clone());
    }
    let m = Arc::new(load_model(&file()?)?);
    *h = Some((m.clone(), Instant::now()));
    std::thread::spawn(|| loop {
        std::thread::sleep(KEEP);
        let mut h = HELD.guard();
        if h.as_ref().is_none_or(|(_, at)| at.elapsed() >= KEEP) {
            *h = None;
            return;
        }
    });
    Some(m)
}

/// Read into memory ahead of a question: when the user begins to speak or type to MoonAgent.
pub fn wake() {
    std::thread::spawn(held);
}

/// What `text` most likely asks for, sure or not.
pub fn guess(text: &str) -> Option<Meant> {
    held()?.ask(text)
}

/// What `text` asks for, when it is sure of it and it is something FoolMoon can do.
pub fn of(text: &str) -> Option<Meant> {
    held()?.ask(text).filter(|m| m.sure >= SURE && m.what != "chat")
}

