// The windows' own choices (look, theme, pet…), for the account: its backup, and the same choices on all of one's PCs.
import { invoke } from '@tauri-apps/api/core';
import { emit, on } from './bridge';

export function collectPrefs(): Record<string, string> {
  return Object.fromEntries(Object.entries({ ...localStorage }).filter(([k, v]) => k.startsWith('fm.') && typeof v === 'string'));
}
/** Puts choices from elsewhere in place, in every window; null: it is not chosen any more. */
export function takePrefs(p: Record<string, string | null>) {
  const got = Object.entries(p).filter(([k, v]) => k.startsWith('fm.') && (v === null || typeof v === 'string'));
  // (the pack's colours before the theme that is made of them)
  for (const [k, v] of got) if (v === null) localStorage.removeItem(k); else localStorage.setItem(k, v);
  for (const [k, v] of got) emit('fm-pref', { k: k.slice(3), v: v ?? '' });
}
/** Tells the app now and then, and a moment after a change, so a backup made by itself has them. */
export function keepPrefs() {
  let soon = 0;
  const tell = () => { clearTimeout(soon); soon = 0; invoke<Record<string, string | null> | null>('cloud_prefs', { prefs: collectPrefs() }).then(p => { if (p && Object.keys(p).length) takePrefs(p); }, () => {}); };
  const later = () => { if (!soon) soon = window.setTimeout(tell, 4000); };
  tell();
  const id = window.setInterval(tell, 25 * 60_000), un = [on('fm-pref', later), on('cloud-prefs', tell)];
  addEventListener('storage', later);
  return () => { window.clearInterval(id); clearTimeout(soon); removeEventListener('storage', later); un.forEach(u => u.then(f => f())); };
}
