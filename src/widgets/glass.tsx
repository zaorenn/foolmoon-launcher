import { useRef, useSyncExternalStore, type CSSProperties } from 'react';
import { useGlass } from '../ui/glass';
import { ownGlass } from '../ui/look';
import { cssVars, type Resolved } from '../ui/material';
import type { Back } from './view';

/** The glass as it is set now, worked out once for every widget and again only when the look changes. */
let now: { x: Resolved; vars: CSSProperties } | null = null, key = '';
const heard = new Set<() => void>();
let eye: MutationObserver | null = null;
const read = () => {
  const x = ownGlass(), k = JSON.stringify([x.glass, x.tokens]);
  if (!now || k !== key) { key = k; now = { x, vars: cssVars(x) as CSSProperties }; }
  return now;
};
export const useOwnGlass = () => useSyncExternalStore(fn => {
  heard.add(fn);
  // a change of the look is written on the page itself (look.ts, paint)
  if (!eye) (eye = new MutationObserver(() => { const was = now; if (read() !== was) heard.forEach(f => f()); })).observe(document.documentElement, { attributes: true, attributeFilter: ['style', 'data-mat'] });
  return () => { heard.delete(fn); if (!heard.size) { eye?.disconnect(); eye = null; } };
}, read);

/**
 * A widget's card in liquid glass. A window cannot see the desktop behind itself, so the desktop's picture lies
 * under the pane, exactly where it is on the screen, and the pane blurs and bends that.
 */
export function Pane({ back, z }: { back?: Back; z: number }) {
  const ref = useRef<HTMLSpanElement>(null), { x } = useOwnGlass();
  useGlass(ref, { glass: x.glass, bezel: 20 });
  return <>
    <span className="wg-wall" style={back?.src ? { backgroundImage: `url("${back.src}")`, backgroundSize: `${back.w / z}px ${back.h / z}px`, backgroundPosition: `${-back.x / z}px ${-back.y / z}px` } : undefined} />
    <span ref={ref} className="lq wg-pane" />
  </>;
}
