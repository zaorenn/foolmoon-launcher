// The profile others can find by its whole @name, and asking to be friends. In MoonCall's window and on the account's page in Settings.
import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, on, settings } from '../ui/bridge';
import { T as ALL } from '../i18n/call/people';
import { Effect } from './effects';
import type { Look, Pic } from './looks';
import { Face } from './parts';
import { Cover } from './profile';
import { Name, Worn } from './tags';
import './people.css';

export const P = ALL[lang()];
type Me = { account: boolean; call: boolean; handle: string; asks: boolean; quiet?: boolean };
export type Person = { id?: string; handle: string; name: string; hue: number; look: Look; pic: string; back: string; me?: boolean; asks?: boolean; asked?: boolean; blocked?: boolean; often?: boolean };
const why = (e: unknown) => P.e[String(e)] ?? (typeof e === 'string' && e.includes(' ') ? e : P.e.other);
const pic = (b: string): Pic | undefined => (b ? { still: `data:image/${b.startsWith('R0lG') ? 'gif' : 'jpeg'};base64,${b}`, moves: '' } : undefined);
const plain = (s: string) => s.trim().replace(/^@/, '').toLowerCase();

/** Pressed twice for what has an end to it. */
function Twice({ ask, sure, onSure, className = 'pp-btn', disabled }: { ask: string; sure: string; onSure: () => void; className?: string; disabled?: boolean }) {
  const [sureNow, setSure] = useState(false);
  return <button type="button" className={className} disabled={disabled} onBlur={() => setSure(false)} onClick={() => { if (sureNow) { setSure(false); onSure(); } else setSure(true); }}>{sureNow ? sure : ask}</button>;
}

/** One's own @name: off until one is chosen. */
export function Handle() {
  const [me, setMe] = useState<Me | null>(null);
  const [edit, setEdit] = useState(false);
  const [text, setText] = useState('');
  const [bad, setBad] = useState('');
  const [did, setDid] = useState(false);
  const [busy, setBusy] = useState(false);
  const [out, setOut] = useState<{ handle: string; name: string }[]>([]);
  const load = useCallback(() => invoke<Me | null>('people_me').then(m => { if (!m) return; setMe(m); if (m.handle) invoke<{ handle: string; name: string }[] | null>('people_blocked').then(l => setOut(l ?? []), () => {}); }, e => setBad(why(e))), []);
  useEffect(() => { load(); addEventListener('focus', load); return () => removeEventListener('focus', load); }, [load]);
  const run = async (f: () => Promise<unknown>) => { setBusy(true); setBad(''); try { await f(); await load(); } catch (e) { setBad(why(e)); } setBusy(false); };
  const save = (handle: string, asks: boolean) => run(async () => { const r = await invoke<string>('people_save', { handle, asks }); if (r !== 'ok') throw r; setEdit(false); });
  if (!me) return bad ? <p className="pp-bad" role="alert">{bad}</p> : null;
  const lead = !me.account ? P.signIn : !me.call ? P.needCall : me.quiet ? P.quiet(me.handle) : '';
  return (
    <section className="pp" aria-label={P.title}>
      <b className="pp-h">{P.title}</b>
      <p>{lead || (me.handle ? P.on : P.off)}</p>
      {lead ? <span className="pp-row"><button type="button" className="pp-btn" onClick={() => settings.open(!me.account ? 'account' : !me.call ? 'call' : 'privacy')}>{!me.account ? P.toAccount : !me.call ? P.toCall : P.toPrivacy}</button></span>
        : !me.handle || edit ? (
          <form className="pp-row" onSubmit={e => { e.preventDefault(); save(plain(text), me.handle ? me.asks : true); }}>
            <label className="pp-in"><span aria-hidden="true">@</span><input value={text} maxLength={21} placeholder={P.ph} aria-label={P.name} spellCheck={false} autoComplete="off" autoFocus={edit} onChange={e => { setText(e.target.value.replace(/^\s*@/, '')); setBad(''); }} /></label>
            <button className="pp-btn main" disabled={busy || !plain(text)}>{me.handle ? P.save : P.go}</button>
            {edit && <button type="button" className="pp-btn" onClick={() => { setEdit(false); setBad(''); }}>{P.cancel}</button>}
          </form>
        ) : <>
          <span className="pp-row"><output className="pp-name">@{me.handle}</output>
            <button type="button" className="pp-btn" onClick={() => navigator.clipboard.writeText('@' + me.handle).then(() => setDid(true), () => {})}>{did ? P.copied : P.copy}</button>
            <button type="button" className="pp-btn" onClick={() => { setText(me.handle); setEdit(true); }}>{P.change}</button></span>
          <span className="pp-row line"><span><b>{P.asks}</b><small>{P.asksSub}</small></span><button type="button" className="pp-sw" role="switch" aria-checked={me.asks} aria-label={P.asks} disabled={busy} onClick={() => save(me.handle, !me.asks)}><i /></button></span>
          {out.map(o => <span className="pp-row line" key={o.handle}><span><b>{o.name}</b><small>@{o.handle} · {P.isBlocked}</small></span><button type="button" className="pp-btn" disabled={busy} onClick={() => run(() => invoke('people_block', { handle: o.handle, on: false }))}>{P.unblock}</button></span>)}
          <span className="pp-row line"><span><small>{P.stopSub}</small></span><Twice ask={P.stop} sure={P.stopSure} disabled={busy} onSure={() => run(() => invoke('people_off'))} /></span>
        </>}
      {bad && <p className="pp-bad" role="alert">{bad}</p>}
    </section>
  );
}

/** Somebody one does not know yet, the way they chose to look. */
function Card({ p, children }: { p: Person; children: React.ReactNode }) {
  return (
    <div className="pp-card">
      <Cover hue={p.hue} look={p.look} pic={pic(p.back)} />
      <Effect kind={p.look.effect} />
      <span className="pp-face"><Face hue={p.hue} on size={80} look={p.look} pic={pic(p.pic)} /></span>
      <span className="pp-who"><Name hue={p.hue} look={p.look}>{p.name}</Name><small>@{p.handle}</small><Worn look={p.look} />{p.look.about && <p>{p.look.about}</p>}</span>
      <span className="pp-row">{children}</span>
    </div>
  );
}

/** Finds one person by the whole name, and asks them. */
export function ByName() {
  const [text, setText] = useState('');
  const [p, setP] = useState<Person | null | undefined>();
  const [bad, setBad] = useState('');
  const [busy, setBusy] = useState(false);
  const run = async (f: () => Promise<unknown>) => { setBusy(true); setBad(''); try { await f(); } catch (e) { setBad(why(e)); } setBusy(false); };
  const find = (h: string) => run(async () => { const r = await invoke<Person | null>('people_find', { handle: h }); if (r?.often) throw 'often'; setP(r); });
  const ask = () => run(async () => { const r = await invoke<string>('people_ask', { handle: p!.handle }); if (r !== 'ok') throw r; setP({ ...p!, asked: true }); });
  return (
    <form className="pp-find" onSubmit={e => { e.preventDefault(); setP(undefined); find(plain(text)); }}>
      <h1>{P.addTitle}</h1><p>{P.addSub}</p>
      <div className="big-in"><span className="ph" aria-hidden="true" style={{ flex: 'none' }}>@</span><input value={text} maxLength={21} placeholder={P.ph} aria-label={P.addTitle} spellCheck={false} autoComplete="off" onChange={e => { setText(e.target.value.replace(/^\s*@/, '')); setP(undefined); setBad(''); }} /><button className="act main" disabled={busy || !plain(text)}>{P.find}</button></div>
      {p === null && <p className="pp-note" role="status">{P.nobody}</p>}
      {p && <Card p={p}>
        {p.me ? <small role="status">{P.self}</small> : p.blocked ? <button type="button" className="pp-btn" disabled={busy} onClick={() => run(async () => { await invoke('people_block', { handle: p.handle, on: false }); setP({ ...p, blocked: false }); })}>{P.unblock}</button>
          : <>{p.asked ? <span className="pp-said" role="status"><b>{P.asked}</b><small>{P.askedSub}</small></span> : p.asks === false ? <small>{P.closed}</small> : <button type="button" className="pp-btn main" disabled={busy} onClick={ask}>{P.ask}</button>}
            <Twice ask={P.block} sure={P.blockSure} disabled={busy} onSure={() => run(async () => { await invoke('people_block', { handle: p.handle, on: true }); setP({ ...p, blocked: true, asked: false }); })} /></>}
      </Card>}
      {bad && <p className="bad" role="alert">{bad}</p>}
    </form>
  );
}

/** Who asked. Looked at when the window comes to the front, and when the app says somebody did. */
export function useAsks() {
  const [list, setList] = useState<Person[]>([]), last = useRef(0);
  const load = useCallback(() => { last.current = Date.now(); invoke<Person[] | null>('people_asks').then(l => setList(Array.isArray(l) ? l : []), () => {}); }, []);
  useEffect(() => {
    load();
    const back = () => { if (Date.now() - last.current > 30_000) load(); };
    addEventListener('focus', back);
    const un = on('people', load);
    return () => { removeEventListener('focus', back); un.then(f => f()); };
  }, [load]);
  return { list, load };
}
export function Asks({ list, load }: { list: Person[]; load: () => void }) {
  const [said, setSaid] = useState(''), [bad, setBad] = useState(''), [busy, setBusy] = useState(false);
  const answer = async (p: Person, a: 'yes' | 'no' | 'block') => {
    setBusy(true); setBad(''); setSaid('');
    try { const ok = await invoke<boolean>('people_answer', { id: p.id, answer: a }); if (!ok) setBad(P.gone); else if (a === 'yes') setSaid(P.later); } catch (e) { setBad(why(e)); }
    setBusy(false); load();
  };
  return <>
    {list.map(p => <div className="fr" key={p.id}><Face hue={p.hue} on size={36} look={p.look} pic={pic(p.pic)} /><span className="wt"><b>{p.name}</b><small>{P.wants(p.handle)}</small></span>
      <button className="act main" disabled={busy} onClick={() => answer(p, 'yes')}>{P.yes}</button><button className="act" disabled={busy} onClick={() => answer(p, 'no')}>{P.no}</button><Twice className="act" ask={P.block} sure={P.blockSure} disabled={busy} onSure={() => answer(p, 'block')} /></div>)}
    {said && <p className="pp-note" role="status">{said}</p>}
    {bad && <p className="pp-bad" role="alert">{bad}</p>}
  </>;
}
