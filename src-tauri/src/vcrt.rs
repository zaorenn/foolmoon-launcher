//! The Microsoft Visual C++ runtime for the engines FoolMoon downloads (llama.cpp, whisper.cpp,
//! Piper and the speech worker's libraries). They are built against it and Windows does not ship
//! it, so on a fresh PC they would not start. The installer brings along the three DLLs Microsoft
//! allows apps to carry; when Windows lacks them, their folder goes on the PATH that every engine
//! inherits.

use std::path::PathBuf;

const DLLS: [&str; 3] = ["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"];

fn system_has_it() -> bool {
    let sys = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32");
    DLLS.iter().all(|d| sys.join(d).is_file())
}

/// Called first thing in `run()`, while FoolMoon is still one thread: changing the environment
/// is only safe before other threads (Tauri's, WebView2's) may be reading it.
pub fn provide() {
    if system_has_it() {
        return;
    }
    // Tauri's resource folder on Windows is the folder the exe sits in
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("vcrt"))) else { return };
    if !DLLS.iter().all(|d| dir.join(d).is_file()) {
        return;
    }
    let mut path = std::ffi::OsString::from(dir.as_os_str());
    path.push(";");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    std::env::set_var("PATH", path);
    // Python looks for the DLLs of its native modules only where it is told to
    std::env::set_var("FOOLMOON_VCRT", &dir);
}
