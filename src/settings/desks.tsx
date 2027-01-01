// Settings ▸ Windows ▸ Desks: the open windows and their places kept under a name. The small picture is the screens as they stand
// beside each other, and its windows can be moved about by hand.
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { TEXT } from '../i18n/settings/desks';
import { Toggle } from './field';
import { slotLook, slotNow, type Slot } from '../ui/daynight';
import { framed, lines, moved, sized, zone, type Area, type At, type Seat } from './desksnap';
import './desks.css';

type Got = { name: string; icon: string | null; screen: number; at: At; stands: Seat['stands']; /** Its tabs, folders or file. */ open?: string[] };
export type Desk = { id: string; name: string; screens: number; areas: Area[]; start: boolean; others: boolean; mood?: Mood; note?: string; seats: Got[] };
type Mood = { volume?: number; dark?: boolean; focus?: number; look?: Slot };
const HD: Area = [0, 0, 1920, 1040];
/** "4 sekme, 2 dosya": what comes back inside the windows. */
const inside = (d: Desk) => d.seats.flatMap(s => s.open ?? []);
const pages = (l: string[]) => l.filter(o => /^https?:/i.test(o)).length;
const called = (o: string) => { if (!/^https?:/i.test(o)) return o.split('\\').filter(Boolean).pop() ?? o; try { const u = new URL(o); return u.hostname.replace(/^www\./, '') + (u.pathname.length > 1 ? decodeURIComponent(u.pathname) : ''); } catch { return o; } };
const own = (d: Desk): Seat[] => d.seats.map((s, from) => ({ ...s, from }));

/** The screens and what stands on them. With `put`, the windows are moved, sized and taken off by hand. */
function Stage({ areas, seats, put, name }: { areas: Area[]; seats: Seat[]; put?: (s: Seat[]) => void; name: (n: string) => string }) {
  const all = areas.length ? areas : [HD], box = framed(all), last = all.length - 1;
  const root = useRef<HTMLDivElement>(null);
  const [held, setHeld] = useState<{ i: number; at: At; screen: number; zone: ReturnType<typeof zone>; out: boolean; size: boolean } | null>(null);
  const drag = useRef<{ i: number; dx: number; dy: number; from: At; size: boolean; x: number; y: number; on: boolean } | null>(null);
  // the screen a point is on, or the nearest one; and where on it, in thousandths
  const where = (x: number, y: number) => {
    const rs = [...root.current!.querySelectorAll<HTMLElement>('.dk-scr')].map(e => e.getBoundingClientRect());
    const far = (r: DOMRect) => Math.hypot(Math.max(r.left - x, 0, x - r.right), Math.max(r.top - y, 0, y - r.bottom));
    let n = 0;
    rs.forEach((r, i) => { if (far(r) < far(rs[n])) n = i; });
    return { screen: n, x: (x - rs[n].left) / rs[n].width * 1000, y: (y - rs[n].top) / rs[n].height * 1000, off: far(rs[n]) };
  };
  const down = (e: React.PointerEvent, i: number) => {
    if (!put || e.button) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    (e.currentTarget as HTMLElement).focus();
    const p = where(e.clientX, e.clientY), s = seats[i], size = (e.target as HTMLElement).classList.contains('dk-c');
    const at: At = s.stands === 'full' ? [0, 0, 1000, 1000] : s.at;
    // a window as tall as the screen comes off it at a usual size, held at the same spot of it
    const from: At = !size && at[3] > 880 ? [0, 0, Math.min(500, at[2]), 560] : at;
    drag.current = { i, dx: (p.x - at[0]) / at[2] * from[2], dy: (p.y - at[1]) / at[3] * from[3], from, size, x: e.clientX, y: e.clientY, on: false };
  };
  const move = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    // a press that has not gone anywhere is only a press
    if (!d.on && Math.hypot(e.clientX - d.x, e.clientY - d.y) < 4) return;
    d.on = true;
    const p = where(e.clientX, e.clientY), s = seats[d.i], net = lines(seats, d.i, p.screen);
    if (d.size) { setHeld({ i: d.i, at: sized(s.stands === 'full' ? [0, 0, 1000, 1000] : s.at, p.x, p.y, lines(seats, d.i, Math.min(s.screen, last))), screen: Math.min(s.screen, last), zone: null, out: false, size: true }); return; }
    setHeld({ i: d.i, at: moved(d.from, p.x - d.dx, p.y - d.dy, net), screen: p.screen, zone: p.off < 26 ? zone(p.x, p.y) : null, out: p.off >= 26, size: false });
  };
  const up = () => {
    const h = held, d = drag.current;
    drag.current = null;
    setHeld(null);
    if (!h || !d || !put) return;
    if (h.out) { put(seats.filter((_, i) => i !== h.i)); return; }
    const was = seats[h.i];
    const now: Seat = { ...was, screen: h.screen, at: h.zone ? h.zone.at : h.at, stands: h.zone?.full || (h.size && h.at[2] === 1000 && h.at[3] === 1000) ? 'full' : 'free' };
    if (was.stands === 'full' && now.at.join() === '0,0,1000,1000') now.stands = 'full';
    // what was touched last lies on top
    put([now, ...seats.filter((_, i) => i !== h.i)]);
  };
  const key = (e: React.KeyboardEvent, i: number) => {
    if (!put) return;
    if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); put(seats.filter((_, k) => k !== i)); return; }
    const d = ({ ArrowLeft: [-20, 0], ArrowRight: [20, 0], ArrowUp: [0, -20], ArrowDown: [0, 20] } as Record<string, [number, number]>)[e.key];
    if (!d) return;
    e.preventDefault();
    const s = seats[i], none = { x: [], y: [] }, a: At = s.stands === 'full' ? [0, 0, 1000, 1000] : s.at;
    const at = e.shiftKey ? sized(a, a[0] + a[2] + d[0], a[1] + a[3] + d[1], none) : moved(a, a[0] + d[0], a[1] + d[1], none);
    put(seats.map((x, k) => (k === i ? { ...x, at, stands: 'free' } : x)));
  };
  return (
    <div ref={root} className={'dk-stage' + (put ? ' can' : '')} style={{ aspectRatio: String(box.ratio) }}>
      {box.screens.map((s, n) => (
        <div key={n} className="dk-scr" style={{ left: s.left + '%', top: s.top + '%', width: s.width + '%', height: s.height + '%' }}>
          {held?.zone && held.screen === n && <i className="dk-zone" style={{ left: held.zone.at[0] / 10 + '%', top: held.zone.at[1] / 10 + '%', width: held.zone.at[2] / 10 + '%', height: held.zone.at[3] / 10 + '%' }} />}
          {seats.map((s, i) => {
            const h = held?.i === i ? held : null;
            if ((h ? h.screen : Math.min(s.screen, last)) !== n) return null;
            const at = h ? h.at : s.stands === 'full' ? [0, 0, 1000, 1000] : s.at;
            const style = { left: at[0] / 10 + '%', top: at[1] / 10 + '%', width: at[2] / 10 + '%', height: at[3] / 10 + '%', zIndex: h ? 99 : seats.length - i };
            const what = <>{s.icon ? <img src={s.icon} alt="" draggable={false} /> : <Ic n="win" size={16} />}<span>{s.name}</span></>;
            return put
              ? <button key={s.from} type="button" className={'dk-w' + (h ? ' held' : '') + (h?.out ? ' out' : '')} style={style} aria-label={name(s.name)} title={s.name} onPointerDown={e => down(e, i)} onPointerMove={move} onPointerUp={up} onPointerCancel={() => { drag.current = null; setHeld(null); }} onKeyDown={e => key(e, i)}>{what}<i className="dk-c" /></button>
              : <div key={s.from} className="dk-w" style={style} title={s.name}>{what}</div>;
          })}
        </div>
      ))}
    </div>
  );
}

/** What else changes with a desk: the sound, light or dark, a focus session and FoolMoon's look. */
function Feel({ T, m, put }: { T: (typeof TEXT)['tr']; m: Mood; put: (m: Mood) => void }) {
  const [vol, setVol] = useState(m.volume ?? 40);
  const t = m.look && slotLook(m.look).tokens;
  const seg = <V extends string | number | boolean | undefined>(label: string, now: V, all: [V, string][], pick: (v: V) => void) => (
    <div className="dk-sw"><span>{label}</span><div className="seg" role="group" aria-label={label}>{all.map(([v, w]) => <button key={w} type="button" className={now === v ? 'on' : ''} aria-pressed={now === v} onClick={() => pick(v)}>{w}</button>)}</div></div>
  );
  return (
    <div className="dk-feel">
      <b>{T.feel}</b><small>{T.feelSub}</small>
      <div className="dk-sw"><span>{T.volume}</span><span className="dk-vol">{m.volume !== undefined && <><input type="range" min={0} max={100} value={vol} aria-label={T.volume} onChange={e => setVol(+e.target.value)} onPointerUp={() => put({ ...m, volume: vol })} onKeyUp={() => put({ ...m, volume: vol })} /><em>{vol}%</em></>}<Toggle on={m.volume !== undefined} label={T.volume} onChange={v => put({ ...m, volume: v ? vol : undefined })} /></span></div>
      {seg(T.light, m.dark, [[undefined, T.asIs], [false, T.pale], [true, T.dark]], dark => put({ ...m, dark }))}
      {seg(T.focus, m.focus, [[undefined, T.no], [25, T.min(25)], [50, T.min(50)], [90, T.min(90)]], focus => put({ ...m, focus }))}
      <div className="dk-sw"><span>{T.look}<small>{T.lookSub}</small></span><span className="dk-vol">{t && <i className="dk-chip" style={{ background: t.canvas, borderColor: t.accent }} />}<button type="button" className="btn ghost sm" onClick={() => put({ ...m, look: slotNow() })}>{m.look ? T.lookAgain : T.lookAdd}</button>{m.look && <button type="button" className="btn ghost sm" onClick={() => put({ ...m, look: undefined })}>{T.lookOff}</button>}</span></div>
    </div>
  );
}

export function Desks({ L, flash, toKeys }: { L: 'tr' | 'en'; flash: (t: string, bad?: boolean) => void; toKeys: () => void }) {
  const T = TEXT[L];
  const [list, setList] = useState<Desk[]>([]);
  const [now, setNow] = useState<Desk | null>(null);
  const [name, setName] = useState('');
  const [busy, setBusy] = useState('');
  const [edit, setEdit] = useState('');
  const [sure, setSure] = useState('');
  const load = () => invoke<Desk[]>('desks_list').then(l => { if (Array.isArray(l)) setList(l); }, () => {});
  const look = () => invoke<Desk | null>('desk_now').then(d => { if (d?.seats) setNow(d); }, () => {});
  useEffect(() => {
    load(); look();
    const un = on('desks', load);
    // the picture of now follows the windows while somebody looks at it
    const id = window.setInterval(() => { if (!document.hidden) look(); }, 2500);
    return () => { clearInterval(id); un.then(f => f()); };
  }, []);
  useEffect(() => { if (!sure) return; const t = setTimeout(() => setSure(''), 2500); return () => clearTimeout(t); }, [sure]);
  const run = (what: string, cmd: string, args: Record<string, unknown> = {}) => { setBusy(what); return invoke<string>(cmd, args).then(t => { if (t) flash(t); }, e => flash(String(e), true)).finally(() => { setBusy(''); load(); }); };
  const save = () => { if (name.trim() && !busy) run('save', 'desk_save', { name }).then(() => setName('')); };
  const twice = (k: string, go: () => void) => { if (sure === k) { setSure(''); go(); } else setSure(k); };
  const change = (d: Desk, p: Partial<Pick<Desk, 'name' | 'start' | 'others' | 'mood' | 'note'>>) => {
    const n = { ...d, ...p };
    setList(l => l.map(x => (x.id === d.id ? n : p.start ? { ...x, start: false } : x)));
    invoke('desk_change', { id: d.id, name: n.name, start: n.start, others: n.others, mood: n.mood ?? {}, note: n.note ?? '' }).catch(e => flash(String(e), true));
  };
  const lay = (d: Desk, seats: Seat[]) => {
    if (!seats.length) return;
    setList(l => l.map(x => (x.id === d.id ? { ...x, seats } : x)));
    invoke('desk_lay', { id: d.id, seats: seats.map(s => ({ from: s.from, screen: s.screen, at: s.at, stands: s.stands })) }).catch(e => flash(String(e), true)).finally(load);
  };
  return (
    <section className="dk">
      <div className="grp">{T.title}</div>
      <p className="lead">{T.lead}</p>
      <div className="dk-list">
        <article className="dk-card now">
          <Stage areas={now?.areas ?? []} seats={now ? own(now) : []} name={T.seat} />
          <div className="dk-h"><b>{T.now}</b><small>{now?.seats.length ? T.n(now.seats.length) : T.none}</small></div>
          <form className="dk-new" onSubmit={e => { e.preventDefault(); save(); }}>
            <input value={name} maxLength={40} placeholder={T.ph} aria-label={T.name} spellCheck={false} onChange={e => setName(e.target.value)} />
            <button className="btn sm" disabled={!name.trim() || !!busy || !now?.seats.length}>{T.save}</button>
          </form>
        </article>
        {list.map(d => {
          const on = edit === d.id;
          return (
            <article key={d.id} className={'dk-card' + (on ? ' open' : '')}>
              <Stage areas={d.areas} seats={own(d)} put={on ? s => lay(d, s) : undefined} name={T.seat} />
              <div className="dk-h">
                {on ? <input key={d.name} defaultValue={d.name} maxLength={40} aria-label={T.name} spellCheck={false} onBlur={e => { const v = e.target.value.trim(); if (v && v !== d.name) change(d, { name: v }); }} onKeyDown={e => { if (e.key === 'Enter') e.currentTarget.blur(); }} /> : <b>{d.name}</b>}
                <small>{T.n(d.seats.length)}{inside(d).length > 0 && ' · ' + T.inside(pages(inside(d)), inside(d).length - pages(inside(d)))}</small>
              </div>
              {!on && d.note && <p className="dk-note">{d.note}</p>}
              {on && <>
                <p className="dk-how">{T.how}</p>
                <label className="dk-memo">{T.note}<textarea key={d.note} defaultValue={d.note} maxLength={1200} rows={2} placeholder={T.notePh} onBlur={e => { const v = e.target.value.trim(); if (v !== (d.note ?? '')) change(d, { note: v }); }} /></label>
                {inside(d).length > 0 && <div className="dk-open" role="group" aria-label={T.opens}><span>{T.opens}</span>{[...new Set(inside(d))].map(o => <em key={o} title={o}><b>{called(o)}</b><button type="button" aria-label={T.forget(called(o))} title={T.forget(called(o))} onClick={() => invoke('desk_forget', { id: d.id, what: o }).then(load, e => flash(String(e), true))}><Ic n="x" sw={2} size={10} /></button></em>)}</div>}
                <label className="dk-sw"><span>{T.start}</span><Toggle on={d.start} label={T.start} onChange={v => change(d, { start: v })} /></label>
                <label className="dk-sw"><span>{T.others}<small>{T.othersSub}</small></span><Toggle on={d.others} label={T.others} onChange={v => change(d, { others: v })} /></label>
                <Feel T={T} m={d.mood ?? {}} put={mood => change(d, { mood })} />
                <div className="dk-more">
                  <button className="btn ghost sm" onClick={toKeys}><Ic n="keyb" sw={1.8} size={13} />{T.key}</button>
                  <button className={'btn ghost sm' + (sure === 'r' + d.id ? ' danger' : '')} onClick={() => twice('r' + d.id, () => run(d.id, 'desk_save', { name: d.name }))}>{sure === 'r' + d.id ? T.renewSure : T.renew}</button>
                  <button className={'btn ghost sm' + (sure === 'd' + d.id ? ' danger' : '')} onClick={() => twice('d' + d.id, () => { setEdit(''); invoke('desk_delete', { id: d.id }).then(load, e => flash(String(e), true)); })}>{sure === 'd' + d.id ? T.delSure : T.del}</button>
                </div>
              </>}
              <div className="dk-acts">
                <button className="btn sm" disabled={!!busy} onClick={() => run(d.id, 'desk_open', { id: d.id }).then(look)}><Ic n={busy === d.id ? 'timer' : 'play'} sw={2} size={12} />{T.open}</button>
                <button className="btn ghost sm" aria-expanded={on} onClick={() => setEdit(on ? '' : d.id)}>{on ? T.done : T.edit}</button>
              </div>
            </article>
          );
        })}
      </div>
      {list.length > 0 && <button className="dk-back" onClick={() => run('back', 'desk_back').then(look)}><Ic n="undo" sw={2} size={12} />{T.back}</button>}
    </section>
  );
}
