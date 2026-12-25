import { useRef, useSyncExternalStore, type CSSProperties } from 'react';
import { useGlass } from '../ui/glass';
import { worn } from '../ui/look';
import { LIQUID, cssVars, type Resolved } from '../ui/material';
import type { Back } from './view';

/**
 * What the windows are made of now, worked out once for every widget and again only when the look changes. `on`: it is liquid glass,
 * and every widget with it. `live`: this PC draws that glass behind the page (src-tauri/src/widgets.rs), so the page draws none.
 */
type Own = { x: Resolved; vars: CSSProperties; on: boolean; live: boolean };
let now: Own | null = null, key = '';
const heard = new Set<() => void>();
let eye: MutationObserver | null = null;
const read = () => {
  const x = worn(), live = document.body.classList.contains('widgets') && document.documentElement.dataset.liquid === '1', k = JSON.stringify([x.material, x.glass, x.tokens, live]);
  if (!now || k !== key) { key = k; now = { x, vars: cssVars(x) as CSSProperties, on: LIQUID.includes(x.material), live }; }
  return now;
};
export const useOwn = () => useSyncExternalStore(fn => {
  heard.add(fn);
  // a change of the look is written on the page itself (look.ts, paint)
  if (!eye) (eye = new MutationObserver(() => { const was = now; if (read() !== was) heard.forEach(f => f()); })).observe(document.documentElement, { attributes: true, attributeFilter: ['style', 'data-mat', 'data-liquid'] });
  return () => { heard.delete(fn); if (!heard.size) { eye?.disconnect(); eye = null; } };
}, read);

/**
 * A widget's card in liquid glass where the PC does not draw it: in Settings, and on a desktop without the live glass. The desktop's
 * picture lies under the pane, exactly where it is on the screen, and the pane blurs and bends that.
 */
export function Pane({ back, z }: { back?: Back; z: number }) {
  const ref = useRef<HTMLSpanElement>(null), { x } = useOwn();
  useGlass(ref, { glass: x.glass, bezel: 20 });
  return <>
    <span className="wg-wall" style={back?.src ? { backgroundImage: `url("${back.src}")`, backgroundSize: `${back.w / z}px ${back.h / z}px`, backgroundPosition: `${-back.x / z}px ${-back.y / z}px` } : undefined} />
    <span ref={ref} className="lq wg-pane" />
  </>;
}
