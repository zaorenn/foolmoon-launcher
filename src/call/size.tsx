// The parts of MoonCall's window can be made as wide or tall as one likes: the edge between two of them is dragged, or moved
// with the arrow keys; a double click puts it back. While it is dragged only a number in the page's style changes, nothing is
// drawn anew.
import { useState } from 'react';
import { T } from './parts';
import { ENDS, FIRST, fit, readSizes, type Sizes } from './sizes';

const KEY = 'call.sizes';

export const styleOf = (s: Sizes) => ({ '--w-list': s.list + 'px', '--w-people': s.people + 'px', '--w-chat': s.chat + 'px', ...(s.stage ? { '--h-stage': s.stage + 'px' } : {}) }) as React.CSSProperties;

export function useSizes() {
  const [sizes, set] = useState(() => readSizes(localStorage.getItem(KEY)));
  const keep = (s: Sizes) => { set(s); localStorage.setItem(KEY, JSON.stringify(s)); };
  return { sizes, size: (k: keyof Sizes, n: number) => keep({ ...sizes, [k]: n }), reset: () => keep(FIRST) };
}

/** The edge beside a part. `after`: the part it sizes comes after it, so it grows the other way. */
export function Grip({ k, label, value, onSize, after = false }: { k: keyof Sizes; label: string; value: number; onSize: (k: keyof Sizes, n: number) => void; after?: boolean }) {
  // (the chat's edge stands before what is above the chat, too)
  const next = (e: HTMLElement) => (k === 'chat' ? e.parentElement!.querySelector(':scope>.under') : e.nextElementSibling);
  const tall = k === 'stage', way = after ? -1 : 1, name = (tall ? '--h-' : '--w-') + k;
  const part = (e: HTMLElement) => { const p = (after ? next(e) : e.previousElementSibling)!.getBoundingClientRect(); return tall ? p.height : p.width; };
  /** With the list at the right everything stands the other way round. */
  const turned = (e: HTMLElement) => (!tall && getComputedStyle(e.parentElement!).flexDirection === 'row-reverse' ? -1 : 1);
  const down = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button) return;
    e.preventDefault();
    const el = e.currentTarget, cw = el.closest<HTMLElement>('.cw')!, dir = way * turned(el), was = part(el), from = tall ? e.clientY : e.clientX;
    let n = 0;
    el.setPointerCapture(e.pointerId);
    cw.classList.add('sizing');
    const move = (m: PointerEvent) => { n = fit(k, was + dir * ((tall ? m.clientY : m.clientX) - from)); cw.style.setProperty(name, n + 'px'); };
    const up = () => {
      el.removeEventListener('pointermove', move);
      el.removeEventListener('lostpointercapture', up);
      cw.classList.remove('sizing');
      // what it came to, not what was asked for: the window may have had no room for more
      if (n) onSize(k, fit(k, part(el)));
    };
    el.addEventListener('pointermove', move);
    el.addEventListener('lostpointercapture', up);
  };
  const key = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const d = { [tall ? 'ArrowUp' : 'ArrowLeft']: -1, [tall ? 'ArrowDown' : 'ArrowRight']: 1 }[e.key];
    if (e.key === 'Home') { e.preventDefault(); onSize(k, FIRST[k]); }
    if (!d) return;
    e.preventDefault();
    onSize(k, fit(k, part(e.currentTarget) + d * way * turned(e.currentTarget) * (e.shiftKey ? 48 : 16)));
  };
  return <div className={'grip' + (tall ? ' flat' : '')} role="separator" tabIndex={0} aria-orientation={tall ? 'horizontal' : 'vertical'} aria-label={label} aria-valuemin={ENDS[k][0]} aria-valuemax={ENDS[k][1]} aria-valuenow={value || ENDS[k][0]} title={T.zGrip} onPointerDown={down} onDoubleClick={() => onSize(k, FIRST[k])} onKeyDown={key} />;
}
