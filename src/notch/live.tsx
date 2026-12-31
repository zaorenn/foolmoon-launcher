// What goes on right now and has to be seen at a glance, as a small sign in the resting notch: the screen is being
// recorded, or the mouse is on the PC beside this one.

import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on, lang, meet, type PhoneState } from '../ui/bridge';
import { useNow, type useMeet } from '../ui/meet';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/notch/live';

const T = i18n.T[lang()];

/** When the recording that runs now began. */
export function useFilm(): number | null {
  const [since, set] = useState<number | null>(null);
  useEffect(() => { const un = on<boolean>('film', go => set(go ? Date.now() : null)); return () => { un.then(f => f()); }; }, []);
  return since;
}

/** The last minutes of the screen are held ready. */
export function useReplay(): boolean {
  const [held, set] = useState(false);
  useEffect(() => {
    invoke<boolean>('replay_on').then(v => set(v === true), () => {});
    const un = on<boolean>('replay', set); return () => { un.then(f => f()); };
  }, []);
  return held;
}
export const ReplayChip = () => <button className="tmr rpl" title={T.replay} aria-label={T.replay} onClick={e => { e.stopPropagation(); invoke('snap_start', { cmd: 'snap:last' }).catch(() => {}); }}><i />{T.mins}</button>;

const clock = (ms: number) => { const s = Math.max(0, Math.floor(ms / 1000)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };

export function FilmChip({ since }: { since: number }) {
  const [now, set] = useState(Date.now);
  useEffect(() => { const t = setInterval(() => set(Date.now()), 1000); return () => clearInterval(t); }, []);
  return <button className="tmr filmc" title={T.stop} aria-label={T.stop} onClick={e => { e.stopPropagation(); invoke('snap_start', { cmd: 'snap:film' }).catch(() => {}); }}><i />{clock(now - since)}</button>;
}

/** Sound is being recorded (a press ends it), or what was recorded is being written down. */
export function MeetChip({ m }: { m: ReturnType<typeof useMeet> }) {
  if (m.failed) return <span className="tmr bsc no" role="alert" title={m.failed}><Ic n="mic" sw={2} size={12} />{T.meetFailed}</span>;
  if (m.since != null) return <button className="tmr filmc" title={T.meetStop} aria-label={T.meetStop} onClick={e => { e.stopPropagation(); meet.toggle().catch(() => {}); }}><i /><Ic n="mic" sw={2} size={12} /><Since at={m.since} /></button>;
  return m.work && <span className="tmr" role="status" title={T.meetWork}><Ic n="mic" sw={2} size={12} />{T.pct(Math.round(m.work[1] * 100))}</span>;
}
const Since = ({ at }: { at: number }) => <>{clock(useNow() - at)}</>;

/** The PC the pointer is on, or for a few seconds why it did not get in. */
export function useBeside(phone: PhoneState): NonNullable<PhoneState['beside']> | null {
  const b = phone.beside ?? null;
  const left = b && b.state !== 'there' ? 6000 - (Date.now() - (b.at ?? 0)) : 0;
  const [, again] = useState(0);
  useEffect(() => { if (left > 0) { const t = setTimeout(() => again(n => n + 1), left + 30); return () => clearTimeout(t); } }, [b, left > 0]); // eslint-disable-line react-hooks/exhaustive-deps
  return b && (b.state === 'there' || left > 0) ? b : null;
}

export function BesideChip({ b }: { b: NonNullable<PhoneState['beside']> }) {
  const no = b.state !== 'there';
  return <span className={'tmr bsc' + (no ? ' no' : '')} data-side={b.side} title={no ? T.why[b.state as 'off' | 'lost'](b.name) : T.back} role="status"><Ic n={no ? 'lock' : 'screen'} sw={2} size={12} /><span className="dlt">{no ? T.short[b.state as 'off' | 'lost'](b.name) : b.name}</span></span>;
}
