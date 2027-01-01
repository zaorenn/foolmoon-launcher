import { Fragment, useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic, AppIcon } from '../ui/icons';
import { family, lang, on, type FamilyApp, type FamilyPage } from '../ui/bridge';
import { worn, type Look } from '../ui/look';
import { usePinned } from './pinned';
import { MENU_KEYS, MENU_STYLES, MenuStyles, START_SHAPE, StartStage } from './startlab';
import { T as ALL_T } from '../i18n/settings/winshell';
import { past } from './undo';
import { DOCK_LAYOUTS, DOCK_LOOKS, DOCK_LOOK_KEYS, TINTS, dockFill, dockWearing, inFull, isOneBar, panelFill, settled, withoutLogos, type DockGlass, type DockLooksOf } from './docklooks';
import { Lamp, Toybox, follow, mixed, sparks, useKept, type Shelf, type Toy } from './toybox';

const L = lang();
const T = ALL_T[L];

/** The dock's plain switches (src-tauri/src/winshell.rs `DOCK_SWITCHES`). */
const SWITCHES = {
  look: ['wearTheme', 'showDesktop', 'clockSeconds', 'clockLine', 'clockPlate', 'batteryLevel', 'appBadges', 'sideTall', 'handle', 'onePiece', 'thinWhenMaximized', 'minimizeFlight'],
  items: ['media', 'hidePlaces', 'hideDownloads', 'hideRecycleBin', 'pinsLeft', 'lockIcons', 'trayAllIcons', 'trayTwoRows'],
  use: ['hoverPreviews', 'scrollVolume', 'allMonitors', 'performance'],
  start: ['startBand', 'startNames', 'startPlates', 'startRecommended', 'startPhone', 'startAppOverview', 'startGrow', 'startMainOnly'],
  /** (set in the workshop, not in a row of their own) */
  menus: ['startHeadings', 'panelCards', 'panelEdge', 'sliderThick', 'mediaCover', 'calDense', 'calBar'],
  more: ['reserve', 'autohideWindows', 'thinOnHover', 'compactWhenThin', 'backdropHideMaximized', 'barAppTheme', 'gapMenu', 'appMenu', 'previewMiddleClose', 'showTaskManager', 'moontask', 'searchHypersearch', 'winSearch', 'switcherGlass', 'switcherHoverSelects', 'volumeMixer', 'volumePreviewSound', 'ownNotifications', 'languageHint'],
} as const;
type SwitchId = (typeof SWITCHES)[keyof typeof SWITCHES][number];
const SWITCH_IDS = Object.values(SWITCHES).flat() as SwitchId[];

export type DockSettings = {
  enabled: boolean;
  position: string;
  size: string;
  autohide: boolean;
  autohideSlide: boolean;
  backdropAlways: boolean;
  maximizedBackdrop: string;
  cornerRadius: number;
  opaque: boolean;
  opacity: number;
  adaptiveTone: boolean;
  magnify: string;
  hyperisland: boolean;
  labels: boolean;
  windowTitles: boolean;
  appsLeft: boolean;
  search: string;
  trayCompact: boolean;
  iconShadow: boolean;
  lively: boolean;
  runningDivider: boolean;
  ownStart: boolean;
  ownControlCentre: boolean;
  ownCalendar: boolean;
  activeStyle: string;
  configExists: boolean;
  sizePct: number;
  tint: string;
  leftCentre: boolean;
  rightCentre: boolean;
  gap: number;
  float: number;
  rim: number;
  startCols: number;
  startIcons: number;
  startHeight: number;
  startLayout: number;
  startPlaces: number;
  panelCorner: number;
  panelForm: number;
  trayCols: number;
  /** What stands behind an app's picture: 0 nothing, 1 soft, 2 round, 3 a slot. */
  iconPlate: number;
  iconStyle: string;
  runningMark: string;
  /** What Start wears: '' the four squares, 'moon', or a picture's path. */
  startIcon: string;
  statusHidden: string[];
  /** The side islands are as large as the middle one. */
  sideSame: boolean;
} & Record<SwitchId, boolean>;

/** What an older dock does not draw (src-tauri/src/winshell.rs `DOCK_NEWER`), as it looks there. */
const NEWER: Record<string, unknown> = {
  rightCentre: false, handle: false, onePiece: false, float: 4, rim: 0, iconStyle: 'own', runningMark: 'dot',
  wearTheme: false, media: false, startNames: true, startBand: false, startPlates: false, startCols: 6, startIcons: 100, startHeight: 100,
  startHeadings: true, startPhone: true, panelCards: false, panelEdge: false, sliderThick: false, mediaCover: false, calDense: false, calBar: false, clockLine: false, clockPlate: false,
  startLayout: 0, startPlaces: 0, panelCorner: 255, panelForm: 0, trayCols: 6, iconPlate: 0,
};
/** A look, or a change of one, as the dock on this PC will draw it. */
export const drawable = <P extends object>(p: P, lacks: readonly string[] = []): P =>
  (lacks.length ? { ...p, ...Object.fromEntries(Object.entries(NEWER).filter(([k]) => k in p && lacks.includes(k))), ...(lacks.includes('startMoon') && (p as { startIcon?: string }).startIcon === 'moon' ? { startIcon: '' } : {}) } : p);
/** The pieces of the box that would do nothing on an older dock. */
const NEWER_TOYS = /^(iconStyle|runningMark|plate)-|^(rim|handle|together|start-moon|clockLine|clockPlate)$/;

export const EDIT_KEYS = [
  'position', 'sizePct', 'tint', 'autohide', 'autohideSlide', 'backdropAlways', 'maximizedBackdrop',
  'cornerRadius', 'opaque', 'opacity', 'adaptiveTone', 'magnify', 'hyperisland',
  'labels', 'windowTitles', 'appsLeft', 'search', 'trayCompact', 'iconShadow', 'lively',
  'runningDivider', 'ownStart', 'ownControlCentre', 'ownCalendar',
  'leftCentre', 'rightCentre', 'gap', 'float', 'rim', 'startCols', 'startIcons', 'startHeight', 'startLayout', 'startPlaces', 'panelCorner', 'panelForm', 'trayCols', 'iconPlate', 'iconStyle', 'runningMark', 'startIcon', 'statusHidden', 'sideSame', ...SWITCH_IDS,
] as const;
/** Two values of a setting are the same (a list is compared by what is in it). */
export const same = (a: unknown, b: unknown) => (Array.isArray(a) && Array.isArray(b) ? a.length === b.length && a.every(x => b.includes(x)) : a === b);

/** The buttons of the right island that can be put away (src-tauri/src/winshell.rs `DOCK_STATUS`). */
const STATUS = ['network', 'volume', 'battery', 'language', 'security', 'eject'] as const;
const STATUS_ICON: Partial<Record<string, string>> = { network: 'wifi', volume: 'vol' };

export type WinShellStatus = {
  moonfilesInstalled: boolean;
  /** What of `NEWER` the MoonFiles on this PC does not draw. */
  dockLacks?: string[];
  /** What the dock's glass is made of here. */
  dockGlass?: DockGlass;
  moontaskInstalled: boolean;
  shellGuardAvailable: boolean;
  shellGuardEnabled: boolean;
  explorerIsShell: boolean;
  hasShellAppRuntime: boolean;
  taskMgrReplace: boolean;
  dock: DockSettings;
  tweaks: Record<string, boolean>;
};

/** The tweaks, by what they are about: the name Windows' side knows, and its words. */
const TWEAKS: [keyof typeof T, [string, keyof typeof T][]][] = [
  ['twTaskbar', [['cleanTaskbarBloat', 'cleanBar'], ['taskbarLeft', 'taskbarLeft'], ['clockSeconds', 'clockSeconds'], ['endTask', 'endTask'], ['disableBingSearch', 'noBing'], ['noAds', 'noAds'], ['noRecent', 'noRecent']]],
  ['twSpeed', [['fastAnimations', 'fastAnim'], ['fastMenus', 'fastMenus'], ['fastStartup', 'fastStartup'], ['noTransparency', 'noTransparency'], ['noShake', 'noShake'], ['noSnapBar', 'noSnapBar']]],
  ['twFiles', [['classicContextMenu', 'classicMenu'], ['showFileExtensions', 'showExt'], ['showHidden', 'showHidden'], ['openThisPc', 'openThisPc'], ['compactExplorer', 'compactExplorer']]],
];

type Props = {
  page: 'dock' | 'windows';
  quiet?: boolean;
  setQuiet?: (on: boolean) => void;
  look: Look;
  updLook: (patch: Partial<Look>) => void;
  flash: (text: string, bad?: boolean) => void;
};

/** Which of the side islands stand beside the middle one. */
const gathered = (d: { leftCentre: boolean; rightCentre: boolean }) => (d.leftCentre ? ' lc' : '') + (d.rightCentre ? ' rc' : '');
/** The thin light line around an island. */
const rimLine = (rim: number): React.CSSProperties => (rim ? { outline: `1px solid rgb(255 255 255 / ${(rim / 100 * 0.6).toFixed(2)})`, outlineOffset: -1 } : {});

/** A ready look in small, drawn from its own settings. */
export function DockPreview({ d, glass }: { d: (typeof DOCK_LOOKS)[number]['look']; glass?: DockGlass }) {
  const right = d.position === 'right', k = d.sizePct / 85, full = isOneBar(d);
  // (one bar has no corners: it goes from edge to edge)
  const fill = { ...dockFill(d, glass), borderRadius: full ? 0 : Math.min(12, d.cornerRadius * 0.42), ...rimLine(d.rim) };
  const group = (key: string, body: React.ReactNode) => <span key={key} className="dkp-isl" style={full ? undefined : fill}>{body}</span>;
  return (
    <span className="ws-prev" aria-hidden="true">
      <span
        className={'dkp' + (right ? ' right' : '') + (full ? ' full' : '') + (d.appsLeft ? ' left' : '') + (d.autohide ? ' tuck' : '') + (d.sideTall ? ' tall' : '') + gathered(d) + (d.iconStyle === 'line' ? ' lines' : '') + (d.handle ? ' handled' : '')}
        style={{ ...(full ? fill : { color: fill.color }), ['--wk' as string]: k, ['--gap' as string]: `${Math.max(2, d.gap / 5)}px`, marginBottom: right || full ? undefined : Math.max(0, (d.float - 4) / 3) }}
      >
        {group('a', <><i className="r" />{d.search === 'field' && !right ? <i className="f" /> : d.search === 'icon' ? <i className="r" /> : null}</>)}
        {group('b', [0, 1, 2, 3].map(i => <i key={i} className={d.magnify === 'full' && i === 1 ? 'up' : d.labels && !right ? 'l' : ''} />))}
        {group('c', <><i className="r" />{!d.trayCompact && <i className="r" />}</>)}
      </span>
    </span>
  );
}

const PREVIEW_ICONS = ['folder', 'globe', 'pen', 'term', 'pulse', 'down'] as const;

type Part = 'start' | 'apps' | 'tray';
type Pull = { part: Part; x: number; y: number; does: keyof typeof T.pulls | '' };

/**
 * The dock on a small desk, set by hand: carried to an edge, its islands pushed together or pulled apart, pushed
 * under the edge to hide, its grip and corner pulled, pieces thrown on it. The star sends what was made to the real one.
 */
export function LiveDockStage({ d, glass, old, set, dirty, apply }: { d: DockSettings; glass?: DockGlass; old?: boolean; set: (p: Partial<DockSettings>) => void; dirty: boolean; apply: () => void }) {
  const stage = useRef<HTMLDivElement>(null), air = useRef<HTMLDivElement>(null), surf = useRef<HTMLDivElement>(null);
  const [pull, setPull] = useState<Pull | null>(null);
  const [over, setOver] = useState(false);
  const [hint, setHint] = useState('');
  const [paints, setPaints] = useState<string[]>([]);
  const [star, setStar] = useState(0);
  usePinned(stage, air);
  const target = () => surf.current?.getBoundingClientRect();
  /** What letting go here would do. */
  const doing = (part: Part, dx: number, dy: number, ev: PointerEvent): Pull['does'] => {
    const b = air.current!.getBoundingClientRect(), right = d.position === 'right';
    if (!right && b.right - ev.clientX < 74 && dy < -34) return 'right';
    if (right && b.bottom - ev.clientY < 40 && dx < -60) return 'bottom';
    const inwards = right ? -dx : -dy; // away from its edge
    if (inwards < -20 && !d.autohide) return 'hide';
    if (inwards > 26 && d.autohide) return 'show';
    if (d.backdropAlways) return inwards > 40 ? 'split' : part === 'apps' && !right && dx < -60 && !d.appsLeft ? 'left' : part === 'apps' && !right && dx > 60 && d.appsLeft ? 'centre' : '';
    const along = right ? dy : dx;
    if (part !== 'apps') {
      const near = part === 'start' ? along : -along, beside = part === 'start' ? d.leftCentre : d.rightCentre;
      if (near > 40) return beside ? 'join' : part === 'start' ? 'startIn' : old ? '' : 'trayIn';
      if (near < -40 && beside) return part === 'start' ? 'startOut' : 'trayOut';
    }
    return part === 'apps' && !right && dx < -60 && !d.appsLeft ? 'left' : part === 'apps' && !right && dx > 60 && d.appsLeft ? 'centre' : '';
  };
  const DOES: Record<Exclude<Pull['does'], ''>, Partial<DockSettings>> = {
    right: { position: 'right' }, bottom: { position: 'bottom' }, hide: { autohide: true }, show: { autohide: false },
    split: { backdropAlways: false }, join: { backdropAlways: true }, left: { appsLeft: true }, centre: { appsLeft: false },
    startIn: { leftCentre: true }, trayIn: { rightCentre: true }, startOut: { leftCentre: false }, trayOut: { rightCentre: false },
  };
  const grab = (part: Part) => (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    e.preventDefault(); e.stopPropagation();
    follow(e, (dx, dy, ev) => setPull({ part, x: dx * 0.7, y: dy * 0.7, does: doing(part, dx, dy, ev) }), (dx, dy, ev) => {
      const does = Math.hypot(dx, dy) > 8 ? doing(part, dx, dy, ev) : '';
      setPull(null);
      if (!does) return;
      const b = air.current!.getBoundingClientRect();
      sparks(stage.current, ev.clientX - b.left, ev.clientY - b.top, ['#fff', 'var(--acc2)']);
      set(DOES[does]);
    });
  };
  const pulled = (part: Part): React.CSSProperties => (pull && (pull.part === part || d.backdropAlways) ? { transform: `translate(${pull.x}px,${pull.y}px)`, transition: 'none', zIndex: 3 } : {});
  const sized = (e: React.PointerEvent) => { e.preventDefault(); e.stopPropagation(); const v0 = d.sizePct; follow(e, (dx, dy) => { const v = Math.round(Math.min(150, Math.max(50, v0 + (d.position === 'right' ? -dx : -dy) * 0.7)) / 5) * 5; set({ sizePct: v }); setHint(`${v} %`); }, () => setHint('')); };
  const cornered = (e: React.PointerEvent) => { e.preventDefault(); e.stopPropagation(); const v0 = d.cornerRadius; follow(e, dx => { const v = Math.round(Math.min(32, Math.max(0, v0 + dx / 3))); set({ cornerRadius: v }); setHint(`${v} px`); }, () => setHint('')); };
  /** A number of the look pulled by hand: how far a pull of one pixel takes it. */
  const drawn = (k: 'gap' | 'float', min: number, max: number, by: (dx: number, dy: number) => number) => (e: React.PointerEvent) => {
    e.preventDefault(); e.stopPropagation();
    const v0 = d[k];
    follow(e, (dx, dy) => { const v = Math.round(Math.min(max, Math.max(min, v0 + by(dx, dy)))); set({ [k]: v }); setHint(T.px(v)); }, () => setHint(''));
  };
  const starred = (e: React.PointerEvent) => { e.preventDefault(); e.stopPropagation(); follow(e, (_dx, dy) => setStar(Math.min(64, Math.max(0, dy * 0.7))), (_dx, dy) => { setStar(0); if (dy * 0.7 > 34) { sparks(stage.current, air.current!.clientWidth / 2, 20, ['var(--acc2)', '#fff']); apply(); } }); };
  const grips = <><i className="ws-st-size" onPointerDown={sized} title={T.pullSize} /><i className="ws-st-corner" onPointerDown={cornered} title={T.pullCorner} /></>;
  const gapGrip = <i className="ws-st-gap" onPointerDown={drawn('gap', 8, 64, (dx, dy) => (d.position === 'right' ? -dy : -dx))} title={T.pullGap} />;
  const floatGrip = !old && <i className="ws-st-float" onPointerDown={drawn('float', 0, 32, (dx, dy) => (d.position === 'right' ? -dx : -dy) / 2)} title={T.pullFloat} />;

  const ic = (n: string) => <Ic n={n} size={15} sw={1.9} />;
  const toy = (id: string, name: string, on: boolean, face: React.ReactNode, p: Partial<DockSettings>, color?: string): Toy => ({ id, name, on, face, color, use: () => set(p) });
  const flip = (k: SwitchId | 'hyperisland' | 'labels' | 'windowTitles' | 'runningDivider' | 'trayCompact' | 'adaptiveTone' | 'iconShadow' | 'lively' | 'ownStart' | 'ownControlCentre' | 'ownCalendar' | 'autohideSlide', name: string, n: string) => toy(k, name, !!d[k], ic(n), { [k]: !d[k] });
  const sw = (k: SwitchId, n: string) => flip(k, T.sw[k][0], n);
  const one = <K extends 'maximizedBackdrop' | 'magnify' | 'search' | 'iconStyle' | 'runningMark'>(k: K, v: string, name: string, n: string) => toy(`${k}-${v}`, name, d[k] === v, ic(n), { [k]: v });
  const shelves: Shelf[] = [
    { id: 'paint', name: T.dockTint, icon: 'drop', paint: true, mix: (a, b) => { const c = mixed(a, b); setPaints(l => (l.includes(c) ? l : [c, ...l].slice(0, 12))); },
      toys: [...paints, ...TINTS].map(c => toy(c, c, d.tint === c, null, { tint: c }, c)) },
    { id: 'surface', name: T.dockSurface, icon: 'square', toys: [toy('glass', T.surfGlass, !d.opaque, ic('drop'), { opaque: false }), toy('opaque', T.surfOpaque, d.opaque, ic('square'), { opaque: true }), toy('clean', T.tintNone, !d.tint, ic('x'), { tint: '' }),
      flip('adaptiveTone', T.dockAdaptive, 'eye'), one('maximizedBackdrop', 'off', `${T.dockBand}: ${T.bandOff}`, 'hide'), one('maximizedBackdrop', 'merge_bar', T.bandGlass, 'dock'), one('maximizedBackdrop', 'blur', T.bandBlur, 'dock'), one('maximizedBackdrop', 'solid', T.bandSolid, 'dock')] },
    { id: 'motion', name: T.dockMagnify, icon: 'grow', toys: [one('magnify', 'off', T.magOff, 'x'), one('magnify', 'highlight', T.magHighlight, 'sun'), one('magnify', 'subtle', T.magSubtle, 'search'), one('magnify', 'full', T.magFull, 'grow'),
      flip('lively', T.dockLively, 'pulse'), flip('iconShadow', T.dockShadow, 'moon'), flip('hyperisland', T.dockHyper, 'sparkle'), sw('minimizeFlight', 'send'), sw('thinWhenMaximized', 'shrink'), flip('autohideSlide', T.slideHide, 'down')] },
    { id: 'capsules', name: T.capsules, icon: 'dock', toys: [toy('together', T.gather.both, d.leftCentre && d.rightCentre, ic('shrink'), { leftCentre: true, rightCentre: true, backdropAlways: false }), toy('spread', T.gather.spread, !d.leftCentre && !d.rightCentre, ic('grow'), { leftCentre: false, rightCentre: false, backdropAlways: false }),
      one('iconStyle', 'own', T.iconOwn, 'app'), one('iconStyle', 'line', T.iconLine, 'pen'), one('iconStyle', 'mono', T.iconMono, 'moon'), one('runningMark', 'dot', T.markDot, 'dot'), one('runningMark', 'bar', T.markBar, 'dock'), one('runningMark', 'none', T.markNone, 'hide'),
      ...T.plates.map((name, i) => toy(`plate-${i}`, `${T.plateTitle}: ${name}`, (d.iconPlate ?? 0) === i, ic(['x', 'app', 'dot', 'square'][i]), { iconPlate: i })),
      toy('rim', T.dockRim, d.rim > 0, ic('square'), { rim: d.rim ? 0 : 40 }), sw('handle', 'up')] },
    { id: 'items', name: T.itemsTitle, icon: 'app', toys: [one('search', 'field', `${T.dockSearch}: ${T.searchField}`, 'search'), one('search', 'icon', `${T.dockSearch}: ${T.searchIcon}`, 'search'), one('search', 'hidden', `${T.dockSearch}: ${T.searchHidden}`, 'hide'),
      flip('labels', T.dockLabels, 'type'), flip('windowTitles', T.dockTitles, 'list'), flip('runningDivider', T.dockDivider, 'pause'), sw('appBadges', 'dot'), sw('hidePlaces', 'folder'), sw('hideDownloads', 'down'), sw('hideRecycleBin', 'trash'), sw('pinsLeft', 'pin'), sw('lockIcons', 'lock')] },
    { id: 'tray', name: T.trayTitle, icon: 'timer', toys: [flip('trayCompact', T.dockTrayCompact, 'shrink'), sw('clockSeconds', 'timer'), sw('clockLine', 'list'), sw('clockPlate', 'square'), sw('batteryLevel', 'power'), sw('showDesktop', 'win'), sw('trayAllIcons', 'box'), sw('trayTwoRows', 'list'), sw('sideTall', 'up')] },
    { id: 'use', name: T.useTitle, icon: 'tune', toys: [toy('start-squares', `${T.startLogo}: ${T.startSquares}`, !d.startIcon, ic('win'), { startIcon: '' }), toy('start-moon', `${T.startLogo}: ${T.startMoon}`, d.startIcon === 'moon', ic('moon'), { startIcon: 'moon' }), sw('hoverPreviews', 'image'), sw('scrollVolume', 'vol'), sw('startGrow', 'grow'), sw('allMonitors', 'copy'), sw('performance', 'chip'), flip('ownStart', T.dockOwnStart, 'moon'), flip('ownControlCentre', T.dockOwnCc, 'tune'), flip('ownCalendar', T.dockOwnCal, 'timer')] },
    { id: 'luck', name: T.luck, icon: 'star', toys: [{ id: 'luck', name: T.luckAny, face: <b>?</b>, use: () => {
      const any = <V,>(l: readonly V[]) => l[Math.floor(Math.random() * l.length)];
      set({ ...any(DOCK_LOOKS).look, tint: any(['', ...TINTS, ...paints]), cornerRadius: Math.floor(Math.random() * 29), sizePct: any([65, 75, 85, 85, 100, 115]), magnify: any(['highlight', 'subtle', 'full']), position: d.position });
    } }] },
  ];

  const isRight = d.position === 'right';
  // hiding is shown when it is switched on, not each time the page opens
  const hid = useRef(d.autohide), turned = useRef(false);
  if (hid.current !== d.autohide) { hid.current = d.autohide; turned.current = true; }
  const isBar = isOneBar(d);
  const fill = dockFill(d, glass), pale = fill.color !== '#f4f6fb';
  const surfStyle: React.CSSProperties = { ...fill, ...rimLine(d.rim), borderRadius: isBar ? 0 : Math.max(0, Math.min(32, d.cornerRadius)) };
  const icSz = Math.round(18.8 * d.sizePct / 100);
  const showLabels = !isRight && (d.labels || d.windowTitles);
  const clock = new Date().toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: '2-digit', minute: '2-digit', ...(d.clockSeconds ? { second: '2-digit' } : {}) });
  const day = new Date().toLocaleDateString(L === 'tr' ? 'tr-TR' : 'en-GB');

  const appItems = PREVIEW_ICONS.slice(0, showLabels ? 4 : 6).map((ic, idx) => (
    <span
      key={ic}
      className={'ws-st-app' + (idx === 1 ? ' active' : '') + (showLabels ? ' labeled' : '')}
      title={T.previewApps[idx]}
    >
      <span className="ws-st-ic" style={{ width: icSz + 10, height: icSz + 10 }}>
        <Ic n={ic} size={icSz - 2} sw={1.9} />
      </span>
      {showLabels && <em className="ws-st-lbl">{d.windowTitles && idx === 1 ? `${T.previewApps[idx]} — Home` : T.previewApps[idx]}</em>}
      {idx === 1 && d.runningMark !== 'none' && <i className={'ws-st-dot' + (d.runningMark === 'bar' ? ' bar' : '')} />}
      {d.appBadges && idx === 2 && <i className="ws-st-badge">3</i>}
    </span>
  ));

  const bin = !d.hideRecycleBin && <><span className="ws-st-div" /><span className="ws-st-app"><span className="ws-st-ic" style={{ width: icSz + 10, height: icSz + 10 }}><Ic n="trash" size={icSz - 2} sw={1.9} /></span></span></>;

  // (Start is always there: the switch only says whose menu it opens)
  const startEl = (
    <span className="ws-st-btn go" title={T.dockOwnStart}>
      {!d.startIcon ? <span className="ws-st-four" aria-hidden="true"><i /><i /><i /><i /></span> : <Ic n={d.startIcon === 'moon' ? 'moon' : 'image'} size={icSz - 3} sw={2} />}
    </span>
  );

  const searchEl = d.search === 'field' && !isRight ? (
    <span className="ws-st-search">
      <Ic n="search" size={11} sw={2} />
      <span>{T.previewSearch}</span>
    </span>
  ) : d.search === 'icon' ? (
    <span className="ws-st-btn" title={T.dockSearch}>
      <Ic n="search" size={icSz - 4} sw={2} />
    </span>
  ) : null;

  const songEl = d.media && (
    <span className="ws-st-song" title={T.sw.media[0]}>
      <i /><span><b>{T.previewSong}</b>{!isRight && <small>{T.previewArtist}</small>}</span><Ic n="pause" size={11} sw={2.4} />
    </span>
  );

  const trayEl = (
    <span className={'ws-st-tray' + (d.trayCompact ? ' compact' : '')}>
      {d.ownControlCentre && <Ic n="tune" size={12} sw={2} />}
      {!d.trayCompact && STATUS.map(s => STATUS_ICON[s] && !(d.statusHidden ?? []).includes(s) && <Ic key={s} n={STATUS_ICON[s]} size={12} sw={2} />)}
      {d.batteryLevel && <span>84%</span>}
      {d.ownCalendar && <span className={'ws-st-clock' + (d.clockLine && !isRight ? ' line' : '') + (d.clockPlate ? ' plate' : '')}><b>{clock}</b>{!d.trayCompact && !isRight && <small>{day}</small>}</span>}
      {d.showDesktop && <i className="ws-st-desk" />}
    </span>
  );

  return (
    <div className="ws-play" ref={stage}>
    <div
      ref={air}
      className={[
        'ws-stage',
        pull ? 'held' : '',
        over ? 'over' : '',
        isRight ? 'pos-right' : 'pos-bottom',
        isBar ? 'mode-bar' : 'mode-island',
        d.appsLeft ? 'align-left' : 'align-center',
        `mag-${d.magnify || 'subtle'}`,
        d.autohide && turned.current ? 'slips' : '',
        d.hyperisland ? 'is-hyper' : '',
        d.iconShadow ? 'is-shadow' : '',
        d.lively && !d.performance ? 'is-lively' : '',
        isBar ? '' : gathered(d).trim(),
        d.sideTall ? 'tall' : '',
        d.iconPlate ? `ic-plate p${d.iconPlate}` : '',
        d.iconStyle === 'line' ? 'ic-line' : d.iconStyle === 'mono' ? 'ic-mono' : '',
        pale ? 'is-light' : '',
      ].filter(Boolean).join(' ')}
      data-testid="ws-live-stage"
    >
      <div className="ws-stage-desk">
        <div className="ws-stage-win" aria-hidden="true">
          <span className="ws-stage-dots"><i /><i /><i /></span>
        </div>
        <span className="ws-stage-hint">{pull ? (pull.does ? T.pulls[pull.does] : T.pullHelp) : hint || (d.autohide ? T.previewAutohide : T.pullHelp)}</span>
      </div>
      {pull && <i className={'ws-edge ' + (d.position === 'right' ? 'bottom' : 'right') + (pull.does === 'right' || pull.does === 'bottom' ? ' near' : '')} />}

      {isBar ? (
        <div className="ws-st-bar" ref={surf} style={{ ...surfStyle, ...pulled('apps') }}>
          {grips}
          <div className="ws-st-grp start" onPointerDown={grab('start')}>{startEl}{searchEl}{songEl}</div>
          <div className="ws-st-grp apps" onPointerDown={grab('apps')}>
            {appItems.slice(0, 2)}
            {d.runningDivider && <span className="ws-st-div" />}
            {appItems.slice(2)}{bin}
          </div>
          <div className="ws-st-grp tray" onPointerDown={grab('tray')}>{trayEl}</div>
        </div>
      ) : (
        <div className="ws-st-islands" ref={surf} style={{ ['--gap' as string]: `${Math.max(3, (d.gap ?? 48) * 0.62)}px`, ['--float' as string]: `${(d.float ?? 4) * 0.8}px` }}>
          <div className="ws-st-isl" style={{ ...surfStyle, ...pulled('start') }} onPointerDown={grab('start')}>{startEl}{searchEl}{songEl}</div>
          <div className="ws-st-isl apps" style={{ ...surfStyle, ...pulled('apps') }} onPointerDown={grab('apps')}>
            {grips}{(d.leftCentre || d.rightCentre) && gapGrip}{floatGrip}
            {d.handle && <i className="ws-st-handle" />}
            {appItems.slice(0, 2)}
            {d.runningDivider && <span className="ws-st-div" />}
            {appItems.slice(2)}{bin}
          </div>
          <div className="ws-st-isl" style={{ ...surfStyle, ...pulled('tray') }} onPointerDown={grab('tray')}>{trayEl}</div>
        </div>
      )}
      <Lamp ice value={(d.opacity - 20) / 80} set={v => set({ opacity: Math.round(20 + v * 80) })} stage={air} target={target} min={34} reach={d.position === 'right' ? 90 : 120} name={T.dockOpacity} words={T.pct(d.opacity)} />
      {dirty && <button type="button" className="ws-star" style={{ transform: `translate(-50%,${star}px)`, ['--sy' as string]: `${star}px`, transition: star ? 'none' : undefined }} onPointerDown={starred} onKeyDown={e => { if (e.key === 'Enter') apply(); }} title={T.starSend} aria-label={T.starSend}><i /><svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><path d="M12 1.5C13 8.6 15.4 11 22.5 12 15.4 13 13 15.4 12 22.5 11 15.4 8.6 13 1.5 12 8.6 11 11 8.6 12 1.5Z" fill="currentColor" /></svg><small>{star > 34 ? T.starLet : T.starSend}</small></button>}
    </div>
    <Toybox shelves={old ? shelves.map(s => ({ ...s, toys: s.toys.filter(t => !NEWER_TOYS.test(t.id)) })) : shelves} stage={stage} target={target} onOver={setOver} label={T.box} />
    </div>
  );
}

/** The page that shows the dock, if it is open, is told how things stand after a step was taken back. */
const shownAgain = (r: WinShellStatus) => { window.dispatchEvent(new CustomEvent('fm-winshell', { detail: r })); };

export function WinShellHub({ page, quiet, setQuiet, look: _look, updLook, flash }: Props) {
  const [ws, setWs] = useState<WinShellStatus | null>(null);
  const [draft, setDraft] = useState<DockSettings | null>(null);
  const [fp, setFp] = useState<FamilyPage | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmRemove, setConfirmRemove] = useState<string>('');
  const [err, setErr] = useState('');
  const mine = useKept<Partial<DockLooksOf>>('fm.myDock');
  const [keepLogos, setKeepLogos] = useState(() => localStorage.getItem('fm.dockKeepLogos') === '1');

  const syncWs = (next: WinShellStatus) => {
    setWs(next);
    setDraft(next.dock);
  };

  // the bar changed elsewhere (MoonFiles' own page): what is shown follows, except for what was changed here and not applied yet
  const shown = useRef<WinShellStatus | null>(null);
  shown.current = ws;
  const followed = () => {
    invoke<WinShellStatus>('winshell_status').then(next => {
      const was = shown.current?.dock;
      setWs(next);
      setDraft(prev => (prev && was ? { ...next.dock, ...Object.fromEntries(EDIT_KEYS.filter(k => !same(prev[k], was[k])).map(k => [k, prev[k]])) } as DockSettings : next.dock));
    }, () => {});
  };
  const refresh = (resetDraft = false) => {
    invoke<WinShellStatus>('winshell_status').then(next => {
      setWs(next);
      setDraft(prev => (prev && !resetDraft ? prev : next.dock));
    }, () => {});
    family.page().then(p => {
      setFp(p);
      // what there is to install is looked up when the page is opened, not only when it is asked for
      if (!asked.current && !p.checking) { asked.current = true; if (Date.now() - p.checked > 30 * 60_000) family.check().catch(() => {}); }
    }, () => {});
  };
  const asked = useRef(false);

  useEffect(() => {
    refresh(true);
    let stop: (() => void) | undefined;
    on('family', () => refresh(false)).then(u => { stop = u; }, () => {});
    const file = on('winshell-file', () => followed());
    return () => { stop?.(); file.then(f => f(), () => {}); };
  }, []);

  const dirty = useMemo(() => {
    if (!ws || !draft) return false;
    return EDIT_KEYS.some(k => !same(draft[k], ws.dock[k]));
  }, [ws, draft]);

  const runWs = async <R,>(fn: () => Promise<R>, okMsg?: string) => {
    setErr(''); setBusy(true);
    try {
      const r = await fn();
      if (r && typeof r === 'object' && 'dock' in (r as object)) syncWs(r as unknown as WinShellStatus);
      if (okMsg) flash(okMsg);
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  /** Changes the dock, and lets Ctrl+Z take it back. */
  const setDock = async (patch: Record<string, unknown>) => {
    const was = Object.fromEntries(Object.keys(patch).map(k => [k, ws?.dock[k as keyof DockSettings]]));
    const r = await invoke<WinShellStatus>('winshell_set_dock', { patch });
    if (ws) past.record('dock:' + Object.keys(patch).sort().join(), was, patch, v => invoke<WinShellStatus>('winshell_set_dock', { patch: v }).then(shownAgain));
    return r;
  };
  useEffect(() => {
    const f = (e: Event) => syncWs((e as CustomEvent<WinShellStatus>).detail);
    window.addEventListener('fm-winshell', f);
    return () => window.removeEventListener('fm-winshell', f);
  }, []);

  const patchDraft = (patch: Partial<DockSettings>) => {
    setDraft(prev => prev && { ...prev, ...settled(prev, drawable(patch, ws?.dockLacks)) });
  };

  const applyDraft = () => {
    if (!ws || !draft) return;
    const patch: Record<string, unknown> = {};
    for (const k of EDIT_KEYS) {
      if (!same(draft[k], ws.dock[k])) patch[k] = draft[k];
    }
    if (!Object.keys(patch).length) return;
    runWs(() => setDock(patch), T.appliedOk);
  };

  const discardDraft = () => {
    if (ws) setDraft(ws.dock);
  };

  const setDockEnabled = (enabled: boolean) =>
    runWs(() => setDock({ enabled }));

  const setTweak = (name: string, onVal: boolean) =>
    runWs(async () => {
      const r = await invoke<WinShellStatus>('winshell_set_tweak', { name, on: onVal });
      past.record('tweak:' + name, !onVal, onVal, v => invoke<WinShellStatus>('winshell_set_tweak', { name, on: v }).then(shownAgain));
      return r;
    });

  const applyPreset = async (preset: 'full_eco' | 'floating_glass') => {
    let done = false;
    await runWs(async () => {
      const r = await invoke<WinShellStatus>('winshell_apply_preset', { preset });
      done = true;
      return r;
    }, preset === 'floating_glass' ? T.presetGlassOk : T.presetEcoOk);
    // the notch goes with the bar: not when that could not be changed
    if (done && preset === 'floating_glass') {
      updLook({ notch: 'perch', place: 'island', tabsPlace: 'top' });
    }
    refresh(true);
  };

  const restoreDefaults = async () => {
    await runWs(() => invoke<WinShellStatus>('winshell_restore_windows'), T.presetRestoreOk);
    refresh(true);
  };

  const appAction = async (fn: () => Promise<unknown>) => {
    setErr(''); setBusy(true);
    try {
      await fn();
      refresh(false);
    } catch (ex) {
      setErr(String(ex));
    } finally {
      setBusy(false);
    }
  };

  const appStatus = (a: FamilyApp) => {
    if (a.running) {
      const mb = (a.memory / 1_048_576).toFixed(a.memory >= 100 * 1_048_576 ? 0 : 1);
      return a.newer ? T.running : `${T.running} · ${T.ramMb(mb)}`; // with three buttons in the row there is no room for more
    }
    if (a.installed) return `${T.installed}${a.version ? ` · v${a.version}` : ''}`;
    if (a.latest?.version) return `${T.notInstalled} · v${a.latest.version}`;
    return a.why === 'none' || a.why === 'hidden' ? T.noRelease : a.why === 'offline' ? T.offline : fp?.checking ? T.looking : T.notInstalled;
  };

  const toggleRow = (title: string, sub: string, onVal: boolean, disabled: boolean, onToggle: (v: boolean) => void) => (
    <div className="field ws-row">
      <div className="ft">
        <span className="fth"><b>{title}</b></span>
        {sub && <small>{sub}</small>}
      </div>
      <div className="fc">
        <button
          type="button"
          className={'sw' + (onVal ? ' on' : '')}
          role="switch"
          aria-checked={onVal}
          aria-label={title}
          disabled={disabled || busy}
          onClick={() => onToggle(!onVal)}
        />
      </div>
    </div>
  );

  const segRow = (title: string, options: [string, string][], current: string, onPick: (v: string) => void) => (
    <div className="field ws-row">
      <div className="ft"><span className="fth"><b>{title}</b></span></div>
      <div className="fc">
        <div className="seg">
          {options.map(([val, label]) => (
            <button key={val} type="button" className={current === val ? 'on' : ''} aria-pressed={current === val} disabled={busy} onClick={() => onPick(val)}>
              {label}
            </button>
          ))}
        </div>
      </div>
    </div>
  );

  const view = draft ?? ws?.dock ?? null;
  const lacks = ws?.dockLacks ?? [], old = lacks.includes('rim');
  const theme = worn(), glass = ws?.dockGlass && { ...ws.dockGlass, theme: theme.tokens.float };
  const ownLogo = !!view?.startIcon && view.startIcon !== 'moon';
  const files = fp?.apps.find(a => a.id === 'moonfiles');
  // on an older dock two looks may come out the same: only a look it draws in full is said to be worn
  const wearing = view ? dockWearing(view, keepLogos) : '';
  /** A look as it goes on here: without its pictures when the ones there are stay. */
  const goesOn = <P extends Partial<DockLooksOf>>(p: P) => (keepLogos ? withoutLogos(p) : p);
  const small = (p: DockLooksOf): DockLooksOf => drawable(keepLogos && view ? { ...p, iconStyle: view.iconStyle } : p, lacks);
  const switches = (ids: readonly SwitchId[]) => ids.filter(k => !lacks.includes(k)).map(k => <Fragment key={k}>{toggleRow(T.sw[k][0], T.sw[k][1], !!view?.[k], false, v => patchDraft({ [k]: v }))}</Fragment>);
  const slide = (title: string, min: number, max: number, step: number, value: number, words: string, set: (v: number) => void) => (
    <div className="field ws-row">
      <div className="ft"><span className="fth"><b>{title}</b></span></div>
      <div className="fc"><div className="range">
        <input type="range" aria-label={title} min={min} max={max} step={step} value={value} style={{ '--v': (value - min) / (max - min) } as React.CSSProperties} onChange={e => set(Number(e.target.value))} />
        <span>{words}</span>
      </div></div>
    </div>
  );

  return (
    <div className="ws-wrap">
      {page === 'dock' && ws && view && (
        <>
          <p className="lead">{T.lead}</p>
          {!ws.moonfilesInstalled && <p className="muted">{T.noDock}</p>}
          {lacks.length > 0 && (
            <div className="ws-old" role="status">
              <span>{old ? T.oldDock : T.olderStart}{files?.error ? <small className="ws-app-err">{files.error}</small> : null}</span>
              {files?.newer
                ? <button type="button" className="btn sm" disabled={busy} onClick={() => appAction(() => family.install('moonfiles'))}>{T.oldDockUpdate}</button>
                : <button type="button" className="btn ghost sm" disabled={busy || fp?.checking} onClick={() => appAction(() => family.check())}>{T.checkUpdates}</button>}
            </div>
          )}
          <div className="ws-card">
            {toggleRow(
              T.dockEnabled,
              T.dockEnabledSub,
              ws.dock.enabled,
              !ws.moonfilesInstalled && !ws.dock.enabled,
              v => setDockEnabled(v),
            )}
          </div>
          <LiveDockStage d={view} glass={glass} old={old} set={patchDraft} dirty={dirty} apply={applyDraft} />
          <div className="ws-card">
            <div className="ws-head"><div><h3>{T.layouts}</h3><p>{T.layoutsSub}</p></div></div>
            <div className="ws-styles">
              {DOCK_LAYOUTS.filter(([id]) => !old || (id !== 'tray' && id !== 'both')).map(([id, lay]) => {
                const on = Object.entries(lay).every(([k, v]) => (k === 'backdropAlways' ? isOneBar(view) : view[k as keyof DockSettings] ?? (k === 'position' ? 'bottom' : false)) === v);
                return (
                  <button key={id} type="button" className={'ws-lay' + (on ? ' on' : '')} aria-pressed={on} disabled={busy} onClick={() => patchDraft(lay)}>
                    <DockPreview d={small({ ...view, ...settled(view, lay) } as DockLooksOf)} glass={glass} />
                    <b>{T.layout[id]}</b>
                  </button>
                );
              })}
            </div>
          </div>
          <div className="ws-card">
            <div className="ws-head"><div><h3>{T.looks}</h3><p>{T.looksSub(DOCK_LOOKS.length)}</p></div></div>
            {toggleRow(T.keepLogos, T.keepLogosSub, keepLogos, false, v => { setKeepLogos(v); localStorage.setItem('fm.dockKeepLogos', v ? '1' : '0'); })}
            <div className="ws-styles">
              {mine.list.map(({ look, ...p }) => ({ ...p, look: inFull(look) })).map(p => (
                <span key={p.id} className="nl-mine">
                  <button type="button" className={'ws-stcard' + (Object.entries(goesOn(p.look)).every(([k, v]) => view[k as keyof DockSettings] === v) ? ' on' : '')} disabled={busy} onClick={() => patchDraft(goesOn(p.look))}>
                    <DockPreview d={small({ ...DOCK_LOOKS[0].look, ...p.look } as DockLooksOf)} glass={glass} />
                    <b>{p.name}</b>
                  </button>
                  <button type="button" className="nl-minex" title={T.dropMine} aria-label={`${T.dropMine}: ${p.name}`} onClick={() => mine.drop(p.id)}><Ic n="x" sw={2.4} size={10} /></button>
                </span>
              ))}
              {DOCK_LOOKS.map(p => (
                <button key={p.id} type="button" className={'ws-stcard' + (wearing === p.id ? ' on' : '')} aria-pressed={wearing === p.id} title={T.styles[p.id]?.desc} disabled={busy} onClick={() => patchDraft(goesOn(p.look))}>
                  <DockPreview d={small(p.look)} glass={glass} />
                  <b>{T.styles[p.id]?.name ?? p.name}</b>
                </button>
              ))}
            </div>
            <button type="button" className="btn ghost sm nl-undo" onClick={() => mine.add(T.mineName, Object.fromEntries(DOCK_LOOK_KEYS.map(k => [k, view[k]])) as Partial<DockLooksOf>)}><Ic n="plus" sw={2} size={12} />{T.keepMine}</button>
          </div>
          <div className="ws-card">
            <div className="ws-head"><h3>{T.fine}</h3></div>
            {segRow(T.dockPos, [['bottom', T.dockBottom], ['right', T.dockRight]], view.position === 'right' ? 'right' : 'bottom', v => patchDraft({ position: v }))}
            {segRow(T.dockStyle, [['island', T.dockIsland], ['bar', T.dockBar]], isOneBar(view) ? 'bar' : 'island', v => patchDraft({ backdropAlways: v === 'bar' }))}
            {slide(T.dockSize, 50, 150, 5, view.sizePct ?? 85, T.pct(view.sizePct ?? 85), v => patchDraft({ sizePct: v }))}
            {segRow(T.gatherTitle, [['spread', T.gather.spread], ['start', T.gather.start], ...(old ? [] : [['tray', T.gather.tray], ['both', T.gather.both]] as [string, string][])], view.leftCentre ? (view.rightCentre ? 'both' : 'start') : view.rightCentre ? 'tray' : 'spread', v => patchDraft({ leftCentre: v === 'both' || v === 'start', rightCentre: v === 'both' || v === 'tray' }))}
            {(view.leftCentre || view.rightCentre) && slide(T.dockGap, 8, 64, 1, view.gap, T.px(view.gap), v => patchDraft({ gap: v }))}
            {!old && !isOneBar(view) && slide(T.dockFloat, 0, 32, 1, view.float ?? 4, T.px(view.float ?? 4), v => patchDraft({ float: v }))}
            {!old && slide(T.dockRim, 0, 100, 5, view.rim ?? 0, T.pct(view.rim ?? 0), v => patchDraft({ rim: v }))}
            <div className="field ws-row">
              <div className="ft"><span className="fth"><b>{T.startLogo}</b></span>{ownLogo && <small>{view.startIcon.split(/[\\/]/).pop()}</small>}</div>
              <div className="fc"><div className="seg">
                <button type="button" className={!view.startIcon ? 'on' : ''} aria-pressed={!view.startIcon} disabled={busy} onClick={() => patchDraft({ startIcon: '' })}>{T.startSquares}</button>
                {!old && <button type="button" className={view.startIcon === 'moon' ? 'on' : ''} aria-pressed={view.startIcon === 'moon'} disabled={busy} onClick={() => patchDraft({ startIcon: 'moon' })}>{T.startMoon}</button>}
                <button type="button" className={ownLogo ? 'on' : ''} aria-pressed={ownLogo} disabled={busy} onClick={() => { invoke<string | null>('winshell_pick_start').then(p => { if (p) patchDraft({ startIcon: p }); }, () => {}); }}>{T.startOwn}</button>
              </div></div>
            </div>
            {!old && segRow(T.iconTitle, [['own', T.iconOwn], ['line', T.iconLine], ['mono', T.iconMono]], view.iconStyle || 'own', v => patchDraft({ iconStyle: v }))}
            {!old && segRow(T.plateTitle, T.plates.map((n, i) => [String(i), n] as [string, string]), String(view.iconPlate ?? 0), v => patchDraft({ iconPlate: +v }))}
            {!old && segRow(T.markTitle, [['dot', T.markDot], ['bar', T.markBar], ['none', T.markNone]], view.runningMark || 'dot', v => patchDraft({ runningMark: v }))}
            {segRow(T.dockSurface, [['glass', T.surfGlass], ['opaque', T.surfOpaque]], view.opaque ? 'opaque' : 'glass', v => patchDraft({ opaque: v === 'opaque' }))}
            <div className="field ws-row">
              <div className="ft"><span className="fth"><b>{T.dockTint}</b></span><small>{T.dockTintSub}</small></div>
              <div className="fc"><div className="swatches">
                <button type="button" aria-pressed={!view.tint} className={'swc theme nc' + (!view.tint ? ' on' : '')} title={T.tintNone} aria-label={T.tintNone} onClick={() => patchDraft({ tint: '' })} />
                {TINTS.map(c => <button key={c} type="button" title={c} aria-label={c} aria-pressed={view.tint === c} className={'swc' + (view.tint === c ? ' on' : '')} style={{ background: c }} onClick={() => patchDraft({ tint: c })} />)}
                <label className="swc pick" title={T.tintOwn}><input type="color" aria-label={T.tintOwn} value={view.tint || '#22262d'} onChange={e => patchDraft({ tint: e.target.value })} /></label>
              </div></div>
            </div>
            {slide(T.dockOpacity, 20, 100, 1, view.opacity, T.pct(view.opacity), v => patchDraft({ opacity: v }))}
            {slide(T.dockRadius, 0, 32, 1, view.cornerRadius, T.px(view.cornerRadius), v => patchDraft({ cornerRadius: v }))}
            {segRow(T.dockMagnify, [['off', T.magOff], ['highlight', T.magHighlight], ['subtle', T.magSubtle], ['full', T.magFull]], view.magnify || 'subtle', v => patchDraft({ magnify: v }))}
            {segRow(T.dockAlign, [['center', T.alignCenter], ['left', T.alignLeft]], view.appsLeft ? 'left' : 'center', v => patchDraft({ appsLeft: v === 'left' }))}
            {segRow(T.dockSearch, [['field', T.searchField], ['icon', T.searchIcon], ['hidden', T.searchHidden]], view.search || 'field', v => patchDraft({ search: v }))}
            {toggleRow(T.dockAutohide, '', view.autohide, false, v => patchDraft({ autohide: v }))}
            {toggleRow(T.slideHide, '', view.autohideSlide, false, v => patchDraft({ autohideSlide: v }))}
            {toggleRow(T.dockHyper, '', view.hyperisland, false, v => patchDraft({ hyperisland: v }))}
            {toggleRow(T.dockLabels, '', view.labels, false, v => patchDraft({ labels: v }))}
            {toggleRow(T.dockTitles, '', view.windowTitles, false, v => patchDraft({ windowTitles: v }))}
            {toggleRow(T.dockDivider, '', view.runningDivider, false, v => patchDraft({ runningDivider: v }))}
            {toggleRow(T.dockTrayCompact, '', view.trayCompact, false, v => patchDraft({ trayCompact: v }))}
            {toggleRow(T.dockAdaptive, '', view.adaptiveTone, !!view.tint, v => patchDraft({ adaptiveTone: v }))}
            {toggleRow(T.dockShadow, '', view.iconShadow, false, v => patchDraft({ iconShadow: v }))}
            {toggleRow(T.dockLively, T.dockLivelySub, view.lively, false, v => patchDraft({ lively: v }))}
            {segRow(T.dockBand, [['off', T.bandOff], ['merge_bar', T.bandGlass], ['blur', T.bandBlur], ['solid', T.bandSolid]], view.maximizedBackdrop, v => patchDraft({ maximizedBackdrop: v }))}
            {switches(SWITCHES.look)}
          </div>
          <div className="ws-card">
            <div className="ws-head"><h3>{T.itemsTitle}</h3></div>
            <div className="field ws-row">
              <div className="ft"><span className="fth"><b>{T.statusTitle}</b></span><small>{T.statusSub}</small></div>
              <div className="fc ws-chips">{STATUS.map(s => {
                const off = (view.statusHidden ?? []).includes(s);
                return <button key={s} type="button" className={'ws-chip' + (off ? '' : ' on')} aria-pressed={!off} onClick={() => patchDraft({ statusHidden: off ? view.statusHidden.filter(x => x !== s) : [...(view.statusHidden ?? []), s] })}>{T.status[s]}</button>;
              })}</div>
            </div>
            {switches(SWITCHES.items)}
          </div>
          <div className="ws-card">
            <div className="ws-head"><div><h3>{T.startTitle}</h3>{view.ownStart && !lacks.includes('startCols') && <p>{T.startSub}</p>}</div></div>
            {toggleRow(T.dockOwnStart, '', view.ownStart, false, v => patchDraft({ ownStart: v }))}
            {view.ownStart && !lacks.includes('startCols') && <>
              <StartStage d={{ ...START_SHAPE, ...view }} set={patchDraft} fill={panelFill(view, glass)} accent={theme.tokens.accent} bar={view.cornerRadius} />
              <div className="ws-head"><div><h3>{T.menuStyles}</h3><p>{T.menuStylesSub(MENU_STYLES.length)}</p></div></div>
              <MenuStyles d={{ ...START_SHAPE, ...view }} set={patchDraft} fill={panelFill(view, glass)} accent={theme.tokens.accent} bar={view.cornerRadius} />
              {slide(T.startCols, 4, 8, 1, view.startCols ?? 6, String(view.startCols ?? 6), v => patchDraft({ startCols: v }))}
              {slide(T.startIcons, 75, 150, 5, view.startIcons ?? 100, T.pct(view.startIcons ?? 100), v => patchDraft({ startIcons: v }))}
              {slide(T.startHeight, 60, 160, 5, view.startHeight ?? 100, T.pct(view.startHeight ?? 100), v => patchDraft({ startHeight: v }))}
            </>}
            {view.ownStart && switches(SWITCHES.start)}
          </div>
          <div className="ws-card">
            <div className="ws-head"><h3>{T.useTitle}</h3></div>
            {switches(SWITCHES.use)}
            <div className="ws-head"><div><h3>{T.moreTitle}</h3><p>{T.moreSub}</p></div></div>
            {switches(SWITCHES.more)}
          </div>
          <div className="ws-card">
            <div className="ws-head"><h3>{T.parts}</h3></div>
            {toggleRow(T.dockOwnCc, '', view.ownControlCentre, false, v => patchDraft({ ownControlCentre: v }))}
            {toggleRow(T.dockOwnCal, '', view.ownCalendar, false, v => patchDraft({ ownCalendar: v }))}
          </div>
          {/* it lies at the foot of the window, wherever on the page the change was made */}
          {dirty && (
            <div className="ws-applybar" role="region" aria-label={T.unsavedChanges}>
              <span><Ic n="sparkle" size={13} sw={2} />{T.unsavedChanges}</span>
              <div className="ws-apply-acts">
                <button type="button" className="btn ghost sm" disabled={busy} onClick={discardDraft}>{T.discardChanges}</button>
                <button type="button" className="btn sm" disabled={busy} onClick={applyDraft}>{T.applyChanges}</button>
              </div>
            </div>
          )}
        </>
      )}
      {page === 'windows' && (
        <>
      <div className="ws-card">
        <div className="ws-head">
          <div>
            <h3>{T.presetsTitle}</h3>
            <p>{T.presetsSub}</p>
          </div>
          {ws && (
            <span className={'ws-pill' + (ws.shellGuardEnabled ? ' ok' : '')}>
              <Ic n={ws.shellGuardEnabled ? 'check' : 'win'} size={12} sw={2.1} />
              {ws.shellGuardEnabled ? T.shellGuardCustom : T.shellGuardActive}
            </span>
          )}
        </div>
        <div className="ws-presets">
          <button type="button" className="btn sm" disabled={busy} onClick={() => applyPreset('full_eco')}>
            <Ic n="sparkle" size={13} sw={2} />{T.presetEco}
          </button>
          <button type="button" className="btn ghost sm" disabled={busy} onClick={() => applyPreset('floating_glass')}>
            <Ic n="palette" size={13} sw={2} />{T.presetGlass}
          </button>
          <button type="button" className="btn ghost sm" disabled={busy} onClick={restoreDefaults}>
            <Ic n="refresh" size={13} sw={2} />{T.presetRestore}
          </button>
        </div>
      </div>

      <div className="ws-card">
        <div className="ws-head">
          <div>
            <h3>{T.appsTitle}</h3>
            <p>{T.appsSub}</p>
          </div>
          <button type="button" className="btn ghost sm" disabled={busy || fp?.checking} onClick={() => appAction(() => family.check())}>
            <Ic n="refresh" size={13} sw={2} />{T.checkUpdates}
          </button>
        </div>
        <div className="ws-apps">
          {(fp?.apps ?? []).filter(a => !a.retired).map(a => (
            <div className="ws-app" key={a.id}>
              <AppIcon id={a.id} size={28} />
              <div className="ws-app-info">
                <b>{a.name}</b>
                <small>{appStatus(a)}</small>
                {a.error && <small className="ws-app-err">{a.error}</small>}
              </div>
              <div className="ws-app-acts">
                {a.installed && !a.running && (
                  <button type="button" className="btn ghost sm" disabled={busy} onClick={() => appAction(() => family.open(a.id))}>{T.open}</button>
                )}
                {a.installed && a.running && (
                  <button type="button" className="btn ghost sm" disabled={busy} onClick={() => appAction(() => family.close(a.id, false))}>{T.close}</button>
                )}
                {!a.installed && a.latest && (
                  <button type="button" className="btn sm" disabled={busy} onClick={() => appAction(() => family.install(a.id))}>{T.install}</button>
                )}
                {a.installed && a.newer && (
                  <button type="button" className="btn sm" disabled={busy} onClick={() => appAction(() => family.install(a.id))}>{T.update}</button>
                )}
                {a.installed && (
                  <button
                    type="button"
                    className={'btn ghost sm' + (confirmRemove === a.id ? ' danger' : ' ico')}
                    title={T.remove}
                    aria-label={confirmRemove === a.id ? T.removeConfirm : T.remove}
                    disabled={busy}
                    onClick={() => {
                      if (confirmRemove !== a.id) { setConfirmRemove(a.id); return; }
                      setConfirmRemove('');
                      appAction(() => family.remove(a.id));
                    }}
                  >
                    {confirmRemove === a.id ? T.removeConfirm : <Ic n="trash" size={13} sw={1.9} />}
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      </div>

          {ws && view && (
        <>
          <div className="ws-card">
            <div className="ws-head">
              <div>
                <h3>{T.shellTitle}</h3>
                <p>{T.shellSub}</p>
              </div>
            </div>
            {toggleRow(
              T.shellGuard,
              ws.shellGuardAvailable ? T.shellGuardSub : T.shellGuardMissing,
              ws.shellGuardEnabled,
              !ws.shellGuardAvailable && !ws.shellGuardEnabled,
              v => runWs(() => invoke<WinShellStatus>('winshell_set_shell_guard', { on: v })),
            )}
            {toggleRow(
              T.taskReplace,
              T.taskReplaceSub,
              ws.taskMgrReplace,
              !ws.moontaskInstalled && !ws.taskMgrReplace,
              v => runWs(async () => {
                await family.taskKey(v);
                return invoke<WinShellStatus>('winshell_status');
              }),
            )}
            {setQuiet && toggleRow(T.quiet, T.quietSub, !!quiet, false, setQuiet)}
          </div>
          <div className="ws-card">
            <div className="ws-head">
              <div>
                <h3>{T.tweaksTitle}</h3>
                <p>{T.tweaksSub}</p>
              </div>
            </div>
            {TWEAKS.map(([grp, rows]) => (
              <section key={grp} className="ws-tw">
                <h4>{T[grp] as string}</h4>
                {rows.map(([id, k]) => <Fragment key={id}>{toggleRow(T[k] as string, T[(k + 'Sub') as keyof typeof T] as string, !!ws.tweaks[id], false, v => setTweak(id, v))}</Fragment>)}
              </section>
            ))}
          </div>
        </>
      )}
        </>
      )}

      {err && <p className="err" role="alert">{err}</p>}
    </div>
  );
}
