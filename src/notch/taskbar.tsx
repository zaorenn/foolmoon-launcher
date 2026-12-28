import { useEffect, useState, type CSSProperties } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { Ic } from '../ui/icons';

export type Task = { hwnd: number; app: string; title: string; icon: string | null; active: boolean };
/** Icons shown before the rest are counted as "+N". */
const MOST = 9;

/** The open windows while the notch is a taskbar; nothing is listened for otherwise. */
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

/** One icon for each app; its windows go along for the click. */
export function group(tasks: Task[]) {
  const by = new Map<string, Task[]>();
  for (const t of tasks) by.set(t.app, [...(by.get(t.app) ?? []), t]);
  return [...by.values()];
}

const quiet = (e: { stopPropagation: () => void }) => e.stopPropagation();

export type TrayText = { start: string; net: string; offline: string; sound: (v: number) => string; battery: (v: number, charging: boolean) => string; notices: string };
type Tray = { volume: number; muted: boolean; battery: number | null; charging: boolean };

/** Sound and battery, asked for twice a minute and after a turn of the wheel; the network as the page knows it. */
function useTray() {
  const [tray, setTray] = useState<Tray | null>(null);
  const [online, setOnline] = useState(navigator.onLine);
  const read = () => invoke<Tray | null>('taskbar_tray').then(t => setTray(t ?? null), () => {});
  useEffect(() => {
    read();
    const id = window.setInterval(read, 30_000), net = () => setOnline(navigator.onLine);
    addEventListener('online', net); addEventListener('offline', net);
    return () => { clearInterval(id); removeEventListener('online', net); removeEventListener('offline', net); };
  }, []);
  return { tray, online, read };
}

/** Windows' own panels do the rest: the icons other programs keep by the clock cannot be read from here. */
function TrayIsle({ T }: { T: TrayText }) {
  const { tray, online, read } = useTray();
  const open = (which: 'quick' | 'notices') => () => invoke('taskbar_panel', { which }).catch(() => {});
  const button = (label: string, icon: string, click: () => void, extra?: React.ReactNode) => (
    <button key={icon} title={label} aria-label={label} onClick={click}><Ic n={icon} sw={2} size={15} />{extra}</button>
  );
  return (
    <span className="ttray" onWheel={e => { e.stopPropagation(); invoke('volume_step', { delta: e.deltaY < 0 ? 4 : -4 }).then(read, () => {}); }}>
      {button(online ? T.net : T.offline, online ? 'wifi' : 'x', open('quick'))}
      {tray && button(T.sound(tray.muted ? 0 : tray.volume), tray.muted || !tray.volume ? 'mute' : 'vol', open('quick'))}
      {tray?.battery != null && button(T.battery(tray.battery, tray.charging), 'batt', open('quick'), <small>{tray.battery}</small>)}
      {button(T.notices, 'bell', open('notices'))}
    </span>
  );
}

/**
 * The islands beside the notch, each cut from the notch's own stuff: Start before it; the open apps and then the
 * system's own after it. `both` puts Start after it too, when a call's island stands before it.
 */
export function TaskIsles({ tasks, text, both, deco, style }: { tasks: Task[]; text: TrayText; both: boolean; deco: string; style: CSSProperties }) {
  const apps = group(tasks);
  const isle = (body: React.ReactNode) => (
    // a press here is neither the notch's click nor the start of a slingshot pull
    <div className="side-pager tisle" style={style} onClick={quiet} onPointerDown={quiet}>
      <span className="silkn" aria-hidden="true"><i /></span>
      <i className={deco} />
      {body}
    </div>
  );
  const first = (
    <button className="tstart" title={text.start} aria-label={text.start} onClick={() => invoke('taskbar_start').catch(() => {})}>
      <svg viewBox="0 0 14 14" width="13" height="13" aria-hidden="true"><path fill="currentColor" d="M0 0h6.4v6.4H0zM7.6 0H14v6.4H7.6zM0 7.6h6.4V14H0zM7.6 7.6H14V14H7.6z" /></svg>
    </button>
  );
  return (
    <>
      {!both && <div className="tside before">{isle(first)}</div>}
      <div className="tside after">
        {(both || apps.length > 0) && isle(<>
          {both && first}
          {apps.slice(0, MOST).map(ws => (
            <button key={ws[0].app} className={'task' + (ws.some(w => w.active) ? ' on' : '')} title={ws.length > 1 ? `${ws[0].app} · ${ws.length}` : ws[0].title}
              aria-label={ws[0].app} aria-pressed={ws.some(w => w.active)} onClick={() => invoke('taskbar_click', { windows: ws.map(w => w.hwnd) }).catch(() => {})}>
              {ws[0].icon ? <img src={ws[0].icon} alt="" draggable={false} /> : <b>{ws[0].app.slice(0, 1)}</b>}
              {ws.length > 1 && <i />}
            </button>
          ))}
          {apps.length > MOST && <span className="tmore">+{apps.length - MOST}</span>}
        </>)}
        {isle(<TrayIsle T={text} />)}
      </div>
    </>
  );
}
