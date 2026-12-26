// MoonFiles' Start menu and the panels of its tray on a small desk, set by hand: Start's side pulled for more apps in a row, its top for
// its height, a tile's corner for the pictures' size, a panel's corner for how round they all are; every part of a panel is pressed to
// change it. What is drawn here is worked out as the real ones are (moonfiles crates/rf-win/src/dock/startpage.rs `Shape` and
// panelstyle.rs). Settings ▸ Taskbar and the setup both use it. The ready styles are MENU_STYLES.
import { useMemo, useState } from 'react';
import { lang } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/settings/startlab';
import { follow } from './toybox';
import './startlab.css';

export type MenuShape = {
  startCols: number; startIcons: number; startHeight: number; startNames: boolean; startBand: boolean; startPlates: boolean; startRecommended: boolean;
  /** 0 pins, 1 list left, 2 list right, 3 only the list, 4 every app as a tile. */
  startLayout: number;
  /** 0 none, 1 small buttons, 2 a column. */
  startPlaces: number;
  startHeadings: boolean;
  /** 255: as the bar has them. */
  panelCorner: number;
  /** 0 soft, 1 square, 2 round. */
  panelForm: number;
  panelCards: boolean; panelEdge: boolean; sliderThick: boolean; mediaCover: boolean; calDense: boolean; calBar: boolean;
  trayCols: number;
};
export type StartShape = MenuShape;
export const START_SHAPE: MenuShape = {
  startCols: 6, startIcons: 100, startHeight: 100, startNames: true, startBand: true, startPlates: false, startRecommended: true, startLayout: 0, startPlaces: 0, startHeadings: true,
  panelCorner: 255, panelForm: 0, panelCards: false, panelEdge: false, sliderThick: false, mediaCover: false, calDense: false, calBar: false, trayCols: 6,
};

const style = (id: string, name: string, p: Partial<MenuShape>) => ({ id, name, look: { ...START_SHAPE, ...p } as MenuShape });
/** Ready menus: how they are laid out and cut, never their colour (that is the theme's and the bar's). */
export const MENU_STYLES = [
  style('moon', 'FoolMoon', {}),
  style('bento', 'Bento', { panelCards: true, startPlaces: 2, panelCorner: 24, mediaCover: true, sliderThick: true }),
  style('side_list', 'Side List', { startLayout: 1, startBand: false }),
  style('quiet', 'Quiet', { startBand: false, startRecommended: false, startHeadings: false, startCols: 5 }),
  style('index', 'Index', { startLayout: 3, startBand: false, calDense: true }),
  style('pocket', 'Pocket', { startLayout: 3, startPlaces: 1, panelForm: 2, panelCorner: 28, mediaCover: true, sliderThick: true }),
  style('drawer', 'Drawer', { startLayout: 4, startCols: 7, startBand: false, startHeadings: false, panelForm: 2, panelCorner: 28, sliderThick: true }),
  style('launch_pad', 'Launch Pad', { startLayout: 4, startIcons: 135, startHeight: 145, startBand: false, startHeadings: false, panelCorner: 28, mediaCover: true }),
  style('old_hand', 'Old Hand', { startLayout: 1, startPlaces: 2, startBand: false, startRecommended: false, panelForm: 1, panelCorner: 0, startCols: 4 }),
  style('full_wall', 'Full Wall', { startLayout: 2, startHeight: 160, startBand: false, panelCorner: 0, panelForm: 1, calBar: true }),
  style('cards', 'Cards', { panelCards: true, panelCorner: 22, startPlates: false, calBar: true }),
  style('patchwork', 'Patchwork', { startPlates: true, panelForm: 1, panelCorner: 0, startIcons: 115, startLayout: 1, startCols: 5, startBand: false, mediaCover: true }),
  style('red_line', 'Red Line', { panelEdge: true, panelCorner: 12, startBand: false, calBar: true }),
  style('blueprint', 'Blueprint', { panelEdge: true, panelForm: 1, panelCorner: 0, startHeadings: false, startRecommended: false, startBand: false, calDense: true, trayCols: 4 }),
  style('pills', 'Pills', { panelForm: 2, panelCorner: 28, startPlates: true, sliderThick: true }),
  style('icons_only', 'Icons Only', { startNames: false, startHeadings: false, startRecommended: false, startBand: false, startCols: 8, startHeight: 75, calDense: true }),
  style('big_hand', 'Big Hand', { startIcons: 150, startCols: 5, startHeight: 125, startRecommended: false, sliderThick: true, trayCols: 4 }),
  style('small_talk', 'Small Talk', { startIcons: 75, startCols: 6, startHeight: 75, startBand: false, calDense: true, trayCols: 8 }),
  style('desk_drawer', 'Desk Drawer', { startPlaces: 2, startBand: false, panelCorner: 14 }),
  style('reader', 'Reader', { startLayout: 2, panelCards: true, startBand: false, panelCorner: 18, startCols: 4 }),
  style('night_shift', 'Night Shift', { startRecommended: false, panelCards: true, panelEdge: true, panelCorner: 24, mediaCover: true }),
  style('postcard', 'Postcard', { startLayout: 3, startHeight: 90, panelCorner: 20, panelCards: true, mediaCover: true }),
  style('rack', 'Rack', { startPlates: true, startNames: false, panelForm: 1, panelCorner: 6, startCols: 7, startBand: false, trayCols: 3, sliderThick: true }),
  style('album', 'Album', { startLayout: 4, startCols: 5, startIcons: 150, startPlates: true, panelCards: false, panelCorner: 24, mediaCover: true, startHeight: 110 }),
];
export const MENU_KEYS = Object.keys(START_SHAPE) as (keyof MenuShape)[];
/** The ready style the menus wear, if nothing of it was changed since. */
export const menuWearing = (d: Partial<MenuShape>) => MENU_STYLES.find(s => MENU_KEYS.every(k => (d[k] ?? START_SHAPE[k]) === s.look[k]))?.id ?? '';

const SIDE = 28, TILE = 94, ICON = 36, BAND = 124, HEAD = 60, REC = 52, FOOT = 56, LIST = 232, PLACES = 176, PART = 28;
/** The panel's measures in its own px, as the real one has them. */
export function startSize(s: MenuShape) {
  const icon = Math.round(ICON * s.startIcons / 100), tile = icon + (s.startNames ? TILE - ICON : 28);
  const cell = (642 - 2 * SIDE) / 6 + icon - ICON - (s.startNames ? 0 : 18);
  const main = s.startLayout === 3 ? 380 - 2 * SIDE : s.startCols * cell;
  const w = 2 * SIDE + main + (s.startLayout === 1 || s.startLayout === 2 ? LIST + PART : 0) + (s.startPlaces === 2 ? PLACES + PART : 0);
  return { icon, tile, cell, main, w, h: Math.round(720 * s.startHeight / 100) + (s.startBand ? BAND : 0) };
}
/** The rounding of what stands in a panel, `soft` as it comes and `h` tall. */
const round = (form: number, soft: number, h: number) => (form === 1 ? Math.min(3, soft / 4) : form === 2 ? h / 2 : soft);
/** ...of a round button `side` wide. */
const button = (form: number, side: number) => (form === 1 ? 5 : side / 2);
export const panelCorner = (s: MenuShape, bar: number) => (s.panelCorner === 255 ? Math.min(18, Math.max(8, bar)) : s.panelCorner);

/** The grainy field of the greeting: the accent out of black, with a fine grain, made once for a colour. */
export function grainField(accent: string, w = 320, h = 60) {
  const c = document.createElement('canvas');
  c.width = w; c.height = h;
  const g = c.getContext('2d');
  if (!g) return '';
  const n = parseInt(accent.slice(1), 16) || 0xdb3036, rgb = [n >> 16 & 255, n >> 8 & 255, n & 255], d = g.createImageData(w, h);
  const step = (a: number, b: number, v: number) => { const t = Math.min(1, Math.max(0, (v - a) / (b - a))); return t * t * (3 - 2 * t); };
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const u = x / w, v = y / h, wave = 0.1 * Math.sin(v * 4.2 + u * 5) + 0.05 * Math.sin(u * 11 - v * 3);
    let t = (1 - step(0.02, 0.92, Math.hypot((u - 0.94) * 1.2, (v - 0.98) * 0.79) + wave)) * step(0.16, 0.62, u);
    t = Math.min(1, Math.max(0, t + (Math.random() - 0.5) * 0.4 * t * (1.25 - t)));
    const i = (y * w + x) * 4, k = t < 0.74 ? step(0, 0.74, t) : 1, white = Math.max(0, t - 0.74) * 1.2;
    let p = rgb.map(q => 7 + (q - 7) * k * (0.35 + 0.65 * k)).map(q => q + (255 - q) * white);
    const l = 0.3 * p[0] + 0.59 * p[1] + 0.11 * p[2];
    if (l > 132) p = p.map(q => q * 132 / l);
    d.data.set([p[0], p[1], p[2], 255], i);
  }
  g.putImageData(d, 0, 0);
  return c.toDataURL();
}

type Fill = { background: string; color: string };
/** A ready style in small: plain shapes, worked out from the same measures. */
export function MenuPreview({ d, fill, accent, bar = 18 }: { d: MenuShape; fill: Fill; accent: string; bar?: number }) {
  const m = startSize(d), f = d.panelForm, r = panelCorner(d, bar), ink = fill.color, out: React.ReactNode[] = [];
  const H = 1160, k = 104 / H, y0 = H - m.h - 10, x0 = 10;
  let n = 0;
  const box = (x: number, y: number, w: number, h: number, rx: number, o: number, c = ink) => { if (w > 0 && h > 0) out.push(<rect key={n++} x={x} y={y} width={w} height={h} rx={Math.min(rx, w / 2, h / 2)} fill={c} opacity={o} />); };
  const card = (x: number, y: number, w: number, h: number) => d.panelCards && box(x - 10, y - 8, w + 20, h + 16, round(f, 14, 40), 0.1);
  const rows = (x: number, y: number, w: number, to: number, dots: boolean) => { for (let i = 0; y + i * 44 + 40 < to; i++) { box(x + 6, y + i * 44 + 6, 28, 28, button(f, 28) * (dots ? 1 : 0.5), dots ? 0.34 : 0.7, dots ? ink : accent); box(x + 48, y + i * 44 + 15, w * (0.34 + (i * 37 % 30) / 100), 10, 5, 0.5); } };
  box(x0, y0, m.w, m.h, r, 1, fill.background);
  box(x0 + SIDE, y0 + 16, 28, 28, 14, 0.7); box(x0 + m.w - SIDE - 64, y0 + 20, 20, 20, 10, 0.4); box(x0 + m.w - SIDE - 24, y0 + 20, 20, 20, 10, 0.4);
  if (d.startPlaces === 1) for (let i = 0; i < 4; i++) box(x0 + m.w - SIDE - 104 - i * 40, y0 + 20, 20, 20, 10, 0.4);
  let y = y0 + HEAD + 24;
  const end = y0 + m.h - FOOT - 14;
  if (d.startBand) { box(x0 + SIDE, y, m.w - 2 * SIDE, BAND - 20, 16, 0.9, accent); y += BAND; }
  let x = x0 + SIDE;
  if (d.startLayout === 1) { card(x, y, LIST, end - y); rows(x, y, LIST, end, false); x += LIST + PART; }
  if (d.startLayout === 3) { card(x, y, m.main, end - y); rows(x, y, m.main, end, false); }
  else {
    const all = d.startLayout === 4, recs = d.startRecommended && !all, max = Math.max(1, Math.floor((end - y - (recs ? 150 : 0)) / m.tile)), lines = all ? max : Math.min(max, 3);
    card(x, y, m.main, lines * m.tile);
    for (let i = 0; i < lines * d.startCols; i++) {
      const cx = x + (i % d.startCols) * m.cell, cy = y + Math.floor(i / d.startCols) * m.tile;
      if (d.startPlates) box(cx + 5, cy + 5, m.cell - 10, m.tile - 10, round(f, 12, 56), 0.12);
      box(cx + (m.cell - m.icon) / 2, cy + 14, m.icon, m.icon, m.icon * 0.28, 0.85, i % 3 ? ink : accent);
      if (d.startNames) box(cx + m.cell * 0.24, cy + m.icon + 26, m.cell * 0.52, 9, 4, 0.4);
    }
    if (recs) { const ry = y + lines * m.tile + 30; card(x, ry, m.main, end - ry); for (let i = 0; ry + 40 + Math.floor(i / 2) * 52 < end && i < 6; i++) { const rx = x + (i % 2) * m.main / 2, at = ry + Math.floor(i / 2) * 52; box(rx + 8, at + 8, 28, 32, 6, 0.3); box(rx + 50, at + 18, m.main * 0.26, 10, 5, 0.42); } }
    x += m.main + PART;
  }
  if (d.startLayout === 2) { card(x, y, LIST, end - y); rows(x, y, LIST, end, false); x += LIST + PART; }
  if (d.startPlaces === 2) { if (d.startLayout === 3) x += m.main + PART; card(x, y, PLACES, 6 * 44); rows(x, y, PLACES, Math.min(end, y + 270), true); }
  box(x0 + 60, y0 + m.h - 45, m.w - 80, 34, 17, 0.12); box(x0 + 18, y0 + m.h - 42, 28, 28, 6, 0.8);
  // one panel of the tray beside it, in the same cut
  const px = x0 + m.w + 26, pw = 360, ph = d.mediaCover ? 520 : 420, py = H - ph - 10;
  box(px, py, pw, ph, r, 1, fill.background);
  for (let i = 0; i < 4; i++) { box(px + 14 + (i % 2) * 170, py + 14 + Math.floor(i / 2) * 76, 160, 66, round(f, 14, 66), 0.13); box(px + 24 + (i % 2) * 170, py + 27 + Math.floor(i / 2) * 76, 40, 40, button(f, 40), i % 3 ? 0.3 : 0.95, i % 3 ? ink : accent); }
  const mh = d.mediaCover ? 200 : 90;
  box(px + 14, py + 166, pw - 28, mh, round(f, 14, 48), d.mediaCover ? 0.85 : 0.13, d.mediaCover ? accent : ink);
  if (!d.mediaCover) box(px + 26, py + 182, 58, 58, 10, 0.9, accent);
  for (let i = 0; i < 2; i++) { const sy = py + 166 + mh + 26 + i * 56, sh = d.sliderThick ? 30 : 7; box(px + 26, sy + 15 - sh / 2, pw - 52, sh, round(f, 10, sh), 0.2); box(px + 26, sy + 15 - sh / 2, (pw - 52) * (i ? 0.42 : 0.68), sh, round(f, 10, sh), 1, accent); }
  const W = px + pw + 10 - x0;
  return (
    <svg className="sl-mini" viewBox={`0 0 ${W + x0} ${H}`} height={H * k} width={(W + x0) * k} aria-hidden="true">
      {out}
      {d.panelEdge && [[x0, y0, m.w, m.h], [px, py, pw, ph]].map((e, i) => <rect key={'e' + i} x={e[0] + 3} y={e[1] + 3} width={e[2] - 6} height={e[3] - 6} rx={Math.max(0, r - 3)} fill="none" stroke={accent} strokeWidth="6" />)}
    </svg>
  );
}

const NAMES = ['folder', 'globe', 'pen', 'term', 'pulse', 'image', 'play', 'send', 'timer', 'box', 'down', 'tune'];
const FOLDERS = ['doc', 'down', 'image', 'note', 'cam', 'desk'];

export function StartStage({ d, set, fill, accent, height = 340, bar = 18 }: {
  d: MenuShape;
  set: (p: Partial<MenuShape>) => void;
  /** The panel's own colour and that of the words on it. */
  fill: Fill;
  accent: string;
  /** How tall the drawing may be (px). */
  height?: number;
  /** The bar's own corner: the panels' unless they have one of their own. */
  bar?: number;
}) {
  const T = i18n.T[lang()];
  const [says, setSays] = useState('');
  const m = startSize(d), k = height / 1180, r = panelCorner(d, bar), f = d.panelForm;
  const band = useMemo(() => grainField(accent), [accent]);
  const now = new Date(), hour = now.getHours(), L = lang() === 'tr' ? 'tr-TR' : 'en-US';
  const hello = hour >= 5 && hour < 12 ? T.morning : hour >= 12 && hour < 18 ? T.day : hour >= 18 && hour < 23 ? T.evening : T.night;
  type Num = 'startCols' | 'startIcons' | 'startHeight' | 'panelCorner' | 'trayCols';
  const value = (key: Num) => (key === 'panelCorner' ? r : d[key]);
  const hold = (e: React.PointerEvent, key: Num, min: number, max: number, step: number, per: (dx: number, dy: number) => number, words: (v: number) => string) => {
    e.preventDefault(); e.stopPropagation();
    const v0 = value(key);
    follow(e, (dx, dy) => { const v = Math.min(max, Math.max(min, Math.round((v0 + per(dx, dy)) / step) * step)); set({ [key]: v }); setSays(words(v)); }, () => setSays(''));
  };
  /** The same by the arrow keys. */
  const keys = (key: Num, min: number, max: number, step: number) => (e: React.KeyboardEvent) => {
    const by = e.key === 'ArrowRight' || e.key === 'ArrowUp' ? step : e.key === 'ArrowLeft' || e.key === 'ArrowDown' ? -step : 0;
    if (by) { e.preventDefault(); set({ [key]: Math.min(max, Math.max(min, value(key) + by)) }); }
  };
  const grip = (key: Num, cls: string, name: string, min: number, max: number, step: number, per: (dx: number, dy: number) => number, words: (v: number) => string) => (
    <i className={'sl-grip ' + cls} role="slider" tabIndex={0} aria-label={name} aria-valuemin={min} aria-valuemax={max} aria-valuenow={value(key)} aria-valuetext={words(value(key))} title={name}
      onPointerDown={e => hold(e, key, min, max, step, per, words)} onKeyDown={keys(key, min, max, step)} />
  );
  type Flag = { [K in keyof MenuShape]: MenuShape[K] extends boolean ? K : never }[keyof MenuShape];
  const flip = (key: Flag, name: string) => (
    <button key={key} type="button" className={'sl-flip' + (d[key] ? ' on' : '')} aria-pressed={d[key]} onClick={() => set({ [key]: !d[key] })}>{name}</button>
  );
  const pick = (key: 'startLayout' | 'startPlaces' | 'panelForm', name: string, of: readonly string[]) => (
    <div className="sl-pick" role="group" aria-label={name}><b>{name}</b>{of.map((w, i) => <button key={w} type="button" className={'sl-flip' + (d[key] === i ? ' on' : '')} aria-pressed={d[key] === i} onClick={() => set({ [key]: i })}>{w}</button>)}</div>
  );
  /** A part of a panel that is pressed to change it. */
  const part = (key: Flag, name: string, body: React.ReactNode, cls = '', st?: React.CSSProperties) => (
    <span className={'sl-part ' + cls} style={st} title={name} data-part={key} onClick={() => { set({ [key]: !d[key] }); setSays(name); }}>{body}</span>
  );
  const card = d.panelCards ? ' carded' : '';
  const all = d.startLayout === 4, only = d.startLayout === 3, beside = d.startLayout === 1 || d.startLayout === 2;
  const room = m.h - HEAD - FOOT - 24 - (d.startBand ? BAND : 0), title = d.startHeadings ? 28 : 0, recs = d.startRecommended && !all && !only;
  const rows = Math.max(1, Math.min(all ? 99 : recs ? Math.max(2, Math.floor((room - 200) / m.tile)) : 5, Math.floor((room - title - (recs ? title + 24 + REC : 0)) / m.tile)));
  const recRows = recs ? Math.max(0, Math.min(3, Math.floor((room - title * 2 - 30 - rows * m.tile) / REC))) : 0;
  const list = Math.max(1, Math.floor((room - title - 16) / 40));
  const css = { ['--rt' as string]: `${round(f, 8, 52)}px`, ['--rr' as string]: `${round(f, 8, 40)}px`, ['--rc' as string]: `${round(f, 12, 40)}px`, ['--rk' as string]: `${round(f, 12, 64)}px`, ['--rb' as string]: `${button(f, 40)}px`, ['--rd' as string]: `${button(f, 32)}px`, ['--rs' as string]: `${round(f, 9, 24)}px` };
  const appList = <div className={'sl-list' + card} style={{ width: only ? m.main : LIST }}>{d.startHeadings && <h6>{T.all}</h6>}{Array.from({ length: list }, (_, i) => <span key={i}><i><Ic n={NAMES[i % NAMES.length]} size={14} sw={2} /></i><em>{T.apps[(i * 5) % T.apps.length]}</em></span>)}</div>;
  const surface: React.CSSProperties = { background: fill.background, color: fill.color, borderRadius: r, ...css };
  const dow = Array.from({ length: 7 }, (_, i) => new Date(2024, 0, 1 + i).toLocaleDateString(L, { weekday: 'narrow' }));
  const first = (new Date(now.getFullYear(), now.getMonth(), 1).getDay() + 6) % 7, last = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate();
  const edge = d.panelEdge && <i className="sl-edge" style={{ borderRadius: r }} />;
  const small = (w: number, h: number, name: string, body: React.ReactNode) => (
    <div className="sl-side" style={{ width: w * k, height: h * k }} data-panel={name}><div className={'sl-in ' + name} style={{ ...surface, width: w, height: h, transform: `scale(${k})` }}>{body}{edge}</div></div>
  );
  const cell = d.calDense ? 28 : 36, ccH = 24 + 138 + (d.mediaCover ? 204 : 88) + 2 * 72 + 40, calH = 32 + 28 + 36 + 24 + 6 * cell + (d.calDense ? 52 : 108);
  const trayN = 8, trayRows = Math.ceil(trayN / d.trayCols), trayW = Math.min(trayN, d.trayCols) * 44 + 16, trayH = trayRows * 44 + 16;
  return (
    <div className="sl">
      <div className="sl-desk" style={{ height }}>
        <div className="sl-panel" style={{ width: m.w * k, height: m.h * k, color: fill.color }}>
          <div className="sl-in" style={{ ...surface, width: m.w, height: m.h, transform: `scale(${k})` }} aria-hidden="true">
            <header><i className="sl-face" /><b />{d.startPlaces === 1 && FOLDERS.slice(0, only ? 3 : 6).map(n => <Ic key={n} n={n} size={20} />)}{!d.startHeadings && d.startLayout === 0 && <Ic n="app" size={20} />}<Ic n="tune" size={20} /><Ic n="power" size={20} /></header>
            {d.startBand && part('startBand', T.band, <>
              <span><b>{hello}</b>{!only && <small>{now.toLocaleDateString(L, { day: 'numeric', month: 'long', weekday: 'long' })}</small>}</span>
              <strong>{now.toLocaleTimeString(L, { hour: '2-digit', minute: '2-digit' })}</strong>
            </>, 'sl-band', { backgroundImage: `url(${band})` })}
            <div className="sl-body">
              {d.startLayout === 1 && appList}
              {only ? appList : <div className="sl-main" style={{ width: m.main }}>
                <div className={'sl-sec' + card}>
                  {d.startHeadings && <h6>{all ? T.all : T.pinned}</h6>}
                  {part('startPlates', T.plates, Array.from({ length: rows * d.startCols }, (_, i) => (
                    <span key={i} className={d.startPlates ? 'plate' : ''}>
                      <i style={{ width: m.icon, height: m.icon }}><Ic n={NAMES[i % NAMES.length]} size={m.icon * 0.55} sw={1.8} /></i>
                      {d.startNames && <em>{T.apps[i % T.apps.length]}</em>}
                    </span>
                  )), 'sl-grid', { gridTemplateColumns: `repeat(${d.startCols},${m.cell}px)`, gridAutoRows: m.tile })}
                </div>
                {recRows > 0 && <div className={'sl-sec' + card}>{d.startHeadings && <h6>{T.recent}</h6>}{part('startRecommended', T.recs, Array.from({ length: recRows * 2 }, (_, i) => <span key={i}><i /><b /><small /></span>), 'sl-recs')}</div>}
              </div>}
              {d.startLayout === 2 && appList}
              {d.startPlaces === 2 && <div className={'sl-list places' + card} style={{ width: PLACES }}>{d.startHeadings && <h6>{T.folders}</h6>}{FOLDERS.map((n, i) => <span key={n}><Ic n={n} size={19} /><em>{T.places[i]}</em></span>)}</div>}
            </div>
            <footer><Ic n="win" size={24} /><span><Ic n="search" size={16} />{T.search}</span></footer>
            {edge}
          </div>
          {!only && grip('startCols', 'side', T.cols, 4, 8, 1, dx => dx / (m.cell * k), v => T.colsSay(v))}
          {grip('startHeight', 'top', T.height, 60, 160, 5, (_, dy) => -dy / (7.2 * k), v => `${v}%`)}
          {!only && grip('startIcons', 'pic', T.icons, 75, 150, 5, (dx, dy) => (dx + dy) * 0.6, v => `${v}%`)}
          {grip('panelCorner', 'cor', T.corner, 0, 28, 1, (dx, dy) => (dx + dy) / 4, v => `${v} px`)}
        </div>
        <div className="sl-sides">
          {small(360, 80 + 3 * 74, 'nt', <><h5>{T.notes}</h5>{T.noteOf.map(([a, b], i) => <span key={i} className="sl-note"><b>{a}</b><small>{b}</small></span>)}</>)}
          {small(340, calH, 'cal', <>
            <h5>{now.toLocaleDateString(L, { month: 'long', year: 'numeric' })}</h5>
            <div className={'sl-cal' + card} style={{ gridAutoRows: cell }}>
              {part('calBar', T.calBar, dow.map((w, i) => <em key={i}>{w}</em>), 'sl-dow' + (d.calBar ? ' on' : ''))}
              {part('calDense', T.calDense, Array.from({ length: 42 }, (_, i) => { const n = i - first + 1, t = n === now.getDate(); return <em key={i} className={t ? 'today' : ''} style={t ? { width: cell - 3, height: cell - 3 } : undefined}>{n > 0 && n <= last ? n : ''}</em>; }), 'sl-days', { gridAutoRows: cell })}
            </div>
            <strong className="sl-time">{now.toLocaleTimeString(L, { hour: '2-digit', minute: '2-digit', second: '2-digit' })}</strong>
          </>)}
          {small(360, ccH, 'cc', <>
            <div className="sl-tiles">{['wifi', 'drop', 'moon', 'power'].map((n, i) => <span key={n} className={i < 2 ? 'on' : ''}><i><Ic n={n} size={18} /></i><b /></span>)}</div>
            {part('mediaCover', T.cover, <>{d.mediaCover ? <i className="big" style={{ backgroundImage: `url(${band})` }} /> : <i style={{ backgroundImage: `url(${band})` }} />}<span><b>{T.song}</b><small>{T.artist}</small></span><Ic n="pause" size={20} sw={2.2} /></>, 'sl-media' + (d.mediaCover ? ' cover' : ''))}
            {['vol', 'sun'].map((n, i) => part('sliderThick', T.thick, <><Ic n={n} size={20} /><i className={d.sliderThick ? 'thick' : ''}><b style={{ width: i ? '46%' : '72%' }} /></i></>, 'sl-slide')).map((e, i) => <div key={i}>{e}</div>)}
          </>)}
          <div className="sl-side" style={{ width: trayW * k, height: trayH * k }} data-panel="tray">
            <div className="sl-in tray" style={{ ...surface, width: trayW, height: trayH, transform: `scale(${k})`, gridTemplateColumns: `repeat(${Math.min(trayN, d.trayCols)},44px)` }}>{NAMES.slice(0, trayN).map(n => <i key={n} className={d.panelCards ? 'plate' : ''}><Ic n={n} size={20} /></i>)}{edge}</div>
            {grip('trayCols', 'side', T.tray, 3, 8, 1, dx => dx / (44 * k), v => T.traySay(v))}
          </div>
        </div>
        <span className="sl-hint" aria-live="polite">{says || T.hint}</span>
      </div>
      {pick('startLayout', T.layout, T.layouts)}
      {pick('startPlaces', T.folders, T.placesOf)}
      {pick('panelForm', T.form, T.forms)}
      <div className="sl-flips">{flip('startBand', T.band)}{flip('startNames', T.names)}{flip('startPlates', T.plates)}{!all && !only && flip('startRecommended', T.recs)}{flip('startHeadings', T.headings)}
        {flip('panelCards', T.cards)}{flip('panelEdge', T.edge)}{flip('sliderThick', T.thick)}{flip('mediaCover', T.cover)}{flip('calDense', T.calDense)}{flip('calBar', T.calBar)}</div>
    </div>
  );
}

/** The ready styles side by side. */
export function MenuStyles({ d, set, fill, accent, bar }: { d: MenuShape; set: (p: Partial<MenuShape>) => void; fill: Fill; accent: string; bar?: number }) {
  const on = menuWearing(d);
  return (
    <div className="sl-styles">
      {MENU_STYLES.map(s => (
        <button key={s.id} type="button" className={'sl-style' + (on === s.id ? ' on' : '')} aria-pressed={on === s.id} onClick={() => set(s.look)}>
          <MenuPreview d={s.look} fill={fill} accent={accent} bar={bar} /><span>{s.name}</span>
        </button>
      ))}
    </div>
  );
}
