// The FoolMoon mark in the material the windows are made of: the same character, cut out of glass, porcelain, steel, paper or
// grain, in the accent's own colour. Each material changes the drawing a little too: how round its bar is, how sharp its star.
import { fromLch, hexOf, hexRgb, toLch, type MaterialId, type Resolved } from './material';

type Lch = [number, number, number];
const RED = toLch(hexRgb('#DB3036')!);
type Star = 'moon' | 'fat' | 'cut' | 'thin';
type Coat = {
  /** The bar's corners against its height, 0.5 is a pill; the star's shape. */
  bar: number; star: Star;
  /** The stops of what the light falls on: the crescent, the thin ring, the orbit, the star. */
  body: string[]; ring: string[]; orbit: string[]; spark: string[];
  /** The face and the bar, their strength (1 is solid), the bar's rim, the eyes and the line in the bar. */
  face: string[]; clear: number; slab: string[]; rim: string[]; eyes: string; line: string;
  /** Laid over it: film specks, brushed lines, fibres; a shine across the face. */
  skin?: 'film' | 'brushed' | 'fibre'; shine?: number;
};

/** What the mark wears; nothing for the drawing as it is: moonstone in FoolMoon's own red. */
export function coatOf(x: Pick<Resolved, 'material' | 'tokens'>): Coat | null {
  const a = toLch(hexRgb(x.tokens.accent)!), t = x.tokens, m: MaterialId = x.material;
  const plain = x.tokens.accent.toLowerCase() === '#db3036';
  if (m === 'moonstone' && plain) return null;
  // a colour of the red drawing, said in the accent: as far from it as it was from the red
  const c = (l: number, k: number, turn = 0) => hexOf(fromLch([l, Math.max(0, (a[1] / RED[1]) * k), a[2] + turn] as Lch));
  const L = Math.min(0.8, Math.max(0.5, a[0]));
  const grey = (l: number, k = 0.008) => hexOf(fromLch([l, k, a[2]] as Lch));
  const own: Coat = {
    bar: 0.5, star: 'moon', body: [c(L + 0.17, 0.15), c(L + 0.02, 0.2), c(L - 0.2, 0.15)], ring: [c(L + 0.26, 0.11), c(L + 0.14, 0.17), c(L - 0.04, 0.19)], orbit: [c(L - 0.18, 0.15), c(L, 0.2), c(L + 0.14, 0.16)], spark: [c(L + 0.18, 0.14), c(L + 0.06, 0.19)],
    face: [grey(0.25, 0.02), grey(0.18, 0.012), grey(0.14, 0.01)], clear: 1, slab: [grey(0.24, 0.018), grey(0.17, 0.01)], rim: [c(L + 0.1, 0.17), c(L - 0.18, 0.15)], eyes: '#FFF6F2', line: c(L + 0.06, 0.2),
  };
  switch (m) {
    case 'glass': case 'crystal': { const top = m === 'crystal' ? c(L + 0.18, 0.12) : '#ffffff'; return { ...own, bar: 0.5, star: 'fat', body: [m === 'crystal' ? c(L + 0.2, 0.12) : c(L + 0.3, 0.07), c(L + 0.08, 0.17), c(L - 0.06, 0.2)], ring: ['#ffffff', c(L + 0.24, 0.1), c(L + 0.06, 0.18)], orbit: [c(L, 0.18), c(L + 0.12, 0.16), top], spark: [top, c(L + 0.1, 0.17)],
      face: m === 'crystal' ? [c(0.5, 0.1), c(0.36, 0.1), c(0.27, 0.08)] : [c(0.36, 0.06), c(0.24, 0.05), c(0.18, 0.04)], clear: m === 'crystal' ? 0.82 : 0.6, slab: [c(0.44, 0.08), c(0.26, 0.06)], rim: [top, c(L + 0.04, 0.18)], shine: 0.62 }; }
    case 'frost': return { ...own, star: 'fat', body: [c(L + 0.2, 0.08), c(L + 0.1, 0.12), c(L - 0.04, 0.13)], ring: [c(L + 0.28, 0.05), c(L + 0.2, 0.08), c(L + 0.06, 0.12)], orbit: [c(L - 0.04, 0.12), c(L + 0.1, 0.12), c(L + 0.22, 0.07)], spark: [c(L + 0.26, 0.05), c(L + 0.12, 0.12)],
      face: [grey(0.4, 0.02), grey(0.32, 0.02), grey(0.26, 0.018)], clear: 0.86, slab: [grey(0.4, 0.02), grey(0.3, 0.02)], rim: [c(L + 0.24, 0.06), c(L, 0.12)], skin: 'fibre' };
    case 'obsidian': return { ...own, bar: 0.34, star: 'thin', body: [c(L + 0.24, 0.12), c(L + 0.06, 0.2), c(L - 0.06, 0.2), c(L - 0.34, 0.1)], face: ['#1b181a', '#0b090a', '#050405'], slab: ['#1d1a1c', '#060506'], shine: 0.34 };
    case 'ceramic': return { ...own, star: 'fat', body: [c(L + 0.12, 0.17), c(L + 0.03, 0.2), c(L - 0.06, 0.19)], ring: ['#ffffff', '#f3ece8', '#d5cac5'], orbit: [c(L - 0.08, 0.18), c(L, 0.2), c(L + 0.08, 0.18)], spark: [c(L + 0.1, 0.17), c(L, 0.2)],
      face: ['#ffffff', '#f1ebe7', '#d6ccc7'], slab: ['#ffffff', '#ddd4cf'], rim: ['#ffffff', '#bdb1ab'], eyes: '#2a2022', line: c(Math.min(L, 0.58), 0.2), shine: 0.7 };
    case 'titanium': return { ...own, bar: 0.2, star: 'cut', body: ['#f0f1f3', '#a9adb3', '#6a6e75', '#9da1a8'], ring: ['#ffffff', '#b9bdc3', '#73777e'], orbit: ['#6d7178', '#c3c7cc', '#f2f3f5'], spark: [c(L + 0.12, 0.17), c(L, 0.2)],
      face: ['#3b3e43', '#26282c', '#17181b'], slab: ['#4a4d53', '#25272b'], rim: ['#d9dce0', '#6d7178'], line: c(L + 0.06, 0.2), skin: 'brushed' };
    case 'paper': return { ...own, bar: 0.16, star: 'cut', body: [c(L, 0.18), c(L, 0.18)], ring: [t.ink1, t.ink1], orbit: [c(L - 0.03, 0.17), c(L - 0.03, 0.17)], spark: [c(L, 0.18), c(L, 0.18)],
      face: ['#fbf6ea', '#f3ecdc', '#eae1cd'], slab: ['#fbf6ea', '#efe6d3'], rim: [t.ink1, t.ink1], eyes: '#2b2420', line: c(Math.min(L, 0.56), 0.18), skin: 'fibre' };
    case 'grain': return { ...own, star: 'thin', body: [c(L + 0.2, 0.13, 0.22), c(L + 0.05, 0.21, 0.1), c(L - 0.16, 0.18), c(0.2, 0.07)], ring: [c(L + 0.28, 0.09, 0.25), c(L, 0.19), c(0.28, 0.1)], orbit: [c(0.24, 0.09), c(L - 0.06, 0.2), c(L + 0.18, 0.14, 0.24)], spark: [c(L + 0.24, 0.11, 0.25), c(L, 0.21)],
      face: [c(0.36, 0.12, 0.08), c(0.2, 0.07), '#080506'], slab: [c(0.3, 0.1), '#0a0607'], rim: [c(L + 0.12, 0.17, 0.16), c(0.26, 0.09)], skin: 'film' };
    default: return own;
  }
}

/** The star with its four points where they were, its waist thicker, thinner or cut straight. */
function restar(d: string, s: Star) {
  // M top, then a curve whose end (the sixth number after it) is the right point
  const n = d.match(/-?[\d.]+/g)!.map(Number), x = n[0], R = Math.abs(n[6] - x);
  if (s === 'moon' || !isFinite(R) || !R) return d;
  const cy = n[1] + R, f = (v: number) => +v.toFixed(2);
  const P = (dx: number, dy: number) => `${f(x + dx * R)} ${f(cy + dy * R)}`;
  if (s === 'cut') { const k = 0.24; return `M${P(0, -1)}L${P(k, -k)}L${P(1, 0)}L${P(k, k)}L${P(0, 1)}L${P(-k, k)}L${P(-1, 0)}L${P(-k, -k)}Z`; }
  const [a, b] = s === 'fat' ? [0.2, 0.5] : [0.06, 0.24];
  return `M${P(0, -1)}C${P(a, -b)} ${P(b, -a)} ${P(1, 0)}C${P(b, a)} ${P(a, b)} ${P(0, 1)}C${P(-a, b)} ${P(-b, a)} ${P(-1, 0)}C${P(-b, -a)} ${P(-a, -b)} ${P(0, -1)}Z`;
}

const SKIN = {
  film: (f: number) => [`fractalNoise' baseFrequency='${(f * 1.15).toFixed(3)}' numOctaves='1`, '.56 .56 .56 .42 .16 0 .06 .16 .16 .16'],
  brushed: (f: number) => [`fractalNoise' baseFrequency='${(f * 0.02).toFixed(4)} ${(f * 0.6).toFixed(3)}' numOctaves='2`, '.3 .3 .26 .16 0 .08 .2 .28 .28'],
  fibre: (f: number) => [`fractalNoise' baseFrequency='${(f * 0.9).toFixed(3)} ${(f * 1.1).toFixed(3)}' numOctaves='2`, '.14 .14 .11 .07 0 .05 .1 .14 .14'],
} as const;

/** The drawing `svg` (kit/icons/launcher*.svg) in this coat. `size` is how large it is shown, which is how fine its skin is; 0 leaves the skin out. */
export function wearMark(svg: string, coat: Coat | null, size: number): string {
  if (!coat) return svg;
  const stops = (id: string, cols: string[], clear = 1) => {
    svg = svg.replace(new RegExp(`(<(linear|radial)Gradient id="${id}"[^>]*>).*?(</\\2Gradient>)`), (_, a, _k, z) => a + cols.map((c, i) => `<stop offset="${+(i / (cols.length - 1)).toFixed(2)}" stop-color="${c}"${clear < 1 ? ` stop-opacity="${clear}"` : ''}/>`).join('') + z);
  };
  stops('cor', coat.body); stops('light', coat.ring); stops('orb', coat.orbit); stops('star', coat.spark);
  stops('face', coat.face, coat.clear); stops('bar', coat.slab, Math.min(1, coat.clear + 0.15)); stops('rim', coat.rim);
  svg = svg.replace(/(d=")(M10[68]\.\d+ [^"]+)(")/g, (_, a, d, z) => a + restar(d, coat.star) + z);
  svg = svg.replace(/<g id="notch"><rect ([^>]*?)height="([\d.]+)" rx="[\d.]+"/, (_, a, h) => `<g id="notch"><rect ${a}height="${h}" rx="${+(h * coat.bar).toFixed(2)}"`);
  // the gap round the bar has the bar's corners
  if (coat.bar < 0.5) svg = svg.replace(/(<rect fill="#000"[^>]* rx=")([\d.]+)"/g, (_, a, r) => `${a}${+(r * coat.bar * 2 + 1.5).toFixed(2)}"`);
  svg = svg.replace(/<g id="eyes" fill="[^"]*"/, `<g id="eyes" fill="${coat.eyes}"`).replace(/(<rect id="line"[^>]*fill=")[^"]*"/, `$1${coat.line}"`);
  // sharp stars have sharp points
  if (coat.star === 'cut') svg = svg.replace(/(<path id="spark"[^>]*stroke-width=")[\d.]+(" stroke-linejoin=")round"/, '$1.4$2miter"');
  let defs = '';
  if (coat.shine) {
    defs += `<linearGradient id="shine" x1="50" y1="33" x2="60" y2="60" gradientUnits="userSpaceOnUse"><stop stop-color="#fff" stop-opacity="${coat.shine}"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>`;
    const over = '<path id="gloss" fill="url(#shine)" d="M38.5 57A25.6 25.6 0 0 1 86 47.5C76 41.5 56 42 38.5 57Z"/>';
    svg = svg.replace('<g id="eyes"', over + '<g id="eyes"');
  }
  if (coat.skin && size > 0) {
    // one cell of it is a little more than a pixel, whatever the size it is shown at
    const [noise, table] = SKIN[coat.skin](Math.max(0.25, Math.min(3, size / 128)));
    const dark = coat.skin === 'film' ? '0 0 0 0 0 1' : '0 0 0 1 1 1';
    defs += `<filter id="skin" x="0" y="0" width="128" height="128" filterUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feTurbulence type='${noise}' seed='4'/><feColorMatrix values='1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 0'/><feComponentTransfer result='s'><feFuncR type='discrete' tableValues='${dark}'/><feFuncG type='discrete' tableValues='${dark}'/><feFuncB type='discrete' tableValues='${dark}'/><feFuncA type='table' tableValues='${table}'/></feComponentTransfer><feComposite in='s' in2='SourceAlpha' operator='in' result='k'/><feMerge><feMergeNode in='SourceGraphic'/><feMergeNode in='k'/></feMerge></filter>`;
    svg = svg.replace(/(<path fill="url\(#cor\)")/, '$1 filter="url(#skin)"').replace(/(<circle mask="url\(#under\)")/, '<g filter="url(#skin)">$1').replace(/(fill="url\(#face\)"\/>)/, '$1</g>').replace(/<path id="spark"/, '<path id="spark" filter="url(#skin)"').replace(/<g id="notch"><rect/, '<g id="notch"><rect filter="url(#skin)"');
  }
  return svg.replace('</defs>', defs + '</defs>');
}
