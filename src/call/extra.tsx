// What can be done with messages beyond writing them: looking for one, sending it on, sending it later, letting it go by itself;
// what an address leads to; and telling the people behind FoolMoon about somebody.
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { ask, brief, clock, type Conv, dayName, Face, type Later, type LinkInfo, M, type Msg, RoomIcon, say, shortDay, T } from './parts';
import { SheetBox } from './sheets';
import { ONE } from './split';
import './extra.css';

/** The picture of a message that came with it, never one fetched here. */
const pic = (b: string) => `data:image/${b.startsWith('iVBO') ? 'png' : b.startsWith('UklG') ? 'webp' : 'jpeg'};base64,${b}`;
const host = (u: string) => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; } };
/** The first whole address in a text. */
export const addressIn = (t: string) => /https?:\/\/[^\s<>"']+[^\s<>"'.,;:!?)\]]/.exec(t)?.[0] ?? '';

export function LinkCard({ l, onDrop }: { l: LinkInfo; onDrop?: () => void }) {
  const inside = <>{l.pic && <img src={pic(l.pic)} alt="" draggable={false} />}<span><small>{host(l.url)}</small><b>{l.title}</b>{l.about && <i>{l.about}</i>}</span></>;
  if (onDrop) return <div className="lcard draft">{inside}<button type="button" className="lx" onClick={onDrop} aria-label={M.linkOut} title={M.linkOut}><Ic n="x" sw={2} size={13} /></button></div>;
  return <button type="button" className="lcard" title={l.url} onClick={() => invoke('open_link', { target: l.url }).catch(() => {})}>{inside}</button>;
}

/** What the address being written leads to, once the hand rests; `drop`: it is to go without. */
export function useLink(text: string, on: boolean): [LinkInfo | null, () => void] {
  const [l, set] = useState<LinkInfo | null>(null), no = useRef(new Set<string>());
  const url = on ? addressIn(text) : '';
  useEffect(() => {
    if (!url || no.current.has(url)) { set(null); return; }
    let here = true;
    set(o => (o?.url === url ? o : null));
    const id = setTimeout(() => invoke<LinkInfo | null>('call_link', { url }).then(r => { if (here) set(r ?? null); }, () => {}), 700);
    return () => { here = false; clearTimeout(id); };
  }, [url]);
  return [l && l.url === url ? l : null, () => { no.current.add(url); set(null); }];
}

export type Hit = { conv: string; msg: Msg };
/** Asks for messages with these words, a moment after the last key. */
export function useHits(words: string, conv: string | null, min = 2): Hit[] | null {
  const [hits, set] = useState<Hit[] | null>(null);
  const w = words.trim();
  useEffect(() => {
    if (w.length < min) { set(null); return; }
    let on = true;
    const id = setTimeout(() => ask<Hit[]>({ do: 'find', conv, words: w }).then(l => { if (on) set(Array.isArray(l) ? l : []); }, () => { if (on) set([]); }), 220);
    return () => { on = false; clearTimeout(id); };
  }, [w, conv]);
  return hits;
}
/** A message's words around what was looked for, with it marked. */
export function Mark({ text, words }: { text: string; words: string }) {
  const l = words.trim().split(/\s+/).filter(Boolean).map(w => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  if (!l.length) return <>{text}</>;
  const re = new RegExp(`(${l.join('|')})`, 'giu'), at = text.search(re), from = at > 40 ? at - 30 : 0;
  return <>{from > 0 && '…'}{text.slice(from, from + 240).split(re).map((p, i) => (i % 2 ? <mark key={i}>{p}</mark> : p))}</>;
}
const stamp = (ms: number) => `${shortDay(ms)} ${clock(ms)}`;

export function Seek({ conv, name, onGo, onClose }: { conv: string; name: (m: Msg) => string; onGo: (id: string) => void; onClose: () => void }) {
  const [q, setQ] = useState('');
  const hits = useHits(q, conv, 1), box = useRef<HTMLDivElement>(null);
  const move = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') { e.stopPropagation(); onClose(); }
    const d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!d) return;
    e.preventDefault();
    const all = [...box.current!.querySelectorAll<HTMLElement>('input,.skr')];
    all[Math.min(all.length - 1, Math.max(0, all.indexOf(document.activeElement as HTMLElement) + d))]?.focus();
  };
  return (
    <div className="seek" ref={box} role="search" onKeyDown={move}>
      <label className="find"><Ic n="search" size={15} /><input autoFocus value={q} placeholder={M.findPh} aria-label={M.find} spellCheck={false} onChange={e => setQ(e.target.value)} onKeyDown={e => { if (e.key === 'Enter' && hits?.[0]) onGo(hits[0].msg.id); }} /><small role="status">{hits && hits.length > 0 && M.findN(hits.length)}</small><button type="button" className="ib" onClick={onClose} aria-label={T.close} title={T.close}><Ic n="x" sw={2} size={13} /></button></label>
      {hits && <div className="skl">{hits.map(h => <button key={h.msg.id} type="button" className="skr" onClick={() => onGo(h.msg.id)}><span><b>{name(h.msg)}</b><time>{stamp(h.msg.at)}</time></span><span className="skt"><Mark text={brief(h.msg)} words={q} /></span></button>)}{!hits.length && <p>{M.findNone}</p>}</div>}
    </div>
  );
}

export function Forward({ m, from, convs, onClose }: { m: Msg; from: string; convs: Conv[]; onClose: () => void }) {
  const [to, setTo] = useState<string[]>([]), [q, setQ] = useState(''), [bad, setBad] = useState(''), [busy, setBusy] = useState(false);
  const f = q.trim().toLocaleLowerCase(), list = convs.filter(c => c.id !== from && !c.friend?.blocked && (!c.group || c.group.joined) && (!f || c.name.toLocaleLowerCase().includes(f)));
  const go = () => { setBusy(true); ask({ do: 'forward', conv: from, id: m.id, to }).then(onClose, e => { setBad(say(e)); setBusy(false); }); };
  return (
    <SheetBox title={M.forwardTo} onClose={onClose}>
      <blockquote className="fwq">{brief(m)}</blockquote>
      <label className="find"><Ic n="search" size={14} /><input value={q} onChange={e => setQ(e.target.value)} placeholder={T.search} aria-label={T.search} spellCheck={false} /></label>
      <div className="pickl">{list.map(c => { const on = to.includes(c.id); return (
        <button key={c.id} type="button" role="checkbox" aria-checked={on} className={on ? 'on' : ''} disabled={!on && to.length > 4} onClick={() => setTo(l => (on ? l.filter(x => x !== c.id) : [...l, c.id]))}>
          {c.group ? <RoomIcon name={c.group.name} size={26} /> : <Face who={c.id} hue={c.friend!.hue} on={c.live} size={26} />}<span>{c.channel ? `${c.group!.name} · ${c.name}` : c.name}</span>{on && <Ic n="check" sw={2.4} size={14} />}
        </button>); })}{!list.length && <p>{T.noMatch}</p>}</div>
      {bad && <p className="bad" role="alert">{bad}</p>}
      <footer><small className="hint grow">{to.length > 4 ? M.forwardMost : ''}</small><button className="act main" disabled={!to.length || busy} onClick={go}>{M.forwardGo(to.length)}</button></footer>
    </SheetBox>
  );
}

const local = (ms: number) => { const d = new Date(ms); return new Date(ms - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16); };
/** How much is written, once there is little room left. */
export function Much({ n, most }: { n: number; most: number }) {
  return n > ONE * 0.9 ? <small className={'much' + (n > most ? ' over' : '')} role="status">{n.toLocaleString()} / {most.toLocaleString()}</small> : null;
}
/** What is written now and goes at a time one chooses. */
export function LaterNew({ conv, first, re, onClose, onDone }: { conv: string; first: string; re?: string; onClose: () => void; onDone: () => void }) {
  const [text, setText] = useState(first), [bad, setBad] = useState('');
  const day = (add: number, h: number) => { const d = new Date(); d.setDate(d.getDate() + add); d.setHours(h, 0, 0, 0); return d.getTime(); };
  const [at, setAt] = useState(() => local(Date.now() + 3600_000));
  const when = new Date(at).getTime(), quick = ([[M.in1, Date.now() + 3600_000], [M.eve, day(0, 20)], [M.morn, day(1, 9)]] as [string, number][]).filter(x => x[1] > Date.now());
  const go = (e: React.FormEvent) => { e.preventDefault(); if (!(when > Date.now())) { setBad(M.laterOld); return; } ask({ do: 'later', conv, text, at: when, re: re ?? null }).then(onDone, x => setBad(x === 'many' ? M.laterMany : x === 'old' ? M.laterOld : say(x))); };
  return (
    <SheetBox title={M.later} onClose={onClose}>
      <form onSubmit={go}>
        <label className="fld"><span>{M.laterWords}</span><textarea className="ltx" rows={3} value={text} onChange={e => setText(e.target.value)} /><Much n={text.trim().length} most={ONE} /></label>
        <div className="fld"><span>{M.laterTitle}</span><span className="chips">{quick.map(([t, ms]) => <button key={t} type="button" aria-pressed={at === local(ms)} onClick={() => { setAt(local(ms)); setBad(''); }}>{t}</button>)}</span></div>
        <label className="fld"><span>{M.laterOwn}</span><input type="datetime-local" value={at} min={local(Date.now())} onChange={e => { setAt(e.target.value); setBad(''); }} /></label>
        <small className="hint">{M.laterHow}</small>
        {bad && <p className="bad" role="alert">{bad}</p>}
        <footer><span className="grow" /><button className="act main" disabled={!text.trim() || !at || text.trim().length > ONE}>{M.laterGo}</button></footer>
      </form>
    </SheetBox>
  );
}
/** Those of this conversation that wait for their time. */
export function Laters({ list, onBack }: { list: Later[]; onBack: (l: Later) => void }) {
  const [open, setOpen] = useState(false);
  if (!list.length) return null;
  const drop = (l: Later, back: boolean) => ask({ do: 'later-drop', id: l.id }).then(() => { if (back) onBack(l); }, () => {});
  return (
    <div className="laters">
      <button type="button" aria-expanded={open} onClick={() => setOpen(o => !o)}><Ic n="timer" size={14} /><span>{M.laters(list.length)}</span><small>{stamp(list[0].at)}</small><Ic n="chevd" sw={2} size={12} /></button>
      {open && list.map(l => <div key={l.id}><time title={dayName(l.at)}>{stamp(l.at)}</time><span>{l.text}</span><button type="button" className="ib" title={M.laterBack} aria-label={M.laterBack} onClick={() => drop(l, true)}><Ic n="pen" size={14} /></button><button type="button" className="ib" title={M.laterDrop} aria-label={M.laterDrop} onClick={() => drop(l, false)}><Ic n="trash" size={14} /></button></div>)}
    </div>
  );
}

/** How long new messages stay, for everybody in the conversation. */
export function Fade({ conv, secs, may, onBad }: { conv: string; secs: number; may: boolean; onBad: (t: string) => void }) {
  return (
    <label className="fld fade"><span>{M.fade}</span><small>{may ? M.fadeSub : M.fadeOwner}</small>
      <select value={String(secs)} disabled={!may} onChange={e => ask({ do: 'fade', conv, secs: Number(e.target.value) }).catch(x => onBad(x === 'owner' ? M.fadeOwner : say(x)))}><option value="0">{M.fadeOff}</option>{M.fades.map(([v, t]) => <option key={v} value={v}>{t}</option>)}</select>
    </label>
  );
}

const WHY = ['spam', 'abuse', 'threat', 'sexual', 'child', 'stolen', 'other'];
/** Tells the people behind FoolMoon about somebody. No message goes along unless that is ticked. */
export function Report({ id, name, conv, friend, onClose }: { id: string; name: string; conv: string; /** They can be blocked here. */ friend: boolean; onClose: () => void }) {
  const [why, setWhy] = useState(''), [words, setWords] = useState(''), [proof, setProof] = useState(false), [block, setBlock] = useState(friend);
  const [said, setSaid] = useState<'' | 'done' | 'account'>(''), [bad, setBad] = useState(''), [busy, setBusy] = useState(false);
  const shut = async () => { if (block && friend) await ask({ do: 'block', id, on: true }).catch(e => setBad(say(e))); };
  const go = async (e: React.FormEvent) => {
    e.preventDefault(); setBad(''); setBusy(true);
    try {
      const last = proof ? (await ask<Msg[]>({ do: 'page', conv })).filter(m => m.from === id && m.text && !m.gone).slice(-10).map(m => ({ at: m.at, text: m.text!.slice(0, 1000) })) : [];
      const r = await invoke<string>('store_report', { kind: 'person', about: id, why, words, proof: last });
      if (r === 'ok') { await shut(); setSaid('done'); } else if (r === 'account') setSaid('account'); else setBad(r === 'often' ? M.rpOften : M.rpNet);
    } catch { setBad(M.rpNet); }
    setBusy(false);
  };
  return (
    <SheetBox title={M.rpTitle} onClose={onClose}>
      {said === 'done' ? <><p role="status">{M.rpDone}</p><footer><span className="grow" /><button className="act main" autoFocus onClick={onClose}>{T.close}</button></footer></>
        : said === 'account' ? <><p role="status">{M.rpIn}</p>{bad && <p className="bad" role="alert">{bad}</p>}<footer>{friend && <button className="act" onClick={() => ask({ do: 'block', id, on: true }).then(onClose, e => setBad(say(e)))}>{M.onlyBlock}</button>}<span className="grow" /><button className="act main" onClick={() => settings.open('account')}>{M.toAccount}</button></footer></>
        : <form onSubmit={go}>
          <p>{M.rpWho(name)}</p>
          <div className="fld"><span id="rpwhy">{M.rpWhy}</span><span className="chips" role="radiogroup" aria-labelledby="rpwhy">{WHY.map(w => <button key={w} type="button" role="radio" aria-checked={why === w} onClick={() => setWhy(w)}>{M.rpWhys[w]}</button>)}</span></div>
          <label className="fld"><span>{M.rpWords}</span><textarea className="ltx" rows={2} maxLength={1000} value={words} onChange={e => setWords(e.target.value)} /></label>
          <label className="ctick"><input type="checkbox" checked={proof} onChange={e => setProof(e.target.checked)} /><span><b>{M.rpProof}</b><small>{M.rpProofSub}</small></span></label>
          {friend && <label className="ctick"><input type="checkbox" checked={block} onChange={e => setBlock(e.target.checked)} /><span><b>{M.rpBlock}</b><small>{T.blockSub}</small></span></label>}
          <small className="hint">{M.rpDanger}</small>
          {bad && <p className="bad" role="alert">{bad}</p>}
          <footer><span className="grow" /><button className="act main" disabled={!why || busy}>{M.rpGo}</button></footer>
        </form>}
    </SheetBox>
  );
}
