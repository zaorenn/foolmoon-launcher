// The left of the window: whoever this PC belongs to, everybody and every group to write to.
import { Ic } from '../ui/icons';
import { useLuna } from '../ui/luna';
import { useState } from 'react';
import { ask, Avatar, brief, type CallNow, clock, type Conv, doing, doingIcon, M, type Msg, type People, RoomIcon, shortDay, type Snap, T } from './parts';
import { Mark, useHits } from './extra';

const badge = (n: number) => (n > 99 ? '99+' : n);

type Kind = 'all' | 'one' | 'room';

/** Everybody and every group to write to, whoever wrote last on top; and at the foot, how somebody new gets in. */
export function List({ convs, name, onGo, open, c, q, setQ, onFriends, memo, onMemo, onOpen, line, waits, find, menu, setMenu, canRoom, onInvite, onJoin, onRoom }: { convs: Conv[]; /** Where a message was said, and by whom. */ name: (conv: string, m: Msg) => string; onGo: (conv: string, id: string) => void; open: string; c?: CallNow | null; q: string; setQ: (q: string) => void; onFriends: () => void; memo: boolean; onMemo: () => void; onOpen: (id: string) => void; line: (x: Conv) => string; waits: number; find: React.RefObject<HTMLInputElement | null>; menu: boolean; setMenu: (f: (m: boolean) => boolean) => void; canRoom: boolean; onInvite: () => void; onJoin: () => void; onRoom: () => void }) {
  const [kind, setKind] = useState<Kind>('all');
  const rooms = convs.some(x => x.group), k = rooms ? kind : 'all', shown = convs.filter(x => k === 'all' || (k === 'room') === !!x.group);
  const hits = useHits(q, null), luna = useLuna('meet');
  const shut = (then: () => void) => () => { setMenu(() => false); then(); };
  return (
    <div className="lists isl">
      <label className="find"><Ic n="search" size={14} /><input ref={find} value={q} onChange={e => setQ(e.target.value)} onKeyDown={e => { if (e.key === 'Escape') setQ(''); if (e.key === 'Enter' && shown[0]) { onOpen(shown[0].id); setQ(''); } }} placeholder={T.search} aria-label={T.search} spellCheck={false} /></label>
      {(rooms || q) && <div className="kinds" role="group" aria-label={T.lKinds}>{([['all', T.lAll], ['one', T.lPeople], ['room', T.lRooms]] as [Kind, string][]).map(([v, name]) => <button key={v} aria-pressed={k === v} onClick={() => setKind(v)}>{name}</button>)}</div>}
      <div className="list">
        <button className={'row' + (open || memo ? '' : ' on')} aria-current={!open && !memo} onClick={onFriends}><Ic n="people" size={18} /><span>{T.friends}</span>{waits > 0 && <em>{waits}</em>}</button>
        {shown.map(x => {
          const chs = x.group?.joined ? x.group.channels ?? [] : [], inside = open.startsWith(x.id), more = chs.filter(c => c.unread).length;
          return [<button key={x.id} data-conv={x.id} data-talk={x.friend?.id} className={'who' + (x.id === open && !chs.length ? ' on' : '') + (x.unread && !x.muted ? ' new' : '') + (x.live || x.group ? '' : ' away')} aria-current={x.id === open} onClick={() => onOpen(x.id)}>
            {x.group ? <RoomIcon name={x.name} size={38} /> : <Avatar who={x.id} hue={x.friend!.hue} on={x.live} size={38} />}
            <span className="wt"><b>{x.name}{x.live && x.friend?.status?.mood && <i className="mk">{x.friend.status.mood}</i>}{x.muted && <Ic n="mute" size={12} />}</b><small>{line(x)}</small></span>
            {(c?.conv === x.id || !!x.group?.going) && <i className="incl"><Ic n="vol" sw={2} size={14} /></i>}
            {x.unread > 0 ? <em>{badge(x.unread)}</em> : x.group && !x.group.joined && <em>!</em>}
          </button>, ...(chs.length && (inside || more) ? [{ id: x.id, name: M.general, quiet: false, unread: 0, going: 0 }, ...chs].filter(c => inside || c.unread).map(c => (
            <button key={c.id + '#'} data-conv={c.id} className={'chan' + (c.id === open ? ' on' : '') + (c.unread && !x.muted ? ' new' : '')} aria-current={c.id === open} onClick={() => onOpen(c.id)}><Ic n={c.quiet ? 'bell' : 'hash'} size={14} /><span>{c.name}</span>{!!c.going && <i className="incl"><Ic n="vol" sw={2} size={13} /></i>}{c.unread > 0 && <em>{badge(c.unread)}</em>}</button>
          )) : [])];
        })}
        {hits && hits.length > 0 && <><h2>{M.inMsgs}</h2>{hits.slice(0, 40).map(h => <button key={h.conv + h.msg.id} className="skr" onClick={() => { onGo(h.conv, h.msg.id); setQ(''); }}><span><b>{name(h.conv, h.msg)}</b><time>{shortDay(h.msg.at)} {clock(h.msg.at)}</time></span><span className="skt"><Mark text={brief(h.msg)} words={q} /></span></button>)}</>}
        {!shown.length && !hits?.length && <p className="none">{q.trim() ? T.noMatch : T.noFriends}</p>}
      </div>
      <button className={'row memr' + (memo ? ' on' : '')} aria-current={memo} onClick={onMemo}><Ic n="past" size={18} /><span>{M.memo}</span>{!luna && <small>Luna</small>}</button>
      <span className="addw" onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setMenu(() => false); }}>
        <button className="row plus" title={T.add} aria-expanded={menu} onClick={() => setMenu(m => !m)}><Ic n="plus" sw={2} size={18} /><span>{T.add}</span></button>
        {menu && <span className="menu" role="menu">
          <button role="menuitem" autoFocus onClick={shut(onInvite)}><Ic n="send" size={15} />{T.addFriend}</button>
          <button role="menuitem" onClick={shut(onJoin)}><Ic n="key" size={15} />{T.useCode}</button>
          <button role="menuitem" disabled={!canRoom} onClick={shut(onRoom)}><Ic n="people" size={15} />{T.newRoom}</button>
        </span>}
      </span>
    </div>
  );
}

export function Me({ me, online, mic, deaf, onMic, onDeaf, onMood, onSetup }: { onSetup: () => void; onMood: () => void; me: NonNullable<Snap['me']>; online: boolean; mic: boolean; deaf: boolean; onMic: () => void; onDeaf: () => void }) {
  return (
    <div className="meb isl" data-talk={me.id}>
      <button className="mewho" onClick={onMood} title={T.mTitle} aria-label={T.mTitle}><Avatar who={me.id} hue={me.hue} on={online && !me.unseen} /><span className="wt"><b>{me.name}{me.status?.mood && <i className="mk">{me.status.mood}</i>}</b><small>{doingIcon(me.status) && <Ic n={doingIcon(me.status)} size={11} />}{me.unseen ? M.unseenNow : doing(me.status) || (online ? T.online : T.joining)}</small></span></button>
      <button className={'sb' + (mic ? '' : ' off')} aria-pressed={mic} title={mic ? T.micOff : T.micOn} aria-label={mic ? T.micOff : T.micOn} onClick={onMic}><Ic n={mic ? 'mic' : 'micoff'} size={18} /></button>
      <button className={'sb' + (deaf ? ' off' : '')} aria-pressed={!deaf} title={deaf ? T.deafOff : T.deafOn} aria-label={deaf ? T.deafOff : T.deafOn} onClick={onDeaf}><Ic n={deaf ? 'phonesoff' : 'phones'} size={18} /></button>
      <button className="sb" title={T.settings} aria-label={T.settings} onClick={onSetup}><Ic n="tune" size={18} /></button>
    </div>
  );
}

export const stopWaiting = (id: string) => ask({ do: 'join-cancel', id }).catch(() => {});
