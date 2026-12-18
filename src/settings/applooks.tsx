import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getLook, themePayload } from '../ui/look';
import * as i18n from '../i18n/settings/applooks';

type Own = { id: string; name: string; own: string | null };

/**
 * Each FoolMoon app follows the shared look, or wears one of its own (`theme.<app>.json`, crates/foolmoon-core): the look set
 * above, given to it as it is, or with a colour of its own. The app changes as soon as the file does.
 */
export function AppLooks({ L, flash }: { L: 'tr' | 'en'; flash: (s: string) => void }) {
  const T = i18n.TEXT[L];
  const [apps, setApps] = useState<Own[] | null>(null);
  const load = () => invoke<Own[]>('theme_app_list').then(setApps, () => setApps([]));
  useEffect(() => { load(); }, []);
  const give = (a: Own, accent?: string) => {
    const l = getLook();
    invoke('theme_app_write', { app: a.id, theme: themePayload(accent ? { ...l, accent } : l) }).then(() => { flash(T.given(a.name)); load(); }, () => {});
  };
  const back = (a: Own) => invoke('theme_app_write', { app: a.id, theme: null }).then(() => { flash(T.gone(a.name)); load(); }, () => {});
  return (
    <>
      <div className="grp">{T.grp}</div>
      <p className="muted note">{T.sub}</p>
      {apps && !apps.length && <p className="muted note">{T.none}</p>}
      <div className="applooks">
        {apps?.map(a => (
          <div key={a.id} className="al-row" data-app={a.id}>
            <span className="al-dot" style={a.own ? { background: a.own } : undefined} aria-hidden="true" />
            <span className="al-name">{a.name}<small>{a.own ? T.own : T.shared}</small></span>
            <label className="swc pick" title={T.colour} aria-label={T.colour}><input type="color" value={a.own || getLook().accent || '#e5383b'} onChange={e => give(a, e.target.value)} /></label>
            <button className="btn" onClick={() => give(a)}>{T.give}</button>
            {a.own && <button className="btn ghost" onClick={() => back(a)}>{T.back}</button>}
          </div>
        ))}
      </div>
    </>
  );
}
