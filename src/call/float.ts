// The call while one looks at another conversation: a small picture over it, that is dragged by its head and made larger from
// its corner. Where it was left is kept, counted from the right and the bottom, so it stays in sight in a smaller window.
import { useRef, useState } from 'react';

export type At = { r: number; b: number; w: number };
export const FIRST_AT: At = { r: 10, b: 1e5, w: 320 };
export const TALL = 0.68, NARROW = 240, WIDE = 720, HEAD = 60;
/** Within a window of `w` by `h`, all of it in sight and under its head. */
export function within(a: At, w: number, h: number): At {
  const n = Math.round(Math.max(NARROW, Math.min(a.w, WIDE, w - 16, (h - HEAD - 8) / TALL)));
  return { w: n, r: Math.round(Math.max(8, Math.min(a.r, w - n - 8))), b: Math.round(Math.max(8, Math.min(a.b, h - n * TALL - HEAD))) };
}
export function readAt(raw: string | null): At {
  try { const v = JSON.parse(raw ?? '') as At; if ([v.r, v.b, v.w].every(Number.isFinite)) return { r: v.r, b: v.b, w: v.w }; } catch { /* where it is at first */ }
  return FIRST_AT;
}

const KEY = 'call.mini';
export function useFloat() {
  const [at, set] = useState(() => readAt(localStorage.getItem(KEY)));
  const box = useRef<HTMLElement>(null);
  const styleOf = (a: At) => ({ right: `${a.r}px`, bottom: `${a.b}px`, width: `${a.w}px`, height: `${Math.round(a.w * TALL)}px` });
  const room = () => { const p = box.current!.offsetParent!; return [p.clientWidth, p.clientHeight] as const; };
  const keep = (a: At) => { set(a); localStorage.setItem(KEY, JSON.stringify(a)); };
  /** `size`: from the corner; else the whole of it is moved. While it is held only its style changes. */
  const hold = (size: boolean) => (e: React.PointerEvent<HTMLElement>) => {
    if (e.button || (!size && (e.target as HTMLElement).closest('button'))) return;
    e.preventDefault();
    const el = e.currentTarget, from = [e.clientX, e.clientY], was = within(at, ...room());
    let a = was;
    el.setPointerCapture(e.pointerId);
    const move = (m: PointerEvent) => { const x = m.clientX - from[0], y = m.clientY - from[1]; a = within(size ? { ...was, w: was.w - x } : { ...was, r: was.r - x, b: was.b - y }, ...room()); Object.assign(box.current!.style, styleOf(a)); };
    const up = () => { el.removeEventListener('pointermove', move); el.removeEventListener('lostpointercapture', up); keep(a); };
    el.addEventListener('pointermove', move);
    el.addEventListener('lostpointercapture', up);
  };
  const key = (e: React.KeyboardEvent) => {
    const d = { ArrowLeft: 24, ArrowUp: 24, ArrowRight: -24, ArrowDown: -24 }[e.key];
    if (d) { e.preventDefault(); keep(within({ ...at, w: at.w + d }, ...room())); }
  };
  return { box, style: styleOf(at), move: hold(false), size: hold(true), key, settle: () => { if (box.current?.offsetParent) set(a => within(a, ...room())); } };
}
