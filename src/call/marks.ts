// What people in a call point at on a shared screen: a press is a ripple, a drag draws a line that glows and goes. A mark
// travels as shares of the picture (0 to 1), so it lands on the same spot on every screen. On the PC that shares, the same
// marks are drawn over the desktop itself (src-tauri/src/snap/marks.rs).

/** A piece of a mark: number, points, whether it is a press, whether it is done; `of` is whose screen it is on. */
export type Mark = { i: number; p: [number, number][]; of: string; ping?: boolean; end?: boolean };
export type Drawn = { who: string; name: string; hue: number; i: number; of: string; ping: boolean; pts: [number, number][]; born: number; at: number; ended: boolean };
export type Who = { id: string; name: string; hue: number };

export const STAYS = 2200, GOES = 700, LOST = 8000;
const MOST = 40, MOST_POINTS = 1600;

/** 1 while a mark is there, less while it goes, 0 once it is gone. */
export function strength(m: { at: number; ended: boolean; ping: boolean }, now: number) {
  return Math.max(0, Math.min(1, 1 - (now - m.at - (m.ended || m.ping ? STAYS : LOST)) / GOES));
}

/** What came over the line, made sure of: it is somebody else's page that sent it. */
export function mark(x: unknown): Mark | null {
  const m = x as Partial<Mark> | null;
  if (!m || typeof m !== 'object' || typeof m.of !== 'string' || !Number.isInteger(m.i) || !Array.isArray(m.p)) return null;
  const share = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : null);
  const p = m.p.slice(0, 64).flatMap(q => { const a = share(q?.[0]), b = share(q?.[1]); return a === null || b === null ? [] : [[a, b] as [number, number]]; });
  return { i: m.i!, of: m.of, p, ping: m.ping === true, end: m.end === true };
}

/** The marks that are there now. */
export class Marks {
  all: Drawn[] = [];
  /** Told when there is something to draw. */
  wake: () => void = () => {};

  add(who: Who, m: Mark, now = performance.now()) {
    let d = this.all.find(x => x.who === who.id && x.i === m.i && !x.ended);
    if (!d) {
      if (!m.p.length) return;
      d = { who: who.id, name: who.name, hue: who.hue, i: m.i, of: m.of, ping: !!m.ping, pts: [], born: now, at: now, ended: false };
      this.all = [...this.all.slice(-MOST + 1), d];
    }
    if (d.pts.length < MOST_POINTS) d.pts.push(...m.p);
    d.at = now;
    d.ended ||= !!m.end;
    this.wake();
  }

  /** Those on one person's screen, without the ones that are gone. */
  on(of: string, now: number) {
    this.all = this.all.filter(d => strength(d, now) > 0);
    return this.all.filter(d => d.of === of);
  }
}

/** Where a picture of `w` by `h` lies in a box when all of it is shown. */
export function fitted(w: number, h: number, bw: number, bh: number) {
  if (!w || !h || !bw || !bh) return { x: 0, y: 0, w: bw, h: bh };
  const s = Math.min(bw / w, bh / h);
  return { x: (bw - w * s) / 2, y: (bh - h * s) / 2, w: w * s, h: h * s };
}

/** Draws a mark; `r` is where the shared picture lies on the canvas. */
export function draw(c: CanvasRenderingContext2D, d: Drawn, r: { x: number; y: number; w: number; h: number }, now: number) {
  const a = strength(d, now), last = d.pts[d.pts.length - 1];
  if (!a || !last) return;
  const at = (p: [number, number]) => [r.x + p[0] * r.w, r.y + p[1] * r.h] as const;
  const ink = `hsl(${d.hue} 86% 58%)`, [x, y] = at(last);
  const dot = (rad: number, fill: string) => { c.beginPath(); c.arc(x, y, rad, 0, 7); c.fillStyle = fill; c.fill(); };
  c.save();
  c.lineCap = c.lineJoin = 'round';
  if (d.ping) {
    for (let n = 0; n < 3; n++) {
      const p = ((now - d.born) / 1000 - n * 0.22) / 0.95;
      if (p <= 0 || p >= 1) continue;
      c.globalAlpha = (1 - p) * a;
      c.beginPath(); c.arc(x, y, 6 + 30 * (1 - (1 - p) ** 3), 0, 7);
      c.strokeStyle = ink; c.lineWidth = 3 - 1.8 * p; c.stroke();
    }
    c.globalAlpha = a;
    dot(8, '#fff'); dot(6, ink);
  } else {
    c.globalAlpha = a;
    c.beginPath();
    d.pts.forEach((p, i) => { const [px, py] = at(p); if (i) c.lineTo(px, py); else c.moveTo(px, py); });
    if (d.pts.length === 1) c.lineTo(x, y);
    c.shadowColor = ink; c.shadowBlur = 9; c.strokeStyle = ink; c.lineWidth = 4.5; c.stroke();
    c.shadowBlur = 0; c.strokeStyle = 'rgb(255 255 255 / .72)'; c.lineWidth = 1.6; c.stroke();
    if (!d.ended) dot(4.5, '#fff');
  }
  if (d.name) {
    c.globalAlpha = a;
    c.font = '600 12px "Segoe UI Variable Text","Segoe UI",sans-serif';
    c.textBaseline = 'middle';
    const w = c.measureText(d.name).width + 14;
    c.beginPath(); c.roundRect(x + 11, y + 10, w, 20, 10); c.fillStyle = ink; c.fill();
    // green, yellow and cyan are too light for white letters
    c.fillStyle = d.hue > 35 && d.hue < 195 ? '#000' : '#fff'; c.fillText(d.name, x + 18, y + 20.5);
  }
  c.restore();
}
