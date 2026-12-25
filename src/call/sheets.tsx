// What opens over MoonCall's window: codes, a new group, and what there is to know about somebody.
import { useCallback, useEffect, useRef, useState } from 'react';
import { Ic } from '../ui/icons';
import { composing } from '../ui/text';
import { ask, clock, type Conv, Face, type Friend, M, nameOf, say, shortDay, type Snap, T } from './parts';
import { Fade } from './extra';
import { leads, RoomTend } from './roomtend';

export function SheetBox({ title, onClose, children, wide = false }: { wide?: boolean; title: string; onClose: () => void; children: React.ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  const back = useRef<Element | null>(null);
  useEffect(() => {
    back.current = document.activeElement;
    if (!ref.current?.contains(document.activeElement)) ref.current?.querySelector<HTMLElement>('input,textarea,button:not(.sx)')?.focus();
    return () => (back.current as HTMLElement | null)?.focus?.();
  }, []);
  const key = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') { e.stopPropagation(); onClose(); }
    if (e.key !== 'Tab') return;
    const all = [...ref.current!.querySelectorAll<HTMLElement>('button:not(:disabled):not([tabindex="-1"]),input,textarea,select')], at = all.indexOf(document.activeElement as HTMLElement);
    if (e.shiftKey ? at <= 0 : at === all.length - 1) { e.preventDefault(); all[e.shiftKey ? all.length - 1 : 0]?.focus(); }
  };
  return (
    <div className="veil" onPointerDown={e => { if (e.target === e.currentTarget) onClose(); }}>
      <div className={'sheet' + (wide ? ' wide' : '')} ref={ref} role="dialog" aria-modal="true" aria-label={title} onKeyDown={key}>
        <header><h2>{title}</h2><button className="ib sx" onClick={onClose} aria-label={T.close} title={T.close}><Ic n="x" sw={2} size={14} /></button></header>
        {children}
      </div>
    </div>
  );
}

export function Invite({ snap, onClose }: { snap: Snap; onClose: () => void }) {
  const [code, setCode] = useState('');
  const [bad, setBad] = useState('');
  const [did, setDid] = useState(false);
  const make = useCallback(() => ask<string>({ do: 'invite' }).then(c => { setCode(c); setDid(false); }, e => setBad(say(e))), []);
  // a code nobody has used yet is as good as a new one
  useEffect(() => { const open = snap.invites?.at(-1); if (open) setCode(open.code); else make(); }, []);
  const until = snap.invites?.find(i => i.code === code)?.until;
  return (
    <SheetBox title={T.inviteTitle} onClose={onClose}>
      <p>{T.inviteSub}</p>
      <output className="code">{code || '…'}</output>
      {until && <small className="hint">{T.until(`${shortDay(until)} ${clock(until)}`)}</small>}
      {bad && <p className="bad" role="alert">{bad}</p>}
      <footer>
        <button className="act" onClick={make}>{T.another}</button>
        <button className="act" disabled={!code} onClick={() => { ask({ do: 'invite-cancel', code }).catch(() => {}); onClose(); }}>{T.drop}</button>
        <span className="grow" />
        <button className="act main" disabled={!code} onClick={() => navigator.clipboard.writeText(code).then(() => setDid(true), () => {})}>{did ? T.copied : T.copy}</button>
      </footer>
    </SheetBox>
  );
}

export function Join({ onClose }: { onClose: () => void }) {
  const [code, setCode] = useState('');
  const [bad, setBad] = useState('');
  const [done, setDone] = useState(false);
  const go = (e: React.FormEvent) => { e.preventDefault(); setBad(''); ask({ do: 'join', code }).then(() => setDone(true), x => setBad(say(x))); };
  return (
    <SheetBox title={T.joinTitle} onClose={onClose}>
      <form onSubmit={go}>
        <p>{done ? T.joined : T.joinSub}</p>
        {!done && <textarea className="code" value={code} rows={4} spellCheck={false} placeholder="MOON-…" onChange={e => setCode(e.target.value)} onKeyDown={e => { if (e.key === 'Enter' && !composing(e)) { e.preventDefault(); go(e); } }} aria-label={T.joinTitle} />}
        {bad && <p className="bad" role="alert">{bad}</p>}
        <footer><span className="grow" />{done ? <button type="button" className="act main" onClick={onClose}>{T.close}</button> : <button className="act main" disabled={!code.trim()}>{T.join}</button>}</footer>
      </form>
    </SheetBox>
  );
}

/** The most people in a group (crates/mooncall/src/rooms.rs). */
const MOST = 24;

export function NewRoom({ friends, onClose, onMade }: { friends: Friend[]; onClose: () => void; onMade: (id: string) => void }) {
  const [name, setName] = useState('');
  const [who, setWho] = useState<string[]>([]);
  const [bad, setBad] = useState('');
  const go = (e: React.FormEvent) => { e.preventDefault(); ask<string>({ do: 'room-new', name, friends: who }).then(onMade, x => setBad(say(x))); };
  return (
    <SheetBox title={T.newRoom} onClose={onClose}>
      <form onSubmit={go}>
        <label className="fld"><span>{T.roomName}</span><input value={name} maxLength={32} onChange={e => setName(e.target.value)} /></label>
        <div className="fld"><span>{T.roomWho}</span><small>{T.roomWhoSub}</small></div>
        <div className="pickl">{friends.map(f => (
          <button key={f.id} type="button" role="checkbox" aria-checked={who.includes(f.id)} className={who.includes(f.id) ? 'on' : ''} disabled={!who.includes(f.id) && who.length >= MOST - 1} onClick={() => setWho(w => (w.includes(f.id) ? w.filter(x => x !== f.id) : [...w, f.id]))}>
            <Face who={f.id} hue={f.hue} on={!!f.live} size={26} /><span>{nameOf(f)}</span>{who.includes(f.id) && <Ic n="check" sw={2.4} size={14} />}
          </button>
        ))}</div>
        {bad && <p className="bad" role="alert">{bad}</p>}
        <footer><span className="grow" /><button className="act main" disabled={!name.trim()}>{T.roomMake}</button></footer>
      </form>
    </SheetBox>
  );
}

export function Info({ c, me, friends, onClose, onGone, onReport }: { onReport: (id: string, name: string) => void; c: Conv; me: string; friends: Friend[]; onClose: () => void; onGone: () => void }) {
  const f = c.friend, g = c.group;
  const [nick, setNick] = useState(f?.nick ?? '');
  const [num, setNum] = useState('');
  const [sure, setSure] = useState(false);
  const [bad, setBad] = useState('');
  useEffect(() => { if (f) ask<string>({ do: 'check', id: f.id }).then(setNum, () => {}); }, [f?.id]);
  const keep = () => { if (f && nick.trim() !== f.nick) ask({ do: 'nick', id: f.id, nick }).catch(() => {}); };
  const who = (id: string, add: boolean) => ask({ do: 'room-member', id: c.id, who: id, add }).catch(e => setBad(say(e)));
  const out = () => { (f ? ask({ do: 'remove', id: f.id }) : ask({ do: 'room-leave', id: c.id })).then(onGone, e => setBad(say(e))); };
  const others = friends.filter(x => !x.blocked && !g?.members.some(m => m.id === x.id));
  return (
    <SheetBox title={c.name} onClose={() => { keep(); onClose(); }}>
      {f && <>
        <label className="fld"><span>{T.nick}</span><input value={nick} maxLength={32} placeholder={f.name} onChange={e => setNick(e.target.value)} onBlur={keep} /><small>{T.nickSub}</small></label>
        <div className="fld"><span>{T.check}</span><output className="num">{num || '…'}</output><small>{T.checkSub}</small></div>
      </>}
      {g && leads(g, me) && <RoomTend g={g} me={me} onBad={setBad} />}
      <Fade conv={c.id} secs={(f ?? g)?.fade ?? 0} may={!g || leads(g, me)} onBad={setBad} />
      {g && g.owner === me && <RoomCode id={g.id} code={g.code ?? null} onBad={setBad} />}
      {g && <div className="pickl mempick">
        {g.members.map(m => (
          <div key={m.id} className="mem"><Face who={m.id} hue={m.hue} on={m.id === me || !!m.live} size={26} /><span>{m.id === me ? T.you : m.name}</span><small>{m.id === g.owner ? T.owner : !m.joined ? T.invited : g.mods?.includes(m.id) ? M.mods : ''}</small>
            {g.owner === me && m.id !== me && m.joined && <button className="ib" aria-pressed={!!g.mods?.includes(m.id)} title={g.mods?.includes(m.id) ? M.modOff : M.modOn} aria-label={`${g.mods?.includes(m.id) ? M.modOff : M.modOn}: ${m.name}`} onClick={() => ask({ do: 'room-act', id: c.id, act: { act: 'mod', who: m.id, on: !g.mods?.includes(m.id) } }).catch(e => setBad(say(e)))}><Ic n="shield" size={14} /></button>}
            {m.id !== me && <button className="ib" title={M.report} aria-label={`${M.report}: ${m.name}`} onClick={() => onReport(m.id, m.name)}><Ic n="alert" size={14} /></button>}
            {leads(g, me) && m.id !== me && m.id !== g.owner && (g.owner === me || !g.mods?.includes(m.id)) && <button className="ib" title={T.roomOut} aria-label={`${T.roomOut}: ${m.name}`} onClick={() => (g.owner === me ? who(m.id, false) : ask({ do: 'room-act', id: c.id, act: { act: 'out', who: m.id } }).catch(e => setBad(say(e))))}><Ic n="x" sw={2} size={12} /></button>}
          </div>
        ))}
        {g.owner === me && g.members.length < MOST && others.map(x => <button key={x.id} type="button" onClick={() => who(x.id, true)}><Face who={x.id} hue={x.hue} on={!!x.live} size={26} /><span>{nameOf(x)}</span><small>{T.roomAdd}</small><Ic n="plus" size={14} /></button>)}
      </div>}
      {g && g.owner === me && g.members.some(m => m.id !== me && m.joined) && <small className="hint">{M.modSub}</small>}
      {bad && <p className="bad" role="alert">{bad}</p>}
      {sure ? (
        <div className="really" role="alert"><p>{f ? T.removeSure : T.roomLeaveSure}</p><button className="act" onClick={() => setSure(false)}>{T.no}</button><button className="act bad" onClick={out}>{T.yes}</button></div>
      ) : (
        <footer>
          <button className="act" onClick={() => ask({ do: 'mute', conv: c.id, on: !c.muted }).catch(() => {})}>{c.muted ? T.unmute : T.mute}</button>
          {f && <button className="act" title={T.blockSub} onClick={() => ask({ do: 'block', id: f.id, on: !f.blocked }).catch(() => {})}>{f.blocked ? T.unblock : T.block}</button>}
          {f && <button className="act" onClick={() => onReport(f.id, c.name)}>{M.report}</button>}
          <span className="grow" />
          <button className="act bad" onClick={() => setSure(true)}>{f ? T.remove : T.roomLeave}</button>
        </footer>
      )}
    </SheetBox>
  );
}
/** The code that lets anyone who has it into the group. */
function RoomCode({ id, code, onBad }: { id: string; code: { code: string; until: number } | null; onBad: (t: string) => void }) {
  const [did, setDid] = useState(false);
  const make = (fresh: boolean) => ask<string>({ do: 'room-code', id, new: fresh }).then(() => setDid(false), e => onBad(say(e)));
  return (
    <div className="fld rcode"><span>{T.rcTitle}</span><small>{T.rcSub}</small>
      {code ? <>
        <output className="code">{code.code}</output>
        <div><button className="act main" onClick={() => navigator.clipboard.writeText(code.code).then(() => setDid(true), () => {})}>{did ? T.copied : T.copy}</button><button className="act" onClick={() => make(true)}>{T.another}</button><button className="act" onClick={() => ask({ do: 'room-code-cancel', id }).catch(() => {})}>{T.drop}</button><small>{T.until(`${shortDay(code.until)} ${clock(code.until)}`)}</small></div>
      </> : <div><button className="act" onClick={() => make(false)}><Ic n="key" size={15} />{T.rcMake}</button></div>}
    </div>
  );
}
