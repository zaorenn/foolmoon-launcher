// The steps of the setup in which something is made: the Windows key is pressed, the taskbar and the notch are built with the
// workshops of Settings. Loaded after the first step, so their words are in the language that was picked there.
import { useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { AnimatePresence, motion } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { api, family, on, uiLog } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { Logo } from '../ui/logo';
import { DOCK_LOOKS, dockWearing, panelFill, settled } from '../settings/docklooks';
import { DockPreview, EDIT_KEYS, LiveDockStage, drawable, same, type DockSettings, type WinShellStatus } from '../settings/winshell';
import { MENU_KEYS, MENU_STYLES, MenuPreview, MenuStyles, START_SHAPE, StartStage, menuWearing } from '../settings/startlab';
import { NotchLab } from '../settings/notchlab';
import { isGlass, worn, type Look } from '../ui/look';
import { T as WS } from '../i18n/settings/winshell';
import type { TEXT } from '../i18n/onboarding/main';
import { Rise, Switch, Tries, type L2, type Say } from './parts';
export { Tricks } from './tricks';

type Words = (typeof TEXT)['tr'];
type Common = { T: Words; L: L2; say: Say };

/* ---- the Windows key ---- */

/** `press`: the key of the picture goes down and up. What was tried stays ticked while the setup is open. */
export function WinStep({ T, say, on: used, set, press, tried, done }: Common & { on: boolean; set: (v: boolean) => void; press: (down: boolean) => void; tried: { tap: boolean; hold: boolean }; done: (k: 'tap' | 'hold') => void }) {
  const [shown, setShown] = useState<'' | 'tap' | 'hold'>('');
  const [typed, setTyped] = useState('');
  const act = useRef((_: string) => {});
  act.current = what => {
    if (what === 'down') { press(true); return; }
    press(false);
    if (what !== 'tap' && what !== 'hold') return;
    setShown(what); setTyped('');
    done(what); say(what === 'tap' ? T.saidTap : T.saidHold, what === 'tap' ? 'search' : 'win');
  };
  useEffect(() => {
    // the real key is only the setup's while this window is in front
    const lesson = () => api.winkeyLesson(document.hasFocus()).catch(() => {});
    lesson();
    window.addEventListener('focus', lesson); window.addEventListener('blur', lesson);
    const off = on<string>('win-lesson', what => act.current(what));
    return () => { window.removeEventListener('focus', lesson); window.removeEventListener('blur', lesson); api.winkeyLesson(false).catch(() => {}); off.then(f => f()); };
  }, []);
  useEffect(() => {
    if (shown !== 'tap') return;
    let n = 0;
    const id = setInterval(() => { n++; setTyped(T.find.slice(0, n)); if (n >= T.find.length) clearInterval(id); }, 170);
    return () => clearInterval(id);
  }, [shown, tried]);
  // the same key on the screen
  const held = useRef<{ id: number; long: boolean } | null>(null);
  const down = () => { if (held.current) return; act.current('down'); held.current = { long: false, id: window.setTimeout(() => { if (held.current) held.current.long = true; act.current('hold'); }, 380) }; };
  const up = (count: boolean) => { const h = held.current; if (!h) return; held.current = null; clearTimeout(h.id); if (!h.long) act.current(count ? 'tap' : 'up'); };
  // (over the picture, not in the page that scrolls)
  const host = document.querySelector('.ob');
  const x = worn(), fill = { background: x.tokens.canvas, color: x.tokens.light ? '#201b1a' : '#f4f6fb' };
  return (
    <>
      <Rise text={T.winT} /><p className="sub">{T.winS}</p>
      <Tries list={[T.winTap, T.winHold]} done={[tried.tap, tried.hold]} />
      <Switch on={used} set={set} name={T.winOn} sub={used ? T.winOnS : T.winOffS} />
      {host && createPortal(<>
      <button type="button" className="bigkey" aria-label={T.winPress} onPointerDown={e => { e.currentTarget.setPointerCapture(e.pointerId); down(); }} onPointerUp={() => up(true)} onPointerCancel={() => up(false)}
        onKeyDown={e => { if (e.key === ' ' && !e.repeat) { e.preventDefault(); down(); } }} onKeyUp={e => { if (e.key === ' ') { e.preventDefault(); up(true); } }} />
      <div className="winshow" aria-hidden="true">
        <AnimatePresence mode="wait">
          {shown === 'tap' && (
            <motion.div key="tap" className="minil" initial={{ opacity: 0, y: 22, scale: 0.9 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, scale: 0.96 }} transition={{ type: 'spring', stiffness: 420, damping: 30 }}>
              <div className="mlbar"><Logo size={16} /><span>{typed}<i className="caret" /></span></div>
              <div className={'mlrow' + (typed ? ' s' : '')}><i className="mlic spot" /><b>Spotify</b><em>{T.findApp}</em></div>
              <div className="mlrow"><i className="mlic" /><b>{T.findSet}</b><em>{T.findApp}</em></div>
            </motion.div>
          )}
          {shown === 'hold' && (
            <motion.div key="hold" className="minis" initial={{ opacity: 0, y: 40, scale: 0.92 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 20 }} transition={{ type: 'spring', stiffness: 340, damping: 28 }}>
              <MenuPreview d={MENU_STYLES[1].look} fill={fill} accent={x.tokens.accent} />
            </motion.div>
          )}
        </AnimatePresence>
      </div>
      </>, host)}
    </>
  );
}

/* ---- the taskbar and the Start menu ---- */

/** The last change on its way to MoonFiles' settings: the step opened again waits for it. */
let saving: Promise<unknown> = Promise.resolve();
/** What was already tried, for as long as the setup is open. */
const triedBar = [false, false, false], triedMenu = [false, false, false];

/** `fresh`: somebody new, whose bar may follow the look by itself. */
export function BarStep({ T, L, say, look, fresh }: Common & { look: Look; fresh: boolean }) {
  const W = WS[L];
  const [ws, setWs] = useState<WinShellStatus | null>(null);
  const [draft, setDraft] = useState<DockSettings | null>(null);
  const [page, setPage] = useState<'bar' | 'menu'>('bar');
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState('');
  const [, again] = useState(0);
  const now = useRef({ ws, draft });
  now.current = { ws, draft };
  const got = (n: WinShellStatus, keep = false) => { setWs(n); setDraft(d => (keep && d ? { ...n.dock, ...Object.fromEntries(EDIT_KEYS.map(k => [k, d[k]])) } as DockSettings : n.dock)); };

  /** Writes what was changed; the bar itself follows its settings file. */
  const save = (more: Record<string, unknown> = {}) => {
    const { ws: w, draft: d } = now.current;
    if (!w || !d) return Promise.resolve();
    const patch: Record<string, unknown> = { ...more };
    for (const k of EDIT_KEYS) if (!same(d[k], w.dock[k])) patch[k] = d[k];
    if (!Object.keys(patch).length) return Promise.resolve();
    const p = saving.then(() => invoke<WinShellStatus>('winshell_set_dock', { patch }));
    saving = p.catch(e => uiLog('first run bar: ' + String(e)));
    return p.then(n => { got(n, true); }, e => { setErr(String(e)); });
  };
  const keep = useRef(save);
  keep.current = save;

  useEffect(() => {
    let gone = false;
    const read = (all: boolean) => saving.then(() => invoke<WinShellStatus>('winshell_status')).then(n => {
      if (gone || !n?.dock) return;
      got(n, !all);
      // the bar goes with the windows: clear beside glass
      if (all && fresh && isGlass(look) && n.dock.opaque) setDraft({ ...n.dock, opaque: false });
    }, e => uiLog('first run bar: ' + String(e)));
    read(true);
    const off = on('family', () => read(false));
    return () => { gone = true; off.then(f => f()); keep.current(); };
  }, []);
  // a bar that is in use shows each change a moment after it was made
  const dirty = !!ws && !!draft && EDIT_KEYS.some(k => !same(draft[k], ws.dock[k]));
  useEffect(() => { if (!dirty || !ws?.dock.enabled) return; const id = setTimeout(() => keep.current(), 700); return () => clearTimeout(id); }, [draft, dirty, ws?.dock.enabled]);

  const x = useMemo(() => worn(), [look]);
  if (!ws || !draft) return <><Rise text={T.barT} /><p className="sub">{T.barS}</p></>;
  const lacks = ws.dockLacks ?? [], old = lacks.length > 0, view = drawable(draft, lacks), glass = ws.dockGlass ?? { dark: !x.tokens.light, stone: '' };
  const tick = (l: boolean[], n: number, words?: string) => { if (l[n]) return; l[n] = true; again(v => v + 1); if (words) say(words); };
  const set = (p: Partial<DockSettings>) => {
    const has = (...k: string[]) => k.some(n => n in p);
    if (page === 'bar') {
      if (has('leftCentre', 'rightCentre', 'backdropAlways', 'gap')) tick(triedBar, 0);
      if (has('tint', 'opaque', 'rim', 'iconPlate', 'iconStyle')) tick(triedBar, 1);
      if (has('cornerRadius', 'sizePct', 'float')) tick(triedBar, 2);
      if (triedBar.every(Boolean)) say(T.saidBar, 'dock');
    } else {
      if (MENU_KEYS.every(k => k in p) || has('startLayout', 'startPlaces')) tick(triedMenu, 0);
      else if (has('startCols', 'startHeight', 'startIcons', 'panelCorner', 'trayCols')) tick(triedMenu, 1);
      else tick(triedMenu, 2);
    }
    setDraft(d => d && { ...d, ...settled(d, drawable(p, lacks)) });
  };
  const files = ws.moonfilesInstalled, wearing = dockWearing(view), fill = panelFill(view, glass);
  return (
    <>
      <Rise text={T.barT} /><p className="sub">{T.barS}</p>
      <div className="pages">
        <div className="seg" role="group">{(['bar', 'menu'] as const).map(p => <button key={p} type="button" aria-pressed={page === p} className={page === p ? 'on' : ''} onClick={() => setPage(p)}>{p === 'bar' ? T.barTab : T.menuTab}</button>)}</div>
        <Tries list={page === 'bar' ? T.barTry : T.menuTry} done={page === 'bar' ? triedBar : triedMenu} />
      </div>
      {page === 'bar' ? <>
        <div className="shop"><LiveDockStage d={view} glass={glass} old={old} set={set} dirty={false} apply={() => {}} /></div>
        <h3>{T.barLooks}</h3>
        <div className="ws-styles rowed">{DOCK_LOOKS.map(p => (
          <button key={p.id} type="button" className={'ws-stcard' + (wearing === p.id ? ' on' : '')} aria-pressed={wearing === p.id} title={W.styles[p.id]?.desc} onClick={() => set(p.look)}><DockPreview d={drawable(p.look, lacks)} glass={glass} /><b>{W.styles[p.id]?.name ?? p.name}</b></button>
        ))}</div>
      </> : <>
        <div className="shop2"><StartStage d={{ ...START_SHAPE, ...view }} set={set} fill={fill} accent={x.tokens.accent} bar={view.cornerRadius} height={310} /></div>
        <h3>{T.menuLooks}</h3>
        <div className="rowed-in" data-on={menuWearing({ ...START_SHAPE, ...view })}><MenuStyles d={{ ...START_SHAPE, ...view }} set={set} fill={fill} accent={x.tokens.accent} bar={view.cornerRadius} /></div>
      </>}
      {files ? <Switch on={ws.dock.enabled} set={v => { setErr(''); save({ enabled: v }); }} name={T.barUse} sub={T.barUseS} />
        : <div className="needs"><p>{T.barNeeds}</p><button type="button" className="btn ghost" disabled={busy} onClick={() => { setErr(''); setBusy(true); family.install('moonfiles').catch(e => { setBusy(false); setErr(String(e)); }); }}>{busy ? <><i className="spin" />{T.barGetting}</> : <><Ic n="down" sw={2} size={13} />{T.barGet}</>}</button></div>}
      {files && old && <p className="note">{T.barOld}</p>}
      {err && <p className="err" role="alert">{err}</p>}
    </>
  );
}

/* ---- the notch ---- */

const triedNotch = [false, false, false];
export function NotchStep({ T, L, say, look, upd }: Common & { look: Look; upd: (p: Partial<Look>) => void }) {
  const [, again] = useState(0);
  const set = (p: Partial<Look>) => {
    const n = 'tabs' in p ? 2 : 'notch' in p || 'notchColor' in p || 'notchPattern' in p || 'notchEdge' in p ? 1 : 'place' in p ? 0 : -1;
    if (n >= 0 && !triedNotch[n]) { triedNotch[n] = true; again(v => v + 1); if (triedNotch.every(Boolean)) say(T.saidNotch, 'notch'); }
    upd(p);
  };
  return (
    <>
      <Rise text={T.notchT} /><p className="sub">{T.notchS}</p>
      <Tries list={T.notchTry} done={triedNotch} />
      <NotchLab look={look} upd={set} L={L} brief />
      <p className="note">{T.notchMore}</p>
    </>
  );
}
