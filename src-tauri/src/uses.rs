//! Which program listens through the microphone or looks through the camera right now, for the notch to say. Windows tells it: the sound
//! system names the program behind every recording, and the camera's watcher whoever takes pictures from it. Nothing is asked in between,
//! so it takes nothing of the processor while nobody is at them. (What Settings shows in the registry is no longer written by newer ones.)

use crate::Lock;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use windows62::core::{implement, s, w, Interface, Ref, Result as Done, BOOL, GUID, HRESULT, PCWSTR};
use windows62::Win32::Foundation::PROPERTYKEY;
use windows62::Win32::Media::Audio::*;
use windows62::Win32::Media::MediaFoundation::{IMFSensorActivitiesReport, IMFSensorActivitiesReportCallback, IMFSensorActivitiesReportCallback_Impl, IMFSensorActivityMonitor, MFStartup, MFSTARTUP_LITE, MF_VERSION};
use windows62::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows62::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Use {
    pub name: String,
    pub mic: bool,
    pub cam: bool,
}

/// FoolMoon's own ears have their own signs; its pages are those of a call of MoonCall.
fn ours(exe: &str, calls: bool) -> bool {
    let file = exe.rsplit('\\').next().unwrap_or(exe).to_ascii_lowercase();
    file == "foolmoon.exe" || (calls && file == "msedgewebview2.exe")
}
/// Who uses what: each program once, however many of its processes are at it.
fn using(mic: &[u32], cam: &[u32], calls: bool, exe: impl Fn(u32) -> Option<String>, name: impl Fn(&str) -> String) -> Vec<(String, Use)> {
    let mut out: Vec<(String, Use)> = vec![];
    for (list, is_cam) in [(cam, true), (mic, false)] {
        for exe in list.iter().filter_map(|p| exe(*p)).filter(|e| !ours(e, calls)) {
            let i = out.iter().position(|(p, _)| *p == exe).unwrap_or_else(|| {
                out.push((exe.clone(), Use { name: name(&exe), ..Default::default() }));
                out.len() - 1
            });
            if is_cam {
                out[i].1.cam = true
            } else {
                out[i].1.mic = true
            }
        }
    }
    out
}

/* ---- what Windows calls back ---- */

enum News {
    /// Somebody began or ended, or a microphone came or went.
    Mic,
    /// The processes that take pictures from a camera now.
    Cam(Vec<u32>),
}

#[implement(IAudioSessionNotification, IAudioSessionEvents, IMMNotificationClient)]
struct Ear(Sender<News>);
impl Ear {
    fn news(&self) -> Done<()> {
        let _ = self.0.send(News::Mic);
        Ok(())
    }
}
impl IAudioSessionNotification_Impl for Ear_Impl {
    fn OnSessionCreated(&self, _: Ref<IAudioSessionControl>) -> Done<()> {
        self.news()
    }
}
impl IAudioSessionEvents_Impl for Ear_Impl {
    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> Done<()> {
        Ok(())
    }
    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> Done<()> {
        Ok(())
    }
    fn OnSimpleVolumeChanged(&self, _: f32, _: BOOL, _: *const GUID) -> Done<()> {
        Ok(())
    }
    fn OnChannelVolumeChanged(&self, _: u32, _: *const f32, _: u32, _: *const GUID) -> Done<()> {
        Ok(())
    }
    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> Done<()> {
        Ok(())
    }
    fn OnStateChanged(&self, _: AudioSessionState) -> Done<()> {
        self.news()
    }
    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> Done<()> {
        self.news()
    }
}
impl IMMNotificationClient_Impl for Ear_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Done<()> {
        self.news()
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Done<()> {
        self.news()
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Done<()> {
        self.news()
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Done<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Done<()> {
        Ok(())
    }
}

#[implement(IMFSensorActivitiesReportCallback)]
struct Eye(Sender<News>);
impl IMFSensorActivitiesReportCallback_Impl for Eye_Impl {
    fn OnActivitiesReport(&self, r: Ref<IMFSensorActivitiesReport>) -> Done<()> {
        let (r, mut who) = (r.ok()?, vec![]);
        unsafe {
            for i in 0..r.GetCount()? {
                let cam = r.GetActivityReport(i)?;
                for k in 0..cam.GetProcessCount()? {
                    let p = cam.GetProcessActivity(k)?;
                    if p.GetStreamingState()?.as_bool() {
                        who.push(p.GetProcessId()?);
                    }
                }
            }
        }
        let _ = self.0.send(News::Cam(who));
        Ok(())
    }
}
/// The camera's watcher, where this Windows has one: editions without the media parts do not.
fn eye(tell: Sender<News>) -> Option<IMFSensorActivityMonitor> {
    type Make = unsafe extern "system" fn(*mut core::ffi::c_void, *mut *mut core::ffi::c_void) -> HRESULT;
    unsafe {
        let lib = LoadLibraryExW(w!("mfsensorgroup.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let f = GetProcAddress(lib, s!("MFCreateSensorActivityMonitor"))?;
        // SAFETY: the signature Windows documents for it
        let make: Make = std::mem::transmute(f);
        // without this it says that nothing was started
        MFStartup(MF_VERSION, MFSTARTUP_LITE).ok()?;
        let (cb, mut out) = (IMFSensorActivitiesReportCallback::from(Eye(tell)), std::ptr::null_mut());
        make(cb.as_raw(), &mut out).ok().ok()?;
        let m = (!out.is_null()).then(|| IMFSensorActivityMonitor::from_raw(out))?;
        m.Start().ok()?;
        Some(m)
    }
}

/* ---- the microphones ---- */

/// What is listened to: each microphone by its name, and each recording on it. Dropped, Windows stops telling.
struct Ears {
    en: IMMDeviceEnumerator,
    told: IAudioSessionNotification,
    ev: IAudioSessionEvents,
    mics: HashMap<String, (IAudioSessionManager2, HashMap<String, IAudioSessionControl>)>,
}
impl Ears {
    fn new(tell: Sender<News>) -> Done<Self> {
        unsafe {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let told = IAudioSessionNotification::from(Ear(tell));
            en.RegisterEndpointNotificationCallback(&told.cast::<IMMNotificationClient>()?)?;
            Ok(Ears { en, ev: told.cast()?, told, mics: HashMap::new() })
        }
    }
    /// The processes that listen now. New microphones and recordings are followed from here on.
    fn who(&mut self) -> Done<Vec<u32>> {
        let mut who = vec![];
        unsafe {
            let list = self.en.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            let mut there = vec![];
            for i in 0..list.GetCount()? {
                let Ok(d) = list.Item(i) else { continue };
                let Ok(id) = d.GetId() else { continue };
                let name = id.to_string().unwrap_or_default();
                windows62::Win32::System::Com::CoTaskMemFree(Some(id.0 as _));
                if !self.mics.contains_key(&name) {
                    let Ok(m) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
                    let _ = m.RegisterSessionNotification(&self.told);
                    self.mics.insert(name.clone(), (m, HashMap::new()));
                }
                there.push(name);
            }
            self.mics.retain(|k, _| there.contains(k));
            for (m, kept) in self.mics.values_mut() {
                // (asking for the list is also what starts the telling)
                let Ok(l) = m.GetSessionEnumerator() else { continue };
                let mut alive = vec![];
                for i in 0..l.GetCount().unwrap_or(0) {
                    let Ok(c) = l.GetSession(i) else { continue };
                    let Ok(c2) = c.cast::<IAudioSessionControl2>() else { continue };
                    let Ok(id) = c2.GetSessionInstanceIdentifier() else { continue };
                    let name = id.to_string().unwrap_or_default();
                    windows62::Win32::System::Com::CoTaskMemFree(Some(id.0 as _));
                    if c.GetState().is_ok_and(|s| s == AudioSessionStateActive) {
                        who.push(c2.GetProcessId().unwrap_or(0));
                    }
                    if !kept.contains_key(&name) && c.RegisterAudioSessionNotification(&self.ev).is_ok() {
                        kept.insert(name.clone(), c);
                    }
                    alive.push(name);
                }
                kept.retain(|k, c| {
                    let stays = alive.contains(k);
                    if !stays {
                        let _ = c.UnregisterAudioSessionNotification(&self.ev);
                    }
                    stays
                });
            }
        }
        who.retain(|p| *p != 0);
        Ok(who)
    }
}

static NOW: Mutex<Vec<Use>> = Mutex::new(vec![]);
#[tauri::command]
pub fn uses_now() -> Vec<Use> {
    NOW.guard().clone()
}

/// Calls `changed` with who is at it whenever that changes, for as long as it says true.
fn watch(mut changed: impl FnMut(&[(String, Use)]) -> bool) {
    let _com = crate::com::Com::mta();
    let (tell, news) = channel();
    let _eye = eye(tell.clone());
    let mut ears = Ears::new(tell.clone()).ok();
    let (mut mic, mut cam, mut was) = (vec![], vec![], vec![]);
    let _ = tell.send(News::Mic);
    loop {
        // while somebody is at it, whether their program still runs is looked at now and then
        let first = if was.is_empty() { news.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { news.recv_timeout(Duration::from_secs(20)) };
        let mut again = true;
        match first {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(_) => {}
            Ok(n) => {
                // one beginning comes as several words
                std::thread::sleep(Duration::from_millis(120));
                again = false;
                for n in std::iter::once(n).chain(news.try_iter()) {
                    match n {
                        News::Mic => again = true,
                        News::Cam(p) => cam = p,
                    }
                }
            }
        }
        if again {
            mic = ears.as_mut().and_then(|e| e.who().ok()).unwrap_or_default();
        }
        let now = using(&mic, &cam, crate::call::busy(), crate::procs::exe_path, crate::procs::app_name);
        if now != was {
            was = now;
            if !changed(&was) {
                return;
            }
        }
    }
}

pub fn start(app: AppHandle) {
    let _ = std::thread::Builder::new().name("uses".into()).spawn(move || {
        watch(|now| {
            let list: Vec<Use> = now.iter().map(|(_, u)| u.clone()).collect();
            let was = std::mem::replace(&mut *NOW.guard(), list.clone());
            let _ = app.emit_to("notch", "uses", &list);
            // one that is not in front and was not at it before is worth a look from the user
            let front = crate::procs::exe_of_window(crate::fg::front_now()).unwrap_or_default();
            if now.iter().any(|(exe, u)| !was.contains(u) && !exe.eq_ignore_ascii_case(&front)) && !crate::notch::fills_a_screen(false) {
                let _ = app.emit_to("notch", "notch-peek", ());
            }
            true
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test who_uses_what_here -- --ignored --nocapture`, while a program begins and ends to listen or to look.
    #[test]
    #[ignore = "looks at this PC"]
    fn who_uses_what_here() {
        let (t, mut n) = (std::time::Instant::now(), 0);
        watch(|now| {
            println!("{:>5} ms {:?}", t.elapsed().as_millis(), now.iter().map(|(_, u)| u).collect::<Vec<_>>());
            n += 1;
            n < 4
        });
    }

    #[test]
    fn who_listens_and_looks() {
        let exe = |p: u32| Some([r"C:\Z\Zoom.exe", r"C:\f\foolmoon.exe", r"C:\e\msedgewebview2.exe"].get(p as usize / 10)?.to_string());
        let name = |p: &str| p.rsplit('\\').next().unwrap().to_string();
        let got = using(&[1, 2, 11, 21, 99], &[3], true, exe, name);
        assert_eq!(got, [(r"C:\Z\Zoom.exe".to_string(), Use { name: "Zoom.exe".into(), mic: true, cam: true })]);
        assert_eq!(using(&[1, 21], &[], false, exe, name).len(), 2);
    }
}
