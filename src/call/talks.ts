// Who speaks right now lights up wherever they stand in the window: their tile, the voice room, the list, one's own name. It
// changes many times a second, so it is only a mark on what is there already; nothing is drawn anew for it.
import { useEffect, useRef } from 'react';
import type { Call } from './rtc';

/** `told` hears it as well (the call's island beside the notch), also while this window is put away. */
export function useTalks(call: Call | null, told: (who: string[]) => void) {
  const tell = useRef(told);
  tell.current = told;
  useEffect(() => {
    if (!call) return;
    let any = false, was = '';
    const all = () => document.querySelectorAll<HTMLElement>('[data-talk]');
    const off = () => all().forEach(e => e.removeAttribute('data-talks'));
    const id = setInterval(() => {
      const who = new Set([...call.peers.values()].filter(p => p.loud() > 0.012).map(p => p.id));
      if (call.talks()) who.add(call.me);
      const l = [...who].sort(), k = l.join(' ');
      if (k !== was) { was = k; tell.current(l); }
      if (document.hidden || (!who.size && !any)) return;
      any = who.size > 0;
      all().forEach(e => { const on = who.has(e.dataset.talk!); if (on !== e.hasAttribute('data-talks')) e.toggleAttribute('data-talks', on); });
    }, 90);
    return () => { clearInterval(id); off(); };
  }, [call]);
}
