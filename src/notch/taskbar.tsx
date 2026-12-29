import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on, system } from '../ui/bridge';
import { Ic } from '../ui/icons';

export type Task = { key: string; app: string; titles: string[]; icon: string | null; active: boolean; pinned: boolean };
type TrayIcon = { key: string; id: string; tip: string; png: string; hidden: boolean };
type Tray = { volume: number; muted: boolean; battery: number | null; charging: boolean; icons: TrayIcon[]; panels: boolean };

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

export type TrayText = { start: string; net: string; offline: string; sound: (v: number) => string; battery: (v: number, charging: boolean) => string; notices: string; more: string; less: string; rest: (n: number) => string; windows: (n: number) => string };

/** Sound and battery, asked for twice a minute and after a change made here; the icons come by themselves. */
function useTray() {
  const [tray, setTray] = useState<Tray | null>(null);
  const [online, setOnline] = useState(navigator.onLine);
  const read = () => invoke<Tray | null>('taskbar_tray').then(t => setTray(t ?? null), () => {});
  useEffect(() => {
    read();
    const id = window.setInterval(read, 30_000), net = () => setOnline(navigator.onLine);
    const un = on<TrayIcon[]>('tray-icons', icons => setTray(t => (t ? { ...t, icons, panels: true } : t)));
    addEventListener('online', net); addEventListener('offline', net);
    return () => { clearInterval(id); un.then(f => f()); removeEventListener('online', net); removeEventListener('offline', net); };
  }, []);
  return { tray, online, read };
}

/** A program's own icon by the clock. The dock hands the click on, so the program answers as it always does. */
function Prog({ i }: { i: TrayIcon }) {
  const send = (kind: string) => (e: React.MouseEvent) => {
    e.preventDefault();
    const r = e.currentTarget.getBoundingClientRect();
    invoke('taskbar_icon', { key: i.key, id: i.id, kind, rect: [r.left, r.top, r.right, r.bottom] }).catch(() => {});
  };
  return (
    <button className="prog" title={i.tip} aria-label={i.tip} onClick={e => send(e.detail === 2 ? 'double' : 'left')(e)} onContextMenu={send('right')} onAuxClick={e => { if (e.button === 1) send('middle')(e); }}>
      {i.png ? <img src={'data:image/png;base64,' + i.png} alt="" draggable={false} /> : <b>{i.tip.slice(0, 1)}</b>}
    </button>
  );
}

function TrayIsle({ T, tray, online, read, all, setAll }: { T: TrayText; tray: Tray | null; online: boolean; read: () => void; all: boolean; setAll: (v: boolean) => void }) {
  const open = (which: 'quick' | 'notices') => () => { invoke('taskbar_panel', { which }).catch(() => {}); };
  const mute = () => { system.run('mute').then(read, () => {}); };
  const button = (label: string, icon: string, click: () => void, extra?: React.ReactNode) => (
    <button key={icon} title={label} aria-label={label} onClick={click}><Ic n={icon} sw={2} size={15} />{extra}</button>
  );
  const icons = tray?.icons ?? [], hidden = icons.some(i => i.hidden), panels = !!tray?.panels;
  return (
    <span className="ttray" onWheel={e => { e.stopPropagation(); invoke('volume_step', { delta: e.deltaY < 0 ? 4 : -4 }).then(read, () => {}); }}>
      {hidden && <button className={'tarrow' + (all ? ' on' : '')} title={all ? T.less : T.more} aria-label={all ? T.less : T.more} aria-expanded={all} onClick={() => setAll(!all)}><Ic n="chevd" sw={2} size={13} /></button>}
      {icons.filter(i => all || !i.hidden).map(i => <Prog key={i.key} i={i} />)}
      {/* without somebody to open quick settings only what is worth knowing stays, and the sound is turned off here */}
      {(panels || !online) && button(online ? T.net : T.offline, online ? 'wifi' : 'x', open('quick'))}
      {tray && button(T.sound(tray.muted ? 0 : tray.volume), tray.muted || !tray.volume ? 'mute' : 'vol', panels ? open('quick') : mute)}
      {tray?.battery != null && button(T.battery(tray.battery, tray.charging), 'batt', open('quick'), <small>{tray.battery}</small>)}
      {panels && button(T.notices, 'bell', open('notices'))}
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

/**
 * The islands beside the notch, each cut from the notch's own stuff: Start and the first apps before it, the other apps and then the
 * system's own after it. `call` is the call's island, which stands between the notch and Start while there is one.
 */
export function TaskIsles({ tasks, text, call, deco, zoom, style }: { tasks: Task[]; text: TrayText; call: React.RefObject<HTMLElement | null> | null; deco: string; zoom: number; style: CSSProperties }) {
  const t = useTray();
  const [all, setAll] = useState(false);
  const tray = useRef<HTMLDivElement>(null), before = useRef(-1);
  const trayW = useWidth(() => tray.current, 0), callW = useWidth(() => call?.current, !!call);
  const left = START + (callW && callW + GAP), right = trayW;
  // beside the widest the notch gets, to the window's edges
  const side = (innerWidth / zoom - 620) / 2 - 12;
  const apps = fitting(tasks, Math.max(4, Math.floor((2 * side - left - right - 2 * (ENDS + GAP) - ICON) / ICON))), out = tasks.filter(x => !apps.includes(x));
  const { k, width } = balance(apps.length + (out.length ? 1 : 0), left, right, before.current);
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
  const one = (a: Task) => (
    <button key={a.key} className={'task' + (a.active ? ' on' : '') + (a.titles.length ? ' runs' : '') + (a.titles.length > 1 ? ' many' : '')} title={a.titles.length > 1 ? `${a.app} · ${text.windows(a.titles.length)}` : a.titles[0] || a.app}
      aria-label={a.app} aria-pressed={a.active} onClick={() => invoke('taskbar_click', { key: a.key }).catch(() => {})}
      onAuxClick={e => { if (e.button === 1) invoke('taskbar_more', { key: a.key }).catch(() => {}); }}>
      {a.icon ? <img src={a.icon} alt="" draggable={false} /> : <b>{a.app.slice(0, 1)}</b>}
      {a.titles.length > 1 && <i aria-hidden="true" />}
    </button>
  );
  return (
    <>
      <div className="tside before" style={{ width: width - (callW && callW + GAP), marginRight: callW && callW + GAP }}>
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
