// A look or a widget somebody gave, on its way to the page in Settings where it is tried.
import { invoke } from '@tauri-apps/api/core';

/** Something somebody gave is opened in Settings to be tried there: left where its page looks when it opens. */
export type Try = { kind: 'look' | 'widget'; code: string };
export function tryOut(t: Try) {
  localStorage.setItem('fm.try', JSON.stringify(t));
  return invoke('settings_open', { page: t.kind === 'look' ? 'market' : 'widgets' }).catch(() => {});
}
/** The same from inside Settings: the page it belongs to may be open already. */
export function offer(t: Try) {
  localStorage.setItem('fm.try', JSON.stringify(t));
  window.dispatchEvent(new Event('fm-try'));
}
/** Takes what waits for this page, now and while it stays open. */
export function onTry(kind: Try['kind'], got: (code: string) => void) {
  const look = () => {
    try {
      const t = JSON.parse(localStorage.getItem('fm.try') || 'null') as Try | null;
      if (t?.kind === kind && typeof t.code === 'string') { localStorage.removeItem('fm.try'); got(t.code); }
    } catch { localStorage.removeItem('fm.try'); }
  };
  look();
  const on = (e: StorageEvent) => { if (e.key === 'fm.try' && e.newValue) look(); };
  window.addEventListener('storage', on);
  window.addEventListener('fm-try', look);
  return () => { window.removeEventListener('storage', on); window.removeEventListener('fm-try', look); };
}
