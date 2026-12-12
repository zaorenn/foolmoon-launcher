// The blood drop: small metaball animations drawn into an SVG group under a "goo" filter
// (blur + alpha threshold), so circles that touch flow into one liquid shape. Each animation
// adds its own circles, runs on requestAnimationFrame and removes them when it ends.

const NS = 'http://www.w3.org/2000/svg';
const clamp = (k: number) => Math.min(1, Math.max(0, k));
const seg = (t: number, a: number, b: number) => clamp((t - a) / (b - a));
const easeIn = (k: number) => k * k;
const easeOut = (k: number) => 1 - (1 - k) ** 3;
const inOut = (k: number) => (k < 0.5 ? 4 * k * k * k : 1 - (-2 * k + 2) ** 3 / 2);

type Dot = { el: SVGCircleElement; set: (x: number, y: number, r: number) => void };
function dot(g: SVGGElement, fill: string): Dot {
  const el = document.createElementNS(NS, 'circle');
  el.setAttribute('fill', fill);
  g.appendChild(el);
  return {
    el,
    set: (x, y, r) => {
      el.setAttribute('cx', x.toFixed(1));
      el.setAttribute('cy', y.toFixed(1));
      el.setAttribute('r', Math.max(0, r).toFixed(2));
    },
  };
}

/** Runs `frame` for `ms`. The returned stop function also runs `done`, so an animation cut short
 *  (the notch changing state again mid-drop) never leaves its circles behind. */
function play(ms: number, frame: (t: number) => void, done?: () => void) {
  const t0 = performance.now();
  let id = 0, over = false;
  const end = () => { if (!over) { over = true; done?.(); } };
  const tick = (now: number) => {
    const t = now - t0;
    frame(Math.min(t, ms));
    if (t < ms) id = requestAnimationFrame(tick);
    else end();
  };
  id = requestAnimationFrame(tick);
  return () => { cancelAnimationFrame(id); end(); };
}

/** The lit part of a moon of radius r at a waxing phase f (0 new, 1 full), centred on 0,0. */
export function phasePath(f: number, r: number) {
  if (f >= 0.999) return `M0 ${-r}A${r} ${r} 0 1 1 0 ${r}A${r} ${r} 0 1 1 0 ${-r}Z`;
  const rx = Math.abs(1 - 2 * f) * r;
  return `M0 ${-r}A${r} ${r} 0 0 1 0 ${r}A${rx} ${r} 0 0 ${f < 0.5 ? 0 : 1} 0 ${-r}Z`;
}

type Box = () => DOMRect;
function body(g: SVGGElement, fill: string) {
  const el = document.createElementNS(NS, 'rect');
  el.setAttribute('fill', fill);
  g.appendChild(el);
  return {
    el,
    // The goo threshold spreads a shape about a pixel past its edge, so the body sits a little
    // inside the box it follows; otherwise a dark rim shows around the notch while it moves.
    follow: (r: DOMRect, radius: number) => {
      const i = 1.2, w = Math.max(0, r.width - 2 * i), h = Math.max(0, r.height - 2 * i);
      el.setAttribute('x', (r.x + i).toFixed(1)); el.setAttribute('y', (r.y + i).toFixed(1));
      el.setAttribute('width', w.toFixed(1)); el.setAttribute('height', h.toFixed(1));
      el.setAttribute('rx', Math.max(0, Math.min(radius - i, h / 2)).toFixed(1));
    },
  };
}

/** The notch lets go of a drop of blood from its lower edge: it swells, pinches off and falls. */
export function release(g: SVGGElement, box: Box, shell: string, blood: string, radius: number) {
  const b = body(g, shell), d = dot(g, blood);
  return play(950, t => {
    const r = box();
    b.follow(r, radius);
    const cx = r.x + r.width / 2, bottom = r.y + r.height;
    const swell = easeOut(seg(t, 0, 380)), fall = easeIn(seg(t, 380, 900));
    d.set(cx, bottom - 5 + 15 * swell + 52 * fall, (2 + 5.5 * swell) * (1 - 0.6 * fall));
    d.el.setAttribute('opacity', String(1 - seg(t, 760, 950)));
  }, () => { b.el.remove(); d.el.remove(); });
}

/** Two drops flow in from the sides and merge into the notch as it opens. */
export function gather(g: SVGGElement, box: Box, shell: string, radius: number) {
  const b = body(g, shell), l = dot(g, shell), r2 = dot(g, shell);
  return play(620, t => {
    const r = box();
    b.follow(r, radius);
    const k = inOut(seg(t, 0, 560)), cy = r.y + r.height / 2;
    const rad = Math.min(9, r.height * 0.32) * (1 - 0.3 * k);
    l.set(r.x - 20 + 34 * k, cy, rad);
    r2.set(r.x + r.width + 20 - 34 * k, cy, rad);
  }, () => { b.el.remove(); l.el.remove(); r2.el.remove(); });
}
