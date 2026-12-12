import { useEffect, useId, useLayoutEffect, useRef, type RefObject } from 'react';

// The notch's liquid, for lists: the selection highlight flows from one item to the next. The old
// highlight drains away while the new one stretches towards its place, and a goo filter (blur plus
// an alpha threshold) joins the two into one moving drop.

const ease = (k: number) => 1 - (1 - k) ** 3;
type Box = { x: number; y: number; w: number; h: number };

function boxOf(el: HTMLElement, host: HTMLElement): Box {
  const a = el.getBoundingClientRect(), b = host.getBoundingClientRect();
  return { x: a.left - b.left + host.scrollLeft, y: a.top - b.top + host.scrollTop, w: a.width, h: a.height };
}

/**
 * Draws the highlight of `host`'s selected item (whatever `find` returns) and lets it flow when the
 * selection changes. `host` must be positioned; items must sit above the highlight (z-index).
 */
export function LiquidSelect({ host, find, dep, opacity = 0.09, radius = 8, still = false }: { host: RefObject<HTMLElement | null>; find: () => HTMLElement | null; dep: unknown; opacity?: number; radius?: number; still?: boolean }) {
  const id = useId().replace(/:/g, '');
  const svg = useRef<SVGSVGElement>(null);
  const move = useRef<SVGRectElement>(null);
  const stay = useRef<SVGRectElement>(null);
  const last = useRef<Box | null>(null);

  const put = (r: SVGRectElement | null, b: Box | null) => {
    if (!r) return;
    if (!b || b.w <= 0 || b.h <= 0) { r.setAttribute('width', '0'); return; }
    r.setAttribute('x', b.x.toFixed(1)); r.setAttribute('y', b.y.toFixed(1));
    r.setAttribute('width', b.w.toFixed(1)); r.setAttribute('height', b.h.toFixed(1));
    r.setAttribute('rx', Math.min(radius, b.h / 2).toFixed(1));
  };

  useLayoutEffect(() => {
    const h = host.current, el = find();
    if (svg.current && h) { svg.current.style.height = h.scrollHeight + 'px'; svg.current.style.width = h.scrollWidth + 'px'; }
    if (!h || !el) { put(move.current, null); put(stay.current, null); last.current = null; return; }
    const to = boxOf(el, h), from = last.current;
    last.current = to;
    if (!from || still || (from.x === to.x && from.y === to.y)) { put(move.current, to); put(stay.current, null); return; }
    const t0 = performance.now(), ms = 260, dy = to.y - from.y, dx = to.x - from.x;
    // a move along a row (a grid, tabs) stretches sideways the way a move down a list stretches down
    const across = Math.abs(dx) > Math.abs(dy);
    let raf = 0;
    const tick = (now: number) => {
      const k = Math.min(1, (now - t0) / ms), e = ease(k);
      // the moving part leads with a stretch, the old part drains towards it and is gone by 70%
      const pull = Math.sin(Math.PI * Math.min(1, k * 1.15)) * 0.32;
      const sy = across ? 0 : Math.abs(dy) * pull, sx = across ? Math.abs(dx) * pull : 0;
      const y = from.y + dy * e, x = from.x + dx * e;
      put(move.current, { x: dx > 0 ? x - sx : x, y: dy > 0 ? y - sy : y, w: from.w + (to.w - from.w) * e + sx, h: from.h + (to.h - from.h) * e + sy });
      const d = Math.min(1, k / 0.7), shrink = ease(d);
      put(stay.current, d >= 1 ? null : across
        ? { x: from.x + (dx > 0 ? from.w * shrink : 0), y: from.y + from.h * 0.12 * shrink, w: from.w * (1 - shrink), h: from.h * (1 - 0.24 * shrink) }
        : { x: from.x + from.w * 0.12 * shrink, y: from.y + (dy > 0 ? from.h * shrink : 0), w: from.w * (1 - 0.24 * shrink), h: from.h * (1 - shrink) });
      if (k < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [dep]);

  // keep it in place when the window or the list's content changes size
  useEffect(() => {
    const h = host.current;
    if (!h) return;
    const ro = new ResizeObserver(() => { const el = find(); if (el) { last.current = boxOf(el, h); put(move.current, last.current); } });
    ro.observe(h);
    return () => ro.disconnect();
  }, []);

  return (
    <svg ref={svg} className="liquidsel" aria-hidden="true" style={{ position: 'absolute', left: 0, top: 0, pointerEvents: 'none', overflow: 'visible', zIndex: 0 }}>
      <defs><filter id={id} x="-15%" y="-40%" width="130%" height="180%"><feGaussianBlur stdDeviation="3" /><feColorMatrix values="1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  0 0 0 16 -7" /></filter></defs>
      {/* the fade sits on the drop, not on the whole (list-tall) drawing, so only the drop's own
          small area is blended rather than a layer as long as the list */}
      <g filter={`url(#${id})`} opacity={opacity} style={{ fill: 'rgb(var(--fill, 255 255 255))' }}><rect ref={stay} width="0" /><rect ref={move} width="0" /></g>
    </svg>
  );
}
