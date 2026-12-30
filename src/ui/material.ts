/**
 * Moonstone: the surface every FoolMoon app is cut from.
 *
 * Two things make up a window. Stone is what it is made of, and whatever can be pressed is raised
 * out of it or pressed into it by one light, always from the same side. Glass is what floats over
 * the stone for a moment: a menu, the notch, a toast. Nine materials change how the two look;
 * depth, softness, gloss, grain, clarity and the light's angle change each of them further.
 *
 * Nothing here touches a page. `resolve` turns a few choices into finished colours and numbers,
 * which the windows take as CSS variables and the other apps read, already worked out, from
 * %APPDATA%\FoolMoon\shared\theme.json. So one look is calculated in one place, and the words on
 * it can be read whatever was picked: the ink is moved until it has the contrast it needs.
 */

export type MaterialId = 'moonstone' | 'glass' | 'frost' | 'obsidian' | 'ceramic' | 'titanium' | 'paper' | 'crystal' | 'grain';
export const MATERIALS: MaterialId[] = ['moonstone', 'glass', 'frost', 'obsidian', 'ceramic', 'titanium', 'paper', 'crystal', 'grain'];

/**
 * 0 … 1 each, except `angle` (degrees, where the light comes from; 315 is the upper left), `blur` and `radius` (px).
 * Glass is made of seven of them: `gloss` is what its rim reflects, `tint` how strongly it is coloured, `clear` how much comes
 * through, `blur` how soft that is, `refract` how far the edge bends it, `fringe` how far that parts red from blue, `shadow` what it throws under itself.
 */
export type Finish = { depth: number; soft: number; gloss: number; grain: number; clear: number; blur: number; radius: number; angle: number; tint: number; refract: number; fringe: number; shadow: number; /** Only grain: which of SCENES its light makes. */ scene: number };
/** What the light inside grain falls on, in the order of `scene` (ui/ember.ts draws them). */
export const SCENES = ['silk', 'dunes', 'aurora', 'nebula', 'eclipse', 'ripples', 'reeds', 'calm'] as const;
/** Liquid glass, by night and by day. */
export const LIQUID: readonly MaterialId[] = ['glass', 'crystal'];

type Recipe = Omit<Finish, 'tint' | 'refract' | 'fringe' | 'shadow' | 'scene'> & Partial<Finish> & {
  /** Dark ink on a light surface. */
  light: boolean;
  /** Lightness and colour strength of the stone itself, when no colour was picked for it. */
  l: number; c: number;
  /** Its own hue, where the theme's would look wrong: paper is cream, never pink. */
  hue?: number;
  /** Steps in lightness to the pressed-in, the raised and the window's own ground. */
  sunk: number; raise: number; canvas: number;
  texture: 'grain' | 'brushed' | 'paper' | 'film';
  /** The accent glows in the stone, on the side the light does not come from (`washOf`). */
  glows?: boolean;
};

const RECIPES: Record<MaterialId, Recipe> = {
  moonstone: { light: false, l: 0.222, c: 0.008, sunk: -0.038, raise: 0.03, canvas: -0.018, depth: 0.5, soft: 0.5, gloss: 0.35, grain: 0.25, clear: 0.06, blur: 28, radius: 12, angle: 315, texture: 'grain' },
  glass: { light: false, l: 0.215, c: 0.01, sunk: -0.045, raise: 0.035, canvas: -0.02, depth: 0.35, soft: 0.55, gloss: 0.8, grain: 0, clear: 0.7, blur: 20, radius: 16, refract: 0.65, angle: 315, texture: 'grain' },
  frost: { light: false, l: 0.262, c: 0.01, sunk: -0.045, raise: 0.04, canvas: -0.02, depth: 0.3, soft: 0.7, gloss: 0.45, grain: 0.35, clear: 0.26, blur: 40, radius: 14, angle: 315, texture: 'grain' },
  obsidian: { light: false, l: 0.148, c: 0.006, sunk: -0.03, raise: 0.03, canvas: -0.018, depth: 0.4, soft: 0.35, gloss: 0.9, grain: 0, clear: 0, blur: 24, radius: 12, angle: 315, texture: 'grain' },
  ceramic: { light: true, l: 0.918, c: 0.008, sunk: -0.03, raise: 0.022, canvas: -0.014, depth: 0.6, soft: 0.65, gloss: 0.6, grain: 0.08, clear: 0, blur: 24, radius: 14, angle: 315, texture: 'grain' },
  titanium: { light: false, l: 0.312, c: 0.005, sunk: -0.05, raise: 0.034, canvas: -0.022, depth: 0.3, soft: 0.25, gloss: 0.5, grain: 0.5, clear: 0, blur: 24, radius: 8, angle: 300, texture: 'brushed' },
  // liquid glass in daylight: a pale, clear pane with a bright edge, the colours behind it coming through
  crystal: { light: true, l: 0.952, c: 0.012, sunk: -0.03, raise: 0.02, canvas: -0.016, depth: 0.3, soft: 0.75, gloss: 0.9, grain: 0, clear: 0.62, blur: 22, radius: 16, refract: 0.65, angle: 315, texture: 'grain' },
  paper: { light: true, l: 0.93, c: 0.02, hue: 1.45, sunk: -0.028, raise: 0.02, canvas: -0.012, depth: 0.18, soft: 0.4, gloss: 0.1, grain: 0.6, clear: 0, blur: 20, radius: 10, angle: 315, texture: 'paper' },
  // black stone with the accent burning in one corner of it, in coarse grain like a pushed film
  grain: { light: false, l: 0.172, c: 0.012, sunk: -0.035, raise: 0.042, canvas: -0.018, depth: 0.28, soft: 0.6, gloss: 0.2, grain: 0.7, clear: 0, blur: 54, radius: 16, angle: 315, texture: 'film', glows: true },
};
export const finishOf = (m: MaterialId): Finish => { const { depth, soft, gloss, grain, clear, blur, radius, angle, tint = 0.5, refract = 0.5, fringe = LIQUID.includes(m) ? 0.35 : 0, shadow = 0.5 } = RECIPES[m]; return { scene: 0, depth, soft, gloss, grain, clear, blur, radius, angle, tint, refract, fringe, shadow }; };
/** How clear a material may be made: glass nearly all the way, stone only so far. */
export const clearest = (m: MaterialId) => (LIQUID.includes(m) ? 0.95 : 0.6);

/* ---- colour ---- */

type Rgb = [number, number, number];
type Lch = [number, number, number];
export const hexRgb = (hex: string): Rgb | null => {
  const m = /^#?([0-9a-f]{3}|[0-9a-f]{6})(?:[0-9a-f]{2})?$/i.exec(hex.trim());
  if (!m) return null;
  const h = m[1].length === 3 ? [...m[1]].map(x => x + x).join('') : m[1];
  const n = parseInt(h, 16);
  return [(n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
};
const two = (v: number) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, '0');
export const hexOf = (c: Rgb) => hex(c);
const hex = (c: Rgb) => '#' + c.map(two).join('');
const lin = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const gam = (c: number) => (c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055);

/** sRGB to OKLCH: lightness as the eye takes it, so a step up looks the same on any colour. */
export function toLch([r, g, b]: Rgb): Lch {
  const [R, G, B] = [lin(r), lin(g), lin(b)];
  const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G + 0.0514459929 * B);
  const m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G + 0.1073969566 * B);
  const s = Math.cbrt(0.0883024619 * R + 0.2817188376 * G + 0.6299787005 * B);
  const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [L, Math.hypot(a, bb), Math.atan2(bb, a)];
}
function raw([L, C, h]: Lch): Rgb {
  const a = C * Math.cos(h), b = C * Math.sin(h);
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s];
}
/** Back to sRGB; a colour screens cannot show gives up strength, not its lightness or hue. */
export function fromLch([L, C, h]: Lch): Rgb {
  const l = Math.min(1, Math.max(0, L));
  let lo = 0, hi = Math.max(0, C);
  const fits = (c: number) => raw([l, c, h]).every(v => v >= -0.0005 && v <= 1.0005);
  if (!fits(hi)) { for (let i = 0; i < 18; i++) { const mid = (lo + hi) / 2; if (fits(mid)) lo = mid; else hi = mid; } hi = lo; }
  return raw([l, hi, h]).map(v => gam(Math.min(1, Math.max(0, v)))) as Rgb;
}
const lum = (c: Rgb) => 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
/** WCAG contrast between two colours. */
export const contrast = (a: string, b: string) => {
  const x = hexRgb(a), y = hexRgb(b);
  if (!x || !y) return 1;
  const p = lum(x), q = lum(y);
  return (Math.max(p, q) + 0.05) / (Math.min(p, q) + 0.05);
};
/** `c` made lighter or darker, as little as it takes, until it stands out from every ground given by `want`. */
function readable(c: string, grounds: string[], want: number): string {
  const lch = toLch(hexRgb(c) ?? [1, 1, 1]);
  const ok = (h: string) => grounds.every(g => contrast(h, g) >= want);
  const at = (L: number) => hex(fromLch([L, lch[1], lch[2]]));
  if (ok(at(lch[0]))) return at(lch[0]);
  const up = lum(hexRgb(grounds[0])!) < 0.2;
  let lo = lch[0], hi = up ? 1 : 0;
  if (!ok(at(hi))) return up ? '#ffffff' : '#000000';
  for (let i = 0; i < 20; i++) { const mid = (lo + hi) / 2; if (ok(at(mid))) hi = mid; else lo = mid; }
  return at(hi);
}

/* ---- the look ---- */

/** Where a colour stands in the light: what a theme gives, before any material. */
export const BASES = {
  /** Blood Moon: warm stone, and the red of the eclipse. */
  blood: { hue: 0.35, accent: '#DB3036' },
  /** New Moon: cool stone, and the silver of a moon that is barely there. */
  new: { hue: 4.6, accent: '#B9C4D9' },
} as const;

export type Choice = {
  base: 'blood' | 'new';
  material: MaterialId;
  /** Colour of the stone; '' for the theme's own. Only its hue and strength are taken on dark stone. */
  stone?: string;
  accent?: string;
  finish?: Partial<Finish>;
  /** Colours a theme pack brings for its words; they are kept only as far as they can be read. */
  ink?: { t?: string; t2?: string; t3?: string; ok?: string; bad?: string };
};

export type Tokens = {
  light: boolean;
  canvas: string; stone: string; raise: string; sunk: string; float: string;
  ink1: string; ink2: string; ink3: string; line: string; edge: string;
  accent: string; accentInk: string; onAccent: string; accentSoft: string;
  ok: string; warn: string; bad: string;
  /** Light and shade the relief is drawn with, and the bright rim of glass. */
  hi: string; sh: string; rim: string; rimShade: string;
};
/**
 * A pane of glass in numbers, the same for whoever draws it: the live glass behind a window (crates/rf-glass), the bent
 * backdrop inside a page (ui/glass.ts), the other apps. What is behind is blurred (`sigma`, px), its colours made
 * `saturate` times as strong, multiplied by `gain`, raised by `lift`, then covered by `tint` to the share `density`.
 * `gain` and `lift` are what keeps words readable: on dark glass white behind it is dimmed, under light glass black is raised.
 */
export type Glass = { sigma: number; saturate: number; gain: number; lift: number; tint: string; density: number; refract: number; fringe: number; reflect: number; shadow: number; angle: number };
/**
 * The accent inside the stone: an ellipse of light round `at` (0 … 1 of the surface, or a little outside it), `reach` times as wide
 * and as high as the surface, coloured by `stops` from its middle (0) outwards (1), where nothing of it is left.
 */
export type Wash = { at: [number, number]; reach: number; /** How much of the grain it takes: a light without a colour shows every speck. */ film: number; /** How much of what is behind the window comes through where the light is not. */ clear: number; /** Which of SCENES; left out for the first. */ scene?: number; stops: [number, string][] };
export type Resolved = {
  glass: Glass;
  /** Only grain has one. */
  wash: Wash | null;
  material: MaterialId; texture: Recipe['texture']; finish: Finish; tokens: Tokens;
  /** The light as a direction: where shade falls. */
  fall: [number, number];
  /** Finished shadows: small, usual and large raised; a groove and a pressed control; floating glass. */
  relief: { raise1: string; raise2: string; raise3: string; sink1: string; sink2: string; float: string };
};

const num = (v: unknown, lo: number, hi: number, d: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : d);
const alpha = (h: string, a: number) => h + two(a);
const px = (v: number) => `${Math.round(v * 10) / 10}px`;
const blend = (a: string, b: string, k: number) => { const x = hexRgb(a)!, y = hexRgb(b)!; return hex(x.map((v, i) => v + (y[i] - v) * k) as Rgb); };

/** The accent glowing in dark stone: dim enough that words can be read across it, warmer at its middle as embers are. `much` is how strong it is and how far it goes. */
function washOf(accent: string, much: number, clear: number, fall: [number, number]): Wash | null {
  if (much < 0.02) return null;
  const [, c, h] = toLch(hexRgb(accent)!), C = Math.min(0.19, c) * Math.min(1, 0.4 + much * 1.2);
  const d = Math.atan2(Math.sin(1.1 - h), Math.cos(1.1 - h)), warm = h + (Math.abs(d) < 1.2 ? Math.min(0.2, Math.max(-0.2, d)) : 0);
  const full = Math.min(1, c / 0.1), at = (L: number, k: number, hue = h) => hex(fromLch([L, C * k, hue])), dim = 0.95 * (0.8 + full * 0.2);
  const place = (v: number) => Math.round((0.5 + v * 0.68) * 1000) / 1000;
  return { film: Math.round((0.5 + full * 0.5) * 1000) / 1000, clear: Math.round(clear * 1000) / 1000, at: [place(fall[0]), place(fall[1])], reach: Math.round((0.6 + much * 0.9) * 1000) / 1000, stops: [[0, at(0.47 * dim, 1, warm)], [0.24, at(0.41 * dim, 1, (h + warm) / 2)], [0.52, at(0.29 * dim, 0.72)], [0.78, at(0.2 * dim, 0.4)]] };
}

export function resolve(choice: Choice): Resolved {
  const material = MATERIALS.includes(choice.material) ? choice.material : 'moonstone';
  const r = { ...RECIPES[material], ...finishOf(material) }, base = BASES[choice.base] ?? BASES.blood, f = choice.finish ?? {};
  const finish: Finish = {
    depth: num(f.depth, 0, 1, r.depth), soft: num(f.soft, 0, 1, r.soft), gloss: num(f.gloss, 0, 1, r.gloss), grain: num(f.grain, 0, 1, r.grain),
    clear: num(f.clear, 0, clearest(material), r.clear), blur: num(f.blur, 0, 60, r.blur), radius: num(f.radius, 0, 22, r.radius), angle: num(f.angle, 0, 360, r.angle),
    tint: num(f.tint, 0, 1, r.tint), refract: num(f.refract, 0, 1, r.refract), fringe: num(f.fringe, 0, 1, r.fringe), shadow: num(f.shadow, 0, 1, r.shadow),
    scene: Math.round(num(f.scene, 0, SCENES.length - 1, 0)),
  };

  // the stone: a colour picked for a light material is taken as it is, for a dark one only tints it
  const picked = choice.stone ? hexRgb(choice.stone) : null;
  const p = picked ? toLch(picked) : null;
  const light = r.light && !(p && p[0] < 0.6);
  const L = light ? (p ? Math.min(0.955, Math.max(0.8, p[0])) : r.l) : r.light ? 0.222 : p ? r.l + Math.min(0.06, Math.max(-0.05, (p[0] - 0.22) * 0.35)) : r.l;
  // the tint: at half strength as strong as stone may be, below it fades to grey, above it is coloured glass
  const much = finish.tint, cap = light ? 0.06 : 0.045, most = much <= 0.5 ? cap * much * 2 : cap + (much - 0.5) * (light ? 0.14 : 0.2);
  const C = p ? Math.min(most, p[1]) : r.c * Math.min(1, much * 2), h = p && p[1] > 0.004 ? p[2] : r.hue ?? base.hue;
  const wanted = choice.accent && hexRgb(choice.accent) ? hex(hexRgb(choice.accent)!) : base.accent;
  const rad = (finish.angle * Math.PI) / 180;
  // 0° is straight up, going round like a clock; shade falls to the other side
  const fall: [number, number] = [-Math.sin(rad), Math.cos(rad)];
  const wash = r.glows ? washOf(wanted, finish.tint, finish.clear, fall) : null;
  if (wash && finish.scene) wash.scene = finish.scene;
  const at = (dl: number, k = 1) => hex(fromLch([L + dl, C * k, h]));
  const stone = at(0), raise = at(r.raise), sunk = at(r.sunk), canvas = at(r.canvas), float = at(light ? 0.03 : r.raise + 0.012);

  // ink: as bright (or dark) as the stone's own hue allows, then held to the contrast it needs on
  // the ground that is hardest to read on
  // the desktop shines through clear stone, evened out by Windows to about this grey
  const behind = blend(stone, light ? '#efefef' : '#303030', finish.clear);
  // where the accent glows words stand on its brightest place, and on what is raised there
  const grounds = light ? [sunk, canvas, behind] : wash ? [float, raise, blend(wash.stops[0][1], '#ffffff', 0.05), behind] : [float, raise, behind];
  const ink = (l: number, want: number, own?: string) => readable(own && hexRgb(own) ? own : hex(fromLch([l, Math.min(0.012, C * 0.6 + 0.003), h])), grounds, want);
  const ink1 = ink(light ? 0.23 : 0.955, choice.ink?.t ? 7 : 12, choice.ink?.t), ink2 = ink(light ? 0.42 : 0.78, 6.4, choice.ink?.t2), ink3 = ink(light ? 0.53 : 0.64, 4.6, choice.ink?.t3);

  // the accent as a fill carries the ink that reads best on it; as ink it is moved until it reads
  const deep = hex(fromLch([0.17, 0.01, h]));
  const onAccent = contrast('#ffffff', wanted) >= 4.5 || contrast('#ffffff', wanted) > contrast(deep, wanted) ? '#ffffff' : deep;
  const accent = contrast(onAccent, wanted) >= 4.5 ? wanted : readable(wanted, [onAccent], 4.5);
  const accentInk = readable(wanted, grounds, 4.6);

  // glass over anything at all: over white (or black) words must still be read, so that much of it is taken away
  const density = Math.round((1 - finish.clear) * 1000) / 1000;
  const reads = (g: number) => { const c = blend(hex([g, g, g]), stone, density); return contrast(ink1, c) >= 4.6 && contrast(ink2, c) >= 3; };
  let gain = 1, lift = 0;
  if (!reads(light ? 0 : 1)) {
    let lo = 0, hi = 1; // lo reads, hi does not, counted away from the ink's opposite
    for (let i = 0; i < 12; i++) { const mid = (lo + hi) / 2; if (reads(light ? 1 - mid : mid)) lo = mid; else hi = mid; }
    if (light) { lift = 1 - lo; gain = lo; } else gain = lo;
  }
  const milli = (v: number) => Math.round(v * 1000) / 1000;
  const glass: Glass = { sigma: milli(finish.blur * 0.37), saturate: 1.8, gain: milli(gain), lift: milli(lift), tint: stone, density, refract: finish.refract, fringe: finish.fringe, reflect: finish.gloss, shadow: finish.shadow, angle: finish.angle };

  const hiA = light ? 0.55 + finish.gloss * 0.4 : 0.028 + finish.gloss * 0.05;
  const shA = light ? 0.1 + finish.depth * 0.2 : 0.22 + finish.depth * 0.42;
  const hi = alpha('#ffffff', hiA), sh = alpha(light ? hex(fromLch([0.45, 0.03, h])) : '#000000', shA);

  // one light for every shadow: each size keeps the direction and only moves further and spreads
  const cast = (d: number, spread: number) => {
    const k = 0.35 + finish.depth * 1.3, s = 0.5 + finish.soft;
    const [x, y] = [fall[0] * d * k, fall[1] * d * k];
    return `${px(-x * 0.8)} ${px(-y * 0.8)} ${px(spread * s * 0.8)} ${hi},${px(x)} ${px(y)} ${px(spread * s)} ${sh}`;
  };
  // the edge that catches the light: a hairline on the lit side, none on the other
  const lip = (a: number) => `inset ${px(-fall[0] * 0.7)} ${px(-fall[1] >= 0 ? -0.7 : 1)} 0 ${alpha('#ffffff', (light ? 0.5 : 0.045) + a * finish.gloss * (light ? 0.5 : 0.1))}`;
  const well = (d: number, spread: number) => {
    const k = 0.35 + finish.depth * 1.1, s = 0.5 + finish.soft;
    const [x, y] = [fall[0] * d * k, fall[1] * d * k];
    return `inset ${px(x)} ${px(y)} ${px(spread * s)} ${sh},inset ${px(-x * 0.6)} ${px(-y * 0.6)} ${px(spread * s * 0.5)} ${hi}`;
  };
  const rim = alpha('#ffffff', light ? 0.85 : 0.1 + finish.gloss * 0.26), rimShade = alpha(light ? hex(fromLch([0.4, 0.02, h])) : '#000000', light ? 0.14 : 0.4);
  return {
    material, texture: r.texture, finish, fall, glass, wash,
    tokens: {
      light, canvas, stone, raise, sunk, float, ink1, ink2, ink3,
      line: alpha(ink1, light ? 0.1 : 0.075), edge: alpha(ink1, light ? 0.17 : 0.14),
      accent, accentInk, onAccent, accentSoft: alpha(accent, light ? 0.14 : 0.2),
      ok: readable(choice.ink?.ok || (light ? '#1f8a55' : '#57c793'), grounds, 4.5), warn: readable(light ? '#9a6510' : '#e0ab55', grounds, 4.5), bad: readable(choice.ink?.bad || (light ? '#c02a2f' : '#ff7a74'), grounds, 4.5),
      hi, sh, rim, rimShade,
    },
    relief: {
      raise1: `${lip(0.8)},${cast(1.1, 3)}`, raise2: `${lip(0.9)},${cast(2.2, 7)}`, raise3: `${lip(1)},${cast(4.5, 16)}`,
      sink1: well(1.4, 3.5), sink2: well(2.2, 6),
      float: `${cast(3, 12)},${px(fall[0] * 8)} ${px(Math.max(10, fall[1] * 18))} ${px(44)} ${alpha('#000000', (light ? 0.4 : 0.92) * finish.shadow)}`,
    },
  };
}

/* ---- for the windows ---- */

const space = (h: string) => { const c = hexRgb(h)!; return c.map(v => Math.round(v * 255)).join(' '); };

const KNIT: Record<Recipe['texture'], [size: string, freq: string, octaves: number]> = { film: ["width='240' height='240'", '1.713', 1], grain: ["width='200' height='200'", '.82', 2], brushed: ["width='640' height='200'", '.005 .85', 3], paper: ["width='260' height='260'", '.45 .75', 4] };
/**
 * The stone's texture as a picture to lay over its colour: specks lighter and darker than it in
 * equal parts, so the colour itself stays what it was (all but film). `a` is how strong the strongest speck is.
 */
export function grainUrl(texture: Recipe['texture'], a: number): string {
  if (a < 0.004) return 'none';
  const [size, freq, oct] = KNIT[texture], k = a.toFixed(3), half = (a / 2).toFixed(3);
  // film: its dark specks are the strong ones, so black stays black and the glow breaks up into it
  const deep = Math.min(0.95, a * 1.9).toFixed(3), mid = a.toFixed(3), pale = (a * 0.45).toFixed(3);
  const specks = texture === 'film' ? `${deep} ${deep} ${deep} ${deep} ${mid} 0 ${(a * 0.2).toFixed(3)} ${pale} ${pale} ${pale} ${pale}` : `${k} ${k} ${k} ${k} ${half} 0 ${half} ${k} ${k} ${k} ${k}`;
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' ${size}><filter id='n' x='0' y='0' width='1' height='1' color-interpolation-filters='sRGB'><feTurbulence type='fractalNoise' baseFrequency='${freq}' numOctaves='${oct}' seed='4' stitchTiles='stitch'/><feColorMatrix values='1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 0'/><feComponentTransfer><feFuncR type='discrete' tableValues='0 1'/><feFuncG type='discrete' tableValues='0 1'/><feFuncB type='discrete' tableValues='0 1'/><feFuncA type='table' tableValues='${specks}'/></feComponentTransfer></filter><rect width='100%' height='100%' filter='url(#n)'/></svg>`;
  return `url("data:image/svg+xml,${svg.replace(/[%#<>]/g, c => '%' + c.charCodeAt(0).toString(16).toUpperCase())}")`;
}

/** The glow in the stone as a layer of a CSS background; each stop fades with its distance, the last is nothing at all. */
const washCss = (w: Wash) => `radial-gradient(ellipse ${Math.round(w.reach * 100)}% ${Math.round(w.reach * 100)}% at ${+(w.at[0] * 100).toFixed(1)}% ${+(w.at[1] * 100).toFixed(1)}%,${w.stops.map(([p, c]) => `${alpha(c, p > 0.6 ? 0.7 : 1)} ${Math.round(p * 100)}%`).join(',')},${alpha(w.stops.at(-1)![1], 0)})`;

/** The resolved look as CSS variables; the older names the stylesheets use come from the same colours. */
export function cssVars(x: Resolved): Record<string, string> {
  const t = x.tokens, f = x.finish;
  // where Windows only blurs what is behind the window, a pane as clear as the glass would leave the words without a ground
  const solid = Math.max(1 - f.clear, LIQUID.includes(x.material) ? 0.62 : 0);
  return {
    '--canvas': t.canvas, '--stone': t.stone, '--raise': t.raise, '--sunk': t.sunk, '--float': t.float,
    '--ink': t.ink1, '--ink2': t.ink2, '--ink3': t.ink3, '--line': t.line, '--edge': t.edge,
    '--acc': t.accent, '--acc2': t.accentInk, '--on-acc': t.onAccent, '--sel': t.accentSoft, '--ok': t.ok, '--warn': t.warn, '--bad': t.bad,
    '--hi': t.hi, '--sh': t.sh, '--rim-hi': t.rim, '--rim-sh': t.rimShade,
    '--raise-1': x.relief.raise1, '--raise-2': x.relief.raise2, '--raise-3': x.relief.raise3, '--sink-1': x.relief.sink1, '--sink-2': x.relief.sink2, '--lift': x.relief.float,
    '--lit': `${Math.round(f.angle + 180) % 360}deg`,
    '--pane': alpha(t.stone, solid), '--sheen': `linear-gradient(${Math.round(f.angle + 180) % 360}deg,${alpha('#ffffff', (t.light ? 0.5 : 0.085) * f.gloss)},transparent 46%)`,
    '--bump': `linear-gradient(${Math.round(f.angle + 180) % 360}deg,${blend(t.raise, '#ffffff', t.light ? 0.4 : 0.035 + f.gloss * 0.03)},${t.raise})`,
    '--r1': `${Math.max(3, Math.round(f.radius * 0.5))}px`, '--r2': `${Math.round(f.radius * 0.75)}px`, '--r3': `${Math.round(f.radius)}px`, '--r4': `${Math.round(f.radius * 1.5)}px`,
    '--glass-blur': `${Math.round(f.blur)}px`, '--gloss': f.gloss.toFixed(2), ...(x.wash ? { '--glow': x.wash.stops[0][1], '--specks': grainUrl(x.texture, f.grain * x.wash.film * 0.3), '--wash': washCss(x.wash), '--wash-x': String(Math.min(1, Math.max(0, x.wash.at[0]))), '--wash-y': String(Math.min(1, Math.max(0, x.wash.at[1]))), '--grain-img': 'var(--specks),var(--wash)' } : { '--grain-img': grainUrl(x.texture, f.grain * (t.light ? 0.1 : 0.075)) }), '--solid': solid.toFixed(2), '--shade': (f.shadow * 2).toFixed(2),
    // liquid glass drawn by the page (.lq in tokens.css, ui/glass.ts)
    '--lq': alpha(x.glass.tint, x.glass.density), '--lq-hi': alpha('#ffffff', Math.min(1, (t.light ? 1 : 0.85) * x.glass.reflect)), '--lq-lo': alpha('#ffffff', Math.min(1, (t.light ? 0.5 : 0.14) * x.glass.reflect)),
    '--lq-shade': `0 1px 2px ${alpha('#000000', 0.2 * x.glass.shadow)},0 8px 22px -4px ${alpha('#000000', 0.56 * x.glass.shadow)}`,
    '--lq-plain': `blur(${Math.max(1, Math.round(x.glass.sigma))}px) saturate(${x.glass.saturate})`,
    // the names in use before Moonstone
    '--t': t.ink1, '--t2': t.ink2, '--t3': t.ink3, '--tx': t.ink1, '--hair': t.line, '--fill': space(t.ink1),
    '--glass': alpha(t.stone, Math.max(0.82, solid)), '--glass2': alpha(t.float, 0.96), '--rim': t.rim, '--tint-rgb': space(t.stone), '--tint-a': solid.toFixed(2), '--paper-rgb': space(t.stone),
  };
}
