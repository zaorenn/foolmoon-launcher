// Downloads in the notch: what MoonGet fetches and what friends send over MoonCall, in one list, with the same buttons for both.
// (src-tauri/src/loads.rs)
import { useEffect, useRef, useState } from 'react';
import { motion } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { api, on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { ask, Hold, type Move, moved, say, size, T as C } from '../call/parts';
import { T as W } from '../i18n/notch/loads';
import { L } from '../call/parts';
import { FileName } from './friends';
import { useDragOut } from './dragout';
import './loads.css';

const T = W[L];
export type Load = { kind: 'get' | 'call' | 'shop' | 'web'; id: string; conv?: string; name: string; total: number; done: number; speed?: number; state: 'offered' | 'active' | 'waiting' | 'paused' | 'complete' | 'error' | 'finishing'; who?: string; out?: boolean; danger?: boolean; choice?: boolean; path?: string | null; dir?: string; bad?: string };
type Loads = { get: 'none' | 'off' | 'on'; list: Load[] };

/** What goes on comes first, then what waits for an answer, then what stands still, then what is done. */
const ORDER = { active: 0, finishing: 0, offered: 1, waiting: 2, paused: 3, error: 4, complete: 5 };
let last: Loads | null = null;

function useLoads(): [Loads | null, () => void, (id: string) => number] {
  const [v, set] = useState<Loads | null>(last);
  const pace = useRef<Record<string, Move>>({});
  const load = useRef(() => {});
  load.current = () => { invoke<Loads>('loads_list').then(x => { if (!x?.list) return; const t = performance.now(); pace.current = Object.fromEntries(x.list.filter(l => l.kind === 'call' && l.state === 'active').map(l => [l.id, moved(pace.current[l.id], l.done, l.total, t)])); last = x; set(x); }, () => {}); };
  useEffect(() => {
    load.current();
    const id = setInterval(() => load.current(), 1000), un = on<{ t: string }>('call', e => { if (['file', 'edit', 'msg'].includes(e.t)) load.current(); });
    return () => { clearInterval(id); un.then(f => f()); };
  }, []);
  return [v, load.current, id => pace.current[id]?.v ?? 0];
}
const left = (s: number) => (s < 60 ? T.secs(Math.max(1, Math.round(s))) : s < 3600 ? T.mins(Math.round(s / 60)) : T.hours(Math.round(s / 3600)));

function Row({ l, v, load }: { l: Load; v: number; load: () => void }) {
  const [bad, setBad] = useState('');
  const go = (p: Promise<unknown>) => { setBad(''); p.then(load, e => setBad(C.e[String(e)] ? say(e) : String(e))); };
  const act = (what: string) => () => go(invoke('loads_do', { kind: l.kind, id: l.id, what }));
  const take = () => go(ask({ do: 'take', conv: l.conv, id: l.id }));
  const goes = l.state === 'active', waits = goes && l.kind === 'call' && !l.out && !v && !l.done;
  const out = useDragOut(l.state === 'complete' ? l.path : null);
  const line = [
    l.who ? (l.out ? T.to(l.who) : l.who) : '',
    l.state === 'complete' || !l.total ? (l.total ? size(l.total) : '') : l.done ? T.of(size(l.done), size(l.total)) : size(l.total),
    goes && v > 0 && `${size(v)}/s`, goes && v > 0 && l.total > l.done && left((l.total - l.done) / v),
    waits ? C.fAsked : { offered: '', active: '', waiting: l.choice ? T.choose : T.waits, paused: T.paused, error: l.bad || T.failed, complete: T.done, finishing: T.puts }[l.state],
  ].filter(Boolean).join(' · ');
  const B = (icon: string, label: string, f: () => void) => <button className="ib" title={label} aria-label={label} onClick={f}><Ic n={icon as never} sw={2} size={14} /></button>;
  return (
    <motion.div layout="position" className={'palfile load ' + l.state + (out.on ? ' drags' : '')} role="listitem" title={out.on ? T.drag : undefined} {...out.does} transition={{ duration: 0.16 }}>
      <Ic n={l.danger && l.state !== 'complete' ? 'alert' : l.kind === 'call' ? 'people' : l.kind === 'shop' ? 'play' : l.kind === 'web' ? 'globe' : 'down'} size={18} />
      <span className="pt"><FileName name={l.name || '…'} /><small role="status">{bad || line}</small></span>
      {l.state === 'offered' && (l.danger ? <Hold className="ichip" label={C.fHold} holding={C.fHolding} onDone={take} /> : <button className="ichip go" onClick={take}>{C.fTake}</button>)}
      {/* (a shop pauses and stops its own downloads; there is no way in from outside) */}
      {l.kind === 'shop' && B('ext', T.inShop(l.who ?? ''), () => go(invoke('loads_do', { kind: l.kind, id: l.id, what: 'show' })))}
      {goes && l.kind !== 'shop' && l.kind !== 'web' && !l.out && B('pause', T.pause, act('pause'))}
      {l.kind !== 'shop' && l.kind !== 'web' && (l.state === 'paused' || l.state === 'error') && B('play', T.resume, act('resume'))}
      {l.choice && B('ext', T.inFiles, () => invoke('family_open', { id: 'moonget' }).catch(() => {}))}
      {l.state === 'complete' && (l.path || l.dir) && B('folder', C.fShow, () => api.reveal(l.path || l.dir!).catch(() => {}))}
      {l.kind === 'shop' || l.kind === 'web' ? null : l.state === 'complete' ? l.kind === 'get' && B('x', T.forget, act('forget')) : B('x', l.state === 'offered' ? C.fNo : C.fCancel, act('cancel'))}
      {goes && l.total > 0 && <i className="palbar" style={{ transform: `scaleX(${Math.min(1, l.done / l.total)})` }} />}
    </motion.div>
  );
}

export function LoadsPanel({ focus, pet }: { focus: () => void; pet?: React.ReactNode }) {
  const [v, load, pace] = useLoads();
  const [url, setUrl] = useState('');
  const [bad, setBad] = useState('');
  const [adds, setAdds] = useState(false);
  const add = () => { const u = url.trim(); if (!u || adds) return; setBad(''); setAdds(true); invoke('loads_add', { url: u }).then(() => { setUrl(''); load(); }, e => setBad(String(e))).finally(() => setAdds(false)); };
  const list = [...(v?.list ?? [])].sort((a, b) => ORDER[a.state] - ORDER[b.state]);
  const goes = list.filter(l => l.state === 'active').length;
  return (
    <motion.div className="loadp" key="loads" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }} onClick={e => e.stopPropagation()}>
      <div className="shead">{pet ?? <Ic n="down" sw={2} size={14} />}<b>{T.title}</b><small>{goes || ''}</small><span className="sp" />{v && v.get !== 'none' && <button className="sbtn" onClick={() => invoke('family_open', { id: 'moonget' }).catch(() => {})}>{T.inFiles}</button>}</div>
      {list.length > 0
        ? <div className="loadl" role="list" onWheel={e => { const el = e.currentTarget; if (el.scrollHeight > el.clientHeight) e.stopPropagation(); }}>{list.slice(0, 30).map(l => <Row key={l.kind + l.id} l={l} v={l.kind === 'call' ? pace(l.id) : l.speed ?? 0} load={load} />)}</div>
        : v && <p className="loade">{T.none}</p>}
      {v?.get === 'none'
        ? <p className="loade">{T.noGet} <button className="ichip" onClick={() => invoke('settings_open', { page: 'family' }).catch(() => {})}>{T.install}</button></p>
        : <div className="palsay">
          <input value={url} maxLength={8000} spellCheck={false} placeholder={T.link} aria-label={T.link} onPointerDown={focus} onFocus={focus} onChange={e => { setUrl(e.target.value); setBad(''); }} onKeyDown={e => { e.stopPropagation(); if (e.key === 'Enter') add(); }} />
          <button className="ib" disabled={!url.trim() || adds} title={T.add} aria-label={T.add} onClick={add}><Ic n="down" sw={2} /></button>
        </div>}
      {bad && <p className="loade bad" role="alert">{bad}</p>}
    </motion.div>
  );
}
