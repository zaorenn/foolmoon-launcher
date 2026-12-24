// Short sounds that tell what happened in a call without a look at it: it is there, it is over, somebody came or went, the
// microphone is off. Made by the program (src-tauri/src/cues.rs) and played here, out of the speakers chosen for calls; where the
// browser holds sound back (nothing was clicked in this window yet) Windows plays them.
import { useEffect, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type { CallNow } from './parts';
import { devices } from './rtc';

export type Cue = 'up' | 'over' | 'missed' | 'join' | 'part' | 'micon' | 'micoff' | 'deaf' | 'hear' | 'share';
type Out = AudioContext & { setSinkId?: (id: string) => Promise<void> };

let ctx: Out | null = null, sink = '', rest = 0, wanted = true;
const files = new Map<Cue, Promise<AudioBuffer>>();
const plain = (c: Cue) => { invoke('play_cue', { cue: c }).catch(() => {}); };

export async function cue(c: Cue) {
  if (!wanted) return;
  try {
    clearTimeout(rest);
    const to = devices().out, x = ctx ??= new AudioContext() as Out;
    // (a held-back sound waits for a click: not longer than this)
    if (x.state !== 'running') await Promise.race([x.resume(), new Promise(r => setTimeout(r, 150))]);
    if (x.state !== 'running') return plain(c);
    if (to !== sink) { await x.setSinkId?.(to).catch(() => {}); sink = to; }
    let b = files.get(c);
    if (!b) { b = invoke<ArrayBuffer>('cue_file', { cue: c }).then(f => x.decodeAudioData(f)); files.set(c, b); b.catch(() => files.delete(c)); }
    const s = x.createBufferSource();
    s.buffer = await b;
    s.connect(x.destination);
    s.start();
  } catch { plain(c); }
  // an open way to the speakers costs a little all the time: closed when nothing was heard for a while
  clearTimeout(rest);
  rest = window.setTimeout(() => { const x = ctx; ctx = null; sink = ''; x?.close().catch(() => {}); }, 20_000);
}

export type Was = { id: string; since: number; peers: string[]; screens: string[] } | null;
/** What is heard when a call was like this and is now like that. */
export function told(was: Was, now: Was, left: boolean): Cue | null {
  if (!now) return was ? (was.since || left ? 'over' : 'missed') : null;
  if (!was || was.id !== now.id || !was.since) return now.since ? 'up' : null;
  if (now.peers.some(p => !was.peers.includes(p))) return 'join';
  if (was.peers.some(p => !now.peers.includes(p))) return 'part';
  return now.screens.some(p => !was.screens.includes(p)) ? 'share' : null;
}

/** Follows the call. `screens`: the friends who share theirs. Gives back what to call when this PC hangs up. */
export function useCues(c: CallNow | null | undefined, screens: string[], on: boolean, deaf: boolean) {
  const was = useRef<Was>(null), left = useRef(false), later = useRef(0);
  wanted = on;
  const key = c ? [c.id, c.since, c.peers.join(), screens.join()].join('|') : '';
  useEffect(() => {
    const now: Was = c ? { id: c.id, since: c.since, peers: [...c.peers], screens } : null, say = told(was.current, now, left.current);
    was.current = now;
    if (!now) left.current = false;
    if (!say) return;
    clearTimeout(later.current);
    // the last one goes and the call is over: one sound, not two
    if (say === 'part') later.current = window.setTimeout(() => { if (!deaf) cue('part'); }, 180);
    else if (!deaf || say === 'over' || say === 'up' || say === 'missed') cue(say);
  }, [key]);
  return () => { left.current = true; };
}
