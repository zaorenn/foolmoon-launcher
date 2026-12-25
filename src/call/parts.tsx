// The small pieces MoonCall's window, its card in the notch and its page in Settings share.
import type { Move } from './move';
import { useEffect, useRef, useState, useId } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang } from '../ui/bridge';
import { litPath } from '../ui/moon';
import * as i18n from '../i18n/call/main';
import * as more from '../i18n/call/more';
import './faces.css';
import { type Look, type Pic, useLook } from './looks';

export const L = lang();
export const T = i18n.T[L];
export const M = more.T[L];
const loc = L === 'tr' ? 'tr-TR' : 'en-US';

export type Live = { way: 'home' | 'direct' | 'helped'; ms: number } | null;
/** One thing in a pool. */
export type Thing = { id: string; by: string; who: string; hue: number; at: number; kind: 'file' | 'look' | 'widget' | 'link' | 'note'; name: string; about?: string; size: number; code: string; danger: boolean; mine: boolean; canRemove: boolean; new: boolean; path: string | null; has: string[]; wanted: boolean; got: number | null };
export type FileInfo = { name: string; size: number; path?: string; way: 'offered' | 'asked' | 'done' | 'refused' | 'stopped' | 'failed'; danger: boolean; taken?: string[] };
/** How a friend says they are: a sign, a line, and what they do right now if they let it be seen. */
export type Status = { mood?: string; line?: string; until?: number; doing?: { kind: 'music' | 'focus' | 'play'; a?: string; b?: string; until?: number } | null };
/** Who listens along here, and the friend whose music plays here (src-tauri/src/hear.rs). */
export type Ear = { id: string; name: string; hue: number };
export type Hearing = { along: { who: Ear; state: 'asking' | 'finding' | 'starting' | 'playing' | 'paused' | 'advert' | 'missing'; a?: string | null; b?: string | null } | null; ears: Ear[] };
export type Gift = { kind: 'look' | 'widget' | 'focus' | 'song' | 'voice' | 'poll'; name: string; code: string };
export type Pool = { n: number; new: number } | null;
/** What an address in a message leads to, as its sender's PC saw it. */
export type LinkInfo = { url: string; title: string; about?: string; pic?: string };
export type Msg = { id: string; from?: string; at: number; text?: string; re?: string; file?: FileInfo; gift?: Gift; call?: { kind: string; secs: number }; to?: string[]; got?: string[]; seen?: string[]; react?: Record<string, string>; /** Kept above the conversation. */ pin?: boolean; gone?: boolean; edited?: number; fwd?: boolean; /** When it goes by itself. */ until?: number; link?: LinkInfo };
/** Written now, to be sent then. */
export type Later = { id: string; conv: string; at: number; text: string; re?: string };
export type Friend = { id: string; name: string; nick: string; hue: number; seen: number; blocked: boolean; muted: boolean; live: Live; last: Msg | null; unread: number; status?: Status | null; pool?: Pool; look?: Look | null; fade?: number; /** What is written while they are away waits for them on the server. */ post?: boolean };
export type Member = { id: string; name: string; hue: number; joined: boolean; live: Live };
export type Channel = { id: string; name: string; quiet: boolean; last: Msg | null; unread: number; pool?: Pool; fade?: number; going?: number };
export type Group = { id: string; name: string; owner: string; joined: boolean; muted: boolean; members: Member[]; last: Msg | null; unread: number; going?: number; pool?: Pool; code?: { code: string; until: number } | null; mods?: string[]; fade?: number; channels?: Channel[] };
export type CallNow = { id: string; conv: string; peers: string[]; asked: string[]; since: number };
export type Ring = { id: string; conv: string; from: string; name: string; hue?: number | null; room?: string | null; muted?: boolean };
export type Snap = {
  on: boolean; runs: boolean; folder: string; /** The privacy level (Settings ▸ Privacy). */ veil?: string;
  me?: { id: string; name: string; hue: number; status?: Status; look?: Look; /** Not shown as here. */ unseen?: boolean; /** Friends are not told what was read. */ quietRead?: boolean }; share?: { music: boolean; focus: boolean; play: boolean }; ways?: { helpers: 'free' | 'own' | 'off'; own: string; hide: boolean }; online?: boolean;
  friends?: Friend[]; groups?: Group[]; invites?: { code: string; until: number }[]; waiting?: { id: string; until: number }[];
  hearing?: Hearing; call?: CallNow | null; ringing?: Ring | null; moving?: { id: string; peer: string; at: number; size: number; out: boolean; conv?: string; name?: string; pool?: boolean }[]; /** Files friends send come in without a question. */ welcome?: boolean; /** Short sounds in a call. */ cues?: boolean;
  later?: Later[]; /** The account carries letters now; and whether that is wanted. */ post?: boolean; postOn?: boolean; /** Addresses get a preview. */ links?: boolean;
  /** The backup on a server of one's own. */
  keep?: import('./backup').Kept;
};

/** "12 MB/s · 40 s left", as far as it is known. */
export const pace = (m: Move) => (m.v && m.v > 1 ? `${T.perSec(size(m.v))} · ${T.eta(Math.max(1, Math.round((m.size - m.at) / m.v)))}` : T.left(size(Math.max(0, m.size - m.at))));

/** One conversation of the list: a friend, or a group. */
export type Conv = { id: string; name: string; group?: Group; friend?: Friend; live: boolean; last: Msg | null; unread: number; muted: boolean; channel?: Channel };
export type People = Map<string, { name: string; hue: number; live: Live }>;
export const nameOf = (f: Friend) => f.nick || f.name;
export const wayName = (l: Live) => (l ? T[l.way] : T.away);
/** Why a call came to nothing. */
export const CALLS: Record<string, string> = { missed: T.nMissed, declined: T.nDeclined, busy: T.nBusy, 'no-answer': T.nNo };
const callNote = (k: { kind: string; secs: number }) => (k.kind === 'talked' ? T.nTalked(span(k.secs)) : k.kind === 'fade' ? (k.secs ? M.fadeOn(M.fades.find(f => f[0] === String(k.secs))?.[1] ?? span(k.secs)) : M.fadeEnd) : CALLS[k.kind] ?? T.nMissed);

export const ask = <R = null,>(what: { do: string } & Record<string, unknown>) => invoke<R>('call_do', { what });
/** A message in one line, for a list. */
export const brief = (m: Msg) => (m.gone ? T.dropped : m.call ? callNote(m.call) : m.file ? m.file.name : m.gift ? (m.gift.kind === 'voice' ? m.gift.name : `${{ focus: T.gFocus, look: T.gLook, widget: T.gWidget, song: T.gSong, poll: T.gPoll }[m.gift.kind]} · ${m.gift.name}`) : m.text ?? '');
/** The status in one line, what is done right now first: that is what changes. */
export const doing = (s: Status | null | undefined, now = Date.now()) => {
  const d = s?.doing;
  if (d?.kind === 'focus' && (d.until ?? 0) > now) return T.sFocus(Math.max(1, Math.round((d.until! - now) / 60_000)));
  if (d?.kind === 'play' && d.a) return T.sPlay(d.a);
  if (d?.kind === 'music' && d.a) return d.b ? `${d.a} · ${d.b}` : d.a;
  return s?.line ?? '';
};
export const doingIcon = (s: Status | null | undefined, now = Date.now()) => (s?.doing?.kind === 'focus' && (s.doing.until ?? 0) > now ? 'timer' : s?.doing?.kind === 'play' && s.doing.a ? 'play' : s?.doing?.kind === 'music' && s.doing.a ? 'note' : '');
/** The small pushes, and what each looks like. */
export const PUSH: [string, string][] = [['poke', '👉'], ['wave', '👋'], ['heart', '❤️'], ['coffee', '☕'], ['laugh', '😂'], ['focus', '🌙']];
export const pushSign = (kind: string) => PUSH.find(p => p[0] === kind)?.[1] ?? '👋';
export const say = (why: unknown) => T.e[String(why)] ?? T.e.other;

export const clock = (ms: number) => new Date(ms).toLocaleTimeString(loc, { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' });
export const dayName = (ms: number) => new Date(ms).toLocaleDateString(loc, { weekday: 'long', day: 'numeric', month: 'long' });
export const shortDay = (ms: number) => new Date(ms).toLocaleDateString(loc, { day: 'numeric', month: 'short' });
/** How the call stands, as the window it lives in tells the notch. */
export type Desk = { mic: boolean; deaf: boolean; me: string; name: string; who: { id: string; name: string; hue: number }[] };
export { type Move, moved } from './move';
/** Room on the server, counted as it is given: 25 MB are 25 times 1024 times 1024. */
export const room = (n: number) => (n < 1048576 ? `${Math.ceil(n / 1024)} KB` : `${(Math.round(n / 104857.6) / 10).toLocaleString(loc)} MB`);
export const size = (b: number) => (b < 1000 ? `${b} B` : b < 1e6 ? `${Math.round(b / 1000)} KB` : b < 1e9 ? `${(b / 1e6).toLocaleString(loc, { maximumFractionDigits: 1 })} MB` : `${(b / 1e9).toLocaleString(loc, { maximumFractionDigits: 2 })} GB`);
export const span = (s: number) => { const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, x = String(Math.floor(s) % 60).padStart(2, '0'); return h ? `${h}:${String(m).padStart(2, '0')}:${x}` : `${m}:${x}`; };

/** Somebody as a moon in their colour: nearly full while they are here, a thin crescent while away. */
export function Face({ hue, on, size = 34, talk = false, who, look, pic: given }: { hue: number; on: boolean; size?: number; talk?: boolean; /** Whose it is: drawn the way they chose. */ who?: string; look?: Look; /** The picture of one who is no friend yet. */ pic?: Pic }) {
  const known = useLook(who), l = look ?? known, two = useId(), pic = look ? given : known?.face;
  return (
    <span className={'face' + (on ? ' on' : '') + (talk ? ' talk' : '') + (size >= 64 ? ' big' : '')} style={{ width: size, height: size, ['--hue' as string]: hue }} aria-hidden="true">
      {pic ? <><img src={pic.still} alt="" draggable={false} />{pic.moves && <img className="alive" src={pic.moves} alt="" draggable={false} />}</> : <svg viewBox="0 0 24 24">
        {l?.hue2 != null && <linearGradient id={two} x1="0" y1="0" x2="1" y2="1"><stop stopColor={`hsl(${hue} 78% 72%)`} /><stop offset="1" stopColor={`hsl(${l.hue2} 78% 66%)`} /></linearGradient>}
        <circle cx="12" cy="12" r="11" className="fd" /><path d={litPath(on ? 0.42 : 0.1, 12, 12, 11)} className="fl" style={l?.hue2 != null && on ? { fill: `url(#${two})` } : undefined} />
      </svg>}
      {l?.edge && size >= 24 && <Edge kind={l.edge} hue={hue} hue2={l.hue2 ?? hue} />}
    </span>
  );
}
const STARS = [[4, 9, 2.2], [36.5, 12, 2.8], [33, 34.5, 1.8], [6.5, 32, 2.600], [20, 0.8, 1.5]];
/** A ring that swells and falls twelve times. */
const TIDE = Array.from({ length: 73 }, (_, i) => { const a = (i / 72) * Math.PI * 2, r = 18.8 + Math.sin(a * 12) * 0.9; return `${i ? 'L' : 'M'}${(20 + Math.cos(a) * r).toFixed(2)} ${(20 + Math.sin(a) * r).toFixed(2)}`; }).join('') + 'Z';
/** What goes round a face. */
function Edge({ kind, hue, hue2 }: { kind: string; hue: number; hue2: number }) {
  const two = useId();
  return (
    <svg className={'edge ' + kind} viewBox="0 0 40 40" style={{ ['--hue2' as string]: hue2 }}>
      {kind === 'aurora' && <linearGradient id={two} x1="0" y1="0" x2="1" y2="1"><stop stopColor={`hsl(${hue} 85% 68%)`} /><stop offset=".5" stopColor={`hsl(${hue2} 90% 72%)`} stopOpacity=".25" /><stop offset="1" stopColor={`hsl(${hue2} 88% 64%)`} /></linearGradient>}
      {kind === 'tide' ? <path d={TIDE} /> : kind === 'stars' ? STARS.map(([x, y, r]) => <path key={x} className="sat" d={`M${x} ${y - r}Q${x} ${y} ${x + r} ${y}Q${x} ${y} ${x} ${y + r}Q${x} ${y} ${x - r} ${y}Q${x} ${y} ${x} ${y - r}Z`} />) : <circle cx="20" cy="20" r="18.6" style={kind === 'aurora' ? { stroke: `url(#${two})` } : undefined} />}
      {kind === 'petals' && Array.from({ length: 10 }, (_, i) => <ellipse key={i} className="sat" cx="20" cy="1.200" rx="2" ry="3.400" transform={`rotate(${i * 36} 20 20)`} />)}
      {kind === 'gems' && [45, 135, 225, 315].map(a => <path key={a} className="sat" d="M20-2.500l2.800 3.900L20 5.300l-2.800-3.900Z" transform={`rotate(${a} 20 20)`} />)}
      {kind === 'flame' && Array.from({ length: 12 }, (_, i) => <path key={i} className="sat" d={i % 2 ? 'M17.500 2.600Q20.500 0 20-2.800Q23.500 0 22.500 2.600Z' : 'M17 2.600Q20 1 20.800-5.500Q24.500-.5 23 2.600Z'} transform={`rotate(${i * 30} 20 20)`} />)}
      {kind === 'crown' && <path className="sat" d="M11.500 2.500 10-6l5.500 3.800L20-8.500l4.500 6.300L30-6l-1.500 8.500Q20-.8 11.500 2.500Z" />}
      {kind === 'ears' && <><path className="sat" d="M3.500 11.500 3-4.500 15 2Q8 5 3.500 11.500Z" /><path className="sat" d="M36.500 11.500 37-4.500 25 2Q32 5 36.500 11.500Z" /></>}
      {kind === 'halo' && <ellipse cx="20" cy="-3.500" rx="10.500" ry="2.900" />}
      {kind === 'phases' && Array.from({ length: 8 }, (_, i) => <g key={i} transform={`rotate(${i * 45} 20 20)`}><circle className="off" cx="20" cy="0.500" r="2.300" />{i > 0 && <path className="sat" d={litPath(i / 8, 20, 0.5, 2.3)} />}</g>)}
      {kind === 'comet' && Array.from({ length: 9 }, (_, i) => <circle key={i} className="sat" cx="20" cy="1" r={2.6 - i * 0.26} opacity={1 - i * 0.1} transform={`rotate(${40 - i * 11} 20 20)`} />)}
      {kind === 'constellation' && <><path d="M3.500 11 11 2.500 20 0.500 30.500 3.500 37.500 13M35.500 30 26 38.500 13.500 38 4.500 30.500" />{[[3.5, 11, 1.4], [11, 2.5, 1.9], [20, 0.5, 1.3], [30.5, 3.5, 2.2], [37.5, 13, 1.4], [35.5, 30, 1.9], [26, 38.5, 1.3], [13.5, 38, 1.8], [4.5, 30.5, 1.4]].map(([x, y, r]) => <circle key={x} className="sat" cx={x} cy={y} r={r} />)}</>}
      {kind === 'eclipse' && <circle className="sat" cx="33.2" cy="6.8" r="2.400" />}
      {kind === 'orbit' && <circle className="sat" cx="33.2" cy="6.8" r="3" />}
    </svg>
  );
}
/** Somebody with a dot that says whether they are there, as in every list of people. */
export function Avatar({ hue, on, size = 32, talk = false, who }: { hue: number; on: boolean; size?: number; talk?: boolean; who?: string }) {
  return <span className={'av2' + (on ? ' on' : '')} style={{ width: size, height: size }}><Face who={who} hue={hue} on={on} size={size} talk={talk} /><i /></span>;
}
/** A group's own button: its first letters on a colour that stays the same. */
export function RoomIcon({ name, size = 48 }: { name: string; size?: number }) {
  const hue = HUES[[...name].reduce((n, c) => n + c.codePointAt(0)!, 0) % HUES.length];
  const two = name.trim().split(/\s+/).slice(0, 2).map(w => [...w][0] ?? '').join('').toLocaleUpperCase(loc);
  return <span className="room" style={{ width: size, height: size, fontSize: Math.round(size * 0.36), ['--hue' as string]: hue }} aria-hidden="true">{two || '?'}</span>;
}
/** A group: the moons of its people, one behind the other. */
export function Faces({ list, size = 34 }: { list: { id?: string; hue: number; live: Live }[]; size?: number }) {
  const two = list.slice(0, 2), s = two.length > 1 ? Math.round(size * 0.72) : size;
  return <span className="faces" style={{ width: size, height: size }}>{two.map((m, i) => <Face key={i} who={m.id} hue={m.hue} on={!!m.live} size={s} />)}</span>;
}

const HOLD = 900;
/** Something that is not done by a stray click: it wants to be held down, by hand or by key. */
export function Hold({ label, holding, onDone, className = '' }: { label: string; holding: string; onDone: () => void; className?: string }) {
  const [down, setDown] = useState(false);
  const t = useRef(0);
  const start = () => { if (t.current) return; setDown(true); t.current = window.setTimeout(() => { t.current = 0; setDown(false); onDone(); }, HOLD); };
  const stop = () => { clearTimeout(t.current); t.current = 0; setDown(false); };
  useEffect(() => stop, []);
  return (
    <button type="button" className={'hold ' + className + (down ? ' held' : '')} style={{ ['--hold' as string]: HOLD + 'ms' }}
      onPointerDown={e => { if (e.button === 0) { e.currentTarget.setPointerCapture(e.pointerId); start(); } }} onPointerUp={stop} onPointerCancel={stop} onBlur={stop}
      onPointerMove={e => { const r = e.currentTarget.getBoundingClientRect(); if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) stop(); }}
      onKeyDown={e => { if ((e.key === ' ' || e.key === 'Enter') && !e.repeat) { e.preventDefault(); start(); } }} onKeyUp={e => { if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); stop(); } }}>
      <i aria-hidden="true" /><span>{down ? holding : label}</span>
    </button>
  );
}

export const HUES = [350, 18, 42, 95, 160, 196, 224, 262, 300, 328];
/** The moon's colour, picked from moons. */
export function Hue({ value, onChange }: { value: number; onChange: (h: number) => void }) {
  return (
    <span className="hues" role="radiogroup" aria-label={T.hiColour}>
      {HUES.map(h => <button key={h} type="button" role="radio" aria-checked={value === h} aria-label={`${h}°`} className={value === h ? 'on' : ''} onClick={() => onChange(h)}><Face hue={h} on size={24} /></button>)}
    </span>
  );
}
