// The left of the window: the groups down the edge, then the friends to write to or the rooms of
// the group that is open, and at the foot whoever this PC belongs to, with the call that goes on.
import { Ic } from '../ui/icons';
import LOGO from '../../crates/foolmoon-core/kit/icons/mooncall.svg';
import { ask, Avatar, type CallNow, type Conv, doing, doingIcon, type People, RoomIcon, type Snap, T } from './parts';
import { Ping } from './ping';
import { LINE, type Call } from './rtc';

const badge = (n: number) => (n > 99 ? '99+' : n);

export function Rail({ convs, open, home, c, onHome, onOpen, menu, setMenu, onInvite, onJoin, onRoom, canRoom }: { convs: Conv[]; open: string; home: boolean; c?: CallNow | null; onHome: () => void; onOpen: (id: string) => void; menu: boolean; setMenu: (f: (m: boolean) => boolean) => void; onInvite: () => void; onJoin: () => void; onRoom: () => void; canRoom: boolean }) {
  const shut = (then: () => void) => () => { setMenu(() => false); then(); };
  const one = (x: Conv) => (
    <button key={x.id} data-conv={x.id} className={'rl' + (x.id === open ? ' on' : '') + (x.unread && !x.muted ? ' new' : '')} aria-label={x.name} title={x.name} aria-current={x.id === open} onClick={() => onOpen(x.id)}>
      {x.group ? <RoomIcon name={x.name} /> : <Avatar who={x.id} hue={x.friend!.hue} on={x.live} size={48} />}
      {x.unread > 0 && !x.muted ? <em>{badge(x.unread)}</em> : x.group && !x.group.joined ? <em>!</em> : (c?.conv === x.id || !!x.group?.going) && <em className="inc"><Ic n="vol" sw={2.2} size={11} /></em>}
    </button>
  );
  return (
    <nav className="rail" aria-label={T.groups}>
      <button className={'rl home' + (home ? ' on' : '')} aria-label={T.friends} title={T.friends} aria-current={home} onClick={onHome}><span className="room"><img src={LOGO} width={34} height={34} alt="" draggable={false} /></span></button>
      {convs.filter(x => x.friend && x.unread > 0 && !x.muted).map(one)}
      <i className="cut" />
      {convs.filter(x => x.group).sort((a, b) => a.name.localeCompare(b.name)).map(one)}
      <span className="addw" onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setMenu(() => false); }}>
        <button className="rl plus" aria-label={T.add} title={T.add} aria-expanded={menu} onClick={() => setMenu(m => !m)}><span className="room"><Ic n="plus" sw={2} size={22} /></span></button>
        {menu && <span className="menu" role="menu">
          <button role="menuitem" autoFocus onClick={shut(onInvite)}><Ic n="send" size={15} />{T.addFriend}</button>
          <button role="menuitem" onClick={shut(onJoin)}><Ic n="key" size={15} />{T.useCode}</button>
          <button role="menuitem" disabled={!canRoom} onClick={shut(onRoom)}><Ic n="people" size={15} />{T.newRoom}</button>
        </span>}
      </span>
    </nav>
  );
}

/** Friends to write to, the one written to last on top. */
export function Home({ convs, open, q, setQ, onFriends, onOpen, line, waits, find }: { convs: Conv[]; open: string; q: string; setQ: (q: string) => void; onFriends: () => void; onOpen: (id: string) => void; line: (x: Conv) => string; waits: number; find: React.RefObject<HTMLInputElement | null> }) {
  return <>
    <div className="side-top"><label className="find"><Ic n="search" size={14} /><input ref={find} value={q} onChange={e => setQ(e.target.value)} onKeyDown={e => { if (e.key === 'Escape') setQ(''); if (e.key === 'Enter' && convs[0]) { onOpen(convs[0].id); setQ(''); } }} placeholder={T.find} aria-label={T.find} spellCheck={false} /></label></div>
    <div className="list">
      <button className={'row' + (open ? '' : ' on')} aria-current={!open} onClick={onFriends}><Ic n="people" size={20} /><span>{T.friends}</span>{waits > 0 && <em>{waits}</em>}</button>
      <h2>{T.dms}</h2>
      {convs.map(x => (
        <button key={x.id} data-conv={x.id} data-talk={x.friend?.id} className={'who' + (x.id === open ? ' on' : '') + (x.unread && !x.muted ? ' new' : '') + (x.live || x.group ? '' : ' away')} aria-current={x.id === open} onClick={() => onOpen(x.id)}>
          {x.group ? <RoomIcon name={x.name} size={32} /> : <Avatar who={x.id} hue={x.friend!.hue} on={x.live} />}
          <span className="wt"><b>{x.name}{x.live && x.friend?.status?.mood && <i className="mk">{x.friend.status.mood}</i>}{x.muted && <Ic n="mute" size={12} />}</b><small>{line(x)}</small></span>
          {x.unread > 0 && <em>{badge(x.unread)}</em>}
        </button>
      ))}
      {!convs.length && <p className="none">{q.trim() ? T.noMatch : T.noFriends}</p>}
    </div>
  </>;
}

/** What a group has: a place to write, and a place to talk that is walked into. */
export function Room({ x, c, me, people, pool, onPool, onTop, onVoice }: { x: Conv; c?: CallNow | null; me: string; people: People; pool: boolean; onPool: (v: boolean) => void; onTop: () => void; onVoice: () => void }) {
  const g = x.group!, mine = c?.conv === x.id, n = mine ? c.peers.length + 1 : g.going ?? 0;
  return <>
    <button className="roomtop" onClick={onTop} title={T.details}><b>{x.name}</b><Ic n="chevd" sw={2} size={16} /></button>
    <div className="list">
      <h2>{T.textRooms}</h2>
      <button className={'row' + (pool ? '' : ' on')} aria-current={!pool} onClick={() => onPool(false)}><Ic n="hash" size={18} /><span>{T.general}</span>{x.muted && <Ic n="mute" size={14} />}</button>
      <button className={'row' + (pool ? ' on' : '')} aria-current={pool} onClick={() => onPool(true)}><Ic n="box" size={18} /><span>{T.pool}</span>{!!g.pool?.new && <em>{badge(g.pool.new)}</em>}</button>
      <h2>{T.voiceRooms}</h2>
      <button className={'row' + (mine ? ' in' : '')} disabled={!g.joined || mine} title={mine ? undefined : g.going ? T.comeIn : T.call} onClick={onVoice}><Ic n="vol" size={18} /><span>{T.voice}</span></button>
      {mine ? [me, ...c.peers].map(id => <div key={id} className="invoice" data-talk={id}><Avatar who={id} hue={people.get(id)?.hue ?? 0} on size={24} /><span>{people.get(id)?.name ?? '?'}</span></div>) : n > 0 && <button className="invoice go" onClick={onVoice}><Ic n="people" size={15} /><span>{T.inside(n)}</span><b>{T.comeIn}</b></button>}
    </div>
  </>;
}

/** The call that goes on, wherever else in the window one is. */
export function Voice({ call, people, name, waits, onShow, onLeave }: { call: Call; people: People; name: string; waits: boolean; onShow: () => void; onLeave: () => void }) {
  const cam = !!call.mine[LINE.CAM], scr = !!call.mine[LINE.SCREEN];
  return (
    <div className="voice">
      <div className="v1"><button onClick={onShow} title={T.showCall}><b className={waits ? 'wait' : ''}><Ic n="talk" sw={2} size={15} />{waits ? T.connecting : T.voiceOn}</b><small>{name}</small></button><Ping call={call} people={people} /><button className="sb bad" title={T.leave} aria-label={T.leave} onClick={onLeave}><Ic n="hang" size={19} /></button></div>
      <div className="v2">
        <button className={cam ? 'on' : ''} aria-pressed={cam} title={cam ? T.camOff : T.camOn} aria-label={cam ? T.camOff : T.camOn} onClick={() => call.cam(!cam)}><Ic n="cam" size={18} /></button>
        <button className={scr ? 'on' : ''} aria-pressed={scr} title={scr ? T.scrOff : T.scrOn} aria-label={scr ? T.scrOff : T.scrOn} onClick={() => call.screen(!scr)}><Ic n="screen" size={18} /></button>
      </div>
    </div>
  );
}

export function Me({ me, online, mic, deaf, onMic, onDeaf, onMood, onSetup }: { onSetup: () => void; onMood: () => void; me: NonNullable<Snap['me']>; online: boolean; mic: boolean; deaf: boolean; onMic: () => void; onDeaf: () => void }) {
  return (
    <div className="meb" data-talk={me.id}>
      <button className="mewho" onClick={onMood} title={T.mTitle} aria-label={T.mTitle}><Avatar who={me.id} hue={me.hue} on={online} /><span className="wt"><b>{me.name}{me.status?.mood && <i className="mk">{me.status.mood}</i>}</b><small>{doingIcon(me.status) && <Ic n={doingIcon(me.status)} size={11} />}{doing(me.status) || (online ? T.online : T.joining)}</small></span></button>
      <button className={'sb' + (mic ? '' : ' off')} aria-pressed={mic} title={mic ? T.micOff : T.micOn} aria-label={mic ? T.micOff : T.micOn} onClick={onMic}><Ic n={mic ? 'mic' : 'micoff'} size={18} /></button>
      <button className={'sb' + (deaf ? ' off' : '')} aria-pressed={!deaf} title={deaf ? T.deafOff : T.deafOn} aria-label={deaf ? T.deafOff : T.deafOn} onClick={onDeaf}><Ic n={deaf ? 'phonesoff' : 'phones'} size={18} /></button>
      <button className="sb" title={T.settings} aria-label={T.settings} onClick={onSetup}><Ic n="tune" size={18} /></button>
    </div>
  );
}

export const stopWaiting = (id: string) => ask({ do: 'join-cancel', id }).catch(() => {});
