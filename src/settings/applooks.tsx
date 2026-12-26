import { useLuna } from '../ui/luna';
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getLook, themePayload } from '../ui/look';
import type { MaterialId } from '../ui/material';
import { TEXT as STUDIO_T, wordOf } from '../i18n/settings/studio';
import * as i18n from '../i18n/settings/applooks';

type Own = { id: string; name: string; own: string | null; material: MaterialId | null };
const EVERY: MaterialId[] = ['moonstone', 'obsidian', 'ceramic', 'paper', 'glass', 'frost', 'crystal', 'titanium', 'grain'];

/**
 * Each FoolMoon app follows the shared look, or wears one of its own (`theme.<app>.json`, crates/foolmoon-core): pick a
 * material and/or accent directly for that app without changing the launcher's own look. The app changes as soon as the file does.
 */
export function AppLooks({ L, flash }: { L: 'tr' | 'en'; flash: (s: string) => void }) {
  const T = i18n.TEXT[L];
  const ST = STUDIO_T[L], luna = useLuna(), MATERIALS = EVERY.filter(m => luna || m !== 'grain');
  const [apps, setApps] = useState<Own[] | null>(null);
  const load = () => invoke<Own[]>('theme_app_list').then(setApps, () => setApps([]));
  useEffect(() => { load(); }, []);
  const give = (a: Own, opts?: { material?: MaterialId; accent?: string }) => {
    const l = getLook();
    const material = opts?.material ?? a.material ?? l.material;
    const accent = opts?.accent ?? a.own ?? l.accent;
    invoke('theme_app_write', { app: a.id, theme: themePayload({ ...l, material, accent }) }).then(() => { flash(T.given(a.name)); load(); }, () => {});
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
            <span className="al-name">{a.name}<small>{a.material ? ST[wordOf(a.material)] : a.own ? T.own : T.shared}</small></span>
            <select
              className="sel al-mat"
              aria-label={`${a.name} ${T.material}`}
              value={a.material ?? ''}
              onChange={e => e.target.value ? give(a, { material: e.target.value as MaterialId }) : back(a)}
            >
              <option value="">{T.shared}</option>
              {MATERIALS.map(m => <option key={m} value={m}>{ST[wordOf(m)]}</option>)}
            </select>
            <label className="swc pick" title={T.colour} aria-label={T.colour}><input type="color" value={a.own || getLook().accent || '#e5383b'} onChange={e => give(a, { accent: e.target.value })} /></label>
            <button className="btn" onClick={() => give(a, { material: getLook().material, accent: getLook().accent })}>{T.give}</button>
            {(a.own || a.material) && <button className="btn ghost" onClick={() => back(a)}>{T.back}</button>}
          </div>
        ))}
      </div>
    </>
  );
}
