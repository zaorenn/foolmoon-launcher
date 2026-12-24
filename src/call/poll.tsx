// A question to a conversation, with a few answers to press. It travels as a gift (side.rs); a vote is one's own sign on it, so
// it arrives, waits for who is away and is taken back like any other.
import { useRef, useState } from 'react';
import { Ic } from '../ui/icons';
import { ask, type Gift, say, T } from './parts';
import { answers, line, MOST, packed, SIGNS, votes } from './given';
import { SheetBox } from './sheets';
import './poll.css';

export function PollCard({ g, conv, id, me, react, name }: { g: Gift; conv: string; id: string; me: string; react?: Record<string, string>; name: (id: string) => string }) {
  const l = answers(g.code), v = votes(l.length, react), all = v.reduce((n, x) => n + x.length, 0), top = Math.max(1, ...v.map(x => x.length));
  if (!l.length) return <span className="gf-bad"><Ic n="alert" size={18} />{T.gBad}</span>;
  return (
    <div className="gift g-poll" role="group" aria-label={`${T.gPoll}: ${g.name}`}>
      <span className="gf-t"><small>{T.gPoll}</small><b title={g.name}>{g.name}</b></span>
      {l.map((a, i) => {
        const mine = v[i].includes(me), part = all ? v[i].length / all : 0;
        return (
          <button key={i} type="button" className={'pans' + (mine ? ' on' : '')} aria-pressed={mine} title={v[i].map(w => (w === me ? T.you : name(w))).join(', ')} onClick={() => ask({ do: 'react', conv, id, emoji: mine ? '' : SIGNS[i] }).catch(() => {})}>
            <i style={{ transform: `scaleX(${part})` }} className={v[i].length === top && all ? 'top' : ''} />
            <span className="po">{mine && <Ic n="check" sw={3} size={11} />}</span><b>{a}</b><small>{v[i].length > 0 && v[i].length}</small>
          </button>
        );
      })}
      <small className="pall">{T.plVotes(all)}</small>
    </div>
  );
}

export function PollNew({ conv, onClose }: { conv: string; onClose: () => void }) {
  const [q, setQ] = useState('');
  const [l, setL] = useState(['', '', '']);
  const [bad, setBad] = useState('');
  const box = useRef<HTMLFormElement>(null);
  const put = (i: number, v: string) => setL(o => { const n = o.map((x, k) => (k === i ? v : x)); return n.length < MOST && n[n.length - 1].trim() ? [...n, ''] : n; });
  const ready = !!q.trim() && new Set(l.map(line).filter(Boolean)).size > 1;
  const go = () => { if (ready) ask({ do: 'give', conv, kind: 'poll', name: q.trim(), code: packed([...new Set(l.map(line).filter(Boolean))]) }).then(onClose, e => setBad(say(e))); };
  return (
    <SheetBox title={T.plNew} onClose={onClose}>
      <form className="pnew" ref={box} onSubmit={e => { e.preventDefault(); go(); }}>
        <input autoFocus value={q} maxLength={80} placeholder={T.plAsk} aria-label={T.plAsk} onChange={e => setQ(e.target.value)} />
        {l.map((a, i) => <input key={i} value={a} maxLength={60} placeholder={T.plAnswer(i + 1)} aria-label={T.plAnswer(i + 1)} onChange={e => put(i, e.target.value)}
          onKeyDown={e => { if (e.key === 'Enter' && i < l.length - 1) { e.preventDefault(); box.current?.querySelectorAll('input')[i + 2]?.focus(); } }} />)}
        {bad && <p className="bad" role="alert">{bad}</p>}
        <button className="act ok" disabled={!ready}>{T.plGo}</button>
      </form>
    </SheetBox>
  );
}
