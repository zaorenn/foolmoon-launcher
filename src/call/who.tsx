// The right of the window: who one is talking to. A friend as a card, a group as the list of its people.
import { Ic } from '../ui/icons';
import { invoke } from '@tauri-apps/api/core';
import { Avatar, type Conv, doing, Face, type Member, T, wayName } from './parts';
import { sit } from './gift';

export function Who({ x, me, when, onInfo, onPool }: { x: Conv; me: string; when: (ms: number) => string; onInfo: () => void; onPool: () => void }) {
  if (x.friend) {
    const f = x.friend, st = x.live ? f.status : null, song = st?.doing?.kind === 'music' ? st.doing : null, quiet = st?.doing?.kind === 'focus' && (st.doing.until ?? 0) > Date.now() ? st.doing : null;
    return (
      <aside className="whos card" aria-label={x.name}>
        <div className="banner" style={{ ['--hue' as string]: f.hue }} />
        <span className="bigav"><Face hue={f.hue} on={x.live} size={80} /><i className={x.live ? 'on' : ''} />{st?.mood && <em key={st.mood}>{st.mood}</em>}</span>
        <div className="info">
          <b>{x.name}</b>{f.nick && f.nick !== f.name && <small>{f.name}</small>}
          {st?.line && <p className="stl">{st.line}</p>}
          {song && <div className="now"><Ic n="note" size={16} /><span><b>{song.a}</b>{song.b && <small>{song.b}</small>}</span><button className="act" title={T.hearSub} onClick={() => invoke('open_link', { target: 'https://www.youtube.com/results?search_query=' + encodeURIComponent([song.b, song.a].filter(Boolean).join(' ')) }).catch(() => {})}>{T.hear}</button></div>}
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
    {list.map(m => <div key={m.id} className={'mem' + (here(m) ? '' : ' away')}><Avatar hue={m.hue} on={here(m)} /><span className="wt"><b>{m.name}{m.id === g.owner && <span className="crown" title={T.owner}><Ic n="crown" size={14} /></span>}</b>{!m.joined && <small>{T.invited}</small>}</span></div>)}
  </>;
  return (
    <aside className="whos" aria-label={T.groups}>
      {part(T.online, g.members.filter(here))}
      {part(T.offline, g.members.filter(m => !here(m)))}
      <button className="act" onClick={onInfo}><Ic n="tune" size={15} />{T.details}</button>
    </aside>
  );
}
