// Notifications in the notch: the card of a message that just came, and the tab that keeps them, of
// this PC and of the paired phone together (src-tauri/src/inbox.rs, phone.rs). Each can be answered,
// its app's own buttons pressed, a code in it copied; a phone's goes away on the phone too.

import { AnimatePresence, motion } from 'motion/react';
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, clip as clips, inbox, lang, notices, on, settings, type Message, type Notices, type PhoneState } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/notch/inbox';
import { codeIn, linkIn, quick, refuses } from './smart';
import { PutOff, useNotices, Waiting } from './putoff';
import { T as PUT } from '../i18n/notch/putoff';
import { CardThing } from './friends';
import './inbox.css';

const L = lang();
const T = i18n.T[L], P = PUT[L];

const TINT: Record<string, string> = { WhatsApp: '#25d366', Discord: '#5865f2', Telegram: '#2aabee', Signal: '#3a76f0', Slack: '#e01e5a', Teams: '#6264a7', Messenger: '#a033ff', Instagram: '#e1306c', MoonCall: '#7fd8a8' };
const tint = (app: string) => (Object.hasOwn(TINT, app) ? TINT[app] : 'var(--acc2)');

// ---- Icons, asked for once ----

const icons = new Map<string, string>();
const asked = new Set<string>();
/** The app's own icon, once it is known; until then (and without one) its first letter. */
export function Mark({ m, size = 30 }: { m: Message; size?: number }) {
  const id = m.icon ?? '';
  const [src, setSrc] = useState(() => icons.get(id) ?? '');
  useEffect(() => {
    if (!id || src) { if (icons.get(id) && src !== icons.get(id)) setSrc(icons.get(id)!); return; }
    let live = true;
    const phone = id.startsWith('phone:');
    // the phone sends an icon just before its first notification: it may be a moment late
    const look = (left: number) => {
      if (phone || !asked.has(id)) {
        asked.add(id);
        (phone ? invoke<Record<string, string> | null>('phone_icons', { pkgs: [id.slice(6)] }).then(r => r?.[id.slice(6)]) : api.icons([id]).then(r => r?.[id])).then(v => {
          if (v) { icons.set(id, v); if (live) setSrc(v); } else if (phone && live && left > 0) setTimeout(() => look(left - 1), 700);
        }, () => {});
      }
    };
    look(3);
    return () => { live = false; };
  }, [id]);
  return src
    ? <img className="imark" src={src} width={size} height={size} alt="" draggable={false} />
    : <span className="app" style={{ ['--tint' as string]: tint(m.app), width: size, height: size }}>{(m.app || m.from || '?')[0]}</span>;
}

const ago = (t: number, now: number) => {
  const m = Math.floor((now - t) / 60_000);
  if (m < 1) return T.now;
  if (m < 60) return T.min(m);
  return new Date(t).toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' });
};

const copy = (text: string) => navigator.clipboard.writeText(text).catch(() => invoke('clip_set', { text }).catch(() => {}));

// ---- One message's answer: the box, the short answers, the app's own buttons ----

type Sent = '' | 'sending' | 'sent' | (string & {});

export function useAnswer(m: Message | null, after: (how: 'reply' | 'press') => void) {
  const [text, setText] = useState('');
  const [state, setState] = useState<Sent>('');
  const [thinking, setThinking] = useState(false);
  const id = m?.id;
  useEffect(() => { setText(''); setState(''); setThinking(false); }, [id]);
  const cur = useRef(id);
  cur.current = id;
  const send = async (words = text) => {
    if (!m || !words.trim() || state === 'sending') return;
    setText(words);
    setState('sending');
    try { await inbox.reply(m.id, words.trim()); if (cur.current === m.id) { setState('sent'); after('reply'); } }
    catch (e) { if (cur.current === m.id) setState(String(e)); }
  };
  const press = async (i: number) => {
    if (!m) return;
    setState('sending');
    try { await inbox.press(m.id, i); if (cur.current === m.id) { setState('sent'); after('press'); } }
    catch (e) { if (cur.current === m.id) setState(String(e)); }
  };
  /** MoonAgent's own model writes an answer into the box; the user sends it, or not. */
  const suggest = async () => {
    if (!m || thinking) return;
    setThinking(true);
    try { const r = await invoke<string>('text_task', { task: 'reply', text: m.text, prompt: null }); if (cur.current === m.id && r) setText(r.trim()); }
    catch (e) { if (cur.current === m.id) setState(String(e)); }
    finally { if (cur.current === m.id) setThinking(false); }
  };
  return { text, setText, state, send, press, suggest, thinking };
}
export type Answer = ReturnType<typeof useAnswer>;

export function AnswerRow({ m, a, box, onFocus, chips = true, thing = false }: { m: Message; a: Answer; /** A file with its own buttons: a short "OK" would look like taking it. */ thing?: boolean; box?: React.Ref<HTMLInputElement>; onFocus?: () => void; chips?: boolean }) {
  const [copied, setCopied] = useState(false);
  const code = useMemo(() => (m.kind ? null : m.code ?? codeIn(m.from + ' ' + m.text)), [m.id]);
  const link = useMemo(() => linkIn(m.text), [m.id]);
  const short = useMemo(() => (m.reply && !thing ? quick(m.text, L) : []), [m.id, thing]);
  const off = a.state === 'sending' || a.state === 'sent';
  const err = a.state && !off ? a.state : '';
  // somebody waits for one of two buttons: a call, a pairing, files offered
  const call = m.kind === 'call', asks = m.kind === 'pair' || m.kind === 'offer';
  return (
    <>
      {m.reply && (
        <form className={'ask mreply' + (a.state === 'sent' ? ' sent' : '')} onSubmit={e => { e.preventDefault(); a.send(); }}>
          <input ref={box} value={a.text} onChange={e => a.setText(e.target.value)} placeholder={a.thinking ? T.thinking : T.reply(m.from)} onFocus={onFocus} disabled={off} />
          {a.state === 'sending' ? <span className="st">{T.sending}<i className="dots"><i /><i /><i /></i></span>
            : a.state === 'sent' ? <span className="st ok"><Ic n="check" sw={2.4} size={12} /> {T.sent}</span>
              : <>
                {!a.text && <button type="button" className={'ib isug' + (a.thinking ? ' on' : '')} onClick={a.suggest} title={T.suggest} aria-label={T.suggest}><Ic n="sparkle" sw={2} /></button>}
                {a.text ? <button type="submit" className="ib isend" title={T.send} aria-label={T.send}><Ic n="send" sw={2} /></button> : <span className="kb">↵</span>}
              </>}
        </form>
      )}
      {chips && (code || link || short.length > 0 || (m.buttons?.length ?? 0) > 0) && a.state !== 'sent' && (
        <div className={'ichips' + (call ? ' call' : asks ? ' asks' : '')}>
          {code && <button className="ichip go" onClick={() => { copy(code); setCopied(true); setTimeout(() => setCopied(false), 1600); }}><Ic n={copied ? 'check' : 'copy'} sw={2} size={12} />{copied ? T.copied : T.code(code)}</button>}
          {link && <button className="ichip" onClick={() => api.open(link).catch(() => {})} title={link}><Ic n="ext" sw={2} size={12} />{T.link}</button>}
          {short.map(s => <button key={s} className="ichip" disabled={off} onClick={() => a.send(s)}>{s}</button>)}
          {m.buttons?.map((b, i) => <button key={'b' + i} className={'ichip own' + (call ? (refuses(b) ? ' no' : ' go') : asks && i === 1 ? ' go' : '')} disabled={off} onClick={() => a.press(i)}>{call && <Ic n={refuses(b) ? 'hang' : 'phone'} sw={2} size={13} />}{b}</button>)}
        </div>
      )}
      {err && <p className="err" role="alert">{err}</p>}
    </>
  );
}

// ---- The card ----

export function MsgCard({ m, a, held, pet, box, close, hold, focus }: { m: Message; a: Answer; held: string; pet: ReactNode; box: React.Ref<HTMLInputElement>; close: (put: boolean) => void; hold: (on: boolean) => void; focus: () => void }) {
  const ring = m.kind === 'call', asks = m.kind === 'pair' || m.kind === 'offer';
  const [more, setMore] = useState(false);
  const [thing, setThing] = useState(false);
  const rules = useNotices();
  return (
    <motion.div className={'msg' + (ring ? ' mring' : '')} initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }} onMouseEnter={() => hold(true)} onMouseLeave={() => hold(false)} onClick={e => e.stopPropagation()}>
      <div className="mhead">
        <Mark m={m} />
        <div className="who"><b>{m.from || m.app}</b><small className="imeta">{ring && <em>{T.calling} · </em>}{m.later && <em><Ic n="timer" sw={2} size={11} />{P.back} · </em>}{held || (m.from ? m.app : '')}{m.phone && <span className="iph"><Ic n="mobile" sw={2} size={11} />{m.phone}</span>}</small></div>
        <span className="sp" />
        {pet}
        {!ring && !asks && <button className={'ib' + (more ? ' on' : '')} aria-expanded={more} onClick={() => setMore(o => !o)} title={P.more} aria-label={P.more}><Ic n="more" sw={2} /></button>}
        {(m.conv || m.open) && <button className="ib" onClick={() => { (m.conv ? invoke('call_open', { conv: m.conv }) : inbox.open(m.id)).catch(() => {}); close(false); }} title={m.conv ? T.openChat : T.open} aria-label={m.conv ? T.openChat : T.open}><Ic n="ext" sw={2} /></button>}
        <button className="ib" onClick={() => close(true)} title={T.close + ' · Esc'} aria-label={T.close}><Ic n="x" sw={2} /></button>
      </div>
      {m.code && <p className="mcode" aria-label={m.code}>{m.code}</p>}
      {m.text && (m.conv && m.text.includes(': ') ? <CardThing conv={m.conv} text={m.text} found={setThing}><p className="mtext">{m.text}</p></CardThing> : <p className="mtext">{m.text}</p>)}
      <AnswerRow m={m} a={a} box={box} onFocus={focus} chips={!more} thing={thing} />
      {more && <PutOff m={m} rules={rules} gone={() => close(false)} />}
    </motion.div>
  );
}

// ---- What the notch keeps ----

/** Whether this PC's notifications are read at all (Settings ▸ Notifications). Known before the tab opens: it would open one size and change to another. */
let readsHere = true;

/** The list as FoolMoon has it, and how many came since the tab was last looked at. */
export function useInbox(open: boolean) {
  const [list, setList] = useState<Message[]>([]);
  const [seen, setSeen] = useState(() => Date.now());
  const load = () => inbox.list().then(l => setList(l ?? []), () => {});
  useEffect(() => { settings.get().then(s => { readsHere = !!s.msg_watch; }, () => {}); }, [open]);
  useEffect(() => { load(); const un = on<number>('inbox', load); return () => { un.then(f => f()); }; }, []);
  useEffect(() => { if (open) return () => setSeen(Date.now()); }, [open]);
  return { list, fresh: open ? 0 : list.filter(m => m.time > seen && !m.answered && !m.quiet).length };
}

const NO_PHONE: PhoneState = { installed: false, on: false, problem: null, name: null, link: null, remote: false, devices: [], nearby: [], media: null };
/** The paired devices, live. */
export function usePhone() {
  const [st, set] = useState<PhoneState>(NO_PHONE);
  useEffect(() => {
    invoke<PhoneState | null>('phone_state').then(s => s && set(s), () => {});
    const un = on<PhoneState>('phone', set);
    return () => { un.then(f => f()); };
  }, []);
  return st;
}

type Dev = PhoneState['devices'][number];
const isPhone = (d: { os: string }) => d.os === 'android' || d.os === 'ios';

/** The paired phone in one line: its battery, "find it", the clipboard to it, what it plays. */
function PhoneRow({ d, media }: { d: Dev; media: PhoneState['media'] }) {
  const [ringing, setRinging] = useState(false);
  const [note, setNote] = useState('');
  const say = (n: string) => { setNote(n); setTimeout(() => setNote(''), 2200); };
  const ask = (msg: object) => inbox.ask(d.id, { msg });
  const find = () => { const to = !ringing; setRinging(to); ask({ type: 'ring', on: to }).catch(e => { setRinging(false); say(String(e)); }); };
  // the phone stops by itself after half a minute
  useEffect(() => { if (!ringing) return; const t = setTimeout(() => setRinging(false), 30_000); return () => clearTimeout(t); }, [ringing]);
  const sendClip = () => clips.list().then(l => {
    const c = l[0];
    if (!c || c.kind === 'image' || c.kind === 'files') return say(T.noClip);
    return ask({ type: 'clip', text: c.text }).then(() => say(T.sent));
  }).catch(e => say(String(e)));
  const player = (name: string) => ask({ type: 'player', name }).catch(e => say(String(e)));
  const p = d.battery?.percent;
  return (
    <div className="iphone" role="group" aria-label={d.name}>
      <Ic n="mobile" sw={2} size={14} />
      <b>{d.name}</b>
      {p != null && <span className={'ibat' + (p <= 20 && !d.battery?.charging ? ' low' : '') + (d.battery?.charging ? ' chg' : '')} title={`${p}%${d.battery?.charging ? ' · ' + T.charging : ''}`}><i style={{ width: `${Math.max(6, p)}%` }} /><em>{p}</em></span>}
      <span className="inote">{note || (media && media.title ? <span className="imed" title={[media.title, media.artist].filter(Boolean).join(' · ')}>{media.cover ? <img src={media.cover} alt="" draggable={false} /> : <Ic n="note" sw={2} size={11} />}{media.title}</span> : '')}</span>
      {media?.title && !note && <>
        <button className="ib" onClick={() => player('play_pause')} title={T.play} aria-label={T.play}><Ic n={media.playing ? 'pause' : 'play'} sw={2} /></button>
        <button className="ib" onClick={() => player('next')} title={T.next} aria-label={T.next}><Ic n="next" sw={2} /></button>
      </>}
      <button className="ib" onClick={sendClip} title={T.clip} aria-label={T.clip}><Ic n="clip" sw={2} /></button>
      <button className={'ib' + (ringing ? ' on iring' : '')} aria-pressed={ringing} onClick={find} title={ringing ? T.findOff : T.find} aria-label={ringing ? T.findOff : T.find}><Ic n="vol" sw={2} /></button>
    </div>
  );
}

type Group = { key: string; list: Message[] };
/** The same person in the same app is one line, the newest words on top. */
export function groups(list: Message[]): Group[] {
  const out: Group[] = [];
  for (const m of list) {
    const key = [m.app, m.from, m.phone ?? '', m.conv ?? ''].join('\u0001');
    const g = m.from ? out.find(x => x.key === key) : undefined;
    if (g) g.list.push(m); else out.push({ key: m.from ? key : key + m.id, list: [m] });
  }
  return out;
}

/** How far a line has to be dragged to go: right away for good, left for an hour. */
const FAR = 108;
function Line({ g, now, sel, pick, hold, rules }: { g: Group; now: number; sel: boolean; pick: (on: boolean) => void; hold: () => void; rules: Notices }) {
  const m = g.list[0];
  const [more, setMore] = useState(false);
  const moved = useRef(false), under = useRef<HTMLSpanElement>(null);
  useEffect(() => { if (!sel) setMore(false); }, [sel]);
  const a = useAnswer(m, how => { if (how === 'reply') setTimeout(() => pick(false), 900); });
  const box = useRef<HTMLInputElement>(null);
  const can = m.reply || !!m.buttons?.length || !!m.code || !!codeIn(m.from + ' ' + m.text) || !!linkIn(m.text);
  useEffect(() => { if (sel && m.reply) { hold(); const t = setTimeout(() => box.current?.focus(), 90); return () => clearTimeout(t); } }, [sel]);
  const away = () => { for (const x of g.list) inbox.dismiss(x.id); };
  const later = () => { for (const x of g.list.slice(1)) inbox.dismiss(x.id); notices.putOff(m.id, Date.now() + 3_600_000).catch(() => {}); };
  const lean = (x: number) => { const u = under.current; if (u) { u.dataset.to = x > 34 ? 'away' : x < -34 ? 'later' : ''; u.dataset.far = Math.abs(x) > FAR ? '1' : ''; } };
  return (
    <motion.li layout="position" initial={{ opacity: 0, y: -6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, x: 26, transition: { duration: 0.16 } }} transition={{ duration: 0.18 }} className={sel ? 'sel' : ''}>
      <span className="iunder" ref={under} aria-hidden="true"><i><Ic n="x" sw={2.2} size={13} /><b>{P.slideAway}</b></i><i><b>{P.slideLater}</b><Ic n="timer" sw={2} size={14} /></i></span>
      {/* a line can be pushed aside like a piece of paper: right it is put away, left it comes back in an hour */}
      <motion.div className="irow" drag={sel ? false : 'x'} dragDirectionLock dragSnapToOrigin dragConstraints={{ left: 0, right: 0 }} dragElastic={0.75}
        onPointerDown={e => { e.stopPropagation(); moved.current = false; }}
        onDrag={(_, i) => { if (Math.abs(i.offset.x) > 6) moved.current = true; lean(i.offset.x); }}
        onDragEnd={(_, i) => { lean(0); if (i.offset.x > FAR) away(); else if (i.offset.x < -FAR) later(); }}
        onClickCapture={e => { if (moved.current) { moved.current = false; e.preventDefault(); e.stopPropagation(); } }}>
        <button className="imain" onClick={() => (can ? pick(!sel) : inbox.open(m.id).catch(() => {}))} aria-expanded={can ? sel : undefined}>
          <Mark m={m} size={26} />
          <span className="itx">
            <span className="itop"><b>{m.from || m.app}</b>{g.list.length > 1 && <em>{g.list.length}</em>}<small>{m.from ? m.app : ''}{m.phone && <Ic n="mobile" sw={2} size={10} />}{m.close && <Ic n="star" sw={2} size={10} />}{m.quiet && <span className="ihush" title={P.hushed}><Ic n="belloff" sw={2} size={10} /></span>}</small><time>{ago(m.time, now)}</time></span>
            <span className={'ibody' + (m.answered ? ' said' : '')}>{m.answered ? <><Ic n="check" sw={2.4} size={11} />{T.answered}: {m.answered}</> : m.text}</span>
          </span>
        </button>
        <button className="ib ix imore" onClick={() => { pick(true); setMore(o => !(o && sel)); }} title={P.more} aria-label={`${P.more}: ${m.from || m.app}`} aria-expanded={sel && more}><Ic n="more" sw={2} size={13} /></button>
        <button className="ib ix" onClick={away} title={T.close} aria-label={`${T.close}: ${m.from || m.app}`}><Ic n="x" sw={2} size={12} /></button>
      </motion.div>
      {sel && (
        <div className="iopen">
          {[...g.list].reverse().slice(-4).map(x => <p key={x.id} className="iline">{x.text}</p>)}
          <AnswerRow m={m} a={a} box={box} onFocus={hold} chips={!more} />
          {more && <PutOff m={m} rules={rules} gone={() => pick(false)} />}
        </div>
      )}
    </motion.li>
  );
}

export function InboxPanel({ list, phone, now, focus }: { list: Message[]; phone: PhoneState; now: number; focus: () => void }) {
  const [sel, setSel] = useState('');
  const [reading, setReading] = useState(readsHere);
  const turnOn = () => settings.get().then(s => settings.set({ ...s, msg_watch: true, msg_all: true })).then(() => { readsHere = true; setReading(true); }, () => {});
  const gs = groups(list), rules = useNotices();
  const here = phone.devices.filter(d => d.here && isPhone(d));
  const none = !list.length;
  return (
    <motion.div className="inb" key="inbox" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }} onClick={e => e.stopPropagation()}>
      <div className="ncap"><span>{T.title}</span>{list.length > 0 && <button className="iclear" onClick={() => inbox.clear()} title={T.clear}><Ic n="trash" sw={2} size={12} />{T.clear}</button>}</div>
      {here.map(d => <PhoneRow key={d.id} d={d} media={phone.media?.peer === d.id ? phone.media : null} />)}
      {none ? (
        reading || here.length > 0
          ? <div className="izero"><Ic n="check" sw={2} size={18} /><b>{T.none}</b><small>{T.noneSub}</small></div>
          : <div className="izero">
              <b>{T.offTitle}</b><small>{T.offSub}</small>
              <div className="ioff">
                <button className="ubtn go" onClick={turnOn}><Ic n="win" sw={2} size={13} />{T.offPc}</button>
                <button className="ubtn" onClick={() => settings.open('devices').catch(() => {})}><Ic n="mobile" sw={2} size={13} />{T.offPhone}</button>
              </div>
            </div>
      ) : (
        <ul className="ilist">
          <AnimatePresence initial={false}>
            {gs.map(g => <Line key={g.key} g={g} now={now} sel={sel === g.key} pick={yes => setSel(yes ? g.key : '')} hold={focus} rules={rules} />)}
          </AnimatePresence>
        </ul>
      )}
      <Waiting list={rules.later} />
    </motion.div>
  );
}

/** The shelf's files to a paired device: one button for each that is here. */
export function SendTo({ paths, phone }: { paths: string[]; phone: PhoneState }) {
  const [to, setTo] = useState<Record<string, string>>({});
  const here = phone.devices.filter(d => d.here).slice(0, 3);
  if (!here.length || !paths.length) return null;
  const send = (d: Dev) => {
    setTo(t => ({ ...t, [d.id]: 'busy' }));
    const end = (v: string) => { setTo(t => ({ ...t, [d.id]: v })); setTimeout(() => setTo(t => ({ ...t, [d.id]: '' })), 2600); };
    inbox.ask(d.id, { files: paths }).then(() => end('ok'), () => end('bad'));
  };
  return (
    <>
      {here.map(d => (
        <button key={d.id} className={'sbtn isendto ' + (to[d.id] || '')} disabled={to[d.id] === 'busy'} onClick={() => send(d)} title={T.sendTo(d.name)}>
          <Ic n={to[d.id] === 'ok' ? 'check' : isPhone(d) ? 'mobile' : 'screen'} sw={2} size={12} />
          {to[d.id] === 'busy' ? T.sending : to[d.id] === 'ok' ? T.fileSent(d.name) : to[d.id] === 'bad' ? T.failed : d.name}
        </button>
      ))}
    </>
  );
}
