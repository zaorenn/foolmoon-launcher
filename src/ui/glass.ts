import { useLayoutEffect, type RefObject } from 'react';

/**
 * Liquid glass. A pane of it is thick and its edge is round, so along the edge it bends what lies
 * behind: light that comes in there is turned inwards, and the rows under a menu curve and gather
 * towards its rim. That is worked out once for the pane's size, as a picture whose red and green say
 * how far each point looks aside, and the web view's compositor bends the backdrop by it. Nothing
 * runs while the pane is on screen.
 */

const N = 1.5; // glass

/** How far a ray is turned aside at `x` of the way from the rim (0) to where the pane is flat (1). */
export function bend(x: number): number {
  if (x >= 1) return 0;
  // the height of the edge is a rounded square's: steep at the rim, flat where it meets the face
  const u = 1 - x, h = (1 - u ** 4) ** 0.25 || 1e-3;
  const slope = Math.min(6, u ** 3 / h ** 3);
  const into = Math.atan(slope), out = Math.asin(Math.sin(into) / N);
  return Math.tan(into - out) * (0.35 + h);
}
const PEAK = Math.max(...Array.from({ length: 64 }, (_, i) => bend((i + 0.5) / 64)));

/** Distance from the rim of a rounded box, and which way the rim is, at a point inside it. */
export function rim(x: number, y: number, w: number, h: number, r: number): [number, number, number] {
  const cx = x - w / 2, cy = y - h / 2, qx = Math.abs(cx) - (w / 2 - r), qy = Math.abs(cy) - (h / 2 - r);
  const sx = Math.sign(cx) || 1, sy = Math.sign(cy) || 1;
  if (qx > 0 && qy > 0) { const l = Math.hypot(qx, qy); return [r - l, (sx * qx) / (l || 1), (sy * qy) / (l || 1)]; }
  return qx > qy ? [r - qx, sx, 0] : [r - qy, 0, sy];
}

/** The map as RGBA: 128 is "look straight ahead", further from it "look that far aside". */
export function lensMap(w: number, h: number, r: number, bezel: number): Uint8ClampedArray {
  const px = new Uint8ClampedArray(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const [d, nx, ny] = rim(x + 0.5, y + 0.5, w, h, r), i = (y * w + x) * 4;
      const k = d >= bezel || d < 0 ? 0 : bend(d / bezel) / PEAK;
      px[i] = 128 - nx * k * 127; px[i + 1] = 128 - ny * k * 127; px[i + 2] = 128; px[i + 3] = 255;
    }
  }
  return px;
}

const NS = 'http://www.w3.org/2000/svg';
let count = 0;
const maps = new Map<string, string>();

function mapUrl(w: number, h: number, r: number, bezel: number): string {
  const key = [w, h, r, bezel].join();
  let url = maps.get(key);
  if (!url) {
    const c = document.createElement('canvas');
    c.width = w; c.height = h;
    const g = c.getContext('2d');
    if (!g) return '';
    const d = g.createImageData(w, h);
    d.data.set(lensMap(w, h, r, bezel));
    g.putImageData(d, 0, 0);
    url = c.toDataURL();
    maps.set(key, url);
    if (maps.size > 12) maps.delete(maps.keys().next().value!);
  }
  return url;
}

/**
 * Turns the element into a pane of glass: what is behind it is blurred a little, made a little more
 * vivid and bent at the edge. `on` is false where things should not move or the web view cannot do it;
 * the pane then keeps the plain blur its style sheet gives it.
 */
export function useGlass(ref: RefObject<HTMLElement | null>, { blur = 7, bezel = 22, strength = 34, on = true }: { blur?: number; bezel?: number; strength?: number; on?: boolean } = {}) {
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || !on || !CSS.supports('backdrop-filter', 'url(#a)') || matchMedia('(forced-colors: active)').matches) return;
    const id = 'lens' + ++count;
    const svg = document.createElementNS(NS, 'svg');
    svg.setAttribute('aria-hidden', 'true');
    svg.style.cssText = 'position:absolute;width:0;height:0;pointer-events:none';
    document.body.appendChild(svg);
    let last = '';
    const fit = () => {
      const w = Math.round(el.offsetWidth), h = Math.round(el.offsetHeight);
      if (w < 24 || h < 24 || last === w + 'x' + h) return;
      last = w + 'x' + h;
      const r = Math.min(parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0, w / 2, h / 2);
      const b = Math.min(bezel, w / 2, h / 2);
      svg.innerHTML = `<filter id="${id}" x="0" y="0" width="${w}" height="${h}" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feImage href="${mapUrl(w, h, Math.round(r), b)}" x="0" y="0" width="${w}" height="${h}" preserveAspectRatio="none" result="m"/><feGaussianBlur in="SourceGraphic" stdDeviation="${blur}" result="s"/><feDisplacementMap in="s" in2="m" scale="${strength}" xChannelSelector="R" yChannelSelector="G"/><feColorMatrix type="saturate" values="1.4"/></filter>`;
      el.style.backdropFilter = `url(#${id})`;
    };
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    return () => { ro.disconnect(); svg.remove(); el.style.backdropFilter = ''; };
  }, [on]);
}
