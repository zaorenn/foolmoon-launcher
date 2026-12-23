// MoonCall's friends in the notch: a row of moons, one for each, with what they are up to. A press
// opens one: a small push, a message, a call. A file dragged over the notch can be let go on a moon,
// and goes to that friend.
import { useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { api, on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { composing } from '../ui/text';
import { CallRow } from './callisle';
import { ask, brief, type CallNow, type Desk, doing, doingIcon, Face, type FileInfo, Hold, type Hearing, type Msg, PUSH, pushSign, RoomIcon, say, size, T, type Thing } from '../call/parts';
import { Duo, hearLine, listen } from '../call/hear';
import type { Pal } from '../call/pals';
import { T as W } from '../i18n/notch/friends';
import { L } from '../call/parts';
import { cue } from '../ui/sound';
import { quick } from './smart';
import './friends.css';

const N = W[L];
const Head = ({ p, size, talk }: { p: Pal; size: number; talk?: boolean }) => (p.group ? <RoomIcon name={p.name} size={size} /> : <Face who={p.id} hue={p.hue} on={p.on} size={size} talk={talk} />);

/** The moons a dragged file can be let go on; for one who is away it waits until they come. The one under the pointer is known by its data-pal. */
export function PalDrop({ pals, aim }: { pals: Pal[]; aim: string }) {
  const l = pals.slice(0, 6);
  if (!l.length) return null;
  return <div className="paldrop" aria-label={N.dropOn}>{l.map(p => <span key={p.id} data-pal={p.id} className={(aim === p.id ? 'on' : '') + (p.on ? '' : ' away')}><Head p={p} size={38} talk={aim === p.id} /><b>{p.name}</b></span>)}</div>;
}
/** The same moons to press, for what is chosen on the shelf. */
export function PalGive({ pals, ready, give }: { pals: Pal[]; ready: boolean; give: (pal: string) => void }) {
  return (
    <motion.div className="palgive" initial={{ opacity: 0, y: -6 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.16 }}>
      <small role="status">{ready ? N.toWhom : N.what}</small>
      <div className="paldrop" role="group" aria-label={N.toWhom}>{pals.slice(0, 6).map(p => <button key={p.id} disabled={!ready} className={p.on ? '' : 'away'} title={p.on ? p.name : `${p.name} · ${N.later}`} onClick={() => give(p.id)}><Head p={p} size={38} /><b>{p.name}</b></button>)}</div>
    </motion.div>
  );
}
/** Which friend's moon lies under a point of the window (in its own pixels). */
export const palAt = (x: number, y: number) => document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-pal]')?.dataset.pal ?? '';
/** Files are offered; text and links go as messages. */
export const sendTo = (pal: string, paths: string[], words: string[] = []) =>
  [...paths.map(path => ({ do: 'offer', conv: pal, path })), ...words.flatMap(w => w.match(/[^]{1,3900}/gu) ?? []).map(text => ({ do: 'say', conv: pal, text, re: null }))].slice(0, 20).reduce((p, x) => p.then(() => ask(x)), Promise.resolve() as Promise<unknown>);

/** What a friend wrote since one last looked, and what is said back from here: read without opening MoonCall.
 *  They count as read once they stood here for a moment. */
function useWords(p: Pal | undefined): Msg[] {
  const [words, set] = useState<{ of: string; list: Msg[] }>({ of: '', list: [] });
  const id = p?.id ?? '', unread = p?.unread ?? 0, shown = words.of === id && words.list.length > 0;
  const asks = useRef(0);
  const load = useRef((_: string, _n: number) => {});
  load.current = (of, n) => {
    const k = ++asks.current;
    ask<Msg[]>({ do: 'page', conv: of }).then(l => { if (k === asks.current) set({ of, list: (l ?? []).filter(m => !m.gone && !m.call).slice(-Math.min(3, Math.max(1, n))) }); }, () => {});
  };
  useEffect(() => { if (id && unread) load.current(id, unread); }, [id, unread]);
  useEffect(() => {
    if (!shown || !unread) return;
    const t = setTimeout(() => { ask({ do: 'read', conv: id }).catch(() => {}); }, 1200);
    return () => clearTimeout(t);
  }, [shown, unread, id]);
  // what is said while one looks joins them, one's own answer too; so does what becomes of a file
  const now = useRef({ id, shown }); now.current = { id, shown };
  useEffect(() => {
    const un = on<{ t: string; conv?: string }>('call', e => { if (['msg', 'edit', 'file'].includes(e.t) && now.current.shown && e.conv === now.current.id) load.current(now.current.id, 3); });
    return () => { un.then(f => f()); };
  }, []);
  return words.of === id ? words.list : [];
}

/** How far a file on its way is, or null. It is told a few times a second while it moves: when nothing is heard
 *  for a while the way broke off, and the row says it waits again instead of standing still. */
function useMoved(id: string): [number | null, () => void] {
  const [at, set] = useState<number | null>(null);
  useEffect(() => {
    let t = 0;
    const un = on<{ t: string; id?: string; at?: number }>('call', e => {
      if (e.t !== 'moved' || e.id !== id) return;
      set(e.at ?? 0);
      clearTimeout(t);
      t = window.setTimeout(() => set(null), 4000);
    });
    return () => { clearTimeout(t); un.then(f => f()); };
  }, [id]);
  return [at, () => set(null)];
}
/** A long name is cut before its ending: what kind of file it is always shows. */
export function FileName({ name }: { name: string }) {
  const i = name.lastIndexOf('.'), cut = i > 0 && name.length - i <= 9 ? i : name.length;
  return <b className="fname" title={name}><span>{name.slice(0, cut)}</span>{name.slice(cut)}</b>;
}
/** A file a friend offers: taken from here the way it is in MoonCall; one that can run, by holding on. */
function PalFile({ m, conv, who }: { m: Msg; conv: string; who?: string }) {
  const f = m.file as FileInfo;
  const [at, still] = useMoved(m.id);
  const [bad, setBad] = useState('');
  const go = (what: 'take' | 'cancel') => { setBad(''); still(); ask({ do: what, conv, id: m.id }).catch(e => setBad(say(e))); };
  const moves = at !== null && f.way === 'asked', st = moves ? T.left(size(Math.max(0, f.size - at))) : { offered: '', asked: T.fAsked, done: T.fDone, refused: T.fRefused, stopped: T.fStopped, failed: T.fFailed }[f.way];
  return (
    <div className={'palfile' + (f.danger ? ' danger' : '')}>
      <Ic n={f.danger ? 'alert' : 'doc'} size={18} />
      <span className="pt"><FileName name={f.name} /><small role="status">{bad || [who, size(f.size), st].filter(Boolean).join(' · ')}</small></span>
      {f.way === 'offered' && !moves && (f.danger ? <Hold className="ichip" label={T.fHold} holding={T.fHolding} onDone={() => go('take')} /> : <button className="ichip" onClick={() => go('take')}>{T.fTake}</button>)}
      {(f.way === 'stopped' || f.way === 'failed') && !moves && <button className="ichip" onClick={() => go('take')}>{T.fGo}</button>}
      {(moves || f.way === 'asked') && <button className="ichip" onClick={() => go('cancel')}>{T.fCancel}</button>}
      {f.way === 'done' && f.path && <button className="ichip" onClick={() => api.reveal(f.path!).catch(() => {})}>{T.fShow}</button>}
      {f.danger && f.way !== 'done' && <p>{T.fDanger}</p>}
      {moves && <i className="palbar" style={{ transform: `scaleX(${Math.min(1, at / f.size)})` }} />}
    </div>
  );
}

/** What was put into the pool since one last looked. It stays here while one looks, and counts as seen after a moment. */
function useFresh(p: Pal | undefined): Thing[] {
  const [got, set] = useState<{ of: string; list: Thing[] }>({ of: '', list: [] });
  const id = p?.id ?? '', fresh = p?.fresh ?? 0;
  const kept = useRef({ of: '', ids: new Set<string>() });
  const load = useRef(() => {});
  load.current = () => {
    if (!id) return;
    ask<Thing[]>({ do: 'pool', conv: id }).then(l => {
      if (now.current !== id) return;
      if (kept.current.of !== id) kept.current = { of: id, ids: new Set() };
      for (const x of l ?? []) if (x.new) kept.current.ids.add(x.id);
      set({ of: id, list: (l ?? []).filter(x => kept.current.ids.has(x.id)) });
    }, () => {});
  };
  const now = useRef(id); now.current = id;
  useEffect(() => { if (fresh) load.current(); }, [id, fresh]);
  const shown = got.of === id && got.list.length > 0;
  useEffect(() => {
    if (!shown || !fresh) return;
    const t = setTimeout(() => { ask({ do: 'pool-seen', conv: id }).catch(() => {}); }, 1600);
    return () => clearTimeout(t);
  }, [shown, fresh, id]);
  useEffect(() => {
    if (!shown) return;
    let t = 0;
    const un = on<{ t: string; conv?: string }>('call', e => { if (e.t === 'pool' && e.conv === id) { clearTimeout(t); t = window.setTimeout(() => load.current(), 90); } });
    return () => { clearTimeout(t); un.then(f => f()); };
  }, [shown, id]);
  return got.of === id ? got.list : [];
}
const KIND: Record<Thing['kind'], string> = { file: 'doc', look: 'palette', widget: 'box', link: 'globe', note: 'pen' };
function PoolRow({ x, conv, open }: { x: Thing; conv: string; open: () => void }) {
  const [at, still] = useMoved(x.id);
  const [bad, setBad] = useState('');
  const [did, setDid] = useState(false);
  useEffect(() => {
    if (!x.wanted) return;
    // no room for it on this PC: it is not waited for any more
    const un = on<{ t: string; conv?: string }>('call', e => { if (e.t === 'pool-bad' && e.conv === conv) { still(); setBad(T.pDisk); } });
    return () => { un.then(f => f()); };
  }, [x.wanted, conv]);
  const go = (what: 'pool-take' | 'pool-stop') => { setBad(''); still(); ask({ do: what, conv, id: x.id }).catch(e => setBad(say(e))); };
  const got = x.path || !x.wanted ? null : at ?? x.got, moves = got !== null, danger = x.danger && !x.path;
  const copy = () => navigator.clipboard.writeText(x.code).then(() => { setDid(true); setTimeout(() => setDid(false), 1600); }, () => {});
  return (
    <div className={'palfile' + (danger ? ' danger' : '')}>
      <Ic n={danger ? 'alert' : KIND[x.kind]} size={18} />
      <span className="pt"><FileName name={x.name} /><small role="status">{bad || [x.who, moves ? T.left(size(Math.max(0, x.size - got))) : x.wanted ? T.pWaits : N.inPool, !moves && x.size > 0 && size(x.size)].filter(Boolean).join(' · ')}</small></span>
      {x.kind === 'file' && (x.path ? <button className="ichip" onClick={() => api.reveal(x.path!).catch(() => {})}>{T.fShow}</button>
        : moves || x.wanted ? <button className="ichip" onClick={() => go('pool-stop')}>{T.fCancel}</button>
        : danger ? <Hold className="ichip" label={T.fHold} holding={T.fHolding} onDone={() => go('pool-take')} />
        : <button className="ichip" onClick={() => go('pool-take')}>{T.pTake}</button>)}
      {x.kind === 'link' && <button className="ichip" onClick={() => invoke('open_link', { target: x.code }).catch(() => {})}>{T.pOpen}</button>}
      {x.kind === 'note' && <button className="ichip" onClick={copy}>{did ? T.copied : T.copy}</button>}
      {(x.kind === 'look' || x.kind === 'widget') && <button className="ichip" onClick={open}>{T.pOpen}</button>}
      {danger && <p>{T.fDanger}</p>}
      {moves && <i className="palbar" style={{ transform: `scaleX(${Math.min(1, got / x.size)})` }} />}
    </div>
  );
}

/** On the card of a message from MoonCall: the file it speaks of, or what was put into the pool, to be taken
 *  on the spot. Until it is found, and for any other message, the words themselves. */
export function CardThing({ conv, text, found, children }: { conv: string; text: string; found: (yes: boolean) => void; children: React.ReactNode }) {
  const [file, setFile] = useState<Msg | null>(null);
  const [thing, setThing] = useState<Thing | null>(null);
  useEffect(() => {
    let live = true, id = '', kind: '' | 'file' | 'pool' = '';
    const look = async () => {
      if (kind !== 'pool') {
        const m = (await ask<Msg[]>({ do: 'page', conv }).catch(() => null))?.filter(x => (id ? x.id === id : x.from)).pop();
        if (!live) return;
        // only the last thing they sent: words that name an older file stay words
        if (m && (id || (m.file && text.endsWith(`: ${m.file.name}`)))) { kind = 'file'; id = m.id; return setFile(m.gone ? null : m); }
      }
      if (kind !== 'file') {
        const x = (await ask<Thing[]>({ do: 'pool', conv }).catch(() => null))?.find(x => (id ? x.id === id : x.new && text.includes(`: ${x.name}`)));
        if (!live) return;
        if (x) { kind = 'pool'; id = x.id; }
        if (x || id) setThing(x ?? null);
      }
    };
    look();
    const un = on<{ t: string; conv?: string }>('call', e => { if (id && ['edit', 'file', 'pool'].includes(e.t) && e.conv === conv) look(); });
    return () => { live = false; un.then(f => f()); };
  }, [conv, text]);
  const has = !!(file || thing);
  useEffect(() => { found(has); }, [has]);
  if (file) return <PalFile m={file} conv={conv} />;
  if (thing) return <PoolRow x={thing} conv={conv} open={() => invoke('call_open', { conv }).catch(() => {})} />;
  return <>{children}</>;
}

/** What just went to whom, or came from whom, for a moment. */
export function PalsPanel({ pals, focus, note, pet, hearing, call, desk }: { call: CallNow | null; desk: Desk | null; hearing: Hearing; pals: Pal[]; focus: () => void; note: string; pet?: React.ReactNode }) {
  const [sel, setSel] = useState('');
  const [text, setText] = useState('');
  const [told, setTold] = useState('');
  const [fly, setFly] = useState<{ e: string; n: number } | null>(null);
  const row = useRef<HTMLDivElement>(null);
  const t = useRef(0);
  useEffect(() => () => clearTimeout(t.current), []);
  // whoever wrote comes first, and stays while they are read
  const first = useRef('');
  first.current ||= (pals.find(x => x.unread) ?? pals.find(x => x.on) ?? pals[0])?.id ?? '';
  const p = pals.find(x => x.id === (sel || first.current)) ?? pals.find(x => x.on) ?? pals[0];
  const words = useWords(p);
  const fresh = useFresh(p);
  const tell = (s: string) => { setTold(s); clearTimeout(t.current); t.current = window.setTimeout(() => setTold(''), 2600); };
  if (!p) return null;
  const push = (kind: string) => ask({ do: 'nudge', to: p.id, kind }).then(() => { setFly({ e: pushSign(kind), n: Date.now() }); tell(N.pushed(p.name)); }, e => tell(say(e)));
  const post = (short?: string) => { const v = (short ?? text).trim(); if (!v) return; if (!short) setText(''); ask({ do: 'say', conv: p.id, text: v, re: null }).then(() => { cue('done'); tell(p.on ? N.sent : N.later); }, e => { if (!short) setText(v); tell(say(e)); }); };
  // short answers to what was said last, until something is written
  const last = words[words.length - 1], fits = !text && last?.from && last.text ? quick(last.text, L === 'tr' ? 'tr' : 'en') : [];
  const along = hearing.along?.who.id === p.id ? hearing.along : null, ear = hearing.ears.some(x => x.id === p.id);
  const hear = () => listen(p.id, !along).then(() => {}, e => tell(say(e)));
  const open = (conv: string) => invoke('call_open', { conv }).catch(() => {});
  const line = p.group ? (p.going ? T.goes(p.going) : p.on ? T.online : T.offline) : p.on ? doing(p.status) || T.online : T.away;
  return (
    <motion.div className="pals" key="pals" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }} onClick={e => e.stopPropagation()}>
      <div className="shead">{pet ?? <Ic n="people" sw={2} size={14} />}<b>{N.title}</b><small>{pals.filter(x => x.on && !x.group).length || ''}</small><span className="sp" /><button className="sbtn" onClick={() => open(p.id)}>{N.open}</button></div>
      {call && <CallRow c={call} d={desk} />}
      <div className="palrow" ref={row} role="listbox" aria-label={N.title} onWheel={e => { const r = row.current; if (r && r.scrollWidth > r.clientWidth && e.deltaY) { r.scrollLeft += e.deltaY; e.stopPropagation(); } }}>
        {pals.slice(0, 24).map(x => (
          <button key={x.id} role="option" aria-selected={x.id === p.id} data-pal={x.id} className={'pal' + (x.id === p.id ? ' on' : '') + (x.on ? '' : ' away')} title={x.name} onClick={() => setSel(x.id)} onDoubleClick={() => open(x.id)}>
            <span className="pf"><Head p={x} size={42} />{x.status?.mood && <i>{x.status.mood}</i>}{x.unread + x.fresh > 0 && <em>{x.unread + x.fresh > 9 ? '9+' : x.unread + x.fresh}</em>}</span>
            <b>{x.name}</b>
          </button>
        ))}
      </div>
      <div className="palcard">
        <span className="pt"><b>{p.name}</b><small className={told || note ? 'told' : ''} role="status">{!told && !note && doingIcon(p.status) && <Ic n={doingIcon(p.status)} sw={2} size={11} />}{told || note || (along ? hearLine(along) : ear ? T.hYou(p.name) : line)}</small></span>
        {!p.group && p.on && (along || (p.status?.doing?.kind === 'music' && !ear)) && <button className={'ib' + (along ? ' on' : '')} aria-pressed={!!along} title={along ? T.hLeave : T.hear} aria-label={along ? T.hLeave : T.hear} onClick={hear}><Ic n="phones" sw={2} /></button>}
        {!p.group && p.on && <span className="pushes" role="group" aria-label={T.push}>{PUSH.slice(0, 5).map(([k, e]) => <button key={k} title={T.pushes[k]} aria-label={T.pushes[k]} onClick={() => push(k)}>{e}</button>)}</span>}
        <button className="ib" title={T.attach} aria-label={T.attach} onClick={() => invoke<string[]>('call_pick').then(l => { if (l?.length) sendTo(p.id, l).then(() => tell(p.on ? N.sent : N.later), e => tell(say(e))); }, () => {})}><Ic n="attach" sw={2} /></button>
        <button className="ib" disabled={!p.on} title={p.going ? T.comeIn : T.call} aria-label={p.going ? T.comeIn : T.call} onClick={() => ask({ do: 'start', conv: p.id }).then(() => open(p.id), e => tell(say(e)))}><Ic n="phone" sw={2} /></button>
        {fly && <i key={fly.n} className="flown" aria-hidden="true">{fly.e}</i>}
      </div>
      <AnimatePresence initial={false}>
        {words.length > 0 && (
          <motion.div key={p.id} className="palwords" role="log" aria-label={N.wrote(p.name)} initial={{ opacity: 0, y: -6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.16 }}>
            {words.map(m => m.file && m.from ? <PalFile key={m.id} m={m} conv={p.id} who={p.group ? p.names?.[m.from] : undefined} /> : <button key={m.id} className={m.from ? '' : 'me'} title={brief(m)} onClick={() => open(p.id)}>{p.group && m.from && <b>{p.names?.[m.from] ?? '?'}</b>}{m.file && <Ic n="doc" sw={2} size={12} />}<span>{brief(m)}</span></button>)}
          </motion.div>
        )}
      </AnimatePresence>
      {fits.length > 0 && <div className="ichips" role="group" aria-label={N.short}>{fits.map(x => <button key={x} className="ichip" onClick={() => post(x)}>{x}</button>)}</div>}
      {fresh.length > 0 && (
        <div className="palpool" role="group" aria-label={N.newIn}>
          {fresh.slice(0, 2).map(x => <PoolRow key={x.id} x={x} conv={p.id} open={() => open(p.id)} />)}
          {fresh.length > 2 && <button className="ichip" onClick={() => open(p.id)}>{N.more(fresh.length - 2)}</button>}
        </div>
      )}
      <div className="palsay">
        <input value={text} maxLength={2000} placeholder={T.write(p.name)} aria-label={T.write(p.name)} onPointerDown={focus} onFocus={focus} onChange={e => setText(e.target.value)} onKeyDown={e => { e.stopPropagation(); if (e.key === 'Enter' && !composing(e)) { e.preventDefault(); post(); } if (e.key === 'Escape') e.currentTarget.blur(); }} />
        <button className="ib" disabled={!text.trim()} title={T.send} aria-label={T.send} onClick={() => post()}><Ic n="send" sw={2} /></button>
      </div>
    </motion.div>
  );
}

export type Pushed = { n: number; from: string; name: string; hue: number; kind: string };
/** Somebody's small push: it comes down for a moment, and one press gives it back. */
export function useNudge(quiet: boolean): { nudge: Pushed | null; close: () => void; hold: (v: boolean) => void } {
  const [nudge, set] = useState<Pushed | null>(null);
  const [held, hold] = useState(false);
  const q = useRef(quiet);
  q.current = quiet;
  useEffect(() => {
    const un = on<{ t: string; from: string; name: string; hue?: number; kind: string; muted?: boolean }>('call', e => {
      // while one focuses, only the call to focus together comes through
      if (e.t !== 'nudge' || e.muted || (q.current && e.kind !== 'focus')) return;
      cue('got');
      set({ n: Date.now(), from: e.from, name: e.name, hue: e.hue ?? 0, kind: e.kind });
    });
    return () => { un.then(f => f()); };
  }, []);
  useEffect(() => { if (!nudge || held) return; const t = setTimeout(() => set(null), 5200); return () => clearTimeout(t); }, [nudge, held]);
  return { nudge, close: () => { set(null); hold(false); }, hold };
}
export function NudgeCard({ n, close, hold }: { n: Pushed; close: () => void; hold: (v: boolean) => void }) {
  const [back, setBack] = useState('');
  const hears = n.kind === 'hear';
  const give = () => ask({ do: 'nudge', to: n.from, kind: n.kind }).then(() => { setBack(N.back); setTimeout(close, 1100); }, e => setBack(say(e)));
  return (
    <motion.div className={'msg nudgec ' + n.kind} initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.16 }} onClick={e => e.stopPropagation()} onMouseEnter={() => hold(true)} onMouseLeave={() => hold(false)} role="status">
      <span className="nf"><Face hue={n.hue} on size={40} /><i aria-hidden="true">{hears ? '🎧' : pushSign(n.kind)}</i></span>
      <div className="who"><b>{n.name}</b><small>{back || T.pushed[n.kind]?.(n.name).replace(n.name, '').trim() || ''}</small></div>
      <span className="sp" />
      {!hears && <button className="nb" onClick={give} disabled={!!back}>{pushSign(n.kind)}<span>{N.giveBack}</span></button>}
      <button className="ib" title={T.toMsg} aria-label={T.toMsg} onClick={() => { invoke('call_open', { conv: n.from }).catch(() => {}); close(); }}><Ic n="chats" sw={2} /></button>
    </motion.div>
  );
}

/** Under the song in the notch: who hears it at the same second. */
export function HearRow({ h }: { h: Hearing }) {
  const a = h.along, e = h.ears;
  if (!a && !e.length) return null;
  return (
    <div className="hrow" role="status">
      <Duo hues={a ? [a.who.hue, ...e.map(x => x.hue)] : e.map(x => x.hue)} still={!!a && a.state !== 'playing'} size={18} />
      <span>{a ? T.hWith(a.who.name) : e.length > 1 ? T.hMany(e.length) : T.hYou(e[0].name)}</span>
      {a && <button onClick={() => listen(a.who.id, false).catch(() => {})}>{T.hLeave}</button>}
    </div>
  );
}
