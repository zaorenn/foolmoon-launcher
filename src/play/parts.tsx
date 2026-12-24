// What MoonPlay's pages share: the shapes the engine sends (src-tauri/src/play), numbers in words, and a picture that comes when it is seen.
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang } from '../ui/bridge';
import * as i18n from '../i18n/play/main';

export const L = lang();
export const T = i18n.T[L];
export const LOC = L === 'tr' ? 'tr-TR' : 'en-GB';

export type Game = { id: string; name: string; store: string; installed: boolean; size: number; minutes: number; last: number; page: string; unsure: boolean };
export type Price = { shop: string; title: string; now: number; was: number; off: number; cur: string; here: number | null; url: string; until: number; us: boolean };
export type Wish = { name: string; steam: string; art: string; target: number | null; best: Price | null };
export type Lib = { games: Game[]; naming: number; now: { id: string; name: string; since: number } | null; week: number[]; recent: Record<string, number>; hidden: string[]; fav: string[]; wish: Wish[]; copies: boolean; shared: boolean; friends: boolean };
export type Load = { id: string; name: string; store: string; total: number; done: number; state: string; about: boolean };
/** A game to look at: one of the library, one from the shops, or both. */
export type Look = { name: string; steam: string; art: string; game?: Game };

export const span = (m: number) => (m < 60 ? T.mins(Math.round(m)) : T.hours((m / 60).toLocaleString(LOC, { maximumFractionDigits: m < 6000 ? 1 : 0 })));
export const size = (b: number) => { const u = ['KB', 'MB', 'GB', 'TB']; let n = b / 1024, i = 0; while (n >= 1000 && i < 3) { n /= 1024; i++; } return `${n.toLocaleString(LOC, { maximumFractionDigits: n < 10 ? 1 : 0 })} ${u[i]}`; };
export const money = (n: number, cur: string) => { try { return n.toLocaleString(LOC, { style: 'currency', currency: cur, currencyDisplay: 'narrowSymbol' }); } catch { return `${n.toFixed(2)} ${cur}`; } };
/** A price in one's own money; "≈" says that the shop asks for another one. */
export const cost = (p: Price, home: string) => (p.now === 0 ? T.free : p.here === null ? money(p.now, p.cur) : (p.cur === home ? '' : '≈ ') + money(p.here, home));
export const day = (secs: number) => new Date(secs * 1000).toLocaleDateString(LOC, { day: 'numeric', month: 'long', ...(new Date(secs * 1000).getFullYear() === new Date().getFullYear() ? {} : { year: 'numeric' }) });
export const since = (secs: number) => { const a = new Date(secs * 1000), b = new Date(); a.setHours(0, 0, 0, 0); b.setHours(0, 0, 0, 0); const n = Math.round((+b - +a) / 864e5); return n <= 0 ? T.today : n === 1 ? T.yesterday : n < 30 ? T.ago(n) : day(secs); };
export const steamOf = (g: Game) => (g.store === 'Steam' ? g.id.slice(6) : '');

/* pictures: asked for a few at a time, the ones seen last first, and kept while the window is open */
const have = new Map<string, string | null>();
const queue: { key: string; ask: () => Promise<string | null>; to: Set<(s: string | null) => void> }[] = [];
let busy = 0;
function next() {
  while (busy < 6 && queue.length) {
    const q = queue.pop()!;
    if (!q.to.size) continue;
    busy++;
    q.ask().catch(() => null).then(s => { have.set(q.key, s); if (have.size > 900) have.delete(have.keys().next().value!); q.to.forEach(f => f(s)); }).finally(() => { busy--; next(); });
  }
}
function want(key: string, ask: () => Promise<string | null>, got: (s: string | null) => void) {
  let q = queue.find(x => x.key === key);
  if (!q) queue.push(q = { key, ask, to: new Set() });
  q.to.add(got);
  next();
  return () => { q.to.delete(got); };
}
/** A cover: of a library's game by its id, of a shop's by its address. Without one, the name stands there. */
export function Art({ id, url, name }: { id?: string; url?: string; name: string }) {
  const key = id || url || '';
  const [src, setSrc] = useState(() => have.get(key) ?? null);
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (have.has(key)) { setSrc(have.get(key)!); return; }
    setSrc(null);
    if (!key) return;
    let off = () => {};
    const see = new IntersectionObserver(e => { off(); off = e.some(x => x.isIntersecting) ? want(key, () => (id ? invoke<string | null>('play_cover', { id }) : invoke<string | null>('play_picture', { url })), s => { setSrc(s); see.disconnect(); }) : () => {}; }, { rootMargin: '300px' });
    see.observe(box.current!);
    return () => { see.disconnect(); off(); };
  }, [key, id, url]);
  return <span className="art" ref={box} data-none={src ? undefined : 1}>{src ? <img src={src} alt="" /> : <b aria-hidden="true">{name}</b>}</span>;
}
