// A pet of the user's own, drawn from a recipe: which parts it has, their colours and its temper. One drawing serves everywhere: the
// taskbar and the notch draw it live, the other apps get the same drawing as pictures. Framework-free, and nothing of a recipe
// reaches the drawing but a name out of the lists below, a number held between two others or a colour written #rrggbb.
import type { Mood } from './face';
import { BOX, type Layers } from './sketch';

export const PARTS = {
  body: ['round', 'egg', 'bean', 'pear', 'square', 'drop', 'ghost', 'cloud', 'chibi'],
  ears: ['none', 'cat', 'fox', 'bunny', 'bear', 'dog', 'horns', 'antenna', 'leaf'],
  eyes: ['shine', 'dot', 'big', 'sleepy', 'star', 'button', 'cat', 'anime', 'visor'],
  mouth: ['smile', 'cat', 'fang', 'tiny', 'beak', 'open', 'none'],
  cheeks: ['blush', 'none', 'freckles', 'hearts'],
  coat: ['none', 'belly', 'mask', 'spots', 'stripes', 'patch', 'stars', 'moon'],
  tail: ['none', 'cat', 'fox', 'puff', 'dragon', 'comet'],
  wings: ['none', 'angel', 'bat', 'fairy'],
  hat: ['none', 'crown', 'beanie', 'party', 'halo', 'witch', 'flower', 'phones', 'cap', 'bow', 'sprout'],
  neck: ['none', 'scarf', 'bowtie', 'bell', 'cape', 'pendant'],
  /* a little person (the body 'chibi') has hair and clothes */
  hair: ['bob', 'long', 'twin', 'pony', 'short', 'spiky', 'buns', 'curly', 'none'],
  outfit: ['dress', 'hoodie', 'uniform', 'kimono', 'overalls', 'robe'],
  aura: ['none', 'stars', 'hearts', 'bubbles', 'sparks'],
} as const;
export type Part = keyof typeof PARTS;
export const TEMPERS = ['calm', 'playful', 'curious', 'sleepy', 'cheeky'] as const;
export type Temper = (typeof TEMPERS)[number];
export const INKS = ['fur', 'soft', 'wear', 'eye', 'mane'] as const;
/** wide and tall stretch the body, gap spreads the eyes, look makes them larger. */
export const SIZES = { wide: [0.86, 1.12], tall: [0.86, 1.1], gap: [0.75, 1.35], look: [0.75, 1.35] } as const;
export type Recipe = { [K in Part]: (typeof PARTS)[K][number] } & { [K in (typeof INKS)[number]]: string } & { [K in keyof typeof SIZES]: number } & { temper: Temper };

export const PLAIN: Recipe = {
  body: 'round', ears: 'cat', eyes: 'shine', mouth: 'cat', cheeks: 'blush', coat: 'belly', tail: 'cat', wings: 'none', hat: 'none', neck: 'bell', aura: 'none', hair: 'bob', outfit: 'dress',
  fur: '#4a4552', soft: '#f3e6dc', wear: '#e5484d', eye: '#241a1f', mane: '#5b3a2e', wide: 1, tall: 1, gap: 1, look: 1, temper: 'playful',
};
/** Where one may begin. */
export const STARTS: Record<string, Partial<Recipe>> = {
  mochi: {},
  luna: { body: 'round', ears: 'none', eyes: 'big', mouth: 'smile', coat: 'moon', tail: 'comet', hat: 'none', neck: 'none', aura: 'stars', fur: '#e9e2f4', soft: '#b7a7dc', wear: '#8f7bd6', eye: '#2b2148', temper: 'calm' },
  ember: { body: 'pear', ears: 'horns', eyes: 'cat', mouth: 'fang', cheeks: 'none', tail: 'dragon', wings: 'bat', neck: 'none', aura: 'sparks', fur: '#d8493f', soft: '#ffd9a0', wear: '#ff9d3c', eye: '#3a0f0c', temper: 'cheeky' },
  kit: { body: 'egg', ears: 'fox', eyes: 'shine', mouth: 'tiny', coat: 'mask', tail: 'fox', neck: 'scarf', fur: '#ee8342', soft: '#fff3e4', wear: '#2f7f79', eye: '#2c1810', temper: 'curious' },
  clover: { body: 'bean', ears: 'bunny', eyes: 'dot', mouth: 'tiny', cheeks: 'hearts', tail: 'puff', hat: 'flower', neck: 'none', fur: '#f7efe9', soft: '#f6c5cf', wear: '#f08aa2', eye: '#40272d', temper: 'calm' },
  yuki: { body: 'chibi', ears: 'none', eyes: 'anime', mouth: 'smile', coat: 'none', tail: 'none', neck: 'none', hair: 'long', outfit: 'uniform', hat: 'bow', fur: '#ffe3d3', soft: '#fffaf5', wear: '#5a6fd6', eye: '#4d7fe0', mane: '#b7c3ee', temper: 'curious' },
  neko: { body: 'chibi', ears: 'cat', eyes: 'anime', mouth: 'cat', coat: 'none', tail: 'cat', neck: 'none', hair: 'twin', outfit: 'hoodie', hat: 'none', fur: '#ffdccb', soft: '#ffe9f0', wear: '#f078a0', eye: '#d64b7f', mane: '#6a4a7c', temper: 'playful' },
  ren: { body: 'chibi', ears: 'none', eyes: 'anime', mouth: 'tiny', cheeks: 'none', coat: 'none', tail: 'none', neck: 'scarf', hair: 'spiky', outfit: 'robe', hat: 'none', fur: '#f3cdb2', soft: '#e9edf2', wear: '#c8453d', eye: '#c98a1e', mane: '#2a2a35', temper: 'cheeky' },
  boo: { body: 'ghost', ears: 'none', eyes: 'big', mouth: 'open', coat: 'none', tail: 'none', hat: 'witch', neck: 'none', aura: 'bubbles', fur: '#eef3fb', soft: '#c4d4ee', wear: '#6d5bd0', eye: '#20263d', temper: 'sleepy' },
  byte: { body: 'square', ears: 'antenna', eyes: 'visor', mouth: 'none', cheeks: 'none', coat: 'none', tail: 'none', hat: 'none', neck: 'pendant', aura: 'none', fur: '#cfd6df', soft: '#8fa0b4', wear: '#38c6d9', eye: '#7df3ff', temper: 'curious' },
  bruno: { body: 'pear', ears: 'bear', eyes: 'button', mouth: 'smile', coat: 'belly', tail: 'puff', hat: 'beanie', neck: 'bowtie', fur: '#8a5a3c', soft: '#ecd0ad', wear: '#3c7dd9', eye: '#21130c', temper: 'sleepy' },
  sora: { body: 'cloud', ears: 'none', eyes: 'sleepy', mouth: 'smile', coat: 'none', tail: 'none', wings: 'angel', hat: 'halo', neck: 'none', aura: 'stars', fur: '#dcecfb', soft: '#a9cdf0', wear: '#ffcf5c', eye: '#27405c', temper: 'calm' },
  fern: { body: 'drop', ears: 'leaf', eyes: 'shine', mouth: 'smile', cheeks: 'freckles', coat: 'spots', tail: 'none', wings: 'fairy', hat: 'sprout', neck: 'none', aura: 'none', fur: '#7fb069', soft: '#d5ecb8', wear: '#f2b134', eye: '#1f3016', temper: 'playful' },
};
export const started = (k: string): Recipe => ({ ...PLAIN, ...STARTS[k] });

const HEX = /^#[0-9a-f]{6}$/i;
/** Any recipe (from a file, an older version, another PC) as one that can be drawn. */
export function sound(x: unknown): Recipe {
  const v = (x && typeof x === 'object' ? x : {}) as Record<string, unknown>, out = { ...PLAIN } as Record<string, unknown>;
  for (const [k, of] of Object.entries(PARTS)) if ((of as readonly unknown[]).includes(v[k])) out[k] = v[k];
  for (const k of INKS) if (typeof v[k] === 'string' && HEX.test(v[k] as string)) out[k] = v[k];
  for (const [k, [a, b]] of Object.entries(SIZES)) if (Number.isFinite(v[k])) out[k] = Math.min(b, Math.max(a, v[k] as number));
  if ((TEMPERS as readonly unknown[]).includes(v.temper)) out.temper = v.temper;
  return out as Recipe;
}
const hsl = (h: number, s: number, l: number) => {
  const f = (n: number) => { const k = (n + h / 30) % 12, a = s * Math.min(l, 1 - l); return Math.round(255 * (l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1)))).toString(16).padStart(2, '0'); };
  return `#${f(0)}${f(8)}${f(4)}`;
};
/** One nobody has seen: parts at random, colours that go together. */
export function surprise(rnd: () => number = Math.random): Recipe {
  const out = {} as Record<string, unknown>, one = <T,>(l: readonly T[]) => l[Math.floor(rnd() * l.length)], h = rnd() * 360, pale = rnd() < 0.45;
  for (const [k, of] of Object.entries(PARTS)) out[k] = one(of as readonly string[]);
  // too many things at once hide the animal
  for (const k of ['wings', 'aura', 'hat', 'neck']) if (rnd() < 0.5) out[k] = 'none';
  for (const [k, [a, b]] of Object.entries(SIZES)) out[k] = +(a + rnd() * (b - a)).toFixed(2);
  out.fur = hsl(h, pale ? 0.5 : 0.42 + rnd() * 0.3, pale ? 0.86 : 0.36 + rnd() * 0.24);
  out.soft = hsl((h + (rnd() < 0.5 ? 20 : 340)) % 360, 0.6, pale ? 0.72 : 0.88);
  out.wear = hsl((h + 150 + rnd() * 60) % 360, 0.68, 0.56);
  out.eye = out.eyes === 'visor' ? hsl((h + 180) % 360, 0.9, 0.72) : hsl(h, 0.35, 0.12);
  if (out.body === 'chibi') { out.fur = one(['#ffe3d3', '#ffdccb', '#f3cdb2', '#d9a27c', '#a86f4c', '#6f4631']); out.coat = 'none'; if (rnd() < 0.7) out.eyes = 'anime'; if (rnd() < 0.6) out.ears = 'none'; if (rnd() < 0.7) out.tail = 'none'; }
  if (out.eyes === 'anime') out.eye = hsl(rnd() * 360, 0.6, 0.5);
  out.mane = hsl(rnd() * 360, 0.25 + rnd() * 0.4, 0.2 + rnd() * 0.6);
  out.temper = one(TEMPERS);
  return sound(out);
}
/** How many different ones the parts alone make, colours and sizes aside. */
export const COUNT = (() => {
  const { body, hair, outfit, ...rest } = PARTS, others = Object.values(rest).reduce<number>((n, l) => n * l.length, TEMPERS.length);
  return others * (body.length - 1 + hair.length * outfit.length);
})();

/** What it does by itself or when asked; a mood says how it is. */
/** How long a trick is, in milliseconds: a dance goes through all its sixteen beats. */
export const trickMs = (k: Trick) => (k === 'dance' ? 7500 : 2300);
export const TRICKS = ['wave', 'dance', 'spin', 'flip', 'roll', 'stretch', 'eat', 'read', 'work', 'peek', 'sneeze', 'love', 'sing', 'cheer', 'shy', 'wiggle'] as const;
export type Trick = (typeof TRICKS)[number];

const mix = (a: string, b: string, k: number) => '#' + [1, 3, 5].map(i => Math.round(parseInt(a.slice(i, i + 2), 16) * (1 - k) + parseInt(b.slice(i, i + 2), 16) * k).toString(16).padStart(2, '0')).join('');
const up = (c: string, k: number) => mix(c, '#ffffff', k), dn = (c: string, k: number) => mix(c, '#140a1c', k);

/** The bodies: outline, where the ears stand (from the middle, down), the top, and the line of the eyes. */
const BODY: Record<Recipe['body'], { d: string; ex: number; ey: number; top: number; eyes: number; feet?: false; arm?: number }> = {
  round: { d: 'M64 36C87 36 103 53 103 75C103 98 87 113 64 113C41 113 25 98 25 75C25 53 41 36 64 36Z', ex: 23, ey: 45, top: 36, eyes: 71 },
  egg: { d: 'M64 30C85 30 102 60 102 81C102 103 86 113 64 113C42 113 26 103 26 81C26 60 43 30 64 30Z', ex: 18, ey: 42, top: 30, eyes: 70 },
  bean: { d: 'M64 28C86 28 96 43 96 65L97 86C97 105 84 113 64 113C44 113 31 105 31 86L32 65C32 43 42 28 64 28Z', ex: 17, ey: 36, top: 28, eyes: 62 },
  pear: { d: 'M64 32C82 32 90 45 92 60C94 70 106 78 106 93C106 107 91 113 64 113C37 113 22 107 22 93C22 78 34 70 36 60C38 45 46 32 64 32Z', ex: 18, ey: 40, top: 32, eyes: 61 },
  square: { d: 'M64 38C95 38 102 44 102 75C102 107 95 113 64 113C33 113 26 107 26 75C26 44 33 38 64 38Z', ex: 25, ey: 43, top: 38, eyes: 70 },
  drop: { d: 'M64 22C70 38 102 55 102 83C102 103 86 113 64 113C42 113 26 103 26 83C26 55 58 38 64 22Z', ex: 17, ey: 47, top: 25, eyes: 76 },
  ghost: { d: 'M64 32C89 32 101 50 101 74V107C101 115 94 114 89 108C84 102 81 102 76.5 108C72 114 68.5 114 64 108C59.5 114 56 114 51.5 108C47 102 44 102 39 108C34 114 27 115 27 107V74C27 50 39 32 64 32Z', ex: 20, ey: 43, top: 32, eyes: 66, feet: false },
  cloud: { d: 'M46 48C50 34 72 30 80 44C94 41 104 52 101 65C112 71 112 90 101 96C100 108 84 116 74 109C66 116 52 115 47 108C34 113 22 103 25 92C15 85 17 69 28 65C26 53 36 45 46 48Z', ex: 18, ey: 46, top: 38, eyes: 74, feet: false },
  chibi: { d: 'M64 26C84 26 97 40 97 57C97 76 83 87 64 87C45 87 31 76 31 57C31 40 44 26 64 26Z', ex: 21, ey: 36, top: 25, eyes: 63, arm: 17 },
};

export type Drawn = { mood?: Mood; trick?: Trick | ''; /** where it looks, −1…1 */ eye?: [number, number]; blink?: boolean; id?: string; /** drawn by hand (sketch.ts): these instead of its parts */ layers?: Layers; /** its eyes and mouth are in the drawing itself */ bare?: boolean };
/** The pet as one SVG. Its movements are in it, so that it lives as a picture too. */
export function drawPet(recipe: Recipe, { mood = 'idle', trick = '', eye = [0, 0], blink = false, id = 'k', layers, bare }: Drawn = {}): string {
  const r = sound(recipe), b = BODY[r.body], F = r.fur, S = r.soft, W = r.wear, E = r.eye;
  const line = dn(F, 0.5), y = b.eyes, gap = 14.5 * r.gap, n = r.look;
  const both = (f: (s: 1 | -1) => string) => f(-1) + f(1);
  const at = (s: number, x: number) => 64 + s * x;
  const grad = (k: string, a: string, z: string, how = 'cx=".38" cy=".22" r=".95"') => `<radialGradient id="${id}${k}" ${how}><stop stop-color="${a}"/><stop offset="1" stop-color="${z}"/></radialGradient>`;
  const use = (k: string) => `url(#${id}${k})`;
  const defs = grad('f', up(F, 0.2), dn(F, 0.2)) + grad('s', up(S, 0.25), dn(S, 0.12)) + grad('w', up(W, 0.25), dn(W, 0.25)) + (r.body === 'chibi' ? grad('h', up(r.mane, 0.18), dn(r.mane, 0.14)) : '') + (r.eyes === 'anime' ? `<linearGradient id="${id}i" x1="0" y1="0" x2="0" y2="1"><stop offset=".15" stop-color="${dn(E, 0.6)}"/><stop offset="1" stop-color="${up(E, 0.4)}"/></linearGradient>` : '')
    + `<clipPath id="${id}c"><path d="${b.d}"/></clipPath><linearGradient id="${id}r" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#fff" stop-opacity=".5"/><stop offset=".3" stop-color="#fff" stop-opacity="0"/></linearGradient>`;

  /* behind the body */
  const kid = r.body === 'chibi', M = r.mane, hm = use('h');
  // a little person's ears and tail are of its hair
  const pelt = kid ? hm : use('f');
  const maneBack = !kid ? '' : { none: '', short: `<path d="M29 58C28 36 44 21 64 21C84 21 100 36 99 58C99 68 96 74 91 78H37C32 74 29 68 29 58Z" fill="${dn(M, 0.18)}"/>`,
    bob: `<path d="M27 58C26 34 44 20 64 20C84 20 102 34 101 58C102 72 102 82 97 89C88 93 82 88 80 82H48C46 88 40 93 31 89C26 82 26 72 27 58Z" fill="${dn(M, 0.18)}"/>`,
    long: `<path d="M27 58C26 34 44 20 64 20C84 20 102 34 101 58C102 78 110 96 105 111C94 116 84 111 80 100H48C44 111 34 116 23 111C18 96 26 78 27 58Z" fill="${dn(M, 0.18)}"/>`,
    twin: `<path d="M29 58C28 36 44 21 64 21C84 21 100 36 99 58L92 76H36Z" fill="${dn(M, 0.18)}"/>` + both(s => `<g class="k-t" style="transform-origin:${at(s, 33)}px 44px"><path d="M${at(s, 30)} 38C${at(s, 48)} 34 ${at(s, 58)} 52 ${at(s, 54)} 74C${at(s, 53)} 88 ${at(s, 48)} 98 ${at(s, 42)} 103C${at(s, 42)} 88 ${at(s, 34)} 70 ${at(s, 30)} 38Z" fill="${hm}"/><circle cx="${at(s, 33)}" cy="42" r="5" fill="${W}"/></g>`),
    pony: `<path d="M29 58C28 36 44 21 64 21C84 21 100 36 99 58L92 76H36Z" fill="${dn(M, 0.18)}"/><g class="k-t" style="transform-origin:90px 34px"><path d="M84 28C104 18 120 36 117 62C116 80 110 92 102 98C104 80 98 58 84 28Z" fill="${hm}"/><circle cx="89" cy="32" r="5" fill="${W}"/></g>`,
    spiky: `<path d="M26 66L20 54L27 50L20 36L32 36L31 20L44 25L52 10L62 21L76 9L81 23L97 19L96 34L109 36L101 49L109 56L102 66L94 76H34Z" fill="${dn(M, 0.12)}"/>`,
    buns: `<path d="M29 58C28 36 44 21 64 21C84 21 100 36 99 58L92 78H36Z" fill="${dn(M, 0.18)}"/>` + both(s => `<circle cx="${at(s, 25)}" cy="26" r="13" fill="${hm}"/><path d="M${at(s, 20)} 21a7 7 0 0 1 11 2" fill="none" stroke="${dn(M, 0.3)}" stroke-width="1.8" stroke-linecap="round"/>`),
    curly: [[34, 74, 13], [94, 74, 13], [28, 57, 14], [100, 57, 14], [34, 38, 15], [94, 38, 15], [50, 27, 15], [78, 27, 15], [64, 24, 14]].map(([x, z, q]) => `<circle cx="${x}" cy="${z}" r="${q}" fill="${dn(M, 0.12)}"/>`).join('') }[r.hair];
  const maneFront = !kid || r.hair === 'none' ? '' : r.hair === 'spiky'
    ? `<path d="M30 60C27 34 44 21 64 21C84 21 101 34 98 60L91 47L86 57L78 45L70 56L62 45L52 57L46 47L38 58L36 50Z" fill="${hm}"/>`
    : `<path d="M30 63C26 36 43 21 64 21C85 21 102 36 98 63C96 55 93 50 88 45C87 51 81 54 74 55C76 51 77 48 77 44C70 51 58 55 46 54C49 51 50 48 51 45C42 48 35 54 30 63Z" fill="${hm}"/><path d="M42 33Q62 24 85 33" fill="none" stroke="${up(M, 0.55)}" stroke-width="4" stroke-linecap="round" opacity=".5"/>`;
  const cloth = !kid ? '' : (() => {
    const legs = both(s => `<rect x="${at(s, 7) - 4}" y="102" width="8" height="10" rx="3" fill="${dn(F, 0.06)}"/>`), base = (d: string, c = use('w')) => `<path d="${d}" fill="${c}"/>`, box = 'M50 82H78L83 105Q64 110 45 105Z';
    return legs + { dress: base('M52 82H76L91 106Q64 114 37 106Z') + `<path d="M37.5 105Q64 113 90.5 105" fill="none" stroke="${S}" stroke-width="3.5" stroke-dasharray="4 2.5"/><circle cx="64" cy="93" r="2" fill="${S}"/>`,
      hoodie: base('M48 82H80L86 106Q64 111 42 106Z') + `<path d="M54 99Q64 95 74 99L76 106H52Z" fill="${dn(W, 0.16)}"/><path d="M59 87V95M69 87V95" stroke="${S}" stroke-width="1.8" stroke-linecap="round"/>`,
      uniform: base('M50 82H78L80 98H48Z', use('s')) + base('M48 97H80L88 107Q64 113 40 107Z') + `<path d="M56 98L53 109M64 98V110M72 98L75 109" stroke="${dn(W, 0.3)}" stroke-width="1.3"/><path d="M50 84L64 95L78 84L80 90L64 100L48 90Z" fill="${W}"/><path d="M64 95L56 91V100ZM64 95L72 91V100Z" fill="${mix(W, '#e5484d', 0.75)}"/>`,
      kimono: base('M49 82H79L85 109Q64 113 43 109Z') + `<path d="M53 83L66 98M75 83L58 104" stroke="${S}" stroke-width="3"/><rect x="46" y="94" width="36" height="7.5" fill="${use('s')}"/><circle cx="64" cy="97.7" r="2.4" fill="${W}"/>`,
      overalls: base(box, use('s')) + `<path d="M54 90H74V98L83 105Q64 110 45 105L54 98Z" fill="${use('w')}"/><path d="M54 91L51 83M74 91L77 83" stroke="${W}" stroke-width="3.5"/><circle cx="56" cy="92" r="1.5" fill="#ffd766"/><circle cx="72" cy="92" r="1.5" fill="#ffd766"/>`,
      robe: base('M49 82H79L90 111Q64 116 38 111Z') + `<path d="M64 86V113" stroke="${S}" stroke-width="3.5"/><path d="M47 95Q64 100 81 95" stroke="${dn(W, 0.35)}" stroke-width="3" fill="none"/>` }[r.outfit];
  })();
  const tail = { none: '',
    cat: `<path d="M92 100C112 104 116 88 110 76C107 70 113 65 117 70" fill="none" stroke="${line}" stroke-width="11" stroke-linecap="round"/><path d="M92 100C112 104 116 88 110 76C107 70 113 65 117 70" fill="none" stroke="${kid ? M : F}" stroke-width="8.5" stroke-linecap="round"/>`,
    fox: `<path d="M90 102C104 110 122 100 121 80C120 70 114 62 109 62C108 74 96 80 90 102Z" fill="${pelt}"/><path d="M121 80C120 70 114 62 109 62C108.5 68 106 72 102.5 77C109 74 113 80 121 80Z" fill="${use('s')}"/>`,
    puff: `<circle cx="101" cy="98" r="11" fill="${use('s')}"/><circle cx="108" cy="92" r="6" fill="${use('s')}"/>`,
    dragon: `<path d="M88 100C104 112 120 104 118 86L122 84L114 74L108 86L112 87C112 96 102 98 92 90Z" fill="${pelt}"/><path d="M122 84L114 74L108 86Z" fill="${use('w')}"/>`,
    comet: `<path d="M92 98C108 98 120 84 122 62C112 74 102 78 92 80Z" fill="${use('w')}" opacity=".75"/><path d="M92 96C104 95 113 86 117 72C108 80 100 83 92 85Z" fill="${up(W, 0.6)}"/>` }[r.tail];
  const wings = { none: '',
    angel: both(s => `<g class="k-w" style="transform-origin:${at(s, 34)}px 78px"><path d="M${at(s, 30)} 72C${at(s, 48)} 50 ${at(s, 62)} 54 ${at(s, 60)} 66C${at(s, 62)} 74 ${at(s, 56)} 78 ${at(s, 54)} 79C${at(s, 53)} 86 ${at(s, 44)} 90 ${at(s, 30)} 90Z" fill="#fff"/><path d="M${at(s, 56)} 66L${at(s, 42)} 74M${at(s, 52)} 79L${at(s, 41)} 82" stroke="${dn('#ffffff', 0.16)}" stroke-width="1.6" stroke-linecap="round"/></g>`),
    bat: both(s => `<g class="k-w" style="transform-origin:${at(s, 34)}px 78px"><path d="M${at(s, 30)} 76L${at(s, 52)} 50L${at(s, 62)} 74C${at(s, 57)} 71 ${at(s, 53)} 73 ${at(s, 51)} 79C${at(s, 47)} 75 ${at(s, 42)} 78 ${at(s, 40)} 84C${at(s, 37)} 81 ${at(s, 33)} 84 ${at(s, 30)} 88Z" fill="${use('w')}"/><path d="M${at(s, 52)} 50L${at(s, 51)} 79M${at(s, 52)} 50L${at(s, 40)} 84" stroke="${dn(W, 0.4)}" stroke-width="1.3" fill="none"/></g>`),
    fairy: both(s => `<g class="k-w" opacity=".82" style="transform-origin:${at(s, 34)}px 78px"><ellipse cx="${at(s, 47)}" cy="64" rx="9" ry="19" transform="rotate(${s * 38} ${at(s, 47)} 64)" fill="${up(W, 0.62)}"/><ellipse cx="${at(s, 45)}" cy="88" rx="6" ry="12" transform="rotate(${s * 118} ${at(s, 45)} 88)" fill="${up(W, 0.45)}"/></g>`) }[r.wings];
  const cape = r.neck === 'cape' ? `<path class="k-t" d="M36 82C28 96 20 106 14 114C34 120 94 120 114 114C108 106 100 96 92 82Z" fill="${use('w')}" style="transform-origin:64px 82px"/>` : '';

  /* ears: each turns about its own foot */
  const X = b.ex, Y = b.ey;
  const shapes = { none: () => '',
    cat: (s: number) => `<path d="M${at(s, X - 13)} ${Y + 6}L${at(s, X + 6)} ${Y - 25}C${at(s, X + 8)} ${Y - 28} ${at(s, X + 11)} ${Y - 26} ${at(s, X + 11)} ${Y - 22}L${at(s, X + 15)} ${Y + 14}Z" fill="${pelt}"/><path d="M${at(s, X - 5)} ${Y + 2}L${at(s, X + 6)} ${Y - 16}L${at(s, X + 10)} ${Y + 8}Z" fill="${mix(S, '#f28ba0', 0.45)}"/>`,
    fox: (s: number) => `<path d="M${at(s, X - 13)} ${Y + 7}C${at(s, X - 4)} ${Y - 14} ${at(s, X + 6)} ${Y - 30} ${at(s, X + 14)} ${Y - 31}C${at(s, X + 20)} ${Y - 18} ${at(s, X + 20)} ${Y} ${at(s, X + 15)} ${Y + 16}Z" fill="${pelt}"/><path d="M${at(s, X + 7)} ${Y - 24}C${at(s, X + 10)} ${Y - 28} ${at(s, X + 12)} ${Y - 31} ${at(s, X + 14)} ${Y - 31}C${at(s, X + 16)} ${Y - 27} ${at(s, X + 17.5)} ${Y - 22} ${at(s, X + 18)} ${Y - 18}Z" fill="${dn(F, 0.7)}"/><path d="M${at(s, X - 3)} ${Y + 2}C${at(s, X + 2)} ${Y - 9} ${at(s, X + 7)} ${Y - 17} ${at(s, X + 11)} ${Y - 18}C${at(s, X + 14)} ${Y - 9} ${at(s, X + 13)} ${Y} ${at(s, X + 11)} ${Y + 8}Z" fill="${S}"/>`,
    bunny: (s: number) => `<g transform="rotate(${s * 9} ${at(s, X - 4)} ${Y})"><rect x="${at(s, X - 4) - 9}" y="${Y - 40}" width="18" height="52" rx="9" fill="${pelt}"/><rect x="${at(s, X - 4) - 4.5}" y="${Y - 33}" width="9" height="36" rx="4.5" fill="${mix(S, '#f28ba0', 0.4)}"/></g>`,
    bear: (s: number) => `<circle cx="${at(s, X + 4)}" cy="${Y - 6}" r="13" fill="${pelt}"/><circle cx="${at(s, X + 4)}" cy="${Y - 5}" r="7" fill="${use('s')}"/>`,
    dog: (s: number) => `<path d="M${at(s, X - 6)} ${Y - 5}C${at(s, X + 8)} ${Y - 14} ${at(s, X + 24)} ${Y - 4} ${at(s, X + 24)} ${Y + 16}C${at(s, X + 24)} ${Y + 32} ${at(s, X + 12)} ${Y + 34} ${at(s, X + 9)} ${Y + 20}C${at(s, X + 7)} ${Y + 10} ${at(s, X + 2)} ${Y + 4} ${at(s, X - 6)} ${Y - 5}Z" fill="${dn(F, 0.28)}"/>`,
    horns: (s: number) => `<path d="M${at(s, X - 8)} ${Y}C${at(s, X - 6)} ${Y - 14} ${at(s, X + 2)} ${Y - 22} ${at(s, X + 13)} ${Y - 25}C${at(s, X + 9)} ${Y - 14} ${at(s, X + 9)} ${Y - 4} ${at(s, X + 6)} ${Y + 6}Z" fill="${use('s')}"/><path d="M${at(s, X - 5)} ${Y - 9}L${at(s, X + 7)} ${Y - 5}M${at(s, X)} ${Y - 16}L${at(s, X + 8)} ${Y - 13}" stroke="${dn(S, 0.25)}" stroke-width="1.5"/>`,
    antenna: (s: number) => `<path d="M${at(s, X - 8)} ${Y + 2}Q${at(s, X - 4)} ${Y - 16} ${at(s, X + 4)} ${Y - 21}" fill="none" stroke="${dn(F, 0.35)}" stroke-width="3" stroke-linecap="round"/><circle class="k-lit" cx="${at(s, X + 5)}" cy="${Y - 23}" r="5" fill="${use('w')}"/>`,
    leaf: (s: number) => `<path d="M${at(s, X - 8)} ${Y + 4}C${at(s, X - 6)} ${Y - 18} ${at(s, X + 12)} ${Y - 26} ${at(s, X + 26)} ${Y - 20}C${at(s, X + 24)} ${Y - 2} ${at(s, X + 10)} ${Y + 8} ${at(s, X - 8)} ${Y + 4}Z" fill="${pelt}"/><path d="M${at(s, X - 4)} ${Y + 1}Q${at(s, X + 8)} ${Y - 10} ${at(s, X + 20)} ${Y - 16}" stroke="${S}" stroke-width="1.6" fill="none" stroke-linecap="round"/>` }[r.ears];
  const ears = both(s => { const e = shapes(s); return e && `<g class="k-e${s < 0 ? 'l' : 'r'}" style="transform-origin:${at(s, X)}px ${Y + 4}px">${e}</g>`; });

  /* on the body */
  const star = (x: number, z: number, q: number, c: string, o = 1) => `<path d="M${x} ${z - q}Q${x + q * 0.18} ${z - q * 0.18} ${x + q} ${z}Q${x + q * 0.18} ${z + q * 0.18} ${x} ${z + q}Q${x - q * 0.18} ${z + q * 0.18} ${x - q} ${z}Q${x - q * 0.18} ${z - q * 0.18} ${x} ${z - q}Z" fill="${c}" opacity="${o}"/>`;
  const heart = (x: number, z: number, q: number, c: string) => `<path d="M${x} ${z + q}C${x - q * 1.7} ${z - q * 0.2} ${x - q * 0.8} ${z - q * 1.3} ${x} ${z - q * 0.350}C${x + q * 0.8} ${z - q * 1.3} ${x + q * 1.7} ${z - q * 0.2} ${x} ${z + q}Z" fill="${c}"/>`;
  const coat = { none: '', belly: `<ellipse cx="64" cy="104" rx="23" ry="21" fill="${use('s')}"/>`,
    mask: `<path d="M64 ${y - 12}C78 ${y - 18} 102 ${y - 8} 106 ${y + 4}V116H22V${y + 4}C26 ${y - 8} 50 ${y - 18} 64 ${y - 12}Z" fill="${use('s')}"/>`,
    spots: [[36, 56, 7], [90, 50, 6], [97, 82, 8], [33, 90, 6], [78, 104, 7], [58, 42, 4.5]].map(([x, z, q]) => `<circle cx="${x}" cy="${z}" r="${q}" fill="${S}" opacity=".62"/>`).join(''),
    stripes: `<g fill="none" stroke="${dn(F, 0.42)}" stroke-width="5" stroke-linecap="round" opacity=".7"><path d="M64 ${b.top + 1}V${b.top + 13}M53 ${b.top + 3}L55 ${b.top + 11}M75 ${b.top + 3}L73 ${b.top + 11}M22 84H33M24 95H36M106 84H95M104 95H92"/></g>`,
    patch: `<ellipse cx="${at(1, gap + 3)}" cy="${y - 1}" rx="17" ry="19" fill="${use('s')}"/><ellipse cx="38" cy="106" rx="16" ry="13" fill="${use('s')}"/>`,
    stars: star(38, 92, 7, S) + star(92, 97, 6, S) + star(88, 52, 4, S, 0.8) + star(44, 50, 3.5, S, 0.8) + star(64, 103, 5, S, 0.9),
    moon: `<path d="M64 20C110 20 118 60 112 96C108 114 80 120 64 116C92 108 100 88 96 66C93 46 82 32 64 28Z" fill="${S}" opacity=".7"/><circle cx="42" cy="54" r="4.5" fill="${S}" opacity=".55"/><circle cx="37" cy="95" r="6" fill="${S}" opacity=".55"/><circle cx="54" cy="104" r="3" fill="${S}" opacity=".55"/>` }[r.coat];
  const cheeks = { none: '', blush: both(s => `<ellipse cx="${at(s, gap + 10)}" cy="${y + 10}" rx="6.5" ry="4" fill="#ff7d8c" opacity=".5"/>`), freckles: both(s => [[6, 8], [11, 6.5], [10, 11]].map(([x, z]) => `<circle cx="${at(s, gap + x)}" cy="${y + z}" r="1.3" fill="${dn(F, 0.45)}" opacity=".8"/>`).join('')), hearts: both(s => heart(at(s, gap + 10), y + 10, 4.2, '#ff7d8c')) }[r.cheeks];

  /* the face */
  const glad = mood === 'happy' || mood === 'hop' || ['love', 'dance', 'cheer', 'sing', 'wave'].includes(trick);
  const shut = blink || mood === 'sleep' || mood === 'yawn' || trick === 'sneeze' || trick === 'stretch', wide = mood === 'listen' || mood === 'alarm' || mood === 'drag';
  const robot = r.eyes === 'visor', ink = robot ? E : E, sw = 3 * n;
  const eyeOne = (s: 1 | -1) => {
    const x = at(s, gap), k = n * (wide ? 1.180 : 1);
    if (trick === 'love') return heart(x, y, 7 * n, '#ff4d67');
    if (mood === 'dizzy') return `<path d="M${x - 5 * n} ${y - 5 * n}l${10 * n} ${10 * n}m0 ${-10 * n}l${-10 * n} ${10 * n}" stroke="${ink}" stroke-width="${sw}" stroke-linecap="round"/>`;
    if (shut) return `<path d="M${x - 6 * n} ${y}q${6 * n} ${5 * n} ${12 * n} 0" fill="none" stroke="${ink}" stroke-width="${sw}" stroke-linecap="round"/>`;
    if (glad) return `<path d="M${x - 6.5 * n} ${y + 3}q${6.5 * n} ${-9 * n} ${13 * n} 0" fill="none" stroke="${ink}" stroke-width="${sw + 0.4}" stroke-linecap="round"/>`;
    const shine = (rx: number, ry: number) => `<circle cx="${x - rx * 0.3}" cy="${y - ry * 0.380}" r="${rx * 0.360}" fill="#fff"/><circle cx="${x + rx * 0.350}" cy="${y + ry * 0.4}" r="${rx * 0.180}" fill="#fff" opacity=".8"/>`;
    switch (r.eyes) {
      case 'dot': return `<ellipse cx="${x}" cy="${y}" rx="${3.8 * k}" ry="${4.6 * k}" fill="${ink}"/><circle cx="${x - 1.2 * k}" cy="${y - 1.6 * k}" r="${1.2 * k}" fill="#fff"/>`;
      case 'big': return `<circle cx="${x}" cy="${y}" r="${10 * k}" fill="#fff"/><circle cx="${x}" cy="${y}" r="${10 * k}" fill="none" stroke="${line}" stroke-opacity=".25"/><g class="k-p"><circle cx="${x}" cy="${y + 0.5}" r="${7 * k}" fill="${ink}"/>${shine(7 * k, 7 * k)}</g>`;
      case 'sleepy': return `<ellipse cx="${x}" cy="${y}" rx="${7 * k}" ry="${7.5 * k}" fill="${ink}"/>${shine(7 * k, 7 * k)}<path d="M${x - 9 * k} ${y - 9 * k}H${x + 9 * k}V${y - 1.5 * k}H${x - 9 * k}Z" fill="${F}"/><path d="M${x - 8 * k} ${y - 1.5 * k}H${x + 8 * k}" stroke="${ink}" stroke-width="2.2" stroke-linecap="round"/>`;
      case 'star': return `<ellipse cx="${x}" cy="${y}" rx="${7.5 * k}" ry="${8.5 * k}" fill="${ink}"/>${star(x, y, 6 * k, '#ffe08a')}`;
      case 'button': return `<circle cx="${x}" cy="${y}" r="${7 * k}" fill="${ink}"/><circle cx="${x}" cy="${y}" r="${5 * k}" fill="none" stroke="#fff" stroke-opacity=".35"/><g fill="#fff" opacity=".7">${[[-1.7, -1.7], [1.7, -1.7], [-1.7, 1.7], [1.7, 1.7]].map(([a, c]) => `<circle cx="${x + a * k}" cy="${y + c * k}" r="${0.9 * k}"/>`).join('')}</g>`;
      case 'cat': return `<ellipse cx="${x}" cy="${y}" rx="${8 * k}" ry="${8.5 * k}" fill="${up(W, 0.35)}"/><g class="k-p"><ellipse cx="${x}" cy="${y}" rx="${(wide ? 5 : 2.6) * k}" ry="${7 * k}" fill="${ink}"/><circle cx="${x - 2 * k}" cy="${y - 3 * k}" r="${1.9 * k}" fill="#fff"/></g>`;
      case 'anime': return `<ellipse cx="${x}" cy="${y}" rx="${7 * k}" ry="${9 * k}" fill="#fff"/><g class="k-p"><ellipse cx="${x}" cy="${y + 0.5}" rx="${6 * k}" ry="${8.3 * k}" fill="url(#${id}i)"/><ellipse cx="${x}" cy="${y}" rx="${2.6 * k}" ry="${4 * k}" fill="${dn(E, 0.8)}"/>${shine(6 * k, 8 * k)}</g><path d="M${x - s * 6.5 * k} ${y - 6.5 * k}Q${x} ${y - 12 * k} ${x + s * 7 * k} ${y - 6 * k}L${x + s * 9.5 * k} ${y - 7.5 * k}" fill="none" stroke="${dn(kid ? M : F, 0.65)}" stroke-width="${2.3 * k}" stroke-linecap="round" stroke-linejoin="round"/>`;
      case 'visor': return `<rect class="k-p" x="${x - 3.2 * k}" y="${y - 6 * k}" width="${6.4 * k}" height="${12 * k}" rx="${3.2 * k}" fill="${ink}"/>`;
      default: return `<ellipse cx="${x}" cy="${y}" rx="${6.5 * k}" ry="${8 * k}" fill="${ink}"/>${shine(6.5 * k, 8 * k)}`;
    }
  };
  const panel = robot ? `<rect x="${64 - gap - 15}" y="${y - 14}" width="${gap * 2 + 30}" height="29" rx="13" fill="#10151d"/><rect x="${64 - gap - 15}" y="${y - 14}" width="${gap * 2 + 30}" height="29" rx="13" fill="${use('r')}" opacity=".5"/>` : '';
  const m = y + 11, talk = mood === 'talk' || trick === 'sing' || trick === 'eat';
  const o = `<path d="M58.5 ${m}h11c0 4 -2 7.5 -5.5 7.500s-5.5 -3.5 -5.5 -7.500Z" fill="${dn('#7a2436', 0.2)}"/><ellipse cx="64" cy="${m + 5.6}" rx="3" ry="1.9" fill="#ff8b98"/>`;
  const pen = `fill="none" stroke="${robot ? ink : dn(F, 0.72)}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"`;
  const mouth = r.mouth === 'beak' && !kid ? `<path class="${talk ? 'k-m' : ''}" style="transform-origin:64px ${m}px" d="M58 ${m - 3}H70L64 ${m + 5}Z" fill="${use('w')}"/>`
    : talk || mood === 'yawn' || r.mouth === 'open' || trick === 'cheer' ? (r.mouth === 'none' && !talk ? '' : `<g class="${talk ? 'k-m' : ''}" style="transform-origin:64px ${m}px">${o}</g>`)
      : { smile: `<path d="M59 ${m}q5 5 10 0" ${pen}/>`, cat: `<path d="M57 ${m}q3.5 4.2 7 0q3.5 4.2 7 0" ${pen}/><path d="M62 ${m - 3.5}h4l-2 2.200Z" fill="${mix(S, '#f0647c', 0.7)}"/>`, beak: '', fang: `<path d="M57 ${m}q7 5 14 0" ${pen}/><path d="M66 ${m + 1.9}l1.6 4l1.9 -4.800Z" fill="#fff"/>`, tiny: `<path d="M62 ${m}q2 2.2 4 0" ${pen}/>`, none: '', open: '' }[r.mouth];

  /* what it wears; the hat stands on the top of its head */
  const H = b.top, w = use('w'), wd = dn(W, 0.35);
  const hat = { none: '',
    crown: `<path d="M48 ${H + 5}L45 ${H - 13}L55 ${H - 5}L64 ${H - 17}L73 ${H - 5}L83 ${H - 13}L80 ${H + 5}Q64 ${H + 9} 48 ${H + 5}Z" fill="#ffc94a"/><path d="M48 ${H + 5}Q64 ${H + 9} 80 ${H + 5}L80.7 ${H + 0.5}Q64 ${H + 4.5} 47.3 ${H + 0.5}Z" fill="#e79b22"/><circle cx="64" cy="${H - 1}" r="2.8" fill="${W}"/>`,
    beanie: `<path d="M41 ${H + 10}C41 ${H - 14} 87 ${H - 14} 87 ${H + 10}Z" fill="${w}"/><rect x="38" y="${H + 5}" width="52" height="9" rx="4.5" fill="${up(W, 0.35)}"/><circle cx="64" cy="${H - 11}" r="6" fill="${up(W, 0.55)}"/>`,
    party: `<path d="M50 ${H + 7}L66 ${H - 25}L79 ${H + 6}Q64 ${H + 11} 50 ${H + 7}Z" fill="${w}"/><path d="M55 ${H - 2}L76 ${H - 1}M60 ${H - 12}L72 ${H - 11}" stroke="#fff" stroke-width="3" opacity=".75"/><circle cx="66" cy="${H - 25}" r="5" fill="#ffe08a"/>`,
    halo: `<g class="k-lit"><ellipse cx="64" cy="${H - 13}" rx="19" ry="5.5" fill="none" stroke="#ffd766" stroke-width="4"/><ellipse cx="64" cy="${H - 14}" rx="19" ry="5.5" fill="none" stroke="#fff3c4" stroke-width="1.3"/></g>`,
    witch: `<path d="M36 ${H + 9}C46 ${H + 1} 54 ${H + 2} 55 ${H - 8}C57 ${H - 20} 66 ${H - 27} 79 ${H - 24}C72 ${H - 19} 73 ${H - 10} 75 ${H - 2}C78 ${H + 2} 86 ${H + 3} 93 ${H + 9}C76 ${H + 16} 52 ${H + 16} 36 ${H + 9}Z" fill="${w}"/><path d="M53.5 ${H - 1}Q64 ${H + 4} 76 ${H - 1}L77 ${H + 4}Q64 ${H + 9} 51 ${H + 4}Z" fill="${wd}"/><rect x="60" y="${H}" width="8" height="7" rx="1.5" fill="none" stroke="#ffc94a" stroke-width="2"/>`,
    flower: `<g transform="translate(${at(1, X)} ${Y - 3})">${[0, 72, 144, 216, 288].map(a => `<ellipse cy="-6.5" rx="4.8" ry="6.5" fill="${up(W, 0.3)}" transform="rotate(${a})"/>`).join('')}<circle r="4.2" fill="#ffd766"/></g>`,
    phones: `<path d="M27 ${y - 4}C27 ${H - 20} 101 ${H - 20} 101 ${y - 4}" fill="none" stroke="${wd}" stroke-width="5"/>${both(s => `<rect x="${at(s, 38) - 6.5}" y="${y - 11}" width="13" height="23" rx="6.5" fill="${w}"/>`)}`,
    cap: `<path d="M42 ${H + 9}C42 ${H - 13} 86 ${H - 13} 86 ${H + 9}Z" fill="${w}"/><path d="M78 ${H + 5}C94 ${H + 3} 104 ${H + 8} 105 ${H + 13}C94 ${H + 11} 84 ${H + 13} 72 ${H + 11}Z" fill="${wd}"/><circle cx="64" cy="${H - 8}" r="2.5" fill="${wd}"/>`,
    bow: `<g transform="translate(${at(1, X - 2)} ${Y - 2}) rotate(14)"><path d="M0 0C-6 -10 -17 -9 -16 0C-17 9 -6 10 0 0C6 -10 17 -9 16 0C17 9 6 10 0 0Z" fill="${w}"/><circle r="4" fill="${wd}"/></g>`,
    sprout: `<path d="M64 ${H + 3}Q63 ${H - 6} 65 ${H - 12}" stroke="#5c8f3d" stroke-width="3" fill="none" stroke-linecap="round"/><path d="M65 ${H - 11}C54 ${H - 12} 49 ${H - 20} 49 ${H - 25}C59 ${H - 25} 65 ${H - 20} 65 ${H - 11}Z" fill="#8cc152"/><path d="M65 ${H - 11}C66 ${H - 20} 74 ${H - 25} 83 ${H - 23}C82 ${H - 14} 75 ${H - 10} 65 ${H - 11}Z" fill="#a5d66a"/>` }[r.hat];
  const N = y + 21;
  const neck_ = { none: '', scarf: `<path d="M31 ${N - 2}Q64 ${N + 13} 97 ${N - 2}L98 ${N + 7}Q64 ${N + 22} 30 ${N + 7}Z" fill="${w}"/><path class="k-t" style="transform-origin:82px ${N + 8}px" d="M76 ${N + 9}L88 ${N + 6}L92 ${N + 25}L81 ${N + 27}Z" fill="${wd}"/>`,
    bowtie: `<path d="M64 ${N + 4}C56 ${N - 5} 47 ${N - 4} 48 ${N + 4}C47 ${N + 12} 56 ${N + 13} 64 ${N + 4}C72 ${N - 5} 81 ${N - 4} 80 ${N + 4}C81 ${N + 12} 72 ${N + 13} 64 ${N + 4}Z" fill="${w}"/><circle cx="64" cy="${N + 4}" r="3.8" fill="${wd}"/>`,
    bell: `<path d="M32 ${N - 1}Q64 ${N + 13} 96 ${N - 1}" stroke="${W}" stroke-width="4.5" fill="none" stroke-linecap="round"/><g class="k-t" style="transform-origin:64px ${N + 5}px"><circle cx="64" cy="${N + 11}" r="6.5" fill="#ffc94a"/><path d="M58 ${N + 11}h12M64 ${N + 13}v3" stroke="#a86a12" stroke-width="1.6" stroke-linecap="round"/><circle cx="62" cy="${N + 8}" r="1.5" fill="#fff" opacity=".8"/></g>`,
    cape: `<path d="M34 ${N - 2}Q64 ${N + 11} 94 ${N - 2}" stroke="${W}" stroke-width="5" fill="none" stroke-linecap="round"/><circle cx="64" cy="${N + 5}" r="4.5" fill="#ffc94a"/>`,
    pendant: `<path d="M36 ${N - 3}Q64 ${N + 12} 92 ${N - 3}" stroke="${wd}" stroke-width="2" fill="none"/><g class="k-lit"><path d="M64 ${N + 5}l6 7l-6 8l-6 -8Z" fill="${w}"/><path d="M64 ${N + 5}l2 7l-2 8l-6 -8Z" fill="#fff" opacity=".35"/></g>` }[r.neck], neck = kid && neck_ ? `<g transform="translate(64 ${N + 2}) scale(.52) translate(-64 ${-N - 2})">${neck_}</g>` : neck_;

  /* paws, feet, and what it holds */
  const ax = b.arm ?? 33, ay = y + 26;
  const paw = (s: 1 | -1) => `<g class="k-a${s < 0 ? 'l' : 'r'}" style="transform-origin:${at(s, ax + (kid ? -2 : 1))}px ${ay - (kid ? 5 : 7)}px"><g transform="rotate(${s * (kid ? -24 : -18)} ${at(s, ax)} ${ay})">${kid ? `<rect x="${at(s, ax) - 4.2}" y="${ay - 6}" width="8.4" height="17" rx="4.2" fill="${r.outfit === 'uniform' || r.outfit === 'overalls' ? use('s') : use('w')}"/><circle cx="${at(s, ax)}" cy="${ay + 11}" r="3.8" fill="${F}"/>` : `<ellipse cx="${at(s, ax)}" cy="${ay}" rx="6.5" ry="10" fill="${use('f')}"/><ellipse cx="${at(s, ax)}" cy="${ay}" rx="6.5" ry="10" fill="none" stroke="${line}" stroke-opacity=".28"/>`}</g></g>`;
  const feet = b.feet === false ? '' : kid ? both(s => `<ellipse class="k-f${s < 0 ? 'l' : 'r'}" cx="${at(s, 8)}" cy="112.5" rx="6.5" ry="4.5" fill="${dn(W, 0.45)}"/>`) : both(s => `<ellipse class="k-f${s < 0 ? 'l' : 'r'}" cx="${at(s, 16)}" cy="113" rx="11" ry="6.5" fill="${dn(F, 0.12)}"/>`);
  const held: Partial<Record<Trick, string>> = {
    eat: `<g class="k-h"><circle cx="64" cy="${m + 15}" r="9" fill="#c98b4b"/><g fill="#5b3216"><circle cx="61" cy="${m + 12}" r="1.6"/><circle cx="67" cy="${m + 14}" r="1.6"/><circle cx="63" cy="${m + 19}" r="1.6"/></g></g>`,
    read: `<g class="k-h"><path d="M38 ${m + 9}Q51 ${m + 5} 64 ${m + 10}Q77 ${m + 5} 90 ${m + 9}V${m + 27}Q77 ${m + 23} 64 ${m + 28}Q51 ${m + 23} 38 ${m + 27}Z" fill="${w}"/><path d="M64 ${m + 10}V${m + 28}" stroke="${wd}" stroke-width="2"/></g>`,
    work: `<g><rect x="40" y="${m + 6}" width="48" height="24" rx="4" fill="#2a2d36"/><rect x="40" y="${m + 6}" width="48" height="24" rx="4" fill="${use('r')}" opacity=".4"/><circle class="k-lit" cx="64" cy="${m + 18}" r="4" fill="${W}"/><rect x="34" y="${m + 29}" width="60" height="4.5" rx="2.2" fill="#4a4f5c"/></g>`,
  };
  const float = (k: string, list: number[][], one: (x: number, z: number, q: number) => string) => list.map(([x, z, q], i) => `<g class="k-o" style="animation-delay:${(-i * 0.9).toFixed(1)}s">${one(x, z, q)}</g>`).join('') + (k && '');
  const place = [[17, 40, 5], [111, 34, 6], [12, 74, 3.5], [116, 62, 4], [94, 16, 4]];
  const aura = trick === 'sing' ? float('', place, (x, z, q) => `<path d="M${x} ${z + q}V${z - q}l${q * 1.2} ${-q * 0.3}V${z + q * 0.7}" stroke="${W}" stroke-width="1.8" fill="none"/><circle cx="${x - q * 0.4}" cy="${z + q}" r="${q * 0.450}" fill="${W}"/>`)
    : trick === 'love' ? float('', place, (x, z, q) => heart(x, z, q, '#ff6b81'))
      : { none: '', stars: float('', place, (x, z, q) => star(x, z, q, '#ffe08a')), hearts: float('', place, (x, z, q) => heart(x, z, q * 0.850, '#ff7d8c')), bubbles: float('', place, (x, z, q) => `<circle cx="${x}" cy="${z}" r="${q}" fill="${up(W, 0.6)}" fill-opacity=".25" stroke="${up(W, 0.6)}" stroke-width="1.2"/><circle cx="${x - q * 0.3}" cy="${z - q * 0.3}" r="${q * 0.250}" fill="#fff"/>`), sparks: float('', place, (x, z, q) => `<path d="M${x} ${z - q}C${x + q} ${z} ${x + q * 0.7} ${z + q} ${x} ${z + q}C${x - q * 0.7} ${z + q} ${x - q} ${z} ${x} ${z - q}Z" fill="#ffae42"/>`) }[r.aura];

  const [lx, ly] = mood === 'think' ? [0.5, -0.9] : mood === 'look' ? [0, -0.6] : trick === 'read' || trick === 'work' ? [0, 0.8] : eye;
  const face = `<g class="k-face"${/* the whole face leans to where it looks, the pupils a little further */ ''} transform="translate(${(lx * 2.6).toFixed(2)} ${(ly * 2).toFixed(2)})">${panel}${cheeks}<g class="k-eyes" style="--lx:${(lx * 1.8).toFixed(2)}px;--ly:${(ly * 1.6).toFixed(2)}px;transform-origin:64px ${y}px">${both(eyeOne)}</g>${mouth}</g>`;
  if (layers) {
    const pic = (l: keyof Layers) => (/^data:image\/(png|webp);base64,[A-Za-z0-9+/=]+$/.test(layers[l] ?? '') ? `<image href="${layers[l]}" x="${BOX.x}" y="${BOX.y}" width="${BOX.w}" height="${BOX.w}"/>` : '');
    const part = (l: keyof Layers, k: string, x: number, z: number) => pic(l) && `<g class="${k}" style="transform-origin:${x}px ${z}px">${pic(l)}</g>`;
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="-6 -17 140 140" class="kin m-${mood}${trick ? ' t-' + trick : ''} drawn"><style>${MOVES}${DRAWN}</style><defs>${defs}</defs><g class="k-all">${part('tail', 'k-t', 97, 96)}${part('fl', 'k-fl', 48, 108)}${part('fr', 'k-fr', 80, 108)}<g class="k-b">${part('el', 'k-el', 44, 32)}${part('er', 'k-er', 84, 32)}${pic('body')}${bare ? '' : face}${held[trick as Trick] ?? ''}${part('al', 'k-al', 29, 74)}${part('ar', 'k-ar', 99, 74)}</g></g>${aura}</svg>`;
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="-6 -17 140 140" class="kin m-${mood}${trick ? ' t-' + trick : ''}"><style>${MOVES}</style><defs>${defs}</defs><g class="k-all"><g transform="translate(64 113) scale(${r.wide} ${r.tall}) translate(-64 -113)">${wings}${cape}<g class="k-t" style="transform-origin:92px 98px">${tail}</g>${feet}<g class="k-b">${maneBack}${cloth}${neck && kid ? neck : ''}${kid ? both(paw) : ''}${kid ? '' : ears}<path d="${b.d}" fill="${use('f')}"/><g clip-path="url(#${id}c)">${coat}<path d="${b.d}" fill="${use('r')}" opacity=".5"/></g><path d="${b.d}" fill="none" stroke="${line}" stroke-opacity=".22" stroke-width="1.2"/>${kid ? '' : neck}${face}${maneFront}${kid ? ears : ''}${hat}${held[trick as Trick] ?? ''}${kid ? '' : both(paw)}</g></g></g>${aura}</svg>`;
}

/** The same as an address an <img> can take; `still` for the little pictures one chooses by. */
export const petPicture = (r: Recipe, how: Drawn = {}, still = false) => {
  const svg = drawPet(r, how);
  return 'data:image/svg+xml,' + encodeURIComponent(still ? svg.replace(/<style>.*?<\/style>/, '') : svg);
};

/** Arms drawn by hand already reach outwards: they swing up from there instead of all the way round. */
const DRAWN = `.kin.drawn .k-al{--up:58deg}.kin.drawn .k-ar{--up:-58deg}.kin.drawn:is(.m-alarm,.m-drag,.t-cheer) .k-al,.kin.drawn:is(.m-alarm,.m-drag,.t-cheer) .k-ar{transform:rotate(var(--up))}.kin.drawn:is(.m-think,.t-eat,.t-read,.t-shy) :is(.k-al,.k-ar){transform:none}.kin.drawn:is(.t-wave) .k-ar,.kin.drawn:is(.t-dance,.t-stretch) :is(.k-al,.k-ar){animation-name:k-raise}.kin.drawn.t-work :is(.k-al,.k-ar){animation-name:k-step}@keyframes k-raise{from{transform:none}to{transform:rotate(var(--up))}}`;
/** Its movements. A calm mood moves once or twice and rests, so that nothing is drawn sixty times a second while it only sits there. */
const MOVES = `.kin *{transform-box:view-box}.kin .k-all,.kin .k-b{transform-origin:64px 113px}.kin .k-p{transform:translate(var(--lx),var(--ly))}
.kin .k-t{animation:k-wag .7s ease-in-out 4 alternate}.kin .k-el,.kin .k-er{animation:k-ear 1.9s ease-in-out 1 .5s}.kin .k-er{animation-delay:.62s}.kin .k-w{animation:k-flap .5s ease-in-out 6 alternate}
.kin .k-o{animation:k-float 2.8s ease-in-out 3 alternate}
.kin.m-idle .k-b,.kin.m-look .k-b{animation:k-breathe 1.8s ease-in-out 4 alternate}.kin.m-sleep .k-b{animation:k-sleep 2.4s ease-in-out 6 alternate}.kin.m-sit .k-b{transform:translateY(3px) scaleY(.95)}
.kin.m-walk .k-all{animation:k-waddle .34s ease-in-out infinite alternate}.kin.m-walk .k-fl{animation:k-step .34s ease-in-out infinite alternate}.kin.m-walk .k-fr{animation:k-step .34s ease-in-out infinite alternate-reverse}
.kin.m-hop .k-b{animation:k-hop .5s cubic-bezier(.3,1.5,.6,1) 1}.kin.m-happy .k-b{animation:k-bounce .32s ease-in-out 6 alternate}.kin.m-happy .k-t{animation-duration:.18s;animation-iteration-count:12}
.kin.m-yawn .k-b{animation:k-stretch 1.4s ease-in-out 1}.kin.m-think .k-b{animation:k-tilt 1.3s ease-in-out infinite alternate}.kin.m-think .k-ar{transform:rotate(-128deg)}
.kin.m-talk .k-b{animation:k-bounce .42s ease-in-out infinite alternate}.kin .k-m{animation:k-talk .19s ease-in-out infinite alternate}.kin.m-listen .k-el{animation:none;transform:rotate(-9deg)}.kin.m-listen .k-er{animation:none;transform:rotate(9deg)}
.kin.m-listen .k-b{transform:rotate(-4deg)}.kin.m-alarm .k-all{animation:k-shake .09s linear 24 alternate}.kin.m-alarm .k-al{transform:rotate(140deg) translateY(5px)}.kin.m-alarm .k-ar{transform:rotate(-140deg) translateY(5px)}
.kin.m-drag .k-al{transform:rotate(120deg) translateY(4px)}.kin.m-drag .k-ar{transform:rotate(-120deg) translateY(4px)}.kin.m-drag .k-fl,.kin.m-drag .k-fr{animation:k-step .2s ease-in-out infinite alternate}.kin.m-dizzy .k-b{animation:k-tilt .28s ease-in-out 6 alternate}
.kin.t-wave .k-ar{animation:k-wave .22s ease-in-out 8 alternate}.kin.t-wave .k-b{animation:k-lean 2.1s cubic-bezier(.3,1.45,.5,1) 1}.kin.t-dance .k-b{animation:k-dance 1.875s cubic-bezier(.3,1.45,.5,1) 4}.kin.t-dance .k-al{animation:k-danceL 1.875s cubic-bezier(.3,1.45,.5,1) 4 .05s both}.kin.t-dance .k-ar{animation:k-danceR 1.875s cubic-bezier(.3,1.45,.5,1) 4 .05s both}.kin.t-dance .k-h{animation:k-nod 1.875s cubic-bezier(.3,1.45,.5,1) 4 .08s}.kin.t-dance .k-fl{animation:k-foot 1.875s ease-in-out 4}.kin.t-dance .k-fr{animation:k-foot 1.875s ease-in-out 4 -.47s}
.kin.t-spin .k-all{animation:k-spin .55s ease-in-out 2}.kin.t-flip .k-all{transform-origin:64px 74px;animation:k-flip .85s cubic-bezier(.4,0,.3,1) 1}.kin.t-roll .k-all{transform-origin:64px 76px;animation:k-roll 1.5s ease-in-out 1}
.kin.t-stretch .k-b{animation:k-stretch 1.8s ease-in-out 1}.kin.t-stretch .k-al{animation:k-armL .9s ease-in-out 2 alternate}.kin.t-stretch .k-ar{animation:k-armR .9s ease-in-out 2 alternate}
.kin.t-eat .k-al,.kin.t-read .k-al,.kin.t-work .k-al{transform:rotate(-48deg)}.kin.t-eat .k-ar,.kin.t-read .k-ar,.kin.t-work .k-ar{transform:rotate(48deg)}.kin.t-eat .k-h{animation:k-nibble .3s ease-in-out 8 alternate}.kin.t-read .k-h{animation:k-breathe 1.4s ease-in-out 3 alternate}
.kin.t-work .k-al{animation:k-typeL .16s ease-in-out 24 alternate}.kin.t-work .k-ar{animation:k-typeR .16s ease-in-out 24 alternate-reverse}
.kin.t-peek .k-all{animation:k-peek 2.2s ease-in-out 1}.kin.t-sneeze .k-b{animation:k-sneeze .9s ease-in 1}.kin.t-love .k-b,.kin.t-sing .k-b{animation:k-tilt .5s ease-in-out 6 alternate}
.kin.t-cheer .k-b{animation:k-hop .5s ease-in-out 4}.kin.t-cheer .k-al{transform:rotate(142deg) translateY(6px)}.kin.t-cheer .k-ar{transform:rotate(-142deg) translateY(6px)}.kin.t-shy .k-b{animation:k-shy 1.8s ease-in-out 1}.kin.t-shy .k-al{transform:rotate(-118deg) translateY(-4px)}.kin.t-shy .k-ar{transform:rotate(118deg) translateY(-4px)}
.kin.t-wiggle .k-b{animation:k-wiggle .14s ease-in-out 12 alternate}
@keyframes k-wag{from{transform:rotate(-7deg)}to{transform:rotate(9deg)}}@keyframes k-ear{0%,60%,100%{transform:none}70%{transform:rotate(-11deg)}80%{transform:rotate(5deg)}}@keyframes k-flap{from{transform:none}to{transform:scaleX(.78) rotate(-4deg)}}
@keyframes k-float{from{transform:translateY(3px);opacity:.45}to{transform:translateY(-5px);opacity:1}}@keyframes k-breathe{from{transform:none}to{transform:scale(1.012,.978)}}@keyframes k-sleep{from{transform:translateY(2px) scale(1.02,.95)}to{transform:translateY(2px) scale(1.045,.9)}}
@keyframes k-waddle{from{transform:rotate(-5deg)}to{transform:rotate(5deg)}}@keyframes k-step{from{transform:none}to{transform:translateY(-4px)}}@keyframes k-hop{0%,100%{transform:none}22%{transform:scale(1.13,.82);animation-timing-function:cubic-bezier(.1,.8,.3,1)}52%{transform:translateY(-19px) scale(.93,1.1);animation-timing-function:cubic-bezier(.7,0,.9,.5)}76%{transform:scale(1.11,.86)}90%{transform:scale(.98,1.03)}}
@keyframes k-bounce{from{transform:scale(1.04,.95)}to{transform:translateY(-5px) scale(.97,1.05)}}@keyframes k-stretch{0%,100%{transform:none}30%{transform:scale(1.08,.88)}65%{transform:scale(.9,1.12)}}@keyframes k-tilt{from{transform:rotate(-5deg)}to{transform:rotate(5deg)}}
@keyframes k-talk{from{transform:scaleY(.35)}to{transform:scaleY(1.1)}}@keyframes k-shake{from{transform:translateX(-2px) rotate(-3deg)}to{transform:translateX(2px) rotate(3deg)}}@keyframes k-wave{from{transform:rotate(-112deg) translateY(6px)}to{transform:rotate(-152deg) translateY(6px)}}
@keyframes k-dance{0%,100%{transform:scale(1.08,.89)}12.5%{transform:translate(-8px,-6px) rotate(-10deg) scale(.95,1.07)}25%{transform:translate(-8px) rotate(-6deg) scale(1.07,.91)}37.5%{transform:translate(8px,-6px) rotate(10deg) scale(.95,1.07)}50%{transform:translate(8px) rotate(6deg) scale(1.07,.91)}62.5%{transform:translateY(-17px) rotate(-4deg) scale(.92,1.11)}75%{transform:scale(1.12,.84)}87.5%{transform:translateY(-17px) rotate(4deg) scale(.92,1.11)}}@keyframes k-danceL{0%,50%,100%{transform:rotate(24deg)}12.5%{transform:rotate(142deg)}25%{transform:rotate(112deg)}37.5%{transform:rotate(-34deg)}62.5%,87.5%{transform:rotate(150deg)}75%{transform:rotate(66deg)}}@keyframes k-danceR{0%,25%,100%{transform:rotate(-24deg)}37.5%{transform:rotate(-142deg)}50%{transform:rotate(-112deg)}12.5%{transform:rotate(34deg)}62.5%,87.5%{transform:rotate(-150deg)}75%{transform:rotate(-66deg)}}@keyframes k-nod{0%,25%,50%,75%,100%{transform:translateY(3px)}12.5%{transform:rotate(-5deg)}37.5%{transform:rotate(5deg)}62.5%,87.5%{transform:translateY(-2px)}}@keyframes k-foot{0%,20%,50%,75%,100%{transform:none}37.5%{transform:translateY(-6px)}62.5%,87.5%{transform:translateY(-12px)}}@keyframes k-lean{0%,100%{transform:none}18%,80%{transform:rotate(-6deg) scale(.98,1.03)}}@keyframes k-armL{from{transform:none}to{transform:rotate(140deg)}}@keyframes k-armR{from{transform:rotate(-140deg)}to{transform:none}}
@keyframes k-spin{0%,100%{transform:none}14%{transform:scale(1.1,.86)}50%{transform:translateY(-12px) scale(-.96,1.08)}84%{transform:scale(1.08,.88)}}@keyframes k-flip{0%{transform:none}15%{transform:translateY(5px) scale(1.06,.9)}55%{transform:translateY(-14px) rotate(200deg) scale(.86)}100%{transform:rotate(360deg)}}@keyframes k-roll{0%,100%{transform:none}50%{transform:translateX(10px) rotate(180deg) scale(.86)}}
@keyframes k-nibble{from{transform:none}to{transform:translateY(-4px)}}@keyframes k-typeL{from{transform:rotate(-48deg)}to{transform:rotate(-58deg)}}@keyframes k-typeR{from{transform:rotate(48deg)}to{transform:rotate(58deg)}}
@keyframes k-peek{0%,100%{transform:none}25%,60%{transform:translateY(58px)}75%{transform:translateY(-4px)}}@keyframes k-sneeze{0%,100%{transform:none}55%{transform:rotate(-9deg) scale(1.03,1.05)}70%{transform:rotate(12deg) scale(1.05,.86)}}@keyframes k-shy{0%,100%{transform:none}40%,70%{transform:translateY(3px) scale(.94) rotate(-5deg)}}@keyframes k-wiggle{from{transform:translateX(-2.500px) rotate(-2deg)}to{transform:translateX(2.500px) rotate(2deg)}}
@media (prefers-reduced-motion:reduce){.kin *{animation:none!important}}`.replace(/\n/g, '');
