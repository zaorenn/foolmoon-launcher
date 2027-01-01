// The waiting pocket (src-tauri/src/waits.rs): what is being waited for, a way to put something in it by hand, and the card that
// says it has happened. Before the PC goes off the card counts a minute down, in which it can be stopped.
import { useEffect, useRef, useState } from 'react';
import { motion } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { api, lang, on } from '../ui/bridge';
import { cue } from '../ui/sound';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/notch/waits';
import './waits.css';

const T = i18n.T[lang()];

type Kind = 'closed' | 'quiet' | 'download' | 'song' | 'friend' | 'message' | 'battery' | 'net' | 'phone' | 'spot';
/** What is asked for in words can also wait for the clock; the maker leaves that to a sentence. */
type Any = Kind | 'time';
export type Shown = { id: number; when: string; then: string; kind: Any; since: number };
export type Due = { id: number; kind: Any; title: string; text: string; secs: number; act: string };
type Choices = { downloads: boolean; song: string | null; programs: { exe: string; name: string }[]; friends: { id: string; name: string }[]; battery: number | null; plugged: boolean; net: boolean; phone: boolean };

const ICON: Record<Any, string> = { closed: 'x', quiet: 'chip', download: 'down', song: 'note', friend: 'people', message: 'chats', battery: 'batt', net: 'globe', phone: 'mobile', time: 'timer', spot: 'eye' };
/** Nobody looked at it for this long: it goes by itself. */
const STAYS = 14_000;

/** What is waited for now. */
export function useWaits(): Shown[] {
  const [l, set] = useState<Shown[]>([]);
  useEffect(() => {
    const got = (x: Shown[] | null) => set(Array.isArray(x) ? x : []);
    invoke<Shown[] | null>('waits_list').then(got, () => {});
    const un = on<Shown[]>('waits', got);
    return () => { un.then(f => f()); };
  }, []);
  return l;
}

/** The card, until it was read; one that counts down stays to its end. */
export function useDue() {
  const [d, set] = useState<(Due & { until: number }) | null>(null);
  const t = useRef(0);
  const leave = (ms: number) => { clearTimeout(t.current); t.current = window.setTimeout(() => set(null), ms); };
  useEffect(() => {
    const un = [
      on<Due>('wait-due', x => { cue('done'); set({ ...x, until: x.secs ? Date.now() + x.secs * 1000 : 0 }); if (x.secs) clearTimeout(t.current); else leave(STAYS); }),
      on<number>('wait-off', () => set(null)),
    ];
    return () => { clearTimeout(t.current); un.forEach(u => u.then(f => f())); };
  }, []);
  const close = () => { clearTimeout(t.current); set(null); };
  return {
    d, close,
    hold: (yes: boolean) => { if (d?.until) return; if (yes) clearTimeout(t.current); else leave(5000); },
    stop: () => { if (d?.until) invoke('wait_off', { id: d.id, act: d.act, now: false }).catch(() => {}); close(); },
    now: () => { if (d) invoke('wait_off', { id: d.id, act: d.act, now: true }).catch(() => {}); close(); },
  };
}

export function DueCard({ s, pet }: { s: ReturnType<typeof useDue>; pet: React.ReactNode }) {
  const d = s.d!;
  const [left, setLeft] = useState(d.secs);
  useEffect(() => {
    if (!d.until) return;
    const tick = () => setLeft(Math.max(0, Math.ceil((d.until - Date.now()) / 1000)));
    tick();
    const id = window.setInterval(tick, 250);
    return () => clearInterval(id);
  }, [d.until]);
  return (
    <motion.div className="msg wt-due" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.18, delay: 0.05 }} onMouseEnter={() => s.hold(true)} onMouseLeave={() => s.hold(false)} onClick={e => e.stopPropagation()} role={d.until ? 'alertdialog' : 'status'} aria-label={d.title}>
      <span className={'wt-ring' + (d.until ? ' run' : '')}>
        {d.until > 0 && <svg viewBox="0 0 44 44" aria-hidden="true"><circle cx="22" cy="22" r="19.5" /><circle className="on" cx="22" cy="22" r="19.5" pathLength={100} style={{ animationDuration: d.secs + 's' }} /></svg>}
        <Ic n={d.kind === 'closed' ? 'check' : ICON[d.kind] ?? 'wait'} sw={2} size={18} />
      </span>
      <div className="wt-said"><b>{d.title}</b><small>{d.text}{d.until > 0 && <em>{T.left(left)}</em>}</small></div>
      {d.until > 0
        ? <><button className="wt-now" onClick={s.now}>{T.now}</button><button className="wt-stop" autoFocus onClick={s.stop}>{T.stop}</button></>
        : <>{pet}<button className="wt-ok" onClick={s.close}>{T.ok}</button></>}
    </motion.div>
  );
}

/** The lines of what is waited for, on the focus tab. */
export function WaitLines({ l }: { l: Shown[] }) {
  if (!l.length) return null;
  return (
    <ul className="wt-list" aria-label={T.waits}>
      {l.map(w => (
        <li key={w.id}>
          <Ic n={ICON[w.kind] ?? 'wait'} sw={2} size={13} />
          <b title={w.when}>{w.when}</b><span title={w.then}>{w.then}</span>
          <button className="ib" onClick={() => { invoke('wait_drop', { id: w.id }).catch(() => {}); }} title={T.drop} aria-label={T.drop + ': ' + w.when}><Ic n="x" sw={2} size={12} /></button>
        </li>
      ))}
    </ul>
  );
}

/** The maker is open: for anything, or for one thing chosen already. */
export type Making = '' | 'any' | Kind;

const NEEDS: Kind[] = ['closed', 'quiet', 'friend', 'message', 'battery', 'spot'];

/** Something put in the pocket by hand: what happens, to whom, and what is done then. */
export function WaitMaker({ back, first }: { back: () => void; first?: Kind }) {
  const [c, setC] = useState<Choices | null>(null);
  const [kind, setKind] = useState<Kind | null>(first ?? null);
  const [thing, setThing] = useState('');
  const [pct, setPct] = useState(80);
  const [then, setThen] = useState('');
  const [other, setOther] = useState<string | null>(null);
  const [err, setErr] = useState('');
  useEffect(() => {
    let live = true;
    invoke<Choices | null>('wait_choices').then(x => { if (live && x) { setC(x); if (x.battery != null) setPct(x.plugged ? (x.battery < 80 ? 80 : 100) : Math.min(20, Math.max(5, x.battery - 5))); } }, () => {});
    return () => { live = false; };
  }, []);
  // what may come about on this PC now, the likeliest first
  const kinds = ([
    c?.downloads && 'download', c?.song && 'song', c?.net && 'net', 'closed', 'quiet', 'spot', c?.friends.length && 'friend', 'message', c?.battery != null && 'battery', c?.phone && 'phone', !c?.downloads && 'download',
  ] as (Kind | false | 0 | null | undefined | '')[]).filter((k): k is Kind => !!k);
  const up = c?.battery != null && pct > c.battery;
  const prog = c?.programs.find(p => p.exe === thing), friend = c?.friends.find(f => f.id === thing);
  const when = kind === 'closed' || kind === 'quiet' ? prog && { on: kind, exe: prog.exe, name: prog.name }
    : kind === 'friend' ? friend && { on: kind, id: friend.id, name: friend.name }
      : kind === 'spot' ? { on: kind, hwnd: 0, at: [0, 0, 0, 0], word: thing.trim() } : kind === 'message' ? { on: kind, who: thing.trim() }
        : kind === 'battery' ? { on: kind, at: pct, up }
          : kind === 'song' ? c?.song && { on: kind, title: c.song }
            : kind && { on: kind };
  const said = !kind ? '' : kind === 'closed' || kind === 'quiet' ? (prog ? T.said[kind](prog.name) : T[kind])
    : kind === 'friend' ? (friend ? T.said.friend(friend.name) : T.friend) : kind === 'message' ? T.said.message(thing.trim()) : kind === 'spot' ? T.said.spot(thing.trim()) : kind === 'battery' ? T.said.battery(pct, up) : kind === 'song' ? T.said.song(c?.song ?? '…') : T[kind];
  const add = () => {
    if (!when || (other !== null && !other.trim())) return;
    setErr('');
    invoke('wait_add', { when, then: other ?? then }).then(() => { cue('done'); back(); }, e => setErr(String(e)));
  };
  return (
    <motion.div className="wt-make" initial={{ opacity: 0, x: 14 }} animate={{ opacity: 1, x: 0 }} transition={{ duration: 0.16 }}>
      <div className="ncap"><button className="wt-back" onClick={kind && !first ? () => { setKind(null); setThing(''); setErr(''); } : back} title={T.back} aria-label={T.back}><Ic n="back" sw={2.2} size={12} /></button><span>{kind ? T.then : T.what}</span></div>
      {!kind && (
        <div className="wt-kinds">
          {kinds.map(k => <button key={k} onClick={() => { setKind(k); setThing(''); }} title={k === 'quiet' ? T.quietTip : k === 'song' ? c!.song! : undefined}><Ic n={ICON[k]} sw={2} size={14} /><span>{T.pick[k]}</span></button>)}
        </div>
      )}
      {kind && (
        <>
          {NEEDS.includes(kind) && (
            <div className="wt-things">
              {(kind === 'closed' || kind === 'quiet') && (c && !c.programs.length ? <small>{T.none}</small> : c?.programs.map(p => <button key={p.exe} aria-pressed={thing === p.exe} className={thing === p.exe ? 'on' : ''} onClick={() => setThing(p.exe)}>{p.name}</button>))}
              {kind === 'friend' && c?.friends.map(f => <button key={f.id} aria-pressed={thing === f.id} className={thing === f.id ? 'on' : ''} onClick={() => setThing(f.id)}>{f.name}</button>)}
              {(kind === 'message' || kind === 'spot') && <input value={thing} placeholder={kind === 'spot' ? T.word : T.who} aria-label={kind === 'spot' ? T.word : T.who} onFocus={() => api.notchFocus()} onChange={e => setThing(e.target.value)} />}
              {kind === 'battery' && <label><input type="range" min={5} max={100} step={5} value={pct} style={{ '--v': (pct - 5) / 95 } as React.CSSProperties} aria-label={T.battery} onChange={e => setPct(+e.target.value)} /></label>}
            </div>
          )}
          <div className="wt-acts" role="radiogroup" aria-label={T.then}>
            {Object.entries(T.acts).map(([k, v]) => <button key={k} role="radio" aria-checked={other === null && then === k} className={other === null && then === k ? 'on' : ''} onClick={() => { setThen(k); setOther(null); }}>{v}</button>)}
            <button role="radio" aria-checked={other !== null} className={other !== null ? 'on' : ''} onClick={() => setOther(o => o ?? '')}>{T.other}</button>
          </div>
          {other !== null && <input className="wt-other" autoFocus value={other} placeholder={T.otherPh} aria-label={T.other} onFocus={() => api.notchFocus()} onChange={e => { setOther(e.target.value); setErr(''); }} onKeyDown={e => { if (e.key === 'Enter') add(); }} />}
          <div className="wt-end">
            <p><b>{said}</b><span>{(other ?? T.acts[then]) || '…'}</span></p>
            <button className="wt-go" disabled={!when || (other !== null && !other.trim())} onClick={add}><Ic n="wait" sw={2} size={13} />{T.go}</button>
          </div>
          {err && <small className="wt-err" role="alert">{err}</small>}
        </>
      )}
    </motion.div>
  );
}

export const WAIT_T = T;
