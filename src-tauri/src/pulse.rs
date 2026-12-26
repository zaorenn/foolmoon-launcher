//! How loud the PC is, for what the notch draws round itself to music. Windows keeps that figure for its own volume mixer
//! (`IAudioMeterInformation`): one number is read, no sound is listened to, recorded or kept. It is only asked for while the
//! notch says something is drawn from it, and sent only when it changed.

use crate::com::Com;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

/// Which watch is on; a newer one, or a stop, ends the one before it.
static WATCH: AtomicU64 = AtomicU64::new(0);

fn meter() -> Option<IAudioMeterInformation> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        all.GetDefaultAudioEndpoint(eRender, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()
    }
}

/// How long until the next look: often while something sounds, now and then once it has been quiet for a while.
fn pause(quiet: Duration) -> Duration {
    Duration::from_millis(if quiet > Duration::from_secs(3) { 250 } else { 30 })
}
/// Worth telling the page: it moved by more than an eye would notice, or it just fell silent.
fn told(last: f32, now: f32) -> bool {
    (now - last).abs() > 0.01 || (now == 0. && last != 0.)
}

#[tauri::command]
pub fn sound_watch(app: AppHandle, on: bool) {
    let mine = WATCH.fetch_add(1, SeqCst) + 1;
    if !on {
        return;
    }
    let _ = std::thread::Builder::new().name("sound level".into()).spawn(move || {
        let _com = Com::mta();
        let (mut from, mut since, mut loud, mut last) = (meter(), Instant::now(), Instant::now(), 0f32);
        while WATCH.load(SeqCst) == mine {
            // headphones put in are another device: the one that plays now is looked up again
            if since.elapsed() > Duration::from_secs(3) {
                (from, since) = (meter(), Instant::now());
            }
            let now = from.as_ref().and_then(|m| unsafe { m.GetPeakValue() }.ok()).unwrap_or(0.);
            if now > 0.004 {
                loud = Instant::now();
            }
            if told(last, now) {
                last = now;
                if app.emit_to("notch", "sound-level", now).is_err() {
                    return;
                }
            }
            std::thread::sleep(pause(loud.elapsed()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_told_once_and_then_looked_at_seldom() {
        assert!(told(0.3, 0.) && !told(0., 0.) && told(0.2, 0.25) && !told(0.2, 0.205));
        assert!(told(0.005, 0.), "the last bit of a sound that ends");
        assert_eq!((pause(Duration::ZERO).as_millis(), pause(Duration::from_secs(4)).as_millis()), (30, 250));
    }

    /// The meter opens on a PC that has a sound output; one without has none and nothing breaks.
    #[test]
    fn the_meter_reads_a_share_or_nothing() {
        let _com = Com::mta();
        if let Some(v) = meter().and_then(|m| unsafe { m.GetPeakValue() }.ok()) {
            assert!((0. ..=1.).contains(&v), "{v}");
        }
    }
}
