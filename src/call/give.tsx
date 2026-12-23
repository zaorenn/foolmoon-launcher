// "Give it to a friend", wherever something can be given: a look in Discover, a widget of one's own.
// Shows nobody while MoonCall is off or empty: then there is only the code to copy.
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { ask, Face, nameOf, RoomIcon, say, type Snap, T } from './parts';
import './give.css';

type To = { id: string; name: string; hue?: number; on: boolean; group: boolean };
export function GiveTo({ kind, make, flash, small = false, name }: { kind: 'look' | 'widget'; make: () => Promise<{ name: string; code: string }>; flash: (t: string, bad?: boolean) => void; small?: boolean; name?: string }) {
  const [who, setWho] = useState<To[]>([]);
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState('');
  const box = useRef<HTMLSpanElement>(null);
  const load = () => invoke<Snap | null>('call_state').then(s => setWho([
    ...(s?.friends ?? []).filter(f => !f.blocked).map(f => ({ id: f.id, name: nameOf(f), hue: f.hue, on: !!f.live, group: false })),
    ...(s?.groups ?? []).filter(g => g.joined).map(g => ({ id: g.id, name: g.name, on: true, group: true })),
  ].sort((a, b) => Number(b.on) - Number(a.on) || a.name.localeCompare(b.name))), () => {});
  useEffect(() => { load(); }, []);
  useEffect(() => {
    if (!open) return;
    load();
    const out = (e: PointerEvent) => { if (!box.current?.contains(e.target as Node)) setOpen(false); };
    window.addEventListener('pointerdown', out);
    return () => window.removeEventListener('pointerdown', out);
  }, [open]);
  if (!who.length) return null;
  const go = (x: To, pool: boolean) => {
    setBusy(x.id);
    make().then(g => (pool ? ask({ do: 'pool-add', conv: x.id, kind, name: g.name, about: '', what: g.code }) : ask({ do: 'give', conv: x.id, kind, ...g })))
      .then(() => { flash(pool ? T.givePooled(x.name) : T.gave(x.name)); setOpen(false); }, e => flash(say(e), true)).finally(() => setBusy(''));
  };
  const label = name ? `${name}: ${T.give}` : T.give;
  return (
    <span className="giveto" ref={box} onKeyDown={e => { if (e.key === 'Escape' && open) { e.stopPropagation(); setOpen(false); } }}>
      <button type="button" className={small ? 'wp-ic' : 'btn ghost sm'} aria-label={label} title={T.give} aria-expanded={open} onClick={() => setOpen(o => !o)}><Ic n="send" sw={1.8} size={13} />{!small && T.give}</button>
      {open && <span className="givel" role="menu" aria-label={T.give}>
        {who.map(x => (
          <span key={x.id} className="giver">
            <button type="button" role="menuitem" disabled={!!busy} onClick={() => go(x, false)}>{x.group ? <RoomIcon name={x.name} size={24} /> : <Face who={x.id} hue={x.hue ?? 0} on={x.on} size={24} />}<b>{x.name}</b></button>
            <button type="button" role="menuitem" className="gp" disabled={!!busy} title={T.toPool} aria-label={`${x.name}: ${T.toPool}`} onClick={() => go(x, true)}><Ic n="box" size={15} /></button>
          </span>
        ))}
      </span>}
    </span>
  );
}
