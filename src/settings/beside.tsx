// Settings ▸ Devices: where the user's other PCs stand beside this one. A PC is dragged to a side (or moved with the
// arrow keys); from then on the pointer that is pushed over that edge goes on there, and the keyboard with it. The
// work is MoonFiles' (crates/rf-app/src/beside.rs).

import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from 'react';
import { inbox, lang, type Device, type PhoneState } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/settings/beside';
import './beside.css';

const T = i18n.T[lang()];
export type Side = '' | 'left' | 'right' | 'top' | 'bottom';

/** The middle of each place, from the middle of this PC, in pixels. */
const AT: Record<Exclude<Side, ''>, [number, number]> = { left: [-161, 0], right: [161, 0], top: [0, -87], bottom: [0, 87] };
const KEY: Record<string, Side> = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'top', ArrowDown: 'bottom', Delete: '', Backspace: '' };

/** The side a screen dropped at (x, y) from this PC's middle belongs to; none when it was put down far away. */
export function sideAt(x: number, y: number): Side {
  if (Math.abs(x) > 270 || Math.abs(y) > 135) return '';
  // (as wide as it is, this PC is reached from its sides more easily than from above)
  return Math.abs(x) / 161 >= Math.abs(y) / 87 ? (x < 0 ? 'left' : 'right') : y < 0 ? 'top' : 'bottom';
}

type Held = { id: string; x: number; y: number; from: [number, number] };

export function Beside({ st, flash }: { st: PhoneState; flash: (t: string, bad?: boolean) => void }) {
  const pcs = st.devices.filter(d => d.os !== 'android' && d.os !== 'ios' && d.side != null);
  // what was just chosen holds until MoonFiles says it back
  const [mine, setMine] = useState<Record<string, Side>>({});
  const [held, setHeld] = useState<Held | null>(null);
  const moved = useRef(false);
  const told = JSON.stringify(pcs.map(d => [d.id, d.side]));
  useEffect(() => { setMine({}); }, [told]);
  if (!pcs.length) return null;

  const sideOf = (d: Device): Side => mine[d.id] ?? ((d.side || '') as Side);
  const place = (d: Device, side: Side) => {
    if (side === sideOf(d)) return;
    setMine(m => {
      const n = { ...m, [d.id]: side };
      // a side holds one PC: the one that stood there steps back
      if (side) for (const o of pcs) if (o.id !== d.id && (n[o.id] ?? o.side) === side) n[o.id] = '';
      return n;
    });
    inbox.ask(d.id, { do: `beside:${side}` }).catch(e => { setMine({}); flash(String(e), true); });
  };
  const free = pcs.filter(d => !sideOf(d));
  /** Where a screen rests: at its side, or in the row below. */
  const spot = (d: Device): [number, number] => {
    const s = sideOf(d);
    if (s) return AT[s];
    const n = free.indexOf(d);
    return [(n - (free.length - 1) / 2) * 118, 183];
  };
  const drag = (d: Device) => ({
    onPointerDown: (e: PointerEvent<HTMLButtonElement>) => {
      if (e.button !== 0) return;
      e.currentTarget.setPointerCapture(e.pointerId);
      moved.current = false;
      setHeld({ id: d.id, x: e.clientX, y: e.clientY, from: spot(d) });
    },
    onPointerMove: (e: PointerEvent<HTMLButtonElement>) => {
      if (held?.id !== d.id) return;
      const [x, y] = [held.from[0] + e.clientX - held.x, held.from[1] + e.clientY - held.y];
      if (!moved.current && Math.hypot(e.clientX - held.x, e.clientY - held.y) < 4) return;
      moved.current = true;
      e.currentTarget.style.setProperty('--x', `${x}px`);
      e.currentTarget.style.setProperty('--y', `${y}px`);
      setHeld(h => h && { ...h });
    },
    onPointerUp: (e: PointerEvent<HTMLButtonElement>) => {
      if (held?.id !== d.id) return;
      const [x, y] = [held.from[0] + e.clientX - held.x, held.from[1] + e.clientY - held.y];
      setHeld(null);
      if (moved.current) place(d, sideAt(x, y));
    },
    onPointerCancel: () => setHeld(null),
    onKeyDown: (e: KeyboardEvent) => { if (e.key in KEY) { e.preventDefault(); place(d, KEY[e.key]); } },
  });

  const placed = pcs.filter(d => sideOf(d));
  const first = placed.find(d => d.here) ?? placed[0];
  const refused = st.beside?.state === 'off' ? pcs.find(d => d.id === st.beside!.id) : undefined;
  return (
    <section className="bs">
      <h3>{T.title}</h3>
      <p className="bs-sub">{T.sub}</p>
      <div className={'bs-desk' + (held && moved.current ? ' aim' : '') + (free.length || held ? ' row' : '')} role="group" aria-label={T.title}>
        <span className="bs-me"><i /><b>{T.me}</b></span>
        {(Object.keys(AT) as Exclude<Side, ''>[]).map(s => <span key={s} className={'bs-slot' + (pcs.some(d => sideOf(d) === s && held?.id !== d.id) ? ' full' : '')} style={{ '--x': `${AT[s][0]}px`, '--y': `${AT[s][1]}px` } as CSSProperties} />)}
        {placed.filter(d => d.here && !held).map(d => <i key={d.id} className="bs-cur" data-side={sideOf(d)} aria-hidden="true"><svg viewBox="0 0 14 18" width="13" height="17"><path d="M1.5 1.3v13l3.4-3 2.2 5 2.2-1-2.2-4.8h4.6z" /></svg></i>)}
        {pcs.map(d => {
          const [x, y] = spot(d);
          const s = sideOf(d);
          return (
            <button key={d.id} className={'bs-pc' + (d.here ? ' here' : '') + (s ? ' on' : '') + (held?.id === d.id ? ' held' : '') + (st.beside?.id === d.id && st.beside.state === 'there' ? ' busy' : '')}
              style={held?.id === d.id && moved.current ? undefined : { '--x': `${x}px`, '--y': `${y}px` } as CSSProperties}
              aria-label={`${d.name}: ${T.at[s || 'none']}. ${T.keys}`} title={T.keys} {...drag(d)}>
              <b>{d.name}</b><small>{d.here ? T.here : T.away}</small>
            </button>
          );
        })}
      </div>
      <p className="bs-say" role="status">
        {refused ? <span className="bad"><Ic n="lock" sw={1.8} size={14} />{T.refused(refused.name)}</span>
          : first ? <span><Ic n="move" sw={1.8} size={14} />{T.how(first.name, T.edge[sideOf(first) as Exclude<Side, ''>])}</span>
            : <span><Ic n="screen" sw={1.8} size={14} />{T.drop}</span>}
      </p>
    </section>
  );
}
