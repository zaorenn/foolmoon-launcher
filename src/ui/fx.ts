// The notch's animations: what is drawn round it to music and to a voice, on a beat, while a charger is plugged in, and the line that
// shows a voice while dictating. Everything is painted by the functions here, on a canvas the caller owns, so the small pictures in
// Settings (settings/fxlab.tsx) and the notch itself (notch/fxlayer.tsx) are the same drawing. Nothing in here keeps a timer.
import type { Look } from './look';

export const MUSIC = ['off', 'crown', 'tide', 'orbit', 'sparks', 'echo', 'strings'] as const;
export const BEAT = ['off', 'ring', 'sweep', 'skyline', 'burst'] as const;
export const CHARGE = ['off', 'fill', 'stream', 'comet', 'moon', 'pulse'] as const;
export const VOICE = ['wave', 'bars', 'silk', 'beads', 'needle', 'orbit'] as const;
export const WAIT = ['scan', 'dots', 'weave', 'moon'] as const;
export const OPEN = ['today', 'drop', 'bloom', 'unroll', 'focus', 'swing'] as const;
export const TURN = ['today', 'lift', 'flip', 'zoom', 'melt'] as const;
export type Music = (typeof MUSIC)[number];
export type Beat = (typeof BEAT)[number];
export type Charge = (typeof CHARGE)[number];
export type Voice = (typeof VOICE)[number];
export type Wait = (typeof WAIT)[number];
export type Fx = {
  music: Music; beat: Beat; charge: Charge; open: (typeof OPEN)[number]; turn: (typeof TURN)[number];
  /** The voice's line, what is drawn round the notch meanwhile, and what is shown while the words are worked out. */
  voice: Voice; around: Music; wait: Wait;
  /** How strong (0.4…1.6) and how fast (0.5…2) everything is; a new music effect with every song. */
  power: number; speed: number; mix: boolean;
  /** Two colours; empty is the accent, or the song's own colour. */
  ink: string; ink2: string;
};
/** The notch as it is without Luna. */
export const FX: Fx = { music: 'off', beat: 'off', charge: 'off', open: 'today', turn: 'today', voice: 'wave', around: 'off', wait: 'scan', power: 1, speed: 1, mix: false, ink: '', ink2: '' };
const one = <T extends string>(l: readonly T[], v: unknown, d: T): T => (l.includes(v as T) ? (v as T) : d);
const num = (v: unknown, a: number, b: number, d: number) => (typeof v === 'number' && isFinite(v) ? Math.min(b, Math.max(a, v)) : d);
const col = (v: unknown) => (typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v) ? v : '');
/** What is set, with every wrong value put right; without Luna the notch as it always was. */
/** `notch` and `voice`: whether those animations can be used here (Luna, or their day has come). */
export function fxOf(l: Pick<Look, 'fx'>, notch: boolean, voice = notch): Fx {
  if (!(notch || voice) || !l.fx) return FX;
  const { voice: v, around, wait, ...rest } = l.fx, f = { ...(notch ? l.fx : { power: rest.power, speed: rest.speed, ink: rest.ink, ink2: rest.ink2 }), ...(voice ? { voice: v, around, wait } : { voice: undefined, around: undefined, wait: undefined }) } as Partial<Fx>;
  return { music: one(MUSIC, f.music, 'off'), beat: one(BEAT, f.beat, 'off'), charge: one(CHARGE, f.charge, 'off'), open: one(OPEN, f.open, 'today'), turn: one(TURN, f.turn, 'today'), voice: one(VOICE, f.voice, 'wave'), around: one(MUSIC, f.around, 'off'), wait: one(WAIT, f.wait, 'scan'), power: num(f.power, 0.4, 1.6, 1), speed: num(f.speed, 0.5, 2, 1), mix: f.mix === true, ink: col(f.ink), ink2: col(f.ink2) };
}
/** The effect of this song, when every song has its own. */
export const mixed = (song: string): Music => { let h = 7; for (const c of song) h = (h * 31 + c.charCodeAt(0)) >>> 0; return MUSIC[1 + (h % (MUSIC.length - 1))]; };

/* ---- what is heard ---- */

export const PAST = 64;
/** Loudness made smooth, its last moments, and the beats in it. One per sound; `hear` it each time it is drawn. */
export class Ear {
  t = 0; lv = 0; past = new Float32Array(PAST);
  /** 1 on a beat and down to 0 within half a second; how many there were. */
  hit = 0; hits = 0;
  private slow = 0; private rest = 0; private step = 0;
  hear(loud: number, dt: number) {
    const d = Math.min(0.1, Math.max(0, dt)), v = Math.min(1, Math.max(0, loud));
    this.t += d;
    // up at once, down slowly, as an ear takes it
    this.lv += (v - this.lv) * (1 - Math.exp(-d * (v > this.lv ? 26 : 7)));
    this.slow += (v - this.slow) * (1 - Math.exp(-d * 1.6));
    this.rest -= d;
    this.hit = Math.max(0, this.hit - d * 2.2);
    if (v > 0.16 && v > this.slow * 1.28 + 0.05 && this.rest <= 0) { this.hit = 1; this.hits++; this.rest = 0.24; }
    for (this.step += d; this.step >= 1 / 40; this.step -= 1 / 40) { this.past.copyWithin(1, 0); this.past[0] = this.lv; }
  }
  /** Still moving, or can the drawing stop? */
  get live() { return this.lv > 0.012 || this.hit > 0.01 || this.past[PAST - 1] > 0.02; }
}

/* ---- the shape the drawing goes round ---- */

export type Box = { x: number; y: number; w: number; h: number; r: number; /** Its top is the screen's edge: nothing is drawn there. */ flat?: boolean };
type G = CanvasRenderingContext2D;
type Ink = { a: string; b: string };
const TAU = Math.PI * 2;
/** Along the outline from the top left down, along the bottom and up the right side, 0…1: the place and the way out of it. */
function edge(b: Box, k: number): [number, number, number, number] {
  // a notch that stands free has round corners at its top as well
  const r = Math.min(b.r, b.h / 2, b.w / 2), arc = (Math.PI / 2) * r, top = b.flat ? 0 : r, up = b.flat ? 0 : arc, side = Math.max(0, b.h - r - top), base = b.w - 2 * r, all = 2 * (side + arc + up) + base;
  let d = Math.min(1, Math.max(0, k)) * all;
  if (d < up) { const a = -Math.PI / 2 - d / r; return [b.x + r + Math.cos(a) * r, b.y + r + Math.sin(a) * r, Math.cos(a), Math.sin(a)]; }
  d -= up;
  if (d < side) return [b.x, b.y + top + d, -1, 0];
  d -= side;
  if (d < arc) { const a = Math.PI - d / r; return [b.x + r + Math.cos(a) * r, b.y + b.h - r + Math.sin(a) * r, Math.cos(a), Math.sin(a)]; }
  d -= arc;
  if (d < base) return [b.x + r + d, b.y + b.h, 0, 1];
  d -= base;
  if (d < arc) { const a = Math.PI / 2 - d / r; return [b.x + b.w - r + Math.cos(a) * r, b.y + b.h - r + Math.sin(a) * r, Math.cos(a), Math.sin(a)]; }
  d -= arc;
  if (d <= side || !up) return [b.x + b.w, b.y + b.h - r - d, 1, 0];
  const a = -Math.min(arc, d - side) / r;
  return [b.x + b.w - r + Math.cos(a) * r, b.y + r + Math.sin(a) * r, Math.cos(a), Math.sin(a)];
}
function outline(g: G, b: Box, out = 0) {
  const x = b.x - out, y = b.flat ? b.y : b.y - out, w = b.w + 2 * out, h = b.h + (b.flat ? out : 2 * out), r = Math.min(b.r + out, h / 2, w / 2);
  g.beginPath();
  if (b.flat) { g.moveTo(x, y); g.lineTo(x, y + h - r); g.arcTo(x, y + h, x + r, y + h, r); g.lineTo(x + w - r, y + h); g.arcTo(x + w, y + h, x + w, y + h - r, r); g.lineTo(x + w, y); }
  else g.roundRect(x, y, w, h, r);
}
/** The loudness a place hears: the middle hears now, the ends what was a moment ago, each with a tremble of its own. */
const band = (e: Ear, k: number, i: number) => {
  const off = Math.abs(k - 0.5) * 2, was = e.past[Math.min(PAST - 1, Math.round(off * 22))];
  return was * (0.45 + 0.55 * Math.abs(Math.sin(i * 2.399 + e.t * (3.1 + (i % 5) * 0.7)))) * (1 - off * 0.35);
};
const both = (g: G, b: Box, c: Ink) => { const s = g.createLinearGradient(b.x, 0, b.x + b.w, 0); s.addColorStop(0, c.b); s.addColorStop(0.5, c.a); s.addColorStop(1, c.b); return s; };

/* ---- music and voice, round the notch ---- */

/** `power` is the reach; nothing is drawn while it is quiet. */
export function paintMusic(g: G, kind: Music, b: Box, e: Ear, c: Ink, power: number) {
  if (kind === 'off' || (e.lv < 0.01 && e.past[PAST - 1] < 0.02)) return;
  g.save();
  const reach = 22 * power, ink = both(g, b, c);
  if (kind === 'crown') {
    // a comb of short strokes standing out of the edge
    const n = Math.round((b.w + b.h * 2) / 7);
    g.strokeStyle = ink; g.lineWidth = 2.6; g.lineCap = 'round';
    g.beginPath();
    for (let i = 0; i <= n; i++) {
      const k = i / n, [x, y, dx, dy] = edge(b, k), l = band(e, k, i) * reach;
      if (l < 0.8) continue;
      g.moveTo(x + dx * 5, y + dy * 5); g.lineTo(x + dx * (5 + l), y + dy * (5 + l));
    }
    g.stroke();
  } else if (kind === 'tide') {
    // three waters lapping out from under it, the nearest the strongest
    for (let q = 2; q >= 0; q--) {
      g.beginPath();
      const n = 72;
      for (let i = 0; i <= n; i++) {
        const k = i / n, [x, y, dx, dy] = edge(b, k), ends = Math.sin(Math.PI * k) ** 0.6;
        const l = (0.55 + 0.45 * Math.sin(k * (9 + q * 4) + e.t * (2.2 - q * 0.5) * (q % 2 ? -1 : 1))) * e.past[Math.min(PAST - 1, q * 5)] * reach * (0.62 + q * 0.34) * ends;
        if (i) g.lineTo(x + dx * l, y + dy * l); else g.moveTo(x, y);
      }
      g.closePath();
      g.globalAlpha = [0.9, 0.5, 0.28][q]; g.fillStyle = q === 1 ? c.b : ink; g.fill();
    }
  } else if (kind === 'orbit') {
    // two lights running round the edge, faster and longer the louder it is
    for (const q of [0, 1]) {
      const at = (e.t * 0.16 + 0.5 * q) % 1, tail = 0.05 + e.lv * 0.26, n = 26;
      g.lineCap = 'round'; g.strokeStyle = q ? c.b : c.a;
      for (let i = 0; i < n; i++) {
        const [x1, y1, dx, dy] = edge(b, (at - (tail * i) / n + 2) % 1), [x2, y2, ex, ey] = edge(b, (at - (tail * (i + 1)) / n + 2) % 1);
        if (Math.abs(x1 - x2) + Math.abs(y1 - y2) > 60) continue;
        const f = 1 - i / n;
        g.globalAlpha = f * f * Math.min(1, 0.35 + e.lv * 1.2); g.lineWidth = 1 + 3.4 * f * power * (0.5 + e.lv);
        g.beginPath(); g.moveTo(x1 + dx * 4, y1 + dy * 4); g.lineTo(x2 + ex * 4, y2 + ey * 4); g.stroke();
      }
    }
  } else if (kind === 'sparks') {
    // each spark has its own place, moment and speed; the sound decides how many of them are lit
    const n = 54;
    for (let i = 0; i < n; i++) {
      const own = (i * 0.61803) % 1, life = (e.t * (0.5 + own * 0.5) + i * 0.377) % 1, loud = e.past[Math.min(PAST - 1, Math.round(life * 24))];
      if (loud < own * 0.8 || loud < 0.03) continue;
      const [x, y, dx, dy] = edge(b, (i * 0.7548) % 1), far = 4 + life * reach * (0.8 + own), sway = Math.sin(e.t * 2 + i) * 4 * life;
      g.globalAlpha = (1 - life) ** 1.4; g.fillStyle = i % 3 ? c.a : c.b;
      g.beginPath(); g.arc(x + dx * far + dy * sway, y + dy * far + dx * sway, (1.7 + own * 2) * (1 - life * 0.55), 0, TAU); g.fill();
    }
  } else if (kind === 'echo') {
    // the notch's own outline, again and again, each as thick as it was loud when it left
    for (let q = 0; q < 5; q++) {
      const life = (e.t * 0.7 + q / 5) % 1, loud = e.past[Math.min(PAST - 1, Math.round(life * 40))];
      if (loud < 0.03) continue;
      g.globalAlpha = (1 - life) ** 1.6 * Math.min(1, loud * 2.4); g.strokeStyle = q % 2 ? c.b : ink; g.lineWidth = 0.8 + loud * 2.6;
      outline(g, b, 2 + life * reach * 1.15); g.stroke();
    }
  } else {
    // strings under it, plucked by the sound
    for (let q = 0; q < 4; q++) {
      const y = b.y + b.h + 6 + q * 5.2 * power, loud = e.past[Math.min(PAST - 1, q * 4)];
      g.globalAlpha = 0.9 - q * 0.19; g.strokeStyle = q % 2 ? c.b : ink; g.lineWidth = 1.5;
      g.beginPath();
      for (let i = 0; i <= 60; i++) {
        const k = i / 60, x = b.x + b.r * 0.6 + k * (b.w - b.r * 1.2), l = Math.sin(Math.PI * k) * Math.sin(k * Math.PI * (3 + q * 2)) * Math.sin(e.t * (15 + q * 4)) * loud * 7 * power;
        if (i) g.lineTo(x, y + l); else g.moveTo(x, y + l);
      }
      g.stroke();
    }
  }
  g.restore();
}

/** One beat: `k` runs from 0 to 1. `seed` tells one beat from the next. */
export function paintBeat(g: G, kind: Beat, b: Box, k: number, seed: number, c: Ink, power: number) {
  if (kind === 'off' || k <= 0 || k >= 1) return;
  const out = 1 - (1 - k) ** 3, gone = (1 - k) ** 1.5;
  g.save();
  if (kind === 'ring') {
    g.globalAlpha = gone; g.strokeStyle = both(g, b, c); g.lineWidth = 1 + 4 * gone * power;
    outline(g, b, 1 + out * 34 * power); g.stroke();
  } else if (kind === 'sweep') {
    // a blade of light over the notch itself, from the side the last one ended on
    outline(g, b); g.clip();
    const way = seed % 2 ? 1 - out : out, x = b.x - 60 + way * (b.w + 120), s = g.createLinearGradient(x - 46, 0, x + 46, 30);
    s.addColorStop(0, 'transparent'); s.addColorStop(0.5, c.a); s.addColorStop(1, 'transparent');
    g.globalAlpha = 0.6 * gone * Math.min(1.4, power); g.fillStyle = s; g.fillRect(b.x, b.y, b.w, b.h);
  } else if (kind === 'skyline') {
    // a row of towers under it that rise and sink back
    const n = Math.max(6, Math.floor(b.w / 9)), up = Math.sin(Math.PI * Math.min(1, k * 1.25)) ** 0.8;
    g.fillStyle = both(g, b, c); g.globalAlpha = Math.min(1, gone * 1.8);
    for (let i = 0; i < n; i++) {
      const own = Math.abs(Math.sin((i + 1) * 12.9898 + seed * 4.1)), l = up * (5 + own * 24) * power * Math.sin((Math.PI * (i + 0.5)) / n);
      g.beginPath(); g.roundRect(b.x + ((i + 0.18) * b.w) / n, b.y + b.h + 4, (b.w / n) * 0.64, Math.max(0.1, l), 1.5); g.fill();
    }
  } else {
    for (let i = 0; i < 26; i++) {
      const own = Math.abs(Math.sin(i * 7.13 + seed * 3.7)), [x, y, dx, dy] = edge(b, (i + own * 0.8) / 27), far = 3 + out * (14 + own * 30) * power;
      g.globalAlpha = gone; g.strokeStyle = i % 2 ? c.a : c.b; g.lineWidth = 2 * gone + 0.4; g.lineCap = 'round';
      g.beginPath(); g.moveTo(x + dx * far, y + dy * far); g.lineTo(x + dx * (far + 7 * gone + 1), y + dy * (far + 7 * gone + 1)); g.stroke();
    }
  }
  g.restore();
}

/** The charger went in: 2.8 s over the closed notch, `k` from 0 to 1, with how full the battery is (0…1) in the middle. */
export const CHARGE_MS = 2800;
export function paintCharge(g: G, kind: Charge, b: Box, k: number, full: number, c: Ink, ground: string, words: string, font: string) {
  if (kind === 'off' || k <= 0 || k >= 1) return;
  const inn = Math.min(1, k / 0.12), off = Math.min(1, (1 - k) / 0.14), run = Math.min(1, k / 0.6), to = full * (1 - (1 - run) ** 3), t = (k * CHARGE_MS) / 1000;
  g.save();
  g.globalAlpha = Math.min(inn, off);
  g.save();
  outline(g, b); g.clip();
  g.fillStyle = ground; g.fillRect(b.x, b.y, b.w, b.h);
  const mid = b.y + b.h / 2, cx = b.x + b.w / 2;
  if (kind === 'fill') {
    const x = b.x + b.w * to;
    g.fillStyle = both(g, { ...b, w: Math.max(1, b.w * to) }, { a: c.a, b: c.b });
    g.beginPath(); g.moveTo(b.x, b.y);
    for (let i = 0; i <= 16; i++) { const y = b.y + (b.h * i) / 16; g.lineTo(x + Math.sin(i * 0.7 + t * 7) * 3.2 * (1 - run * 0.6), y); }
    g.lineTo(b.x, b.y + b.h); g.closePath(); g.globalAlpha *= 0.8; g.fill();
  } else if (kind === 'stream') {
    for (let i = 0; i < 46; i++) {
      const own = (i * 0.618) % 1, life = (t * (0.7 + own * 0.6) + own * 3) % 1, side = i % 2 ? 1 : -1, x = cx + side * (1 - life ** 1.6) * (b.w / 2), y = mid + Math.sin(i * 2.4) * (b.h / 2 - 5) * (1 - life * 0.85);
      g.globalAlpha = Math.min(inn, off) * Math.sin(Math.PI * life); g.fillStyle = i % 3 ? c.a : c.b;
      g.beginPath(); g.roundRect(x - 4 - own * 4, y - 0.9, 8 + own * 8, 1.8, 1); g.fill();
    }
  } else if (kind === 'moon') {
    // the moon wanes to nothing and grows to as full as the battery is
    const R = b.h * 0.3, x = b.x + b.h * 0.72;
    g.fillStyle = c.b; g.globalAlpha *= 0.28; g.beginPath(); g.arc(x, mid, R, 0, TAU); g.fill();
    g.globalAlpha = Math.min(inn, off); g.fillStyle = c.a;
    g.beginPath(); g.arc(x, mid, R, -Math.PI / 2, Math.PI / 2); g.ellipse(x, mid, Math.abs(1 - 2 * to) * R, R, 0, Math.PI / 2, -Math.PI / 2, to < 0.5); g.fill();
    g.fillStyle = c.a; g.globalAlpha *= 0.9; g.beginPath(); g.roundRect(b.x + b.h * 1.25, b.y + b.h - 4, Math.max(0, (b.w - b.h * 1.9) * to), 1.8, 1); g.fill();
  } else if (kind === 'pulse') {
    g.strokeStyle = both(g, b, c); g.lineWidth = 1.8; g.lineJoin = 'round'; g.beginPath();
    const head = run * b.w;
    for (let i = 0; i <= b.w; i += 2) { if (i > head) break; const p = (i % 58) / 58, l = p > 0.36 && p < 0.44 ? -0.32 : p >= 0.44 && p < 0.52 ? 0.36 : p >= 0.52 && p < 0.58 ? -0.12 : 0; const y = b.y + b.h * 0.78 + l * b.h * 0.55; if (i) g.lineTo(b.x + i, y); else g.moveTo(b.x, y); }
    g.stroke();
  }
  g.restore();
  if (kind === 'comet') {
    const n = 40; g.lineCap = 'round'; g.strokeStyle = c.a;
    for (let i = 0; i < n; i++) { const p = run - i * 0.011; if (p <= 0) break; const [x, y] = edge(b, p), [x2, y2] = edge(b, Math.max(0, p - 0.011)), f = 1 - i / n; g.globalAlpha = f * f * off; g.lineWidth = 0.8 + 4 * f; g.beginPath(); g.moveTo(x, y); g.lineTo(x2, y2); g.stroke(); }
    g.globalAlpha = 0.5 * off; g.lineWidth = 1.4; g.strokeStyle = c.b; g.beginPath();
    for (let i = 0; i <= 60; i++) { const [x, y] = edge(b, (run * i) / 60); if (i) g.lineTo(x, y); else g.moveTo(x, y); }
    g.stroke();
  }
  // the figure, in the ink that stands on the ground
  g.globalAlpha = Math.min(inn, off);
  g.font = `600 ${Math.max(9, Math.min(14, b.h * 0.42))}px ${font}`; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillStyle = words;
  g.fillText(`${Math.round(to * 100)}%`, cx + (kind === 'moon' ? b.h * 0.3 : 0), mid + 0.5);
  g.restore();
}

/* ---- dictation ---- */

/** The voice as a line `w` by `h`, newest on the right. */
export function paintVoice(g: G, kind: Voice, w: number, h: number, e: Ear, c: Ink, words: string, power: number) {
  const mid = h / 2, at = (k: number) => e.past[Math.min(PAST - 1, Math.round((1 - k) * 46))] * Math.min(1.25, power), s = g.createLinearGradient(0, 0, w, 0);
  s.addColorStop(0, words); s.addColorStop(0.45, c.a); s.addColorStop(1, c.b);
  g.save();
  g.fillStyle = s; g.strokeStyle = s; g.lineCap = 'round';
  if (kind === 'wave') {
    // the notch's own: one smooth shape, mirrored about its middle
    const l = (k: number) => (0.05 + 0.95 * Math.min(1, at(k))) * Math.sin(Math.PI * k) * (0.74 + 0.26 * Math.sin(k * 17 - e.t * 6.5)) * (mid - 1.5);
    g.beginPath();
    for (let i = 0; i <= 60; i++) { const k = i / 60; if (i) g.lineTo(k * w, mid - l(k)); else g.moveTo(0, mid - l(0)); }
    for (let i = 60; i >= 0; i--) g.lineTo((i / 60) * w, mid + l(i / 60));
    g.closePath(); g.fill();
  } else if (kind === 'bars') {
    const n = Math.floor(w / 5);
    for (let i = 0; i < n; i++) { const k = i / (n - 1), l = Math.max(1.1, Math.min(mid, at(k) * mid * 1.15)); g.beginPath(); g.roundRect(i * 5 + 1, mid - l, 2.6, l * 2, 1.3); g.fill(); }
  } else if (kind === 'silk') {
    for (let q = 0; q < 4; q++) {
      g.globalAlpha = 0.95 - q * 0.2; g.lineWidth = 1.5; g.beginPath();
      for (let i = 0; i <= 80; i++) { const k = i / 80, y = mid + Math.sin(k * (8 + q * 2.4) - e.t * (4.4 - q * 0.7) + q * 1.1) * (0.06 + at(0.45 + k * 0.55)) * (mid - 1.5) * Math.sin(Math.PI * k) * (1 - q * 0.13); if (i) g.lineTo(k * w, y); else g.moveTo(0, y); }
      g.stroke();
    }
  } else if (kind === 'beads') {
    const n = Math.floor(w / 9);
    for (let i = 0; i < n; i++) { const k = i / (n - 1), r = 1.2 + Math.min(1, at(k)) * 3.1; g.globalAlpha = 0.45 + 0.55 * Math.min(1, at(k) * 1.6); g.beginPath(); g.arc(i * 9 + 4.5, mid - Math.sin(i * 0.9 - e.t * 5) * at(k) * (mid - 5), r, 0, TAU); g.fill(); }
  } else if (kind === 'needle') {
    g.lineWidth = 1.6; g.lineJoin = 'round'; g.beginPath();
    const n = Math.floor(w / 4);
    for (let i = 0; i <= n; i++) { const k = i / n, y = mid + (i % 2 ? 1 : -1) * Math.min(1, at(k) * 1.15) * (mid - 1.5); if (i) g.lineTo(k * w, y); else g.moveTo(0, y); }
    g.stroke();
  } else {
    // FoolMoon's own: a moon in the middle, and rings that the voice sends round it
    const x = w / 2, R = 3 + e.lv * 3;
    g.fillStyle = c.a; g.beginPath(); g.arc(x, mid, R, 0, TAU); g.fill();
    for (let q = 0; q < 7; q++) { const l = e.past[Math.min(PAST - 1, q * 6)], rx = R + 9 + q * (w / 2 - 14) / 7; g.globalAlpha = (0.2 + 0.8 * Math.min(1, l * 1.5)) * (1 - q * 0.09); g.lineWidth = 0.8 + l * 2.2; g.strokeStyle = q % 2 ? c.b : c.a; for (const d of [-1, 1]) { g.beginPath(); g.ellipse(x, mid, rx, 2 + l * (mid - 3), 0, d > 0 ? -0.9 : Math.PI - 0.9, d > 0 ? 0.9 : Math.PI + 0.9); g.stroke(); } }
  }
  g.restore();
}
/** While the words are worked out: `t` in seconds. */
export function paintWait(g: G, kind: Wait, w: number, h: number, t: number, c: Ink) {
  const mid = h / 2;
  g.save();
  if (kind === 'dots') {
    for (let i = 0; i < 5; i++) { const l = Math.max(0, Math.sin(t * 4.6 - i * 0.62)); g.globalAlpha = 0.35 + 0.65 * l; g.fillStyle = i % 2 ? c.b : c.a; g.beginPath(); g.arc(w / 2 + (i - 2) * 13, mid - l * (mid - 5), 2.8, 0, TAU); g.fill(); }
  } else if (kind === 'weave') {
    for (const q of [0, 1]) { g.strokeStyle = q ? c.b : c.a; g.lineWidth = 1.7; g.beginPath(); for (let i = 0; i <= 80; i++) { const k = i / 80, y = mid + Math.sin(k * 15 - t * 5 + q * Math.PI) * (mid - 4) * Math.sin(Math.PI * k); if (i) g.lineTo(k * w, y); else g.moveTo(0, y); } g.stroke(); }
  } else if (kind === 'moon') {
    for (let i = 0; i < 7; i++) {
      const p = (((t * 0.55 - i / 7) % 1) + 1) % 1, f = p < 0.5 ? p * 2 : 2 - p * 2, x = w / 2 + (i - 3) * 16, R = 4.4;
      g.globalAlpha = 0.25; g.fillStyle = c.b; g.beginPath(); g.arc(x, mid, R, 0, TAU); g.fill();
      g.globalAlpha = 1; g.fillStyle = c.a; g.beginPath(); g.arc(x, mid, R, -Math.PI / 2, Math.PI / 2); g.ellipse(x, mid, Math.abs(1 - 2 * f) * R, R, 0, Math.PI / 2, -Math.PI / 2, f < 0.5); g.fill();
    }
  } else {
    const x = ((t * 0.75) % 1.4) - 0.2, s = g.createLinearGradient((x - 0.25) * w, 0, (x + 0.25) * w, 0);
    s.addColorStop(0, 'transparent'); s.addColorStop(0.5, c.a); s.addColorStop(1, 'transparent'); g.fillStyle = s; g.beginPath(); g.roundRect(0, mid - 1.5, w, 3, 1.5); g.fill();
  }
  g.restore();
}

/** A song that is not there, for the pictures in Settings: a beat on every second quarter with a tune over it. */
export const songAt = (t: number) => { const b = (t * 2.1) % 1, q = (t * 1.05) % 1; return Math.min(1, 0.14 + 0.62 * Math.exp(-b * 6) + 0.22 * Math.exp(-q * 5) + 0.14 * Math.abs(Math.sin(t * 3.3) * Math.sin(t * 7.1))); };
/** Somebody speaking who is not there. */
export const speechAt = (t: number) => { const w = Math.sin(t * 1.7) + Math.sin(t * 2.9 + 1); return w < -0.7 ? 0.03 : Math.min(1, 0.18 + 0.7 * Math.abs(Math.sin(t * 6.3) * Math.sin(t * 9.7 + 2)) + 0.12 * Math.abs(Math.sin(t * 23))); };
