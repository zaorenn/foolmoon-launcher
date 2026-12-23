/**
 * MoonWidgets: a widget is only data, a card of one of five sizes with a few layers on it, so one
 * somebody else made can be used without trusting them: nothing in it runs or points anywhere. A control on
 * it is one of FoolMoon's own (controls.ts), named and not described.
 * What comes from outside (a share code, storage) goes through `clean` before it is drawn.
 */
/** `c` and `b` are the control centre's: one round slot, and two as a capsule; four slots are an `s`. */
export const SIZES = { c: [73, 73], b: [160, 73], s: [160, 160], m: [334, 160], l: [334, 334] } as const;
export const CARDS = ['c', 'b', 's', 'm', 'l'] as const;
export type Size = keyof typeof SIZES;

export const KINDS = ['text', 'ring', 'bar', 'dial', 'moon', 'sky', 'cover', 'keys', 'month', 'todos', 'days', 'year', 'box', 'ctl'] as const;
export type Kind = (typeof KINDS)[number];
/** Numbers a ring or a bar can show, each 0–100. */
export const SOURCES = ['cpu', 'ram', 'gpu', 'battery', 'day', 'week', 'monthp', 'yearp', 'hour', 'minute', 'humidity', 'song', 'moonlit'] as const;
export type Source = (typeof SOURCES)[number];
/** What a control can be. */
export const CONTROLS = ['volume', 'play', 'dark', 'awake', 'noise', 'focus', 'timer', 'wifi', 'bluetooth', 'nightlight', 'display', 'lock', 'screenoff', 'desktop', 'tasks', 'shot', 'film', 'words', 'colour'] as const;
export type ControlId = (typeof CONTROLS)[number];
/** Words a text layer can hold, written {like} {this}. */
export const TOKENS = ['time', 'h', 'm', 's', 'ampm', 'date', 'day', 'weekday', 'wday', 'month', 'year', 'week', 'hello', 'temp', 'feels', 'sky', 'place', 'max', 'min', 'rain', 'cpu', 'ram', 'gpu', 'battery', 'track', 'artist', 'moon', 'left', 'dayp', 'yearp', 'todo'] as const;
export const FONTS = ['', 'display', 'serif', 'mono', 'round', 'thin'] as const;
export const SKINS = ['liquid', 'frost', 'smoke', 'snow', 'night', 'moon', 'dusk', 'ocean', 'forest', 'paper', 'press', 'term', 'lcd', 'neon', 'candy', 'bare'] as const;
export type SkinId = (typeof SKINS)[number];

export type Layer = {
  k: Kind; x: number; y: number; w: number; h: number;
  t?: string; v?: Source; size?: number; weight?: number; align?: 'l' | 'c' | 'r';
  /** "", "soft", "acc" or a colour. */
  tone?: string; font?: (typeof FONTS)[number]; zone?: string; o?: number; c?: ControlId;
};
export type Spec = { v: 1; id: string; name: string; by?: string; size: Size; skin: SkinId; accent?: string; to?: string; layers: Layer[] };
/** A widget on the desktop: where its corner is, in CSS pixels of the work area, and how large it is drawn. */
export type Placed = { key: string; spec: Spec; x: number; y: number; z: number };
export type Desk = { v: 1; items: Placed[]; locked?: boolean };

export const MAX_LAYERS = 24, MAX_ITEMS = 40;
const HEX = /^#[0-9a-f]{6}$/i;
const num = (v: unknown, lo: number, hi: number, d: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(hi, Math.max(lo, Math.round(v * 100) / 100)) : d);
const one = <T extends string>(v: unknown, from: readonly T[], d: T): T => (from.includes(v as T) ? (v as T) : d);
const line = (v: unknown, max: number) => (typeof v === 'string' ? v.replace(/[\u0000-\u0009\u000b-\u001f\u007f\u202a-\u202e\u2066-\u2069]/g, '').slice(0, max) : '');
const zoneOk = (z: string) => { try { new Intl.DateTimeFormat('en', { timeZone: z }); return true; } catch { return false; } };

function layer(v: unknown, size: Size): Layer | null {
  if (!v || typeof v !== 'object') return null;
  const r = v as Record<string, unknown>;
  if (!KINDS.includes(r.k as Kind)) return null;
  if (r.k === 'ctl' && !CONTROLS.includes(r.c as ControlId)) return null;
  const [W, H] = SIZES[size];
  const out: Layer = { k: r.k as Kind, x: num(r.x, -20, W, 0), y: num(r.y, -20, H, 0), w: num(r.w, 4, W + 40, 40), h: num(r.h, 2, H + 40, 40) };
  if (typeof r.t === 'string') out.t = line(r.t, 200);
  if (SOURCES.includes(r.v as Source)) out.v = r.v as Source;
  if (r.k === 'ctl') out.c = r.c as ControlId;
  if (r.size !== undefined) out.size = num(r.size, 6, 160, 14);
  if (r.weight !== undefined) out.weight = num(r.weight, 100, 900, 400);
  if (r.align !== undefined) out.align = one(r.align, ['l', 'c', 'r'] as const, 'l');
  if (typeof r.tone === 'string' && (r.tone === 'soft' || r.tone === 'acc' || HEX.test(r.tone))) out.tone = r.tone;
  if (typeof r.font === 'string' && r.font) out.font = one(r.font, FONTS, '');
  if (typeof r.zone === 'string' && r.zone.length < 48 && zoneOk(r.zone)) out.zone = r.zone;
  if (r.o !== undefined) out.o = num(r.o, 0.05, 1, 1);
  return out;
}

export function clean(v: unknown): Spec | null {
  if (!v || typeof v !== 'object') return null;
  const r = v as Record<string, unknown>;
  if (!Array.isArray(r.layers)) return null;
  const size = one(r.size, CARDS, 's');
  const layers = r.layers.slice(0, MAX_LAYERS).map(l => layer(l, size)).filter((l): l is Layer => !!l);
  if (!layers.length) return null;
  const out: Spec = { v: 1, id: line(r.id, 40).replace(/[^\w-]/g, '') || 'own', name: line(r.name, 40).trim() || 'Widget', size, skin: one(r.skin, SKINS, 'smoke'), layers };
  const by = line(r.by, 40).trim();
  if (by) out.by = by;
  if (typeof r.accent === 'string' && HEX.test(r.accent)) out.accent = r.accent;
  if (typeof r.to === 'string' && /^\d{4}-\d\d-\d\d$/.test(r.to) && !Number.isNaN(Date.parse(r.to))) out.to = r.to;
  return out;
}

export function cleanDesk(v: unknown): Desk {
  const r = (v && typeof v === 'object' ? v : {}) as Record<string, unknown>;
  const seen = new Set<string>();
  const items = (Array.isArray(r.items) ? r.items : []).slice(0, MAX_ITEMS).flatMap((p, i) => {
    const q = (p && typeof p === 'object' ? p : {}) as Record<string, unknown>, spec = clean(q.spec);
    let key = line(q.key, 40) || 'w' + i;
    if (seen.has(key)) key += '-' + i;
    seen.add(key);
    return spec ? [{ key, spec, x: num(q.x, 0, 20000, 24), y: num(q.y, 0, 20000, 24), z: num(q.z, 0.6, 2, 1) }] : [];
  });
  return { v: 1, items, ...(r.locked === true ? { locked: true } : {}) };
}
export const readDesk = (raw: string | null): Desk => { try { return cleanDesk(JSON.parse(raw || '{}')); } catch { return { v: 1, items: [] }; } };
export const readOwn = (raw: string | null): Spec[] => { try { const v: unknown = JSON.parse(raw || '[]'); return (Array.isArray(v) ? v : []).slice(0, 200).map(clean).filter((s): s is Spec => !!s); } catch { return []; } };

const HEAD = 'foolmoon://widget/';
/** A widget as one line of text to send to somebody. */
export function encode(s: Spec): string {
  const bytes = new TextEncoder().encode(JSON.stringify(clean(s)));
  let b = '';
  for (const c of bytes) b += String.fromCharCode(c);
  return HEAD + btoa(b).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}
export function decode(code: string): Spec | null {
  const c = code.trim();
  if (!c.startsWith(HEAD) || c.length > 40_000) return null;
  try {
    const b = atob(c.slice(HEAD.length).replace(/-/g, '+').replace(/_/g, '/'));
    return clean(JSON.parse(new TextDecoder().decode(Uint8Array.from(b, x => x.charCodeAt(0)))));
  } catch { return null; }
}

/** What a widget has to be told about, so nothing it does not show is ever asked for. */
export type Need = 'quick' | 'awake' | 'noise' | 'timers' | 'sec' | 'min' | 'sys' | 'weather' | 'media' | 'song' | 'battery' | 'todos';
const TOKEN_NEED: Record<string, Need> = { s: 'sec', temp: 'weather', feels: 'weather', sky: 'weather', place: 'weather', max: 'weather', min: 'weather', rain: 'weather', cpu: 'sys', ram: 'sys', gpu: 'sys', battery: 'battery', track: 'media', artist: 'media', todo: 'todos' };
const SOURCE_NEED: Partial<Record<Source, Need>> = { cpu: 'sys', ram: 'sys', gpu: 'sys', battery: 'battery', humidity: 'weather', song: 'song', minute: 'sec' };
const CONTROL_NEED: Partial<Record<ControlId, Need>> = { volume: 'quick', dark: 'quick', play: 'media', awake: 'awake', noise: 'noise', focus: 'timers', timer: 'timers' };
const KIND_NEED: Partial<Record<Kind, Need>> = { sky: 'weather', days: 'weather', cover: 'media', keys: 'media', todos: 'todos', dial: 'min', month: 'min', moon: 'min', year: 'min' };
export function needsOf(s: Spec): Need[] {
  const out = new Set<Need>();
  for (const l of s.layers) {
    const k = KIND_NEED[l.k];
    if (k) out.add(k);
    const c = l.k === 'ctl' && CONTROL_NEED[l.c!];
    if (c) out.add(c);
    if (l.k === 'ring' || l.k === 'bar') out.add(SOURCE_NEED[l.v ?? 'day'] ?? 'min');
    if (l.k === 'text') for (const m of (l.t ?? '').matchAll(/\{(\w+)\}/g)) out.add(TOKEN_NEED[m[1]] ?? 'min');
  }
  return [...out];
}

/** A widget that is one control and nothing else: it can be any of the control centre's sizes. */
export const isControl = (s: Spec) => s.layers.length === 1 && s.layers[0].k === 'ctl';
export const sized = (s: Spec, size: Size): Spec => { const [w, h] = SIZES[size]; return { ...s, size, layers: [{ ...s.layers[0], x: 0, y: 0, w, h }] }; };
/** The desktop's slots: 87 apart, counted from the top right corner. */
export const SLOT = 87, EDGE = 24;
const slot = (v: number, i: 0 | 1, W: number) => { const o = i ? EDGE : (((W - EDGE - 73) % SLOT) + SLOT) % SLOT; return o + Math.round((v - o) / SLOT) * SLOT; };

/** Keeps a widget inside the desktop. */
export function settle(p: Placed, W: number, H: number): Placed {
  const [w, h] = SIZES[p.spec.size], to = (v: number, max: number) => Math.max(0, Math.min(Math.max(0, max), Math.round(v)));
  return { ...p, x: to(p.x, W - w * p.z), y: to(p.y, H - h * p.z) };
}
/** Where a widget let go of comes to rest: in line with a neighbour's edge or a gap away from it, else on an 8-pixel grid; a round or a capsule goes in a slot. */
export function rest(p: Placed, all: Placed[], W: number, H: number): Placed {
  const small = p.spec.size === 'c' || p.spec.size === 'b';
  const near = (v: number, len: number, i: 0 | 1) => {
    let best = small ? slot(v, i, W) : Math.round(v / 8) * 8, d = 11;
    for (const q of all) {
      if (q.key === p.key) continue;
      const a = i ? q.y : q.x, b = a + SIZES[q.spec.size][i] * q.z;
      for (const c of [a, b - len, b + 14, a - 14 - len]) if (Math.abs(c - v) < d) { best = c; d = Math.abs(c - v); }
    }
    return best;
  };
  const [w, h] = SIZES[p.spec.size];
  return settle({ ...p, x: near(p.x, w * p.z, 0), y: near(p.y, h * p.z, 1) }, W, H);
}
/** The first free place for a new widget, from the top right down. */
export function spot(items: Placed[], size: Size, W: number, H: number): { x: number; y: number } {
  const [w, h] = SIZES[size], gap = 14, edge = EDGE;
  const hits = (x: number, y: number) => items.some(p => { const [a, b] = SIZES[p.spec.size]; return x < p.x + a * p.z + gap - 1 && p.x < x + w + gap - 1 && y < p.y + b * p.z + gap - 1 && p.y < y + h + gap - 1; });
  // small ones fill a widget's place together, from its top right corner on
  const row = w < 100 ? [0, SLOT] : [0], col = h < 100 ? [0, SLOT] : [0];
  for (let X = W - edge - w; X >= edge; X -= 174) for (let Y = edge; Y + h <= H - edge; Y += 174) for (const b of col) for (const a of row) { const x = X - a, y = Y + b; if (x >= edge && y + h <= H - edge && !hits(x, y)) return { x, y }; }
  return { x: Math.max(0, W - edge - w), y: edge };
}
