// The call that goes on, on an island of its own beside the notch: with whom, for how long, who speaks right now, and the
// switches for it. The call itself lives in MoonCall's window, which says how it stands and does what is pressed here.
import { useEffect, useState } from 'react';
import { motion } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { emit, on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { ask, type CallNow, type Desk, Face, span, T } from '../call/parts';
import './callisle.css';

/** What MoonCall's window says of its microphone and its people; null until it has said something. */
export function useDesk(live: boolean): Desk | null {
  const [desk, set] = useState<Desk | null>(null);
  useEffect(() => {
    if (!live) { set(null); return; }
    const un = on<Desk | null>('call-desk', set);
    un.then(() => emit('call-desk-ask')).catch(() => {});
    return () => { un.then(f => f()); };
  }, [live]);
  return desk;
}
/** Those who speak right now. */
function useSpeaks(): string[] {
  const [who, set] = useState<string[]>([]);
  useEffect(() => { const un = on<string[]>('call-talks', set); return () => { un.then(f => f()); }; }, []);
  return who;
}

/** Microphone, sound, and the way out of the call. */
export function CallKeys({ d }: { d: Desk | null }) {
  const go = (what: string) => (e: React.MouseEvent) => { e.stopPropagation(); emit('call-act', what).catch(() => {}); };
  const mic = d ? (d.mic ? T.micOff : T.micOn) : T.micOff, deaf = d?.deaf ? T.deafOff : T.deafOn;
  return (
    <span className="ckeys" role="group" aria-label={T.inCall}>
      <button className={d && !d.mic ? 'off' : ''} disabled={!d} aria-pressed={!!d?.mic} title={mic} aria-label={mic} onClick={go('mic')}><Ic n={d && !d.mic ? 'micoff' : 'mic'} sw={2} size={14} /></button>
      <button className={d?.deaf ? 'off' : ''} disabled={!d} aria-pressed={!d?.deaf} title={deaf} aria-label={deaf} onClick={go('deaf')}><Ic n={d?.deaf ? 'phonesoff' : 'phones'} sw={2} size={14} /></button>
      <button className="end" title={T.leave} aria-label={T.leave} onClick={e => { e.stopPropagation(); ask({ do: 'leave' }).catch(() => {}); }}><Ic n="hang" sw={2} size={14} /></button>
    </span>
  );
}
const show = (c: CallNow) => (e: React.MouseEvent) => { e.stopPropagation(); invoke('call_open', { conv: c.conv }).catch(() => {}); };
/** The people in it (two at most), lit while they speak, and the time. */
function Who({ c, d, size }: { c: CallNow; d: Desk | null; size: number }) {
  const [now, tick] = useState(Date.now);
  useEffect(() => { const id = setInterval(() => tick(Date.now()), 1000); return () => clearInterval(id); }, []);
  const says = useSpeaks(), one = d?.who.find(w => says.includes(w.id));
  // whoever speaks is among the faces that are seen
  const l = [...(d?.who ?? [])].sort((a, b) => +says.includes(b.id) - +says.includes(a.id)).slice(0, 2);
  return (
    <button className={'cwho' + (d && says.includes(d.me) ? ' me' : '')} onClick={show(c)} title={[d?.name, one && T.speaks(one.name), T.showCall].filter(Boolean).join(' · ')} aria-label={T.showCall}>
      {l.length ? <span className="cf">{l.map(w => <span key={w.id} className={says.includes(w.id) ? 'says' : ''}><Face who={w.id} hue={w.hue} on size={size} /></span>)}</span> : <Ic n="phone" sw={2} size={13} />}
      <time>{c.since ? span(Math.max(0, (now - c.since) / 1000)) : T.calling}</time>
    </button>
  );
}
export function CallIsle({ c, d, box, radius }: { c: CallNow; d: Desk | null; box: React.Ref<HTMLDivElement>; radius: number }) {
  return (
    <motion.div ref={box} className="side-pager isle" role="group" aria-label={T.inCall} style={{ borderRadius: radius }} onClick={e => e.stopPropagation()} initial={{ opacity: 0, x: 10, scale: 0.94 }} animate={{ opacity: 1, x: 0, scale: 1 }} transition={{ type: 'spring', stiffness: 480, damping: 36 }}>
      <Who c={c} d={d} size={20} /><CallKeys d={d} />
    </motion.div>
  );
}
/** The same in the friends' part of the notch, with the name written out. */
export function CallRow({ c, d }: { c: CallNow; d: Desk | null }) {
  return <div className="callrow"><Who c={c} d={d} size={26} /><b>{d?.name}</b><CallKeys d={d} /></div>;
}
