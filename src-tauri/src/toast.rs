//! What a Windows notification can do besides being read: its buttons, its reply box and the click on
//! it, pressed from the notch the way Windows' own notification centre presses them.
//!
//! An app that answers notifications gives Windows the id of a COM object
//! (`INotificationActivationCallback`); Windows starts it and hands it the button's words and what
//! was typed. FoolMoon does the same, so a reply goes through the app itself: no window is brought
//! forward and no key is pressed. Buttons that are links are opened as links. What only Windows can
//! press (a background task inside a store app) is left out, so no button is shown that does nothing.

use crate::wpn::unescape;
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Button {
    pub label: String,
    pub args: String,
    /// "foreground", "background", "protocol" or "system".
    pub how: String,
    /// The input it sends along ("reply" beside its text box).
    pub input: Option<String>,
}

/// A notification's click, buttons and first text box.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Toast {
    pub launch: String,
    pub how: String,
    /// The text box: (its id, its grey words).
    pub input: Option<(String, String)>,
    pub buttons: Vec<Button>,
}

/// The value of `name` in a tag's attributes. Pure.
fn attr(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    while let Some(i) = rest.find(name) {
        let before = rest[..i].chars().next_back();
        let after = rest[i + name.len()..].trim_start();
        rest = &rest[i + name.len()..];
        if !before.is_some_and(char::is_whitespace) {
            continue;
        }
        let Some(v) = after.strip_prefix('=') else { continue };
        let v = v.trim_start();
        let q = v.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        return v[1..].split(q).next().map(unescape);
    }
    None
}

/// The tags called `name`, as `<name …>` without the brackets. Pure.
fn tags<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name}");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        rest = after;
        if !after.starts_with(['>', ' ', '\t', '\r', '\n', '/']) {
            continue;
        }
        // a ">" inside quotes does not end the tag
        let mut q = None;
        let end = after.char_indices().find(|&(_, c)| {
            match (q, c) {
                (None, '"' | '\'') => q = Some(c),
                (Some(x), c) if x == c => q = None,
                (None, '>') => return true,
                _ => {}
            }
            false
        });
        let Some((end, _)) = end else { break };
        out.push(after[..end].trim_end_matches('/'));
        rest = &after[end..];
    }
    out
}

pub fn parse(xml: &str) -> Toast {
    let root = tags(xml, "toast").first().copied().unwrap_or_default();
    let how = |t: &str| attr(t, "activationType").unwrap_or_else(|| "foreground".into()).to_lowercase();
    Toast {
        launch: attr(root, "launch").unwrap_or_default(),
        how: how(root),
        input: tags(xml, "input").iter().find(|t| attr(t, "type").is_some_and(|v| v.eq_ignore_ascii_case("text"))).and_then(|t| Some((attr(t, "id")?, attr(t, "placeHolderContent").unwrap_or_default()))),
        buttons: tags(xml, "action")
            .iter()
            .map(|t| Button { label: attr(t, "content").unwrap_or_default(), args: attr(t, "arguments").unwrap_or_default(), how: how(t), input: attr(t, "hint-inputId").filter(|i| !i.is_empty()) })
            .collect(),
    }
}

/// How FoolMoon can press this app's notifications.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Way {
    pub app_id: String,
    /// The app's COM object, when it has one.
    pub clsid: Option<GUID>,
    /// It is a store app: its "background" buttons run inside Windows, not in the COM object.
    pub store: bool,
}

impl Way {
    fn presses(&self, how: &str) -> bool {
        match how {
            "protocol" => true,
            "background" => self.clsid.is_some() && !self.store,
            "foreground" => self.clsid.is_some(),
            _ => false,
        }
    }

    /// The button that sends the reply, if a written answer can go through the app.
    pub fn reply<'a>(&self, t: &'a Toast) -> Option<&'a Button> {
        let (id, _) = t.input.as_ref()?;
        t.buttons.iter().find(|b| b.input.as_ref() == Some(id) && b.how != "protocol" && self.presses(&b.how)).or_else(|| t.buttons.iter().find(|b| b.input.is_none() && b.how != "protocol" && t.buttons.len() == 1 && self.presses(&b.how)))
    }

    /// The other buttons that do something when pressed here.
    pub fn buttons<'a>(&self, t: &'a Toast) -> Vec<&'a Button> {
        let send = self.reply(t);
        t.buttons.iter().filter(|b| b.input.is_none() && Some(*b) != send && !b.label.trim().is_empty() && self.presses(&b.how)).collect()
    }

    /// The click on the notification itself does something here.
    pub fn opens(&self, t: &Toast) -> bool {
        (!t.launch.is_empty() || self.clsid.is_some()) && self.presses(&t.how)
    }
}

/// Presses it: `args` are the button's (or the click's) own words, `typed` the text box's id and text.
pub fn press(way: &Way, how: &str, args: &str, typed: Option<(&str, &str)>) -> Result<(), String> {
    if how == "protocol" {
        return open_link(args);
    }
    let clsid = way.clsid.ok_or("the app takes no answer")?;
    activate(&clsid, &way.app_id, args, typed)
}

/// A notification's link, as Windows opens it on a click. Not a file or a script: those come from no notification that means well.
fn open_link(uri: &str) -> Result<(), String> {
    let scheme = uri.split(':').next().unwrap_or_default().to_lowercase();
    if scheme.len() < 2 || !uri.contains(':') || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) || ["file", "javascript", "vbscript", "data", "shell", "search-ms", "ms-msdt"].contains(&scheme.as_str()) {
        return Err("not a link".into());
    }
    crate::shell::open(uri, "open").map_err(|e| e.to_string())
}

fn activate(clsid: &GUID, app_id: &str, args: &str, typed: Option<(&str, &str)>) -> Result<(), String> {
    use windows::Win32::System::Com::{CoAllowSetForegroundWindow, CoCreateInstance, CLSCTX_LOCAL_SERVER};
    use windows::Win32::UI::Notifications::{INotificationActivationCallback, NOTIFICATION_USER_INPUT_DATA};
    let e = |x: windows::core::Error| x.message().to_string();
    let _com = crate::com::Com::mta();
    unsafe {
        let app: INotificationActivationCallback = CoCreateInstance(clsid, None, CLSCTX_LOCAL_SERVER).map_err(e)?;
        // (the app may bring its window forward, as after a click in the notification centre)
        let _ = CoAllowSetForegroundWindow(&app, None);
        let (id, args) = (HSTRING::from(app_id), HSTRING::from(args));
        let typed = typed.map(|(k, v)| (HSTRING::from(k), HSTRING::from(v)));
        let data: Vec<NOTIFICATION_USER_INPUT_DATA> = typed.iter().map(|(k, v)| NOTIFICATION_USER_INPUT_DATA { Key: PCWSTR(k.as_ptr()), Value: PCWSTR(v.as_ptr()) }).collect();
        app.Activate(&id, &args, &data).map_err(e)
    }
}

/// How the app `app_id` is pressed; asked of Windows once for each app.
pub fn way(app_id: &str) -> Way {
    use std::collections::HashMap;
    use std::sync::{LazyLock, Mutex};
    static KNOWN: LazyLock<Mutex<HashMap<String, Way>>> = LazyLock::new(Default::default);
    if let Some(w) = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).get(app_id) {
        return w.clone();
    }
    let store = app_id.contains('!');
    let clsid = from_shortcut(app_id).or_else(|| from_registry(app_id)).or_else(|| store.then(|| from_package(app_id)).flatten());
    let w = Way { app_id: app_id.into(), clsid, store };
    KNOWN.lock().unwrap_or_else(|e| e.into_inner()).insert(app_id.into(), w.clone());
    w
}

/// PKEY_AppUserModel_ToastActivatorCLSID: what an installer writes into the app's Start menu shortcut.
const ACTIVATOR: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 26 };

fn from_shortcut(app_id: &str) -> Option<GUID> {
    use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};
    let _com = crate::com::Com::mta();
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{app_id}")), None).ok()?;
        item.GetCLSID(&ACTIVATOR).ok().filter(|g| *g != GUID::zeroed())
    }
}

fn from_registry(app_id: &str) -> Option<GUID> {
    // (Windows writes a program path's backslashes as slashes there)
    let key = format!("Software\\Classes\\AppUserModelId\\{}", app_id.replace('\\', "/"));
    [windows::Win32::System::Registry::HKEY_CURRENT_USER, windows::Win32::System::Registry::HKEY_LOCAL_MACHINE].into_iter().find_map(|root| guid(&reg_text(root, &key, "CustomActivator")?))
}

fn reg_text(root: windows::Win32::System::Registry::HKEY, key: &str, name: &str) -> Option<String> {
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};
    let mut buf = [0u16; 128];
    let mut n = std::mem::size_of_val(&buf) as u32;
    let r = unsafe { RegGetValueW(root, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut n)) };
    r.is_ok().then(|| String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)]))
}

/// "{a6c268a4-0119-4070-8a3f-5211a2f4f815}", with or without the braces. Pure.
fn guid(s: &str) -> Option<GUID> {
    let hex: String = s.trim().trim_matches(['{', '}']).chars().filter(|c| *c != '-').collect();
    (hex.len() == 32).then(|| u128::from_str_radix(&hex, 16).ok()).flatten().map(GUID::from_u128)
}

/// From the installed package's manifest: `ToastActivatorCLSID` of the app's entry.
fn from_package(app_id: &str) -> Option<GUID> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
    use windows::Win32::Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily};
    let (family, entry) = app_id.split_once('!')?;
    let family = HSTRING::from(family);
    unsafe {
        let (mut count, mut len) = (0u32, 0u32);
        if GetPackagesByPackageFamily(&family, &mut count, None, &mut len, None) != ERROR_INSUFFICIENT_BUFFER || count == 0 {
            return None;
        }
        let mut names = vec![PWSTR::null(); count as usize];
        let mut text = vec![0u16; len as usize];
        GetPackagesByPackageFamily(&family, &mut count, Some(names.as_mut_ptr()), &mut len, Some(PWSTR(text.as_mut_ptr()))).ok().ok()?;
        for full in names.into_iter().filter(|n| !n.is_null()) {
            let mut n = 1024u32;
            let mut dir = vec![0u16; n as usize];
            if GetPackagePathByFullName(PCWSTR(full.0), &mut n, Some(PWSTR(dir.as_mut_ptr()))).is_err() {
                continue;
            }
            let dir = String::from_utf16_lossy(&dir[..(n as usize).saturating_sub(1)]);
            if let Some(g) = std::fs::read_to_string(std::path::Path::new(&dir).join("AppxManifest.xml")).ok().and_then(|m| in_manifest(&m, entry)) {
                return Some(g);
            }
        }
    }
    None
}

/// The activator of the application `entry` in a package's manifest. Pure.
fn in_manifest(xml: &str, entry: &str) -> Option<GUID> {
    let mut rest = xml;
    while let Some(i) = rest.find("<Application ") {
        let part = &rest[i..];
        let end = part.find("</Application>").unwrap_or(part.len());
        let app = &part[..end];
        if tags(app, "Application").first().and_then(|t| attr(t, "Id")).as_deref() == Some(entry) {
            let at = app.find("ToastActivatorCLSID")?;
            return guid(app[at..].split(['"', '\'']).nth(1)?);
        }
        rest = &part[end.min(part.len())..];
        if end == part.len() {
            break;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: &str = r#"<toast launch="chat=42&amp;x=1"><visual><binding template="ToastGeneric"><text>Ada</text><text>geliyor musun?</text></binding></visual><actions><input id="tbReply" type="text" placeHolderContent="Mesaj yaz"/><action content="Gönder" hint-inputId="tbReply" arguments="reply=42" activationType="background"/><action content="Okundu &gt; kapat" arguments='read="42"'/><action activationType="system" arguments="dismiss" content=""/><action activationType="protocol" arguments="tg://open" content="Aç"/></actions></toast>"#;

    #[test]
    fn reads_the_buttons_and_the_reply_box() {
        let t = parse(CHAT);
        assert_eq!((t.launch.as_str(), t.how.as_str()), ("chat=42&x=1", "foreground"));
        assert_eq!(t.input, Some(("tbReply".into(), "Mesaj yaz".into())));
        assert_eq!(t.buttons.len(), 4);
        assert_eq!(t.buttons[1], Button { label: "Okundu > kapat".into(), args: "read=\"42\"".into(), how: "foreground".into(), input: None });
        assert_eq!(parse("<toast/>"), Toast { how: "foreground".into(), ..Default::default() });
        assert_eq!(parse(""), Toast { how: "foreground".into(), ..Default::default() });
    }

    #[test]
    fn shows_only_what_can_be_pressed_here() {
        let t = parse(CHAT);
        let id = Some(GUID::from_u128(7));
        let desktop = Way { app_id: "x".into(), clsid: id, store: false };
        assert_eq!(desktop.reply(&t).unwrap().args, "reply=42");
        assert_eq!(desktop.buttons(&t).iter().map(|b| b.label.as_str()).collect::<Vec<_>>(), ["Okundu > kapat", "Aç"]);
        assert!(desktop.opens(&t));
        // a store app's background task is Windows' own to start
        let store = Way { store: true, ..desktop.clone() };
        assert!(store.reply(&t).is_none());
        // an app without the object: links only
        let none = Way { clsid: None, ..desktop };
        assert!(none.reply(&t).is_none() && !none.opens(&t));
        assert_eq!(none.buttons(&t).iter().map(|b| b.label.as_str()).collect::<Vec<_>>(), ["Aç"]);
    }

    #[test]
    fn a_link_that_could_run_something_is_not_opened() {
        for bad in ["file:///C:/Windows/System32/calc.exe", "C:\\x.exe", "javascript:alert(1)", "", "calc"] {
            assert!(open_link(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn finds_the_activator_in_a_manifest() {
        let m = r#"<Package><Applications><Application Id="Other" X="1"><desktop:ToastNotificationActivation ToastActivatorCLSID="11111111-1111-1111-1111-111111111111"/></Application>
<Application Id="App" Executable="a.exe"><Extensions><desktop:ToastNotificationActivation ToastActivatorCLSID="A6C268A4-0119-4070-8A3F-5211A2F4F815" /></Extensions></Application></Applications></Package>"#;
        assert_eq!(in_manifest(m, "App"), Some(GUID::from_u128(0xa6c268a4_0119_4070_8a3f_5211a2f4f815)));
        assert_eq!(in_manifest(m, "None"), None);
        assert_eq!(guid("{a6c268a4-0119-4070-8a3f-5211a2f4f815}"), in_manifest(m, "App"));
        assert_eq!(guid("nope"), None);
    }

    /// A stand-in for an app that answers notifications: the two COM objects Windows would find, made by hand.
    mod app {
        use std::ffi::c_void;
        use std::sync::Mutex;
        use windows::core::{IUnknown_Vtbl, Interface, BOOL, GUID, HRESULT, PCWSTR};
        use windows::Win32::Foundation::{E_NOINTERFACE, S_OK};
        use windows::Win32::System::Com::{IClassFactory, IClassFactory_Vtbl};
        use windows::Win32::UI::Notifications::{INotificationActivationCallback, INotificationActivationCallback_Vtbl, NOTIFICATION_USER_INPUT_DATA};
        pub type Got = (String, String, Vec<(String, String)>);
        pub static GOT: Mutex<Vec<Got>> = Mutex::new(Vec::new());

        #[repr(C)]
        pub struct Obj<V: 'static>(&'static V);
        unsafe extern "system" fn one(_: *mut c_void) -> u32 {
            1
        }
        unsafe extern "system" fn ask<T: Interface>(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
            let ok = unsafe { *iid == T::IID || *iid == windows::core::IUnknown::IID };
            unsafe { *out = if ok { this } else { std::ptr::null_mut() } };
            if ok { S_OK } else { E_NOINTERFACE }
        }
        unsafe extern "system" fn activate(_: *mut c_void, id: PCWSTR, args: PCWSTR, data: *const NOTIFICATION_USER_INPUT_DATA, n: u32) -> HRESULT {
            unsafe {
                let typed = if data.is_null() { vec![] } else { std::slice::from_raw_parts(data, n as usize).iter().map(|d| (d.Key.to_string().unwrap(), d.Value.to_string().unwrap())).collect() };
                GOT.lock().unwrap().push((id.to_string().unwrap(), args.to_string().unwrap(), typed));
            }
            S_OK
        }
        unsafe extern "system" fn create(_: *mut c_void, _: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
            unsafe { ask::<INotificationActivationCallback>(&raw const APP as *mut c_void, iid, out) }
        }
        unsafe extern "system" fn lock(_: *mut c_void, _: BOOL) -> HRESULT {
            S_OK
        }
        pub static APP: Obj<INotificationActivationCallback_Vtbl> =
            Obj(&INotificationActivationCallback_Vtbl { base__: IUnknown_Vtbl { QueryInterface: ask::<INotificationActivationCallback>, AddRef: one, Release: one }, Activate: activate });
        pub static FACTORY: Obj<IClassFactory_Vtbl> = Obj(&IClassFactory_Vtbl { base__: IUnknown_Vtbl { QueryInterface: ask::<IClassFactory>, AddRef: one, Release: one }, CreateInstance: create, LockServer: lock });
    }

    /// The whole way through COM: an object registered under a fresh id gets the button's words and the text typed, as an app does.
    #[test]
    fn a_reply_reaches_the_app_through_windows() {
        use windows::core::Interface;
        use windows::Win32::System::Com::{CoRegisterClassObject, CoRevokeClassObject, IClassFactory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE};
        let _com = crate::com::Com::mta();
        let id = GUID::from_u128(0xF0014007_0000_4000_8000_000000000000 | u128::from(std::process::id()));
        let f = std::mem::ManuallyDrop::new(unsafe { IClassFactory::from_raw(&raw const app::FACTORY as *mut _) });
        let cookie = unsafe { CoRegisterClassObject(&id, &*f, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE) }.unwrap();
        let t = parse(CHAT);
        let way = Way { app_id: "Test.App".into(), clsid: Some(id), store: false };
        let b = way.reply(&t).unwrap();
        press(&way, &b.how, &b.args, Some(("tbReply", "geliyorum 🌙"))).unwrap();
        press(&way, &t.how, &t.launch, None).unwrap();
        unsafe { CoRevokeClassObject(cookie) }.unwrap();
        assert_eq!(*app::GOT.lock().unwrap(), [("Test.App".into(), "reply=42".into(), vec![("tbReply".into(), "geliyorum 🌙".into())]), ("Test.App".into(), "chat=42&x=1".into(), vec![])]);
        let nobody = Way { clsid: Some(GUID::from_u128(0xF0014007_0000_4000_8000_0000FFFFFFFF)), ..way };
        assert!(press(&nobody, "foreground", "x", None).is_err(), "an app that is gone is an error, not a wait");
    }

    /// By hand: which of this PC's notifications could be answered from the notch. Says apps and counts, never their words.
    #[test]
    #[ignore]
    fn real_answers() {
        let db = crate::wpn::open(&crate::wpn::path().unwrap()).unwrap();
        let mut seen = std::collections::BTreeMap::new();
        for t in db.toasts_after(0, 10_000).unwrap() {
            let w = way(&t.app_id);
            let k = format!("{} activator={} reply={} buttons={} opens={}", t.app_id, w.clsid.is_some(), w.reply(&t.acts).is_some(), w.buttons(&t.acts).len(), w.opens(&t.acts));
            *seen.entry(k).or_insert(0) += 1;
        }
        for (k, n) in seen {
            println!("{n} {k}");
        }
    }
}
