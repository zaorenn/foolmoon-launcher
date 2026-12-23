// "While you were away": one card in the notch when somebody is back at the PC, with who called and
// wrote, what MoonAgent finished, the timers that rang and what was downloaded (src-tauri/src/away.rs).
import { useEffect, useRef, useState } from 'react';
import { motion } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { pref } from '../ui/look';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/notch/recap';
import './recap.css';

const L = pref.get('lang', 'tr') as 'tr' | 'en';
const T = i18n.T[L];

export type Thing = { kind: 'call' | 'message' | 'agent' | 'timer' | 'download'; at: number; n: number; who: string; app: string; text: string; conv: string | null };
export type Recap = { since: number; until: number; things: Thing[]; more: number };

const ICON: Record<Thing['kind'], string> = { call: 'phone', message: 'chats', agent: 'sparkle', timer: 'timer', download: 'down' };
/** Nobody looked at it for this long: it goes by itself (called back from the launcher). */
const STAYS = 30_000;

const clock = (ms: number) => new Date(ms).toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' });

/** The card, kept until it was read; while `wait` (a focus session, a presentation) it is held back. */
export function useRecap(on_: boolean, wait: boolean) {
  const [r, set] = useState<Recap | null>(null);
  const t = useRef(0), off = useRef(!on_);
  off.current = !on_;
  const leave = (ms: number) => { clearTimeout(t.current); t.current = window.setTimeout(() => set(null), ms); };
  useEffect(() => {
    const un = on<Recap>('away', d => { if (!off.current) set(d); });
    return () => { clearTimeout(t.current); un.then(f => f()); };
  }, []);
  const shown = wait ? null : r;
  useEffect(() => { if (shown) leave(STAYS); }, [shown]);
  return { r: shown, close: () => { clearTimeout(t.current); set(null); }, hold: (yes: boolean) => { if (yes) clearTimeout(t.current); else leave(6000); } };
}

const line = (x: Thing): [string, string] =>
  x.kind === 'call' ? [x.who, x.n > 1 ? T.calls(x.n) : T.call]
    : x.kind === 'message' ? [x.who || x.app, (x.n > 1 ? T.messages(x.n) + ' · ' : '') + x.text]
      : x.kind === 'agent' ? [T.agent, x.who]
        : x.kind === 'timer' ? [x.who, x.text === 'alarm' ? T.alarm : x.text === 'wait' ? T.waited : T.timer]
          : x.n > 1 ? [T.downloads(x.n), x.text] : [x.who, T.download];

export function RecapCard({ r, pet, close, hold }: { r: Recap; pet: React.ReactNode; close: () => void; hold: (on: boolean) => void }) {
  const mins = Math.max(1, Math.round((r.until - r.since) / 60000));
  const open = (conv: string) => { invoke('call_open', { conv }).catch(() => {}); close(); };
  return (
    <motion.div className="msg recap" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.18, delay: 0.05 }} onMouseEnter={() => hold(true)} onMouseLeave={() => hold(false)} onClick={e => e.stopPropagation()} role="status">
      <div className="mhead">
        <div className="who"><b>{T.title}</b><small>{T.span(clock(r.since), clock(r.until), mins)}</small></div>
        <span className="sp" />
        {pet}
        <button className="ib" onClick={close} title={T.close + ' · Esc'} aria-label={T.close}><Ic n="x" sw={2} /></button>
      </div>
      <ul className="rcl">
        {r.things.map((x, i) => {
          const [a, b] = line(x);
          const inside = <><Ic n={ICON[x.kind]} sw={2} size={14} /><b>{a}</b><span>{b}</span><time>{clock(x.at)}</time></>;
          return (
            <li key={i} className={x.kind}>
              {x.conv ? <button onClick={() => open(x.conv!)} title={T.open}>{inside}</button> : <div>{inside}</div>}
            </li>
          );
        })}
      </ul>
      {r.more > 0 && <small className="rcm">{T.more(r.more)}</small>}
    </motion.div>
  );
}
