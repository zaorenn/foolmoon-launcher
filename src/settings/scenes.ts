// Whole desktops to start from: what the windows are made of, the notch and the dock, chosen together.
import type { Look } from '../ui/look';
import { DRESS_KEYS } from '../ui/ndress';
import type { DockLook } from '../ui/bridge';

export type Tag = 'dark' | 'light' | 'glass' | 'calm' | 'colour' | 'work';
export const TAGS: Tag[] = ['dark', 'light', 'glass', 'calm', 'colour', 'work'];
export type Scene = { id: string; name: string; base: 'blood' | 'new'; tags: Tag[]; look: Partial<Look>; dock: DockLook };

/** Every scene says all of these, so nothing of the one tried before it stays behind. */
const notch = (n: Look['notch'], place: Look['place'], notchRadius: number, more: Partial<Look> = {}): Partial<Look> => ({ notch: n, place, notchRadius, notchColor: '', notchScale: 1, tabsPlace: 'inside', idleShow: 'clock', notchEdge: 'line', notchGlow: 0, notchPattern: 'none', notchSpring: 'normal', notchFace: '', notchWidth: 0, ...more });
const win = (material: Look['material'], accent = '', stone = '', finish: Look['finish'] = {}): Partial<Look> => ({ material, accent, stone, finish });
const dock = (d: DockLook): DockLook => ({ position: 'bottom', tint: '', size: 'small', autohide: false, backdropAlways: false, cornerRadius: 18, opaque: false, opacity: 62, adaptiveTone: true, magnify: 'subtle', hyperisland: true, labels: false, windowTitles: false, appsLeft: false, search: 'icon', trayCompact: false, iconShadow: true, runningDivider: true, ...d });

export const SCENES: Scene[] = [
  { id: 'eclipse', name: 'Eclipse', base: 'blood', tags: ['dark', 'calm'], look: { ...win('moonstone'), ...notch('pill', 'top', 18) }, dock: dock({}) },
  { id: 'aurora', name: 'Aurora', base: 'new', tags: ['glass', 'colour'], look: { ...win('glass', '#4F9D69', '#14201d', { clear: 0.38, gloss: 0.8 }), ...notch('perch', 'island', 22, { tabsPlace: 'top' }) }, dock: dock({ cornerRadius: 24, opacity: 46, magnify: 'full' }) },
  { id: 'porcelain', name: 'Porcelain', base: 'new', tags: ['light', 'calm'], look: { ...win('ceramic', '#B65C86'), ...notch('card', 'island', 20) }, dock: dock({ opaque: true, opacity: 100, cornerRadius: 20 }) },
  { id: 'black-mirror', name: 'Black Mirror', base: 'blood', tags: ['dark', 'work'], look: { ...win('obsidian', '#C99A3C', '', { radius: 8, depth: 0.55 }), ...notch('pill', 'top', 12, { idleShow: 'date' }) }, dock: dock({ backdropAlways: true, cornerRadius: 0, opacity: 88, adaptiveTone: false, hyperisland: false, magnify: 'highlight', maximizedBackdrop: 'blur' }) },
  { id: 'clear-sky', name: 'Clear Sky', base: 'new', tags: ['light', 'glass'], look: { ...win('crystal', '#4F7FC2'), ...notch('frost', 'island', 24) }, dock: dock({ cornerRadius: 26, opacity: 40, magnify: 'full', runningDivider: false }) },
  { id: 'deep-work', name: 'Deep Work', base: 'new', tags: ['dark', 'work', 'calm'], look: { ...win('titanium', '#B9C4D9', '', { gloss: 0.3 }), ...notch('minimal', 'top', 12) }, dock: dock({ autohide: true, cornerRadius: 16, opacity: 60, search: 'hidden', magnify: 'off', hyperisland: false }) },
  { id: 'old-letter', name: 'Old Letter', base: 'blood', tags: ['light', 'calm'], look: { ...win('paper', '#A8412E', '#efe8da'), ...notch('paper', 'island', 14) }, dock: dock({ opaque: true, opacity: 100, cornerRadius: 12, magnify: 'highlight' }) },
  { id: 'violet-hour', name: 'Violet Hour', base: 'new', tags: ['dark', 'colour'], look: { ...win('moonstone', '#7E6BB8', '#1b1a22', { depth: 0.65 }), ...notch('pill', 'island', 24, { notchColor: '#1c1830' }) }, dock: dock({ cornerRadius: 24, opacity: 70 }) },
  { id: 'harbour', name: 'Harbour', base: 'new', tags: ['dark', 'work'], look: { ...win('titanium', '#D9653B', '', { grain: 0.7 }), ...notch('pill', 'top', 10, { notchColor: '#1b1c22' }) }, dock: dock({ backdropAlways: true, cornerRadius: 0, opacity: 92, appsLeft: true, labels: true, windowTitles: true, search: 'field', hyperisland: false, magnify: 'highlight', maximizedBackdrop: 'solid' }) },
  { id: 'low-tide', name: 'Low Tide', base: 'new', tags: ['glass', 'calm'], look: { ...win('glass', '#3E8E9C', '#14201d', { clear: 0.3 }), ...notch('glass', 'island', 20) }, dock: dock({ cornerRadius: 22, opacity: 50, search: 'field' }) },
  { id: 'rose-quartz', name: 'Rose Quartz', base: 'blood', tags: ['light', 'colour'], look: { ...win('ceramic', '#B65C86', '#efe2df', { soft: 0.85 }), ...notch('frost', 'island', 26) }, dock: dock({ cornerRadius: 28, opacity: 55, magnify: 'full' }) },
  { id: 'harvest-moon', name: 'Harvest Moon', base: 'blood', tags: ['dark', 'colour'], look: { ...win('frost', '#D98A3A', '#2a1d12', { gloss: 0.55 }), ...notch('frost', 'island', 18) }, dock: dock({ cornerRadius: 18, opacity: 64 }) },
  { id: 'side-orbit', name: 'Side Orbit', base: 'new', tags: ['dark', 'work'], look: { ...win('moonstone', '#4F7FC2', '#14181f'), ...notch('pill', 'top', 16, { tabsPlace: 'side' }) }, dock: dock({ position: 'right', cornerRadius: 18, opacity: 66 }) },
  { id: 'bare', name: 'Bare', base: 'new', tags: ['dark', 'calm'], look: { ...win('obsidian', '#B9C4D9', '', { gloss: 0.2, depth: 0.2 }), ...notch('minimal', 'top', 10) }, dock: dock({ autohide: true, search: 'hidden', trayCompact: true, hyperisland: false, magnify: 'off', iconShadow: false, cornerRadius: 14, opacity: 50 }) },
  { id: 'signal', name: 'Signal', base: 'blood', tags: ['dark', 'colour'], look: { ...win('obsidian', '#DB3036', '', { radius: 6 }), ...notch('pill', 'top', 10) }, dock: dock({ cornerRadius: 8, opaque: true, opacity: 100, adaptiveTone: false, magnify: 'highlight' }) },
  { id: 'greenhouse', name: 'Greenhouse', base: 'new', tags: ['light', 'colour'], look: { ...win('paper', '#4F9D69', '#e9ecdf'), ...notch('card', 'island', 18) }, dock: dock({ cornerRadius: 18, opacity: 74 }) },
  { id: 'below', name: 'Below', base: 'new', tags: ['glass', 'work'], look: { ...win('frost', '#3E8E9C'), ...notch('perch', 'bottom', 20) }, dock: dock({ cornerRadius: 20, opacity: 58, trayCompact: true }) },
  { id: 'familiar', name: 'Familiar', base: 'new', tags: ['light', 'work'], look: { ...win('crystal', '#4F7FC2', '', { clear: 0.1, radius: 8 }), ...notch('pill', 'top', 12) }, dock: dock({ backdropAlways: true, cornerRadius: 0, opacity: 78, search: 'field', hyperisland: false, magnify: 'highlight', maximizedBackdrop: 'merge_bar' }) },
];

/** What of a look belongs to the windows, and what to the notch: each can be taken without the other. */
export const WINDOW_KEYS = ['material', 'accent', 'stone', 'finish'] as const;
export const NOTCH_KEYS = DRESS_KEYS;
export const only = (l: Partial<Look>, keys: readonly (keyof Look)[]) => Object.fromEntries(keys.filter(k => l[k] !== undefined).map(k => [k, l[k]])) as Partial<Look>;
