// Settings ▸ Privacy: four levels, named after the moon as it hides. What each does is in src-tauri/src/veil.rs.
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { T as ALL } from '../i18n/settings/privacy';
import './privacy.css';

const T = ALL[lang()];
export type Veil = '' | 'half' | 'crescent' | 'new';
const LEVELS: { id: Veil; k: 'full' | 'half' | 'crescent' | 'new'; lit: string }[] = [
  { id: '', k: 'full', lit: 'M20 4a16 16 0 0 1 0 32a16 16 0 0 1 0-32z' },
  { id: 'half', k: 'half', lit: 'M20 4a16 16 0 0 1 0 32z' },
  { id: 'crescent', k: 'crescent', lit: 'M20 4a16 16 0 0 1 0 32a19 19 0 0 0 0-32z' },
  { id: 'new', k: 'new', lit: '' },
];

/** The same four at the first start: the words of one tell what it does. */
export function PrivacyPick({ L }: { L: 'tr' | 'en' }) {
  const [now, setNow] = useState<Veil>('');
  const [bad, setBad] = useState('');
  useEffect(() => { invoke<Veil | null>('veil_get').then(v => setNow(v ?? ''), () => {}); }, []);
  const W = ALL[L], l = LEVELS.find(x => x.id === now) ?? LEVELS[0];
  const go = (id: Veil) => { const was = now; setNow(id); setBad(''); invoke('veil_set', { level: id || 'full' }).catch(e => { setNow(was); setBad(String(e)); }); };
  return <>
    <div className="pvpick" role="radiogroup" aria-label={W.group}>
      {LEVELS.map(x => (
        <button key={x.k} type="button" role="radio" aria-checked={now === x.id} className={now === x.id ? 'on' : ''} onClick={() => go(x.id)}>
          <svg viewBox="0 0 40 40" aria-hidden="true"><circle cx="20" cy="20" r="16" />{x.lit && <path d={x.lit} />}</svg><b>{W[x.k]}</b><small>{W[`${x.k}Sub`]}</small>
        </button>
      ))}
    </div>
    <ul className="pvsays" aria-live="polite">{W[`${l.k}Has`].map(t => <li key={t}>{t}</li>)}</ul>
    {bad && <p className="pv-bad" role="alert">{bad}</p>}
  </>;
}

export function PrivacyTab() {
  const [now, setNow] = useState<Veil | null>(null);
  const [sure, setSure] = useState(false);
  const [busy, setBusy] = useState(false);
  const [bad, setBad] = useState('');
  useEffect(() => { invoke<Veil | null>('veil_get').then(v => setNow(v ?? ''), e => setBad(String(e))); }, []);
  const go = async (id: Veil) => {
    setBusy(true); setBad(''); setSure(false);
    try { const r = await invoke<{ level: Veil; left: boolean }>('veil_set', { level: id || 'full' }); setNow(r.level); if (r.left) setBad(T.left); }
    catch (e) { setBad(String(e)); invoke<Veil>('veil_get').then(setNow, () => {}); }
    setBusy(false);
  };
  // (the one that stops things asks first)
  const pick = (id: Veil) => { setBad(''); if (id === 'new' && now !== 'new') setSure(true); else go(id); };
  return <>
    <p className="pv-lead">{T.lead}</p>
    <div className="pv" role="radiogroup" aria-label={T.group}>
      {LEVELS.map(l => (
        <div key={l.k} className={'pv-lv ' + l.k + (now === l.id ? ' on' : '')}>
          <button type="button" role="radio" aria-checked={now === l.id} aria-describedby={'pv-' + l.k} disabled={busy || now === null} onClick={() => pick(l.id)}>
            <svg viewBox="0 0 40 40" aria-hidden="true"><circle cx="20" cy="20" r="16" />{l.lit && <path d={l.lit} />}</svg>
            <span className="pv-n"><b>{T[l.k]} <em>{T[`${l.k}Tag`]}</em></b><small>{T[`${l.k}Sub`]}</small></span>
            {now === l.id && <Ic n="check" size={18} />}
          </button>
          <ul id={'pv-' + l.k}>{T[`${l.k}Has`].map(t => <li key={t}>{t}</li>)}</ul>
          {l.id === 'new' && sure && <div className="pv-sure" role="alert"><span>{T.sureText}</span><button type="button" className="btn" onClick={() => go('new')}>{T.sure}</button><button type="button" className="btn ghost" onClick={() => setSure(false)}>{T.cancel}</button></div>}
        </div>
      ))}
    </div>
    {bad && <p className="pv-bad" role="alert">{bad}</p>}
    <p className="pv-note">{T.back}</p>
    <p className="pv-note">{T.apart}</p>
  </>;
}
