import { useEffect, useLayoutEffect, useRef, type RefObject } from 'react';

// The selection is one stone that slides through the list. It leaves as a drop does: its far edge
// runs ahead, it is long for a moment, then the rest catches up. Moving it is a single transform
// handed to the compositor, so it stays smooth while the list behind it is being filled.

type Box = { x: number; y: number; w: number; h: number };

function boxOf(el: Element, host: HTMLElement): Box {
  const a = el.getBoundingClientRect(), b = host.getBoundingClientRect();
  return { x: a.left - b.left - host.clientLeft + host.scrollLeft, y: a.top - b.top - host.clientTop + host.scrollTop, w: a.width, h: a.height };
}
const at = (b: Box, t: Box) => `translate(${b.x.toFixed(2)}px,${b.y.toFixed(2)}px) scale(${(b.w / t.w).toFixed(4)},${(b.h / t.h).toFixed(4)})`;

/** The box halfway: from where the near edge still is to almost where the far edge will be. */
export function between(from: Box, to: Box): Box {
  const span = (a: number, al: number, b: number, bl: number): [number, number] => {
    const d = b - a;
    if (Math.abs(d) < 1) return [a + d * 0.6, al + (bl - al) * 0.6];
    const long = Math.max(al, bl) + Math.min(Math.abs(d) * 0.5, Math.max(al, bl) * 0.9);
    const lead = d > 0 ? b + bl - d * 0.1 : b - d * 0.1;
    return [d > 0 ? lead - long : lead, long];
  };
  const [x, w] = span(from.x, from.w, to.x, to.w), [y, h] = span(from.y, from.h, to.y, to.h);
  return { x, y, w, h };
}

/**
 * Draws the highlight of `host`'s selected item (whatever `find` returns) and lets it glide when the
 * selection changes. `host` must be positioned; items must sit above the highlight (z-index).
 */
export function LiquidSelect({ host, find, dep, still = false }: { host: RefObject<HTMLElement | null>; find: () => HTMLElement | null; dep: unknown; still?: boolean }) {
  const stone = useRef<HTMLElement>(null);
  const last = useRef<Box | null>(null);
  const run = useRef<Animation | null>(null);
  // when the pointer last moved over the list: a selection that follows the pointer sits under it at once
  const moved = useRef(0);
  useEffect(() => {
    const h = host.current;
    if (!h) return;
    const m = () => { moved.current = performance.now(); };
    h.addEventListener('pointermove', m, { passive: true });
    return () => h.removeEventListener('pointermove', m);
  }, []);

  const put = (b: Box | null) => {
    const s = stone.current;
    last.current = b && b.w > 0 && b.h > 0 ? b : null;
    if (!s) return;
    s.style.visibility = last.current ? 'visible' : 'hidden';
    if (!last.current) return;
    s.style.width = b!.w + 'px'; s.style.height = b!.h + 'px';
    s.style.transform = `translate(${b!.x}px,${b!.y}px)`;
  };

  useLayoutEffect(() => {
    const h = host.current, s = stone.current, el = find();
    if (!h || !s) return;
    // where it is seen right now, in the middle of a move as well
    const from = last.current && run.current?.playState === 'running' ? boxOf(s, h) : last.current;
    run.current?.cancel();
    put(el ? boxOf(el, h) : null);
    const to = last.current;
    // The glide is for the keyboard. Following the pointer it is no help: the eye is on the pointer already, and a fast sweep
    // across the list cut each glide short and started another from wherever the last one was, so the stone trailed behind.
    const byPointer = performance.now() - moved.current < 120;
    if (!from || !to || still || byPointer || (Math.abs(from.x - to.x) < 1 && Math.abs(from.y - to.y) < 1)) return;
    run.current = s.animate(
      [{ transform: at(from, to), easing: 'cubic-bezier(.3,0,.6,1)' }, { transform: at(between(from, to), to), offset: 0.36, easing: 'cubic-bezier(.2,.7,.2,1)' }, { transform: at(to, to) }],
      { duration: 250 },
    );
  }, [dep]);

  // keep it in place when the window or the list's content changes size
  useEffect(() => {
    const h = host.current;
    if (!h) return;
    const ro = new ResizeObserver(() => { const el = find(); if (el) { run.current?.cancel(); put(boxOf(el, h)); } });
    ro.observe(h);
    return () => ro.disconnect();
  }, []);

  return <i ref={stone} className="liquidsel" aria-hidden="true" />;
}
