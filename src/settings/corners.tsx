// Settings ▸ Windows ▸ Screen corners: what the pointer does when it is left in a corner (src-tauri/src/corners.rs). A job is
// carried or thrown from the box onto a corner of the small desktop; the corners light up when they are used on the real one too.
import { useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on, settings as S, type DockLook, type Settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { pref, readTheme, type Look } from '../ui/look';
import { TEXT } from '../i18n/settings/corners';
import { DeskStage, useWallpaper } from './stage';
import { still, Toybox, type Shelf } from './toybox';
import './corners.css';

export type Cmd = { id: string; title: string; icon: string };
const AT = ['tl', 'tr', 'bl', 'br'] as const;
type At = (typeof AT)[number];
const SCREEN = ['sys:desktop', 'sys:tasks', 'sys:lock', 'sys:screen-off', 'sys:sleep', 'sys:dark-mode', 'sys:mute', 'sys:play-pause'];
const MOON = ['launcher', 'clip', 'snap', 'snap:draw', 'snap:film', 'snap:mini', 'sheet', 'sticky', 'subs', 'describe', 'point', 'inside', 'notes', 'todo', 'emoji', 'files', 'shots', 'call', 'notch', 'live', 'lens'];
/** Not tried from here: they would take the page away. */
const RISKY = ['sys:lock', 'sys:sleep', 'sys:screen-off'];
const WAITS = [120, 250, 600];

export function Corners({ L, s, save, look, cmds }: { L: 'tr' | 'en'; s: Settings; save: (n: Settings) => unknown; look: Look; cmds: Cmd[] }) {
  const T = TEXT[L], wall = useWallpaper();
  const [ws, setWs] = useState<DockLook | null>(null);
  const [fam, setFam] = useState<{ id: string; name: string }[]>([]);
  const [sel, setSel] = useState<At>(() => AT.find(a => !s.corners?.[a]) ?? 'br');
  const [over, setOver] = useState<At | ''>('');
  const [hit, setHit] = useState<At | ''>('');
  const stage = useRef<HTMLDivElement>(null), ptr = useRef<HTMLElement>(null);
  const aim = useRef<At>(sel), carried = useRef(false), t = useRef(0);
  const flash = (a: At) => { setHit(a); clearTimeout(t.current); t.current = window.setTimeout(() => setHit(''), 900); };
  useEffect(() => {
    invoke<{ dock?: DockLook } | null>('winshell_status').then(v => { if (v?.dock) setWs(v.dock); }, () => {});
    invoke<{ apps?: { id: string; name: string; installed?: unknown }[] } | null>('family_page', {}).then(v => setFam((v?.apps ?? []).filter(a => a.installed)), () => {});
    const un = on<At>('corner-hit', a => { if (AT.includes(a)) flash(a); });
    return () => { clearTimeout(t.current); un.then(f => f()); };
  }, []);

  const of = (id: string) => cmds.find(c => c.id === id);
  const el = (a: At) => stage.current?.querySelector<HTMLElement>(`[data-corner=${a}]`);
  // a piece in the hand goes to the corner it is nearest to; one that was clicked, to the corner that is chosen
  const target = () => {
    const fly = stage.current?.querySelector('.tb-fly')?.getBoundingClientRect(), box = stage.current?.querySelector('.cr-desk')?.getBoundingClientRect();
    aim.current = carried.current && fly && box ? AT[(fly.top + fly.height / 2 > box.top + box.height / 2 ? 2 : 0) + (fly.left + fly.width / 2 > box.left + box.width / 2 ? 1 : 0)] : sel;
    return el(aim.current)?.getBoundingClientRect();
  };
  const put = (a: At, id: string) => {
    const corners = { ...(s.corners ?? {}) };
    if (id) corners[a] = id; else delete corners[a];
    save({ ...s, corners });
  };
  /** A pointer goes into the corner on the picture, as the hand will do it. */
  const show = (a: At) => {
    const p = ptr.current, d = stage.current?.querySelector('.cr-desk')?.getBoundingClientRect();
    if (!p || !d || still()) { flash(a); return; }
    const x = a[1] === 'l' ? 3 : d.width - 9, y = a[0] === 't' ? 3 : d.height - 12;
    p.animate([{ opacity: 0, transform: `translate(${d.width / 2}px,${d.height / 2}px)` }, { opacity: 1, offset: 0.15 }, { opacity: 1, transform: `translate(${x}px,${y}px)`, offset: 0.6 }, { opacity: 1, transform: `translate(${x}px,${y}px)`, offset: 0.85 }, { opacity: 0, transform: `translate(${x}px,${y}px)` }],
      { duration: 1150, easing: 'cubic-bezier(.5,0,.1,1)' });
    window.setTimeout(() => flash(a), 700);
  };
  const shelves = useMemo<Shelf[]>(() => {
    const toy = (c: Cmd | undefined) => (c ? [{ id: c.id, name: c.title, on: s.corners?.[sel] === c.id, face: <Ic n={c.icon} sw={1.9} size={16} />, use: () => { const a = aim.current; setSel(a); put(a, c.id); show(a); } }] : []);
    const app = fam.map(f => ({ id: 'app:' + f.id, title: f.name, icon: 'app' }));
    const desks = cmds.filter(c => c.id.startsWith('desk'));
    return [
      { id: 'screen', name: T.screen, icon: 'screen', toys: SCREEN.flatMap(i => toy(of(i))) },
      { id: 'moon', name: T.moon, icon: 'moon', toys: MOON.flatMap(i => toy(of(i))) },
      ...(app.length ? [{ id: 'apps', name: T.apps, icon: 'app', toys: app.flatMap(toy) }] : []),
      ...(desks.length ? [{ id: 'desks', name: T.desks, icon: 'desk', toys: desks.flatMap(toy) }] : []),
    ];
  }, [s, sel, cmds, fam, L]);
  const name = (id?: string) => (!id ? T.none : of(id)?.title ?? fam.find(f => 'app:' + f.id === id)?.name ?? id);
  const mine = s.corners?.[sel], wait = s.corner_ms || 250;

  return (
    <section className="cr">
      <div className="grp">{T.title}</div>
      <p className="lead">{T.lead}</p>
      <div className="cr-box" ref={stage} onPointerDownCapture={() => { carried.current = false; }} onPointerMoveCapture={e => { if (e.buttons && stage.current?.querySelector('.tb-fly')) carried.current = true; }}>
        <div className="cr-desk" role="radiogroup" aria-label={T.title}>
          <DeskStage look={look} theme={readTheme(pref.get('theme', 'system'))} dock={ws ?? {} as DockLook} wallpaper={wall} />
          {AT.map(a => {
            const id = s.corners?.[a];
            return (
              <button key={a} type="button" role="radio" data-corner={a} aria-checked={sel === a} aria-label={`${T.at[a]}: ${name(id)}`} className={`cr-c ${a}${id ? ' does' : ''}${sel === a ? ' on' : ''}${over === a ? ' over' : ''}${hit === a ? ' hit' : ''}`}
                onClick={() => setSel(a)} onKeyDown={e => { if (e.key === 'Delete' && id) { e.preventDefault(); setSel(a); put(a, ''); } }}>
                <i /><Ic n={id ? of(id)?.icon ?? 'app' : 'plus'} sw={2} size={id ? 17 : 13} />
                {(id || sel === a) && <span>{name(id)}</span>}
              </button>
            );
          })}
          <i className="cr-ptr" ref={ptr} aria-hidden="true"><svg viewBox="0 0 12 18" width="12" height="18"><path d="M.7.7v13.4l3.2-3 2.1 5 2.3-1-2.1-4.8h4.4z" fill="#fff" stroke="#000" strokeWidth=".9" strokeLinejoin="round" /></svg></i>
        </div>
        <Toybox shelves={shelves} stage={stage} target={target} onOver={o => setOver(o ? aim.current : '')} label={T.box} />
      </div>
      <div className="cr-line">
        <p><b>{T.at[sel]}</b><span>{name(mine)}</span></p>
        {mine && !RISKY.includes(mine) && <button type="button" className="btn ghost sm" onClick={() => { show(sel); window.setTimeout(() => S.tryKey(mine), still() ? 0 : 750); }}><Ic n="play" sw={1.9} size={12} />{T.tryIt}</button>}
        {mine && <button type="button" className="btn ghost sm" onClick={() => put(sel, '')}>{T.clear}</button>}
        <label>{T.wait}</label>
        <div className="seg" role="group" aria-label={T.wait}>{WAITS.map(w => <button key={w} type="button" aria-pressed={wait === w} className={wait === w ? 'on' : ''} onClick={() => save({ ...s, corner_ms: w })}>{T.waits[w]}</button>)}</div>
      </div>
      <p className="muted note">{T.sub}</p>
    </section>
  );
}
