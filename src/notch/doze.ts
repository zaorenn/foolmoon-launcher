// While nothing goes on in the notch its page can go (src-tauri/src/doze.rs): when it has stepped aside there is nothing to see, and
// when it is seen its picture stands there meanwhile (face.ts). It says so itself when it is asked, with the little it wants to know
// again when it comes back.
import { useEffect, useRef, type RefObject } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { nextLook } from '../ui/daynight';
import { clockAhead, drawnNow, layDigits, watchStill } from './face';

export type Kept = { later?: string; hogs?: number[]; flows?: string[]; got?: number; panel?: string };
/** What the page before this one left. */
export const kept: Kept = (window as unknown as { __kept?: Kept }).__kept ?? {};

/** A notch that is seen: its row, what its clock says (null: there is none), how long its picture is right at most (minutes), what may
 *  be in front for it to be seen, and whether it hangs at the bottom. */
export type Seen = { row: RefObject<HTMLElement | null>; say: ((d: Date) => string) | null; most: number; back: string[]; low: boolean };

/** `still`: the notch does not show and nothing goes on in it. `back`: what has to be in front for it to be there again. `seen`: it
 *  shows, closed, and nothing goes on in it. */
export function useDoze(still: boolean, back: string[], keep: () => Kept, seen: Seen | null) {
  const since = useRef(0), say = useRef(() => {}), face = useRef((_: number) => {}), watch = useRef<ReturnType<typeof watchStill> | null>(null);
  const shown = !!seen;
  useEffect(() => { since.current = still ? Date.now() : 0; }, [still]);
  useEffect(() => {
    if (!shown || !seen.row.current) return;
    const w = (watch.current = watchStill(seen.row.current));
    return () => { w.end(); watch.current = null; };
  }, [shown]);
  say.current = () => { invoke('notch_rest', { back, until: nextLook(new Date()), kept: keep() }).catch(() => {}); };
  face.current = async secs => {
    const w = watch.current;
    if (!seen || !w || Date.now() - w.since() < secs * 1000) return;
    const now = new Date(), clock = clockAhead(now, seen.say ?? (() => ''), seen.most), until = Math.min(clock.secs, nextLook(now) ?? Infinity);
    const el = seen.say ? (seen.row.current?.querySelector<HTMLElement>('.pill .clock') ?? null) : null, text = el?.lastChild?.textContent ?? '';
    // soon over, or the page has not looked at the time since another hour's words or another day began
    if (until < 60 || (seen.say && (!el || text.replace(/\d/g, '0') !== seen.say(now).replace(/\d/g, '0'))) || now.getHours() + now.getMinutes() === 0) return;
    if (!(await invoke<boolean>('notch_face', { back: seen.back, until, kept: keep(), clock: { from: clock.from, minutes: clock.minutes, shown: text.replace(/\D/g, '') } }).catch(() => false))) return;
    const d = layDigits(el, seen.low ? 20 : innerHeight / 2);
    await drawnNow();
    if (!(await invoke<boolean>('notch_sheet', { slots: d.slots }).catch(() => false))) d.undo();
  };
  useEffect(() => {
    const un = on<number>('notch-rest', secs => { if (since.current && Date.now() - since.current >= secs * 1000) say.current(); else face.current(secs); });
    return () => { un.then(f => f()); };
  }, []);
}
