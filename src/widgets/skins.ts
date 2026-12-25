import type { SkinId, Spec } from './spec';

/**
 * How a widget's card is made. `glass` lays the desktop's own picture, blurred, under the card: a
 * window cannot see through itself to what is behind it, and a still picture costs nothing to keep.
 */
export type Skin = { bg: string; ink: string; soft: string; acc: string; track: string; radius: number; edge?: string; font?: string; glass?: boolean; liquid?: boolean; bare?: boolean; caps?: boolean };
const ROUND = '"Segoe UI Variable Display","Segoe UI",system-ui,sans-serif', SERIF = 'Georgia,"Times New Roman",serif', MONO = '"Cascadia Mono",Consolas,monospace';
export const SKIN: Record<SkinId, Skin> = {
  // the ecosystem's own glass, as it is set in Appearance; its colours come with it (glass.tsx)
  liquid: { bg: 'none', ink: 'var(--ink)', soft: 'var(--ink2)', acc: 'var(--acc2)', track: 'rgb(var(--fill) / .16)', radius: 30, glass: true, liquid: true },
  frost: { bg: 'rgb(255 255 255 / .66)', ink: '#15161a', soft: 'rgb(21 22 26 / .68)', acc: '#b0211f', track: 'rgb(0 0 0 / .13)', radius: 24, edge: 'inset 0 1px 0 rgb(255 255 255 / .6),inset 0 0 0 1px rgb(255 255 255 / .22)', glass: true },
  smoke: { bg: 'rgb(22 23 28 / .56)', ink: '#f6f6f8', soft: 'rgb(246 246 248 / .7)', acc: '#ff8a80', track: 'rgb(255 255 255 / .16)', radius: 24, edge: 'inset 0 1px 0 rgb(255 255 255 / .16),inset 0 0 0 1px rgb(255 255 255 / .08)', glass: true },
  snow: { bg: '#fdfdfd', ink: '#1b1b1f', soft: '#6c6c73', acc: '#d3322c', track: '#e8e8ec', radius: 24 },
  night: { bg: '#17171a', ink: '#f7f7f8', soft: '#a3a3ab', acc: '#ff6961', track: '#323238', radius: 24 },
  moon: { bg: 'linear-gradient(160deg,#2a2627,#1b1819)', ink: '#efe8da', soft: '#ab9f93', acc: '#ea6a66', track: '#40393a', radius: 20, edge: 'inset 0 1px 0 rgb(255 255 255 / .09)' },
  dusk: { bg: 'linear-gradient(155deg,#33285f,#863f6d 58%,#c4573f)', ink: '#fff', soft: 'rgb(255 255 255 / .86)', acc: '#ffd08a', track: 'rgb(255 255 255 / .25)', radius: 24 },
  ocean: { bg: 'linear-gradient(170deg,#1b4f9c,#2a6cae)', ink: '#fff', soft: 'rgb(255 255 255 / .88)', acc: '#ffe08a', track: 'rgb(255 255 255 / .25)', radius: 24 },
  forest: { bg: 'linear-gradient(160deg,#15352b,#22513d)', ink: '#eef7ee', soft: '#adc9b6', acc: '#8fe388', track: 'rgb(255 255 255 / .15)', radius: 24 },
  paper: { bg: '#fbf1b8', ink: '#352d16', soft: '#6b5f38', acc: '#a83f22', track: 'rgb(53 45 22 / .16)', radius: 6 },
  press: { bg: '#f4efe4', ink: '#1c1a16', soft: '#5f594d', acc: '#96231c', track: 'rgb(28 26 22 / .16)', radius: 3, font: SERIF },
  term: { bg: 'rgb(9 13 11 / .94)', ink: '#8df5a9', soft: '#54a86c', acc: '#8df5a9', track: '#1f3527', radius: 8, font: MONO, edge: 'inset 0 0 0 1px #234130' },
  lcd: { bg: 'linear-gradient(180deg,#b9c4a4,#a9b592)', ink: '#1e2419', soft: '#424b38', acc: '#1e2419', track: 'rgb(30 36 25 / .16)', radius: 12, font: MONO, edge: 'inset 0 2px 5px rgb(0 0 0 / .28),inset 0 0 0 3px #3a3d38' },
  neon: { bg: '#0f0d1d', ink: '#f3eeff', soft: '#a497d2', acc: '#ff4fd8', track: '#2a2446', radius: 20, edge: 'inset 0 0 0 1px #4a3a8c' },
  candy: { bg: 'linear-gradient(160deg,#ffe3ec,#e4e0ff)', ink: '#3a2c5a', soft: '#6c5d8e', acc: '#b52f6e', track: 'rgb(58 44 90 / .13)', radius: 34, font: ROUND },
  bare: { bg: 'transparent', ink: '#fff', soft: 'rgb(255 255 255 / .85)', acc: '#ffd9d6', track: 'rgb(255 255 255 / .3)', radius: 0, bare: true },
};
/** How round a widget is: controls are rounder than any card, unless their skin has corners. */
export const radiusOf = (s: Spec, glass: boolean) => { const r = dress(s, glass).radius; return (s.size === 'c' || s.size === 'b') && r >= 12 ? 36.5 : r; };
/**
 * What a widget really wears. Under liquid glass every card is of that glass; under a theme none is, and one that was made of glass is cut
 * from the theme's own stone.
 */
const STONE: Skin = { bg: 'var(--sheen),var(--grain-img),var(--stone)', ink: 'var(--ink)', soft: 'var(--ink2)', acc: 'var(--acc2)', track: 'var(--sunk)', radius: 24, edge: 'inset 0 0 0 1px var(--line),inset 0 1px 0 var(--rim-hi)' };
export const dress = (s: Pick<Spec, 'skin'>, glass: boolean): Skin => (SKIN[s.skin].bare ? SKIN[s.skin] : glass ? SKIN.liquid : s.skin === 'liquid' ? STONE : SKIN[s.skin]);
export const FONT: Record<string, string> = { display: 'var(--font-display)', serif: SERIF, mono: MONO, round: ROUND, thin: '"Segoe UI Variable Display Light","Segoe UI Light","Segoe UI",sans-serif' };
