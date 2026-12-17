// What can be drawn on a screenshot, kept as a list of shapes in the picture's own pixels, so every
// step can be taken back and the saved picture is as sharp as the one it was made from.

export type Pt = [number, number];
export type Box = { x: number; y: number; w: number; h: number };
export type Ink = 'red' | 'black' | 'white';
export type Tool = 'arrow' | 'box' | 'pen' | 'text' | 'hide' | 'crop';
export type Shape =
  | { t: 'arrow'; a: Pt; b: Pt; ink: Ink; w: number }
  | { t: 'box'; r: Box; ink: Ink; w: number }
  | { t: 'pen'; p: Pt[]; ink: Ink; w: number }
  | { t: 'text'; at: Pt; s: string; ink: Ink; w: number }
  | { t: 'hide'; r: Box }
  | { t: 'crop'; r: Box };

export const INKS: Record<Ink, string> = { red: '#e0262d', black: '#121011', white: '#ffffff' };
/** Letters for a stroke this wide. */
export const letter = (w: number) => Math.round(w * 5.5);
const FONT = '"Segoe UI Variable Display","Segoe UI",system-ui,sans-serif';

export const boxOf = (a: Pt, b: Pt): Box => ({ x: Math.min(a[0], b[0]), y: Math.min(a[1], b[1]), w: Math.abs(a[0] - b[0]), h: Math.abs(a[1] - b[1]) });
/** In whole pixels and inside the picture. */
export function inside(r: Box, w: number, h: number): Box {
  const x = Math.max(0, Math.floor(r.x)), y = Math.max(0, Math.floor(r.y));
  return { x, y, w: Math.max(0, Math.min(w, Math.ceil(r.x + r.w)) - x), h: Math.max(0, Math.min(h, Math.ceil(r.y + r.h)) - y) };
}
/** Shift held: an arrow keeps to eighths of a turn, a box is a square. */
export function straight(a: Pt, b: Pt, tool: Tool): Pt {
  const dx = b[0] - a[0], dy = b[1] - a[1];
  if (tool === 'arrow') {
    const turn = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4), len = Math.hypot(dx, dy);
    return [a[0] + Math.cos(turn) * len, a[1] + Math.sin(turn) * len];
  }
  const side = Math.max(Math.abs(dx), Math.abs(dy));
  return [a[0] + (dx < 0 ? -side : side), a[1] + (dy < 0 ? -side : side)];
}
/** Too small to have been meant. */
export function nothing(s: Shape, k: number): boolean {
  if (s.t === 'arrow') return Math.hypot(s.a[0] - s.b[0], s.a[1] - s.b[1]) < 6 * k;
  if (s.t === 'text') return !s.s.trim();
  if (s.t === 'pen') return s.p.length < 2;
  return s.r.w < 4 * k || s.r.h < 4 * k;
}
/** The last crop is the one that counts. */
export const cropOf = (shapes: Shape[], w: number, h: number): Box => {
  for (let i = shapes.length - 1; i >= 0; i--) { const s = shapes[i]; if (s.t === 'crop') return inside(s.r, w, h); }
  return { x: 0, y: 0, w, h };
};

/**
 * Covers a part so that nothing can be worked out of it. An ordinary mosaic of small letters can be
 * turned back into them by trying letters until their mosaic is the same; these blocks are taller
 * than a line of text is, and each is off by a little at random.
 */
export function cover(px: Uint8ClampedArray, w: number, h: number, random: () => number = Math.random): number {
  const size = Math.max(16, Math.round(Math.min(w, h) / 3));
  for (let by = 0; by < h; by += size) for (let bx = 0; bx < w; bx += size) {
    const ex = Math.min(w, bx + size), ey = Math.min(h, by + size);
    let r = 0, g = 0, b = 0, n = 0;
    for (let y = by; y < ey; y += 2) for (let x = bx; x < ex; x += 2) { const i = (y * w + x) * 4; r += px[i]; g += px[i + 1]; b += px[i + 2]; n++; }
    const off = (random() - 0.5) * 36;
    r = r / n + off; g = g / n + off; b = b / n + off;
    for (let y = by; y < ey; y++) for (let x = bx; x < ex; x++) { const i = (y * w + x) * 4; px[i] = r; px[i + 1] = g; px[i + 2] = b; px[i + 3] = 255; }
  }
  return size;
}

type Ctx = CanvasRenderingContext2D;
/** A thin edge of the other end of the scale, so that a red or black line shows on any ground. */
function edged(c: Ctx, ink: Ink, w: number, draw: () => void) {
  c.lineJoin = c.lineCap = 'round';
  c.strokeStyle = ink === 'black' ? 'rgb(255 255 255 / .55)' : ink === 'white' ? 'rgb(0 0 0 / .5)' : 'rgb(255 255 255 / .6)';
  c.lineWidth = w + Math.max(1.5, w * 0.4);
  draw();
  c.strokeStyle = INKS[ink];
  c.lineWidth = w;
  draw();
}

/** One shape onto the picture. */
export function paint(c: Ctx, s: Shape, seed = 1) {
  c.save();
  if (s.t === 'box') {
    edged(c, s.ink, s.w, () => { c.beginPath(); c.roundRect(s.r.x, s.r.y, s.r.w, s.r.h, Math.min(s.w * 1.6, s.r.w / 2, s.r.h / 2)); c.stroke(); });
  } else if (s.t === 'arrow') {
    const len = Math.hypot(s.b[0] - s.a[0], s.b[1] - s.a[1]), turn = Math.atan2(s.b[1] - s.a[1], s.b[0] - s.a[0]);
    const head = Math.min(s.w * 4.2, len * 0.5);
    const wing = (d: number): Pt => [s.b[0] - Math.cos(turn + d) * head, s.b[1] - Math.sin(turn + d) * head];
    edged(c, s.ink, s.w, () => {
      c.beginPath();
      c.moveTo(...s.a); c.lineTo(...s.b);
      c.moveTo(...wing(0.55)); c.lineTo(...s.b); c.lineTo(...wing(-0.55));
      c.stroke();
    });
  } else if (s.t === 'pen') {
    edged(c, s.ink, s.w, () => {
      c.beginPath();
      c.moveTo(...s.p[0]);
      // through the middle of each pair of points, bent at the points: a hand's line without its corners
      for (let i = 1; i < s.p.length - 1; i++) c.quadraticCurveTo(...s.p[i], (s.p[i][0] + s.p[i + 1][0]) / 2, (s.p[i][1] + s.p[i + 1][1]) / 2);
      c.lineTo(...s.p[s.p.length - 1]);
      c.stroke();
    });
  } else if (s.t === 'text') {
    const size = letter(s.w);
    c.font = `650 ${size}px ${FONT}`;
    c.textBaseline = 'top';
    c.lineJoin = 'round';
    s.s.split('\n').forEach((line, i) => {
      const y = s.at[1] + i * size * 1.25;
      c.strokeStyle = s.ink === 'black' ? 'rgb(255 255 255 / .85)' : s.ink === 'white' ? 'rgb(0 0 0 / .6)' : 'rgb(255 255 255 / .85)';
      c.lineWidth = Math.max(2, size * 0.16);
      c.strokeText(line, s.at[0], y);
      c.fillStyle = INKS[s.ink];
      c.fillText(line, s.at[0], y);
    });
  } else if (s.t === 'hide') {
    const r = inside(s.r, c.canvas.width, c.canvas.height);
    if (r.w && r.h) {
      const d = c.getImageData(r.x, r.y, r.w, r.h);
      // the same every time it is painted, or it would flicker while the next shape is drawn
      let n = seed * 7919;
      cover(d.data, r.w, r.h, () => { n = (n * 16807) % 2147483647; return n / 2147483647; });
      c.putImageData(d, r.x, r.y);
    }
  }
  c.restore();
}
