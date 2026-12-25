// What the notch wears over its material: a pattern, an edge, a glow, a typeface and the way it moves.
// Plus the ready looks to start from. One place, so the notch and its small pictures in Settings agree.
import './ndress.css';
import type { CSSProperties } from 'react';
import type { Look } from './look';

export const EDGES = ['line', 'accent', 'duo', 'double', 'under'] as const;
export const PATTERNS = ['none', 'stars', 'aurora', 'dawn', 'waves', 'dots', 'grid', 'carbon', 'scan'] as const;
export const SPRINGS = ['normal', 'calm', 'springy', 'snap'] as const;
export const FACES = ['', 'mono', 'serif', 'tech', 'soft'] as const;
export type Edge = (typeof EDGES)[number];
export type Pattern = (typeof PATTERNS)[number];
export type SpringId = (typeof SPRINGS)[number];
export type Face = (typeof FACES)[number];

/** Every one of these ships with Windows. */
export const FACE: Record<Face, string> = {
  '': '', mono: '"Cascadia Mono",Consolas,ui-monospace,monospace', serif: 'Georgia,Cambria,serif',
  tech: 'Bahnschrift,"Segoe UI Variable Text",sans-serif', soft: '"Trebuchet MS","Segoe UI",sans-serif',
};
export const SPRING: Record<SpringId, { type: 'spring'; stiffness: number; damping: number; mass: number }> = {
  normal: { type: 'spring', stiffness: 520, damping: 42, mass: 0.9 },
  calm: { type: 'spring', stiffness: 230, damping: 32, mass: 1 },
  springy: { type: 'spring', stiffness: 480, damping: 24, mass: 0.9 },
  snap: { type: 'spring', stiffness: 1100, damping: 66, mass: 0.8 },
};
const has = <T extends string>(l: readonly T[], v: unknown, d: T): T => (l.includes(v as T) ? (v as T) : d);
export const springOf = (l: Look) => SPRING[has(SPRINGS, l.notchSpring, 'normal')];
export const decoClass = (l: Look) => `ndeco p-${has(PATTERNS, l.notchPattern, 'none')} e-${has(EDGES, l.notchEdge, 'line')}`;
export const glowOf = (l: Look) => Math.min(1, Math.max(0, Number(l.notchGlow) || 0));
/** The resting notch's least width; 0 is as wide as what it shows. */
export const widthOf = (l: Look) => { const w = Number(l.notchWidth) || 0; return w ? Math.min(360, Math.max(90, w)) : 0; };
/** Light from under the notch, in the accent; nothing at 0, so the shadows it is added to stay as they are. */
export function glowShadow(l: Look) {
  const g = glowOf(l);
  return g ? `0 0 ${Math.round(10 + 26 * g)}px ${Math.round(-2 + 3 * g)}px color-mix(in srgb,var(--acc) ${Math.round(25 + 60 * g)}%,transparent)` : '0 0 #0000';
}
/** The variables the sheets read (ndress.css and notch.css). `light`: the notch is a pale material. */
export function dressVars(l: Look, light: boolean): CSSProperties {
  const face = FACE[has(FACES, l.notchFace, '')], w = widthOf(l);
  return {
    '--n-glow': glowShadow(l), '--npat': light ? 'rgb(60 40 45 / .16)' : 'rgb(255 255 255 / .13)', '--nbase': light ? '#f6f2ef' : l.notchColor || '#0b0809',
    ...(l.notchColor ? { '--n-own': l.notchColor } : {}),
    ...(face ? { '--font': face } : {}), ...(w ? { '--n-w': `${w}px` } : {}),
  } as CSSProperties;
}
export const paleNotch = (l: Look) => l.notch === 'card' || l.notch === 'paper';

/** All a ready look decides; each says every one, so nothing of the one tried before stays behind. */
export const DRESS_KEYS = ['notch', 'notchColor', 'notchRadius', 'notchScale', 'place', 'tabsPlace', 'idleShow', 'notchEdge', 'notchGlow', 'notchPattern', 'notchSpring', 'notchFace', 'notchWidth'] as const;
type Dress = Pick<Look, (typeof DRESS_KEYS)[number]>;
const BASE: Dress = { notch: 'pill', notchColor: '', notchRadius: 18, notchScale: 1, place: 'top', tabsPlace: 'inside', idleShow: 'clock', notchEdge: 'line', notchGlow: 0, notchPattern: 'none', notchSpring: 'normal', notchFace: '', notchWidth: 0 };
const of = (id: string, name: string, d: Partial<Dress>) => ({ id, name, look: { ...BASE, ...d } });
export const NOTCH_LOOKS = [
  of('onyx', 'Onyx', {}),
  of('paper-moon', 'Paper Moon', { notch: 'card', place: 'island' }),
  of('clearwater', 'Clearwater', { notch: 'perch', place: 'island', notchRadius: 22, tabsPlace: 'top' }),
  of('planetarium', 'Planetarium', { notchPattern: 'stars', notchColor: '#0c0e1c', notchRadius: 22, notchFace: 'soft' }),
  of('ember', 'Ember', { notchPattern: 'dawn', notchEdge: 'under', notchGlow: 0.35 }),
  of('halo', 'Halo', { place: 'island', notchRadius: 24, notchEdge: 'accent', notchGlow: 0.7, idleShow: 'moon' }),
  of('aurora', 'Aurora', { place: 'island', notchRadius: 26, notchPattern: 'aurora', notchEdge: 'duo', notchSpring: 'calm' }),
  of('blueprint', 'Blueprint', { notchColor: '#0d1c33', notchPattern: 'grid', notchFace: 'mono', notchRadius: 10, notchSpring: 'snap' }),
  of('phosphor', 'Phosphor', { notchColor: '#07120b', notchPattern: 'scan', notchFace: 'mono', notchRadius: 10, notchEdge: 'under' }),
  of('carbon', 'Carbon', { notchColor: '#141416', notchPattern: 'carbon', notchFace: 'tech', notchRadius: 12, notchSpring: 'snap' }),
  of('tide', 'Tide', { notchColor: '#0f1f24', notchPattern: 'waves', notchRadius: 20, notchSpring: 'calm' }),
  of('perforated', 'Perforated', { notchColor: '#1c1719', notchPattern: 'dots', notchRadius: 14 }),
  of('ticket', 'Ticket', { notch: 'paper', place: 'island', notchRadius: 10, notchPattern: 'dots', notchFace: 'serif', idleShow: 'date' }),
  of('letterhead', 'Letterhead', { notch: 'card', notchFace: 'serif', notchEdge: 'under', idleShow: 'date', notchWidth: 220 }),
  of('graph', 'Graph Paper', { notch: 'paper', notchPattern: 'grid', notchFace: 'mono', notchRadius: 12 }),
  of('jelly', 'Jelly', { place: 'island', notchRadius: 32, notchColor: '#2a1320', notchSpring: 'springy', notchGlow: 0.25, notchFace: 'soft' }),
  of('bead', 'Bead', { place: 'island', notchRadius: 32, idleShow: 'moon', notchSpring: 'springy' }),
  of('marquee', 'Marquee', { notchWidth: 320, idleShow: 'date', notchFace: 'tech', notchEdge: 'double', notchRadius: 16 }),
  of('neon', 'Neon Sign', { place: 'island', notchColor: '#0d0713', notchEdge: 'double', notchGlow: 1, notchFace: 'tech', notchRadius: 20 }),
  of('icebound', 'Icebound', { notch: 'frost', place: 'island', notchRadius: 24, notchEdge: 'duo' }),
  of('window', 'Window Pane', { notch: 'glass', place: 'island', notchRadius: 14, notchSpring: 'calm' }),
  of('burgundy', 'Burgundy', { notchColor: '#2e1113', notchFace: 'serif', notchRadius: 18, notchEdge: 'under' }),
  of('low-orbit', 'Low Orbit', { place: 'bottom', notchRadius: 22, notchPattern: 'stars', notchSpring: 'springy' }),
  of('hairline', 'Hairline', { notch: 'minimal', notchRadius: 10 }),
];
export type NotchLook = (typeof NOTCH_LOOKS)[number];
/** The ready look being worn, if nothing of it was changed since. */
export const worn = (l: Look, among: readonly NotchLook[] = NOTCH_LOOKS) => among.find(p => DRESS_KEYS.every(k => (l[k] ?? BASE[k]) === p.look[k]))?.id ?? '';
