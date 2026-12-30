// A pet drawn by hand comes to life by itself: the page it is drawn on has places for arms, ears, feet and a tail, and what is drawn in
// a place becomes a part that turns about its own joint (made.ts moves them). Framework-free.

/** The drawing's own box, as in made.ts: 128 across with room above for ears and hats. */
export const BOX = { x: -6, y: -17, w: 140 } as const;
export const LAYERS = ['body', 'el', 'er', 'al', 'ar', 'fl', 'fr', 'tail'] as const;
export type Layer = (typeof LAYERS)[number];
export type Layers = Partial<Record<Layer, string>>;
/** Where each part is drawn: left, top, right, bottom in the drawing's box. What lies in none of them is the body. */
export const PLACES: Record<Exclude<Layer, 'body'>, [number, number, number, number]> = {
  el: [6, -17, 62, 30], er: [66, -17, 122, 30], al: [-6, 60, 29, 100], ar: [99, 60, 134, 86], tail: [97, 88, 134, 123], fl: [30, 107, 62, 123], fr: [66, 107, 96, 123],
};
export function placeOf(x: number, y: number): Layer {
  for (const [k, [a, b, c, d]] of Object.entries(PLACES)) if (x >= a && x < c && y >= b && y < d) return k as Layer;
  return 'body';
}
/** Which part each pixel of an RGBA picture `n` across belongs to, as one picture for every part that has something in it. A part keeps a
    little of the body beside its joint, so that no gap opens when it turns. */
export function split(px: Uint8ClampedArray, n: number): Map<Layer, Uint8ClampedArray> {
  const out = new Map<Layer, Uint8ClampedArray>(), k = BOX.w / n, count = new Map<Layer, number>();
  const put = (l: Layer, i: number) => { let o = out.get(l); if (!o) out.set(l, o = new Uint8ClampedArray(px.length)); o.set(px.subarray(i, i + 4), i); count.set(l, (count.get(l) ?? 0) + 1); };
  for (let i = 0; i < px.length; i += 4) {
    if (!px[i + 3]) continue;
    const p = i / 4, x = BOX.x + (p % n + 0.5) * k, y = BOX.y + (Math.floor(p / n) + 0.5) * k, l = placeOf(x, y);
    put(l, i);
    if (l !== 'body') { const cx = Math.min(96, Math.max(32, x)), cy = Math.min(105, Math.max(33, y)); if (Math.hypot(cx - x, cy - y) < 5) put('body', i); }
  }
  // a stray dot is no arm: it stays with the body
  for (const [l, c] of count) if (l !== 'body' && c < n * n * 0.0006) { const from = out.get(l)!, to = out.get('body') ?? new Uint8ClampedArray(px.length); for (let i = 0; i < from.length; i += 4) if (from[i + 3]) to.set(from.subarray(i, i + 4), i); out.set('body', to); out.delete(l); }
  return out;
}
