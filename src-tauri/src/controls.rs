//! What the app in front can do, by name: its buttons, tabs, links and menus in the launcher's list, found by typing and pressed
//! with Enter. Read through Windows' accessibility interface and, for older programs, out of their menus; nothing is learned per app.
//! Only the user presses here: no model is asked and none can call it.

use crate::tools::t;
use serde::Serialize;
use std::collections::HashMap;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{GetMenu, GetMenuItemCount, GetMenuItemID, GetMenuState, GetMenuStringW, GetSubMenu, IsIconic, PostMessageW, ShowWindow, HMENU, MF_BYPOSITION, MF_DISABLED, MF_GRAYED, SW_RESTORE, WM_COMMAND};

const MOST: usize = 600;
/// Button, check box, combo box, link, menu item, radio button, tab, split button.
const KINDS: [(i32, &str); 8] = [(50000, "button"), (50002, "check"), (50003, "combo"), (50005, "link"), (50011, "menu"), (50013, "radio"), (50019, "tab"), (50031, "button")];

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Control {
    /// How it is found again: "m:57603", or "u:button:0:Save".
    pub(crate) id: String,
    pub(crate) name: String,
    /// The menu it lies in, and its keys.
    pub(crate) path: String,
    keys: String,
    pub(crate) kind: &'static str,
}
#[derive(Serialize)]
pub struct Controls {
    app: String,
    items: Vec<Control>,
}

/// "&Save as…\tCtrl+Shift+S" -> its name and its keys.
fn split(text: &str) -> (String, String) {
    let (name, keys) = text.split_once('\t').unwrap_or((text, ""));
    // "&&" is an ampersand that is meant; "Dosya(&F)" is how some languages mark the key
    let name = name.replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&");
    (name.trim().to_string(), keys.trim().to_string())
}

/// The menus of an older program, with everything in them, opened or not.
pub(crate) unsafe fn menus(m: HMENU, path: &str, deep: u8, out: &mut Vec<Control>) {
    for i in 0..GetMenuItemCount(Some(m)).max(0) {
        if out.len() >= MOST {
            return;
        }
        let mut buf = [0u16; 200];
        let n = GetMenuStringW(m, i as u32, Some(&mut buf), MF_BYPOSITION).max(0) as usize;
        let (name, keys) = split(&String::from_utf16_lossy(&buf[..n]));
        if name.is_empty() {
            continue;
        }
        let sub = GetSubMenu(m, i);
        if !sub.is_invalid() {
            if deep < 5 {
                menus(sub, &if path.is_empty() { name } else { format!("{path} › {name}") }, deep + 1, out);
            }
            continue;
        }
        let (id, state) = (GetMenuItemID(m, i), GetMenuState(m, i as u32, MF_BYPOSITION));
        if id != 0 && id != u32::MAX && state & (MF_DISABLED.0 | MF_GRAYED.0) == 0 {
            out.push(Control { id: format!("m:{id}"), name, path: path.into(), keys, kind: "menu" });
        }
    }
}

/// The controls one can press, with what finds each of them again.
pub(crate) unsafe fn pressable(h: HWND) -> windows::core::Result<Vec<(Control, IUIAutomationElement)>> {
    let ua: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
    let is = |p: UIA_PROPERTY_ID, v: VARIANT| ua.CreatePropertyCondition(p, &v);
    let mut kinds = is(UIA_ControlTypePropertyId, KINDS[0].0.into())?;
    for k in &KINDS[1..] {
        kinds = ua.CreateOrCondition(&kinds, &is(UIA_ControlTypePropertyId, k.0.into())?)?;
    }
    let here = ua.CreateAndCondition(&is(UIA_IsOffscreenPropertyId, false.into())?, &is(UIA_IsEnabledPropertyId, true.into())?)?;
    // (everything that is read comes along in one answer; asked one by one a browser takes seconds)
    let with = ua.CreateCacheRequest()?;
    for p in [UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_AcceleratorKeyPropertyId, UIA_BoundingRectanglePropertyId] {
        with.AddProperty(p)?;
    }
    let all = ua.ElementFromHandle(h)?.FindAllBuildCache(TreeScope_Descendants, &ua.CreateAndCondition(&kinds, &here)?, &with)?;
    let (mut out, mut seen) = (Vec::new(), HashMap::<(&str, String), usize>::new());
    for i in 0..all.Length()? {
        if out.len() >= MOST {
            break;
        }
        let el = all.GetElement(i)?;
        let name = el.CachedName().map(|s| s.to_string()).unwrap_or_default();
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let ty = el.CachedControlType().map(|c| c.0).unwrap_or(0);
        let Some((_, kind)) = KINDS.iter().find(|k| k.0 == ty) else { continue };
        if name.is_empty() || name.chars().count() > 90 {
            continue;
        }
        let n = seen.entry((kind, name.clone())).or_default();
        let keys = el.CachedAcceleratorKey().map(|s| s.to_string()).unwrap_or_default();
        out.push((Control { id: format!("u:{kind}:{n}:{name}"), name, path: String::new(), keys, kind }, el));
        *n += 1;
    }
    Ok(out)
}

fn target() -> Result<HWND, String> {
    crate::fg::prev().ok_or_else(|| t("Önünde açık bir uygulama yok.", "There is no app in front of you."))
}
fn refused() -> String {
    t("Bu uygulama komutlarını göstermiyor.", "This app does not show its commands.")
}

#[tauri::command]
pub async fn controls_list() -> Result<Controls, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let h = target()?;
        let app = crate::procs::windows().into_iter().find(|w| w.hwnd == h.0 as isize).map(|w| crate::procs::app_name(&w.exe)).unwrap_or_default();
        let _com = crate::com::Com::mta();
        let mut items = Vec::new();
        unsafe {
            let m = GetMenu(h);
            if !m.is_invalid() {
                menus(m, "", 0, &mut items);
            }
            match pressable(h) {
                Ok(l) => items.extend(l.into_iter().map(|c| c.0)),
                Err(_) if items.is_empty() => return Err(refused()),
                Err(_) => {}
            }
        }
        Ok(Controls { app, items })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Presses it the way a screen reader does: no pointer moves and no key is sent.
unsafe fn press(el: &IUIAutomationElement) -> windows::core::Result<()> {
    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
        return p.Invoke();
    }
    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
        return p.Toggle();
    }
    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
        return p.Select();
    }
    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId) {
        return p.Expand();
    }
    el.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId)?.DoDefaultAction()
}

/// Goes to the tab of a window that is called this. False when it has none of that name.
pub fn to_tab(h: isize, name: &str) -> bool {
    let _com = crate::com::Com::mta();
    !name.is_empty() && unsafe { pressable(HWND(h as _)).is_ok_and(|l| l.iter().any(|(c, el)| c.kind == "tab" && c.name == name && press(el).is_ok())) }
}

#[tauri::command]
pub async fn controls_press(app: tauri::AppHandle, id: String) -> Result<(), String> {
    use tauri::Manager;
    let h = target()?.0 as isize;
    if let Some(l) = app.get_webview_window("launcher").filter(|w| w.is_visible().unwrap_or(false)) {
        let _ = app.run_on_main_thread(move || crate::hide_launcher(&l));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let h = HWND(h as _);
        std::thread::sleep(Duration::from_millis(120));
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
        }
        crate::fg::activate(h);
        let gone = || t("O düğme artık orada değil.", "That button is no longer there.");
        if let Some(n) = id.strip_prefix("m:") {
            let n: usize = n.parse().map_err(|_| gone())?;
            return unsafe { PostMessageW(Some(h), WM_COMMAND, WPARAM(n), LPARAM(0)) }.map_err(|e| e.message().to_string());
        }
        let _com = crate::com::Com::mta();
        unsafe {
            let all = pressable(h).map_err(|_| refused())?;
            let (_, el) = all.into_iter().find(|(c, _)| c.id == id).ok_or_else(gone)?;
            press(&el).map_err(|_| t("Uygulama bu düğmeye basılmasına izin vermedi.", "The app did not let that button be pressed."))
        }
    })
    .await
    .map_err(|e| e.to_string())?
    .inspect_err(|e| crate::snap::tell(e.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_line_is_its_name_and_its_keys() {
        assert_eq!(split("&Farklı kaydet…\tCtrl+Shift+S"), ("Farklı kaydet…".into(), "Ctrl+Shift+S".into()));
        assert_eq!(split("Find && Replace"), ("Find & Replace".into(), String::new()));
    }

    #[test]
    #[ignore = "shows a small window on this PC for a moment"]
    fn this_pc() {
        use windows::Win32::UI::WindowsAndMessaging::{GetDlgItemTextW, WM_CLOSE};
        let (win, _) = crate::snap::spot::tests::window("Nothing yet");
        let h = HWND(win as _);
        let says = || unsafe {
            let mut b = [0u16; 64];
            let n = GetDlgItemTextW(h, 1, &mut b) as usize;
            String::from_utf16_lossy(&b[..n])
        };
        let _com = crate::com::Com::mta();
        unsafe {
            let all = pressable(h).unwrap();
            let (c, el) = all.iter().find(|(c, _)| c.name == "Export now").expect("the button is listed");
            assert_eq!(c.id, "u:button:0:Export now");
            press(el).unwrap();
            std::thread::sleep(Duration::from_millis(300));
            assert_eq!(says(), "Done 91");
            let mut m = Vec::new();
            menus(GetMenu(h), "", 0, &mut m);
            assert_eq!((m[0].id.as_str(), m[0].keys.as_str()), ("m:3", "Ctrl+F"));
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }

    /// The menus of a real window, made and read here.
    #[test]
    fn menus_are_read_closed_as_they_are() {
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::{AppendMenuW, CreateMenu, CreatePopupMenu, DestroyMenu, MF_POPUP, MF_SEPARATOR, MF_STRING};
        unsafe {
            let (bar, file, more) = (CreateMenu().unwrap(), CreatePopupMenu().unwrap(), CreatePopupMenu().unwrap());
            AppendMenuW(more, MF_STRING, 12, w!("As &PDF")).unwrap();
            AppendMenuW(file, MF_STRING, 10, w!("&Save\tCtrl+S")).unwrap();
            AppendMenuW(file, MF_STRING | MF_GRAYED, 11, w!("Undo")).unwrap();
            AppendMenuW(file, MF_SEPARATOR, 0, None).unwrap();
            AppendMenuW(file, MF_POPUP, more.0 as usize, w!("&Export")).unwrap();
            AppendMenuW(bar, MF_POPUP, file.0 as usize, w!("&File")).unwrap();
            let mut out = Vec::new();
            menus(bar, "", 0, &mut out);
            let _ = DestroyMenu(bar);
            let got: Vec<_> = out.iter().map(|c| (c.id.as_str(), c.path.as_str(), c.name.as_str(), c.keys.as_str())).collect();
            assert_eq!(got, [("m:10", "File", "Save", "Ctrl+S"), ("m:12", "File › Export", "As PDF", "")]);
        }
    }
}
