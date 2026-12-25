export type Box = { x: number; y: number; w: number; h: number };
const GAP = 14, EDGE = 10;

/** Where a card of this size goes beside `b`: below it, else above, else to its right or left, and never out of the window. */
export function placed(b: Box, w: number, h: number, W: number, H: number): { x: number; y: number } {
  const inX = (x: number) => Math.round(Math.max(EDGE, Math.min(x, W - w - EDGE)));
  const inY = (y: number) => Math.round(Math.max(EDGE, Math.min(y, H - h - EDGE)));
  if (b.y + b.h + GAP + h + EDGE <= H) return { x: inX(b.x), y: Math.round(b.y + b.h + GAP) };
  if (b.y - GAP - h >= EDGE) return { x: inX(b.x), y: Math.round(b.y - GAP - h) };
  if (b.x + b.w + GAP + w + EDGE <= W) return { x: Math.round(b.x + b.w + GAP), y: inY(b.y) };
  if (b.x - GAP - w >= EDGE) return { x: Math.round(b.x - GAP - w), y: inY(b.y) };
  // a large thing fills the window: the card goes inside it, at its end
  return { x: inX(b.x + b.w - w - GAP), y: inY(b.y + b.h - h - GAP) };
}
