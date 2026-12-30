// What the picture shows at each step of the setup, and the small films that lead from one to the next.
import type { Cue, Pose } from './pose';

export const STEPS = ['hello', 'look', 'win', 'bar', 'notch', 'agent', 'voice', 'private', 'tricks', 'pet', 'done'] as const;
export type Step = (typeof STEPS)[number];
/** Steps that need the whole width; the mark waits small in the corner meanwhile. */
export const WIDE: readonly Step[] = ['bar', 'notch', 'tricks', 'pet'];
/** How long the first film is before the words come (s). */
export const OPENING = 3.1;

/** Each level of privacy: how far the eyes are open, and where the sun is. At New Moon it is behind the moon, as in the sky. */
const VEIL: Record<string, { open: number; sun: [number, number, number]; flood: number }> = {
  '': { open: 1, sun: [-0.5, 0.75, 0.9], flood: 0.34 }, half: { open: 0.62, sun: [-0.95, 0.5, 0.15], flood: 0.26 },
  crescent: { open: 0.32, sun: [-0.9, 0.55, -0.55], flood: 0.16 }, new: { open: 0.09, sun: [-0.42, 0.5, -1.1], flood: 0.07 },
};

export type Now = { veil: string; star: number; w: number; h: number };

/** The picture at a step, at rest: every part of the mark that has been made is there from then on. */
export function sceneOf(step: Step, { veil, star, w, h }: Now): Pose {
  const n = STEPS.indexOf(step), wide = WIDE.includes(step), has = (s: Step) => (n >= STEPS.indexOf(s) ? 1 : 0), big = Math.min(h * 0.235, w * 0.155), v = VEIL[veil] ?? VEIL[''];
  const all: Pose = {
    body: 1, ring: has('look'), face: has('agent'), eyes: has('agent'), open: 1, bar: has('bar'), line: has('notch'), orbit: has('voice'), star: n > STEPS.indexOf('tricks') ? 1 : step === 'tricks' ? star : 0, wave: 0,
    yaw: -0.25, pitch: 0.04, roll: 0, x: 0.765, y: 0.52, s: big,
    key: 0, glyph: 0, press: 0, kx: 0.765, ky: -0.34, ks: Math.min(h * 0.145, w * 0.09), kyaw: 0.9, kpitch: -1.5, kroll: -0.6,
    sx: -0.72, sy: 0.86, sz: 0.6, halo: 0.30, flare: 0, flood: 0.3, fx: 0.94, fy: 0, rays: 0, silk: 0, wide: 0, floor: 0, hor: 0.3, rings: 0, stars: 0.25, cx: n * 0.62, cy: n % 2 ? 0.22 : 0, dim: 0.75, view: 0,
  };
  if (wide) Object.assign(all, { x: 1 - 104 / w, y: 1 - 84 / h, s: 36, halo: 0.12, wide: 1, dim: 0, view: 1 });
  const here: Partial<Record<Step, Partial<Pose>>> = {
    hello: { x: 0.735, y: 0.515, s: big * 1.16, yaw: 0, flood: 0.46, silk: 0.34, halo: 0.34, stars: 0.4 },
    look: { yaw: -0.42, pitch: 0.12, flood: 0.30, silk: 0.86, fx: 1, fy: 0.05 },
    // the moon stays whole and hangs over the key it lights
    win: { x: 0.905, y: 0.845, s: Math.min(44, h * 0.052, w * 0.036), yaw: -0.3, pitch: 0.08, halo: 0.62, sx: -0.6, sy: -0.2, sz: 0.75, key: 1, glyph: 1, ky: 0.565, kyaw: 0, kpitch: -0.86, kroll: 0.42, floor: 0.9, hor: 0.60, flood: 0, fx: 0.80, fy: 0.60, rays: 0, stars: 0.7, dim: 0.85 },
    bar: { floor: 0.8, hor: 0.51, fx: 0.62, fy: 0.51, flood: 0.10, silk: 0.52, stars: 0.6 },
    notch: { fx: 0.5, fy: 0.80, flood: 0.42, rays: 0.85, silk: 0.42, sx: 0, sy: 1, sz: 0.5 },
    agent: { yaw: -0.16, flood: 0.30, fx: 0.90, fy: 0.80, silk: 0.55, rings: 0.40, halo: 0.42, stars: 0.4 },
    voice: { yaw: -0.24, x: 0.785, s: big * 0.76, flood: 0.20, fx: 0.80, fy: 0.5, rings: 0.92, halo: 0.36 },
    private: { yaw: 0.10, x: 0.785, s: big * 0.76, open: v.open, sx: v.sun[0], sy: v.sun[1], sz: v.sun[2], halo: 0.66, flood: v.flood, fx: 0.55, fy: 0.95, silk: v.flood * 0.8, stars: 1 - v.flood },
    tricks: { floor: 0.8, hor: 0.47, fx: 0.42, fy: 0.47, flood: 0, silk: 0.45, stars: 0.6 },
    pet: { floor: 0.7, hor: 0.4, fx: 0.3, fy: 0.5, flood: 0.16, silk: 0.4, stars: 0.5 },
    done: { yaw: -0.12, x: 0.775, y: 0.53, s: big * 0.72, flood: 0.36, fx: 0.80, fy: 0.22, floor: 0.8, hor: 0.20, silk: 0.40, rays: 0.6, halo: 0.6, stars: 0.35, dim: 0.6 },
  };
  return { ...all, ...here[step] };
}

/** The first thing anybody sees: a dark moon so near that only its edge shows, the sun coming up behind it, and then the light. */
export function opening(now: Now): Cue[] {
  const z = sceneOf('hello', now), { w, h } = now, near = Math.max(w, h) * 0.92;
  return [
    { at: 0, from: { body: 1, x: 0.5, y: 0.5 - (near * 0.90) / h, s: near, sx: 0.02, sy: 0.30, sz: -1.6, halo: 0, flare: 0, flood: 0, silk: 0, stars: 0, rays: 0, fx: 0.5, fy: 0.62, dim: 0, cx: -0.7, cy: -0.5, wide: 1 } },
    { at: 0.05, for: 1.5, to: { stars: 0.9, halo: 0.55 }, ease: 'out' },
    { at: 0.05, for: 2.1, to: { sy: 0.92, sz: -1.15 }, ease: 'io' },
    { at: 0.75, for: 1.15, to: { flare: 1, halo: 1 }, ease: 'in' },
    // it clears the edge: the light goes over everything and the camera falls back
    { at: 1.86, pulse: 0.85, px: 0.5, py: 0.6 },
    { at: 1.80, for: 1.75, to: { x: z.x, y: z.y, s: z.s }, ease: 'io' },
    { at: 1.90, for: 1.55, to: { sx: z.sx, sy: z.sy, sz: z.sz, halo: z.halo }, ease: 'io' },
    { at: 1.90, for: 0.95, to: { flare: 0 }, ease: 'out' },
    { at: 1.86, for: 1.5, to: { flood: z.flood, silk: z.silk, fx: z.fx, fy: z.fy, stars: z.stars, cx: z.cx, cy: z.cy }, ease: 'out' },
    { at: 2.3, for: 1.2, to: { dim: z.dim, wide: z.wide } },
  ];
}

/** From one step to the next. Backwards, or over several steps, things simply go to where they belong. */
export function filmTo(step: Step, was: Step, now: Now): Cue[] {
  const z = sceneOf(step, now), a = sceneOf(was, now);
  if (STEPS.indexOf(step) !== STEPS.indexOf(was) + 1) return [];
  switch (step) {
    // the camera goes in, the ball opens as it turns once round, and light runs along the new edge
    case 'look': return [
      { at: 0, for: 0.62, to: { s: a.s * 1.5, x: 0.76 }, ease: 'io' },
      { at: 0.12, for: 1.5, to: { yaw: z.yaw - Math.PI * 2 }, ease: 'io' }, { at: 1.63, from: { yaw: z.yaw } },
      { at: 0.30, for: 1.05, to: { ring: 1 }, ease: 'io' },
      { at: 0.10, for: 0.7, to: { sx: 0.9, sy: 0.3, sz: -0.5 }, ease: 'io' }, { at: 0.80, for: 1.1, to: { sx: z.sx, sy: z.sy, sz: z.sz }, ease: 'out' },
      { at: 0.62, for: 1.25, to: { s: z.s, x: z.x, y: z.y }, ease: 'io' },
      { at: 0.72, pulse: 0.7 }, { at: 0.5, for: 1.3, to: { silk: z.silk, flood: z.flood, cx: z.cx, cy: z.cy }, ease: 'out' },
    ];
    // the moon goes up into the sky; when it is out of the way the key rises out of the floor, turning, and settles
    case 'win': return [
      { at: 0, for: 1.05, to: { x: z.x, y: z.y, s: z.s, yaw: z.yaw, pitch: z.pitch, sx: z.sx, sy: z.sy, sz: z.sz, halo: z.halo }, ease: 'io' },
      { at: 0, for: 0.8, to: { silk: 0, flood: 0 }, ease: 'io' }, { at: 0.35, for: 1.0, to: { floor: z.floor, hor: z.hor, stars: z.stars }, from: { hor: 0.30, fx: z.fx, fy: z.fy }, ease: 'out' },
      { at: 0.55, from: { key: 1, glyph: 0, kx: z.kx - 0.02, ky: -0.34, ks: z.ks * 1.2, kyaw: 0.5, kpitch: -2.3, kroll: -2.4 }, for: 1.0, to: { kx: z.kx, ky: z.ky + 0.03, ks: z.ks, kyaw: z.kyaw, kpitch: z.kpitch, kroll: z.kroll }, ease: 'out' },
      { at: 1.55, for: 0.38, to: { ky: z.ky }, ease: 'io' }, { at: 1.86, pulse: 0.55, px: z.kx, py: z.ky - 0.09 }, { at: 1.80, for: 0.5, to: { glyph: 1 }, ease: 'out' },
      { at: 0, for: 1.3, to: { cx: z.cx, cy: z.cy } },
    ];
    // the key leaves the way it came, and the bar comes to the moon
    case 'bar': return [
      { at: 0, for: 0.5, to: { ky: -0.4, kyaw: 0.5, kroll: -1.4, kpitch: -2.0, glyph: 0 }, ease: 'in' }, { at: 0.51, from: { key: 0 } },
      { at: 0.1, for: 1.2, to: { hor: z.hor, floor: z.floor, silk: z.silk, flood: z.flood, fx: z.fx, fy: z.fy, view: 1, cx: z.cx } }, { at: 0.45, for: 0.9, to: { bar: 1 }, ease: 'out' },
      { at: 0.25, pulse: 0.55, px: 0.5, py: z.hor },
    ];
    case 'notch': return [
      { at: 0, for: 1.1, to: { floor: 0, rays: z.rays, fx: z.fx, fy: z.fy, flood: z.flood, sx: z.sx, sy: z.sy, sz: z.sz, cx: z.cx } }, { at: 0.35, pulse: 0.6, px: 0.5, py: 1 }, { at: 0.5, for: 0.7, to: { line: 1 }, ease: 'out' },
    ];
    // it comes out of its corner, right up to you, and wakes
    case 'agent': return [
      { at: 0, for: 0.85, to: { x: 0.70, y: 0.5, s: z.s * 1.55, view: 0, wide: 0, dim: z.dim, rays: 0 }, ease: 'io' }, { at: 0.55, for: 0.6, to: { face: 1 }, ease: 'out' },
      { at: 0, from: { eyes: 0, open: 0.09 } }, { at: 0.95, for: 0.3, to: { eyes: 1 }, ease: 'out' }, { at: 1.25, for: 0.38, to: { open: 1 }, ease: 'out' }, { at: 1.95, blink: true },
      { at: 1.05, for: 1.15, to: { x: z.x, y: z.y, s: z.s, yaw: z.yaw, pitch: z.pitch }, ease: 'io' }, { at: 1.28, pulse: 0.6 },
      { at: 0.4, for: 1.6, to: { flood: z.flood, fx: z.fx, fy: z.fy, silk: z.silk, rings: z.rings, halo: z.halo, sx: z.sx, sy: z.sy, sz: z.sz, cx: z.cx, cy: z.cy }, ease: 'io' },
    ];
    // its orbit swings in, and sends the first ring out
    case 'voice': return [
      { at: 0, for: 1.35, to: { x: z.x, s: z.s, yaw: z.yaw - Math.PI * 2, roll: 0 }, ease: 'io' }, { at: 1.36, from: { yaw: z.yaw } }, { at: 0.35, for: 0.95, to: { orbit: 1 }, ease: 'out' },
      { at: 0.85, pulse: 0.6 }, { at: 0.75, for: 1.2, to: { rings: z.rings }, ease: 'out' }, { at: 0.8, from: { wave: 0.9 }, for: 1.1, to: { wave: 0 }, ease: 'out' }, { at: 0, for: 1.3, to: { flood: z.flood, silk: z.silk, fx: z.fx, fy: z.fy, cx: z.cx, cy: z.cy } },
    ];
    // the sun goes once round behind it and stops where the level says
    case 'private': return [
      { at: 0, for: 0.8, to: { sx: 0.9, sy: 0.25, sz: -0.9, rings: 0, flood: 0.05, halo: 0.9 }, ease: 'io' }, { at: 0.5, for: 0.45, to: { flare: 0.55 }, ease: 'io' }, { at: 0.95, for: 0.7, to: { flare: 0 }, ease: 'out' },
      { at: 0.8, for: 1.4, to: { sx: z.sx, sy: z.sy, sz: z.sz, flood: z.flood, halo: z.halo }, ease: 'io' }, { at: 0, for: 1.5, to: { stars: z.stars, silk: z.silk, fx: z.fx, fy: z.fy, yaw: z.yaw, cx: z.cx, cy: z.cy } },
    ];
    case 'tricks': return [{ at: 0, for: 1.0, to: { x: z.x, y: z.y, s: z.s, view: 1, wide: 1, dim: 0 }, ease: 'io' }, { at: 0.3, pulse: 0.5, px: 0.4, py: 0.4 }, { at: 0, for: 1.3, to: { floor: z.floor, hor: z.hor, silk: z.silk, flood: z.flood, fx: z.fx, fy: z.fy, cx: z.cx } }];
    // the whole mark, close; the sun comes up behind it, and then the light takes everything
    case 'done': return [
      { at: 0, for: 1.05, to: { x: 0.66, y: 0.50, s: z.s * 1.75, view: 0, dim: 0, floor: 0, silk: 0.1, flood: 0.04, stars: 0.9 }, ease: 'io' }, { at: 0, for: 1.0, to: { sx: 0.25, sy: 0.55, sz: -1.2, halo: 1, eyes: 0 }, ease: 'io' },
      { at: 0, for: 1.5, to: { yaw: z.yaw - Math.PI * 2 } }, { at: 1.51, from: { yaw: z.yaw } }, { at: 0.55, for: 0.6, to: { star: 1 }, ease: 'out' },
      { at: 0.65, for: 0.6, to: { flare: 1 }, ease: 'in' }, { at: 1.25, pulse: 0.95 }, { at: 1.26, for: 1.0, to: { flare: 0 }, ease: 'out' }, { at: 1.3, for: 0.3, to: { eyes: 1 }, ease: 'out' }, { at: 2.1, blink: true },
      { at: 1.2, for: 1.5, to: { x: z.x, y: z.y, s: z.s, sx: z.sx, sy: z.sy, sz: z.sz, halo: z.halo, dim: z.dim, wide: 0 }, ease: 'io' },
      { at: 1.22, for: 1.3, to: { flood: z.flood, silk: z.silk, rays: z.rays, floor: z.floor, stars: z.stars, fx: z.fx, fy: z.fy, cx: z.cx, cy: z.cy }, from: { hor: z.hor }, ease: 'out' },
    ];
  }
  return [];
}

/** The mark goes up into the notch, where it lives from now on. */
export const leaving = (): Cue[] => [
  { at: 0, for: 0.62, to: { x: 0.5, y: 0.985, s: 7, yaw: -Math.PI * 2 }, ease: 'in' }, { at: 0, for: 0.6, to: { flood: 0, silk: 0, rays: 0, floor: 0, stars: 0, halo: 1 } }, { at: 0.6, pulse: 0.7, px: 0.5, py: 1 },
];
