//! The Windows file and folder pickers, for choosing where things are kept or searched and for
//! opening and saving theme and pet packs.

use std::path::{Path, PathBuf};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName, FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};

/// Shows the folder picker over `owner` (a window handle, 0 for none), starting in `start`.
/// Blocks until the user picks a folder or cancels; call it from a worker thread.
pub fn pick_folder(owner: isize, title: &str, start: Option<&Path>) -> Option<PathBuf> {
    let _com = crate::com::Com::sta();
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = d.GetOptions().ok()?;
        d.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST).ok()?;
        let _ = d.SetTitle(&HSTRING::from(title));
        if let Some(p) = start.filter(|p| p.is_dir()) {
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(p.as_os_str()), None) {
                let _ = d.SetFolder(&item);
            }
        }
        show(&d, owner)
    }
}

/// Shows the open-file picker for one kind of file (`kind` is its name, `ext` its extension
/// without the dot). Blocks like `pick_folder`.
pub fn pick_file(owner: isize, title: &str, kind: &str, ext: &str) -> Option<PathBuf> {
    let _com = crate::com::Com::sta();
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = d.GetOptions().ok()?;
        d.SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST).ok()?;
        prepare(&d, title, kind, ext)?;
        show(&d, owner)
    }
}

/// Shows the open-file picker for any files, as many as the user marks; empty when they cancel. Blocks like `pick_folder`.
pub fn pick_files(owner: isize, title: &str) -> Vec<String> {
    let _com = crate::com::Com::sta();
    let go = || -> windows::core::Result<Vec<String>> {
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_ALLOWMULTISELECT)?;
            let _ = d.SetTitle(&HSTRING::from(title));
            d.Show(Some(HWND(owner as *mut _)))?;
            let all = d.GetResults()?;
            let mut out = vec![];
            for i in 0..all.GetCount()? {
                let name = all.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
                out.extend(name.to_string());
                CoTaskMemFree(Some(name.0 as *const _));
            }
            Ok(out)
        }
    };
    go().unwrap_or_default()
}

/// Shows the save-file picker, suggesting `name`; asks before replacing a file. Blocks like
/// `pick_folder`.
pub fn save_file(owner: isize, title: &str, kind: &str, ext: &str, name: &str) -> Option<PathBuf> {
    let _com = crate::com::Com::sta();
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = d.GetOptions().ok()?;
        d.SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT).ok()?;
        prepare(&d, title, kind, ext)?;
        let _ = d.SetDefaultExtension(&HSTRING::from(ext));
        let _ = d.SetFileName(&HSTRING::from(name));
        show(&d, owner)
    }
}

unsafe fn prepare(d: &IFileDialog, title: &str, kind: &str, ext: &str) -> Option<()> {
    let _ = d.SetTitle(&HSTRING::from(title));
    let (name, spec) = (HSTRING::from(kind), HSTRING::from(format!("*.{ext}")));
    d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(spec.as_ptr()) }]).ok()
}

unsafe fn show(d: &IFileDialog, owner: isize) -> Option<PathBuf> {
    d.Show(Some(HWND(owner as *mut _))).ok()?;
    let name = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let path = name.to_string().ok();
    CoTaskMemFree(Some(name.0 as *const _));
    path.map(PathBuf::from)
}
