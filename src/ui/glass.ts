import { useLayoutEffect, type RefObject } from 'react';
import type { Glass } from './material';

/**
 * Liquid glass. A pane of it is thick and its edge is round, so along the edge it bends what lies
 * behind: light that comes in there is turned inwards, and the rows under a menu curve and gather
 * towards its rim. That is worked out once for the pane's size, as a picture whose red and green say
 * how far each point looks aside, and the web view's compositor bends the backdrop by it. Nothing
 * runs while the pane is on screen. As in real glass the edge stays sharper than the face, and red is
 * bent a little more than blue, which leaves a thin line of colour where something bright crosses it.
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

/** The map as RGBA: 128 is "look straight ahead", further from it "look that far aside". Blue is how near the rim it is: that much of the frost is left out there. */
export function lensMap(w: number, h: number, r: number, bezel: number): Uint8ClampedArray {
  const px = new Uint8ClampedArray(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const [d, nx, ny] = rim(x + 0.5, y + 0.5, w, h, r), i = (y * w + x) * 4;
      const k = d >= bezel || d < 0 ? 0 : bend(d / bezel) / PEAK;
      px[i] = 128 - nx * k * 127; px[i + 1] = 128 - ny * k * 127; px[i + 2] = d < 0 || d >= bezel ? 0 : 255 * (1 - d / bezel) ** 1.5; px[i + 3] = 255;
    }
  }
  return px;
}

/** What a page's panes are made of: a light glass until the look is liquid glass, then that glass (ui/look.ts). */
type Pane = Pick<Glass, 'sigma' | 'saturate' | 'gain' | 'lift' | 'refract' | 'fringe'>;
const LIGHT: Pane = { sigma: 7, saturate: 1.4, gain: 1, lift: 0, refract: 0.5, fringe: 0 };
let pane: Pane = LIGHT;
const heard = new Set<() => void>();
export function setPane(g: Pane | null) {
  const next = g ?? LIGHT;
  if (JSON.stringify(next) === JSON.stringify(pane)) return;
  pane = next;
  for (const f of heard) f();
}
/** How far the edge moves what is behind it, in pixels of the page. */
export const reach = (refract: number) => Math.round(refract * 68);

/** The full fringe: red goes this much further than green, blue this much less (`FRINGE` in crates/rf-glass). */
const FRINGE = 0.3;
const only = (c: 0 | 1 | 2) => [0, 1, 2].map(r => [0, 1, 2, 3, 4].map(k => (k === c && r === c ? 1 : 0)).join(' ')).join(' ') + ' 0 0 0 1 0';

/** What the filter does with what is behind a pane, `m` being its map. */
export function steps(g: Pane, bezel: number): string {
  const far = Math.min(reach(g.refract), bezel * 2);
  // the frost, and at the rim a sharper picture over it, or there would be nothing to see bend
  let out = `<feGaussianBlur in="SourceGraphic" stdDeviation="${g.sigma}" result="s"/>`;
  const rim = far > 0 && g.sigma > 1;
  if (rim) out += `<feGaussianBlur in="SourceGraphic" stdDeviation="${Math.round(g.sigma * 30) / 100}" result="n"/><feColorMatrix in="m" type="matrix" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0 0" result="k"/>`;
  const bent = (from: string, scale: number, to: string) => `<feDisplacementMap in="${from}" in2="m" scale="${Math.round(scale * 10) / 10}" xChannelSelector="R" yChannelSelector="G" result="${to}"/>`;
  const split = (from: string, to: string) => {
    const by = far * FRINGE * g.fringe;
    if (by < 0.5) return bent(from, far, to);
    return ([[0, far + by], [1, far], [2, far - by]] as const).map(([c, scale]) => bent(from, scale, to + c) + `<feColorMatrix in="${to + c}" type="matrix" values="${only(c)}" result="${to + c}"/>`).join('')
      + `<feBlend in="${to}0" in2="${to}1" mode="screen" result="${to}3"/><feBlend in="${to}3" in2="${to}2" mode="screen" result="${to}"/>`;
  };
  // no words stand on the rim, so there only half as much of the light is taken away
  const shade = (from: string, k: number, to: string) => {
    const vivid = `<feColorMatrix in="${from}" type="saturate" values="${g.saturate}" result="${to}"/>`;
    if (g.gain === 1 && !g.lift) return vivid;
    const on = (v: number) => Math.round(v * 1000) / 1000;
    return vivid + `<feComponentTransfer in="${to}" result="${to}">${['R', 'G', 'B'].map(c => `<feFunc${c} type="linear" slope="${on(1 - (1 - g.gain) * k)}" intercept="${on(g.lift * k)}"/>`).join('')}</feComponentTransfer>`;
  };
  if (!far) return out + shade('s', 1, 'b');
  if (!rim) out += '<feColorMatrix in="m" type="matrix" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0 0" result="k"/>';
  return out + bent('s', far, 'f') + shade('f', 1, 'f') + split(rim ? 'n' : 's', 'e') + shade('e', 0.5, 'e')
    + '<feComposite in="e" in2="k" operator="in" result="e"/><feMerge><feMergeNode in="f"/><feMergeNode in="e"/></feMerge>';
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
 * Turns the element into a pane of glass: what is behind it is blurred, made more vivid, dimmed or
 * lifted as far as words need it, and bent at the edge. `glass` is a glass of its own (a preview). `on` is false where things should not move or the web view cannot do it;
 * the pane then keeps the plain blur its style sheet gives it.
 */
export function useGlass(ref: RefObject<HTMLElement | null>, { bezel = 22, glass, on = true }: { bezel?: number; glass?: Pane; on?: boolean } = {}) {
  const own = glass && JSON.stringify([glass.sigma, glass.saturate, glass.gain, glass.lift, glass.refract, glass.fringe]);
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
      const g = glass ?? pane;
      const w = Math.round(el.offsetWidth), h = Math.round(el.offsetHeight);
      if (w < 24 || h < 24 || last === w + 'x' + h) return;
      last = w + 'x' + h;
      const r = Math.min(parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0, w / 2, h / 2);
      const b = Math.min(bezel, w / 2, h / 2);
      svg.innerHTML = `<filter id="${id}" x="0" y="0" width="${w}" height="${h}" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feImage href="${mapUrl(w, h, Math.round(r), b)}" x="0" y="0" width="${w}" height="${h}" preserveAspectRatio="none" result="m"/>${steps(g, b)}</filter>`;
      el.style.backdropFilter = `url(#${id})`;
    };
    fit();
    const again = () => { last = ''; fit(); };
    heard.add(again);
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    return () => { heard.delete(again); ro.disconnect(); svg.remove(); el.style.backdropFilter = ''; };
  }, [on, own]);
}
