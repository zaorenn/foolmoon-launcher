// The slingshot: the notch pulled away from its edge and let go flies off the screen, and everything
// under it can be clicked. It stays away until it is pulled back from the edge (a small grip comes
// out when the pointer rests there) or called with its shortcut.

import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { animLevel } from '../ui/anim';
import { pref } from '../ui/look';

/** How far it stretches at most, and from where letting go throws it (page pixels). */
const MAX = 128, ARM = 42;
/** The band gives less the further it is pulled. */
export const stretch = (d: number) => MAX * (1 - 1 / ((Math.max(0, d) * 0.7) / MAX + 1));
/** What takes a press for itself: pulling starts on the notch's own surface only. */
const OWN = 'button,input,textarea,select,a,label,summary,[draggable=true],[role=button],[role=slider],[contenteditable],.grab,.ruler,.mprog,.mslot,.md,.mtext,.bub,.pdet,.dtext';

type Opts = {
  /** The switch in Settings. */
  on: boolean;
  low: boolean;
  zoom: number;
  row: React.RefObject<HTMLDivElement | null>;
  pill: React.RefObject<HTMLDivElement | null>;
  cords: React.RefObject<SVGPathElement | null>;
  /** Something the user waits for (a question, dictation, a timer): it shows although thrown away. */
  needed: boolean;
  /** Told when a pull ends, so the click that follows it is not taken for one. */
  pulled: () => void;
  hover: boolean;
};

export function useFling(o: Opts) {
  const [flung, setFlung] = useState(() => o.on && pref.get('notchFlung', '') === '1');
  const [pulling, setPulling] = useState(false);
  const [grip, setGrip] = useState(false);
  const now = useRef(o);
  now.current = o;
  const at = useRef({ x: 0, y: 0, v: 0, id: 0, held: false });
  const gone = useRef(flung);
  gone.current = flung;
  const away = flung && !pulling && !o.needed;

  /** `y` is how far the notch is from its place: + away from the edge, − past it. */
  const put = (x: number, y: number) => {
    const { row, pill, cords, low } = now.current, el = row.current, p = pill.current, a = at.current;
    a.x = x; a.y = y;
    if (!el || !p) return;
    const s = low ? -1 : 1, k = Math.max(0, Math.min(1, y / MAX));
    el.style.translate = x || y ? `${x.toFixed(1)}px ${(y * s).toFixed(1)}px` : '';
    // stretched, it gets a little longer and thinner, like rubber
    el.style.scale = k ? `${(1 - 0.05 * k).toFixed(3)} ${(1 + 0.07 * k).toFixed(3)}` : '';
    const c = cords.current;
    if (!c) return;
    c.dataset.armed = y >= ARM ? '1' : '';
    if (y < 3) { c.setAttribute('d', ''); return; }
    const W = innerWidth / now.current.zoom, H = innerHeight / now.current.zoom, half = p.offsetWidth / 2, mid = W / 2, top = low ? H : 0;
    const edge = low ? H - p.offsetHeight - 6 - y : p.offsetTop + el.offsetTop + y;
    const end = low ? edge + p.offsetHeight : edge;
    const line = (dir: number) => {
      const x0 = mid + dir * (half + 16), x1 = mid + x + dir * (half - 12) * (1 - 0.05 * k);
      return `M${x0.toFixed(1)} ${top}Q${(x0 - dir * 3).toFixed(1)} ${((top + end) / 2).toFixed(1)} ${x1.toFixed(1)} ${(end + s * 2).toFixed(1)}`;
    };
    c.setAttribute('d', line(-1) + line(1));
  };
  const hiddenY = () => -((now.current.pill.current?.offsetHeight ?? 40) + 70);
  /** Drives it to `to`: a spring that swings a little on its way home, a throw on its way out. */
  const fly = (to: number, thrown: boolean, then?: () => void) => {
    const a = at.current;
    cancelAnimationFrame(a.id);
    if (animLevel() !== 'full' || document.hidden) { a.v = 0; put(0, to); then?.(); return; }
    let t0 = performance.now();
    if (thrown) a.v = -500 - a.y * 9;
    const step = (t: number) => {
      const dt = Math.min(0.032, Math.max(0, (t - t0) / 1000));
      t0 = t;
      if (thrown) {
        a.v -= 6500 * dt;
        const y = a.y + a.v * dt;
        if (y <= to) { a.v = 0; put(0, to); then?.(); return; }
        put(a.x * 0.8, y);
      } else {
        // in small steps, so that a slow frame cannot make the spring run away
        let y = a.y;
        for (let i = 0, n = Math.max(1, Math.ceil(dt / 0.004)), h = dt / n; i < n; i++) { a.v += (-420 * (y - to) - 24 * a.v) * h; y += a.v * h; }
        if (Math.abs(y - to) < 0.4 && Math.abs(a.v) < 8) { a.v = 0; put(0, to); then?.(); return; }
        put(a.x * 0.8, y);
      }
      a.id = requestAnimationFrame(step);
    };
    a.id = requestAnimationFrame(step);
  };
  const keep = (v: boolean) => { gone.current = v; setFlung(v); setGrip(false); pref.set('notchFlung', v ? '1' : ''); };
  const back = () => { if (gone.current) keep(false); };

  // where it belongs whenever that changes: out of sight, or home for something that needs seeing
  const first = useRef(true);
  useLayoutEffect(() => {
    if (at.current.held) return;
    if (away) { if (first.current || at.current.y > hiddenY() / 2) { cancelAnimationFrame(at.current.id); put(0, hiddenY()); } }
    else if (!first.current || at.current.y) fly(0, false);
    first.current = false;
  }, [away]);
  useEffect(() => { if (!o.on) back(); }, [o.on]);
  useEffect(() => () => cancelAnimationFrame(at.current.id), []);
  // a grip nobody took goes back in
  useEffect(() => {
    if (!grip || o.hover || pulling) return;
    const t = setTimeout(() => setGrip(false), 900);
    return () => clearTimeout(t);
  }, [grip, o.hover, pulling]);

  const drag = (e: React.PointerEvent, home: boolean) => {
    const el = e.currentTarget as HTMLElement, id = e.pointerId, x0 = e.clientX, y0 = e.clientY, a = at.current;
    let on = false, dy = 0;
    const from = home ? 0 : hiddenY();
    const move = (m: PointerEvent) => {
      if (m.pointerId !== id) return;
      const { low, zoom } = now.current, dx = (m.clientX - x0) / zoom;
      dy = ((m.clientY - y0) / zoom) * (low ? -1 : 1);
      if (!on) {
        if (Math.hypot(dx, dy) < 7) return;
        // sideways or towards the edge is not a pull
        if (dy < Math.abs(dx)) { stop(); return; }
        on = true;
        a.held = true;
        cancelAnimationFrame(a.id);
        a.v = 0;
        try { el.setPointerCapture(id); } catch { /* the pointer is already up */ }
        setPulling(true);
      }
      // coming back it follows the hand until it is home, then stretches like the other way
      const free = -from, y = home ? stretch(dy) : dy < free ? from + dy : stretch(dy - free);
      put(Math.sign(dx) * stretch(Math.abs(dx)) * 0.3, y);
    };
    const stop = () => {
      removeEventListener('pointermove', move); removeEventListener('pointerup', up); removeEventListener('pointercancel', up);
    };
    const up = (m: PointerEvent) => {
      if (m.pointerId !== id) return;
      stop();
      a.held = false;
      if (!on) { if (!home && m.type === 'pointerup') { back(); } return; }
      now.current.pulled();
      const cancelled = m.type === 'pointercancel';
      if (home && a.y >= ARM && !cancelled) fly(hiddenY(), true, () => { keep(true); setPulling(false); });
      else if (!home && dy > 26 && !cancelled) { keep(false); setPulling(false); fly(0, false); }
      else if (home) { setPulling(false); fly(0, false); }
      else fly(hiddenY(), true, () => setPulling(false));
    };
    addEventListener('pointermove', move); addEventListener('pointerup', up); addEventListener('pointercancel', up);
  };
  const down = (e: React.PointerEvent) => {
    if (e.button !== 0 || !now.current.on || gone.current || (e.target as HTMLElement).closest(OWN)) return;
    drag(e, true);
  };
  const gripDown = (e: React.PointerEvent) => { if (e.button !== 0) return; e.preventDefault(); drag(e, false); };
  /** The pointer rested at the edge (src-tauri/src/notch.rs). */
  const atEdge = () => { if (gone.current) setGrip(true); };
  return { flung, away, pulling, grip: grip && flung && !o.needed, down, gripDown, back, atEdge };
}
