// The backup that outlives this PC: the personal key it opens with, who keeps it, the second step, and coming back with it.
import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { askPasskey, newPasskey } from './passkey';
import { ask, clock, say, shortDay, size, type Snap, T } from './parts';
import './backup.css';

export type Kept = {
  saved: boolean; friends: boolean; hold: boolean; second: { id: string; name: string }[] | null;
  with: { id: string; name: string; at: number }[]; server: { at: number; bad: string } | null;
  held: { id: string; name: string; size: number; at: number }[]; other: string; left: number;
};
const when = (ms: number) => `${shortDay(ms)} ${clock(ms)}`;
const Copy = ({ text }: { text: string }) => {
  const [did, set] = useState(false);
  return <button type="button" className="act" disabled={!text} onClick={() => navigator.clipboard.writeText(text).then(() => set(true), () => {})}><Ic n={did ? 'check' : 'copy'} size={15} />{did ? T.copied : T.copy}</button>;
};
const Row = ({ title, sub, children }: { title: string; sub?: string; children?: React.ReactNode }) => <div className="srow"><span><b>{title}</b>{sub && <small>{sub}</small>}</span>{children}</div>;
const Sw = ({ on, onChange, label }: { on: boolean; onChange: (v: boolean) => void; label: string }) => <button type="button" className="sw2" role="switch" aria-checked={on} aria-label={label} onClick={() => onChange(!on)}><i /></button>;

/** Something to be written down. The last four are typed back: a press alone would not say that it was. */
export function WriteDown({ text, why, onDone, onLater, later }: { text: string; why: string; onDone: () => void; onLater?: () => void; later?: string }) {
  const [last, setLast] = useState('');
  const flat = (s: string) => s.toUpperCase().replace(/[^A-Z0-9]/g, '');
  const ok = !!text && flat(last).length >= 4 && flat(text).endsWith(flat(last));
  return (
    <div className="bkey">
      <p>{why}</p>
      <output className="code">{text || '…'}</output>
      <label className="fld"><span>{T.bkLast}</span><span className="bkin"><input value={last} spellCheck={false} autoComplete="off" maxLength={60} placeholder="····" onChange={e => setLast(e.target.value)} onKeyDown={e => { if (e.key === 'Enter') { e.preventDefault(); if (ok) onDone(); } }} /><Copy text={text} /></span></label>
      <div className="bkgo">{onLater && <button type="button" className="act" onClick={onLater}>{later ?? T.bkLater}</button>}<button type="button" className="act main" disabled={!ok} onClick={onDone}>{T.bkWrote}</button></div>
    </div>
  );
}

/** The personal key, to be written down. */
export function KeyFirst({ onDone, onLater, later }: { onDone: () => void; onLater?: () => void; later?: string }) {
  const [key, setKey] = useState('');
  useEffect(() => { ask<string>({ do: 'keep-key' }).then(setKey, () => {}); }, []);
  return <WriteDown text={key} why={T.bkKeyWhy} later={later} onLater={onLater} onDone={() => ask({ do: 'keep-saved' }).then(onDone, () => {})} />;
}

type Found = { found: { name: string; at: number }[]; second: { id: string; name: string }[] | null; codes: number };
/** On a new PC: the key, whoever has the backup, the second step, and everything is back. */
export function Restore({ onDone, onClose, instead }: { onDone: () => void; onClose: () => void; /** There is somebody here already, who would make room. */ instead: boolean }) {
  const [key, setKey] = useState('');
  const [st, setSt] = useState<Found | null>(null);
  const [code, setCode] = useState('');
  const [step, setStep] = useState('');
  const [busy, setBusy] = useState(false);
  const [at, setAt] = useState<{ n: number; of: number } | null>(null);
  const [bad, setBad] = useState('');
  const [back, setBack] = useState(-1);
  const [sure, setSure] = useState(!instead);
  useEffect(() => {
    const un = on<{ t: string; n: number; of: number }>('call', e => {
      if (e.t === 'back') invoke<Found>('call_back_state').then(setSt, () => {});
      if (e.t === 'back-at') setAt({ n: e.n, of: e.of });
    });
    return () => { un.then(f => f()); invoke('call_back_stop').catch(() => {}); };
  }, []);
  const fail = (e: unknown) => setBad(T.bkE[String(e)] ?? say(e));
  const look = (e: React.FormEvent) => { e.preventDefault(); setBad(''); setBusy(true); invoke<Found>('call_back_start', { key }).then(setSt, fail).finally(() => setBusy(false)); };
  const add = () => { setBad(''); invoke<Found>('call_back_code', { code }).then(s => { setSt(s); setCode(''); }, fail); };
  const take = async (withKey = false) => {
    setBad(''); setBusy(true); setAt(null);
    try {
      const p = withKey ? await askPasskey(st!.second!.map(k => k.id)).catch(() => { throw 'passkey'; }) : { passkey: '', answer: '' };
      setBack(await invoke<number>('call_back_take', { code: withKey ? '' : step, ...p }));
    } catch (e) { fail(e); }
    setBusy(false); setAt(null);
  };
  const says = bad && <p className="bad" role="alert">{bad}</p>;
  if (back >= 0) return <div className="bkey"><h2>{T.bkIsBack}</h2><p>{T.bkBackSub(back)}</p>{T.bkClose && <p>{T.bkClose}</p>}<div className="bkgo"><button type="button" className="act main" autoFocus onClick={onDone}>{T.bkGoOn}</button></div></div>;
  if (!st) return (
    <form className="bkey" onSubmit={look}>
      <h2>{T.bkHave}</h2>
      <p>{T.bkHaveSub}</p>
      <textarea className="code" rows={2} autoFocus value={key} spellCheck={false} placeholder="MOONKEY-…" aria-label={T.bkKey} onChange={e => setKey(e.target.value)} onKeyDown={e => { if (e.key === 'Enter') { e.preventDefault(); e.currentTarget.form?.requestSubmit(); } }} />
      {instead && <label className="bkchk"><input type="checkbox" checked={sure} onChange={e => setSure(e.target.checked)} /><span>{T.bkInstead}</span></label>}
      {says}
      <div className="bkgo"><button type="button" className="act" onClick={onClose}>{T.bkBackTo}</button><button className="act main" disabled={busy || !key.trim() || !sure}>{busy ? T.bkLooks : T.bkLook}</button></div>
    </form>
  );
  const first = st.found[0];
  return (
    <div className="bkey">
      <h2>{first ? T.bkFound : T.bkWaits}</h2>
      {!first && <p role="status" className="bkwait"><i aria-hidden="true" />{T.bkWaitsSub}</p>}
      {first && <ul className="bkwho" aria-label={T.bkFound}>{st.found.map((f, i) => <li key={i}><Ic n="shield" size={16} /><b>{f.name}</b><small>{when(f.at)}</small></li>)}</ul>}
      <label className="fld"><span>{first ? T.bkNewer : T.bkFaster}</span><span className="bkin"><input value={code} spellCheck={false} placeholder="MOON-…" disabled={busy} onChange={e => setCode(e.target.value)} onKeyDown={e => { if (e.key === 'Enter') { e.preventDefault(); if (code.trim()) add(); } }} /><button type="button" className="act" disabled={!code.trim() || busy} onClick={add}>{T.bkAdd}</button></span></label>
      {st.codes > 0 && !first && <small className="hint">{T.bkAdded(st.codes)}</small>}
      {first && st.second && <label className="fld"><span>{T.bkCode}</span><input className="bkmono" value={step} spellCheck={false} autoComplete="off" placeholder="XXXX-XXXX-XXXX-XXXX-XXXX" disabled={busy} onChange={e => setStep(e.target.value)} /></label>}
      {says}
      {at && <div className="prog" role="progressbar" aria-valuemin={0} aria-valuemax={at.of} aria-valuenow={at.n} aria-label={T.bkTaking}><i style={{ width: `${(at.n / at.of) * 100}%` }} /></div>}
      <div className="bkgo">
        <button type="button" className="act" disabled={busy} onClick={onClose}>{T.bkBackTo}</button>
        {first && !!st.second?.length && <button type="button" className="act" disabled={busy} onClick={() => take(true)}><Ic n="shield" size={15} />{T.bkByKey}</button>}
        <button type="button" className="act main" disabled={busy || !first || (!!st.second && !step.trim())} onClick={() => take()}>{busy ? T.bkTaking : T.bkTake}</button>
      </div>
    </div>
  );
}

export function Backup({ snap, load, onBad }: { snap: Snap; load: () => void; onBad: (t: string) => void }) {
  const k = snap.keep;
  const [show, setShow] = useState<'' | 'key' | 'again' | 'code' | 'back' | 'off'>('');
  const [key, setKey] = useState('');
  const [code, setCode] = useState('');
  const [server, setServer] = useState('');
  const [busy, setBusy] = useState(false);
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  const fail = useCallback((e: unknown) => { if (alive.current) onBad(T.bkE[String(e)] ?? say(e)); }, [onBad]);
  if (!k) return null;
  const tell = <R,>(what: { do: string } & Record<string, unknown>) => { onBad(''); return ask<R>(what).then(r => { load(); return r; }); };
  const to = (what: { do: string } & Record<string, unknown>, then?: () => void) => { tell(what).then(() => then?.(), fail); };
  if (show === 'back') return <Restore instead onClose={() => setShow('')} onDone={() => { setShow(''); load(); }} />;
  const newest = Math.max(0, ...k.with.map(w => w.at), k.server?.at ?? 0), n = k.with.length + (k.server?.at ? 1 : 0);
  const passkey = async () => {
    onBad(''); setBusy(true);
    try { const p = await newPasskey(snap.me?.name ?? ''); await tell({ do: 'keep-passkey', id: p.id, name: T.bkPassName(shortDay(Date.now())), answer: p.answer }); } catch (e) { fail(typeof e === 'string' ? e : 'passkey'); }
    if (alive.current) setBusy(false);
  };
  const fresh = () => { tell<string>({ do: 'keep-second-new' }).then(c => { setCode(c); setShow('code'); }, fail); };
  return <>
    {k.other && <div className="bkwarn" role="alert"><p>{T.bkOther(k.other)}</p><button className="act" onClick={() => to({ do: 'keep-here' })}>{T.bkHere}</button></div>}
    <div className={'bkst' + (k.saved && n ? ' ok' : '')} role="status"><Ic n="shield" size={22} /><span><b>{!k.saved ? T.bkNoKey : n ? T.bkSafe(n) : T.bkNone}</b><small>{!k.saved ? T.bkNoKeySub : n ? T.bkLastAt(when(newest)) : k.friends || k.server ? T.bkNoneSub : T.bkNoneOff}</small>{k.left > 0 && <small>{T.bkLeft(k.left)}</small>}</span></div>
    {k.saved && k.with.length > 0 && <ul className="bkwho" aria-label={T.bkWith}>{k.with.map(w => <li key={w.id}><Ic n="check" size={15} /><b>{w.name}</b><small>{when(w.at)}</small></li>)}</ul>}

    {!k.saved ? <KeyFirst onDone={load} /> : <>
      <Row title={T.bkKey} sub={T.bkKeySub}><button className="act" aria-expanded={show === 'key'} onClick={() => { if (show === 'key') setShow(''); else ask<string>({ do: 'keep-key' }).then(s => { setKey(s); setShow('key'); }, fail); }}>{show === 'key' ? T.bkHide : T.bkShow}</button></Row>
      {show === 'key' && <div className="bkey"><output className="code">{key}</output><div className="bkgo"><button className="act bad" onClick={() => setShow('again')}>{T.bkNewKey}</button><Copy text={key} /></div></div>}
      {show === 'again' && <div className="really"><p>{T.bkNewSure}</p><button className="act" onClick={() => setShow('key')}>{T.bkBackTo}</button><button className="act bad" onClick={() => to({ do: 'keep-new-key' }, () => { setKey(''); setShow(''); })}>{T.bkNewKey}</button></div>}
    </>}

    <h3>{T.bkWhere}</h3>
    <Row title={T.bkFriends} sub={T.bkFriendsSub}><Sw on={k.friends} label={T.bkFriends} onChange={v => to({ do: 'keep-friends', on: v })} /></Row>
    <Row title={T.bkServer} sub={k.server ? (k.server.bad ? T.bkSrvBad(k.server.bad) : k.server.at ? T.bkLastAt(when(k.server.at)) : T.bkSrvSoon) : T.bkServerSub}>{k.server && <button className="act" onClick={() => to({ do: 'keep-server', code: '' })}>{T.bkRemove}</button>}</Row>
    {!k.server && <form className="bkin" onSubmit={e => { e.preventDefault(); to({ do: 'keep-server', code: server }, () => setServer('')); }}><input value={server} spellCheck={false} placeholder="MOON-…" aria-label={T.bkSrvCode} onChange={e => setServer(e.target.value)} /><button className="act" disabled={!server.trim()}>{T.apply}</button></form>}

    <h3>{T.bkSecond}</h3>
    {!k.second && show !== 'code' && <Row title={T.bkSecOff} sub={T.bkSecOffSub}><button className="act" onClick={fresh}>{T.bkTurnOn}</button></Row>}
    {show === 'code' && <WriteDown text={code} why={T.bkCodeWhy} later={T.bkBackTo} onLater={() => { setCode(''); setShow(''); }} onDone={() => to({ do: 'keep-second-on' }, () => { setCode(''); setShow(''); })} />}
    {k.second && show !== 'code' && <>
      <Row title={T.bkSecOn} sub={T.bkSecOnSub}><button className="act" onClick={fresh}>{T.bkNewCode}</button></Row>
      <Row title={T.bkPass} sub={T.bkPassSub}><button className="act" disabled={busy || k.second.length > 9} onClick={passkey}>{busy ? T.bkPassWait : T.bkPassAdd}</button></Row>
      {k.second.length > 0 && <ul className="bkwho" aria-label={T.bkPass}>{k.second.map(p => <li key={p.id}><Ic n="shield" size={15} /><b>{p.name}</b><button className="act" aria-label={`${T.bkRemove}: ${p.name}`} onClick={() => to({ do: 'keep-passkey-off', id: p.id })}>{T.bkRemove}</button></li>)}</ul>}
      {show === 'off'
        ? <div className="really"><p>{T.bkOffSure}</p><button className="act" onClick={() => setShow('')}>{T.bkBackTo}</button><button className="act bad" onClick={() => to({ do: 'keep-second-off' }, () => setShow(''))}>{T.bkTurnOff}</button></div>
        : <button className="act bad fit" onClick={() => setShow('off')}>{T.bkTurnOff}</button>}
    </>}

    <h3>{T.bkOthers}</h3>
    <Row title={T.bkHold} sub={k.held.length ? T.bkHeld(k.held.length, size(k.held.reduce((a, h) => a + h.size, 0))) : T.bkHoldSub}><Sw on={k.hold} label={T.bkHold} onChange={v => to({ do: 'keep-hold', on: v })} /></Row>
    <Row title={T.bkBring} sub={T.bkBringSub}><button className="act" onClick={() => setShow('back')}>{T.bkBringGo}</button></Row>
  </>;
}
