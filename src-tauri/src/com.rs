//! COM opened on the calling thread for one piece of work and closed again when it is done.
//! Keep the guard as the first local of the scope, so every COM object made after it is
//! released before it closes COM.

use std::sync::Once;
use windows::Win32::System::Com::{CoIncrementMTAUsage, CoInitializeEx, CoUninitialize, COINIT, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED};

pub struct Com(bool);

impl Com {
    /// The first one opens an apartment that stays for as long as the program runs. When the last thread left, Windows took the
    /// libraries behind it out of memory, while the way into them was still remembered for the next call or another thread was in
    /// them (text recognition and the shell's shortcuts do that): that call then jumped into nothing.
    fn open(mode: COINIT) -> Self {
        static STAY: Once = Once::new();
        STAY.call_once(|| {
            let _ = unsafe { CoIncrementMTAUsage() };
        });
        // S_OK and S_FALSE both want a matching CoUninitialize. RPC_E_CHANGED_MODE (the thread
        // already runs COM the other way) does not, and the work can still go ahead on it.
        Com(unsafe { CoInitializeEx(None, mode) }.is_ok())
    }

    /// For dialogs and shell items, which want a single-threaded apartment.
    pub fn sta() -> Self {
        Self::open(COINIT_APARTMENTTHREADED)
    }

    /// For UI Automation, the audio endpoint and Windows' text recognition.
    pub fn mta() -> Self {
        Self::open(COINIT_MULTITHREADED)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}
