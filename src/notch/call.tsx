// MoonCall in the notch: who is calling, answered or declined from here, and the time of the call
// that goes on while its window is out of sight.
import { useEffect, useState } from 'react';
import { motion } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { ask, type CallNow, Face, type Ring, type Snap, span, T } from '../call/parts';
import './call.css';

export type Calls = { ring: Ring | null; call: CallNow | null };

/** What the engine says about calls; nothing is asked while MoonCall is off. */
export function useCalls(): Calls {
  const [c, set] = useState<Calls>({ ring: null, call: null });
  useEffect(() => {
    invoke<Snap | null>('call_state').then(s => { if (s?.call || s?.ringing) set({ ring: s.ringing ?? null, call: s.call ?? null }); }, () => {});
    const un = on<{ t: string; call?: CallNow | null; ringing?: Ring | null }>('call', e => { if (e.t === 'call') set({ ring: e.ringing ?? null, call: e.call ?? null }); });
    return () => { un.then(f => f()); };
  }, []);
  return c;
}

export function RingCard({ r, pet }: { r: Ring; pet: React.ReactNode }) {
  const answer = (yes: boolean) => { ask({ do: 'answer', yes }).then(() => { if (yes) return invoke('call_open', { conv: r.conv }); }).catch(() => {}); };
  return (
    <motion.div className="msg ringc" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.18, delay: 0.05 }} onClick={e => e.stopPropagation()} role="alert">
      <Face who={r.from} hue={r.hue ?? 0} on size={40} talk />
      <div className="who"><b>{r.name}</b><small>{r.room ? `${T.ringsYou} · ${r.room}` : T.ringsYou}</small></div>
      <span className="sp" />{pet}
      <button className="rcb no" onClick={() => answer(false)} title={T.decline} aria-label={T.decline}><Ic n="hang" size={17} /></button>
      <button className="rcb yes" onClick={() => answer(true)} title={T.answer} aria-label={T.answer}><Ic n="phone" size={16} /></button>
    </motion.div>
  );
}

/** The call that goes on: its time, and the way back to its window. */
export function CallChip({ c, now }: { c: CallNow; now: number }) {
  return (
    <button className="tmr callc" onClick={e => { e.stopPropagation(); invoke('call_open', { conv: c.conv }).catch(() => {}); }} title={T.showCall} aria-label={T.showCall}>
      <Ic n="phone" sw={2} size={12} />{c.since ? span(Math.max(0, (now - c.since) / 1000)) : T.calling}
    </button>
  );
}
