// The site of a MoonBrowser that fills the main screen (src-tauri/src/site.rs): there is one notch then, and it says where one is.

import { useEffect, useState, type MouseEvent } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on, lang } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/notch/live';

const T = i18n.T[lang()];

export type Site = { host: string; lock: boolean; loading: boolean; back: boolean };

/** `takes`: this notch hangs where the browser's would. `there`: that browser lies under it. */
export function useSite(takes: boolean, there: boolean): Site | null {
  const [at, set] = useState<Site | null>(null);
  useEffect(() => { invoke('site_mine', { on: takes }).catch(() => {}); }, [takes]);
  useEffect(() => {
    if (!there) return set(null);
    const hear = (v: (Site & { hwnd?: number }) | null) => set(v?.hwnd ? v : null);
    invoke<Site & { hwnd?: number }>('site_now').then(hear, () => {});
    const un = on<Site & { hwnd?: number }>('site', hear);
    return () => { un.then(f => f()); };
  }, [there]);
  return takes && there ? at : null;
}

export function SiteChip({ s, row }: { s: Site; row?: boolean }) {
  const go = (word: string) => (e: MouseEvent) => { e.stopPropagation(); invoke('site_do', { word }).catch(() => {}); };
  return (
    <span className={'site' + (row ? ' row' : '')}>
      <button disabled={!s.back} onClick={go('back')} title={T.siteBack} aria-label={T.siteBack}><Ic n="back" sw={2} size={13} /></button>
      <button onClick={go('reload')} title={T.siteReload} aria-label={T.siteReload} className={s.loading ? 'on' : ''}><Ic n="refresh" sw={2} size={13} /></button>
      <button className="host" onClick={go('address')} title={T.siteGo}><Ic n={s.lock ? 'lock' : 'globe'} sw={2} size={11} /><b>{s.host || T.sitePrivate}</b></button>
    </span>
  );
}
