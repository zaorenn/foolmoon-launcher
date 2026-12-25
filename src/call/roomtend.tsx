// Looking after a group: its name, its channels, and who helps with it.
import { useState } from 'react';
import { Ic } from '../ui/icons';
import { ask, type Group, M, say, T } from './parts';

export const leads = (g: Group, me: string) => g.owner === me || !!g.mods?.includes(me);
/** Only those who look after a group write in a quiet channel. */
export const mayWrite = (g: Group, me: string, quiet?: boolean) => !quiet || leads(g, me);

export function RoomTend({ g, me, onBad }: { g: Group; me: string; onBad: (t: string) => void }) {
  const [name, setName] = useState(g.name), [fresh, setFresh] = useState(''), [quiet, setQuiet] = useState(false), [sure, setSure] = useState(''), [soon, setSoon] = useState(false);
  const act = (a: Record<string, unknown>) => ask({ do: 'room-act', id: g.id, act: a }).then(() => { onBad(''); setSoon(g.owner !== me && !g.members.find(m => m.id === g.owner)?.live); }, e => { onBad(e === 'many' ? M.chMany : say(e)); });
  const own = (id: string) => id.slice(g.id.length + 1);
  return <>
    <form className="fld" onSubmit={e => { e.preventDefault(); act({ act: 'name', name: name.trim() }); }}><span>{T.roomName}</span><span className="chrow"><input value={name} maxLength={32} aria-label={T.roomName} onChange={e => setName(e.target.value)} />{name.trim() && name.trim() !== g.name && <button className="act">{M.rename}</button>}</span></form>
    <div className="fld"><span>{M.channels}</span>
      {g.channels?.map(c => sure === c.id
        ? <div key={c.id} className="really" role="alert"><p>{M.chDropSure}</p><button type="button" className="act" onClick={() => setSure('')}>{T.no}</button><button type="button" className="act bad" onClick={() => { setSure(''); act({ act: 'channel-drop', id: own(c.id) }); }}>{T.yes}</button></div>
        : <div key={c.id} className="chrow"><Ic n={c.quiet ? 'bell' : 'hash'} size={15} /><span><b>{c.name}</b>{c.quiet && <small>{M.chQuiet}</small>}</span>
          <button type="button" className="act" aria-pressed={c.quiet} title={M.chQuietSub} onClick={() => act({ act: 'channel', id: own(c.id), name: c.name, quiet: !c.quiet })}><Ic n={c.quiet ? 'check' : 'bell'} size={14} />{M.chQuiet}</button>
          <button type="button" className="ib" title={M.chDrop} aria-label={`${M.chDrop}: ${c.name}`} onClick={() => setSure(c.id)}><Ic n="trash" size={14} /></button></div>)}
      <form onSubmit={e => { e.preventDefault(); if (fresh.trim()) act({ act: 'channel', id: '', name: fresh.trim(), quiet }).then(() => { setFresh(''); setQuiet(false); }); }}>
        <span className="chrow"><input value={fresh} maxLength={32} placeholder={M.chName} aria-label={M.chNew} onChange={e => setFresh(e.target.value)} /><button className="act" disabled={!fresh.trim()}><Ic n="plus" size={14} />{M.chAdd}</button></span>
        {fresh.trim() && <label className="ctick"><input type="checkbox" checked={quiet} onChange={e => setQuiet(e.target.checked)} /><span><b>{M.chQuiet}</b><small>{M.chQuietSub}</small></span></label>}
      </form>
    </div>
    {soon && <small className="hint" role="status">{M.soon}</small>}
  </>;
}
