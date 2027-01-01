// While the notch has stepped aside and nothing goes on in it, its page can go (src-tauri/src/doze.rs). It says so itself when it is
// asked, with the little it wants to know again when it comes back.
import { useEffect, useRef } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { nextLook } from '../ui/daynight';

export type Kept = { later?: string; hogs?: number[]; flows?: string[]; got?: number; panel?: string };
/** What the page before this one left. */
export const kept: Kept = (window as unknown as { __kept?: Kept }).__kept ?? {};

/** `still`: the notch does not show and nothing goes on in it. `back`: what has to be in front for it to be there again. */
export function useDoze(still: boolean, back: string[], keep: () => Kept) {
  const since = useRef(0), say = useRef(() => {});
  useEffect(() => { since.current = still ? Date.now() : 0; }, [still]);
  say.current = () => { invoke('notch_rest', { back, until: nextLook(new Date()), kept: keep() }).catch(() => {}); };
  useEffect(() => {
    const un = on<number>('notch-rest', secs => { if (since.current && Date.now() - since.current >= secs * 1000) say.current(); });
    return () => { un.then(f => f()); };
  }, []);
}
