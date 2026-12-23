// Where a window goes when it is let go on the small picture of the screens (Settings ▸ Windows ▸ Desks). Everything is in
// thousandths of a screen: left, top, width, height.
export type At = [number, number, number, number];
export type Seat = { name: string; icon: string | null; screen: number; at: At; stands: 'free' | 'full' | 'down'; from: number };
export type Area = [number, number, number, number];

const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));
/** How near an edge the pointer has to be for that edge to take the window. */
const EDGE = 45;

/** The place an edge or a corner gives: the top the whole screen, a side its half, a corner its quarter. */
export function zone(px: number, py: number): { at: At; full: boolean } | null {
  const l = px < EDGE, r = px > 1000 - EDGE, t = py < EDGE, b = py > 1000 - EDGE;
  if ((l || r) && (t || b)) return { at: [l ? 0 : 500, t ? 0 : 500, 500, 500], full: false };
  if (t) return { at: [0, 0, 1000, 1000], full: true };
  if (l || r) return { at: [l ? 0 : 500, 0, 500, 1000], full: false };
  return null;
}

/** The lines another window's edge catches on: the screen's own, its half, and the edges of the others on it. */
export function lines(seats: Seat[], me: number, screen: number): { x: number[]; y: number[] } {
  const x = [0, 500, 1000], y = [0, 500, 1000];
  seats.forEach((s, i) => { if (i !== me && s.screen === screen && s.stands === 'free') { x.push(s.at[0], s.at[0] + s.at[2]); y.push(s.at[1], s.at[1] + s.at[3]); } });
  return { x, y };
}
const pull = (v: number, to: number[], reach: number) => { let best = v, d = reach; for (const t of to) if (Math.abs(t - v) < d) { d = Math.abs(t - v); best = t; } return best; };

/** A window moved so that its left and top are near `x` and `y`: whichever of its edges is nearest to a line takes hold. */
export function moved(at: At, x: number, y: number, on: { x: number[]; y: number[] }, reach = 14): At {
  const side = (v: number, size: number, to: number[]) => { const a = pull(v, to, reach), b = pull(v + size, to, reach) - size, da = Math.abs(a - v), db = Math.abs(b - v); return !db || (da && da <= db) ? a : b; };
  return [Math.round(clamp(side(x, at[2], on.x), 60 - at[2], 940)), Math.round(clamp(side(y, at[3], on.y), 0, 960)), at[2], at[3]];
}

/** A window sized by its lower right corner. */
export function sized(at: At, right: number, bottom: number, on: { x: number[]; y: number[] }, reach = 14): At {
  return [at[0], at[1], Math.round(clamp(pull(right, on.x, reach) - at[0], 120, 1000)), Math.round(clamp(pull(bottom, on.y, reach) - at[1], 120, 1000))];
}

/** The screens as they stand beside each other, in percent of the box round them. */
export function framed(areas: Area[]): { ratio: number; screens: { left: number; top: number; width: number; height: number }[] } {
  const l = Math.min(...areas.map(a => a[0])), t = Math.min(...areas.map(a => a[1])), r = Math.max(...areas.map(a => a[2])), b = Math.max(...areas.map(a => a[3]));
  const w = Math.max(1, r - l), h = Math.max(1, b - t);
  return { ratio: w / h, screens: areas.map(a => ({ left: (a[0] - l) / w * 100, top: (a[1] - t) / h * 100, width: (a[2] - a[0]) / w * 100, height: (a[3] - a[1]) / h * 100 })) };
}
