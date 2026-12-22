//! Where the sound comes out: the speakers, headphones and screens Windows knows, and moving the sound to another one, which
//! Windows itself keeps two clicks deep.

use serde::Serialize;
use windows::core::{Interface, GUID, HRESULT, IUnknown, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia, eRender, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};

const NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
const FORM: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), pid: 0 };

/// Windows offers no public call to choose the output; its own sound settings, and every program that switches, use this object.
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IPOLICY: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
/// `SetDefaultEndpoint` in its table: three of IUnknown, ten before it.
const SET_DEFAULT: usize = 13;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Output {
    pub id: String,
    pub name: String,
    /// speakers, headphones, screen or other
    pub kind: &'static str,
    pub on: bool,
}

/// "Kulaklık (WH-1000XM4)" is Windows' word for the kind and the device's own name: the name is what tells two apart. Pure.
fn own_name(full: &str) -> String {
    let full = full.trim();
    match full.strip_suffix(')').and_then(|s| s.split_once(" (")) {
        Some((_, dev)) if !dev.trim().is_empty() => {
            // Windows numbers a device plugged in elsewhere before: "2- USB Audio"
            let dev = dev.trim();
            let dev = dev.split_once("- ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map_or(dev, |(_, d)| d);
            dev.to_string()
        }
        _ => full.to_string(),
    }
}

fn kind_of(form: u32) -> &'static str {
    match form {
        1 => "speakers",
        3 | 5 => "headphones",
        8..=10 => "screen",
        _ => "other",
    }
}

unsafe fn id_of(d: &IMMDevice) -> Option<String> {
    let p = d.GetId().ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as *const _));
    s
}

pub fn list() -> Result<Vec<Output>, String> {
    let _com = crate::com::Com::mta();
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let now = en.GetDefaultAudioEndpoint(eRender, eMultimedia).ok().and_then(|d| id_of(&d)).unwrap_or_default();
        let all = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for i in 0..all.GetCount().unwrap_or(0) {
            let Ok(d) = all.Item(i) else { continue };
            let (Some(id), Ok(props)) = (id_of(&d), d.OpenPropertyStore(STGM_READ)) else { continue };
            let full = props.GetValue(&NAME).map(|v| v.to_string()).unwrap_or_default();
            let form = props.GetValue(&FORM).ok().and_then(|v| u32::try_from(&v).ok()).unwrap_or(u32::MAX);
            let name = own_name(&full);
            out.push(Output { on: id == now, id, name: if name.is_empty() { full } else { name }, kind: kind_of(form) });
        }
        Ok(out)
    }
}

/// Moves the sound to `id`, for music, games and calls alike.
pub fn choose(id: &str) -> Result<(), String> {
    if !list()?.iter().any(|o| o.id == id) {
        return Err("gone".into());
    }
    let _com = crate::com::Com::mta();
    let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
    unsafe {
        let any: IUnknown = CoCreateInstance(&POLICY, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let mut p = std::ptr::null_mut();
        any.query(&IPOLICY, &mut p).ok().map_err(|e| e.to_string())?;
        // (given back when it goes out of sight, as any other)
        let policy = IUnknown::from_raw(p);
        type SetDefault = unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> HRESULT;
        let table = *(policy.as_raw() as *const *const usize);
        let set: SetDefault = std::mem::transmute(*table.add(SET_DEFAULT));
        for role in [eConsole, eMultimedia, eCommunications] {
            set(policy.as_raw(), PCWSTR(wide.as_ptr()), role).ok().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// The output somebody means by its name ("WH-1000") or its kind ("kulaklık"). Of two of a kind the one not in use. Pure.
pub fn meant<'a>(all: &'a [Output], want: &str) -> Option<&'a Output> {
    use crate::text::Fold;
    let w = crate::text::loose(want.trim());
    if w.is_empty() {
        return None;
    }
    if let Some(o) = all.iter().find(|o| o.name.fold() == want.trim().fold()).or_else(|| all.iter().find(|o| crate::text::loose(&o.name).contains(&w))) {
        return Some(o);
    }
    let says = |words: &[&str]| words.iter().any(|x| w.contains(x));
    let kind = if says(&["kulak", "headphone", "headset", "earbud", "earphone"]) {
        "headphones"
    } else if says(&["hoparlor", "speaker"]) {
        "speakers"
    } else if says(&["ekran", "monitor", "televizyon", "screen", "tv"]) {
        "screen"
    } else {
        return None;
    };
    all.iter().find(|o| o.kind == kind && !o.on).or_else(|| all.iter().find(|o| o.kind == kind))
}

#[tauri::command(async)]
pub fn outputs_list() -> Vec<Output> {
    list().unwrap_or_default()
}

#[tauri::command(async)]
pub fn output_choose(id: String) -> Result<Vec<Output>, String> {
    choose(&id)?;
    list()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_device_says_its_own_name() {
        assert_eq!(own_name("Kulaklık (WH-1000XM4)"), "WH-1000XM4");
        assert_eq!(own_name("Speakers (2- USB Audio Device)"), "USB Audio Device");
        assert_eq!(own_name("Hoparlör (Realtek(R) Audio)"), "Realtek(R) Audio");
        assert_eq!(own_name("LG ULTRAGEAR"), "LG ULTRAGEAR");
    }

    #[test]
    fn a_name_or_a_kind_finds_the_output() {
        let o = |id: &str, name: &str, kind, on| Output { id: id.into(), name: name.into(), kind, on };
        let all = [o("1", "Realtek(R) Audio", "speakers", true), o("2", "WH-1000XM4", "headphones", false), o("3", "USB Audio", "speakers", false), o("4", "LG ULTRAGEAR", "screen", false)];
        let id = |w: &str| meant(&all, w).map(|o| o.id.as_str());
        assert_eq!(id("wh-1000"), Some("2"));
        assert_eq!(id("kulaklığa"), Some("2"));
        assert_eq!(id("Hoparlör"), Some("3"), "the speakers it is not coming from already");
        assert_eq!(id("monitörden"), Some("4"));
        assert_eq!(id("mutfak"), None);
        assert_eq!(id(""), None);
    }

    /// On this PC: choosing the output already in use changes nothing and must be allowed.
    #[test]
    #[ignore]
    fn the_output_in_use_can_be_chosen_again() {
        let l = list().unwrap();
        println!("{l:#?}");
        let on = l.iter().find(|o| o.on).expect("one is in use");
        choose(&on.id).unwrap();
        assert_eq!(list().unwrap(), l);
    }
}
