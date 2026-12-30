import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { Ic } from '../ui/icons';

export type Task = { key: string; app: string; titles: string[]; windows?: number[]; icon: string | null; active: boolean; pinned: boolean };
type TrayIcon = { key: string; id: string; tip: string; png: string; hidden: boolean };
type Tray = { volume: number; muted: boolean; battery: number | null; charging: boolean; icons: TrayIcon[] };

/** The pinned and the open apps while the notch is a taskbar; nothing is listened for otherwise. */
export function useTasks(enabled: boolean) {
  const [tasks, setTasks] = useState<Task[]>([]);
  useEffect(() => {
    let live = true;
    const un = enabled ? on<Task[]>('tasks', t => setTasks(t)) : null;
    invoke<Task[] | null>('taskbar_set', { on: enabled }).then(t => { if (live) setTasks(t ?? []); }, () => {});
    return () => { live = false; un?.then(f => f()); };
  }, [enabled]);
  return enabled ? tasks : [];
}

/** The apps there is room for, in their order. One that is not running gives way before one that is. Pure. */
export function fitting(tasks: Task[], room: number) {
  if (tasks.length <= room) return tasks;
  const stay = new Set([...tasks.filter(t => t.titles.length), ...tasks.filter(t => !t.titles.length)].slice(0, room));
  return tasks.filter(t => stay.has(t));
}
/** An icon with its gap, the ends of an island of icons, the gap between two islands, and the island with Start in it (page pixels). */
const ICON = 29, ENDS = 7, GAP = 6, START = 36;
const isle = (n: number) => (n ? n * ICON + ENDS + GAP : 0);
/**
 * How many of the apps stand before the notch, and how wide both sides are: the same, so that the notch is in the middle of the
 * screen and of the taskbar. `left` and `right` are what the sides hold besides the apps. An app changes sides only when the sides
 * would differ by more than an icon with the number from before. Pure.
 */
export function balance(apps: number, left: number, right: number, before = -1) {
  const off = (k: number) => Math.abs(left + isle(k) - right - isle(apps - k));
  let k = 0;
  for (let i = 1; i <= apps; i++) if (off(i) < off(k)) k = i;
  if (before >= 0 && before <= apps && off(before) <= ICON) k = before;
  return { k, width: Math.max(left + isle(k), right + isle(apps - k)) };
}

const quiet = (e: { stopPropagation: () => void }) => e.stopPropagation();
/** So many of the programs' icons stand by the clock; the others are behind the arrow, so that the apps keep their room. */
const MAX_SHOWN_TRAY = 2;
/** What opened or closed beside the notch changes where clicks are taken (main.tsx). */
const pingHit = () => requestAnimationFrame(() => window.dispatchEvent(new Event('fm-notch-hit')));

export type TrayText = { start: string; net: string; offline: string; sound: (v: number) => string; battery: (v: number, charging: boolean) => string; notices: string; more: string; less: string; rest: (n: number) => string; windows: (n: number) => string; close: string };

/** Sound and battery, asked for twice a minute and after a change made here; the icons come by themselves. */
function useTray() {
  const [tray, setTray] = useState<Tray | null>(null);
  const [online, setOnline] = useState(navigator.onLine);
  const read = () => invoke<Tray | null>('taskbar_tray').then(t => setTray(t ?? null), () => {});
  useEffect(() => {
    read();
    const id = window.setInterval(read, 30_000), net = () => setOnline(navigator.onLine);
    const un = on<TrayIcon[]>('tray-icons', icons => setTray(t => (t ? { ...t, icons } : t)));
    addEventListener('online', net); addEventListener('offline', net);
    return () => { clearInterval(id); un.then(f => f()); removeEventListener('online', net); removeEventListener('offline', net); };
  }, []);
  return { tray, online, read };
}

/** A program's own icon by the clock. The dock hands the click on, so the program answers as it always does. */
function Prog({ i, onDone }: { i: TrayIcon; onDone?: () => void }) {
  const send = (kind: string) => (e: React.MouseEvent) => {
    e.preventDefault();
    const r = e.currentTarget.getBoundingClientRect();
    invoke('taskbar_icon', { key: i.key, id: i.id, kind, rect: [r.left, r.top, r.right, r.bottom] }).catch(() => {});
    onDone?.();
  };
  return (
    <button className="prog" title={i.tip} aria-label={i.tip} onClick={e => send(e.detail === 2 ? 'double' : 'left')(e)} onContextMenu={send('right')} onAuxClick={e => { if (e.button === 1) send('middle')(e); }}>
      {i.png ? <img src={'data:image/png;base64,' + i.png} alt="" draggable={false} /> : <b>{i.tip.slice(0, 1)}</b>}
    </button>
  );
}

export function splitTray(icons: TrayIcon[]) {
  const shown: TrayIcon[] = [], hidden: TrayIcon[] = [];
  for (const ic of icons) {
    if (!ic.hidden && shown.length < MAX_SHOWN_TRAY) shown.push(ic);
    else hidden.push(ic);
  }
  return { shown, hidden };
}

function TrayIsle({ T, tray, online, read, all, setAll }: { T: TrayText; tray: Tray | null; online: boolean; read: () => void; all: boolean; setAll: (v: boolean) => void }) {
  const wrap = useRef<HTMLSpanElement>(null), gone = useRef(0);
  const open = (which: 'quick' | 'notices') => () => { invoke('taskbar_panel', { which }).catch(() => {}); };
  const button = (label: string, icon: string, click: () => void, extra?: React.ReactNode) => (
    <button key={icon} title={label} aria-label={label} onClick={click}><Ic n={icon} sw={2} size={15} />{extra}</button>
  );
  const { shown, hidden } = splitTray(tray?.icons ?? []);
  useEffect(() => {
    pingHit();
    if (!all) return;
    const onDown = (e: PointerEvent) => { if (wrap.current && !wrap.current.contains(e.target as Node)) setAll(false); };
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') setAll(false); };
    document.addEventListener('pointerdown', onDown, true);
    document.addEventListener('keydown', onKey);
    return () => { clearTimeout(gone.current); document.removeEventListener('pointerdown', onDown, true); document.removeEventListener('keydown', onKey); };
  }, [all, setAll]);
  useEffect(() => { if (!hidden.length && all) setAll(false); }, [hidden.length, all, setAll]);
  return (
    <span ref={wrap} className="ttray" onMouseEnter={() => clearTimeout(gone.current)}
      // (a click in another program is not told here: the box goes a moment after the pointer has left)
      onMouseLeave={() => { clearTimeout(gone.current); if (all) gone.current = window.setTimeout(() => setAll(false), 900); }}
      onWheel={e => { e.stopPropagation(); invoke('volume_step', { delta: e.deltaY < 0 ? 4 : -4 }).then(read, () => {}); }}>
      {hidden.length > 0 && (
        <button className={'tarrow' + (all ? ' on' : '')} title={all ? T.less : T.more} aria-label={all ? T.less : T.more} aria-expanded={all} onClick={() => setAll(!all)}>
          <Ic n="chevd" sw={2} size={13} />
        </button>
      )}
      {shown.map(i => <Prog key={i.key} i={i} />)}
      {button(online ? T.net : T.offline, online ? 'wifi' : 'x', open('quick'))}
      {tray && button(T.sound(tray.muted ? 0 : tray.volume), tray.muted || !tray.volume ? 'mute' : 'vol', open('quick'))}
      {tray?.battery != null && button(T.battery(tray.battery, tray.charging), 'batt', open('quick'), <small>{tray.battery}</small>)}
      {button(T.notices, 'bell', open('notices'))}
      {all && hidden.length > 0 && (
        <div className="traypop" role="menu" onClick={quiet} onPointerDown={quiet}>
          {hidden.map(i => <Prog key={i.key} i={i} onDone={() => setAll(false)} />)}
        </div>
      )}
    </span>
  );
}

/** An element's width in the page's own pixels, as it is now. */
function useWidth(el: () => HTMLElement | null | undefined, on: unknown) {
  const [w, set] = useState(0);
  useLayoutEffect(() => {
    const e = el();
    if (!e) return set(0);
    const read = () => set(e.offsetWidth), ro = new ResizeObserver(read);
    read(); ro.observe(e);
    return () => ro.disconnect();
  }, [on]);
  return w;
}

function useWinWidth() {
  const [w, set] = useState(innerWidth);
  useEffect(() => {
    const onResize = () => set(innerWidth);
    addEventListener('resize', onResize);
    return () => removeEventListener('resize', onResize);
  }, []);
  return w;
}

/**
 * The islands beside the notch, each cut from the notch's own stuff: Start and the first apps before it, the other apps and then the
 * system's own after it. `call` is the call's island, which stands between the notch and Start while there is one.
 */
export function TaskIsles({ tasks, text, call, deco, zoom, style }: { tasks: Task[]; text: TrayText; call: React.RefObject<HTMLElement | null> | null; deco: string; zoom: number; style: CSSProperties }) {
  const t = useTray();
  const [all, setAll] = useState(false);
  const [peekKey, setPeekKey] = useState<string | null>(null);
  const peekTimer = useRef(0);
  const showPeek = (key: string) => { clearTimeout(peekTimer.current); peekTimer.current = window.setTimeout(() => setPeekKey(key), 260); };
  const hidePeek = () => { clearTimeout(peekTimer.current); peekTimer.current = window.setTimeout(() => setPeekKey(null), 160); };
  useEffect(() => () => clearTimeout(peekTimer.current), []);
  useEffect(() => { pingHit(); }, [peekKey]);
  const tray = useRef<HTMLDivElement>(null), before = useRef(-1);
  const winW = useWinWidth();
  const trayW = useWidth(() => tray.current, 0), callW = useWidth(() => call?.current, !!call);
  const left = START + (callW && callW + GAP), right = trayW;
  // beside the widest the notch gets, strictly clamped to each side so islands never collide or clip
  const side = Math.max(0, (winW / zoom - 620) / 2 - 12);
  const capLeft = Math.max(0, Math.floor((side - left - ENDS - GAP) / ICON));
  const capRight = Math.max(0, Math.floor((side - right - ENDS - GAP) / ICON));
  const totalCap = capLeft + capRight;
  const maxApps = tasks.length > totalCap ? Math.max(0, totalCap - 1) : totalCap;
  const apps = fitting(tasks, maxApps), out = tasks.filter(x => !apps.includes(x));
  const slots = apps.length + (out.length ? 1 : 0);
  const bal = balance(slots, left, right, before.current);
  const k = Math.max(Math.max(0, slots - capRight), Math.min(Math.min(slots, capLeft), bal.k));
  const width = Math.min(side, Math.max(left + isle(k), right + isle(slots - k)));
  useEffect(() => { before.current = k; });
  const cut = Math.min(k, apps.length);
  const island = (body: React.ReactNode, cls = '', ref?: React.Ref<HTMLDivElement>) => (
    // a press here is neither the notch's click nor the start of a slingshot pull
    <div ref={ref} className={'side-pager tisle' + cls} style={style} onClick={quiet} onPointerDown={quiet} onContextMenu={e => e.preventDefault()}>
      <span className="silkn" aria-hidden="true"><i /></span>
      <i className={deco} />
      {body}
    </div>
  );
  const one = (a: Task) => {
    const open = peekKey === a.key && a.titles.length > 0;
    const hwnds = a.windows ?? [];
    return (
      <div key={a.key} className="taskw" onMouseEnter={() => { if (a.titles.length) showPeek(a.key); }} onMouseLeave={hidePeek}>
        <button className={'task' + (a.active ? ' on' : '') + (a.titles.length ? ' runs' : '') + (a.titles.length > 1 ? ' many' : '')} title={a.titles.length ? undefined : a.app}
          aria-label={a.app} aria-pressed={a.active} onClick={() => { setPeekKey(null); invoke('taskbar_click', { key: a.key }).catch(() => {}); }}
          onAuxClick={e => { if (e.button === 1) invoke('taskbar_more', { key: a.key }).catch(() => {}); }}>
          {a.icon ? <img src={a.icon} alt="" draggable={false} /> : <b>{a.app.slice(0, 1)}</b>}
          {a.titles.length > 1 && <i aria-hidden="true" />}
        </button>
        {open && (
          <div className="tpop" role="group" aria-label={`${a.app} · ${text.windows(a.titles.length)}`} onClick={quiet} onPointerDown={quiet} onMouseEnter={() => clearTimeout(peekTimer.current)} onMouseLeave={hidePeek}>
            {a.titles.map((title, idx) => (
              <div className="tpop-row" key={hwnds[idx] ?? idx}>
                <button className="tpop-go" onClick={() => { setPeekKey(null); if (hwnds[idx] != null) invoke('taskbar_focus', { hwnd: hwnds[idx] }).catch(() => {}); else invoke('taskbar_click', { key: a.key }).catch(() => {}); }}>
                  {title || a.app}
                </button>
                {hwnds[idx] != null && (
                  <button className="tpop-x" title={text.close} aria-label={`${text.close}: ${title || a.app}`} onClick={() => { invoke('taskbar_close', { hwnd: hwnds[idx] }).catch(() => {}); setPeekKey(null); }}>
                    <Ic n="x" sw={2} size={11} />
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
      </div>
    );
  };
  const beforeGap = callW && callW + GAP;
  return (
    <>
      <div className="tside before" style={{ width: Math.max(0, width - beforeGap), marginRight: beforeGap }}>
        {island(
          <button className="tstart" title={text.start} aria-label={text.start} onClick={() => invoke('taskbar_start').catch(() => {})}>
            <svg viewBox="0 0 14 14" width="13" height="13" aria-hidden="true"><path fill="currentColor" d="M0 0h6.4v6.4H0zM7.6 0H14v6.4H7.6zM0 7.6h6.4V14H0zM7.6 7.6H14V14H7.6z" /></svg>
          </button>)}
        {cut > 0 && island(apps.slice(0, cut).map(one), ' tapps')}
      </div>
      <div className="tside after" style={{ width }}>
        {(cut < apps.length || out.length > 0) && island(<>
          {apps.slice(cut).map(one)}
          {out.length > 0 && <span className="tmore" title={text.rest(out.length) + '\n' + out.map(x => x.app).join('\n')}>+{out.length}</span>}
        </>, ' tapps')}
        {island(<TrayIsle T={text} {...t} all={all} setAll={setAll} />, '', tray)}
      </div>
    </>
  );
}
