// Where a user writes to for help: an address kept for that alone. Empty: nothing of it is shown.
import { invoke } from '@tauri-apps/api/core';
export const SUPPORT: string = import.meta.env.VITE_SUPPORT_MAIL ?? '';
/** Opens the user's own mail program with the version filled in; what is sent they see and send themselves. */
export const writeUs = (about: string) => invoke('open_target', { target: `mailto:${SUPPORT}?subject=${encodeURIComponent(about)}&body=${encodeURIComponent(`\n\n\nFoolMoon ${__APP_VERSION__}`)}` });
