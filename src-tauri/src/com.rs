//! COM opened on the calling thread for one piece of work and closed again when it is done.
//! Keep the guard as the first local of the scope, so every COM object made after it is
//! released before it closes COM.

use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED};

pub struct Com(bool);

impl Com {
    fn open(mode: COINIT) -> Self {
        // S_OK and S_FALSE both want a matching CoUninitialize. RPC_E_CHANGED_MODE (the thread
        // already runs COM the other way) does not, and the work can still go ahead on it.
        Com(unsafe { CoInitializeEx(None, mode) }.is_ok())
    }

    /// For dialogs and shell items, which want a single-threaded apartment.
    pub fn sta() -> Self {
        Self::open(COINIT_APARTMENTTHREADED)
    }

    /// For UI Automation and the audio endpoint.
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
