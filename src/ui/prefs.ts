// The windows' own choices (look, theme, pet…), for the account's backup.
import { invoke } from '@tauri-apps/api/core';

export function collectPrefs(): Record<string, string> {
  return Object.fromEntries(Object.entries({ ...localStorage }).filter(([k, v]) => k.startsWith('fm.') && typeof v === 'string'));
}
/** Tells the app now and then, so a backup made by itself has them. */
export function keepPrefs() {
  const tell = () => { invoke('cloud_prefs', { prefs: collectPrefs() }).catch(() => {}); };
  tell();
  const id = window.setInterval(tell, 25 * 60_000);
  return () => window.clearInterval(id);
}
