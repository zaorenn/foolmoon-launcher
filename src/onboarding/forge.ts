// The picture of the first-run setup, as the page sees it: the colours a look gives it, the small balls the looks are chosen by, and the picture
// itself (stage.ts), which is drawn by a worker so that a heavy step being laid out never holds a film up. Without a graphics driver there is a
// plain ground (onboarding.css) and the drawn logo.
import { hexRgb, type Resolved } from '../ui/material';
import type { Stage } from './stage';
import type { Paint } from './pose';

type V3 = [number, number, number];

const mix = (a: number, b: number, k: number) => a + (b - a) * k;
const mix3 = (a: V3, b: V3, k: number): V3 => [mix(a[0], b[0], k), mix(a[1], b[1], k), mix(a[2], b[2], k)];
function hsl([r, g, b]: V3): V3 {
  const hi = Math.max(r, g, b), lo = Math.min(r, g, b), l = (hi + lo) / 2, d = hi - lo;
  if (!d) return [0, 0, l];
  const h = hi === r ? ((g - b) / d + 6) % 6 : hi === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, d / (1 - Math.abs(2 * l - 1)), l];
}
function rgb([h, s, l]: V3): V3 {
  const f = (n: number) => { const k = (n + h / 30 + 12) % 12; return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1)); };
  return [f(0), f(8), f(4)];
}
/** The picture's colours for a finished look: the accent out of black, through its own light, to nearly white. */
export function paintOf(x: Resolved): Paint {
  const a = hexRgb(x.tokens.accent) ?? [0.86, 0.19, 0.21], [h, s, l] = hsl(a), c = hexRgb(x.tokens.canvas) ?? [0.1, 0.09, 0.08];
  // (light on red turns to orange, on blue to cyan: towards the nearer of yellow and cyan)
  const warm = h < 60 || h > 240 ? (h > 240 ? 1 : 1) : h < 180 ? -0.4 : -1, turn = 21 * warm;
  const f = x.finish;
  return {
    ramp: [mix3([0.035, 0.03, 0.035], a, 0.02), rgb([(h - turn * 0.5 + 360) % 360, s * 0.92, l * 0.32]), a, rgb([(h + turn + 360) % 360, Math.min(1, s * 1.35), Math.min(0.74, l * 0.6 + 0.34)]), rgb([(h + turn * 1.4 + 360) % 360, Math.min(1, s * 1.3), 0.905])],
    ground: x.tokens.light ? c : mix3(c, [0.03, 0.025, 0.028], 0.62),
    mat: [f.gloss, f.grain, f.clear, x.texture === 'brushed' ? 1 : 0],
    light: x.tokens.light,
  };
}

export type Forge = Omit<Stage, 'size' | 'mood'> & { /** Motion was turned off or on. */ calm: () => void };
/** What goes to the worker: a name of the stage and what it is called with. */
export type Order = { do: keyof Stage; with: unknown[] };

/** Starts the picture on a canvas. `still`: no motion, each change is simply there. `none`: there is no WebGL here, or it was lost. */
export function startForge(canvas: HTMLCanvasElement, first: Paint, still: () => boolean, none: () => void): Forge {
  const box = () => ({ w: canvas.clientWidth, h: canvas.clientHeight, dpr: devicePixelRatio || 1 });
  let send: (o: Order) => void, end = () => {};
  if ('transferControlToOffscreen' in canvas && typeof Worker === 'function') {
    const w = new Worker(new URL('./forge.worker.ts', import.meta.url), { type: 'module' }), c = canvas.transferControlToOffscreen();
    w.onmessage = none; w.onerror = none;
    w.postMessage({ canvas: c, first, box: box() }, [c]);
    send = o => w.postMessage(o);
    end = () => w.terminate();
  } else {
    let s: Stage | null = null, gone = false;
    const wait: Order[] = [];
    send = o => { if (s) (s[o.do] as (...a: unknown[]) => void)(...o.with); else wait.push(o); };
    import('./stage').then(m => { if (gone) return; s = m.startStage(canvas, first, box(), none); if (!s) none(); else wait.splice(0).forEach(send); });
    end = () => { gone = true; s?.stop(); };
  }
  const tell = <K extends keyof Stage>(name: K) => (...a: Parameters<Stage[K]>) => send({ do: name, with: a });
  const mood = () => tell('mood')({ still: still(), away: !document.hasFocus(), hidden: document.hidden });
  const ro = new ResizeObserver(() => { const b = box(); tell('size')(b.w, b.h, b.dpr); });
  ro.observe(canvas);
  addEventListener('focus', mood); addEventListener('blur', mood); document.addEventListener('visibilitychange', mood);
  mood();
  return {
    pose: tell('pose'), film: tell('film'), hurry: tell('hurry'), pulse: tell('pulse'), paint: tell('paint'), look: tell('look'), view: tell('view'), blink: tell('blink'), calm: mood,
    stop: () => { ro.disconnect(); removeEventListener('focus', mood); removeEventListener('blur', mood); document.removeEventListener('visibilitychange', mood); end(); },
  };
}

/** A small ball of a look, drawn once by the processor: what a theme is chosen by. */
export function ballPic(p: Paint, n = 132): string {
  const c = document.createElement('canvas');
  c.width = c.height = n;
  const g = c.getContext('2d');
  if (!g) return '';
  const d = g.createImageData(n, n), ss = (a: number, b: number, v: number) => { const k = Math.min(1, Math.max(0, (v - a) / (b - a))); return k * k * (3 - 2 * k); };
  const [gloss, grain, clear, metal] = p.mat, r = n / 2;
  const ramp = (x: number): V3 => { let v = mix3(p.ramp[0], p.ramp[1], ss(0, 0.3, x)); v = mix3(v, p.ramp[2], ss(0.22, 0.55, x)); v = mix3(v, p.ramp[3], ss(0.52, 0.78, x)); return mix3(v, p.ramp[4], ss(0.76, 1, x)); };
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) {
    const u = (x + 0.5 - r) / (r - 1), v = (r - y - 0.5) / (r - 1), q = u * u + v * v;
    if (q > 1.05) continue;
    const z = Math.sqrt(Math.max(0, 1 - q)), l = (-0.55 * u + 0.72 * v + 0.42 * z) * 0.5 + 0.5, f = (1 - z) ** 3;
    const g0 = (Math.random() + Math.random() + Math.random()) / 3 - 0.5;
    let k = l ** 1.8 + f * 0.22 * (0.5 + 0.5 * u) + g0 * (0.12 + grain * 0.4);
    if (metal) k += 0.05 * Math.sin(v * 40);
    let w = ramp(k);
    // clear stone: what is behind it, the light at its rim and a second light where it leaves
    if (clear > 0.05) { const back = ramp(0.36 + 0.3 * (u * 0.4 - v * 0.5) + g0 * 0.1); w = mix3(w, mix3(back, p.ramp[4], Math.min(1, f * 1.6)), Math.min(0.7, clear)); }
    const hx = u + 0.36, hy = v - 0.44, spot = Math.exp(-(hx * hx + hy * hy) * (6 + gloss * 60)) * gloss;
    w = mix3(w, [1, 1, 1], Math.min(1, spot));
    const a = Math.min(1, Math.max(0, (1 - Math.sqrt(q)) * (r - 1) + 0.5)), i = (y * n + x) * 4;
    d.data.set([w[0] * 255, w[1] * 255, w[2] * 255, a * 255], i);
  }
  g.putImageData(d, 0, 0);
  return c.toDataURL();
}
