// The website's opening, for the first run: a moon without colour sleeps in the dark; a white scratch comes from far
// off and hits it; a few frames of ink, a shock wave and splinters, and the colour is in it. Drawn on one canvas
// behind the mark, which is there only while this runs.
const TAU = Math.PI * 2;
const clamp = (v: number) => Math.min(1, Math.max(0, v));
const outQ = (k: number) => 1 - (1 - k) ** 4;

export type Tone = '' | 'mono' | 'ink' | 'inv';
type Stage = { fx: HTMLCanvasElement; mark: HTMLElement; tone: (t: Tone) => void };
/** When the scratch hits, and when the mark leaves for its place (ms from the start). */
export const HIT = 1250, GO = 2350;
const INKED = 250;

function paper(c: HTMLCanvasElement) {
  const d = Math.min(1.5, devicePixelRatio || 1);
  c.width = innerWidth * d; c.height = innerHeight * d;
  const g = c.getContext('2d')!;
  g.scale(d, d);
  return g;
}
/** A point of the drawing (its 128-unit box) in the window, and how wide the drawing is there. */
const spot = (e: HTMLElement, x: number, y: number) => { const r = e.getBoundingClientRect(); return [r.left + r.width * x / 128, r.top + r.height * (y + 4) / 128, r.width] as const; };
/** Wedges that all point at one place, the way ink is laid down for a hit. */
function rays(g: CanvasRenderingContext2D, x: number, y: number, n: number, inner: number, wide: number, colour: string) {
  const far = Math.hypot(innerWidth, innerHeight);
  g.fillStyle = colour; g.beginPath();
  for (let i = 0; i < n; i++) {
    const a = (i + Math.random()) / n * TAU, w = wide * (0.12 + Math.random() ** 3), r = inner * (0.86 + Math.random() * 0.75);
    g.moveTo(x + Math.cos(a) * r, y + Math.sin(a) * r); g.lineTo(x + Math.cos(a - w) * far, y + Math.sin(a - w) * far); g.lineTo(x + Math.cos(a + w) * far, y + Math.sin(a + w) * far);
  }
  g.fill();
}

/** The hit itself. `ink`: with the frames of ink before it. `colour` runs when the colour is back. Returns what ends it at once. */
export function blow({ fx, mark, tone }: Stage, ink: boolean, colour: () => void, done: () => void) {
  const g = paper(fx), t0 = performance.now(), css = getComputedStyle(document.documentElement);
  const acc = css.getPropertyValue('--acc').trim() || '#DB3036', pale = css.getPropertyValue('--ink').trim() || '#fff';
  const frames: [number, string, string, Tone][] = [[0, '#fff', '#000', 'ink'], [84, '#000', '#fff', 'inv'], [150, acc, '#000', 'ink']];
  let raf = 0, shown = -1, over = false, x = 0, y = 0, w = 0;
  let bits: { x: number; y: number; vx: number; vy: number; s: number; r: number; q: number; c: string }[] | null = null;
  const end = () => {
    if (over) return;
    over = true; cancelAnimationFrame(raf);
    if (!bits) { bits = []; tone(''); colour(); }
    fx.width = fx.height = 1; mark.style.translate = mark.style.rotate = mark.style.scale = '';
    done();
  };
  const step = (now: number) => {
    const t = now - t0, u = t - (ink ? INKED : 0);
    raf = requestAnimationFrame(step);
    if (u < 0) {
      const i = frames.filter(f => t >= f[0]).length - 1;
      if (i === shown || i < 0) return;
      shown = i; // each frame is drawn once and held
      const [, bg, line, how] = frames[i];
      tone(how); [x, y, w] = spot(mark, 66, 58);
      g.fillStyle = bg; g.fillRect(0, 0, innerWidth, innerHeight);
      rays(g, x, y, [110, 64, 84][i], w * [0.46, 0.4, 0.5][i], [0.05, 0.075, 0.06][i], line);
      if (i === 2) rays(g, x, y, 16, w * 0.62, 0.02, '#fff');
      mark.style.translate = `${[-14, 18, -6][i]}px ${[10, -12, 5][i]}px`; mark.style.rotate = `${[-3, 4, -1.5][i]}deg`; mark.style.scale = String([1.1, 1.2, 1.08][i]);
      return;
    }
    if (!bits) {
      mark.style.translate = mark.style.rotate = mark.style.scale = '';
      [x, y, w] = spot(mark, 100, 46);
      bits = Array.from({ length: ink ? 54 : 30 }, () => {
        const a = Math.random() * TAU, v = (0.35 + Math.random() ** 2 * 1.5) * w * 0.0032;
        return { x, y, vx: Math.cos(a) * v, vy: Math.sin(a) * v - 0.25, s: 2 + Math.random() ** 3 * 15, r: Math.random() * TAU, q: (Math.random() - 0.5) * 0.02, c: Math.random() < 0.3 ? pale : acc };
      });
      tone(''); colour();
    }
    const k = clamp(u / 950), shake = (1 - k) ** 3 * (ink ? 15 : 8);
    mark.style.translate = `${(Math.sin(u * 0.09) * shake).toFixed(1)}px ${(Math.cos(u * 0.113) * shake).toFixed(1)}px`;
    mark.style.rotate = `${(Math.sin(u * 0.07) * shake * 0.16).toFixed(2)}deg`; mark.style.scale = String(1 + 0.08 * (1 - outQ(k)));
    g.clearRect(0, 0, innerWidth, innerHeight);
    for (const [late, wide] of [[0, 0.05], [0.12, 0.018]]) {
      const q = clamp((k - late) / (1 - late));
      if (q <= 0 || q >= 1) continue;
      const R = w * (0.35 + outQ(q) * (ink ? 1.75 : 1));
      g.strokeStyle = acc; g.globalAlpha = (1 - q) ** 1.5; g.lineWidth = w * wide * (1 - q);
      g.beginPath(); g.ellipse(x - w * 0.28, y + w * 0.1, R, R * 0.42, -0.419, 0, TAU); g.stroke();
    }
    g.globalAlpha = 1;
    for (const b of bits) {
      const dr = (1 - Math.exp(-u * 0.0042)) / 0.0042, X = b.x + b.vx * dr, Y = b.y + b.vy * dr + u * u * 0.00022, s = b.s * (1 - k), r = b.r + b.q * u;
      g.fillStyle = b.c; g.beginPath();
      g.moveTo(X + Math.cos(r) * s * 1.7, Y + Math.sin(r) * s * 1.7); g.lineTo(X + Math.cos(r + 2.3) * s * 0.7, Y + Math.sin(r + 2.3) * s * 0.7); g.lineTo(X + Math.cos(r + 4) * s * 0.7, Y + Math.sin(r + 4) * s * 0.7); g.fill();
    }
    if (k >= 1) end();
  };
  raf = requestAnimationFrame(step);
  return end;
}

/** The whole opening: the dark, the scratch, the hit. */
export function strike(st: Stage, colour: () => void, done: () => void) {
  const g = paper(st.fx), t0 = performance.now(), from = [innerWidth * 1.12, -innerHeight * 0.25];
  let raf = 0, hit: (() => void) | null = null;
  const pre = (now: number) => {
    const t = now - t0;
    g.fillStyle = '#070606'; g.fillRect(0, 0, innerWidth, innerHeight);
    const [x, y, w] = spot(st.mark, 100, 46), k = clamp((t - 760) / (HIT - 760));
    if (k > 0) {
      const h = k ** 2.6, tail = clamp(h - 0.34), at = (q: number) => [from[0] + (x - from[0]) * q, from[1] + (y - from[1]) * q];
      const [hx, hy] = at(h), [ax, ay] = at(tail), n = Math.atan2(y - from[1], x - from[0]) + Math.PI / 2, s = w * (0.012 + 0.03 * k);
      rays(g, x, y, 34, w * (1.5 - k * 0.85), 0.006 * k, `rgb(255 255 255 / ${(0.5 * k).toFixed(2)})`);
      g.fillStyle = '#fff'; g.beginPath(); g.moveTo(ax, ay);
      g.lineTo(hx + Math.cos(n) * s, hy + Math.sin(n) * s); g.lineTo(hx + Math.cos(n - 1.57) * s * 1.6, hy + Math.sin(n - 1.57) * s * 1.6); g.lineTo(hx - Math.cos(n) * s, hy - Math.sin(n) * s); g.fill();
    }
    if (t < HIT) raf = requestAnimationFrame(pre);
    else hit = blow(st, true, colour, done);
  };
  st.tone('mono');
  raf = requestAnimationFrame(pre);
  return () => {
    if (hit) return hit();
    cancelAnimationFrame(raf); st.tone(''); colour(); st.fx.width = st.fx.height = 1; done();
  };
}

/** A change of colour that runs over the whole window from where it was chosen. */
export function spread(at: { x: number; y: number }, change: () => void, still: boolean) {
  const root = document.documentElement;
  if (still || !document.startViewTransition) { change(); return; }
  root.style.setProperty('--sx', at.x + 'px'); root.style.setProperty('--sy', at.y + 'px');
  document.startViewTransition(change);
}
