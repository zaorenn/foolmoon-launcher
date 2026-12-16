import { invoke } from '@tauri-apps/api/core';
import { emit, on, settings } from './bridge';

/**
 * Preferences shared by every window through the webview's storage, plus the `fm-pref` event so
 * open windows follow a change at once. Theme and appearance end up as attributes and CSS
 * variables on <html>; the stylesheets read nothing else.
 */
export const pref = {
  get: (k: string, d: string) => localStorage.getItem('fm.' + k) ?? d,
  set: (k: string, v: string) => {
    localStorage.setItem('fm.' + k, v);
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

// The pack was checked when it was imported; this keeps a hand-edited storage from breaking out
// too: only the colours a pack may set (packs.rs COLORS), and values made of plain colour syntax
// with no function that could fetch anything (url(), image-set() …).
const KEYS = new Set(['acc', 'acc2', 'rim', 'glass', 'glass2', 'hair', 'edge', 'sel', 't', 't2', 't3', 'ok', 'bad', 'tint', 'notch']);
const FNS = new Set(['rgb', 'rgba', 'hsl', 'hsla', 'oklch', 'oklab', 'color-mix', 'in', 'srgb']);
const safe = (v: string) => /^[#\w\s(),.%/-]+$/.test(v) && !/\/\//.test(v) && [...v.matchAll(/([a-z-]+)\s*\(/gi)].every(m => FNS.has(m[1].toLowerCase()));

export const applyTheme = (t: string | null) => {
  const r = document.documentElement;
  const p = t?.startsWith('pack:') ? themePack() : null;
  const base = p ? p.base : t;
  if (base === 'new') r.dataset.fm = 'new';
  else delete r.dataset.fm;
  const c = Object.fromEntries(Object.entries(p?.colors ?? {}).filter(([k, v]) => KEYS.has(k) && typeof v === 'string' && safe(v)));
  // an accent alone still recolours its lighter shade and the selection
  if (c.acc && !c.acc2) c.acc2 = `color-mix(in srgb, ${c.acc} 72%, white)`;
  if (c.acc && !c.sel) c.sel = `color-mix(in srgb, ${c.acc} 16%, transparent)`;
  // Settings shows the theme's own accent and tint as the first swatch of each row
  if (c.acc) c['sw-acc'] = c.acc;
  if (c.tint) { const v = rgb(c.tint); if (v) { c['tint-rgb'] = v; c['sw-tint'] = c.tint; } delete c.tint; }
  const css = Object.entries(c).map(([k, v]) => `--${k}:${v}`).join(';');
  let st = document.getElementById('fm-pack');
  if (!css) { st?.remove(); return; }
  if (!st) { st = document.createElement('style'); st.id = 'fm-pack'; document.head.appendChild(st); }
  // above both built-in themes, below the accent and tint picked in Settings (set inline)
  st.textContent = `:root:root:root{${css}}`;
};

/** A prompt of the user's own that runs from one word in the launcher ("mail …"). */
export type AiCmd = { id: string; key: string; name: string; prompt: string };

export type Look = {
  accent: string; // '' = theme accent
  tint: string; // '' = theme tint
  opacity: number; // launcher tint opacity, 0.4–1
  blur: boolean;
  font: number; // percent
  compact: boolean;
  width: number; // launcher width in px
  notch: 'pill' | 'glass' | 'frost' | 'paper' | 'minimal';
  /** The solid notch's colour; '' is the theme's own near-black. */
  notchColor: string;
  /** Custom corner radius for the resting notch pill in px (10–32, default 18). */
  notchRadius: number;
  /** The surface of the launcher and Settings: tinted glass, frost, paper, matte, or neumorph. */
  material: 'glass' | 'frost' | 'paper' | 'matte' | 'neumorph';
  /** Material-specific tuning controls synced with shared/theme.json. */
  blurPx?: number;
  specular?: number;
  fullGlass?: boolean;
  depth?: number;
  softness?: number;
  radius?: number;
  /** The colour of paper, wherever it is used: the app's surface and the paper notch. */
  paper: string;
  anim: 'full' | 'reduced' | 'off';
  grain: boolean;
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
  /** Soft sounds for dictation, questions, the shelf and finished answers. */
  sounds: boolean;
  /** The user's own AI commands for the launcher. */
  aiCmds: AiCmd[];
  /** Where the notch sits: a floating island, flush with the top edge, or just above the taskbar. */
  place: 'island' | 'top' | 'bottom';
  /** Keyboard mode: numbered results (Alt+1…9), a clear focus ring everywhere, and the notch on a
   *  shortcut of its own, so nothing needs the mouse. */
  keys: boolean;
};

export const LOOK: Look = { accent: '', tint: '', opacity: 0.72, blur: true, font: 100, compact: false, width: 750, notch: 'pill', notchColor: '', notchRadius: 18, material: 'glass', paper: '#efe8da', anim: 'full', grain: false, music: true, lyrics: true, musicTint: true, idleShow: 'clock', hoverOpen: true, wheel: true, fsHide: true, hideApps: true, shelf: true, weather: true, sys: false, sounds: false, aiCmds: [], place: 'island', keys: false };

/** Paper colours offered next to the colour picker: cream, white, kraft, blue-grey, rose, sage. */
export const PAPERS = ['#efe8da', '#f5f3ee', '#e6d6bb', '#e2e9ef', '#f1e2df', '#e3eadb'];
/** Notch colours: the theme's own, then a few dark ones that keep the notch quiet. */
export const NOTCHES = ['#1b1c22', '#221419', '#0f1f1b', '#1c1830', '#2e1113', '#2a2a2a'];

export const ACCENTS = ['#E5383B', '#FF7A45', '#F2B33D', '#3CCF7E', '#2EC4B6', '#4C8DFF', '#8B5CF6', '#E85D9E', '#C9CDD6'];

const parse = (raw: string | null): Look => {
  try { return { ...LOOK, ...(raw ? JSON.parse(raw) : {}) }; } catch { return { ...LOOK }; }
};
export const getLook = () => parse(localStorage.getItem('fm.look'));

const rgb = (hex: string) => {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1], 16);
  return `${n >> 16} ${(n >> 8) & 255} ${n & 255}`;
};
/** Is a colour light enough to need dark ink on it? */
const light = (hex: string) => {
  const v = rgb(hex)?.split(' ').map(Number);
  return !!v && (0.299 * v[0] + 0.587 * v[1] + 0.114 * v[2]) / 255 > 0.6;
};

export function applyLook(l: Look) {
  const r = document.documentElement;
  const set = (k: string, v: string | null) => (v === null ? r.style.removeProperty(k) : r.style.setProperty(k, v));
  const acc = /^#[0-9a-f]{3,8}$/i.test(l.accent) ? l.accent : '';
  set('--acc', acc || null);
  set('--acc2', acc ? `color-mix(in srgb, ${acc} 72%, white)` : null);
  set('--sel', acc ? `color-mix(in srgb, ${acc} 16%, transparent)` : null);
  set('--tint-rgb', l.tint ? rgb(l.tint) : null);
  set('--tint-a', String(l.blur ? Math.min(1, Math.max(0.12, l.opacity)) : Math.max(0.97, l.opacity)));
  set('--glass-blur', `${Math.min(48, Math.max(0, Math.round(l.blurPx ?? 28)))}px`);
  set('--glass-spec', String(Math.min(1, Math.max(0, l.specular ?? 0.65))));
  set('--neu-d', `${Math.min(18, Math.max(2, Math.round(l.depth ?? 9)))}px`);
  set('--neu-b', `${Math.min(36, Math.max(6, Math.round(l.softness ?? 20)))}px`);
  set('--fm-r', `${Math.min(28, Math.max(8, Math.round(l.radius ?? 16)))}px`);
  set('--fz', String(Math.min(1.25, Math.max(0.85, l.font / 100))));
  const paper = rgb(l.paper) ? l.paper : LOOK.paper;
  set('--paper-rgb', rgb(paper));
  set('--notch', rgb(l.notchColor) ? l.notchColor : null);
  set('--notch-r', `${Math.min(32, Math.max(10, Math.round(l.notchRadius || 18)))}px`);
  r.dataset.mat = l.material;
  r.dataset.fullGlass = (l.fullGlass ?? true) ? '1' : '';
  // Dark ink on a light surface (paper or light neumorph).
  r.dataset.inkApp = (l.material === 'paper' && light(paper)) || (l.material === 'neumorph' && light(l.paper || '#e7ebf0')) ? '1' : '';
  r.dataset.inkNotch = (l.notch === 'paper' && light(paper)) || (l.notch === 'pill' && light(l.notchColor)) ? '1' : '';
  r.dataset.compact = l.compact ? '1' : '';
  r.dataset.notch = l.notch;
  r.dataset.place = l.place;
  r.dataset.anim = l.anim;
  r.dataset.grain = l.grain ? '1' : '';
  r.dataset.keys = l.keys ? '1' : '';
}

let syncTimer = 0;
/** Publishes the active theme & Notch tokens to `%APPDATA%\FoolMoon\shared\theme.json` for all ecosystem apps. */
export function syncSharedTheme(l: Look = getLook()) {
  clearTimeout(syncTimer);
  syncTimer = window.setTimeout(() => {
    const t = pref.get('theme', 'blood');
    const tp = t.startsWith('pack:') ? themePack() : null;
    const base = tp ? tp.base : t === 'new' ? 'new' : 'blood';
    const colors: Record<string, string> = { ...(tp?.colors ?? {}) };
    if (l.accent) colors.acc = l.accent;
    if (l.tint) colors.tint = l.tint;
    if (l.notchColor) colors.notch = l.notchColor;
    invoke('theme_sync_write', {
      theme: {
        schema: 1,
        base,
        name: tp?.name || (base === 'new' ? 'New Moon' : 'Blood Moon'),
        colors,
        material: l.material,
        paper: l.paper,
        accent: l.accent,
        tint: l.tint,
        opacity: l.opacity,
        blur: l.blur,
        grain: l.grain,
        font: l.font,
        notchRadius: l.notchRadius || 18,
        blurPx: l.blurPx ?? 28,
        specular: l.specular ?? 0.65,
        fullGlass: l.fullGlass ?? true,
        depth: l.depth ?? 9,
        softness: l.softness ?? 20,
        radius: l.radius ?? 16,
        updatedAt: Date.now(),
      },
    }).catch(() => {});
  }, 150);
}

export function setLook(l: Look) {
  const v = JSON.stringify(l);
  localStorage.setItem('fm.look', v);
  applyLook(l);
  emit('fm-pref', { k: 'look', v });
  syncSharedTheme(l);
}

/** Applies the stored theme and look now and whenever another window changes them. */
export function watchLook(onChange?: (l: Look) => void) {
  applyTheme(pref.get('theme', 'blood'));
  applyLook(getLook());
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
export function choosePackTheme(id: string, name: string, t: { base: string; colors: Record<string, string>; look: Partial<Look> }) {
  localStorage.setItem('fm.themepack', JSON.stringify({ id, name, base: t.base, colors: t.colors } satisfies PackColors));
  applyTheme('pack:' + id);
  pref.set('theme', 'pack:' + id);
  // the pack's own accent and tint show instead of ones picked for another theme
  const l: Look = { ...getLook(), accent: '', tint: '', ...t.look };
  setLook(l);
  return l;
}
