// Friends: who is there, who there is, what still waits, and how somebody new gets in.
import { useState } from 'react';
import { Ic } from '../ui/icons';
import { loose } from '../ui/text';
import { ask, Avatar, clock, type Conv, doing, doingIcon, RoomIcon, say, shortDay, type Snap, T, wayName } from './parts';
import { stopWaiting } from './side';
import { Push } from './push';
import { Asks, ByName, useAsks } from './people';

export type Tab = 'on' | 'all' | 'wait' | 'add';

export function Friends({ snap, convs, tab, setTab, onOpen, onCall, onInfo, when }: { snap: Snap; convs: Conv[]; tab: Tab; setTab: (t: Tab) => void; onOpen: (id: string) => void; onCall: (id: string) => void; onInfo: (id: string) => void; when: (ms: number) => string }) {
  const [q, setQ] = useState('');
  const want = useAsks();
  const all = convs.filter(x => x.friend).sort((a, b) => a.name.localeCompare(b.name));
  const asks = convs.filter(x => x.group && !x.group.joined);
  const waits = want.list.length + asks.length + (snap.waiting?.length ?? 0) + (snap.invites?.length ?? 0);
  const f = loose(q.trim()), list = all.filter(x => (tab === 'all' || x.live) && (!f || loose(x.name).includes(f)));
  const tabs: [Tab, string][] = [['on', T.tabOn], ['all', T.tabAll], ['wait', T.tabWait]];
  return <>
    <header>
      <Ic n="people" size={22} /><b className="ht">{T.friends}</b><i className="vl" />
      <div className="tabs" role="tablist" aria-label={T.friends}>
        {tabs.map(([k, name]) => <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? 'on' : ''} onClick={() => setTab(k)}>{name}{k === 'wait' && waits > 0 && <em>{waits}</em>}</button>)}
        <button role="tab" aria-selected={tab === 'add'} className={'new' + (tab === 'add' ? ' on' : '')} onClick={() => setTab('add')}>{T.tabAdd}</button>
      </div>
    </header>
    <div className="fpage" role="tabpanel">
      {tab === 'add' ? <Add snap={snap} /> : tab === 'wait' ? (
        <div className="flist">
          <h2>{T.count(T.tabWait, waits)}</h2>
          <Asks {...want} />
          {asks.map(x => <div className="fr" key={x.id}><RoomIcon name={x.name} size={36} /><span className="wt"><b>{x.name}</b><small>{T.asks}</small></span><button className="act" onClick={() => onOpen(x.id)}>{T.details}</button></div>)}
          {snap.waiting?.map(w => <div className="fr" key={w.id}><Avatar hue={0} on={false} size={36} /><span className="wt"><b>{T.waiting}</b><small>{T.until(`${shortDay(w.until)} ${clock(w.until)}`)}</small></span><button className="rnd" title={T.stopWaiting} aria-label={T.stopWaiting} onClick={() => stopWaiting(w.id)}><Ic n="x" sw={2} size={16} /></button></div>)}
          {snap.invites?.map(i => <div className="fr" key={i.code}><span className="rnd still"><Ic n="key" size={17} /></span><span className="wt"><b className="mono">{i.code}</b><small>{T.until(`${shortDay(i.until)} ${clock(i.until)}`)}</small></span><button className="rnd" title={T.drop} aria-label={T.drop} onClick={() => ask({ do: 'invite-cancel', code: i.code }).catch(() => {})}><Ic n="x" sw={2} size={16} /></button></div>)}
          {!waits && <p className="nobody">{T.noneWait}</p>}
        </div>
      ) : !all.length ? (
        <div className="nobody big"><Ic n="people" size={64} sw={1.2} /><b>{T.noneTitle}</b><p>{T.noneSub}</p><button className="act main" onClick={() => setTab('add')}>{T.tabAdd}</button></div>
      ) : (
        <div className="flist">
          <label className="find wide"><Ic n="search" size={16} /><input value={q} onChange={e => setQ(e.target.value)} placeholder={T.search} aria-label={T.search} spellCheck={false} /></label>
          <h2>{T.count(tab === 'on' ? T.tabOn : T.tabAll, list.length)}</h2>
          {list.map(x => (
            <div className="fr" key={x.id}>
              <button className="open" onClick={() => onOpen(x.id)}><Avatar who={x.id} hue={x.friend!.hue} on={x.live} size={36} /><span className="wt"><b>{x.name}{x.live && x.friend!.status?.mood && <i className="mk">{x.friend!.status!.mood}</i>}{x.muted && <Ic n="mute" size={12} />}</b><small>{x.live && doingIcon(x.friend!.status) && <Ic n={doingIcon(x.friend!.status)} size={12} />}{x.friend!.blocked ? T.blocked : x.live ? doing(x.friend!.status) || wayName(x.friend!.live) : x.friend!.seen ? T.seen(when(x.friend!.seen)) : T.never}</small></span></button>
              {x.live && !x.friend!.blocked && <Push to={x.id} name={x.name} />}
              <button className="rnd" title={T.toMsg} aria-label={`${T.toMsg}: ${x.name}`} onClick={() => onOpen(x.id)}><Ic n="chats" size={18} /></button>
              <button className="rnd" disabled={!x.live || x.friend!.blocked} title={x.live ? T.call : T.e.offline} aria-label={`${T.call}: ${x.name}`} onClick={() => onCall(x.id)}><Ic n="phone" size={17} /></button>
              <button className="rnd" title={T.details} aria-label={`${T.details}: ${x.name}`} onClick={() => onInfo(x.id)}><Ic n="tune" size={17} /></button>
            </div>
          ))}
          {!list.length && <p className="nobody">{f ? T.noMatch : T.noneOn}</p>}
        </div>
      )}
    </div>
  </>;
}

/** Both ways in, one under the other: a code of one's own, and somebody else's. */
function Add({ snap }: { snap: Snap }) {
  const mine = snap.invites?.at(-1);
  const [code, setCode] = useState('');
  const [bad, setBad] = useState<['mine' | 'theirs', string] | null>(null);
  const [did, setDid] = useState('');
  const [joined, setJoined] = useState(false);
  const [made, setMade] = useState('');
  const shown = made || mine?.code || '';
  const make = () => { setBad(null); ask<string>({ do: 'invite' }).then(c => { setMade(c); setDid(''); }, e => setBad(['mine', say(e)])); };
  const go = (e: React.FormEvent) => { e.preventDefault(); setBad(null); setJoined(false); ask({ do: 'join', code }).then(() => { setJoined(true); setCode(''); }, x => setBad(['theirs', say(x)])); };
  return (
    <div className="adds">
      <ByName />
      <section>
        <h1>{T.mineTitle}</h1><p>{T.mineSub}</p>
        <div className="big-in">{shown ? <output className="mono">{shown}</output> : <span className="ph">MOON-…</span>}
          {shown && <button className="act" onClick={make}>{T.another}</button>}
          <button className="act main" onClick={() => (shown ? navigator.clipboard.writeText(shown).then(() => setDid(shown), () => {}) : make())}>{!shown ? T.make : did === shown ? T.copied : T.copy}</button></div>
        {bad?.[0] === 'mine' && <p className="bad" role="alert">{bad[1]}</p>}
      </section>
      <form onSubmit={go}>
        <h1>{T.theirsTitle}</h1><p>{T.joinSub}</p>
        <div className="big-in"><input className="mono" value={code} onChange={e => { setCode(e.target.value); setJoined(false); }} placeholder="MOON-…" aria-label={T.joinTitle} spellCheck={false} /><button className="act main" disabled={!code.trim()}>{T.join}</button></div>
        {bad?.[0] === 'theirs' && <p className="bad" role="alert">{bad[1]}</p>}
        {joined && <p className="ok" role="status">{T.joined}</p>}
      </form>
    </div>
  );
}
