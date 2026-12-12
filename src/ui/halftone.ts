/**
 * The FoolMoon mark as a halftone: the blood moon over dark water, drawn as a staggered screen of
 * dots that are largest where the light falls (the upper left) and shrink towards the rim. The
 * lower half is the reflection, rows of dots in slices that are each nudged sideways. Two eyes
 * are left out of the screen, so they read as black. Sizes are in the mark's 32-unit box.
 */

export const R = 13.5;
export const C = 16;
/** Horizontal bands of the mark: top, bottom and how far the band is shifted, like a reflection on water. */
export const BANDS: [number, number, number][] = [[0, 17.3, 0], [18.5, 20.7, -1.0], [21.8, 23.6, 0.9], [24.6, 26.0, -0.8], [26.9, 27.9, 1.0], [28.7, 32, -0.6]];

export type Dot = {
  /** where it sits in the whole disc, before the cuts open */
  x: number; y: number;
  /** its full radius */
  r: number;
  /** distance from the centre, 0…1 */
  t: number;
  /** how far its slice moves sideways once the cuts are open */
  shift: number;
  /** it sits in a cut, so it is gone once the cuts are open */
  gap: boolean;
  colour: string;
  /** how bright its core is, 0…1 */
  core: number;
  /** when it appears as the mark forms, 0 (first) … 1 (last): the centre first */
  wait: number;
};

const clamp = (k: number) => Math.min(1, Math.max(0, k));
const smooth = (k: number) => { const x = clamp(k); return x * x * (3 - 2 * x); };
const mix = (a: string, b: string, k: number) => {
  const p = (h: string) => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
  const x = p(a), y = p(b);
  return '#' + x.map((v, i) => Math.round(v + (y[i] - v) * k).toString(16).padStart(2, '0')).join('');
};
/** Glowing red: hot in the middle, ember at the rim. */
const colour = (t: number) => (t < 0.55 ? mix('#FF5B57', '#D7262E', t / 0.55) : mix('#D7262E', '#7C1217', (t - 0.55) / 0.45));

/** The rows of the screen: the whole moon down to the first cut, then every cut and slice. */
function rows(step: number) {
  const out: { y: number; shift: number; gap: boolean; h: number }[] = [];
  const top = BANDS[0][1];
  for (let k = 0; ; k++) {
    const y = top - step * 0.5 - k * step;
    if (y < C - R + 0.2) break;
    out.unshift({ y, shift: 0, gap: false, h: step });
  }
  // a cut or a slice gets as many rows as fit, spread evenly over its height
  const fill = (a: number, b: number, shift: number, gap: boolean) => {
    const n = Math.max(1, Math.round((b - a) / step));
    for (let i = 0; i < n; i++) out.push({ y: a + ((i + 0.5) * (b - a)) / n, shift, gap, h: (b - a) / n });
  };
  for (let n = 1; n < BANDS.length; n++) {
    const [a, b, shift] = BANDS[n];
    fill(BANDS[n - 1][1], a, 0, true);
    fill(a, Math.min(b, C + R), shift, false);
  }
  return out;
}

const cache = new Map<number, Dot[]>();

/** The dots of the moon for a screen of the given pitch (smaller is finer). */
export function moonDots(step = 0.85): Dot[] {
  const hit = cache.get(step);
  if (hit) return hit;
  const out: Dot[] = [];
  rows(step).forEach((row, n) => {
    const off = n % 2 ? step / 2 : 0;
    const maxR = Math.min(step * 0.47, row.h * 0.48);
    for (let x = C - R - 1 + off; x <= C + R + 1; x += step) {
      const dx = x - C, dy = row.y - C;
      const d = Math.hypot(dx, dy);
      if (d > R - 0.3) continue;
      const t = d / R;
      // light from the upper left: bigger dots there, small ones on the far rim
      const lit = clamp(0.62 - (dx * 0.55 + dy * 0.75) / (R * 1.6));
      const r = maxR * (0.2 + 0.8 * Math.max(0, 1 - t * t) * (0.5 + 0.5 * lit));
      if (r < 0.08) continue;
      const seed = Math.sin(x * 12.9898 + row.y * 78.233) * 43758.5453;
      out.push({ x, y: row.y, r, t, shift: row.shift, gap: row.gap, colour: colour(Math.min(1, t * 0.9 + 0.08)), core: 0.9 - t * 0.7, wait: clamp(t * 0.8 + (seed - Math.floor(seed)) * 0.2) });
    }
  });
  cache.set(step, out);
  return out;
}

/** The eyes: centre height, distance from the middle, half width and half height. */
export const EYE = { y: 11.4, dx: 3.35, a: 0.92, b: 2.0 };
/** `open` 0 (shut) … 1, and where they look, each axis -1…1. */
export type Eyes = { open: number; lx: number; ly: number };
export const EYES_OPEN: Eyes = { open: 1, lx: 0, ly: 0 };

/** How much of a dot at x, y the eyes leave: 0 inside an eye, 1 clear of both. The dots shrink
 *  over about one pitch at the edge, so the eyes keep the screen's soft halftone rim. */
export function eyeCut(x: number, y: number, e: Eyes, soft = 0.7) {
  let k = 1;
  const b = Math.max(0.2, EYE.b * e.open), a = EYE.a * (1 + 0.12 * (1 - e.open));
  for (const side of [-1, 1]) {
    const cx = C + side * EYE.dx + e.lx * 0.75, cy = EYE.y + e.ly * 0.6;
    const q = Math.hypot((x - cx) / a, (y - cy) / b);
    k = Math.min(k, smooth(((q - 1) * Math.min(a, b) + 0.12) / soft));
  }
  return k;
}

/** How lit a point is at a waxing phase f (0 new, 1 full): 1 on the lit side, 0 in the shadow. */
export function litAt(x: number, y: number, f: number, cx = C) {
  if (f >= 0.999) return 1;
  const dy = (y - C) / R, dx = (x - cx) / R;
  const edge = (1 - 2 * f) * Math.sqrt(Math.max(0, 1 - dy * dy));
  return smooth((dx - edge) / 0.1 + 0.5);
}

/** One frame of the moving mark on a canvas. */
export type MoonFrame = {
  /** ms since it began to form; Infinity once formed */
  form: number;
  /** 0 a whole disc … 1 the cuts open */
  split: number;
  eyes: Eyes | null;
  /** the lit part, 0 new … 1 full */
  phase: number;
  /** a wave of growing dots running from the centre out, 0 … 1; -1 for none */
  ripple: number;
  /** the pointer over the mark, in its units: the dots near it swell and brighten, by `k` 0 … 1 */
  lens?: { x: number; y: number; k: number };
};

const backOut = (k: number) => { const c = 1.9; return 1 + (c + 1) * (k - 1) ** 3 + c * (k - 1) ** 2; };

/** Paints the mark with the box's top left at ox, oy and `px` canvas pixels to a unit. */
export function paintMoon(g: CanvasRenderingContext2D, dots: Dot[], px: number, ox: number, oy: number, f: MoonFrame) {
  const cores: [number, number, number, number][] = [];
  for (const d of dots) {
    let r = d.r;
    if (f.form !== Infinity) {
      const k = clamp((f.form - d.wait * 900) / 620);
      if (k <= 0) continue;
      r *= backOut(k);
    }
    if (d.gap) r *= 1 - f.split;
    const x = d.x + d.shift * f.split, y = d.y;
    if (f.eyes) r *= eyeCut(x, y, f.eyes);
    if (f.ripple >= 0) { const w = (d.t - f.ripple * 1.5 + 0.25) / 0.14; r *= 1 + 0.45 * Math.exp(-w * w); }
    let near = 0;
    if (f.lens && f.lens.k > 0.01) { const q = Math.hypot(x - f.lens.x, y - f.lens.y) / 4.2; near = f.lens.k * Math.exp(-q * q); r *= 1 + 0.55 * near; }
    if (r < 0.03) continue;
    const a = Math.min(1, 0.14 + 0.86 * litAt(x, y, f.phase, C + d.shift * f.split) + 0.5 * near);
    g.globalAlpha = a;
    g.fillStyle = d.colour;
    g.beginPath();
    g.arc(ox + x * px, oy + y * px, r * px, 0, 6.2832);
    g.fill();
    cores.push([x, y, r, d.core * a]);
  }
  // small hot cores: the light of each dot
  g.fillStyle = '#FFD0C4';
  for (const [x, y, r, k] of cores) {
    g.globalAlpha = Math.max(0.06, k) * 0.5;
    g.beginPath();
    g.arc(ox + x * px, oy + y * px, r * 0.42 * px, 0, 6.2832);
    g.fill();
  }
  g.globalAlpha = 1;
}
