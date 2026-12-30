// Our own character: a boy in a short jacket or a girl in a long coat, always behind the dark glass with our mark's two lamps for eyes.
// The figures are made in Blender (public/hero/*.glb; the body underneath is VRoid's, given to everybody under CC0); here they get their colours.
import type { Mat, Model, V3 } from './model';

export const HERO = { build: ['him', 'her'], halo: ['yes', 'no'], ears: ['no', 'cat'] } as const;
export const HERO_INKS = ['main', 'suit', 'cloth', 'trim', 'lining', 'locks', 'light'] as const;
export type Hero = { [K in keyof typeof HERO]: (typeof HERO)[K][number] } & Record<(typeof HERO_INKS)[number], string>;
export const HIM: Hero = { build: 'him', halo: 'yes', ears: 'no', main: '#4b4a57', suit: '#35343f', cloth: '#dedbe4', trim: '#d8bd8a', lining: '#d2323c', locks: '#57525f', light: '#ff4a50' };
export const HER: Hero = { ...HIM, build: 'her', main: '#ebe8ef', suit: '#2b2a35', trim: '#d9b36c', locks: '#ddd8e4' };

export function soundHero(x: unknown): Hero {
  const h = (x && typeof x === 'object' ? x : {}) as Record<string, unknown>, base = h.build === 'her' ? HER : HIM, o: Record<string, string> = { ...base };
  for (const k of Object.keys(HERO) as (keyof typeof HERO)[]) if ((HERO[k] as readonly unknown[]).includes(h[k])) o[k] = h[k] as string;
  for (const k of HERO_INKS) if (typeof h[k] === 'string' && /^#[0-9a-f]{6}$/i.test(h[k] as string)) o[k] = h[k] as string;
  return o as Hero;
}
const rgb = (h: string): V3 => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255) as V3;

/** The figure in these colours; its points and pictures stay as they are, so a change costs nothing. */
export function dress(m: Model, h: Hero): Model {
  const ink = Object.fromEntries(HERO_INKS.map(k => [k, rgb(h[k])])) as Record<(typeof HERO_INKS)[number], V3>, cool: V3 = [0.64, 0.6, 0.76], cloth = { second: ink.trim, light: ink.light, line: 1, metal: 1 };
  const of = (x: Mat): Mat | null => {
    const n = (x.name ?? '').replace(/[:.]\d+$/, ''), hair = { ...x, second: ink.locks.map(v => Math.min(1, v * 1.25 + 0.3)) as V3, light: ink.light, both: true, line: 1, shade: [0.66, 0.6, 0.78] as V3 };
    if (n.startsWith('eye:')) return { ...x, face: n.slice(4), color: [1, 0.98, 0.94], glow: 1, near: 0.07, both: true, line: 0 };
    if (n === 'halo') return h.halo === 'no' ? null : { ...x, color: ink.light, glow: 0.75, gloss: 0.6, line: 0 };
    if (n === 'glow') return { ...x, color: ink.light, glow: 1, line: 0 };
    if (n === 'main') return { ...x, ...cloth, color: ink.main, gloss: 0.1, shade: cool };
    if (n === 'suit') return { ...x, ...cloth, color: ink.suit, gloss: 0.35, shade: cool };
    if (n === 'cloth') return { ...x, ...cloth, color: ink.cloth, shade: [0.72, 0.7, 0.84] };
    if (n === 'plate') return { ...x, ...cloth, color: ink.cloth, gloss: 0.6, shade: [0.7, 0.69, 0.82] };
    if (n === 'trim') return { ...x, ...cloth, color: ink.trim, metal: 2 };
    if (n === 'lining') return { ...x, ...cloth, color: ink.lining, line: 0, both: true, shade: [0.62, 0.42, 0.56] };
    if (n === 'glass') return { ...x, ...cloth, color: [0.115, 0.1, 0.14], gloss: 0.9 };
    if (n === 'hair:lock') return { ...hair, color: ink.locks };
    if (n === 'hair:streak') return { ...hair, color: ink.lining, second: [1, 0.72, 0.7] };
    if (n === 'hair:ears' || n === 'hair:ears_in') return h.ears === 'no' ? null : { ...hair, color: n === 'hair:ears' ? ink.locks : [0.98, 0.8, 0.82] };
    if (n.includes('Brow')) return { ...x, color: ink.locks, near: 0.03, line: 0 };
    if (n.includes('SKIN')) return { ...x, shade: [0.93, 0.7, 0.7], line: 1 };
    return { ...x, line: 0 };
  };
  return { ...m, mats: m.mats.map(of).filter(x => x !== null) };
}
