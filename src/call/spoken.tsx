// Who said what. Beside a call, as it is said (kept once that is chosen, and everybody in the call is told); and the memory of it
// all: a question such as "what did we talk about on Tuesday at 3?" finds the lines that answer it (src-tauri/src/meet.rs). Luna's.
import { useEffect, useRef, useState } from 'react';
import { meet, store, type Meet, type MeetBrief, type MeetHit } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { useLuna, withLuna } from '../ui/luna';
import { T as MT } from '../i18n/launcher/views/meet';
import { Needs } from './captions';
import { clock, dayName, Face, L, M, type People, T } from './parts';
import type { Call } from './rtc';
import './spoken.css';

const W = MT[L];
const Tag = () => (useLuna('meet') ? null : <em className="lunat">Luna</em>);

export function Spoken({ call, me, people }: { call: Call; me: { id: string; name: string; hue: number }; people: People}) {
  const end = useRef<HTMLDivElement>(null), low = useRef(true);
  const keep = (on: boolean) => { call.keeping(on); localStorage.setItem('call.keep', on ? '1' : '0'); };
  useEffect(() => { const e = end.current; if (e && low.current) e.scrollTop = e.scrollHeight; }, [call.said]);
  const old = [...call.peers.values()].filter(p => p.state === 'on' && p.shows.keep === undefined).map(p => people.get(p.id)?.name ?? '?');
  return (
    <div className="spoken">
      {!call.keep && !call.said.length ? (
        <div className="spnone"><Ic n="pen" size={26} /><h1>{M.keepT}</h1><p>{M.keepSub}</p><button type="button" className="act main" onClick={() => withLuna('meet', () => keep(true))}>{M.keepGo}<Tag /></button></div>
      ) : (
        <div className="splines" ref={end} role="log" aria-label={M.spoken} onScroll={e => { const el = e.currentTarget; low.current = el.scrollTop + el.clientHeight >= el.scrollHeight - 40; }}>
          {!call.said.length && <p className="spwait">{M.keepWait}</p>}
          {call.said.map(x => { const own = x.who === me.id, w = own ? me : people.get(x.who); return <div key={x.n} className="sp"><Face who={x.who} hue={w?.hue ?? 0} on size={28} /><p><b>{own ? T.you : w?.name ?? '?'}</b><time>{clock(x.from)}</time><span>{x.text}</span></p></div>; })}
        </div>
      )}
      {call.keep && call.reads === false && <div className="spbar needs"><Needs /></div>}
      {(call.keep || call.said.length > 0) && <div className="spbar">{call.keep ? <><i className="sprec" /><b>{M.keepNow}</b><button type="button" className="act" onClick={() => keep(false)}>{M.keepStop}</button></> : <><span>{M.keepT}</span><button type="button" className="act" onClick={() => withLuna('meet', () => keep(true))}>{M.keepGo}<Tag /></button></>}</div>}
      {call.keep && old.length > 0 && <p className="spold">{M.keepOld(old.join(', '))}</p>}
    </div>
  );
}

const long = (secs: number) => (secs < 60 ? `${secs} ${L === 'tr' ? 'sn' : 's'}` : `${Math.round(secs / 60)} ${L === 'tr' ? 'dk' : 'min'}`);

export function Memory({ hue }: { hue: (name: string) => { id: string; hue: number } | undefined }) {
  const [q, setQ] = useState(''), [list, setList] = useState<MeetBrief[] | null>(null), [found, setFound] = useState<{ near: boolean; hits: MeetHit[] } | null>(null);
  const [open, setOpen] = useState<{ m: Meet; turn: number } | null>(null), [told, setTold] = useState(''), [busy, setBusy] = useState(false), [bad, setBad] = useState(''), [sure, setSure] = useState(false);
  const load = () => meet.list().then(l => setList(l ?? []), () => setList([])), asked = useRef('');
  useEffect(() => { load(); }, []);
  const find = (e: React.FormEvent) => {
    e.preventDefault();
    const s = q.trim();
    if (!s) return;
    withLuna('meet', () => { asked.current = s; setOpen(null); setTold(''); setBad(''); return meet.find(s).then(setFound, x => setBad(String(x))); });
  };
  const tell = () => { setBusy(true); setBad(''); const s = asked.current; meet.ask(s).then(t => { if (s === asked.current) setTold(t); }, x => setBad(String(x))).finally(() => setBusy(false)); };
  const show = (id: string, turn = -1) => meet.get(id).then(m => { setSure(false); setOpen({ m, turn }); }, x => setBad(String(x)));
  const back = () => { if (open) { setOpen(null); load(); } else { setFound(null); setTold(''); setQ(''); } };
  const del = () => { if (!sure) { setSure(true); setTimeout(() => setSure(false), 2500); return; } meet.del(open!.m.id).then(() => { setFound(null); back(); }, x => setBad(String(x))); };
  const line = (key: string | number, name: string, at: number, text: string, more: { on?: boolean; go?: () => void } = {}) => {
    const w = hue(name), inner = <>{w ? <Face who={w.id} hue={w.hue} on size={28} /> : <Face hue={210} on size={28} />}<p><b>{name}</b><time>{clock(at)}</time><span>{text}</span></p></>;
    return more.go ? <button key={key} type="button" className="sp" title={M.memoOpen} onClick={more.go}>{inner}</button> : <div key={key} className={'sp' + (more.on ? ' on' : '')} ref={more.on ? e => e?.scrollIntoView({ block: 'center' }) : undefined}>{inner}</div>;
  };
  // under the day and the conversation they belong to
  const day = (at: number, title: string, i: number, was?: { at: number; title: string }) => (i && was && new Date(was.at).toDateString() === new Date(at).toDateString() && was.title === title ? null : <h2>{dayName(at)}{title && <small>{title}</small>}</h2>);
  return <>
    <header>
      {(open || found) && <button type="button" className="hb" title={M.memoBack} aria-label={M.memoBack} onClick={back}><Ic n="back" size={19} /></button>}
      <Ic n="past" size={20} /><b className="ht">{M.memo}</b><Tag />
      {open && <><span className="grow" /><button type="button" className="act" onClick={() => meet.text(open.m.id).then(t => store.copy(t), () => {})}>{W.copy}</button><button type="button" className="act" onClick={del}>{sure ? W.delAgain : W.del}</button></>}
    </header>
    <div className="fpage memo">
      <form className="find memq" onSubmit={find}><Ic n="search" size={16} /><input value={q} autoFocus spellCheck={false} placeholder={M.memoPh} aria-label={M.memoPh} onChange={e => setQ(e.target.value)} onKeyDown={e => { if (e.key === 'Escape') { e.stopPropagation(); if (open || found) back(); else setQ(''); } }} />{q.trim() && <button className="rb go" aria-label={M.memo} title={M.memo}><Ic n="send" sw={2} size={16} /></button>}</form>
      {bad && <p className="bad" role="alert">{bad}</p>}
      <div className="memos">
        {open ? <>
          <h2>{dayName(open.m.at)}<small>{open.m.title}</small></h2>
          {open.m.turns.map((t, i) => line(i, open.m.names[t.who] || W.who(t.who + 1), open.m.at + t.from, t.text, { on: i === open.turn }))}
        </> : found ? <>
          {found.hits.length > 0 && <div className="memtell">{told ? <p role="status">{told}</p> : <button type="button" className="act" disabled={busy} onClick={tell}><Ic n="sparkle" size={14} />{busy ? M.memoTelling : M.memoTell}</button>}</div>}
          {found.near && found.hits.length > 0 && <p className="spwait">{M.memoNear}</p>}
          {found.hits.map((h, i) => <div key={h.id + h.turn}>{day(h.at, h.title, i, found.hits[i - 1])}{line(0, h.who, h.at, h.text, { go: () => show(h.id, h.turn) })}</div>)}
          {!found.hits.length && <p className="spwait">{M.memoNoHit}</p>}
        </> : <>
          {list?.map((b, i) => <div key={b.id}>{day(b.at, '', i, list[i - 1] && { at: list[i - 1].at, title: '' })}<button type="button" className="memc" onClick={() => show(b.id)}><i><Ic n={b.call ? 'phone' : 'mic'} size={16} /></i><span className="wt"><b>{b.title || W.untitled}</b><small>{b.first}</small></span><small>{clock(b.at)} · {long(b.secs)} · {M.memoPeople(b.people)}</small></button></div>)}
          {list && !list.length && <div className="spnone"><Ic n="past" size={28} /><h1>{M.memoNone}</h1><p>{M.memoNoneSub}</p></div>}
        </>}
      </div>
    </div>
  </>;
}
