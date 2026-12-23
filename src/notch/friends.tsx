// MoonCall's friends in the notch: a row of moons, one for each, with what they are up to. A press
// opens one: a small push, a message, a call. A file dragged over the notch can be let go on a moon,
// and goes to that friend.
import { useEffect, useRef, useState } from 'react';
import { motion } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { composing } from '../ui/text';
import { ask, doing, doingIcon, Face, type Hearing, nameOf, PUSH, pushSign, RoomIcon, say, type Snap, type Status, T } from '../call/parts';
import { Duo, hearLine, listen } from '../call/hear';
import { T as W } from '../i18n/notch/friends';
import { L } from '../call/parts';
import { cue } from '../ui/sound';
import './friends.css';

const N = W[L];
export type Pal = { id: string; name: string; hue: number; on: boolean; group: boolean; status?: Status | null; unread: number; fresh: number; going: number };
/** Who can be reached: friends that are here first, then the groups, then the rest. */
export function usePals(): Pal[] {
  const [list, set] = useState<Pal[]>([]);
  useEffect(() => {
    let t = 0, live = true;
    const load = () => invoke<Snap | null>('call_state').then(s => {
      if (!live) return;
      if (!s?.runs) return set([]);
      set([
        ...(s.friends ?? []).filter(f => !f.blocked).map(f => ({ id: f.id, name: nameOf(f), hue: f.hue, on: !!f.live, group: false, status: f.live ? f.status : null, unread: f.unread, fresh: f.pool?.new ?? 0, going: 0 })),
        ...(s.groups ?? []).filter(g => g.joined).map(g => ({ id: g.id, name: g.name, hue: 0, on: g.members.some(m => m.id !== s.me?.id && m.live), group: true, unread: g.unread, fresh: g.pool?.new ?? 0, going: g.going ?? 0 })),
      ].sort((a, b) => Number(b.on) - Number(a.on) || Number(a.group) - Number(b.group) || a.name.localeCompare(b.name)));
    }, () => {});
    load();
    const un = on<{ t: string }>('call', e => { if (['state', 'friend', 'msg', 'pool', 'call', 'room-in'].includes(e.t)) { clearTimeout(t); t = window.setTimeout(load, 200); } });
    return () => { live = false; clearTimeout(t); un.then(f => f()); };
  }, []);
  return list;
}

const Head = ({ p, size, talk }: { p: Pal; size: number; talk?: boolean }) => (p.group ? <RoomIcon name={p.name} size={size} /> : <Face hue={p.hue} on={p.on} size={size} talk={talk} />);

/** The moons a dragged file can be let go on. The one under the pointer is known by its data-pal. */
export function PalDrop({ pals, aim }: { pals: Pal[]; aim: string }) {
  const l = pals.filter(p => p.on).slice(0, 6);
  if (!l.length) return null;
  return <div className="paldrop" aria-label={N.dropOn}>{l.map(p => <span key={p.id} data-pal={p.id} className={aim === p.id ? 'on' : ''}><Head p={p} size={38} talk={aim === p.id} /><b>{p.name}</b></span>)}</div>;
}
/** Which friend's moon lies under a point of the window (in its own pixels). */
export const palAt = (x: number, y: number) => document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-pal]')?.dataset.pal ?? '';
export const sendTo = (pal: string, paths: string[]) => paths.slice(0, 20).reduce((p, path) => p.then(() => ask({ do: 'offer', conv: pal, path })), Promise.resolve() as Promise<unknown>);

/** What just went to whom, or came from whom, for a moment. */
export function PalsPanel({ pals, focus, note, pet, hearing }: { hearing: Hearing; pals: Pal[]; focus: () => void; note: string; pet?: React.ReactNode }) {
  const [sel, setSel] = useState('');
  const [text, setText] = useState('');
  const [told, setTold] = useState('');
  const [fly, setFly] = useState<{ e: string; n: number } | null>(null);
  const row = useRef<HTMLDivElement>(null);
  const t = useRef(0);
  useEffect(() => () => clearTimeout(t.current), []);
  const p = pals.find(x => x.id === sel) ?? pals.find(x => x.on) ?? pals[0];
  const tell = (s: string) => { setTold(s); clearTimeout(t.current); t.current = window.setTimeout(() => setTold(''), 2600); };
  if (!p) return null;
  const push = (kind: string) => ask({ do: 'nudge', to: p.id, kind }).then(() => { setFly({ e: pushSign(kind), n: Date.now() }); tell(N.pushed(p.name)); }, e => tell(say(e)));
  const post = () => { const v = text.trim(); if (!v) return; setText(''); ask({ do: 'say', conv: p.id, text: v, re: null }).then(() => { cue('done'); tell(p.on ? N.sent : N.later); }, e => { setText(v); tell(say(e)); }); };
  const along = hearing.along?.who.id === p.id ? hearing.along : null, ear = hearing.ears.some(x => x.id === p.id);
  const hear = () => listen(p.id, !along).then(() => {}, e => tell(say(e)));
  const open = (conv: string) => invoke('call_open', { conv }).catch(() => {});
  const line = p.group ? (p.going ? T.goes(p.going) : p.on ? T.online : T.offline) : p.on ? doing(p.status) || T.online : T.away;
  return (
    <motion.div className="pals" key="pals" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }} onClick={e => e.stopPropagation()}>
      <div className="shead">{pet ?? <Ic n="people" sw={2} size={14} />}<b>{N.title}</b><small>{pals.filter(x => x.on && !x.group).length || ''}</small><span className="sp" /><button className="sbtn" onClick={() => open(p.id)}>{N.open}</button></div>
      <div className="palrow" ref={row} role="listbox" aria-label={N.title} onWheel={e => { const r = row.current; if (r && r.scrollWidth > r.clientWidth && e.deltaY) { r.scrollLeft += e.deltaY; e.stopPropagation(); } }}>
        {pals.slice(0, 24).map(x => (
          <button key={x.id} role="option" aria-selected={x.id === p.id} data-pal={x.on ? x.id : undefined} className={'pal' + (x.id === p.id ? ' on' : '') + (x.on ? '' : ' away')} title={x.name} onClick={() => setSel(x.id)} onDoubleClick={() => open(x.id)}>
            <span className="pf"><Head p={x} size={42} />{x.status?.mood && <i>{x.status.mood}</i>}{x.unread + x.fresh > 0 && <em>{x.unread + x.fresh > 9 ? '9+' : x.unread + x.fresh}</em>}</span>
            <b>{x.name}</b>
          </button>
        ))}
      </div>
      <div className="palcard">
        <span className="pt"><b>{p.name}</b><small className={told || note ? 'told' : ''} role="status">{!told && !note && doingIcon(p.status) && <Ic n={doingIcon(p.status)} sw={2} size={11} />}{told || note || (along ? hearLine(along) : ear ? T.hYou(p.name) : line)}</small></span>
        {!p.group && p.on && (along || (p.status?.doing?.kind === 'music' && !ear)) && <button className={'ib' + (along ? ' on' : '')} aria-pressed={!!along} title={along ? T.hLeave : T.hear} aria-label={along ? T.hLeave : T.hear} onClick={hear}><Ic n="phones" sw={2} /></button>}
        {!p.group && p.on && <span className="pushes" role="group" aria-label={T.push}>{PUSH.slice(0, 5).map(([k, e]) => <button key={k} title={T.pushes[k]} aria-label={T.pushes[k]} onClick={() => push(k)}>{e}</button>)}</span>}
        <button className="ib" disabled={!p.on} title={p.going ? T.comeIn : T.call} aria-label={p.going ? T.comeIn : T.call} onClick={() => ask({ do: 'start', conv: p.id }).then(() => open(p.id), e => tell(say(e)))}><Ic n="phone" sw={2} /></button>
        {fly && <i key={fly.n} className="flown" aria-hidden="true">{fly.e}</i>}
      </div>
      <div className="palsay">
        <input value={text} maxLength={2000} placeholder={T.write(p.name)} aria-label={T.write(p.name)} onPointerDown={focus} onFocus={focus} onChange={e => setText(e.target.value)} onKeyDown={e => { e.stopPropagation(); if (e.key === 'Enter' && !composing(e)) { e.preventDefault(); post(); } if (e.key === 'Escape') e.currentTarget.blur(); }} />
        <button className="ib" disabled={!text.trim()} title={T.send} aria-label={T.send} onClick={post}><Ic n="send" sw={2} /></button>
      </div>
    </motion.div>
  );
}

export type Pushed = { n: number; from: string; name: string; hue: number; kind: string };
/** Somebody's small push: it comes down for a moment, and one press gives it back. */
export function useNudge(quiet: boolean): { nudge: Pushed | null; close: () => void; hold: (v: boolean) => void } {
  const [nudge, set] = useState<Pushed | null>(null);
  const [held, hold] = useState(false);
  const q = useRef(quiet);
  q.current = quiet;
  useEffect(() => {
    const un = on<{ t: string; from: string; name: string; hue?: number; kind: string; muted?: boolean }>('call', e => {
      // while one focuses, only the call to focus together comes through
      if (e.t !== 'nudge' || e.muted || (q.current && e.kind !== 'focus')) return;
      cue('got');
      set({ n: Date.now(), from: e.from, name: e.name, hue: e.hue ?? 0, kind: e.kind });
    });
    return () => { un.then(f => f()); };
  }, []);
  useEffect(() => { if (!nudge || held) return; const t = setTimeout(() => set(null), 5200); return () => clearTimeout(t); }, [nudge, held]);
  return { nudge, close: () => { set(null); hold(false); }, hold };
}
export function NudgeCard({ n, close, hold }: { n: Pushed; close: () => void; hold: (v: boolean) => void }) {
  const [back, setBack] = useState('');
  const hears = n.kind === 'hear';
  const give = () => ask({ do: 'nudge', to: n.from, kind: n.kind }).then(() => { setBack(N.back); setTimeout(close, 1100); }, e => setBack(say(e)));
  return (
    <motion.div className={'msg nudgec ' + n.kind} initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.16 }} onClick={e => e.stopPropagation()} onMouseEnter={() => hold(true)} onMouseLeave={() => hold(false)} role="status">
      <span className="nf"><Face hue={n.hue} on size={40} /><i aria-hidden="true">{hears ? '🎧' : pushSign(n.kind)}</i></span>
      <div className="who"><b>{n.name}</b><small>{back || T.pushed[n.kind]?.(n.name).replace(n.name, '').trim() || ''}</small></div>
      <span className="sp" />
      {!hears && <button className="nb" onClick={give} disabled={!!back}>{pushSign(n.kind)}<span>{N.giveBack}</span></button>}
      <button className="ib" title={T.toMsg} aria-label={T.toMsg} onClick={() => { invoke('call_open', { conv: n.from }).catch(() => {}); close(); }}><Ic n="chats" sw={2} /></button>
    </motion.div>
  );
}

/** Under the song in the notch: who hears it at the same second. */
export function HearRow({ h }: { h: Hearing }) {
  const a = h.along, e = h.ears;
  if (!a && !e.length) return null;
  return (
    <div className="hrow" role="status">
      <Duo hues={a ? [a.who.hue, ...e.map(x => x.hue)] : e.map(x => x.hue)} still={!!a && a.state !== 'playing'} size={18} />
      <span>{a ? T.hWith(a.who.name) : e.length > 1 ? T.hMany(e.length) : T.hYou(e[0].name)}</span>
      {a && <button onClick={() => listen(a.who.id, false).catch(() => {})}>{T.hLeave}</button>}
    </div>
  );
}
