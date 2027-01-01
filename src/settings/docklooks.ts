// The dock's ready looks (winshell.tsx). Each says everything a look decides, so nothing of the one tried before stays behind;
// what the user chose about behaviour (its panels, the screens it is on) is left alone.
export type DockLooksOf = {
  position: string; sizePct: number; autohide: boolean; autohideSlide: boolean; backdropAlways: boolean; maximizedBackdrop: string;
  cornerRadius: number; opaque: boolean; opacity: number; tint: string; adaptiveTone: boolean; magnify: string; hyperisland: boolean;
  labels: boolean; windowTitles: boolean; appsLeft: boolean; search: string; trayCompact: boolean; iconShadow: boolean; lively: boolean;
  runningDivider: boolean; sideTall: boolean; clockSeconds: boolean;
  leftCentre: boolean; rightCentre: boolean; gap: number; float: number; rim: number; iconStyle: string; runningMark: string; handle: boolean; startIcon?: string;
  iconPlate: number; clockLine: boolean; clockPlate: boolean;
} & Overrides;
/** Settings that would draw over a look: with any of them otherwise, the dock is not as its look is shown. */
type Overrides = { wearTheme: boolean; performance: boolean; barAppTheme: boolean; backdropHideMaximized: boolean; thinWhenMaximized: boolean; sideSame: boolean; reserve?: boolean };
/** The dock in full: its glass and motion on, its own colours, the sides as large as the middle, and islands that stay islands over a maximised window. */
const IN_FULL: Overrides = { wearTheme: false, performance: false, barAppTheme: false, backdropHideMaximized: false, thinWhenMaximized: false, sideSame: true };
const BASE: DockLooksOf = {
  position: 'bottom', sizePct: 85, autohide: false, autohideSlide: false, backdropAlways: false, maximizedBackdrop: 'off',
  cornerRadius: 18, opaque: false, opacity: 60, tint: '', adaptiveTone: true, magnify: 'subtle', hyperisland: true,
  labels: false, windowTitles: false, appsLeft: false, search: 'icon', trayCompact: false, iconShadow: true, lively: false,
  runningDivider: false, sideTall: false, clockSeconds: false,
  leftCentre: false, rightCentre: false, gap: 48, float: 4, rim: 0, iconStyle: 'own', runningMark: 'dot', handle: false, iconPlate: 0, clockLine: false, clockPlate: false, ...IN_FULL,
};
const of = (id: string, name: string, look: Partial<DockLooksOf>) => ({ id, name, look: { ...BASE, ...look } });
/** One bar from edge to edge. MoonFiles draws it only in room that is kept for it. */
const ONE_BAR = { backdropAlways: true, maximizedBackdrop: 'merge_bar', thinWhenMaximized: true, reserve: true };
const bar = { ...ONE_BAR, hyperisland: false };
/** Start, apps and tray stand together in the middle, each in a capsule of its own. */
const capsules = { leftCentre: true, rightCentre: true, sideTall: true, magnify: 'highlight', search: 'hidden', cornerRadius: 22, gap: 12, float: 12 };
export const DOCK_LOOKS = [
  of('foolmoon', 'FoolMoon', { ...capsules, startIcon: 'moon', tint: '#0b0a0c', opacity: 92, rim: 40, iconStyle: 'line', runningMark: 'bar', handle: true }),
  of('theme', 'In Your Theme', { ...capsules, startIcon: 'moon', wearTheme: true, opacity: 88, rim: 30, iconStyle: 'line', runningMark: 'bar', handle: true }),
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
  of('coins', 'Coins', { ...capsules, iconPlate: 2, clockPlate: true, cornerRadius: 26, opacity: 70, search: 'icon' }),
  of('type_case', 'Type Case', { iconPlate: 3, cornerRadius: 6, float: 8, opacity: 84, runningMark: 'bar', clockLine: true, tint: '#1b1a1e' }),
  of('keycaps', 'Keycaps', { iconPlate: 1, cornerRadius: 18, gap: 20, leftCentre: true, rightCentre: true, opacity: 62, sizePct: 100, magnify: 'highlight' }),
  of('status_line', 'Status Line', { ...bar, maximizedBackdrop: 'solid', sizePct: 60, cornerRadius: 0, opaque: true, opacity: 100, tint: '#0b0a0c', iconStyle: 'mono', runningMark: 'none', clockLine: true, clockPlate: true, search: 'hidden', magnify: 'off' }),
  of('tower', 'Tower', { position: 'right', sideTall: true, tint: '#16151d', opacity: 84, cornerRadius: 22, magnify: 'full', search: 'hidden' }),
];
/** Where its parts stand, whatever it looks like: laid over the look that is worn. */
const SPREAD = { position: 'bottom', backdropAlways: false, leftCentre: false, rightCentre: false };
export const DOCK_LAYOUTS = [
  ['spread', SPREAD], ['both', { ...SPREAD, leftCentre: true, rightCentre: true }], ['start', { ...SPREAD, leftCentre: true }], ['tray', { ...SPREAD, rightCentre: true }],
  ['bar', { ...SPREAD, backdropAlways: true }], ['right', { ...SPREAD, position: 'right' }],
] as const;
export type DockLookId = (typeof DOCK_LOOKS)[number]['id'];
export const DOCK_LOOK_KEYS = Object.keys(BASE) as (keyof DockLooksOf)[];
/** What a look says of the pictures: the user may keep the ones there are. */
export const LOGO_KEYS = ['startIcon', 'iconStyle'] as const;
export const withoutLogos = <P extends object>(p: P): P => Object.fromEntries(Object.entries(p).filter(([k]) => !(LOGO_KEYS as readonly string[]).includes(k))) as P;
/** The ready look the dock is wearing, if nothing of it was changed since. */
export const dockWearing = (d: Partial<Record<keyof DockLooksOf, unknown>>, keepLogos = false) => DOCK_LOOKS.find(p => DOCK_LOOK_KEYS.every(k => d[k] === undefined || (keepLogos && k === 'iconStyle') || d[k] === p.look[k]))?.id ?? '';
type Barred = { backdropAlways?: boolean; maximizedBackdrop?: string; reserve?: boolean; backdropHideMaximized?: boolean };
/** Whether the dock is one bar over an empty desktop, as MoonFiles decides it (`band_backdrop::wanted`). */
export const isOneBar = (d: Barred) => !!d.backdropAlways && d.maximizedBackdrop !== 'off' && d.reserve !== false && !d.backdropHideMaximized;
/** A change with what it needs to be seen: chosen as a bar it is one, and what makes a bar impossible ends it. */
export function settled<P extends Barred>(was: Barred, patch: P): P {
  if (patch.backdropAlways) return { ...patch, maximizedBackdrop: (patch.maximizedBackdrop ?? was.maximizedBackdrop) === 'off' ? 'merge_bar' : patch.maximizedBackdrop ?? was.maximizedBackdrop, reserve: true, backdropHideMaximized: false };
  return was.backdropAlways && patch.backdropAlways === undefined && !isOneBar({ ...was, ...patch }) ? { ...patch, backdropAlways: false } : patch;
}
/** A look from elsewhere (the market, a friend), which only says how the dock looks: with what it needs to be drawn so. */
export const inFull = <P extends Barred>(p: P) => ({ ...IN_FULL, ...(p.backdropAlways ? ONE_BAR : { maximizedBackdrop: 'off' }), ...p, ...(p.backdropAlways && p.maximizedBackdrop === 'off' ? { maximizedBackdrop: 'merge_bar' } : {}) });
export const OVERRIDE_KEYS = [...Object.keys(IN_FULL), 'maximizedBackdrop', 'reserve'] as const;
/** Whether light text belongs on a colour, as the dock itself decides it. */
export const lightText = (hex: string) => { const n = parseInt(hex.slice(1), 16); return 0.299 * (n >> 16 & 255) + 0.587 * (n >> 8 & 255) + 0.114 * (n & 255) < 150; };
/** What the glass is made of on this PC (src-tauri/src/winshell.rs `Glass`): its tone, and the stone of FoolMoon's own glass while MoonFiles wears it. */
export type DockGlass = { dark: boolean; stone: string; /** The theme's own ground, for a dock that wears it (`wearTheme`). */ theme?: string };
type Filled = { tint: string; opaque: boolean; opacity: number } & Barred & { performance?: boolean; barAppTheme?: boolean; wearTheme?: boolean };
const rgb = (hex: string) => { const n = parseInt(hex.slice(1), 16); return [n >> 16 & 255, n >> 8 & 255, n & 255]; };
/** The island's fill, the same in the big preview and the small ones, worked out as MoonFiles does (crates/rf-glass engine.rs, dock/look.rs):
 *  what is behind is dimmed to `lum` and the colour laid over it. */
export function dockFill(d: Filled, glass: DockGlass = { dark: true, stone: '' }): { background: string; color: string } {
  const t = Math.min(1, Math.max(0, d.opacity / 100)), oneBar = isOneBar(d), own = d.tint && !(oneBar && d.barAppTheme) ? d.tint : (d.wearTheme && glass.theme) || '';
  const dark = own ? lightText(own) : glass.dark, color = dark ? '#f4f6fb' : '#1f1b1d';
  if (oneBar && d.maximizedBackdrop === 'solid') return { background: own || (dark ? '#101116' : '#f0f1f5'), color };
  if (d.opaque || d.performance) return { background: `rgb(${rgb(own || (dark ? '#1c1c1e' : '#f5f5f7')).join(' ')} / ${t})`, color };
  let c = rgb(own || glass.stone || (dark ? '#141418' : '#ffffff')), a: number, lum = 1;
  if (own) a = 0.18 + t * 0.74;
  else if (glass.stone) a = 0.4 + t * 0.6;
  else a = dark ? (t <= 0.5 ? t * 0.2 : 0.1 + (t - 0.5) * 0.9) : t <= 0.5 ? t * 1.4 : 0.7 + (t - 0.5) * 0.44;
  if (!glass.stone && dark) lum = t <= 0.5 ? 1 - t * 0.4 : 0.8 - (t - 0.5) * 0.5;
  const all = 1 - lum * (1 - a);
  c = c.map(v => Math.round(all ? v * a / all : v));
  return { background: `rgb(${c.join(' ')} / ${all.toFixed(2)})`, color };
}
/** The panels that open from the dock (Start, the tray's, the notifications): the dock's colour, else the theme's while it has the glass's tone, else grey, as MoonFiles' `panel_ground`. */
export function panelFill(d: { tint: string }, glass: DockGlass = { dark: true, stone: '' }): { background: string; color: string } {
  const own = d.tint || (glass.theme && lightText(glass.theme) === glass.dark ? glass.theme : '') || (glass.dark ? '#1c1c1e' : '#f5f5f7');
  return { background: own, color: lightText(own) ? '#f4f6fb' : '#1f1b1d' };
}
export const TINTS = ['#0f1a33', '#24402f', '#3b2045', '#0f4347', '#7d4225', '#a81f2b', '#22262d', '#f1efec', '#f7e3a1', '#f0c9cf', '#bcd9ee'];
