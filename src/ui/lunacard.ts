// The Luna card: what somebody chose for theirs, which of it they may wear, and the card itself, drawn by the graphics card. It is drawn
// when something about it changes and while it is tilted; at rest it costs nothing.
import { SCENES, hexRgb } from './material';

/** What the card is made of, and after how many days of Luna it may be worn. */
export const METALS = { ceramic: 0, silver: 0, blood: 0, glass: 0, liquid: 90, ember: 180, eclipse: 365, moonstone: 730, gold: 0, carbon: 0, foil: 0 } as const;
export type Metal = keyof typeof METALS;
export const MARKINGS = ['none', 'folds', 'rosette', 'lines', 'rings', 'craters', 'waves', 'honeycomb', 'weave', 'stars', 'scales', 'rays'] as const;
/** What is pressed into the card, and the stones that are set in it, with the colour each comes in. */
export const SIGNS = ['moon', 'logo', 'pet', 'star', 'spark', 'heart', 'bolt', 'crown', 'planet', 'comet', 'flower', 'leaf', 'wave', 'eye', 'infinity', 'paw'] as const;
export const STONES = { gem: '#E0323C', tear: '#4F8FE0', emerald: '#3FAE74', trillion: '#E2A93B', pearl: '#EFE7E4' } as const;
export type Kind = (typeof SIGNS)[number] | keyof typeof STONES;
const KINDS = [...SIGNS, ...Object.keys(STONES)] as Kind[];
export const isStone = (k: Kind): k is keyof typeof STONES => k in STONES;
/** Where it lies (0…1 from the left and the top), its radius on a card 430 wide, and how far it is turned. */
export type Thing = { kind: Kind; x: number; y: number; size: number; turn: number; /** A stone's colour. */ ink: string };
export const EDGES = ['none', 'line', 'double', 'beads', 'notches'] as const;
export const HANDS = ['round', 'plain', 'mono', 'serif', 'script', 'wide'] as const;
export type Spot = [number, number];
export type LunaCard = {
  metal: Metal; ink: string; /** Other colours that were dropped on it: where, and which. */ drops: [number, number, string][];
  marking: (typeof MARKINGS)[number]; /** How deep the marking is cut, and how much it shines: 0…1. */ depth: number; gloss: number;
  /** Where the marking grows from (null: where the account's number says), how large it is (0.5: as it comes) and how far it is turned. */
  spot: Spot | null; scale: number; turn: number;
  name: string; line: string; hand: (typeof HANDS)[number]; /** Where the name begins. */ nameAt: Spot;
  things: Thing[]; edge: (typeof EDGES)[number];
  /** What was written on it by hand: strokes of x,y in 0…999 of the whole card, "120,400 130,420|…". */
  sign: string;
  /** The light behind it. */
  scene: (typeof SCENES)[number]; glow: string;
};
export const CARD: LunaCard = { metal: 'blood', ink: '#DB3036', marking: 'rings', depth: 0.6, gloss: 0.7, drops: [], spot: null, scale: 0.5, turn: 0, name: '', line: '', hand: 'round', nameAt: [0.065, 0.28], things: [{ kind: 'moon', x: 0.87, y: 0.207, size: 25, turn: 0, ink: '' }], edge: 'none', sign: '', scene: 'silk', glow: '#DB3036' };
/** What a card says at most. */
export const NAME_MOST = 18, LINE_MOST = 34, SIGN_MOST = 4800, THINGS_MOST = 12, DROPS_MOST = 3;

/** A card that was kept or came from elsewhere, with nothing in it that is not a choice of ours. */
export function soundCard(x: unknown): LunaCard {
  const g = (x && typeof x === 'object' ? x : {}) as Record<string, unknown>;
  const one = <T extends string>(v: unknown, of: readonly T[], d: T) => (of.includes(v as T) ? (v as T) : d);
  const hex = (v: unknown, d: string) => (typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v) ? v : d);
  const part = (v: unknown, d: number) => (typeof v === 'number' && v >= 0 && v <= 1 ? v : d);
  const spot = (v: unknown): Spot | null => (Array.isArray(v) && v.length === 2 && v.every(n => part(n, -1) >= 0) ? [v[0], v[1]] : null);
  const num = (v: unknown, lo: number, hi: number, d: number) => (typeof v === 'number' && v >= lo && v <= hi ? v : d);
  const list = <T,>(v: unknown, most: number, each: (x: Record<string, unknown> & unknown[]) => T | null, d: T[]) => (Array.isArray(v) ? v.slice(0, most).map(x => (x && typeof x === 'object' ? each(x) : null)).filter(x => x !== null) : d);
  const text = (v: unknown, n: number) => (typeof v === 'string' ? [...v.replace(/[\p{Cc}\p{Cf}]/gu, '')].slice(0, n).join('') : '');
  return {
    metal: one(g.metal, Object.keys(METALS) as Metal[], CARD.metal), ink: hex(g.ink, CARD.ink), marking: one(g.marking, MARKINGS, CARD.marking), depth: part(g.depth, CARD.depth), gloss: part(g.gloss, CARD.gloss),
    name: text(g.name, NAME_MOST), line: text(g.line, LINE_MOST), hand: one(g.hand, HANDS, CARD.hand),
    drops: list<[number, number, string]>(g.drops, DROPS_MOST, d => { const at = spot(d.slice?.(0, 2)), c = hex(d[2], ''); return at && c ? [...at, c] : null; }, CARD.drops),
    spot: spot(g.spot), scale: part(g.scale, CARD.scale), turn: num(g.turn, -7, 7, 0), nameAt: spot(g.nameAt) ?? CARD.nameAt, edge: one(g.edge, EDGES, CARD.edge),
    things: list<Thing>(g.things, THINGS_MOST, t => { const at = spot([t.x, t.y]); return at && KINDS.includes(t.kind as Kind) ? { kind: t.kind as Kind, x: at[0], y: at[1], size: num(t.size, 8, 80, 24), turn: num(t.turn, -7, 7, 0), ink: hex(t.ink, '') } : null; }, CARD.things),
    sign: typeof g.sign === 'string' && g.sign.length <= SIGN_MOST && /^[\d, |]*$/.test(g.sign) ? g.sign : '', scene: one(g.scene, SCENES, CARD.scene), glow: hex(g.glow, CARD.glow),
  };
}
/** The card as others see it: without Luna a plain one in one's colour; with it, a metal not reached yet stays what one began with. */
export const wornCard = (c: LunaCard, has: boolean, days: number): LunaCard =>
  (!has && !days ? { ...CARD, metal: 'ceramic', marking: 'none', scene: 'calm', name: c.name, ink: c.ink, glow: c.ink } : days < METALS[c.metal] ? { ...c, metal: CARD.metal } : c);

/** The strokes of a name written by hand, in 0…999. */
export const strokes = (sign: string): [number, number][][] => sign.split('|').map(s => s.split(' ').map(p => p.split(',').map(Number) as [number, number]).filter(p => p.length === 2 && p.every(Number.isFinite))).filter(s => s.length > 1);
/** `seed`: eight hex digits that are an account's own; the card's markings grow out of them. */
export const number = (seed: string) => seed.toUpperCase().replace(/(.{4})(?=.)/g, '$1 ');

export const W = 430, H = 271;
const K = 3;
type Side = { days: number; /** The word under the days, and what else the back says. */ says: string; total: string; /** What it says of whoever was there first; '' for everybody else. */ first: string; seed: string; back: boolean; pictures?: { logo?: CanvasImageSource | null; pet?: CanvasImageSource | null }; /** Nothing is written on it: a sample. */ bare?: boolean; /** 0…1, how full the moon on it is. */ moon: number };

/* ── what can be put on it, drawn around 0,0 with a radius of 24 ── */
type G = CanvasRenderingContext2D;
const points = (g: G, n: number, r: (i: number) => number, from = -Math.PI / 2) => { g.beginPath(); for (let i = 0; i < n; i++) { const a = from + (i * 2 * Math.PI) / n; g.lineTo(Math.cos(a) * r(i), Math.sin(a) * r(i)); } g.closePath(); };
const shape = (d: string) => (g: G) => g.fill(new Path2D(d));
const hole = (g: G, f: () => void) => { g.save(); g.fillStyle = g.strokeStyle = '#000'; f(); g.restore(); };
const PRESSED: Record<Exclude<(typeof SIGNS)[number], 'moon' | 'logo' | 'pet'>, (g: G) => void> = {
  star: g => { points(g, 10, i => (i % 2 ? 10 : 24)); g.fill(); }, spark: g => { points(g, 8, i => (i % 2 ? 6 : 24)); g.fill(); },
  heart: shape('M0 21C-28 2-23-19-11-19C-4-19 0-14 0-9C0-14 4-19 11-19C23-19 28 2 0 21Z'), bolt: shape('M5-24L-15 4H-2L-6 24L15-6H2Z'), crown: shape('M-20 12L-24-13L-10 0L0-19L10 0L24-13L20 12ZM-19 16H19V21H-19Z'),
  planet: g => { g.beginPath(); g.arc(0, 0, 14, 0, 7); g.fill(); g.save(); g.rotate(-0.4); hole(g, () => { g.lineWidth = 7; g.beginPath(); g.ellipse(0, 0, 23, 7, 0, -0.1, Math.PI + 0.1); g.stroke(); }); g.lineWidth = 2.6; g.beginPath(); g.ellipse(0, 0, 23, 7, 0, -0.45, Math.PI + 0.45); g.stroke(); g.restore(); },
  comet: g => { g.beginPath(); g.arc(11, 11, 10, 0, 7); g.fill(); for (const [a, l] of [[0, 34], [-0.3, 25], [0.3, 25]]) { g.save(); g.translate(11, 11); g.rotate(-2.356 + a); g.lineWidth = a ? 2 : 3.4; g.lineCap = 'round'; g.beginPath(); g.moveTo(13, 0); g.lineTo(l, 0); g.stroke(); g.restore(); } },
  flower: g => { for (let i = 0; i < 6; i++) { g.save(); g.rotate((i * Math.PI) / 3); g.beginPath(); g.ellipse(0, -14.500, 6.6, 10, 0, 0, 7); g.fill(); g.restore(); } hole(g, () => { g.beginPath(); g.arc(0, 0, 6.5, 0, 7); g.fill(); }); g.beginPath(); g.arc(0, 0, 4, 0, 7); g.fill(); },
  leaf: g => { shape('M-19 19C-24-8 0-22 22-22C22 2 8 24-19 19Z')(g); hole(g, () => { g.lineWidth = 2; g.beginPath(); g.moveTo(-15, 15); g.quadraticCurveTo(0, 2, 14, -14); g.stroke(); }); },
  wave: g => { g.lineWidth = 3.4; g.lineCap = 'round'; for (const y of [-11, 0, 11]) { g.beginPath(); g.moveTo(-22, y); g.bezierCurveTo(-14, y - 11, -8, y - 11, 0, y); g.bezierCurveTo(8, y + 11, 14, y + 11, 22, y); g.stroke(); } },
  eye: g => { shape('M-24 0C-12-19 12-19 24 0C12 19-12 19-24 0Z')(g); hole(g, () => { g.beginPath(); g.arc(0, 0, 10, 0, 7); g.fill(); }); g.beginPath(); g.arc(0, 0, 5.5, 0, 7); g.fill(); },
  infinity: g => { g.lineWidth = 5; g.beginPath(); g.moveTo(0, 0); g.bezierCurveTo(9, -14, 21, -12, 21, 0); g.bezierCurveTo(21, 12, 9, 14, 0, 0); g.bezierCurveTo(-9, -14, -21, -12, -21, 0); g.bezierCurveTo(-21, 12, -9, 14, 0, 0); g.stroke(); },
  paw: g => { for (const [x, y, r] of [[-16, -5, 5.2], [-6, -16, 6], [6, -16, 6], [16, -5, 5.2]]) { g.beginPath(); g.ellipse(x, y, r * 0.84, r * 1.16, x / 50, 0, 7); g.fill(); } shape('M0-5C9-5 15 5 15 12C15 20 7 20 0 17C-7 20-15 20-15 12C-15 5-9-5 0-5Z')(g); },
};
const lighter = (c: string, k: number) => { const v = hexRgb(c) ?? [0.9, 0.9, 0.9]; return `rgb(${v.map(x => Math.round(255 * (k > 0 ? x + (1 - x) * k : x * (1 + k)))).join(' ')})`; };
/** A cut stone: each face as light as the way it looks. */
function stone(g: G, kind: keyof typeof STONES, ink: string) {
  const c = ink || STONES[kind];
  if (kind === 'pearl') { const f = g.createRadialGradient(-8, -10, 1, 0, 0, 24); f.addColorStop(0, '#fff'); f.addColorStop(0.35, lighter(c, 0.35)); f.addColorStop(1, lighter(c, -0.45)); g.fillStyle = f; g.beginPath(); g.arc(0, 0, 21, 0, 7); g.fill(); return; }
  const n = { gem: 10, tear: 12, emerald: 8, trillion: 9 }[kind], round = (i: number, r: number): Spot => {
    const a = -Math.PI / 2 + (i * 2 * Math.PI) / n, x = Math.cos(a), y = Math.sin(a);
    if (kind === 'emerald') return [[-10, -23], [10, -23], [18, -15], [18, 15], [10, 23], [-10, 23], [-18, 15], [-18, -15]][i % 8].map(v => v * r) as Spot;
    return kind === 'tear' ? [x * 17 * r * (y < 0 ? 1 + y * 0.45 : 1), (y < 0 ? y * 24 : y * 18 + 3) * r] : kind === 'trillion' ? [x * 23 * r * (1 + 0.16 * Math.cos(3 * (a + Math.PI / 2))) * 0.92, (y * 23 * (1 + 0.16 * Math.cos(3 * (a + Math.PI / 2))) * 0.92 + 2) * r] : [x * 23 * r, y * 23 * r];
  };
  const face = (of: Spot[], k: number) => { g.fillStyle = g.strokeStyle = lighter(c, k); g.lineWidth = 0.4; g.beginPath(); of.forEach(p => g.lineTo(...p)); g.closePath(); g.fill(); g.stroke(); };
  for (let i = 0; i < n; i++) {
    const A = round(i, 1), B = round(i + 1, 1), a = round(i, 0.56), b = round(i + 1, 0.56), m: Spot = [(A[0] + B[0]) / 2, (A[1] + B[1]) / 2], way = (-m[0] * 0.6 - m[1]) / 24;
    face([A, B, b], way * 0.55 - 0.12); face([A, b, a], way * 0.55 + (i % 2 ? 0.16 : -0.3)); face([a, b, [0, 0]], i % 2 ? 0.34 : 0.08);
  }
  g.fillStyle = 'rgb(255 255 255 / .8)'; g.beginPath(); g.ellipse(-7, -11, 4.2, 1.8, -0.7, 0, 7); g.fill();
}
const moonPath = (g: G, full: number) => { const k = Math.cos(Math.PI * Math.min(1, Math.max(0.12, full))), up = Math.PI / 2; g.beginPath(); g.arc(0, 0, 24, -up, up); g.ellipse(0, 0, Math.abs(k) * 24, 24, 0, up, -up, k > 0); g.fill(); g.globalAlpha = 0.3; g.lineWidth = 1.2; g.beginPath(); g.arc(0, 0, 24, 0, 7); g.stroke(); g.globalAlpha = 1; };
const samples = new Map<string, string>();
/** How a thing looks before it is put on. */
export function thingPicture(kind: Exclude<Kind, 'logo' | 'pet'>, ink = ''): string {
  const key = kind + ink, had = samples.get(key); if (had) return had;
  const e = document.createElement('canvas'), g = e.getContext('2d')!; e.width = e.height = 112; g.translate(56, 56); g.scale(2.1, 2.1); g.fillStyle = g.strokeStyle = '#f1e7dc';
  if (isStone(kind)) stone(g, kind, ink); else if (kind === 'moon') moonPath(g, 0.4); else { PRESSED[kind](g); const d = g.getImageData(0, 0, 112, 112); for (let i = 0; i < d.data.length; i += 4) if (d.data[i] < 120) d.data[i + 3] = 0; g.putImageData(d, 0, 0); }
  const url = e.toDataURL(); samples.set(key, url); return url;
}

/** What is pressed into it: red, the words; the figure in colours, on a canvas of its own. */
function press(c: LunaCard, s: Side, room?: HTMLCanvasElement): [HTMLCanvasElement, HTMLCanvasElement, HTMLCanvasElement] {
  const of = () => { const e = document.createElement('canvas'); e.width = W * K; e.height = H * K; const g = e.getContext('2d')!; g.scale(K, K); return [e, g] as const; };
  const [words, g] = of(), [pic, p] = of();
  const face = { round: '"Bricolage Grotesque","Segoe UI Variable Display","Segoe UI",sans-serif', plain: '"Segoe UI Variable Display","Segoe UI",sans-serif', mono: '"Cascadia Mono",Consolas,monospace', serif: '"Sitka Display",Georgia,serif', script: '"Segoe Script","Ink Free",cursive', wide: 'Bahnschrift,"Segoe UI Variable Display",sans-serif' }[c.hand], small = '"Segoe UI Variable Text","Segoe UI",sans-serif';
  g.fillStyle = '#000'; g.fillRect(0, 0, W, H); g.fillStyle = g.strokeStyle = '#fff';
  const put = (t: string, x: number, y: number, size: number, font: string, most: number, spaced = 0) => {
    g.letterSpacing = `${spaced}px`; g.font = `600 ${size}px ${font}`;
    const wide = g.measureText(t).width; if (wide > most) g.font = `600 ${(size * most) / wide}px ${font}`;
    g.fillText(t, x, y);
  };
  if (s.bare) { /* nothing */ } else if (s.back) {
    put(String(s.days < 30 ? s.days : Math.floor(s.days / 30)), 26, 118, 104, face, 250, -4); put(s.says, 30, 148, 18, small, 300);
    put(s.total, 30, 236, 15, small, 220); g.textAlign = 'right'; put(number(s.seed), W - 30, 236, 15, '"Cascadia Mono",Consolas,monospace', 150); g.textAlign = 'left';
  } else {
    const nx = c.nameAt[0] * W, ny = c.nameAt[1] * H;
    if (s.first) {
      g.font = `600 12.5px ${small}`; const wide = g.measureText(s.first).width + 33;
      g.lineWidth = 1.5; g.beginPath(); g.roundRect(nx + 1, ny + 17, wide, 23, 11.5); g.stroke(); put(s.first, nx + 23, ny + 33, 12.5, small, 200);
      g.save(); g.translate(nx + 13, ny + 28.5); g.beginPath(); for (let i = 0; i < 8; i++) { const a = (i * Math.PI) / 4 - Math.PI / 2, r = i % 2 ? 2 : 6.2; g.lineTo(Math.cos(a) * r, Math.sin(a) * r); } g.fill(); g.restore();
    }
    put(c.name || 'Luna', nx, ny, 52, face, Math.max(120, W - 26 - nx), { round: -2.2, plain: -2.2, mono: -2, serif: -1, script: -1, wide: -0.5 }[c.hand]);
    if (c.line) put(c.line, 30, 212, 16, small, 236);
    put(s.says, 30, 236, 15, small, 236);
    const all = strokes(c.sign);
    if (all.length) {
      g.lineWidth = 2.3; g.lineCap = g.lineJoin = 'round'; g.beginPath();
      for (const st of all) st.forEach(([x, y], i) => { const X = (x * W) / 999, Y = (y * H) / 999; if (!i) return g.moveTo(X, Y); const [a, b] = st[i - 1], U = (a * W) / 999, V = (b * H) / 999; g.quadraticCurveTo(U, V, (U + X) / 2, (V + Y) / 2); });
      g.stroke();
    }
    for (const o of c.things) for (const q of [g, p]) {
      q.save(); q.translate(o.x * W, o.y * H); q.rotate(o.turn); q.scale(o.size / 24, o.size / 24);
      if (q === p) { if (isStone(o.kind)) { q.shadowColor = 'rgb(0 0 0 / .55)'; q.shadowBlur = 9; q.shadowOffsetY = 5; q.fillStyle = '#000'; q.beginPath(); q.arc(0, 0, 13, 0, 7); q.fill(); q.shadowColor = 'transparent'; stone(q, o.kind, o.ink); } else if ((o.kind === 'logo' || o.kind === 'pet') && s.pictures?.[o.kind]) q.drawImage(s.pictures[o.kind]!, -30, -30, 60, 60); }
      else if (o.kind === 'moon' || ((o.kind === 'logo' || o.kind === 'pet') && !s.pictures?.[o.kind])) moonPath(q, s.moon); else if (!isStone(o.kind) && o.kind !== 'logo' && o.kind !== 'pet') PRESSED[o.kind](q);
      q.restore();
    }
  }
  // red: the words; green: the room round them, where the marking gives way
  const soft = document.createElement('canvas'), z = soft.getContext('2d')!; soft.width = words.width; soft.height = words.height;
  const lay = (blur: number, tint: string, times: number) => { const e = document.createElement('canvas'), q = e.getContext('2d')!; e.width = W * K; e.height = H * K; q.filter = `blur(${blur}px)`; q.globalCompositeOperation = 'lighter'; for (let i = 0; i < times; i++) q.drawImage(words, 0, 0); q.filter = 'none'; q.globalCompositeOperation = 'multiply'; q.fillStyle = tint; q.fillRect(0, 0, e.width, e.height); z.globalCompositeOperation = 'lighter'; z.drawImage(e, 0, 0); };
  // (the room is the slow part: while something is pulled about, the one from before will do)
  if (!room) { lay(34, '#0f0', 12); room = document.createElement('canvas'); room.width = words.width; room.height = words.height; room.getContext('2d')!.drawImage(soft, 0, 0); } else z.drawImage(room, 0, 0);
  if (c.edge !== 'none' && !s.bare) {
    const ring = (by: number, wide: number, dash: number[] = []) => { g.lineWidth = wide; g.lineCap = dash[0] === 0 ? 'round' : 'butt'; g.setLineDash(dash); g.beginPath(); g.roundRect(by, by, W - 2 * by, H - 2 * by, 30 - by); g.stroke(); g.setLineDash([]); };
    if (c.edge === 'line') ring(11, 1.7); else if (c.edge === 'double') { ring(9, 2.2); ring(14, 1); } else if (c.edge === 'beads') ring(11, 3.6, [0, 8.4]); else ring(11, 6, [1.4, 5]);
  }
  lay(1.3, '#f00', 1);
  return [soft, pic, room];
}

const VERT = '#version 300 es\nin vec2 p;out vec2 v;void main(){v=p;gl_Position=vec4(p,0.,1.);}';
const FRAG = `#version 300 es
precision highp float;in vec2 v;out vec4 o;
uniform vec2 tilt,darks;uniform vec3 inkNew,inkOld,melt,spot;uniform vec3 dropAt[3],dropInk[3];uniform vec4 seed;uniform float metalNew,metalOld,marking,size,turn,depth,gloss,dim;uniform sampler2D words,pic;
float metal,dark;vec3 ink;
float rnd(vec3 p){p=fract(p*vec3(.1031,.1030,.0973));p+=dot(p,p.yzx+33.33);return fract((p.x+p.y)*p.z);}
float n3(vec3 p){vec3 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(mix(rnd(i),rnd(i+vec3(1,0,0)),f.x),mix(rnd(i+vec3(0,1,0)),rnd(i+vec3(1,1,0)),f.x),f.y),mix(mix(rnd(i+vec3(0,0,1)),rnd(i+vec3(1,0,1)),f.x),mix(rnd(i+vec3(0,1,1)),rnd(i+vec3(1,1,1)),f.x),f.y),f.z);}
float fbm(vec3 p){float a=.5,s=0.;for(int i=0;i<4;i++){s+=a*n3(p);p=p*2.03+3.1;a*=.5;}return s;}
bool is(float a,float b){return abs(a-b)<.5;}
// how the metal lies: broad and calm, another way on every card
float flow(vec2 p){vec3 q=vec3(p*.62+seed.xy*7.,seed.z*9.);vec2 w=vec2(n3(q*.9+1.7),n3(q*.9+8.2));return n3(vec3(p*.62+w*1.2,seed.w*9.+4.))+.16*n3(vec3(p*1.3+w*1.6,2.));}
// what is cut into it, grown out of the account's own number
float cut(vec2 p){
  vec2 c=spot.z>.5?spot.xy:vec2(mix(-.75,.95,seed.x),mix(-.55,.6,seed.y));vec2 d=mat2(cos(turn),-sin(turn),sin(turn),cos(turn))*(p-c)*size;p=c+d;float r=length(d),a=atan(d.y,d.x);
  if(is(marking,1.))return sin((fbm(vec3(p*1.5+seed.xy*9.,seed.z*5.))*9.+p.x*mix(-3.,3.,seed.w))*6.283);
  if(is(marking,2.)){float n=5.+floor(seed.z*8.),m=n+3.+floor(seed.w*6.);return .5*sin((r*19.+.55*sin(n*a+r*7.))*6.283)+.5*sin((r*19.-.55*sin(m*a-r*5.))*6.283);}
  if(is(marking,3.)){float h=fbm(vec3(p*1.15+seed.xy*9.,seed.z*6.))*17.;float f=abs(fract(h)-.5);return 1.-2.*smoothstep(.0,.11,f);}
  if(is(marking,4.)){float h=(r+.16*n3(vec3(cos(a)*1.6,sin(a)*1.6,r*1.4+seed.z*9.)))*(11.+seed.w*5.);float f=fract(h)*2.-1.;return 1.-2.*pow(f*f+.012,.35);}
  if(is(marking,5.)){float s=0.;for(int k=0;k<3;k++){float z=2.1*pow(2.1,float(k));vec2 g=p*z+seed.xy*19.+float(k)*7.;vec2 i=floor(g),f=fract(g);for(int x=-1;x<2;x++)for(int y=-1;y<2;y++){vec2 b=vec2(float(x),float(y));vec3 R=vec3(rnd(vec3(i+b,1.)),rnd(vec3(i+b,2.)),rnd(vec3(i+b,3.)));if(R.z<.35)continue;float rad=.14+.3*R.x*R.y,q=length(b+R.xy*.8+.1-f)/rad;s+=(-(1.-smoothstep(0.,1.,q*q))*1.1+.8*exp(-pow((q-1.)*3.4,2.)))*rad*1.9;}}return s*1.6;}
  if(is(marking,6.))return sin((d.y*6.5+.34*sin(d.x*2.9+seed.x*6.)+.16*sin(d.x*6.7+seed.y*6.))*6.283);
  if(is(marking,7.)){vec2 s=vec2(1.,1.732),u=d*5.2,A=mod(u,s)-s*.5,B=mod(u-s*.5,s)-s*.5,q=dot(A,A)<dot(B,B)?A:B;q=abs(q);return 2.*smoothstep(.02,.12,.5-max(q.x,dot(q,vec2(.5,.866))))-1.;}
  if(is(marking,8.)){vec2 u=d*4.6,f=fract(u)-.5;float R=mod(floor(u.x)+floor(u.y),2.)<1.?sqrt(max(0.,cos(f.y*2.9)))*(.55+.45*cos(f.x*3.)):sqrt(max(0.,cos(f.x*2.9)))*(.55+.45*cos(f.y*3.));return 4.*R-2.;}
  if(is(marking,9.)){float s=0.;for(int k=0;k<2;k++){vec2 g=d*(3.+4.*float(k))+seed.xy*17.+float(k)*5.,i=floor(g),f=fract(g);for(int x=-1;x<2;x++)for(int y=-1;y<2;y++){vec2 b=vec2(float(x),float(y));vec3 R=vec3(rnd(vec3(i+b,4.)),rnd(vec3(i+b,5.)),rnd(vec3(i+b,6.)));if(R.z<.4)continue;vec2 w=abs(b+R.xy*.8+.1-f);float z=.10+.16*R.z;s+=exp(-(w.x*w.y*240.+dot(w,w)*9.)/(z*6.));}}return s*1.5;}
  if(is(marking,10.)){vec2 u=d*vec2(5.,8.);for(int k=0;k<3;k++){float R=floor(u.y)-float(k)+1.;float q=length(vec2(fract(u.x+.5*mod(R,2.))-.5,(u.y-R)*.5));if(q<.57)return 2.2-3.4*pow(q/.57,2.2);}return -1.2;}
  if(is(marking,11.))return sin(a*(20.+2.*floor(seed.z*9.)))*smoothstep(.02,.5,r)+.35*sin(r*26.)*smoothstep(.5,.0,r);
  return 0.;
}
vec3 box(vec3 r){float a=r.y*1.15+r.x*.55;return vec3(smoothstep(.10,.52,a)*(1.-smoothstep(.60,.95,a)),smoothstep(-.75,-.3,a)*(1.-smoothstep(-.28,-.05,a)),exp(-pow((a-.04)*26.,2.)));}
vec3 ramp(vec3 c,float z){vec3 hot=mix(c,vec3(1.,.72,.42),.62);return mix(mix(mix(vec3(.06,.042,.044),c*.5,smoothstep(.04,.45,z)),c*1.02,smoothstep(.42,.76,z)),hot,smoothstep(.74,1.,z));}
void main(){
  vec2 uv=v*.5+.5,p=v*vec2(1.587,1.),t=vec2(1./${W}.,1./${H}.)*.55;float e=.012,h=flow(p);vec2 d=vec2(flow(p+vec2(e,0.))-h,flow(p+vec2(0.,e))-h)/e;
  // what was poured on it last runs out from where it fell, glowing at its rim
  vec2 from=p-melt.xy;float D=length(from)+(n3(vec3(p*2.3,3.))-.5)*.6-melt.z,hot=melt.z<8.?exp(-abs(D)*8.)*smoothstep(0.,.3,melt.z):0.;bool fresh=D<0.;
  metal=fresh?metalNew:metalOld;dark=fresh?darks.x:darks.y;ink=fresh?inkNew:inkOld;
  // (colours are laid together as light, so that two far apart do not turn to mud)
  vec3 dye=ink*ink*.25;float part=.25;for(int i=0;i<3;i++){float w=dropAt[i].z*smoothstep(1.35,.0,length(p-dropAt[i].xy)+(n3(vec3(p*1.5+seed.xy*5.,float(i)*3.+1.))-.5)*.7);dye+=dropInk[i]*dropInk[i]*w;part+=w;}ink=sqrt(dye/part);if(part>.3)ink=max(mix(vec3(dot(ink,vec3(.3,.59,.11))),ink,1.45)*1.12,0.);
  float e2=.0024,k=cut(p);vec2 g=vec2(cut(p+vec2(e2,0.))-k,cut(p+vec2(0.,e2))-k)*(.05+.34*depth)/size;
  float w=texture(words,uv).r,room=smoothstep(.03,.5,texture(words,uv).g);vec2 b=vec2(texture(words,uv+vec2(t.x,0.)).r-texture(words,uv-vec2(t.x,0.)).r,texture(words,uv+vec2(0.,t.y)).r-texture(words,uv-vec2(0.,t.y)).r);
  g-=normalize(from+.0001)*hot*.5;float word=smoothstep(.2,.5,w);g*=(1.-.85*smoothstep(0.,.35,w))*(1.-.86*room);
  bool liquid=is(metal,4.);float bend=is(metal,1.)?.28:is(metal,2.)?.17:liquid?.5:is(metal,3.)?.14:is(metal,8.)?.26:is(metal,10.)?.34:.07;
  vec3 n=normalize(vec3(-d*bend-g+b*mix(.75,.4,dark),1.)),r=reflect(normalize(vec3(p*.22-tilt*.75,-1.)),n),s=box(r);
  vec3 L=normalize(vec3(-.45+tilt.x*.6,.75+tilt.y*.5,.75));float lit=max(0.,dot(n,L)),shine=pow(max(0.,dot(reflect(-L,n),vec3(0.,0.,1.))),18.);
  float sh=.35+gloss*1.05,a=1.;vec3 col;
  if(is(metal,0.)){float up=dot(-g,L.xy);col=ink*(.34+.72*lit+clamp(up*.8,-.4,.6))+shine*.10*sh+s.x*.05*sh+max(up-.25,0.)*.16*sh;}
  else if(is(metal,1.)){vec3 m=mix(vec3(1.),ink*1.25,.07);col=(vec3(.585,.58,.585)+vec3(.38,.37,.36)*s.x*sh-vec3(.19,.185,.175)*s.y*(1.-.45*room)+.2*s.z*sh)*m;}
  else if(is(metal,2.))col=vec3(.066,.050,.053)+ink*min(part-.25,1.)*.20*(.5+lit)+ink*(.58*pow(s.x,1.5)*sh+.14*s.y+.62*pow(lit,3.)*smoothstep(-1.7,1.3,p.x*.7+p.y+tilt.x*.8+tilt.y*.6))+vec3(.15,.085,.08)*s.z*sh+length(g)*.05*ink;
  else if(is(metal,3.)){col=mix(ink,vec3(1.),.55)*(.30+.9*s.x*sh)+.55*s.z*sh;a=clamp(.20+.42*s.x*sh+.5*s.z*sh+length(g)*.55,0.,.92);}
  else if(liquid){float q=.006+.008*gloss;vec3 R=box(r+vec3(q,q,0.)),B=box(r-vec3(q,q,0.));vec3 sx=vec3(R.x,s.x,B.x),sz=vec3(R.z,s.z,B.z);col=mix(vec3(.20,.195,.21),ink*.34,.35)+mix(vec3(.96),ink*1.3,.14)*sx*sh+ink*.20*s.y+sz*.5*sh;col*=1.-.6*smoothstep(0.,.95,texture(words,uv).g)*smoothstep(.22,.85,dot(col,vec3(.3,.59,.11)));}
  else if(is(metal,5.)){float x=length((p-vec2(1.15-tilt.x*.75,.95+tilt.y*.5))*vec2(.58,.86))+(fbm(vec3(p*1.1+seed.xy*8.,seed.z*4.))-.5)*1.05;float heat=1.-smoothstep(0.,1.62,x+(1.-lit)*.35),sp=rnd(vec3(floor(gl_FragCoord.xy/1.2),7.))-.5;col=ramp(ink,clamp(heat+sp*.44*smoothstep(0.,.3,heat)*(1.12-heat),0.,1.))+length(g)*.06*ink;}
  else if(is(metal,6.)){vec2 c=p-vec2(.62,-.08);float q=length(c),m=max(q-.56,0.),side=.5+.5*dot(c/max(q,.001),normalize(vec2(-.35,.9)+tilt*1.9));float ring=(exp(-m*34.)+.42*exp(-m*5.2)*(.9+.1*sin(atan(c.y,c.x)*26.+seed.x*9.)))*smoothstep(-.008,.008,q-.56)*(.16+1.05*pow(side,1.6));col=vec3(.030,.025,.029)+ramp(ink,clamp(ring*1.05,0.,1.))*smoothstep(0.,.25,ring)+ink*.10*s.x*sh*lit+length(g)*.045*ink;}
  else if(is(metal,8.)){vec3 au=mix(vec3(1.,.79,.42),ink*1.3,.07);col=(vec3(.80)+.46*s.x*sh-vec3(.22,.27,.33)*s.y*(1.-.45*room)+.30*s.z*sh)*au;}
  else if(is(metal,9.)){vec2 u=p*23.,f=fract(u)-.5;bool up=mod(floor(u.x)+floor(u.y),4.)<2.;float th=up?.45+.55*cos(f.x*3.)*(.5+.5*s.x):.28+.34*cos(f.y*3.)*(.4+lit*.6);col=vec3(.040,.041,.045)+vec3(.115,.117,.125)*th*(.45+1.25*s.x*sh)*(1.-.55*room)+ink*(.05*th+.20*s.z*sh+.16*pow(lit,5.)*th);}
  else if(is(metal,10.)){float z=h*1.5+p.x*.34-p.y*.2+tilt.x*.55+tilt.y*.35+dot(n.xy,vec2(.9,.6));vec3 bow=.5+.5*cos(6.283*(z+vec3(.0,.33,.67)));col=mix(vec3(.80,.79,.82),mix(bow,ink,.22),.40*(1.-.5*room))*(.60+.34*lit)+.20*s.x*sh+.26*s.z*sh;}
  else if(is(metal,20.))col=mix(vec3(.12,.085,.085),vec3(.93,.87,.81),clamp(.40+.34*k,0.,1.));
  else{float milk=fbm(vec3(p*1.4+seed.xy*6.,3.)),band=dot(p,normalize(vec2(.55+seed.z*.5,-.9)))-tilt.x*.9+tilt.y*.5+(milk-.5)*.8;float glow=exp(-band*band*3.2);col=mix(vec3(.74,.755,.79),vec3(.90,.90,.92),milk)*(.56+.42*lit)+mix(vec3(.20,.42,.95),ink,.45)*glow*(.30+.42*gloss)+shine*.16*sh;}
  vec3 pale=is(metal,2.)||is(metal,6.)||is(metal,5.)?vec3(.99,.91,.85):vec3(1.);
  vec3 said=mix(pale*(.86+.3*r.y),vec3(.075,.066,.072)+.08*col,dark);col=mix(col,said,word*.95);a=mix(a,1.,word);
  col+=ramp(mix(ink,vec3(1.,.55,.25),.35),.96)*hot*1.15;
  vec4 f=texture(pic,uv);if(f.a>.01){float y=dot(f.rgb/max(f.a,.01),vec3(.3,.59,.11)),y2=dot(texture(pic,uv+t*1.4).rgb,vec3(.3,.59,.11));vec3 q=f.rgb/max(f.a,.01);col=mix(col,q*(.82+.3*s.x)+(y*f.a-y2)*.5,f.a);a=mix(a,1.,f.a);}
  // its outline, a corner that begins as softly as it ends; off: how far from it, in the card's own pixels. The light runs along it all the way round
  vec2 q0=abs(v)*vec2(${W / 2},${H / 2})-vec2(${W / 2 - 1.5 - 27},${H / 2 - 1.5 - 27}),q1=max(q0,0.);float len=pow(pow(q1.x,2.5)+pow(q1.y,2.5),.4),off=max(q0.x,q0.y)-27.;vec2 out1=vec2(0.,1.);
  // (asked of q1: where both are 0, a machine that draws without a graphics card finds len a hair above it, and the card would be black)
  if(max(q1.x,q1.y)>0.){vec2 slope=pow(q1/len,vec2(1.5));out1=normalize(slope);off=(len-27.)/length(slope);}
  float rim=smoothstep(-2.3,-.5,off)*(.62+.62*dot(out1*sign(v),normalize(L.xy)));col+=rim*mix(.20,.34,is(metal,3.)?1.:0.);a=max(a,smoothstep(-2.3,-.5,off)*.8);
  float line=rnd(vec3(floor(gl_FragCoord.xy*vec2(.045,1.)),1.))-.5;col+=line*(is(metal,1.)?.045:is(metal,2.)?.026:0.)+(rnd(vec3(gl_FragCoord.xy,2.))-.5)*.02;
  // its time is over: the light has gone out of it, what it says can still be read
  float grey=dot(col,vec3(.3,.59,.11));col=mix(col,vec3(grey)*.42+.075+word*.22*(1.-dark),dim);
  col=max(col,0.);a*=clamp(.5-off/(fwidth(v.x)*float(${W / 2})),0.,1.);o=vec4(col*a,a);
}`;

/** Words on these are dark. */
const DARK: Partial<Record<Metal, true>> = { silver: true, moonstone: true, gold: true, foil: true };
/** Something on its way onto the card: what it was made of before, where the new falls, and how far it has come (0…1). */
export type Fall = { from: { metal: Metal; ink: string }; at: Spot; k: number; /** Only the last colour dropped on it grows. */ dye?: boolean };
export type Pose = { card: LunaCard; side: Side; tilt: [number, number]; dim: number; fall?: Fall | null; /** Something is being pulled about. */ quick?: boolean; /** Only its marking, light on dark as on paper. */ plan?: boolean };
export type Painter = { /** Draws it; what is pressed into it only when that changed. */ draw: (x: Pose) => void; drop: () => void };
/** `px`: how many pixels wide. Null where the graphics card cannot draw it. */
export function painter(canvas: HTMLCanvasElement, px: number): Painter | null {
  canvas.width = px; canvas.height = Math.round((px * H) / W);
  const gl = canvas.getContext('webgl2', { alpha: true, antialias: false, depth: false, powerPreference: 'low-power', preserveDrawingBuffer: true });
  if (!gl) return null;
  const part = (type: number, src: string) => { const s = gl.createShader(type)!; gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const prog = gl.createProgram()!;
  gl.attachShader(prog, part(gl.VERTEX_SHADER, VERT)); gl.attachShader(prog, part(gl.FRAGMENT_SHADER, FRAG)); gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null;
  gl.useProgram(prog); gl.viewport(0, 0, canvas.width, canvas.height);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const at = gl.getAttribLocation(prog, 'p'); gl.enableVertexAttribArray(at); gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
  const u = (n: string) => gl.getUniformLocation(prog, n), tex = [gl.createTexture(), gl.createTexture()];
  gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 1); gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1);
  ['words', 'pic'].forEach((n, i) => { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, tex[i]); gl.uniform1i(u(n), i); for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v); });
  const names = ['metalNew', 'metalOld', 'marking', 'size', 'turn', 'depth', 'gloss', 'dim'].map(u), tilt = u('tilt'), darks = u('darks'), inks = [u('inkNew'), u('inkOld')], melt = u('melt'), spot = u('spot'), dropAt = u('dropAt'), dropInk = u('dropInk'), seed = u('seed');
  const metalNo = (m: Metal) => (Object.keys(METALS) as Metal[]).indexOf(m), at2 = (x: number, y: number): Spot => [(2 * x - 1) * 1.587, 1 - 2 * y];
  const isDark = (m: Metal, ink: string) => { const [r, g, b] = hexRgb(ink)!; return DARK[m] || (m === 'ceramic' && r * 0.3 + g * 0.59 + b * 0.11 > 0.58) ? 1 : 0; };
  let was = '', had: unknown, pet: unknown, room: HTMLCanvasElement | undefined, rough = false;
  return {
    draw({ card: c, side: s, tilt: t, dim, fall, quick, plan }) {
      const { pictures, ...rest } = s, key = JSON.stringify([c.name, c.line, c.hand, c.nameAt, c.things, c.edge, c.sign, rest]);
      if (key !== was || pictures?.logo !== had || pictures?.pet !== pet || (rough && !quick)) {
        const [words, pic, r] = press(c, s, quick ? room : undefined);
        [words, pic].forEach((e, i) => { gl.activeTexture(gl.TEXTURE0 + i); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, e); });
        was = key; had = pictures?.logo; pet = pictures?.pet; rough = !!quick && !!room; room = r;
      }
      const n = /^[0-9a-f]{8}$/i.test(s.seed) ? s.seed : '00000000', old = fall && !fall.dye ? fall.from : c, drops = [0, 1, 2].map(i => c.drops[i]);
      gl.uniform2f(tilt, t[0], t[1]); gl.uniform4f(seed, ...([0, 2, 4, 6].map(i => parseInt(n.slice(i, i + 2), 16) / 255) as [number, number, number, number]));
      gl.uniform3fv(inks[0], hexRgb(c.ink)!); gl.uniform3fv(inks[1], hexRgb(old.ink)!); gl.uniform2f(darks, isDark(c.metal, c.ink), isDark(old.metal, old.ink));
      gl.uniform3f(melt, ...(fall && !fall.dye ? [...at2(...fall.at), fall.k * 4.4] as [number, number, number] : [0, 0, 9] as [number, number, number]));
      gl.uniform3f(spot, ...(c.spot ? at2(...c.spot) : [0, 0] as Spot), c.spot ? 1 : 0);
      gl.uniform3fv(dropAt, drops.flatMap((d, i) => (d ? [...at2(d[0], d[1]), fall?.dye && i === c.drops.length - 1 ? fall.k : 1] : [0, 0, 0]))); gl.uniform3fv(dropInk, drops.flatMap(d => hexRgb(d?.[2] ?? '#000000')!));
      [plan ? 20 : metalNo(c.metal), plan ? 20 : metalNo(old.metal), MARKINGS.indexOf(c.marking), 2 ** ((0.5 - c.scale) * 3), c.turn, c.depth, c.gloss, dim].forEach((v, i) => gl.uniform1f(names[i], v));
      gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT); gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    drop: () => gl.getExtension('WEBGL_lose_context')?.loseContext(),
  };
}
