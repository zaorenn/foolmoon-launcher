// How one is, for friends to see: a sign, a line, for how long, and whether they may see what plays.
import { useState } from 'react';
import { Ic } from '../ui/icons';
import { ask, Face, M, say, type Snap, T } from './parts';
import { SheetBox } from './sheets';

const MOODS = ['☕', '🎧', '🎮', '📚', '💻', '🌙', '🍿', '🏃', '✈️', '🤒', '🎉', '💭'];
const HOUR = 3600_000;
export function Mood({ snap, onClose }: { snap: Snap; onClose: () => void }) {
  const me = snap.me!, was = me.status ?? {};
  const [mood, setMood] = useState(was.mood ?? '');
  const [line, setLine] = useState(was.line ?? '');
  const [long, setLong] = useState<'on' | 'hour' | 'day'>('on');
  const [share, setShare] = useState(snap.share ?? { music: false, focus: false, play: false });
  const [unseen, setUnseen] = useState(!!me.unseen);
  const [quiet, setQuiet] = useState(!!me.quietRead);
  const [bad, setBad] = useState('');
  const until = () => { if (long === 'on') return 0; if (long === 'hour') return Date.now() + HOUR; const d = new Date(); d.setHours(24, 0, 0, 0); return d.getTime(); };
  const go = (e: React.FormEvent) => {
    e.preventDefault();
    ask({ do: 'status', mood, line, until: mood || line.trim() ? until() : 0 }).then(() => ask({ do: 'share', ...share })).then(() => (unseen !== !!me.unseen ? ask({ do: 'unseen', on: unseen }) : null)).then(() => (quiet !== !!me.quietRead ? ask({ do: 'quiet-read', on: quiet }) : null)).then(onClose, x => setBad(say(x)));
  };
  const box = (k: 'music' | 'focus' | 'play', title: string, sub: string, icon: string) => (
    <button type="button" role="checkbox" aria-checked={share[k]} className={'shr' + (share[k] ? ' on' : '')} onClick={() => setShare(s => ({ ...s, [k]: !s[k] }))}><Ic n={icon} size={18} /><span><b>{title}</b><small>{sub}</small></span><i>{share[k] && <Ic n="check" sw={2.6} size={12} />}</i></button>
  );
  return (
    <SheetBox title={T.mTitle} onClose={onClose}>
      <form onSubmit={go} className="mood">
        <div className="mprev"><span className="bigav"><Face who={me.id} hue={me.hue} on size={64} />{mood && <em key={mood}>{mood}</em>}</span><span><b>{me.name}</b><small>{line.trim() || T.mHow}</small></span></div>
        <div className="moods" role="radiogroup" aria-label={T.mTitle}>{MOODS.map(m => <button key={m} type="button" role="radio" aria-checked={mood === m} className={mood === m ? 'on' : ''} onClick={() => setMood(mood === m ? '' : m)}>{m}</button>)}</div>
        <input className="mline" value={line} maxLength={80} placeholder={T.mHow} aria-label={T.mHow} onChange={e => setLine(e.target.value)} />
        <div className="mlong" role="radiogroup" aria-label={T.mLong}>{([['on', T.mOn], ['hour', T.mHour], ['day', T.mDay]] as const).map(([k, t]) => <button key={k} type="button" role="radio" aria-checked={long === k} className={long === k ? 'on' : ''} onClick={() => setLong(k)}>{t}</button>)}</div>
        {box('music', T.mMusic, T.mMusicSub, 'note')}
        {box('play', T.mPlay, T.mPlaySub, 'play')}
        {box('focus', T.mFocus, T.mFocusSub, 'timer')}
        <button type="button" role="checkbox" aria-checked={unseen} className={'shr' + (unseen ? ' on' : '')} onClick={() => setUnseen(u => !u)}><Ic n="hide" size={18} /><span><b>{M.unseen}</b><small>{M.unseenSub}</small></span><i>{unseen && <Ic n="check" sw={2.6} size={12} />}</i></button>
        <button type="button" role="checkbox" aria-checked={!quiet} className={'shr' + (quiet ? '' : ' on')} onClick={() => setQuiet(q => !q)}><Ic n="check" size={18} /><span><b>{M.readTold}</b><small>{M.readToldSub}</small></span><i>{!quiet && <Ic n="check" sw={2.6} size={12} />}</i></button>
        {bad && <p className="bad" role="alert">{bad}</p>}
        <footer>{(was.mood || was.line) && <button type="button" className="act" onClick={() => { ask({ do: 'status', mood: '', line: '', until: 0 }).then(onClose, x => setBad(say(x))); }}>{T.mClear}</button>}<span className="grow" /><button className="act main">{T.save}</button></footer>
      </form>
    </SheetBox>
  );
}
