// The FoolMoon mark in pieces, cut from the one drawing the icons are made of (kit/icons/launcher.svg), so the
// pet, the first run and the logo are the same character. The eyes and the line in the bar stay out: they are live.
import big from '../../crates/foolmoon-core/kit/icons/launcher.svg?raw';
import { coatOf, wearMark } from './logowear';
import type { Resolved } from './material';
import small from '../../crates/foolmoon-core/kit/icons/launcher-small.svg?raw';

/** The eyes and the line in the bar, which are live, in the same material. */
export const markInks = (x: Pick<Resolved, 'material' | 'tokens'>) => { const c = coatOf(x); return { eyes: c?.eyes ?? EYE.fill, line: c?.line ?? LINE.fill, halo: x.tokens.accent }; };

const uri = (svg: string) => 'data:image/svg+xml,' + encodeURIComponent(svg.replace('width="512" height="512"', 'width="1024" height="1024"'));
/** The mark as a picture `size` pixels large, in the material the windows wear. */
export const markFor = (x: Pick<Resolved, 'material' | 'tokens'>, size: number) => uri(wearMark(size <= 36 ? small : big, coatOf(x), size));

export type Pieces = { back: string; moon: string; front: string; bar: string; star: string };
/** The moon's centre in the drawing's 128-unit box. */
export const MX = 64, MY = 60;
export const EYE = { x: [54.5, 73.5], y: 52.5, w: 6, h: 13, fill: '#FFF6F2' };
export const LINE = { x: 64, y: 92.5, w: 34, h: 5.5, fill: '#F0444A' };

const cut = new Map<string, Pieces>();
/** `bare`: without the bar, for a pet that already sits in the notch. */
export function pieces(bare = false, x?: Pick<Resolved, 'material' | 'tokens'>): Pieces {
  const key = `${bare}${x?.material}${x?.tokens.accent}${x?.tokens.ink1}`, hit = cut.get(key);
  if (hit) return hit;
  const doc = new DOMParser().parseFromString(wearMark(bare ? small : big, x ? coatOf(x) : null, 0), 'image/svg+xml');
  const root = doc.documentElement;
  root.setAttribute('viewBox', '0 0 128 128');
  if (bare) {
    root.querySelector('#notch')?.remove();
    root.querySelectorAll('mask rect').forEach(r => r.remove());
    root.querySelector('#under path')?.setAttribute('d', 'M0 0H128V128H0Z');
  }
  root.querySelector('#eyes')?.remove();
  root.querySelector('#line')?.remove();
  const parts = [...root.children].filter(e => e.tagName !== 'defs' && e.tagName !== 'mask');
  const kind = (e: Element): keyof Pieces => (e.id === 'spark' ? 'star' : e.id === 'moon-body' ? 'moon' : e.id === 'orbit-front' ? 'front' : e.id === 'notch' ? 'bar' : 'back');
  const only = (k: keyof Pieces) => {
    const gone = parts.filter(e => kind(e) !== k), was = gone.map(e => e.nextSibling);
    gone.forEach(e => e.remove());
    const s = uri(new XMLSerializer().serializeToString(root));
    for (let i = gone.length - 1; i >= 0; i--) root.insertBefore(gone[i], was[i]);
    return s;
  };
  const out = { back: only('back'), moon: only('moon'), front: only('front'), bar: only('bar'), star: only('star') };
  if (cut.size > 6) cut.clear();
  cut.set(key, out);
  return out;
}

export type MarkPics = Record<keyof Pieces, HTMLImageElement>;
/** The pieces as pictures a canvas can draw. */
export async function markPics(): Promise<MarkPics> {
  const p = pieces();
  const all = await Promise.all((Object.keys(p) as (keyof Pieces)[]).map(async k => { const i = new Image(); i.src = p[k]; await i.decode().catch(() => {}); return [k, i] as const; }));
  return Object.fromEntries(all) as MarkPics;
}

const clamp = (v: number) => Math.min(1, Math.max(0, v));
const out3 = (v: number) => 1 - (1 - clamp(v)) ** 3;
const back = (v: number) => { const k = clamp(v) - 1; return 1 + 2.4 * k * k * k + 1.4 * k * k; };
export type MarkFrame = {
  /** ms since it began to come up; Infinity when it is all there */ t: number;
  /** how open the eyes are, and where they look (−1…1) */ open: number; lx: number; ly: number;
  /** the line in the bar, 0…1: how far the setup has come */ line: number;
  /** a wave through it, 0…1, or −1 */ wave: number;
  /** the pointer rests on it, 0…1 */ near: number;
  /** asleep, its bar is there before the ring and the star: how lit the line in it is, 0…1 */ bar?: number;
};
/** Draws the mark into a square of `px` pixels, its moon in the middle. */
export function paintMark(g: CanvasRenderingContext2D, pics: MarkPics, px: number, f: MarkFrame) {
  const u = px / 128;
  const wave = f.wave >= 0 ? Math.sin(f.wave * Math.PI) : 0;
  const piece = (img: HTMLImageElement, alpha: number, scale: number, turn = 0, cx = MX, cy = MY) => {
    if (alpha <= 0) return;
    g.save();
    g.globalAlpha = Math.min(1, alpha);
    g.translate(cx * u, cy * u); g.rotate(turn); g.scale(scale, scale); g.translate(-cx * u, -cy * u);
    g.drawImage(img, 0, 0, px, px);
    g.restore();
  };
  const body = out3(f.t / 1300), orbit = out3((f.t - 700) / 900), star = (f.t - 1350) / 520;
  const s = 1 + 0.03 * wave + 0.02 * f.near;
  g.save();
  g.translate(0, (64 - MY) * u);
  g.translate(MX * u, MY * u); g.scale(s, s); g.translate(-MX * u, -MY * u);
  piece(pics.back, body, 0.86 + 0.14 * body);
  piece(pics.moon, body, 0.86 + 0.14 * body, (1 - body) * -0.5);
  if (f.open > 0.02) {
    g.fillStyle = EYE.fill;
    const h = Math.max(2.2, EYE.h * f.open);
    for (const x of EYE.x) { g.beginPath(); g.roundRect((x + f.lx * 4 - EYE.w / 2) * u, (EYE.y + f.ly * 3.4 - h / 2) * u, EYE.w * u, h * u, Math.min(EYE.w, h) / 2 * u); g.fill(); }
  }
  piece(pics.front, orbit, 1);
  const bar = f.bar === undefined ? orbit : 1;
  piece(pics.bar, bar, 1);
  const w = LINE.w * Math.max(0.17, f.line) * bar;
  g.globalAlpha = f.bar ?? orbit; g.fillStyle = LINE.fill;
  g.beginPath(); g.roundRect((LINE.x - w / 2) * u, (LINE.y - LINE.h / 2) * u, w * u, LINE.h * u, LINE.h / 2 * u); g.fill();
  g.globalAlpha = 1;
  if (star > 0) piece(pics.star, clamp(star * 3), Math.max(0.01, back(star)) * (1 + 0.35 * wave + 0.12 * f.near), (1 - clamp(star)) * -1.2 + wave * 0.5, 108.76, 40.07);
  g.restore();
}
