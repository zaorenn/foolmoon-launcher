// The right of the window: who one is talking to. A friend as a card, a group as the list of its people.
import { Ic } from '../ui/icons';
import { Avatar, type Conv, doing, Face, type Hearing, type Member, say, T, wayName } from './parts';
import { sit } from './gift';
import { Cover } from './profile';
import { Effect } from './effects';
import { Duo, hearLine, listen } from './hear';

export function Who({ x, me, hue, hearing, when, onInfo, onPool, onBad }: { hue: number; hearing: Hearing; onBad: (t: string) => void; x: Conv; me: string; when: (ms: number) => string; onInfo: () => void; onPool: () => void }) {
  if (x.friend) {
    const f = x.friend, st = x.live ? f.status : null, song = st?.doing?.kind === 'music' ? st.doing : null, mine = hearing.along?.who.id === f.id ? hearing.along : null, quiet = st?.doing?.kind === 'focus' && (st.doing.until ?? 0) > Date.now() ? st.doing : null;
    return (
      <aside className={'whos card' + (f.look?.hue2 != null ? ' tint' : '')} style={{ ['--hue' as string]: f.hue, ['--hue2' as string]: f.look?.hue2 ?? f.hue }} aria-label={x.name}>
        <Cover of={f.id} hue={f.hue} />
        <Effect key={f.id + f.look?.effect} kind={f.look?.effect} />
        <span className="bigav"><Face who={f.id} hue={f.hue} on={x.live} size={80} /><i className={x.live ? 'on' : ''} />{st?.mood && <em key={st.mood}>{st.mood}</em>}</span>
        <div className="info">
          <b>{x.name}</b>{f.nick && f.nick !== f.name && <small>{f.name}</small>}
          {f.look?.about && <p className="abt">{f.look.about}</p>}
          {st?.line && <p className="stl">{st.line}</p>}
          {mine ? <div className="now both"><Duo hues={[f.hue, hue]} still={mine.state !== 'playing'} size={30} /><span><b>{T.hWith(x.name)}</b><small role="status">{hearLine(mine)}</small></span><button className="act" onClick={() => listen(f.id, false).catch(() => {})}>{T.hLeave}</button></div>
            : song && <div className="now tune"><Ic n="note" size={16} /><span><b title={song.a}>{song.a}</b>{song.b && <small>{song.b}</small>}</span><button className="act" title={T.hearSub} onClick={() => listen(f.id).catch(e => onBad(say(e)))}><Ic n="phones" size={14} />{T.hear}</button></div>}
          {quiet && <div className="now"><Ic n="timer" size={16} /><span><b>{doing(st)}</b><small>{T.sitSub}</small></span><button className="act" onClick={() => sit(quiet.until!).catch(() => {})}>{T.gJoin}</button></div>}
          <dl><dt>{x.live ? T.online : T.offline}</dt><dd>{f.blocked ? T.blocked : x.live ? `${wayName(f.live)}${f.live!.ms ? ` · ${f.live!.ms} ms` : ''}` : f.seen ? T.seen(when(f.seen)) : T.never}</dd></dl>
          <button className="act" onClick={onPool}><Ic n="box" size={15} />{T.poolOf}{!!f.pool?.n && <em>{f.pool.n}</em>}</button>
          <button className="act" onClick={onInfo}><Ic n="shield" size={15} />{T.check}</button>
          <button className="act" onClick={onInfo}><Ic n="tune" size={15} />{T.details}</button>
        </div>
      </aside>
    );
  }
  const g = x.group!, here = (m: Member) => m.id === me || !!m.live;
  const part = (title: string, list: Member[]) => list.length > 0 && <>
    <h2>{T.count(title, list.length)}</h2>
    {list.map(m => <div key={m.id} className={'mem' + (here(m) ? '' : ' away')}><Avatar who={m.id} hue={m.hue} on={here(m)} /><span className="wt"><b>{m.name}{m.id === g.owner && <span className="crown" title={T.owner}><Ic n="crown" size={14} /></span>}</b>{!m.joined && <small>{T.invited}</small>}</span></div>)}
  </>;
  return (
    <aside className="whos" aria-label={T.groups}>
      {part(T.online, g.members.filter(here))}
      {part(T.offline, g.members.filter(m => !here(m)))}
      <button className="act" onClick={onInfo}><Ic n="tune" size={15} />{T.details}</button>
    </aside>
  );
}
