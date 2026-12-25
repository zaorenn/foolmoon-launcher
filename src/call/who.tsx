// The right of the window: who one is talking to, what plays there, the pictures sent, and what is a press away. Each is a card of
// its own; which of them stand there and in which order is chosen in dress.tsx.
import { Fragment } from 'react';
import { Ic } from '../ui/icons';
import { Avatar, type Conv, doing, Face, type Hearing, type Member, type Msg, say, T, wayName } from './parts';
import { sit } from './gift';
import { Cover } from './profile';
import { Effect } from './effects';
import { Name, Worn } from './tags';
import { Duo, hearLine, listen } from './hear';
import { LOOKS, Pic } from './message';
import type { Arrange, Card } from './arrange';

export function Who({ x, me, hue, hearing, when, msgs, arr, onInfo, onPool, onBad, onDress }: { msgs: Msg[]; arr: Arrange; onDress: () => void; hue: number; hearing: Hearing; onBad: (t: string) => void; x: Conv; me: string; when: (ms: number) => string; onInfo: () => void; onPool: () => void }) {
  const f = x.friend, g = x.group, st = f && x.live ? f.status : null;
  const song = st?.doing?.kind === 'music' ? st.doing : null, mine = f && hearing.along?.who.id === f.id ? hearing.along : null, quiet = st?.doing?.kind === 'focus' && (st.doing.until ?? 0) > Date.now() ? st.doing : null;
  const here = (m: Member) => m.id === me || !!m.live;
  const part = (title: string, list: Member[]) => list.length > 0 && <>
    <h2>{T.count(title, list.length)}</h2>
    {list.map(m => <div key={m.id} className={'mem' + (here(m) ? '' : ' away')}><Avatar who={m.id} hue={m.hue} on={here(m)} /><span className="wt"><b>{m.name}{m.id === g!.owner && <span className="crown" title={T.owner}><Ic n="crown" size={14} /></span>}</b>{!m.joined && <small>{T.invited}</small>}</span></div>)}
  </>;
  // what is on this PC of the pictures sent here, the newest first
  const pics = msgs.filter(m => m.file?.path && !m.gone && LOOKS.test(m.file.name) && (!m.from || m.file.way === 'done')).slice(-6).reverse();
  const cards: Record<Card, () => React.ReactNode> = {
    who: () => f ? (
      <section className={'isl card' + (f.look?.hue2 != null ? ' tint' : '')} style={{ ['--hue' as string]: f.hue, ['--hue2' as string]: f.look?.hue2 ?? f.hue }}>
        <Cover of={f.id} hue={f.hue} />
        <Effect key={f.id + f.look?.effect} kind={f.look?.effect} />
        <span className="bigav"><Face who={f.id} hue={f.hue} on={x.live} size={72} /><i className={x.live ? 'on' : ''} />{st?.mood && <em key={st.mood}>{st.mood}</em>}</span>
        <div className="info">
          <Name who={f.id} hue={f.hue}>{x.name}</Name>{f.nick && f.nick !== f.name && <small>{f.name}</small>}
          <small>{f.blocked ? T.blocked : x.live ? `${wayName(f.live)}${f.live!.ms ? ` · ${f.live!.ms} ms` : ''}` : f.seen ? T.seen(when(f.seen)) : T.never}</small>
          <Worn look={f.look} />
          {f.look?.about && <p className="abt">{f.look.about}</p>}
          {st?.line && <p className="stl">{st.line}</p>}
        </div>
      </section>
    ) : <section className="isl mems">{part(T.online, g!.members.filter(here))}{part(T.offline, g!.members.filter(m => !here(m)))}</section>,
    music: () => f && (mine || song || quiet) ? <section className="isl pad">
      {mine ? <div className="now both"><Duo hues={[f.hue, hue]} still={mine.state !== 'playing'} size={30} /><span><b>{T.hWith(x.name)}</b><small role="status">{hearLine(mine)}</small></span><button className="act" onClick={() => listen(f.id, false).catch(() => {})}>{T.hLeave}</button></div>
        : song && <div className="now tune"><Ic n="note" size={16} /><span><b title={song.a}>{song.a}</b>{song.b && <small>{song.b}</small>}</span><button className="act" title={T.hearSub} onClick={() => listen(f.id).catch(e => onBad(say(e)))}><Ic n="phones" size={14} />{T.hear}</button></div>}
      {quiet && <div className="now"><Ic n="timer" size={16} /><span><b>{doing(st)}</b><small>{T.sitSub}</small></span><button className="act" onClick={() => sit(quiet.until!).catch(() => {})}>{T.gJoin}</button></div>}
    </section> : null,
    photos: () => pics.length ? <section className="isl pad"><h3>{T.photos}</h3><div className={'pics n' + Math.min(pics.length, 3)}>{pics.map(m => <Pic key={m.id} path={m.file!.path!} name={m.file!.name} />)}</div></section> : null,
    tools: () => <section className="isl pad tools">
      <button className="row" onClick={onPool}><Ic n="box" size={16} /><span>{T.poolOf}</span>{!!(f ?? g)?.pool?.n && <small>{(f ?? g)!.pool!.n}</small>}</button>
      {f && <button className="row" onClick={onInfo}><Ic n="shield" size={16} /><span>{T.check}</span></button>}
      <button className="row" onClick={onInfo}><Ic n="tune" size={16} /><span>{T.details}</span></button>
      <button className="row" onClick={onDress}><Ic n="palette" size={16} /><span>{T.aOpen}</span></button>
    </section>,
  };
  return <aside className="whos" aria-label={f ? x.name : T.groups}>{arr.cards.filter(c => !arr.off.includes(c)).map(c => <Fragment key={c}>{cards[c]()}</Fragment>)}</aside>;
}
