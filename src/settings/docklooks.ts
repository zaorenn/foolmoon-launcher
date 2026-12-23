// The dock's ready looks (winshell.tsx). Each says everything a look decides, so nothing of the one tried before stays behind;
// what the user chose about behaviour (its panels, the screens it is on) is left alone.
export type DockLooksOf = {
  position: string; sizePct: number; autohide: boolean; autohideSlide: boolean; backdropAlways: boolean; maximizedBackdrop: string;
  cornerRadius: number; opaque: boolean; opacity: number; tint: string; adaptiveTone: boolean; magnify: string; hyperisland: boolean;
  labels: boolean; windowTitles: boolean; appsLeft: boolean; search: string; trayCompact: boolean; iconShadow: boolean; lively: boolean;
  runningDivider: boolean; sideTall: boolean; clockSeconds: boolean;
  leftCentre: boolean; rightCentre: boolean; gap: number; float: number; rim: number; iconStyle: string; runningMark: string; handle: boolean; startIcon?: string;
};
const BASE: DockLooksOf = {
  position: 'bottom', sizePct: 85, autohide: false, autohideSlide: false, backdropAlways: false, maximizedBackdrop: 'merge_bar',
  cornerRadius: 18, opaque: false, opacity: 60, tint: '', adaptiveTone: true, magnify: 'subtle', hyperisland: true,
  labels: false, windowTitles: false, appsLeft: false, search: 'icon', trayCompact: false, iconShadow: true, lively: false,
  runningDivider: false, sideTall: false, clockSeconds: false,
  leftCentre: false, rightCentre: false, gap: 48, float: 4, rim: 0, iconStyle: 'own', runningMark: 'dot', handle: false,
};
const of = (id: string, name: string, look: Partial<DockLooksOf>) => ({ id, name, look: { ...BASE, ...look } });
const bar = { backdropAlways: true, hyperisland: false };
/** Start, apps and tray stand together in the middle, each in a capsule of its own. */
const capsules = { leftCentre: true, rightCentre: true, sideTall: true, magnify: 'highlight', search: 'hidden', cornerRadius: 22, gap: 12, float: 12 };
export const DOCK_LOOKS = [
  of('foolmoon', 'FoolMoon', { ...capsules, startIcon: 'moon', tint: '#0b0a0c', opacity: 92, rim: 40, iconStyle: 'line', runningMark: 'bar', handle: true }),
  of('liquid', 'Liquid Capsules', { ...capsules, startIcon: 'moon', cornerRadius: 28, opacity: 30, rim: 60, runningMark: 'dot' }),
  of('liquid_bar', 'Liquid Shelf', { ...capsules, startIcon: 'moon', gap: 8, cornerRadius: 24, opacity: 45, rim: 30, iconStyle: 'mono', runningMark: 'bar', magnify: 'subtle' }),
  of('floating_glass', 'Floating Glass', { cornerRadius: 22, opacity: 58 }),
  of('center_dock', 'Center Dock', { cornerRadius: 20, opacity: 68, magnify: 'full', lively: true }),
  of('split_islands', 'Split Islands', { opacity: 70, runningDivider: true, search: 'field' }),
  of('translucent_bar', 'Translucent Bar', { ...bar, maximizedBackdrop: 'blur', cornerRadius: 0, opacity: 38, magnify: 'highlight' }),
  of('soft_pills', 'Soft Pills', { cornerRadius: 26, opacity: 78, lively: true }),
  of('classic_compact', 'Classic Compact', { ...bar, maximizedBackdrop: 'solid', cornerRadius: 8, opaque: true, opacity: 100, adaptiveTone: false, magnify: 'highlight', labels: true, windowTitles: true, appsLeft: true, search: 'field' }),
  of('auto_minimal', 'Auto Minimal', { cornerRadius: 16, opacity: 52, autohide: true, autohideSlide: true, search: 'hidden', trayCompact: true }),
  of('vertical_right', 'Vertical Right', { position: 'right', opacity: 66 }),
  of('lacquer', 'Red Lacquer', { tint: '#a81f2b', opaque: true, opacity: 100, cornerRadius: 14, magnify: 'full', lively: true }),
  of('midnight', 'Midnight', { tint: '#0f1a33', opacity: 82, cornerRadius: 24 }),
  of('moss', 'Moss', { tint: '#24402f', opacity: 74, cornerRadius: 20, search: 'field' }),
  of('plum', 'Plum', { tint: '#3b2045', opacity: 78, cornerRadius: 26, lively: true, magnify: 'full' }),
  of('teal', 'Deep Teal', { tint: '#0f4347', opacity: 66, cornerRadius: 16, runningDivider: true }),
  of('copper', 'Copper', { tint: '#7d4225', opaque: true, opacity: 100, cornerRadius: 12 }),
  of('chalk', 'Chalk', { tint: '#f1efec', opaque: true, opacity: 100, cornerRadius: 20 }),
  of('butter', 'Butter', { tint: '#f7e3a1', opaque: true, opacity: 100, cornerRadius: 24, lively: true }),
  of('rosewater', 'Rosewater', { tint: '#f0c9cf', opacity: 82, cornerRadius: 28 }),
  of('sky', 'Morning Sky', { tint: '#bcd9ee', opacity: 70, cornerRadius: 24, magnify: 'full' }),
  of('slate_bar', 'Slate Bar', { ...bar, maximizedBackdrop: 'solid', tint: '#22262d', opaque: true, opacity: 100, cornerRadius: 0, magnify: 'highlight', runningDivider: true, search: 'field' }),
  of('ink_bar', 'Ink Bar', { ...bar, maximizedBackdrop: 'solid', tint: '#050506', opaque: true, opacity: 100, cornerRadius: 0, magnify: 'off', appsLeft: true, search: 'hidden', clockSeconds: true }),
  of('task_bench', 'Task Bench', { ...bar, sizePct: 75, cornerRadius: 6, opacity: 80, labels: true, windowTitles: true, appsLeft: true, magnify: 'highlight', search: 'icon', clockSeconds: true }),
  of('showcase', 'Showcase', { sizePct: 125, cornerRadius: 28, opacity: 42, magnify: 'full', lively: true, search: 'hidden' }),
  of('crumb', 'Crumb', { sizePct: 60, cornerRadius: 14, opacity: 64, magnify: 'full', trayCompact: true }),
  of('tower', 'Tower', { position: 'right', sideTall: true, tint: '#16151d', opacity: 84, cornerRadius: 22, magnify: 'full', search: 'hidden' }),
];
export type DockLookId = (typeof DOCK_LOOKS)[number]['id'];
export const DOCK_LOOK_KEYS = Object.keys(BASE) as (keyof DockLooksOf)[];
/** The ready look the dock is wearing, if nothing of it was changed since. */
export const dockWearing = (d: Partial<Record<keyof DockLooksOf, unknown>>) => DOCK_LOOKS.find(p => DOCK_LOOK_KEYS.every(k => d[k] === undefined || d[k] === p.look[k]))?.id ?? '';
/** Whether light text belongs on a colour, as the dock itself decides it. */
export const lightText = (hex: string) => { const n = parseInt(hex.slice(1), 16); return 0.299 * (n >> 16 & 255) + 0.587 * (n >> 8 & 255) + 0.114 * (n & 255) < 150; };
/** The island's fill, the same in the big preview and the small ones. */
export function dockFill(d: { tint: string; opaque: boolean; opacity: number; adaptiveTone: boolean }): { background: string; color: string } {
  const a = d.opaque ? Math.max(0.2, d.opacity / 100) : Math.max(0.18, Math.min(0.95, d.opacity / 100));
  if (d.tint) return { background: `color-mix(in srgb,${d.tint} ${Math.round((d.opaque ? a : 0.18 + a * 0.74) * 100)}%,transparent)`, color: lightText(d.tint) ? '#f4f6fb' : '#1f1b1d' };
  if (d.opaque) return d.adaptiveTone ? { background: `rgb(235 229 221 / ${a})`, color: '#1f1b1d' } : { background: `rgb(24 26 34 / ${a})`, color: '#f4f6fb' };
  return { background: `rgb(${d.adaptiveTone ? '26 28 38' : '18 20 28'} / ${a.toFixed(2)})`, color: '#f4f6fb' };
}
export const TINTS = ['#0f1a33', '#24402f', '#3b2045', '#0f4347', '#7d4225', '#a81f2b', '#22262d', '#f1efec', '#f7e3a1', '#f0c9cf', '#bcd9ee'];
