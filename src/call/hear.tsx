// Listening along: one song on two PCs at the same second. Who listens with whom, as MoonCall's
// window and the notch both show it; the work itself is src-tauri/src/hear.rs.
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { ask, Face, type Hearing, type Snap, T } from './parts';
import './hear.css';

const NONE: Hearing = { along: null, ears: [] };

export function useHearing(): Hearing {
  const [h, set] = useState<Hearing>(NONE);
  useEffect(() => {
    let live = true;
    invoke<Snap | null>('call_state').then(s => { if (live && s?.hearing) set(s.hearing); }, () => {});
    const un = on<{ t: string; now?: Hearing }>('call', e => {
      if (e.t === 'hearing' && e.now) set(e.now);
    });
    return () => { live = false; un.then(f => f()); };
  }, []);
  return h;
}

export const listen = (who: string, yes = true) => ask({ do: 'hear', who, on: yes });

/** What the player here is up to, in a few words; the song's name once it plays. */
export const hearLine = (a: NonNullable<Hearing['along']>) => (a.state === 'playing' ? [a.a, a.b].filter(Boolean).join(' · ') : T.hState[a.state] ?? '');

/** Two moons with the sound between them. */
export function Duo({ hues, still, size = 26 }: { hues: number[]; still?: boolean; size?: number }) {
  const [a, ...rest] = hues;
  return (
    <span className={'duo' + (still ? ' still' : '')} aria-hidden="true">
      <Face hue={a} on size={size} />
      <span className="waves"><i /><i /><i /><i /><i /></span>
      <span className="ears">{rest.slice(0, 3).map((h, i) => <Face key={i} hue={h} on size={size} />)}{rest.length > 3 && <em>+{rest.length - 3}</em>}</span>
    </span>
  );
}

/** One line for whoever listens along here, or is listened along with; nothing when nobody is. */
export function HearBar({ h, hue }: { h: Hearing; hue: number }) {
  const a = h.along, ears = h.ears;
  return <>
    {a && <div className="hearb" role="status">
      <Duo hues={[a.who.hue, hue]} still={a.state !== 'playing'} size={22} />
      <span className="hearw"><b>{T.hWith(a.who.name)}</b><small>{hearLine(a)}</small></span>
      <button className="hx" title={T.hLeave} aria-label={T.hLeave} onClick={() => listen(a.who.id, false).catch(() => {})}><Ic n="x" sw={2.2} size={14} /></button>
    </div>}
    {ears.length > 0 && <div className="hearb" role="status">
      <Duo hues={[hue, ...ears.map(x => x.hue)]} size={22} />
      <span className="hearw"><b>{ears.length > 1 ? T.hMany(ears.length) : T.hYou(ears[0].name)}</b>{ears.length > 1 && <small>{ears.map(x => x.name).join(', ')}</small>}</span>
      <button className="hx" title={T.hStop} aria-label={T.hStop} onClick={() => ears.forEach(x => { ask({ do: 'hear-not', who: x.id }).catch(() => {}); })}><Ic n="x" sw={2.2} size={14} /></button>
    </div>}
  </>;
}
