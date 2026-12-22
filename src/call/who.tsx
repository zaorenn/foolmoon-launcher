// The right of the window: who one is talking to. A friend as a card, a group as the list of its people.
import { Ic } from '../ui/icons';
import { Avatar, type Conv, Face, type Member, T, wayName } from './parts';

export function Who({ x, me, when, onInfo }: { x: Conv; me: string; when: (ms: number) => string; onInfo: () => void }) {
  if (x.friend) {
    const f = x.friend;
    return (
      <aside className="whos card" aria-label={x.name}>
        <div className="banner" style={{ ['--hue' as string]: f.hue }} />
        <span className="bigav"><Face hue={f.hue} on={x.live} size={80} /><i className={x.live ? 'on' : ''} /></span>
        <div className="info">
          <b>{x.name}</b>{f.nick && f.nick !== f.name && <small>{f.name}</small>}
          <dl><dt>{x.live ? T.online : T.offline}</dt><dd>{f.blocked ? T.blocked : x.live ? `${wayName(f.live)}${f.live!.ms ? ` · ${f.live!.ms} ms` : ''}` : f.seen ? T.seen(when(f.seen)) : T.never}</dd></dl>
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
