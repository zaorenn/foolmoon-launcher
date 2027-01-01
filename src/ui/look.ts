import type { Fx } from './fx';
import { invoke } from '@tauri-apps/api/core';
import { lensOn } from './lens';
import { emit, on, settings } from './bridge';
import type { Edge, Face, Pattern, SpringId } from './ndress';
import { setPane } from './glass';
import { setSilk, silk } from './ember';
import { LIQUID, MATERIALS, cssVars, finishOf, hexRgb, resolve, type Choice, type Glass, type Finish, type MaterialId, type Resolved } from './material';

/**
 * Preferences shared by every window through the webview's storage, plus the `fm-pref` event so
 * open windows follow a change at once. Theme and appearance end up as attributes and CSS
 * variables on <html>; the stylesheets read nothing else.
 */
/** Told of every choice this window makes, with what it was before (Settings keeps them to be undone). */
let told: (k: string, before: string | null, after: string) => void = () => {};
export const watchChoices = (f: typeof told) => { told = f; };
const keep = (k: string, v: string) => {
  const was = localStorage.getItem('fm.' + k);
  localStorage.setItem('fm.' + k, v);
  if (was !== v) told(k, was, v);
};

export const pref = {
  get: (k: string, d: string) => localStorage.getItem('fm.' + k) ?? d,
  set: (k: string, v: string) => {
    keep(k, v);
    emit('fm-pref', { k, v });
    // what is spoken (wake word, held key, conversation) goes to the chosen agent as well
    if (k === 'agent') invoke('agent_choose', { id: v }).catch(() => {});
  },
};

/**
 * A theme from a pack is chosen as "pack:<id>"; its colours are kept next to the choice
 * (`fm.themepack`) so every window paints them as it opens, before anything is loaded.
 */
export type PackColors = { id: string; name: string; base: string; colors: Record<string, string> };
export const themePack = (): PackColors | null => {
  try { return JSON.parse(localStorage.getItem('fm.themepack') || 'null'); } catch { return null; }
};

export const keepPack = (p: PackColors) => keep('themepack', JSON.stringify(p));

/** A prompt of the user's own that runs from one word in the launcher ("mail …"). */
export type AiCmd = { id: string; key: string; name: string; prompt: string };

export type Look = {
  /** 2 since Moonstone; looks kept before it are brought over by `upgrade`. */
  v: 2;
  accent: string; // '' = theme accent
  /** What the windows are made of, and its colour; '' is the theme's own. */
  material: MaterialId;
  stone: string;
  /** What was changed from the material's own depth, softness, gloss, grain, clearness… */
  finish: Partial<Finish>;
  font: number; // percent
  compact: boolean;
  width: number; // launcher width in px
  /** Start and the open apps on the notch. */
  taskbar?: boolean;
  notch: 'card' | 'pill' | 'glass' | 'frost' | 'paper' | 'minimal' | 'perch' | 'grain';
  /** The solid notch's colour; '' is the theme's own near-black. */
  notchColor: string;
  /** Custom corner radius for the resting notch pill in px (10–32, default 18). */
  notchRadius: number;
  /** The whole notch drawn larger or smaller, resting and open alike (0.85–1.2, default 1). */
  notchScale?: number;
  /** What the notch wears over its material (ndress.ts): its edge, a glow under it (0–1), a pattern, how it springs, its typeface, and its least width at rest (0: as wide as what it shows). */
  notchEdge?: Edge;
  notchGlow?: number;
  notchPattern?: Pattern;
  notchSpring?: SpringId;
  notchFace?: Face;
  notchWidth?: number;
  /** An answer in the notch: 'side', one line lit as it is said, or 'card', the card that opens downwards. */
  notchSay?: 'side' | 'card';
  anim: 'full' | 'reduced' | 'off';
  /** The notch shows the song that is playing, and opens into a player on hover. */
  music: boolean;
  /** ...and sings along: synced lyrics from LRCLIB (the song's name is sent there). */
  lyrics: boolean;
  /** The player and the lyrics take their colour from the song's cover. */
  musicTint: boolean;
  /** What the resting notch shows when nothing else is going on. */
  idleShow: 'clock' | 'date' | 'moon';
  /** Hovering the notch opens it (the time and date, or the player). */
  hoverOpen: boolean;
  /** The mouse wheel over the notch changes the system volume. */
  wheel: boolean;
  /** The resting notch steps aside while a game or a video fills the screen. */
  fsHide: boolean;
  /** ...and while any app is in front; the pointer at the top edge brings it back. */
  hideApps: boolean;
  /** The open notch has a shelf: files dropped on it wait there to be dragged somewhere else. */
  shelf: boolean;
  /** ...and a weather panel (Open-Meteo, for the city typed there or guessed from the time zone). */
  weather: boolean;
  /** ...and a system panel: processor, memory, the graphics card and the loaded model. */
  sys: boolean;
  /** ...and the notifications that came, of this PC and of the paired phone (notch/inbox.tsx). */
  inbox?: boolean;
  /** MoonCall's friends as a tab, while there are any. */
  friends?: boolean;
  /** Downloads and files from friends as a tab. */
  loads?: boolean;
  /** Soft sounds for dictation, questions, the shelf and finished answers. */
  sounds: boolean;
  /** The user's own AI commands for the launcher. */
  aiCmds: AiCmd[];
  /** Where the notch sits: a floating island, flush with the top edge, or just above the taskbar. */
  place: 'island' | 'top' | 'bottom' | 'taskbar';
  /** Keyboard mode: numbered results (Alt+1…9), a clear focus ring everywhere, and the notch on a
   *  shortcut of its own, so nothing needs the mouse. */
  keys: boolean;
  /** The open notch's tabs, in the order the wheel goes through them (MoonAgent is always one). */
  tabs: TabId[];
  /** Where the open notch shows its category tabs: inside as a bottom row, a top segmented bar, or beside the notch as a labeled column. */
  tabsPlace?: 'inside' | 'top' | 'side';
  /** Which tabs say their name: all of them, the open one, or none; how large they are; and a colour of its own for one. */
  tabNames?: 'all' | 'on' | 'none';
  tabSize?: 's' | 'm' | 'l';
  tabTint?: Partial<Record<TabId, string>>;
  /** The notch's animations (fx.ts), as set; they are used with Luna. */
  fx?: Partial<Fx>;
  /** Pulled away from its edge and let go, the notch flies off the screen until it is pulled back. */
  fling?: boolean;
  /** A second thing at rest (a timer beside a song) has a drop of its own beside the notch. */
  split?: boolean;
  /** What is chosen in a row of buttons lies under a lens of clear glass that bends what it passes over. */
  lens?: boolean;
  /** The shelf opens as soon as something is picked up anywhere on the screen. */
  reach?: boolean;
  /** Somebody back at the PC is told what happened meanwhile (notch/recap.tsx). */
  recap?: boolean;
  /** Which tab the notch opens on: the one that fits what is going on, the last one seen, or the first. */
  tabOpen: 'smart' | 'last' | 'first';
};

export type TabId = 'now' | 'agent' | 'inbox' | 'friends' | 'loads' | 'shelf' | 'weather' | 'sys' | 'clip' | 'focus';
export const TAB_IDS: TabId[] = ['now', 'agent', 'inbox', 'friends', 'shelf', 'loads', 'weather', 'clip', 'focus', 'sys'];
/** An order of tabs with the notifications in it, after MoonAgent: one chosen before that tab was there does not name it. */
export const withInbox = (order: TabId[], on: boolean): TabId[] => {
  if (!on || order.includes('inbox')) return order;
  const i = order.indexOf('agent') + 1 || order.length;
  return [...order.slice(0, i), 'inbox', ...order.slice(i)];
};

/** The same with MoonCall's friends, after the notifications; it shows once there is somebody. */
export const withFriends = (order: TabId[], on: boolean): TabId[] => {
  if (!on || order.includes('friends')) return on ? order : order.filter(t => t !== 'friends');
  const i = order.indexOf('inbox') + 1 || order.indexOf('agent') + 1 || order.length;
  return [...order.slice(0, i), 'friends', ...order.slice(i)];
};

/** The same with what comes in and goes out, after the shelf. */
export const withLoads = (order: TabId[], on: boolean): TabId[] => {
  if (!on || order.includes('loads')) return on ? order : order.filter(t => t !== 'loads');
  const i = order.indexOf('shelf') + 1 || order.indexOf('agent') + 1 || order.length;
  return [...order.slice(0, i), 'loads', ...order.slice(i)];
};

/** Always there. */
export const LOCKED_TABS: TabId[] = ['now', 'agent'];
/** The tabs that are on, in order, as the look says them (the old switches included). */
export function tabsOf(l: Look): TabId[] {
  const on = (p: TabId) => (p === 'shelf' ? l.shelf : p === 'weather' ? l.weather : p === 'sys' ? l.sys : p === 'inbox' ? l.inbox !== false : p === 'friends' ? l.friends !== false : p === 'loads' ? l.loads !== false : true);
  const base = l.tabs?.length ? l.tabs : (['now', 'agent', 'shelf', 'weather', 'sys'] as TabId[]);
  const out = base.filter((p, i) => base.indexOf(p) === i && on(p));
  for (const p of LOCKED_TABS) if (!out.includes(p)) out.unshift(p);
  return withLoads(withFriends(withInbox(out, on('inbox')), on('friends')), on('loads'));
}
/** These tabs, in this order, and no others. */
export const tabsPatch = (t: TabId[]): Partial<Look> => ({ tabs: t, shelf: t.includes('shelf'), weather: t.includes('weather'), sys: t.includes('sys'), inbox: t.includes('inbox'), friends: t.includes('friends'), loads: t.includes('loads') });

export const LOOK: Look = { v: 2, accent: '', material: 'moonstone', stone: '', finish: {}, font: 100, compact: false, width: 750, taskbar: false, notch: 'card', notchColor: '', notchRadius: 18, notchScale: 1, anim: 'full', music: true, lyrics: true, musicTint: true, idleShow: 'clock', hoverOpen: true, wheel: true, fsHide: true, hideApps: true, shelf: true, weather: true, sys: true, inbox: true, friends: true, loads: true, sounds: false, aiCmds: [], place: 'island', keys: false, tabs: ['now', 'agent', 'inbox', 'shelf', 'weather', 'clip', 'focus', 'sys'], tabsPlace: 'inside', tabOpen: 'smart' };

/** Colours offered for the stone: dark ones tint it, light ones are for ceramic and paper. */
export const STONES = ['#1e1b1c', '#14181f', '#1b1a22', '#14201d', '#241614'];
export const PALE_STONES = ['#efe8da', '#f4f2ee', '#e6d9c4', '#e3e8ee', '#efe2df'];
/** Notch colours: the theme's own, then a few dark ones that keep the notch quiet. */
export const NOTCHES = ['#1b1c22', '#221419', '#0f1f1b', '#1c1830', '#2e1113', '#2a2a2a'];
export const ACCENTS = ['#DB3036', '#D9653B', '#C99A3C', '#4F9D69', '#3E8E9C', '#4F7FC2', '#7E6BB8', '#B65C86', '#B9C4D9'];

/* ---- looks from before Moonstone ---- */

type Old = Record<string, unknown>;
const str = (v: unknown) => (typeof v === 'string' ? v : '');
const n01 = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? v : undefined);
/** Is a colour light enough to need dark ink on it? */
const light = (hex: string) => { const v = hexRgb(hex); return !!v && 0.299 * v[0] + 0.587 * v[1] + 0.114 * v[2] > 0.6; };

/** The surface of an older look (tinted glass, frost, paper, matte, neumorph) in today's materials. */
function surface(o: Old): Pick<Look, 'material' | 'stone' | 'finish'> {
  const was = str(o.material), paper = str(o.paper), tint = str(o.tint), finish: Partial<Finish> = {};
  const opacity = n01(o.opacity), changed = (opacity !== undefined && Math.abs(opacity - 0.72) > 0.011) || !!tint || o.blur === false || (n01(o.blurPx) ?? 28) !== 28 || (n01(o.specular) ?? 0.65) !== 0.65;
  // tinted glass was what everyone had; only who changed it chose it
  const material: MaterialId = was === 'frost' ? 'frost' : was === 'paper' ? (light(paper || '#efe8da') ? 'paper' : 'moonstone') : was === 'neumorph' ? (light(paper || '#e7ebf0') ? 'ceramic' : 'moonstone') : was === 'glass' && changed ? 'glass' : 'moonstone';
  if (material === 'glass' || material === 'frost') {
    if (o.blur === false) finish.clear = 0;
    else if (opacity !== undefined) finish.clear = Math.min(0.6, Math.max(0, 1 - opacity));
    const b = n01(o.blurPx); if (b !== undefined && b !== 28) finish.blur = b;
    const s = n01(o.specular); if (s !== undefined && s !== 0.65) finish.gloss = s;
  }
  if (was === 'neumorph') {
    const d = n01(o.depth), s = n01(o.softness);
    if (d !== undefined && d !== 9) finish.depth = Math.min(1, d / 18);
    if (s !== undefined && s !== 20) finish.soft = Math.min(1, s / 36);
  }
  const r = n01(o.radius); if (r !== undefined && r !== 16) finish.radius = Math.min(22, Math.max(0, r));
  if (o.grain === true) finish.grain = Math.max(0.5, finishOf(material).grain);
  const pale = material === 'paper' || material === 'ceramic';
  return { material, stone: pale ? (paper && paper !== '#efe8da' ? paper : '') : tint, finish };
}

const KEPT = ['accent', 'font', 'compact', 'width', 'notch', 'taskbar', 'notchColor', 'notchRadius', 'notchScale', 'split', 'lens', 'anim', 'music', 'lyrics', 'musicTint', 'idleShow', 'hoverOpen', 'wheel', 'fsHide', 'hideApps', 'reach', 'shelf', 'weather', 'sys', 'sounds', 'aiCmds', 'place', 'keys', 'inbox', 'friends', 'loads', 'tabs', 'tabsPlace', 'tabNames', 'tabSize', 'tabTint', 'fx', 'tabOpen', 'fling', 'recap', 'notchEdge', 'notchGlow', 'notchPattern', 'notchSpring', 'notchFace', 'notchWidth', 'notchSay'] as const;
/** What a stored look or a pack's look says, in today's terms; only what it speaks of. */
export function upgrade(raw: unknown): Partial<Look> {
  if (!raw || typeof raw !== 'object') return {};
  const o = raw as Old, out: Old = {};
  for (const k of KEPT) if (k in o && o[k] !== null && o[k] !== undefined) out[k] = o[k];
  if (Array.isArray(o.tabs) && !('sys' in o)) out.sys = (o.tabs as unknown[]).includes('sys');
  if (o.v === 2 || (o.finish && typeof o.finish === 'object') || ['moonstone', 'obsidian', 'ceramic', 'titanium', 'crystal', 'grain'].includes(str(o.material))) {
    if (MATERIALS.includes(o.material as MaterialId)) out.material = o.material;
    if (typeof o.stone === 'string') out.stone = o.stone;
    if (o.finish && typeof o.finish === 'object') out.finish = o.finish;
  } else if (['material', 'opacity', 'tint', 'paper', 'blur', 'grain'].some(k => k in o)) Object.assign(out, surface(o));
  return out as Partial<Look>;
}

/* ---- liquid glass or a theme, never the two at once ---- */

/** Everything is of liquid glass, or nothing is: what the windows are made of decides for the notch and the widgets too. */
export const isGlass = (l: Pick<Look, 'material'>) => LIQUID.includes(l.material);
const GLASS_NOTCH: Look['notch'][] = ['glass', 'perch'];
/** What the notch may be made of beside windows of glass, or of anything else. */
export const notchFits = (n: Look['notch'], glass: boolean) => n === 'minimal' || GLASS_NOTCH.includes(n) === glass;
export const oneKind = (l: Look): Look => (notchFits(l.notch, isGlass(l)) ? l : { ...l, notch: isGlass(l) ? 'glass' : 'pill' });
/** What everything is made of, as one is asked for it: stone (any solid material), liquid glass, or grain. */
export type Kind = 'stone' | 'glass' | 'grain';
export const KINDS: readonly Kind[] = ['stone', 'glass', 'grain'];
export const kindOf = (l: Pick<Look, 'material'>): Kind => (isGlass(l) ? 'glass' : l.material === 'grain' ? 'grain' : 'stone');
/** What changes to go over to another kind, the notch with it: what was worn there last, else the kind's usual in the same tone. */
export function toKind(l: Look, kind: Kind, onlyLook = false): Partial<Look> {
  const from = kindOf(l);
  if (from === kind) return {};
  const { material, stone, finish, notch, notchColor } = l, key = (k: Kind) => (k === 'stone' ? 'kind.theme' : 'kind.' + k);
  if (!onlyLook) keep(key(from), JSON.stringify({ material, stone, finish, notch, notchColor }));
  const day = resolve({ base: 'blood', material, stone, finish }).tokens.light, angle = finish.angle === undefined ? {} : { angle: finish.angle };
  const usual: Partial<Look> = kind === 'glass' ? { material: day ? 'crystal' : 'glass', stone: '', finish: angle, notch: 'glass' }
    : kind === 'grain' ? { material: 'grain', stone: '', finish: angle, notch: 'grain', notchColor: '' }
    : { material: day ? 'ceramic' : 'moonstone', stone: '', finish: angle, notch: LOOK.notch, notchColor: '' };
  try {
    const was = upgrade(JSON.parse(localStorage.getItem('fm.' + key(kind)) || 'null'));
    if (was.material && kindOf(was as Look) === kind) return { ...usual, ...was };
  } catch { /* nothing kept that can be read */ }
  return usual;
}

/** Against the screen's lower edge and opening upwards: above the Windows taskbar, or in it. */
export const atBottom = (place: Look['place']) => place === 'bottom' || place === 'taskbar';
const parse = (raw: string | null): Look => {
  try { return oneKind({ ...LOOK, ...(raw ? upgrade(JSON.parse(raw)) : {}) }); } catch { return { ...LOOK }; }
};
export const getLook = () => parse(localStorage.getItem('fm.look'));
/** A look read from a file, whole; throws when it is not one. */
export const readLook = (raw: string): Look => oneKind({ ...LOOK, ...upgrade(JSON.parse(raw)) });

/* ---- from theme and look to the page ---- */

type Theme = { base: 'blood' | 'new'; colors: Record<string, string> };
const COLOR = /^#[0-9a-f]{3,8}$/i;
/** A pack's colour as #rrggbb, also when it was written as rgb() or rgba(). */
const opaque = (v: string | undefined): string => {
  if (!v) return '';
  if (COLOR.test(v.trim())) return v.trim();
  const m = /^rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)/i.exec(v.trim());
  return m ? '#' + m.slice(1, 4).map(x => Math.min(255, Math.round(Number(x))).toString(16).padStart(2, '0')).join('') : '';
};
export const readTheme = (t: string | null, pack = themePack()): Theme => {
  const p = t?.startsWith('pack:') ? pack : null;
  const colors = Object.fromEntries(Object.entries(p?.colors ?? {}).map(([k, v]) => [k, typeof v === 'string' ? opaque(v) : '']).filter(([, v]) => v));
  return { base: (p ? p.base : t) === 'new' ? 'new' : 'blood', colors };
};

const inkOf = (c: Record<string, string>) => ({ t: c.t, t2: c.t2, t3: c.t3, ok: c.ok, bad: c.bad });
/** What the windows are made of. */
export const choice = (l: Look, t: Theme): Choice => ({ base: t.base, material: l.material, accent: l.accent || t.colors.acc, stone: l.stone || t.colors.tint || t.colors.glass, finish: l.finish, ink: inkOf(t.colors) });
/** The two colours that tell a ready look apart at a glance: its accent and its stone. */
export const resolveLook = (l: Partial<Look>, base: 'blood' | 'new') => { const t = resolve(choice({ ...LOOK, ...l }, { base, colors: {} })).tokens; return { acc: t.accent, stone: t.stone }; };
/** What the windows are made of now, worked out (the widgets are cut from the same). */
export const worn = (): Resolved => resolve(choice(look, theme));
/** How clear stone must be before our own frost is laid behind it. */
const THROUGH = 0.12;
const frost = (g: Glass): Glass => ({ ...g, refract: 0, fringe: 0, reflect: 0 });
/** The live glass under a notch that is of glass while the windows are, or of clear grain as they are; null for every other notch. */
export function notchGlass(l: Look): Glass | null {
  if (!calm && l.notch === 'grain' && l.material === 'grain') { const x = resolve(notchChoice(l, theme)); return x.finish.clear >= THROUGH ? frost(x.glass) : null; }
  if (calm || !LIQUID.includes(l.material) || (l.notch !== 'glass' && l.notch !== 'perch')) return null;
  // the notch is dark by day too, and its words white
  const { clear, blur, ...rest } = l.finish, night = l.material === 'glass';
  const c = choice(l, theme), stone = night ? c.stone : '';
  // glass nobody picked a colour for has none: what is behind it, dimmed as far as the words need it
  const finish = { ...(stone ? {} : { tint: 0 }), ...(night ? l.finish : rest) };
  const x = resolve({ ...c, material: 'glass', stone, finish });
  return x.finish.clear > 0.01 ? x.glass : null;
}
/** What the notch is cut from: polished black, or glass, or paper, whatever the windows are. */
export function notchChoice(of: Look, t: Theme): Choice {
  const l = oneKind(of), own = l.notchColor || t.colors.notch || '', base = { base: t.base, accent: l.accent || t.colors.acc, ink: inkOf(t.colors) };
  const f: Partial<Finish> = { angle: l.finish.angle };
  if (l.notch === 'perch') return { ...base, material: 'glass', stone: '#0e1018', finish: { ...f, clear: 0.16, gloss: 0.72, depth: 0.55 } };
  if (l.notch === 'glass' || l.notch === 'frost') return { ...base, material: l.notch, stone: l.stone || t.colors.tint, finish: { ...f, clear: l.notch === 'glass' ? 0.14 : 0.08 } };
  // the glow and the grain are those the windows have, if they are of grain too
  if (l.notch === 'grain') return { ...base, material: 'grain', stone: own, finish: l.material === 'grain' ? { ...f, tint: l.finish.tint, grain: l.finish.grain, clear: l.finish.clear, blur: l.finish.blur } : f };
  if (l.notch === 'paper') return { ...base, material: 'paper', stone: l.material === 'paper' ? l.stone : '', finish: f };
  // the card: a sheet of warm white paper, the way a note in MoonNotes looks
  if (l.notch === 'card') return { ...base, material: 'paper', stone: '#f6f2ef', finish: { ...f, depth: 0.35 } };
  return { ...base, material: light(own) ? 'ceramic' : 'obsidian', stone: own, finish: { ...f, gloss: 0.55 } };
}

let theme: Theme = { base: 'blood', colors: {} };
let look: Look = LOOK;
let painted: Record<string, string> = {};
let frame = '';

function paint() {
  if (typeof document === 'undefined') return;
  const r = document.documentElement, l = look;
  const notch = document.body?.classList.contains('notch');
  const x = resolve(notch ? notchChoice(l, theme) : choice(l, theme));
  const vars = cssVars(x);
  vars['--fz'] = String(Math.min(1.25, Math.max(0.85, l.font / 100)));
  vars['--notch-r'] = `${Math.min(32, Math.max(10, Math.round(l.notchRadius || 18)))}px`;
  if (x.wash) vars['--wash'] = silk(x.wash, x.tokens.canvas) || vars['--wash'];
  setSilk(x.wash, x.tokens.canvas, calm || game || l.anim !== 'full');
  // only what changed: setting a variable on the root makes the whole page look its styles up again
  for (const [k, v] of Object.entries(vars)) if (painted[k] !== v) r.style.setProperty(k, v);
  painted = vars;
  const data: Record<string, string> = { fm: theme.base, mat: x.material, tex: x.texture, light: x.tokens.light ? '1' : '', compact: l.compact ? '1' : '', lens: l.lens && !calm ? '1' : '', notch: l.notch, place: l.place === 'taskbar' ? 'bottom' : l.place, anim: (calm || game) && l.anim === 'full' ? 'reduced' : l.anim, keys: l.keys ? '1' : '' };
  for (const [k, v] of Object.entries(data)) if (r.dataset[k] !== v) r.dataset[k] = v;
  if (data.lens) lensOn();
  r.style.colorScheme = x.tokens.light ? 'light' : 'dark';
  setPane(LIQUID.includes(x.material) && x.finish.clear > 0.01 ? x.glass : null);
  frameLook(x);
  for (const f of [...dressed]) f();
}
const dressed = new Set<() => void>();
/** `f` runs whenever the windows' material or colours may have changed. */
export const onWorn = (f: () => void) => { dressed.add(f); return () => { dressed.delete(f); }; };

/** The window's own frame and what Windows puts behind it follow the material too. */
function frameLook(x: Resolved) {
  const b = document.body?.classList;
  if (!b || b.contains('notch') || b.contains('pet') || b.contains('lens') || b.contains('widgets') || b.contains('lyrics')) return;
  // liquid glass is drawn by the PC behind the page (src-tauri/src/liquid.rs); on a battery that is being saved the plain pane stays
  const glass = LIQUID.includes(x.material) && x.finish.clear > 0.01 && !calm && !refused ? x.glass : null;
  const own = b.contains('launcher'), liquid = LIQUID.includes(x.material);
  // the launcher keeps the corners of its look whatever it is made of: Windows would blur behind it only with corners of its own, so
  // what is clear enough to see through is frosted by the same engine, without the bending
  frosted = own && !liquid && x.finish.clear >= THROUGH && !calm && !refused;
  const f = { light: x.tokens.light, clear: x.finish.clear > 0.01 && !own, caption: x.tokens.canvas, border: x.tokens.raise, glass: frosted ? frost(x.glass) : glass, radius: frameRadius(x) };
  // (MoonCall in pieces has no frame, and its glass is told where it stands by the page: call/pieces.ts)
  if (document.documentElement.dataset.pieces) { frame = ''; delete document.documentElement.dataset.liquid; return; }
  const key = JSON.stringify([f, calm]);
  if (key === frame) return;
  frame = key;
  // the launcher stands free in its window when its stone is not clear: room is left around it for its shadow
  invoke<{ room: number; liquid: boolean } | null>('frame_look', f).then(got => {
    const r = document.documentElement, room = got?.room;
    if (!got?.liquid) { delete r.dataset.liquid; delete r.dataset.frosted; }
    r.dataset.solid = own && !got?.liquid ? '1' : '';
    if (room) { r.dataset.frame = 'own'; r.style.setProperty('--room', room + 'px'); }
    else { delete r.dataset.frame; r.style.removeProperty('--room'); }
  }, () => {});
}

export const reframe = () => paint();

/** How round a window of the look is: the launcher's own frame (launcher.css, --frame-r), and the shine inside the edge of the others. */
const frameRadius = (x: Resolved) => Math.min(24, Math.max(0, Math.round(x.finish.radius * 1.5)));
/** The PC could not draw the glass: this page does not ask again until it is loaded anew. */
let refused = false;
/** The glass behind this page is only frost, and the page goes on drawing its own light and grain. */
let frosted = false;

/** On a battery that is being saved the windows move less, as if that had been chosen. */
let calm = false;
/** While a game or a film fills the screen nothing of ours moves more than it must: the graphics card is needed elsewhere. */
let game = false;
export function setCalm(on: boolean) { if (on !== calm) { calm = on; paint(); } }

/** What belongs to Luna can be used here; remembered, so that a window is drawn right before the answer has come (luna.rs). */
let luna = typeof localStorage !== 'undefined' && localStorage.getItem('fm.luna') === '1';
/**
 * New things come to Luna first. Each is here with the day it opens for everybody ("2027-03-01"); '' while no day is set. When its day
 * has come nothing asks for Luna any more, with no update needed.
 */
export const EARLY = { grain: '', notch: '', voice: '', replay: '', companion: '', meet: '' };
export type Early = keyof typeof EARLY;
export const free = (day: string, now = Date.now()) => !!day && now >= Date.parse(day + 'T00:00:00Z');
export const lunaOpen = (what: Early = 'grain') => luna || free(EARLY[what]);
function setLuna(has: boolean) {
  if (has === luna) return;
  luna = has;
  try { localStorage.setItem('fm.luna', has ? '1' : ''); } catch { /* full */ }
  applyLook(getLook());
  syncSharedTheme();
}
/** Whether Luna is open, asked now: a button pressed before the first answer has come does not send its owner away. */
export const askLuna = () => invoke<{ has: boolean }>('luna_state').then(s => { if (s) setLuna(s.has === true); return luna; }, () => luna);
/** Follows whether Luna is open; every window that wears a look asks for it once. */
export function watchLuna() {
  on<{ has: boolean }>('luna', s => setLuna(s?.has === true));
  askLuna();
  // a window left open for days hears of a membership that ran out when it is used again
  let asked = Date.now();
  addEventListener('focus', () => { if (Date.now() - asked > 60_000) { asked = Date.now(); askLuna(); } });
}
/** The look as it can be worn: grain belongs to Luna. What was chosen stays chosen, and is back when Luna is. */
export const wearable = (l: Look, has = lunaOpen('grain')): Look => (has || (l.material !== 'grain' && l.notch !== 'grain') ? l
  : { ...l, ...(l.material === 'grain' ? { material: 'moonstone' as const, finish: l.finish.angle === undefined ? {} : { angle: l.finish.angle } } : {}), ...(l.notch === 'grain' ? { notch: 'pill' as const } : {}) });

export const applyTheme = (t: string | null) => { theme = readTheme(t); paint(); };
export function applyLook(l: Look) { look = wearable(oneKind(l)); paint(); }

let syncTimer = 0;
/**
 * Publishes the look for the other FoolMoon apps (%APPDATA%\FoolMoon\shared\theme.json). Only the
 * choices go out; crates/foolmoon-core works the same colours and shadows out of them for all.
 */
export function syncSharedTheme(l: Look = getLook()) {
  clearTimeout(syncTimer);
  syncTimer = window.setTimeout(() => { invoke('theme_sync_write', { theme: themePayload(l), picture: pictureOf(l) }).catch(() => {}); }, 150);
}

/** The light inside grain as it is drawn here, for an app that cannot draw it itself (MoonBrowser); '' for any other look. */
function pictureOf(l: Look): string {
  const x = resolve(choice(wearable(l), readTheme(pref.get('theme', 'blood'))));
  return (x.wash && /^url\("(data:image\/webp;base64,[\w+/=]+)"\)/.exec(silk(x.wash, x.tokens.canvas, false))?.[1]) || '';
}

/** The look as the other apps read it: what was chosen, with the theme it was chosen on. */
export function themePayload(l: Look = getLook()) {
  const t = pref.get('theme', 'blood'), th = readTheme(t), tp = t.startsWith('pack:') ? themePack() : null;
  return { name: tp?.name || (th.base === 'new' ? 'New Moon' : 'Blood Moon'), choice: choice(wearable(l), th), font: l.font, motion: l.anim };
}

export function setLook(to: Look) {
  const l = oneKind(to);
  const v = JSON.stringify({ ...l, v: 2 });
  keep('look', v);
  applyLook(l);
  emit('fm-pref', { k: 'look', v });
  syncSharedTheme(l);
}

/** Applies the stored theme and look now and whenever another window changes them. */
export function watchLook(onChange?: (l: Look) => void) {
  theme = readTheme(pref.get('theme', 'blood'));
  applyLook(getLook());
  watchLuna();
  on<{ saver: boolean }>('power', p => setCalm(!!p?.saver));
  on<boolean>('game', v => { if ((v === true) !== game) { game = v === true; paint(); } });
  invoke<boolean>('battery_saver').then(on => setCalm(on === true)).catch(() => {});
  // the first picture of the glass is on the screen: the page lets go of the pane it drew until then
  on<boolean>('liquid', there => {
    const d = document.documentElement.dataset;
    const [is, not] = frosted ? ['frosted', 'liquid'] : ['liquid', 'frosted'];
    delete d[not];
    if (there) { if (d[is] !== '1') d[is] = '1'; return; }
    delete d[is];
    if (!calm) { refused = true; frame = ''; paint(); }
  });
  return on<{ k: string; v: string }>('fm-pref', p => {
    if (p.k === 'theme') applyTheme(p.v);
    if (p.k === 'lang') location.reload();
    if (p.k === 'look') { const l = parse(p.v); applyLook(l); onChange?.(l); }
  });
}

/** The shortcut keyboard mode gives the notch, unless the user picked another one. */
export const NOTCH_KEY = 'Win+Alt+N';

/**
 * Turns keyboard mode on or off. Turning it on also gives the notch its shortcut when it has none
 * and the combination is free; turning it off takes that shortcut away again, unless it was changed.
 * A shortcut the user cleared (stored as "") stays cleared.
 */
export async function setKeyboardMode(on: boolean) {
  setLook({ ...getLook(), keys: on });
  const s = await settings.get();
  const hk = { ...s.hotkeys };
  if (on && hk.notch === undefined && !Object.values(hk).includes(NOTCH_KEY)) hk.notch = NOTCH_KEY;
  else if (!on && hk.notch === NOTCH_KEY) delete hk.notch;
  else return;
  await settings.set({ ...s, hotkeys: hk });
}

/** Motion's reducedMotion setting for the current animation level. */
export const motionMode = (l: Look) => (l.anim === 'full' ? 'user' : 'always') as 'user' | 'always';

/** Uses the theme from a pack: its colours, and the appearance settings it brings along. */
export function choosePackTheme(id: string, name: string, t: { base: string; colors: Record<string, string>; look: unknown }) {
  keep('themepack', JSON.stringify({ id, name, base: t.base, colors: t.colors } satisfies PackColors));
  applyTheme('pack:' + id);
  pref.set('theme', 'pack:' + id);
  // the pack's own accent, stone and finish show instead of ones picked for another theme
  const l: Look = { ...getLook(), accent: '', stone: '', finish: {}, ...upgrade(t.look) };
  setLook(l);
  return l;
}
