// Videonun içinde ara: "the part where they talk about sleep", and the video opens there (src-tauri/src/inside.rs).
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, on } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import * as i18n from '../../i18n/launcher/views/inside';

const T = i18n.T[lang()];
type Row = { path: string; name: string; secs: number; done: boolean; some: boolean; far: number | null };
type Place = { path: string; name: string; at: number; text: string };
const clock = (ms: number) => { const s = Math.floor(ms / 1000), m = Math.floor(s / 60) % 60, h = Math.floor(s / 3600); return (h ? `${h}:${String(m).padStart(2, '0')}` : `${m}`) + ':' + String(s % 60).padStart(2, '0'); };

export function InsideView({ onBack, hide, initial = '', file = '' }: { onBack: () => void; hide: () => void; initial?: string; file?: string }) {
  const [q, setQ] = useState(initial);
  const [rows, setRows] = useState<Row[] | null>(null);
  /** The video looked in; '' is all that were listened to. */
  const [path, setPath] = useState(file);
  const [got, setGot] = useState<Place[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [say, setSay] = useState('');
  const turn = useRef(0);
  const load = () => invoke<Row[] | null>('inside_list').then(r => setRows(r ?? []), () => setRows([]));
  const it = rows?.find(r => r.path === path) ?? (path ? { path, name: path.slice(path.lastIndexOf('\\') + 1), secs: 0, done: false, some: false, far: null } : undefined);
  useEffect(() => {
    load();
    const un = on<{ path: string; far: number | null; error?: string | null }>('inside', e => {
      if (e.error) setSay(e.error);
      // (one that ended, or that the list does not know yet)
      setRows(l => { if (e.far === null || !l?.some(r => r.path === e.path)) { load(); return l; } return l.map(r => (r.path === e.path ? { ...r, far: e.far } : r)); });
    });
    return () => { un.then(f => f()); };
  }, []);
  const look = (text: string, where: string) => {
    const n = ++turn.current;
    setSay(''); setBusy(false);
    if (text.trim().length < 2) { setGot(null); return; }
    invoke<Place[] | null>('inside_find', { text, path: where || null }).then(r => { if (n === turn.current) setGot(r ?? []); }, e => { if (n === turn.current) setSay(String(e)); });
  };
  const ready = !!it?.done || !!it?.some;
  useEffect(() => { const t = setTimeout(() => look(q, path), q === initial ? 0 : 350); return () => clearTimeout(t); }, [q, path, ready]);
  const think = () => {
    const n = ++turn.current;
    setBusy(true); setSay('');
    invoke<Place[] | null>('inside_think', { text: q, path: path || null }).then(r => { if (n !== turn.current) return; if (r?.length) setGot(r); else setSay(T.nothingToo); }, () => { if (n === turn.current) setSay(T.noModel); }).finally(() => { if (n === turn.current) setBusy(false); });
  };
  const listen = (p: string) => invoke('inside_start', { path: p }).then(load, e => setSay(String(e)));
  const choose = (r: Row) => { setPath(r.path); if (!r.done && r.far === null) listen(r.path); };
  const open = (p: Place) => invoke('inside_open', { path: p.path, at: p.at }).then(hide, () => setSay(T.gone));
  const key = (e: React.KeyboardEvent) => {
    const l = [...e.currentTarget.querySelectorAll<HTMLElement>('.tlrow')], i = l.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'Escape') { e.preventDefault(); if (path && !file) setPath(''); else onBack(); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); l[Math.min(l.length - 1, i + 1)]?.focus(); }
    else if (e.key === 'ArrowUp' && i >= 0) { e.preventDefault(); (l[i - 1] ?? e.currentTarget.querySelector('input'))?.focus(); }
    else if (e.key === 'Enter' && e.target instanceof HTMLInputElement) { e.preventDefault(); if (got?.[0]) open(got[0]); else if (got && ready && !busy) think(); }
  };
  const heard = rows?.some(r => r.some || r.done);
  const looking = q.trim().length > 1 && (path ? ready : heard);
  const state = (r: Row) => (r.far !== null ? T.far(Math.round(r.far * 100)) : r.done ? T.ready : r.some ? T.half : '');
  return (
    <div className="lch slab rimmed inside" onKeyDown={key}>
      <div className="sbar">
        <button type="button" className="bk" onClick={onBack} aria-label={T.back} title={T.back}><Ic n="back" sw={2} /></button>
        <span className="chip"><Ic n="play" sw={1.8} />{T.title}</span>
        <input autoFocus value={q} placeholder={T.ph} aria-label={T.title} spellCheck={false} onChange={e => setQ(e.target.value)} />
      </div>
      <div className="invid">
        <span className="tlt">{it?.name ?? (heard ? T.all : T.pick)}</span>
        {it && <span className="tls" role="status">{state(it)}</span>}
        {it && (it.far !== null ? <button type="button" className="tlday" onClick={() => invoke('inside_stop', { path: it.path }).then(load)}>{T.stop}</button>
          : !it.done ? <button type="button" className="mtgo" onClick={() => listen(it.path)}>{it.some ? T.goOn : T.listen}</button>
          : <button type="button" className="tlday" onClick={() => invoke('inside_forget', { path: it.path }).then(load, () => {})}>{T.forget}</button>)}
        {it && <button type="button" className="stx" aria-label={T.all} title={T.all} onClick={() => setPath('')}><Ic n="x" sw={2} size={11} /></button>}
        {it?.far != null && <i style={{ width: `${it.far * 100}%` }} />}
      </div>
      <div className="list tlbody" aria-busy={busy}>
        {looking ? got?.map(p => (
          <button type="button" className="tlrow place" key={p.path + p.at} title={p.text} onClick={() => open(p)}>
            <span className="inat">{clock(p.at)}</span><span className="tlt">{p.text}</span><span className="tls">{path ? '' : p.name}</span>
          </button>
        )) : !path && rows?.map(r => (
          <button type="button" className="tlrow" key={r.path} title={r.path} onClick={() => choose(r)}>
            <span className="tlic"><Ic n="play" sw={1.8} size={13} /></span><span className="tlt">{r.name}</span><span className="tls">{state(r)}</span><span className="tlc">{r.secs ? clock(r.secs * 1000) : ''}</span>
          </button>
        ))}
        {looking ? got && !got.length && <p className="hnone">{T.nothing}</p> : path ? <p className="hnone">{ready ? T.hint : T.first}</p> : rows && !rows.length && <p className="hnone">{T.none}</p>}
      </div>
      <div className="foot tdfoot"><span>{say || T.note}</span><span className="sp" />{looking && <button type="button" className="mtgo" disabled={busy} onClick={think}><Ic n="sparkle" sw={1.8} size={13} />{busy ? T.thinking : T.think}</button>}</div>
    </div>
  );
}
