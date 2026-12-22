// MoonCall: friends on the left, the conversation on the right, the call above it. Everything it
// shows comes from the engine on this PC (src-tauri/src/call.rs); the window itself connects to
// nobody. The sound and picture of a call are in rtc.ts.
import { mount } from '../ui/safe';
import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useReducer, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import '../ui/native';
import '../ui/tokens.css';
import './call.css';
import { api, on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { Moon } from '../ui/moon';
import { watchLook } from '../ui/look';
import { composing, loose } from '../ui/text';
import { daysAgo } from '../ui/time';
import { Stage } from './stage';
import { Call } from './rtc';
import { ask, clock, dayName, Face, Faces, Hold, Hue, HUES, L, say, shortDay, size, span, T, type FileInfo, type Friend, type Group, type Live, type Msg, type Ring, type Snap } from './parts';

document.documentElement.lang = L;
watchLook();

type Conv = { id: string; name: string; group?: Group; friend?: Friend; live: boolean; last: Msg | null; unread: number; muted: boolean };
type Sheet = { k: 'invite' } | { k: 'join' } | { k: 'room' } | { k: 'info'; id: string } | null;

const nameOf = (f: Friend) => f.nick || f.name;
const wayName = (l: Live) => (l ? T[l.way] : T.away);

/* ── the first time ───────────────────────────────────────────────────────── */
function Hello({ onDone }: { onDone: () => void }) {
  const [name, setName] = useState('');
  const [hue, setHue] = useState(() => HUES[Math.floor(Math.random() * HUES.length)]);
  const [busy, setBusy] = useState(false);
  const [bad, setBad] = useState('');
  const go = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true); setBad('');
    try {
      await invoke('call_switch', { on: true });
      if (name.trim()) await ask({ do: 'me', name: name.trim(), hue }); else { const s = await invoke<Snap>('call_state'); await ask({ do: 'me', name: s.me?.name ?? '', hue }); }
      onDone();
    } catch { setBad(T.hiFail); }
    setBusy(false);
  };
  return (
    <main className="first">
      <form onSubmit={go}>
        <div className="orb"><Face hue={hue} on size={64} /></div>
        <h1>{T.hiTitle}</h1>
        <p className="lead">{T.hiSub}</p>
        <label className="fld"><span>{T.hiName}</span><input autoFocus value={name} maxLength={32} onChange={e => setName(e.target.value)} spellCheck={false} /></label>
        <div className="fld"><span>{T.hiColour}</span><Hue value={hue} onChange={setHue} /></div>
        <ul className="know" aria-label={T.hiHow}>{[T.hi1, T.hi2, T.hi3, T.hi4].map(t => <li key={t}>{t}</li>)}</ul>
        <button className="act main" disabled={busy}>{busy ? T.hiBusy : T.hiOn}</button>
        {bad && <p className="bad" role="alert">{bad}</p>}
      </form>
    </main>
  );
}

/* ── a message ────────────────────────────────────────────────────────────── */
const EMOJI = ['👍', '❤️', '😂', '😮', '😢', '🙏'];
/** Addresses in a message open in the browser, whole and as they were written. */
function Words({ text }: { text: string }) {
  return <>{text.split(/(https?:\/\/[^\s<>"']+[^\s<>"'.,;:!?)\]])/g).map((p, i) => (i % 2 ? <button key={i} type="button" className="lnk" onClick={() => invoke('open_link', { target: p }).catch(() => {})}>{p}</button> : p))}</>;
}

function FileCard({ m, conv, mine, moving }: { m: Msg; conv: string; mine: boolean; moving?: { at: number; size: number } }) {
  const f = m.file as FileInfo;
  const [bad, setBad] = useState('');
  const take = () => { setBad(''); ask({ do: 'take', conv, id: m.id }).catch(e => setBad(say(e))); };
  const stop = () => ask({ do: 'cancel', conv, id: m.id }).catch(() => {});
  const everyone = mine && !!m.to?.length && f.taken?.length === m.to.length;
  const st = moving ? T.left(size(Math.max(0, moving.size - moving.at))) : mine ? (everyone ? T.fSent : f.way === 'refused' ? T.fRefused : T.fOffered) : { offered: '', asked: T.fAsked, done: T.fDone, refused: T.fRefused, stopped: T.fStopped, failed: T.fFailed }[f.way];
  return (
    <div className={'file' + (f.danger ? ' danger' : '')}>
      <span className="fi"><Ic n={f.danger ? 'alert' : 'doc'} size={18} /></span>
      <div className="ft"><b title={f.name}>{f.name}</b><small>{size(f.size)}{st && ' · ' + st}</small></div>
      {!mine && f.danger && f.way !== 'done' && <p className="warn">{T.fDanger}</p>}
      {moving && <div className="prog" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round((moving.at / moving.size) * 100)}><i style={{ transform: `scaleX(${moving.at / moving.size})` }} /></div>}
      <div className="fa">
        {!mine && !moving && f.way === 'offered' && <Hold label={T.fHold} holding={T.fHolding} onDone={take} />}
        {!mine && !moving && (f.way === 'stopped' || f.way === 'failed') && <button className="act" onClick={take}>{T.fGo}</button>}
        {(moving || (!mine && f.way === 'asked')) && <button className="act" onClick={stop}>{T.fCancel}</button>}
        {f.path && (mine || f.way === 'done') && <button className="act" onClick={() => api.reveal(f.path!).catch(() => {})}>{T.fShow}</button>}
      </div>
      {bad && <p className="bad" role="alert">{bad}</p>}
    </div>
  );
}

const CALLS: Record<string, string> = { missed: T.nMissed, declined: T.nDeclined, busy: T.nBusy, 'no-answer': T.nNo };

const Bubble = memo(function Bubble({ m, conv, who, head, reTo, moving, me, name, onReply }: { m: Msg; conv: string; who?: { name: string; hue: number; on: boolean }; head: boolean; reTo?: { who: string; text: string }; moving?: { at: number; size: number }; me: string; name: (id: string) => string; onReply: (m: Msg) => void }) {
  const mine = !m.from;
  const [pick, setPick] = useState(false);
  if (m.call) return <div className="line-note"><Ic n={m.call.kind === 'talked' ? 'phone' : 'hang'} size={13} />{m.call.kind === 'talked' ? T.nTalked(span(m.call.secs)) : CALLS[m.call.kind] ?? T.nMissed}<time>{clock(m.at)}</time></div>;
  const did = Object.entries(m.react ?? {});
  const count = did.reduce<Record<string, string[]>>((a, [id, e]) => { (a[e] ??= []).push(id); return a; }, {});
  const react = (e: string) => { setPick(false); ask({ do: 'react', conv, id: m.id, emoji: m.react?.[me] === e ? '' : e }).catch(() => {}); };
  return (
    <div className={'m' + (mine ? ' mine' : '') + (head ? ' head' : '')} id={'m-' + m.id}>
      {!mine && who && <span className="mf">{head && <Face hue={who.hue} on={who.on} size={26} />}</span>}
      <div className="mb">
        {!mine && who && head && <small className="mw">{who.name}</small>}
        <div className="mr">
          <div className={'bub' + (m.gone ? ' gone' : '')} title={clock(m.at)}>
            {reTo && <button type="button" className="quote" onClick={() => document.getElementById('m-' + m.re)?.scrollIntoView({ block: 'center', behavior: 'smooth' })}><b>{reTo.who}</b><span>{reTo.text}</span></button>}
            {m.gone ? T.gone : m.file ? <FileCard m={m} conv={conv} mine={mine} moving={moving} /> : <Words text={m.text ?? ''} />}
          </div>
          {!m.gone && (
            <span className={'mt' + (pick ? ' open' : '')} onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setPick(false); }}>
              <button title={T.react} aria-label={T.react} aria-expanded={pick} onClick={() => setPick(p => !p)}><Ic n="smile" size={14} /></button>
              <button title={T.reply} aria-label={T.reply} onClick={() => onReply(m)}><Ic n="answer" size={14} /></button>
              {m.text && <button title={T.copy} aria-label={T.copy} onClick={() => navigator.clipboard.writeText(m.text!).catch(() => {})}><Ic n="copy" size={14} /></button>}
              <button title={mine ? T.takeBack : T.hide} aria-label={mine ? T.takeBack : T.hide} onClick={() => ask({ do: 'take-back', conv, id: m.id }).catch(() => {})}><Ic n="trash" size={14} /></button>
              {pick && <span className="emo" role="group" aria-label={T.react}>{EMOJI.map(e => <button key={e} className={m.react?.[me] === e ? 'on' : ''} onClick={() => react(e)}>{e}</button>)}</span>}
            </span>
          )}
        </div>
        {did.length > 0 && <div className="did">{Object.entries(count).map(([e, ids]) => <button key={e} className={ids.includes(me) ? 'on' : ''} title={ids.map(i => (i === me ? T.you : name(i))).join(', ')} onClick={() => react(e)}>{e}{ids.length > 1 && <b>{ids.length}</b>}</button>)}</div>}
      </div>
    </div>
  );
});

/* ── the sheets ───────────────────────────────────────────────────────────── */
function SheetBox({ title, onClose, children }: { title: string; onClose: () => void; children: React.ReactNode }) {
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
    const all = [...ref.current!.querySelectorAll<HTMLElement>('button:not(:disabled),input,textarea')], at = all.indexOf(document.activeElement as HTMLElement);
    if (e.shiftKey ? at <= 0 : at === all.length - 1) { e.preventDefault(); all[e.shiftKey ? all.length - 1 : 0]?.focus(); }
  };
  return (
    <div className="veil" onPointerDown={e => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="sheet" ref={ref} role="dialog" aria-modal="true" aria-label={title} onKeyDown={key}>
        <header><h2>{title}</h2><button className="ib sx" onClick={onClose} aria-label={T.close} title={T.close}><Ic n="x" sw={2} size={14} /></button></header>
        {children}
      </div>
    </div>
  );
}

function Invite({ snap, onClose }: { snap: Snap; onClose: () => void }) {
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

function Join({ onClose }: { onClose: () => void }) {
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

function NewRoom({ friends, onClose, onMade }: { friends: Friend[]; onClose: () => void; onMade: (id: string) => void }) {
  const [name, setName] = useState('');
  const [who, setWho] = useState<string[]>([]);
  const [bad, setBad] = useState('');
  const go = (e: React.FormEvent) => { e.preventDefault(); ask<string>({ do: 'room-new', name, friends: who }).then(onMade, x => setBad(say(x))); };
  return (
    <SheetBox title={T.newRoom} onClose={onClose}>
      <form onSubmit={go}>
        <label className="fld"><span>{T.roomName}</span><input value={name} maxLength={32} onChange={e => setName(e.target.value)} /></label>
        <div className="fld"><span>{T.roomWho}</span></div>
        <div className="pickl">{friends.map(f => (
          <button key={f.id} type="button" role="checkbox" aria-checked={who.includes(f.id)} className={who.includes(f.id) ? 'on' : ''} disabled={!who.includes(f.id) && who.length >= 7} onClick={() => setWho(w => (w.includes(f.id) ? w.filter(x => x !== f.id) : [...w, f.id]))}>
            <Face hue={f.hue} on={!!f.live} size={26} /><span>{nameOf(f)}</span>{who.includes(f.id) && <Ic n="check" sw={2.4} size={14} />}
          </button>
        ))}</div>
        {bad && <p className="bad" role="alert">{bad}</p>}
        <footer><span className="grow" /><button className="act main" disabled={!name.trim() || !who.length}>{T.roomMake}</button></footer>
      </form>
    </SheetBox>
  );
}

function Info({ c, me, friends, onClose, onGone }: { c: Conv; me: string; friends: Friend[]; onClose: () => void; onGone: () => void }) {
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
      {g && <div className="pickl">
        {g.members.map(m => (
          <div key={m.id} className="mem"><Face hue={m.hue} on={m.id === me || !!m.live} size={26} /><span>{m.id === me ? T.you : m.name}</span><small>{m.id === g.owner ? T.owner : m.joined ? '' : T.invited}</small>
            {g.owner === me && m.id !== me && <button className="ib" title={T.roomOut} aria-label={`${T.roomOut}: ${m.name}`} onClick={() => who(m.id, false)}><Ic n="x" sw={2} size={12} /></button>}
          </div>
        ))}
        {g.owner === me && g.members.length < 8 && others.map(x => <button key={x.id} type="button" onClick={() => who(x.id, true)}><Face hue={x.hue} on={!!x.live} size={26} /><span>{nameOf(x)}</span><small>{T.roomAdd}</small><Ic n="plus" size={14} /></button>)}
      </div>}
      {bad && <p className="bad" role="alert">{bad}</p>}
      {sure ? (
        <div className="really" role="alert"><p>{f ? T.removeSure : T.roomLeaveSure}</p><button className="act" onClick={() => setSure(false)}>{T.no}</button><button className="act bad" onClick={out}>{T.yes}</button></div>
      ) : (
        <footer>
          <button className="act" onClick={() => ask({ do: 'mute', conv: c.id, on: !c.muted }).catch(() => {})}>{c.muted ? T.unmute : T.mute}</button>
          {f && <button className="act" title={T.blockSub} onClick={() => ask({ do: 'block', id: f.id, on: !f.blocked }).catch(() => {})}>{f.blocked ? T.unblock : T.block}</button>}
          <span className="grow" />
          <button className="act bad" onClick={() => setSure(true)}>{f ? T.remove : T.roomLeave}</button>
        </footer>
      )}
    </SheetBox>
  );
}

/* ── the window ───────────────────────────────────────────────────────────── */
const DRAFTS = new Map<string, string>();

function Window() {
  const [snap, setSnap] = useState<Snap | null>(null);
  const [open, setOpen] = useState(() => location.hash.slice(1));
  const [msgs, setMsgs] = useState<Msg[]>([]);
  const [top, setTop] = useState(false);
  const [text, setText] = useState('');
  const [re, setRe] = useState<Msg | null>(null);
  const [q, setQ] = useState('');
  const [sheet, setSheet] = useState<Sheet>(null);
  const [menu, setMenu] = useState(false);
  const [typing, setTyping] = useState<{ conv: string; from: string } | null>(null);
  const [moving, setMoving] = useState<Record<string, { at: number; size: number }>>({});
  const [over, setOver] = useState(false);
  const [bad, setBad] = useState('');
  const [big, setBig] = useState(false);
  const [gone, setGone] = useState<string[]>([]);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const call = useRef<Call | null>(null);
  const now = useRef({ open, snap });
  now.current = { open, snap };
  const scroll = useRef<HTMLDivElement>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const stick = useRef(true);
  const [low, setLow] = useState(false);

  const load = useCallback(() => invoke<Snap>('call_state').then(setSnap, () => {}), []);
  const seen = useCallback(() => { const c = now.current.open; if (c && document.hasFocus()) ask({ do: 'read', conv: c }).catch(() => {}); }, []);

  useEffect(() => {
    load();
    let later = 0;
    // what comes in a burst is asked about once
    const soon = () => { clearTimeout(later); later = window.setTimeout(load, 70); };
    let quiet = 0;
    const heard = (e: { t: string } & Record<string, any>) => {
      if (e.t === 'state' || e.t === 'call' || e.t === 'friend') soon();
      if (e.t === 'rtc') call.current?.heard(e.from, e.data);
      if (e.t === 'msg' && e.conv === now.current.open) { setMsgs(l => (l.some(m => m.id === e.msg.id) ? l : [...l, e.msg])); setTyping(null); seen(); }
      if (e.t === 'msg') soon();
      if (e.t === 'edit' && e.conv === now.current.open) setMsgs(l => l.map(m => (m.id === e.msg.id ? e.msg : m)));
      if (e.t === 'typing') { setTyping({ conv: e.conv, from: e.from }); clearTimeout(quiet); quiet = window.setTimeout(() => setTyping(null), 5000); }
      if (e.t === 'moved') setMoving(m => ({ ...m, [e.id]: { at: e.at, size: e.size } }));
      if (e.t === 'call-wait') setGone(g => [...g, e.peer]);
      if (e.t === 'call' && e.call) setGone([]);
      if (e.t === 'call') setSnap(s => (s ? { ...s, call: e.call, ringing: e.ringing } : s));
    };
    const un = [
      on<any>('call', heard),
      on<string>('call-show', c => setOpen(c)),
      on<{ over: boolean; paths?: string[] }>('call-drop', d => { setOver(d.over); if (d.paths) send(d.paths); }),
    ];
    // listening first, then what was said before is handed over; nothing falls between
    Promise.all(un).then(() => invoke<any[]>('call_ready')).then(q => { early.current = [...(q ?? [])]; redraw(); }, () => {});
    window.addEventListener('focus', seen);
    return () => { un.forEach(u => u.then(f => f())); window.removeEventListener('focus', seen); clearTimeout(later); clearTimeout(quiet); };
  }, []);
  const early = useRef<any[] | null>(null);

  // files that are done or let go of have no bar any more
  useEffect(() => { const live = new Set(snap?.moving?.map(m => m.id)); setMoving(m => { const k = Object.entries(m).filter(([id]) => live.has(id)); return k.length === Object.keys(m).length ? m : Object.fromEntries(k); }); }, [snap?.moving]);

  // the call's sound and picture follow what the engine says about the call
  const c = snap?.call;
  useEffect(() => {
    if (!c) { call.current?.end(); if (call.current) { call.current = null; setBig(false); redraw(); } return; }
    if (!early.current || !snap?.me) return;
    if (!now.current.open) setOpen(c.conv);
    if (!call.current) { call.current = new Call(snap.me.id, redraw); if (want.current) { want.current = false; call.current.cam(true); } }
    call.current.sync(c.peers, id => wayOf(id) === 'helped');
    const q = early.current; early.current = [];
    q.forEach(e => call.current!.heard(e.from, e.data));
  }, [snap, early.current]);
  useEffect(() => () => call.current?.end(), []);
  const want = useRef(false);

  const people = useMemo(() => {
    const m = new Map<string, { name: string; hue: number; live: Live }>();
    snap?.groups?.forEach(g => g.members.forEach(x => m.set(x.id, x)));
    snap?.friends?.forEach(f => m.set(f.id, { name: nameOf(f), hue: f.hue, live: f.live }));
    if (snap?.me) m.set(snap.me.id, { name: snap.me.name, hue: snap.me.hue, live: { way: 'home', ms: 0 } });
    return m;
  }, [snap]);
  const wayOf = (id: string) => people.get(id)?.live?.way;
  const names = useCallback((id: string) => people.get(id)?.name ?? '?', [people]);
  const convs = useMemo<Conv[]>(() => [
    ...(snap?.friends ?? []).map(f => ({ id: f.id, name: nameOf(f), friend: f, live: !!f.live, last: f.last, unread: f.unread, muted: f.muted })),
    ...(snap?.groups ?? []).map(g => ({ id: g.id, name: g.name, group: g, live: g.members.some(m => m.id !== snap?.me?.id && m.live), last: g.last, unread: g.unread, muted: g.muted })),
  ].sort((a, b) => (b.last?.at ?? 0) - (a.last?.at ?? 0) || Number(b.live) - Number(a.live) || a.name.localeCompare(b.name)), [snap]);
  const here = convs.find(x => x.id === open);
  const joined = !here?.group || here.group.joined;

  useEffect(() => {
    if (!open || !here || !joined) { setMsgs([]); return; }
    let on = true;
    stick.current = true; setTop(false); setRe(null); setBad('');
    ask<Msg[]>({ do: 'page', conv: open }).then(l => { if (on) { setMsgs(l ?? []); setTop((l ?? []).length < 60); seen(); } }, () => {});
    setText(DRAFTS.get(open) ?? '');
    area.current?.focus();
    return () => { on = false; };
  }, [open, !!here, joined]);
  useEffect(() => { if (open) DRAFTS.set(open, text); }, [text]);

  const older = useRef<{ h: number } | null>(null);
  const more = () => {
    const el = scroll.current;
    if (!el || top || !msgs.length || older.current) return;
    older.current = { h: el.scrollHeight };
    ask<Msg[]>({ do: 'page', conv: open, before: msgs[0].id }).then(l => { if (!l?.length) { setTop(true); older.current = null; } else setMsgs(m => [...l.filter(x => !m.some(y => y.id === x.id)), ...m]); }, () => { older.current = null; });
  };
  useLayoutEffect(() => {
    const el = scroll.current;
    if (!el) return;
    if (older.current) { el.scrollTop += el.scrollHeight - older.current.h; older.current = null; } else if (stick.current) el.scrollTop = el.scrollHeight;
  }, [msgs, typing, !!c, big]);
  // the page got shorter or taller (a call opened above it, the window changed): its end stays in sight
  useEffect(() => {
    const el = scroll.current;
    if (!el) return;
    const o = new ResizeObserver(() => { if (stick.current) el.scrollTop = el.scrollHeight; });
    o.observe(el);
    return () => o.disconnect();
  }, [open, !!here, big]);
  useLayoutEffect(() => { const a = area.current; if (a) { a.style.height = 'auto'; a.style.height = Math.min(180, a.scrollHeight) + 'px'; } }, [text, open]);

  const told = useRef(0);
  const write = (v: string) => {
    setText(v);
    if (v && here && Date.now() - told.current > 3000) { told.current = Date.now(); ask({ do: 'typing', conv: here.id }).catch(() => {}); }
  };
  const post = () => {
    if (!here || !text.trim()) return;
    const was = text, to = re;
    setText(''); setRe(null); setBad(''); stick.current = true; told.current = 0;
    ask({ do: 'say', conv: here.id, text: was, re: to?.id ?? null }).catch(e => { setText(was); setRe(to); setBad(say(e)); });
  };
  const send = (paths: string[]) => {
    const conv = now.current.open;
    if (!conv) return;
    stick.current = true; setBad('');
    paths.slice(0, 20).reduce((p, path) => p.then(() => ask({ do: 'offer', conv, path }).then(() => {}, e => setBad(say(e)))), Promise.resolve());
  };
  const ring = (video: boolean) => { if (!here) return; setBad(''); want.current = video; ask({ do: 'start', conv: here.id }).catch(e => { want.current = false; setBad(say(e)); }); };
  const answer = (yes: boolean) => { const r = snap?.ringing; if (r && yes) setOpen(r.conv); ask({ do: 'answer', yes }).catch(() => {}); };

  const key = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') { if (menu) setMenu(false); else if (re) setRe(null); }
    if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'n') { e.preventDefault(); setSheet({ k: 'invite' }); }
  };

  if (!snap) return <div className="cw" />;
  if (!snap.on || !snap.runs) return <div className="cw"><Hello onDone={load} /></div>;

  const me = snap.me!;
  const f = loose(q.trim()), shown = convs.filter(x => !f || loose(x.name).includes(f));
  const friends = snap.friends ?? [];
  const last = [...msgs].reverse().find(m => !m.from && !m.call && !m.gone);
  const receipt = (m: Msg) => { const n = m.to?.length ?? 0; return !n ? '' : (m.seen?.length ?? 0) >= n ? T.read : (m.got?.length ?? 0) >= n ? T.got : m.to!.some(t => !m.got?.includes(t) && people.get(t)?.live) ? T.going : T.waits; };
  const ringing = snap.ringing;
  const line = (x: Conv) => {
    const m = x.last;
    if (x.group && !x.group.joined) return T.asks;
    if (x.friend?.blocked) return T.blocked;
    if (typing?.conv === x.id) return T.typing(names(typing.from));
    if (x.group?.going) return T.goes(x.group.going);
    if (!m) return x.friend ? (x.live ? T.here : T.away) : T.members(x.group!.members.length);
    const t = m.gone ? T.dropped : m.call ? (m.call.kind === 'talked' ? T.nTalked(span(m.call.secs)) : CALLS[m.call.kind] ?? T.nMissed) : m.file ? m.file.name : m.text ?? '';
    return m.call || m.gone ? t : !m.from ? `${T.you}: ${t}` : x.group ? `${names(m.from)}: ${t}` : t;
  };
  const when = (ms: number) => (daysAgo(ms, Date.now()) === 0 ? clock(ms) : shortDay(ms));

  return (
    <div className="cw" onKeyDown={key}>
      <aside className="side">
        <div className="side-head">
          <label className="find"><Ic n="search" size={14} /><input value={q} onChange={e => setQ(e.target.value)} placeholder={T.search} aria-label={T.search} spellCheck={false} /></label>
          <span className="addw" onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setMenu(false); }}>
            <button className="ib" aria-label={T.add} title={T.add} aria-expanded={menu} onClick={() => setMenu(m => !m)}><Ic n="plus" sw={2} size={15} /></button>
            {menu && <span className="menu" role="menu">
              <button role="menuitem" autoFocus onClick={() => { setMenu(false); setSheet({ k: 'invite' }); }}><Ic n="send" size={14} />{T.addFriend}</button>
              <button role="menuitem" onClick={() => { setMenu(false); setSheet({ k: 'join' }); }}><Ic n="key" size={14} />{T.useCode}</button>
              <button role="menuitem" disabled={!friends.some(x => !x.blocked)} onClick={() => { setMenu(false); setSheet({ k: 'room' }); }}><Ic n="people" size={14} />{T.newRoom}</button>
            </span>}
          </span>
        </div>
        <div className="list pl">
          {shown.map(x => (
            <button key={x.id} className={'who' + (x.id === open ? ' on' : '') + (x.unread && !x.muted ? ' new' : '')} aria-current={x.id === open} onClick={() => setOpen(x.id)}>
              {x.group ? <Faces list={x.group.members.filter(m => m.id !== me.id)} /> : <Face hue={x.friend!.hue} on={x.live} />}
              <span className="wt"><b>{x.name}{x.muted && <Ic n="mute" size={11} />}</b><small>{line(x)}</small></span>
              <span className="wr">{c?.conv === x.id || x.group?.going ? <i className="inc"><Ic n="phone" size={12} /></i> : x.last && <time>{when(x.last.at)}</time>}{x.unread > 0 && <em>{x.unread > 99 ? '99+' : x.unread}</em>}</span>
            </button>
          ))}
          {!shown.length && <p className="none">{f ? T.noMatch : T.noFriends}</p>}
          {!f && snap.waiting?.map(w => <div className="wait" key={w.id}><Face hue={0} on={false} size={26} /><span>{T.waiting}</span><button className="ib" title={T.stopWaiting} aria-label={T.stopWaiting} onClick={() => ask({ do: 'join-cancel', id: w.id }).catch(() => {})}><Ic n="x" sw={2} size={12} /></button></div>)}
        </div>
        <div className="side-foot"><button className="meb" onClick={() => invoke('settings_open', { page: 'call' }).catch(() => {})} title={T.settings}><Face hue={me.hue} on size={26} /><span>{me.name}</span><Ic n="tune" size={14} /></button></div>
      </aside>

      <main className={(c ? 'incall' : '') + (big ? ' big' : '')}>
        {ringing && (
          <div className="ringbar" role="alert">
            <Face hue={people.get(ringing.from)?.hue ?? 0} on size={34} talk />
            <b>{ringText(ringing, snap)}</b><span className="grow" />
            <button className="act bad" onClick={() => answer(false)}>{T.decline}</button><button className="act ok" onClick={() => answer(true)}>{T.answer}</button>
          </div>
        )}
        {c && call.current && <Stage call={call.current} c={c} me={me} people={people} gone={gone} big={big} onBig={() => setBig(b => !b)} name={convs.find(x => x.id === c.conv)?.name ?? ''} onLeave={() => ask({ do: 'leave' }).catch(() => {})} />}
        {!here ? (
          <div className="msgs"><div className="col blank"><div className="hello">
            <div className="orb"><Moon p={0.3} size={56} /></div>
            <h1>{T.helloTitle}</h1><p>{T.helloSub}</p>
            <div className="tries"><button onClick={() => setSheet({ k: 'invite' })}>{T.addFriend}</button><button onClick={() => setSheet({ k: 'join' })}>{T.useCode}</button></div>
          </div></div></div>
        ) : !joined ? (
          <div className="msgs"><div className="col blank"><div className="hello">
            <Faces list={here.group!.members.filter(m => m.id !== me.id)} size={72} /><h1>{here.name}</h1><p>{T.roomAsk(names(here.group!.owner), here.name)}</p>
            <div className="tries"><button onClick={() => { ask({ do: 'room-answer', id: here.id, yes: false }).catch(() => {}); setOpen(''); }}>{T.roomNo}</button><button onClick={() => ask({ do: 'room-answer', id: here.id, yes: true }).catch(() => {})}>{T.roomJoin}</button></div>
          </div></div></div>
        ) : <>
          <header>
            <button className="ttl2" onClick={() => setSheet({ k: 'info', id: here.id })} title={T.details}>
              {here.group ? <Faces list={here.group.members.filter(m => m.id !== me.id)} size={32} /> : <Face hue={here.friend!.hue} on={here.live} size={32} />}
              <span><b>{here.name}</b><small>{typing?.conv === here.id ? <i className="shim">{T.typing(names(typing.from))}</i> : here.friend ? (here.friend.blocked ? T.blocked : here.live ? wayName(here.friend.live) : here.friend.seen ? T.seen(when(here.friend.seen)) : T.never) : here.group!.members.filter(m => m.id !== me.id).map(m => m.name).join(', ')}</small></span>
            </button>
            {!c && !ringing && (here.group?.going ? <button className="act ok" onClick={() => ring(false)}><Ic n="phone" size={14} />{T.comeIn}</button> : <><button className="ib" disabled={!here.live || here.friend?.blocked} title={here.live ? T.call : T.e.offline} aria-label={T.call} onClick={() => ring(false)}><Ic n="phone" size={16} /></button><button className="ib" disabled={!here.live || here.friend?.blocked} title={here.live ? T.video : T.e.offline} aria-label={T.video} onClick={() => ring(true)}><Ic n="cam" size={16} /></button></>)}
          </header>
          <div className="line" />
          <div className="msgs" ref={scroll} onScroll={e => { const el = e.currentTarget; stick.current = el.scrollTop + el.clientHeight >= el.scrollHeight - 40; setLow(!stick.current); if (el.scrollTop < 80) more(); }}>
            <div className="col mc" role="log" aria-live="polite">
              {top && msgs.length > 0 && <small className="began">{T.start}</small>}
              {!msgs.length && <p className="began">{T.empty(here.name)}</p>}
              {msgs.map((m, i) => {
                const p = msgs[i - 1], day = !p || daysAgo(p.at, m.at) !== 0;
                const head = day || !!p?.call || p?.from !== m.from || m.at - p.at > 300_000;
                const r = m.re ? msgs.find(x => x.id === m.re) : undefined;
                const w = m.from ? people.get(m.from) : undefined;
                return (
                  <div key={m.id} className="mday">
                    {day && <div className="dayl"><span>{[T.today, T.yesterday][daysAgo(m.at, Date.now())] ?? dayName(m.at)}</span></div>}
                    <Bubble m={m} conv={here.id} me={me.id} name={names} head={head} who={here.group && m.from ? { name: w?.name ?? '?', hue: w?.hue ?? 0, on: !!w?.live } : undefined}
                      reTo={r ? { who: r.from ? names(r.from) : T.you, text: r.gone ? T.gone : r.text || r.file?.name || '' } : undefined} moving={moving[m.id] ?? snap.moving?.find(x => x.id === m.id)} onReply={x => { setRe(x); area.current?.focus(); }} />
                    {m === last && <small className="rcpt">{receipt(m)}</small>}
                  </div>
                );
              })}
            </div>
          </div>
          <div className="dock">
            <button className={'down' + (low ? ' on' : '')} tabIndex={low ? 0 : -1} aria-hidden={!low} title={T.down} aria-label={T.down} onClick={() => { stick.current = true; scroll.current?.scrollTo({ top: scroll.current.scrollHeight, behavior: 'smooth' }); }}><Ic n="chevd" sw={2} size={16} /></button>
            <form className="composer" onSubmit={e => { e.preventDefault(); post(); }}>
              {re && <div className="reb"><Ic n="answer" size={13} /><b>{re.from ? names(re.from) : T.you}</b><span>{re.text || re.file?.name}</span><button type="button" onClick={() => setRe(null)} aria-label={T.no} title={T.no}><Ic n="x" sw={2} size={12} /></button></div>}
              <div className="cb">
                <button type="button" className="rb" title={T.attach} aria-label={T.attach} disabled={here.friend?.blocked} onClick={() => invoke<string | null>('call_pick').then(p => { if (p) send([p]); }, () => {})}><Ic n="attach" size={17} /></button>
                <textarea ref={area} rows={1} value={text} maxLength={8000} disabled={here.friend?.blocked} placeholder={here.friend?.blocked ? T.blocked : T.write(here.name)} aria-label={T.write(here.name)} onChange={e => write(e.target.value)} onKeyDown={e => { if (e.key === 'Enter' && !e.shiftKey && !composing(e)) { e.preventDefault(); post(); } }} />
                <button className="rb go" title={T.send} aria-label={T.send} disabled={!text.trim()}><Ic n="send" sw={2} size={16} /></button>
              </div>
            </form>
            <div className={'note' + (bad ? ' on' : '')} role="status">{bad || '\u00a0'}</div>
          </div>
        </>}
        {over && here && joined && <div className="dropv"><span>{T.dropHere}</span></div>}
      </main>

      {sheet?.k === 'invite' && <Invite snap={snap} onClose={() => setSheet(null)} />}
      {sheet?.k === 'join' && <Join onClose={() => setSheet(null)} />}
      {sheet?.k === 'room' && <NewRoom friends={friends.filter(x => !x.blocked)} onClose={() => setSheet(null)} onMade={id => { setSheet(null); setOpen(id); }} />}
      {sheet?.k === 'info' && convs.some(x => x.id === sheet.id) && <Info c={convs.find(x => x.id === sheet.id)!} me={me.id} friends={friends} onClose={() => setSheet(null)} onGone={() => { setSheet(null); setOpen(''); }} />}
    </div>
  );
}

function ringText(r: Ring, s: Snap) {
  const room = r.room ?? s.groups?.find(g => g.id === r.conv)?.name;
  return room ? T.ringsRoom(r.name, room) : T.rings(r.name);
}

mount(<Window />);
