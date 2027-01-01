// Kayıtlar: a meeting, a lesson, an interview, written down person by person (src-tauri/src/meet.rs). The list, and one of them
// opened: who the people are, what each said, a summary on request.
import { useEffect, useRef, useState } from 'react';
import { lang, meet, store, type Meet, type MeetBrief, type MeetHit } from '../../ui/bridge';
import { useMeet, useNow } from '../../ui/meet';
import { useLuna, withLuna } from '../../ui/luna';
import { loose } from '../../ui/text';
import { Ic } from '../../ui/icons';
import * as i18n from '../../i18n/launcher/views/meet';

const L = lang();
const T = i18n.T[L];
const HUES = ['var(--acc2)', '#5b9bd8', '#4bb07a', '#d8a13b', '#b77be0', '#e0705b', '#46b5b0', '#c9699b'];
export const clock = (secs: number) => { const h = Math.floor(secs / 3600), m = Math.floor(secs / 60) % 60, s = String(Math.floor(secs % 60)).padStart(2, '0'); return h ? `${h}:${String(m).padStart(2, '0')}:${s}` : `${m}:${s}`; };
const day = (at: number) => new Date(at).toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' });

/** What one person says in a row as one, but for a new line every minute. A person is a name: two people given the same name are one. Pure. */
export function spoken(m: Pick<Meet, 'names' | 'turns'>) {
  const out: { who: number; name: string; from: number; text: string }[] = [];
  const first = (who: number) => { const n = m.names[who]; const i = n ? m.names.indexOf(n) : -1; return i < 0 ? who : i; };
  for (const t of m.turns) {
    const who = first(t.who), last = out[out.length - 1];
    if (last?.who === who && t.from - last.from < 60_000) last.text = `${last.text} ${t.text}`.trim(); else out.push({ who, name: m.names[who] || T.who(who + 1), from: t.from, text: t.text });
  }
  return out;
}

const Going = ({ since }: { since: number }) => <>{T.stop} · {clock(Math.max(0, useNow() - since) / 1000)}</>;

export function MeetView({ onBack }: { onBack: () => void }) {
  const [list, setList] = useState<MeetBrief[] | null>(null);
  const [open, setOpen] = useState<Meet | null>(null);
  const [naming, setNaming] = useState<number | null>(null);
  const [q, setQ] = useState('');
  const [found, setFound] = useState<{ near: boolean; hits: MeetHit[] } | null>(null), [told, setTold] = useState('');
  const [say, setSay] = useState('');
  const [busy, setBusy] = useState(false);
  const [sure, setSure] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const { since, work, failed } = useMeet(), luna = useLuna('meet');
  const load = () => meet.list().then(l => setList(l ?? []), () => setList([]));
  // again whenever one is written down
  useEffect(() => { if (!work) load(); }, [!work]); // eslint-disable-line react-hooks/exhaustive-deps
  const tell = (s: string) => { setSay(s); setTimeout(() => setSay(''), 3000); };
  const wrong = (e: unknown) => tell(String(e));
  // a question: who said what, on which day, at what hour
  const ask = () => { const s = q.trim(); if (s) withLuna('meet', () => { setTold(''); return meet.find(s).then(setFound, wrong); }); };
  const tellIt = () => { if (busy) return; setBusy(true); meet.ask(q.trim()).then(setTold, wrong).finally(() => setBusy(false)); };
  const toList = () => { setFound(null); setOpen(null); setNaming(null); setSure(false); setQ(''); load(); requestAnimationFrame(() => input.current?.focus()); };
  const key = (e: React.KeyboardEvent) => {
    if (e.key !== 'Escape') return;
    e.preventDefault(); e.stopPropagation();
    if (naming !== null) setNaming(null); else if (open) toList(); else if (q) setQ(''); else onBack();
  };
  const words = loose(q.trim()).split(/\s+/).filter(Boolean);
  const shown = (list ?? []).filter(b => { const hay = loose(`${b.title} ${b.first} ${day(b.at)}`); return words.every(w => hay.includes(w)); });
  const sum = () => { if (!open || busy) return; setBusy(true); meet.sum(open.id).then(setOpen, wrong).finally(() => setBusy(false)); };
  const del = () => { if (!open) return; if (!sure) { setSure(true); setTimeout(() => setSure(false), 2500); return; } meet.del(open.id).then(toList, wrong); };
  const people = open ? open.names.map((n, i) => ({ n, i })).filter(({ n, i }) => !n || open.names.indexOf(n) === i) : [];
  return (
    <div className="lch slab rimmed timeline meets" onKeyDown={key}>
      <div className="sbar">
        <button type="button" className="bk" onClick={open ? toList : onBack} aria-label={T.back} title={T.back}><Ic n="back" sw={2} /></button>
        <span className="chip"><Ic n="mic" sw={1.8} />{T.title}</span>
        {open
          ? <input key={open.id} aria-label={T.untitled} defaultValue={open.title} placeholder={day(open.at)} spellCheck={false} onBlur={e => { if (e.target.value.trim() !== open.title) meet.title(open.id, e.target.value).then(setOpen, wrong); }} onKeyDown={e => { if (e.key === 'Enter') e.currentTarget.blur(); }} />
          : <input ref={input} autoFocus value={q} placeholder={T.ph} spellCheck={false} onChange={e => { setQ(e.target.value); setFound(null); setTold(''); }} onKeyDown={e => { if (e.key === 'Enter') { e.preventDefault(); ask(); } }} />}
        {!open && <button type="button" className={'mtgo' + (since != null ? ' on' : '')} disabled={since == null && !!work} onClick={() => { const go = () => meet.toggle().catch(wrong); since != null ? go() : withLuna('meet', go); }}><i />{since != null ? <Going since={since} /> : work ? T.writing(Math.round(work[1] * 100)) : T.start}{since == null && !work && !luna && <em className="mtluna">Luna</em>}</button>}
      </div>
      {open ? (
        <>
          <div className="tldays mtacts">
            {people.map(({ n, i }) => naming === i
              ? <input key={i} autoFocus className="tlday mtname" defaultValue={n} placeholder={T.nameIt} title={T.sameName} maxLength={40} onBlur={() => setNaming(null)} onKeyDown={e => { if (e.key === 'Enter') { e.preventDefault(); const v = e.currentTarget.value; setNaming(null); meet.name(open.id, i, v).then(setOpen, wrong); } }} />
              : <button key={i} type="button" className="tlday" title={`${T.nameIt}. ${T.sameName}`} onClick={() => setNaming(i)}><i className="mtdot" style={{ background: HUES[i % HUES.length] }} />{n || T.who(i + 1)}</button>)}
            <span className="sp" />
            <button type="button" className="tlkeep" disabled={busy || !open.turns.length || open.no_words} onClick={sum}>{busy ? T.summing : T.sum}</button>
            {!open.call && <button type="button" className="tlkeep" onClick={() => meet.play(open.id).catch(wrong)}>{T.play}</button>}
            <button type="button" className="tlkeep" onClick={() => meet.text(open.id).then(t => { store.copy(t); tell(T.copied); }, wrong)}>{T.copy}</button>
            <button type="button" className="tlkeep" onClick={() => meet.note(open.id).then(() => tell(T.noted), wrong)}>{T.note}</button>
            <button type="button" className={'tlkeep' + (sure ? ' on' : '')} onClick={del}>{sure ? T.delAgain : T.del}</button>
          </div>
          <div className="list tlbody mtbody" tabIndex={0}>
            {open.no_words && <p className="hnone">{T.noWords}</p>}
            {open.sum && <p className="mtsum">{open.sum}</p>}
            {spoken(open).map((t, i) => <p key={i} className="mtturn"><b style={{ color: HUES[t.who % HUES.length] }}>{t.name}</b><time>{clock(t.from / 1000)}</time><span>{t.text}</span></p>)}
            {!open.turns.length && <p className="hnone">{T.silent}</p>}
          </div>
        </>
      ) : (
        <div className="list tlbody">
          {since != null && <p className="hnone">{T.ask}</p>}
          {found && !!found.hits.length && (told ? <p className="mtsum">{told}</p> : <p className="mtask"><button type="button" className="tlkeep" disabled={busy} onClick={tellIt}>{busy ? T.telling : T.tell}</button>{found.near && T.near}</p>)}
          {found?.hits.map(h => (
            <button type="button" className="tlrow" key={`${h.id} ${h.turn}`} onClick={() => meet.get(h.id).then(setOpen, wrong)}>
              <span className="tlic"><Ic n={h.call ? 'phone' : 'mic'} sw={1.8} size={14} /></span>
              <span className="tlt">{h.text}</span>
              <span className="tls">{`${h.who} · ${day(h.at)}`}</span>
            </button>
          ))}
          {found && !found.hits.length && <p className="hnone">{T.noHit}</p>}
          {!found && shown.map(b => (
            <button type="button" className="tlrow" key={b.id} onClick={() => meet.get(b.id).then(setOpen, wrong)}>
              <span className="tlic"><Ic n={b.call ? 'phone' : 'mic'} sw={1.8} size={14} /></span>
              <span className="tlt">{b.title || b.first || T.untitled}</span>
              <span className="tls">{`${day(b.at)} · ${T.people(b.people)}`}</span>
              <span className="tlc">{clock(b.secs)}</span>
            </button>
          ))}
          {list && !list.length && since == null && <p className="hnone">{T.none}<br />{T.noneSub}</p>}
          {!found && !!list?.length && !shown.length && <p className="hnone">{T.askHow}</p>}
        </div>
      )}
      {(say || failed) && <div className="tlsay" role="status">{say || failed}</div>}
    </div>
  );
}
