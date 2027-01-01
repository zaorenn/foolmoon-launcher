// MoonCall: everybody one writes to at the left, the conversation in the middle with the call beside it, and who one is
// talking to at the right, each an island on the window's own ground (dress.tsx: how they lie). Everything it shows comes from the engine
// on this PC (src-tauri/src/call.rs); the window itself connects to nobody. The sound and picture of
// a call are in rtc.ts.
import { mount } from '../ui/safe';
import { useCallback, useEffect, useLayoutEffect, useMemo, useReducer, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import '../ui/native';
import '../ui/tokens.css';
import './call.css';
import { cue, useCues } from './cues';
import { learn } from './looks';
import { titleBar } from '../ui/titlebar';
import { api, emit, on, settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { lunaOpen, watchLook } from '../ui/look';
import { FirstTour } from '../ui/tour';
import { composing, loose } from '../ui/text';
import { daysAgo } from '../ui/time';
import { Friends, type Tab } from './friends';
import { Message } from './message';
import { Forward, LaterNew, Much, Laters, LinkCard, Report, Seek, useLink } from './extra';
import { Mood } from './mood';
import { MOST, ONE, split } from './split';
import { mayWrite } from './roomtend';
import { Plus } from './plus';
import { PoolPage } from './pool';
import { Pins } from './pins';
import { PollNew } from './poll';
import { Push } from './push';
import { Moves } from './moves';
import { type Page, Setup, wordsNow } from './setup';
import { Restore } from './backup';
import { Info, Invite, Join, NewRoom } from './sheets';
import { List, Me } from './side';
import { Dress, useArrange } from './dress';
import { usePieces } from './pieces';
import { Grip, styleOf, useSizes } from './size';
import { Stage } from './stage';
import { Memory, Spoken } from './spoken';
import { useTalks } from './talks';
import { Speak } from './voice';
import { Who } from './who';
import { HearBar, useHearing } from './hear';
import { Call, LINE } from './rtc';
import { ask, Avatar, brief, clock, type Conv, dayName, type Desk, doing, Face, Faces, Hue, HUES, type Later, L, type Live, M, type Move, moved, type Msg, nameOf, pushSign, type Ring, RoomIcon, say, shortDay, type Snap, span, T, wayName } from './parts';

document.documentElement.lang = L;
watchLook();

type Sheet = { k: 'invite' } | { k: 'join' } | { k: 'room' } | { k: 'info'; id: string } | { k: 'poll'; id: string } | { k: 'later'; id: string; text: string; re?: string } | { k: 'forward'; id: string; m: Msg } | { k: 'report'; id: string; name: string; conv: string } | { k: 'mood' } | { k: 'setup'; page?: Page } | null;

/* ── the first time ───────────────────────────────────────────────────────── */
function Hello({ onDone, onStay }: { onDone: () => void; /** The engine comes on in between; this screen stays until it is done. */ onStay: (yes: boolean) => void }) {
  const [name, setName] = useState('');
  const [hue, setHue] = useState(() => HUES[Math.floor(Math.random() * HUES.length)]);
  const [busy, setBusy] = useState(false);
  const [bad, setBad] = useState('');
  const [step, setStep] = useState<'' | 'back'>('');
  const go = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true); setBad(''); onStay(true);
    try {
      await invoke('call_switch', { on: true });
      if (name.trim()) await ask({ do: 'me', name: name.trim(), hue }); else { const s = await invoke<Snap>('call_state'); await ask({ do: 'me', name: s.me?.name ?? '', hue }); }
      onDone();
    } catch { setBad(T.hiFail); onStay(false); }
    setBusy(false);
  };
  if (step === 'back') return <main className="first"><div className="bkbox"><Restore instead={false} onClose={() => { setStep(''); onStay(false); }} onDone={onDone} /></div></main>;
  return (
    <main className="first">
      <form onSubmit={go}>
        <div className="hiface"><Face hue={hue} on size={84} /></div>
        <h1>{T.hiTitle}</h1>
        <p className="lead">{T.hiSub}</p>
        <label className="fld"><span>{T.hiName}</span><input autoFocus value={name} maxLength={32} onChange={e => setName(e.target.value)} spellCheck={false} /></label>
        <div className="fld"><span>{T.hiColour}</span><Hue value={hue} onChange={setHue} /></div>
        <ul className="know" aria-label={T.hiHow}>{[T.hi1, T.hi2, T.hi3, T.hi4, T.hi5].map(t => <li key={t}>{t}</li>)}</ul>
        <button className="act main" disabled={busy}>{busy ? T.hiBusy : T.hiOn}</button>
        <button type="button" className="hihave" disabled={busy} onClick={() => { setStep('back'); onStay(true); }}>{T.bkHave}</button>
        {bad && <p className="bad" role="alert">{bad}</p>}
      </form>
    </main>
  );
}

/* ── the window ───────────────────────────────────────────────────────────── */
const DRAFTS = new Map<string, string>();
/** What the composer offers beside the keyboard's own (Win + . has all of them). */
const EMO = '😀 😁 😂 🤣 😊 😍 😘 😎 🤔 🙄 😴 😭 😡 🥳 🤯 🥺 👍 👎 👏 🙌 🙏 💪 👋 🤝 ❤️ 🔥 ✨ 🎉 🎮 🎵 🌙 ⭐ 💀 👀 💯 ✅'.split(' ');
const kept = (k: string, or: boolean) => { const v = localStorage.getItem(k); return v === null ? or : v === '1'; };

function Window() {
  const [snap, setSnap] = useState<Snap | null>(null);
  const [open, setOpen] = useState(() => location.hash.slice(1));
  const [msgs, setMsgs] = useState<Msg[]>([]);
  const [top, setTop] = useState(false);
  const [text, setText] = useState('');
  const [re, setRe] = useState<Msg | null>(null);
  /** The message that is written anew, and what stood in the box before. */
  const [edit, setEdit] = useState<Msg | null>(null);
  const aside = useRef('');
  const [seek, setSeek] = useState(false);
  /** A message to be shown once its conversation is open. */
  const goal = useRef('');
  const [rec, setRec] = useState(false);
  const [pins, setPins] = useState<Msg[]>([]);
  const pinIds = useRef(new Set<string>());
  pinIds.current = new Set(pins.map(p => p.id));
  const loadPins = (conv: string) => ask<Msg[]>({ do: 'pins', conv }).then(l => { if (now.current.open === conv) setPins(Array.isArray(l) ? l : []); }, () => {});
  const [q, setQ] = useState('');
  const [sheet, setSheet] = useState<Sheet>(null);
  const [menu, setMenu] = useState(false);
  const [typing, setTyping] = useState<{ conv: string; from: string } | null>(null);
  const [moving, setMoving] = useState<Record<string, Move>>({});
  const [over, setOver] = useState(false);
  const [bad, setBad] = useState('');
  const { arr, arrange } = useArrange(), pieces = usePieces(arr.look);
  /** The window is being arranged. */
  const [dress, setDress] = useState(false);
  /** The window is small and stands over all others, with nothing but the call in it. */
  const [tiny, setTiny] = useState(false);
  const [roomy, setRoomy] = useState(() => innerWidth >= 860);
  useEffect(() => {
    // (the buttons of a call in pieces need more room beside a conversation; the people would lie over a window made narrow)
    let wide = innerWidth >= 1000;
    const f = () => {
      if (document.documentElement.hasAttribute('data-tiny')) return;
      setRoomy(innerWidth >= (pieces ? 1080 : 860));
      if (wide !== innerWidth >= 1000) { wide = !wide; setSide(wide && kept('call.people', true)); }
    };
    f(); addEventListener('resize', f); return () => removeEventListener('resize', f);
  }, [pieces]);
  // while the call is large, the conversation stands beside it, or is put away
  const [chat, setChat] = useState(() => kept('call.chat', true));
  /** The whole screen is the call's. */
  const [full, setFull] = useState(false);
  /** Which conversation of the list a dragged file is over. */
  const [aim, setAim] = useState('');
  const { sizes, size: sizeTo, reset: sizesBack } = useSizes();
  const [words, setWords] = useState(wordsNow);
  const [gone, setGone] = useState<string[]>([]);
  const [tab, setTab] = useState<Tab | ''>('');
  const [emo, setEmo] = useState(false);
  /** The pool of the open conversation is in front, not what was written there. */
  const [pool, setPool] = useState(false);
  const hearing = useHearing();
  const [quietKey, setQuietKey] = useState(() => !!sessionStorage.getItem('call.keylater'));
  const [nudged, setNudged] = useState<{ n: number; name: string; hue: number; kind: string } | null>(null);
  // the people on the right: there when there is room, and as it was left
  /** What was said stands where the messages do; and the page that remembers all of it. */
  const [spoken, setSpoken] = useState(false), [memo, setMemo] = useState(false);
  const [side, setSide] = useState(() => kept('call.people', true) && innerWidth >= 1000);
  // the microphone and what is heard, as they were left; they hold for the next call as well
  const [mic, setMic] = useState(() => kept('call.micon', true));
  const [deaf, setDeaf] = useState(false);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const call = useRef<Call | null>(null);
  useTalks(call.current, who => { emit('call-talks', who).catch(() => {}); });
  const big = arr.call === 'side' && roomy;
  const bigNow = (big || full) && !!snap?.call && snap.call.conv === open;
  const now = useRef({ open, snap, pool, hid: false });
  now.current = { open, snap, pool, hid: bigNow && !chat };
  const scroll = useRef<HTMLDivElement>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const find = useRef<HTMLInputElement>(null);
  const stick = useRef(true);
  /** How long the page was when it last moved: one that grew (a picture came) was not scrolled by hand. */
  const tall = useRef(0);
  const [low, setLow] = useState(false);

  /** The first screen is not done, though the engine may be on by now. */
  const [hello, setHello] = useState(false);
  const load = useCallback(() => invoke<Snap>('call_state').then(s => { learn(s); setSnap(s); }, () => {}), []);
  const seen = useCallback(() => { const c = now.current.open; if (c && !now.current.pool && !now.current.hid && document.hasFocus()) ask({ do: 'read', conv: c }).catch(() => {}); }, []);

  useEffect(() => {
    load();
    let later = 0;
    // what comes in a burst is asked about once
    const soon = () => { clearTimeout(later); later = window.setTimeout(load, 70); };
    let quiet = 0, poked = 0;
    const heard = (e: { t: string } & Record<string, any>) => {
      if (e.t === 'state' || e.t === 'call' || e.t === 'friend' || e.t === 'pool') soon();
      if (e.t === 'nudge') { setNudged({ n: Date.now(), name: e.name, hue: e.hue ?? 0, kind: e.kind }); clearTimeout(poked); poked = window.setTimeout(() => setNudged(null), 3400); }
      if (e.t === 'hear-over') { setBad(T.hOver); setTimeout(() => setBad(b => (b === T.hOver ? '' : b)), 7000); }
      if (e.t === 'pool-bad' && e.conv === now.current.open) setBad(T.pDisk);
      if (e.t === 'room-in' || e.t === 'room-open') soon();
      if (e.t === 'room-open') { setSheet(null); setPool(false); setOpen(e.conv); }
      if (e.t === 'rtc') call.current?.heard(e.from, e.data);
      if (e.t === 'msg' && e.conv === now.current.open) { setMsgs(l => (l.some(m => m.id === e.msg.id) ? l : [...l, e.msg])); setTyping(null); seen(); }
      if (e.t === 'msg') soon();
      if (e.t === 'edit' && e.conv === now.current.open) setMsgs(l => l.map(m => (m.id === e.msg.id ? e.msg : m)));
      if ((e.t === 'edit' && (e.msg.pin || pinIds.current.has(e.msg.id))) && e.conv === now.current.open) loadPins(e.conv);
      if (e.t === 'typing') { setTyping({ conv: e.conv, from: e.from }); clearTimeout(quiet); quiet = window.setTimeout(() => setTyping(null), 5000); }
      if (e.t === 'moved') setMoving(m => ({ ...m, [e.id]: moved(m[e.id], e.at, e.size, performance.now()) }));
      if (e.t === 'call-wait') setGone(g => [...g, e.peer]);
      if (e.t === 'call' && e.call) setGone([]);
      if (e.t === 'call') setSnap(s => (s ? { ...s, call: e.call, ringing: e.ringing } : s));
    };
    const un = [
      on<any>('call', heard),
      on<string>('call-show', c => { setOpen(c); setPool(false); }),
      on<{ over: boolean; paths?: string[]; x?: number; y?: number }>('call-drop', d => {
        const to = d.x === undefined ? '' : document.elementFromPoint(d.x / devicePixelRatio, d.y! / devicePixelRatio)?.closest<HTMLElement>('[data-conv]')?.dataset.conv ?? '';
        setOver(d.over); setAim(d.over ? to : '');
        if (d.paths) send(d.paths, to);
      }),
    ];
    // listening first, then what was said before is handed over; nothing falls between
    Promise.all(un).then(() => invoke<any[]>('call_ready')).then(q => { early.current = [...(q ?? [])]; redraw(); }, () => {});
    window.addEventListener('focus', seen);
    return () => { un.forEach(u => u.then(f => f())); window.removeEventListener('focus', seen); clearTimeout(later); clearTimeout(quiet); clearTimeout(poked); };
  }, []);
  const early = useRef<any[] | null>(null);

  // the row a file is held over says so
  useEffect(() => { if (!aim) return; const l = document.querySelectorAll(`[data-conv="${CSS.escape(aim)}"]`); l.forEach(e => e.classList.add('aimed')); return () => l.forEach(e => e.classList.remove('aimed')); }, [aim]);
  // files that are done or let go of have no bar any more
  useEffect(() => { const live = new Set(snap?.moving?.map(m => m.id)); setMoving(m => { const k = Object.entries(m).filter(([id]) => live.has(id)); return k.length === Object.keys(m).length ? m : Object.fromEntries(k); }); }, [snap?.moving]);

  // the call's sound and picture follow what the engine says about the call
  const c = snap?.call;
  useEffect(() => {
    if (!c) { call.current?.end(); if (call.current) { call.current = null; fullTo(false); tinyTo(false); redraw(); } return; }
    if (!early.current || !snap?.me) return;
    if (!now.current.open) setOpen(c.conv);
    if (!call.current) { call.current = new Call(snap.me.id, redraw); if (!mic || deaf) call.current.mute(true); if (kept('call.keep', false) && lunaOpen('meet')) call.current.keeping(true); if (want.current) { want.current = false; call.current.cam(true); } }
    // what friends point at on this PC's screen shows on the desktop itself, and in the picture of it here
    call.current.marked = (from, m) => {
      const w = people.get(from), t = call.current?.mine[LINE.SCREEN];
      if (!w || !call.current) return;
      if (m.of === snap.me!.id && (!t || !call.current.pointing)) return;
      call.current.marks.add({ id: from, ...w }, m);
      if (m.of !== snap.me!.id || !t) return;
      const { width: pw = 0, height: ph = 0 } = t.getSettings();
      invoke('call_mark', { on: { label: t.label, w: pw, h: ph }, who: from, name: w.name, hue: w.hue, mark: { i: m.i, p: m.p, ping: !!m.ping, end: !!m.end } }).catch(() => {});
    };
    call.current.sync(c.peers, id => wayOf(id) === 'helped');
    early.current.splice(0).forEach(e => call.current!.heard(e.from, e.data));
  }, [snap, !!early.current]);
  useEffect(() => () => call.current?.end(), []);
  const want = useRef(false);
  // the whole screen is the call's: the conversation steps aside for it (its button brings it back) and is as it was afterwards
  const fullTo = (yes: boolean) => { if (yes) tinyTo(false); if (yes !== full) setChat(yes ? false : kept('call.chat', true)); setFull(was => { if (was !== yes) getCurrentWindow().setFullscreen(yes).catch(() => {}); return yes; }); };
  const tinyTo = (yes: boolean) => { if (yes === tiny) return; if (yes) { fullTo(false); setSheet(null); setDress(false); } document.documentElement.toggleAttribute('data-tiny', yes); setTiny(yes); invoke('call_small', { on: yes, bar: pieces }).catch(() => {}); };
  useEffect(() => { document.documentElement.toggleAttribute('data-full', full || tiny); }, [full, tiny]);
  const keys = useRef((_: KeyboardEvent) => {});
  keys.current = e => {
    if (e.key === 'F11' && c) { e.preventDefault(); fullTo(!full); }
    if (e.key === 'Escape' && tiny) tinyTo(false);
    if (e.key === 'Escape' && full && !e.defaultPrevented && !sheet && !menu && !emo && !re) fullTo(false);
  };
  useEffect(() => { const f = (e: KeyboardEvent) => keys.current(e); addEventListener('keydown', f); return () => removeEventListener('keydown', f); }, []);
  // the conversation is there to read again
  useEffect(() => { if (!now.current.hid) seen(); }, [chat, bigNow]);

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
  const rooms = useMemo(() => convs.flatMap(x => (x.group?.joined ? x.group.channels ?? [] : []).map((ch): Conv => ({ ...x, id: ch.id, name: ch.name, last: ch.last, unread: ch.unread, channel: ch, group: { ...x.group!, last: ch.last, unread: ch.unread, pool: ch.pool, fade: ch.fade, going: ch.going } }))), [convs]);
  const every = useMemo(() => [...convs, ...rooms], [convs, rooms]), titled = (x: Conv) => (x.channel ? `${x.group!.name} · ${x.name}` : x.name);
  const here = every.find(x => x.id === open);
  const joined = !here?.group || here.group.joined, writes = !here?.group || mayWrite(here.group, snap?.me?.id ?? '', here.channel?.quiet);

  useEffect(() => {
    setPins([]); setRec(false); setSeek(false); setEdit(null);
    if (!open || !here || !joined) { setMsgs([]); return; }
    loadPins(open);
    let on = true;
    stick.current = true; setTop(false); setRe(null); setBad('');
    const at = goal.current; goal.current = '';
    const first = () => ask<Msg[]>({ do: 'page', conv: open }).then(l => { if (on) { setMsgs(l ?? []); setTop((l ?? []).length < 60); seen(); } }, () => {});
    if (at) ask<Msg[]>({ do: 'since', conv: open, id: at }).then(l => { if (!on) return; if (!l?.length) { first(); return; } stick.current = false; setMsgs(l); show(at); seen(); }, first); else first();
    setText(DRAFTS.get(open) ?? '');
    area.current?.focus();
    return () => { on = false; };
  }, [open, !!here, joined]);
  // back from the pool: what came meanwhile is read now
  useEffect(() => { setBad(''); if (!pool) { seen(); stick.current = true; } }, [pool]);
  useEffect(() => { if (open && !edit) DRAFTS.set(open, text); }, [text]);

  const older = useRef<{ h: number } | null>(null);
  const more = () => {
    const el = scroll.current;
    if (!el || top || !msgs.length || older.current) return;
    older.current = { h: el.scrollHeight };
    ask<Msg[]>({ do: 'page', conv: open, before: msgs[0].id }).then(l => { if (!l?.length) { setTop(true); older.current = null; } else setMsgs(m => [...l.filter(x => !m.some(y => y.id === x.id)), ...m]); }, () => { older.current = null; });
  };
  /** Goes to a message, however long ago it was written. */
  const jump = async (id: string) => {
    const conv = now.current.open;
    if (!msgs.some(m => m.id === id)) {
      const l = await ask<Msg[]>({ do: 'since', conv, id }).catch(() => null);
      if (now.current.open !== conv || !l?.length) return;
      setTop(false);
      setMsgs(l);
    }
    stick.current = false;
    show(id);
  };
  const show = (id: string) => {
    requestAnimationFrame(() => requestAnimationFrame(() => {
      const el = document.getElementById('m-' + id);
      el?.scrollIntoView({ block: 'center' });
      el?.classList.add('found');
      setTimeout(() => el?.classList.remove('found'), 1700);
    }));
  };
  useLayoutEffect(() => {
    const el = scroll.current;
    if (!el) return;
    if (older.current) { el.scrollTop += el.scrollHeight - older.current.h; older.current = null; } else if (stick.current) el.scrollTop = el.scrollHeight;
  }, [msgs, typing, !!c, bigNow, chat, spoken]);
  // the page got shorter or taller (a call opened above it, the window changed): its end stays in sight
  useEffect(() => {
    const el = scroll.current;
    if (!el) return;
    const o = new ResizeObserver(() => { if (stick.current) el.scrollTop = el.scrollHeight; });
    o.observe(el);
    // (and so when a picture in it is there at last)
    if (el.firstElementChild) o.observe(el.firstElementChild);
    return () => o.disconnect();
  }, [open, !!here, joined, pool, bigNow, chat, spoken]);
  useLayoutEffect(() => { const a = area.current; if (a) { a.style.height = 'auto'; a.style.height = Math.min(180, a.scrollHeight) + 'px'; } }, [text, open]);

  const told = useRef(0);
  const write = (v: string) => {
    setText(v);
    if (v && here && Date.now() - told.current > 3000) { told.current = Date.now(); ask({ do: 'typing', conv: here.id }).catch(() => {}); }
  };
  const [link, unlink] = useLink(edit || !here ? '' : text, snap?.links === true);
  /** An older message is taken into the box, and what stood there comes back afterwards. */
  const rewrite = (m: Msg) => { if (!edit) aside.current = text; setRe(null); setEdit(m); setText(m.text ?? ''); requestAnimationFrame(() => { const a = area.current; a?.focus(); a?.setSelectionRange(a.value.length, a.value.length); }); };
  const done = () => { setEdit(null); setText(aside.current); aside.current = ''; };
  const post = () => {
    if (!here || !text.trim() || text.trim().length > (edit ? ONE : MOST)) return;
    if (edit) {
      const m = edit, was = text;
      done(); setBad('');
      if (was.trim() !== m.text) ask({ do: 'edit', conv: here.id, id: m.id, text: was }).catch(e => setBad(say(e)));
      return;
    }
    const conv = here.id, to = re, look = link;
    let left = split(text);
    setText(''); setRe(null); setBad(''); stick.current = true; told.current = 0;
    // one after the other, so they stand in their order; what did not go comes back to be sent again
    (async () => {
      for (let first = true; left.length; first = false, left = left.slice(1)) {
        try { await ask({ do: 'say', conv, text: left[0], re: (first && to?.id) || null, link: first ? look : null }); } catch (e) {
          const back = (t: string) => left.join('\n') + (t.trim() ? '\n' + t : '');
          if (now.current.open !== conv) { DRAFTS.set(conv, back(DRAFTS.get(conv) ?? '')); return; }
          setText(back); if (first) setRe(to); setBad(say(e));
          return;
        }
      }
    })();
  };
  const put_ = (conv: string, path: string) => ask({ do: 'pool-add', conv, kind: 'file', name: '', about: '', what: path }).then(() => {}, e => setBad(say(e)));
  const pick = () => { const to = now.current.open; invoke<string[]>('call_pick').then(l => { if (l?.length) send(l, to); }, () => {}); };
  const pickPool = () => { const conv = now.current.open; invoke<string[]>('call_pick').then(l => { if (l?.length) l.slice(0, 20).reduce((p, path) => p.then(() => put_(conv, path)), Promise.resolve()).then(() => setPool(true)); }, () => {}); };
  /** Offers files where they were let go: on somebody in the list, or in the open conversation. */
  const send = (paths: string[], to = '') => {
    const conv = to || now.current.open;
    if (!conv) return;
    stick.current = true; setBad('');
    if (to && to !== now.current.open) { setPool(false); setOpen(to); } else if (now.current.pool) { paths.slice(0, 20).reduce((p, path) => p.then(() => put_(conv, path)), Promise.resolve()); return; }
    paths.slice(0, 20).reduce((p, path) => p.then(() => ask({ do: 'offer', conv, path }).then(() => {}, e => setBad(`${path.split(/[\\/]/).pop()}: ${say(e)}`))), Promise.resolve());
  };
  const ring = (video: boolean, conv = here?.id) => { if (!conv) return; setBad(''); want.current = video; ask({ do: 'start', conv }).catch(e => { want.current = false; setBad(say(e)); }); };
  const answer = (yes: boolean) => { const r = snap?.ringing; if (r && yes) setOpen(r.conv); ask({ do: 'answer', yes }).catch(() => {}); };

  const go = (id: string) => { setOpen(id); setEmo(false); setPool(false); setMemo(false); };
  const hung = useCues(c, [...(call.current?.peers.values() ?? [])].filter(p => p.shows.screen).map(p => p.id), snap?.cues !== false, deaf);
  const micTo = (yes: boolean) => { cue(yes ? 'micon' : 'micoff'); setMic(yes); localStorage.setItem('call.micon', yes ? '1' : '0'); if (yes) setDeaf(false); call.current?.mute(!yes); };
  const deafTo = (yes: boolean) => { cue(yes ? 'deaf' : 'hear'); setDeaf(yes); call.current?.mute(yes || !mic); };
  // the notch shows the call while this window is out of sight, and has the same switches
  const desk = useRef<Desk | null>(null);
  desk.current = c && snap?.me ? { mic: mic && !deaf && call.current?.trouble !== 'mic', deaf, me: snap.me.id, name: every.find(x => x.id === c.conv)?.name ?? '', who: c.peers.map(id => ({ id, name: names(id), hue: people.get(id)?.hue ?? 0 })) } : null;
  const deskNow = JSON.stringify(desk.current);
  useEffect(() => { emit('call-desk', desk.current).catch(() => {}); }, [deskNow]);
  const act = useRef((_: string) => {});
  act.current = what => { if (what === 'mic') micTo(!desk.current?.mic); if (what === 'deaf') deafTo(!deaf); };
  useEffect(() => {
    const un = [on<string>('call-act', what => act.current(what)), on<Page>('call-setup', page => setSheet({ k: 'setup', page })), on('call-desk-ask', () => { emit('call-desk', desk.current).catch(() => {}); })];
    return () => un.forEach(u => u.then(f => f()));
  }, []);
  const sideTo = (yes: boolean) => { setSide(yes); localStorage.setItem('call.people', yes ? '1' : '0'); };
  const put = (e: string) => {
    const a = area.current; if (!a) return;
    const at = a.selectionStart ?? text.length, to = a.selectionEnd ?? at;
    write(text.slice(0, at) + e + text.slice(to));
    requestAnimationFrame(() => { a.focus(); a.setSelectionRange(at + e.length, at + e.length); });
  };

  // words are pasted as always; copied files and pictures are sent
  const paste = (e: React.ClipboardEvent) => {
    if (e.clipboardData.getData('text/plain')) return;
    if (![...e.clipboardData.items].some(i => i.kind === 'file') && !e.clipboardData.types.includes('Files')) return;
    e.preventDefault();
    const to = now.current.open;
    invoke<string[]>('call_paste').then(l => { if (l?.length) send(l, to); }, () => {});
  };

  const key = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') { if (menu) setMenu(false); else if (emo) { setEmo(false); area.current?.focus(); } else if (edit) done(); else if (re) setRe(null); }
    if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'f' && here && joined) { e.preventDefault(); setPool(false); setSeek(true); }
    if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'k') { e.preventDefault(); requestAnimationFrame(() => find.current?.focus()); }
    if (e.ctrlKey && !e.altKey && e.key === ',') { e.preventDefault(); setSheet({ k: 'setup' }); }
    if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'n') { e.preventDefault(); setSheet({ k: 'invite' }); }
  };

  if (!snap) return <div className="cw slab" />;
  if (snap.veil === 'new') return <div className="cw slab"><div className="asked"><h1>{T.veilTitle}</h1><p>{T.veilSub}</p><button className="act main" onClick={() => settings.open('privacy')}>{T.veilGo}</button></div></div>;
  if (!snap.on || !snap.runs || hello) return <div className="cw slab"><Hello onStay={setHello} onDone={() => { setHello(false); load(); }} /></div>;

  const me = snap.me!;
  const f = loose(q.trim()), found = convs.filter(x => !f || loose(x.name).includes(f));
  const friends = snap.friends ?? [];
  const last = [...msgs].reverse().find(m => !m.from && !m.call && !m.gone);
  const receipt = (m: Msg) => { const n = m.to?.length ?? 0; return !n ? '' : (m.seen?.length ?? 0) >= n ? T.read : (m.got?.length ?? 0) >= n ? T.got : m.to!.some(t => !m.got?.includes(t) && people.get(t)?.live) ? T.going : here?.friend?.post ? M.posted : T.waits; };
  const ringing = snap.ringing;
  const line = (x: Conv) => {
    const m = x.last;
    if (x.group && !x.group.joined) return T.asks;
    if (x.friend?.blocked) return T.blocked;
    if (typing?.conv === x.id) return T.typing(names(typing.from));
    if (x.group?.going) return T.goes(x.group.going);
    // what a friend does now is worth more than the last thing said, once that was read
    if (x.live && !x.unread && doing(x.friend?.status)) return doing(x.friend!.status);
    if (!m) return x.friend ? (x.live ? T.here : T.away) : T.members(x.group!.members.length);
    const t = brief(m);
    return m.call || m.gone ? t : !m.from ? `${T.you}: ${t}` : x.group ? `${names(m.from)}: ${t}` : t;
  };
  const when = (ms: number) => (daysAgo(ms, Date.now()) === 0 ? clock(ms) : shortDay(ms));
  const stamp = (ms: number) => `${[T.today, T.yesterday][daysAgo(ms, Date.now())] ?? shortDay(ms)} ${clock(ms)}`;
  // whoever has nobody yet is shown how somebody gets in; after that, who is there
  const at: Tab = tab || (!friends.length ? (snap.waiting?.length || snap.invites?.length ? 'wait' : 'add') : friends.some(x => x.live) ? 'on' : 'all');
  const waits = (snap.waiting?.length ?? 0) + (snap.groups ?? []).filter(g => !g.joined).length;
  const micOn = mic && !deaf && call.current?.trouble !== 'mic';
  const callConv = every.find(x => x.id === c?.conv), callName = callConv ? titled(callConv) : '';
  const say1 = (m: Msg) => (m.from ? names(m.from) : T.you);
  const atCall = !!c && c.conv === here?.id && joined;
  const leave = () => { hung(); ask({ do: 'leave' }).catch(() => {}); };

  return (
    <div className={'cw slab' + (full && bigNow ? ' wide' : '') + (tiny ? ' tiny' : '') + (arr.list === 'right' ? ' flip' : '') + (arr.talk === 'line' ? ' lines' : ' bubbles') + (arr.room === 'tight' ? ' tight' : '')} style={{ ...styleOf(sizes), ['--words' as string]: words / 100 }} onKeyDown={key}>
      <div className="side">
        <Me me={me} online={snap.online !== false} mic={micOn} deaf={deaf} onMic={() => micTo(!micOn)} onDeaf={() => deafTo(!deaf)} onMood={() => setSheet({ k: 'mood' })} onSetup={() => setSheet({ k: 'setup' })} />
        <List name={(id, m) => { const x = every.find(y => y.id === id); return x ? (x.group ? `${titled(x)} · ${say1(m)}` : m.from ? x.name : `${T.you} › ${x.name}`) : say1(m); }} onGo={(conv, id) => { if (conv === open) { setPool(false); jump(id); } else { goal.current = id; go(conv); } }} convs={found} open={here ? open : ''} c={c} q={q} setQ={setQ} find={find} waits={waits} line={line} onOpen={go} memo={memo} onMemo={() => { go(''); setMemo(true); }} onFriends={() => go('')} menu={menu} setMenu={setMenu} canRoom={friends.length > 0} onInvite={() => setSheet({ k: 'invite' })} onJoin={() => setSheet({ k: 'join' })} onRoom={() => setSheet({ k: 'room' })} />
        <Moves list={snap.moving ?? []} live={moving} people={people} onOpen={go} />
        <HearBar h={hearing} hue={me.hue} />
      </div>
      <Grip k="list" label={T.zList} value={sizes.list} onSize={sizeTo} />

      <main className={(atCall ? 'incall' : '') + (bigNow ? ' large' + (chat ? '' : ' nochat') : '')}>
        {/* it has one place in the page whatever is open, so its sound goes on while one looks elsewhere */}
        {c && call.current && <Stage mini={!atCall} tiny={tiny} canSide={roomy} onTiny={() => tinyTo(!tiny)} onBack={() => go(c.conv)} call={call.current} c={c} me={me} people={people} gone={gone} big={bigNow} full={full} chat={chat} unread={every.find(x => x.id === c.conv)?.unread ?? 0} onFull={() => fullTo(!full)} onChat={() => { setChat(!chat); if (!full) localStorage.setItem('call.chat', chat ? '0' : '1'); }} deaf={deaf} mic={micOn} onMic={micTo} onBig={() => arrange({ call: big ? 'below' : 'side' })} name={callName} onLeave={leave} />}
        {atCall && (bigNow ? chat && <Grip k="chat" after label={T.zChat} value={sizes.chat} onSize={sizeTo} /> : <Grip k="stage" label={T.zStage} value={sizes.stage} onSize={sizeTo} />)}
        {snap.keep && ((!snap.keep.saved && snap.keep.server) || snap.keep.other) && !quietKey && !c && (
          <div className="bkbar" role="status"><Ic n="shield" size={18} /><span>{snap.keep.other ? T.bkOther(snap.keep.other) : T.bkBar}</span><button className="act" onClick={() => setSheet({ k: 'setup', page: 'keep' })}>{T.bkBarGo}</button><button className="ib" aria-label={T.close} title={T.close} onClick={() => { sessionStorage.setItem('call.keylater', '1'); setQuietKey(true); }}><Ic n="x" sw={2} size={14} /></button></div>
        )}
        {ringing && (
          <div className="ringbar" role="alert">
            <Face who={ringing.from} hue={people.get(ringing.from)?.hue ?? 0} on size={80} talk />
            <b>{ringing.name}</b><small>{ringText(ringing, snap)}</small>
            <span><button className="cbtn leave" title={T.decline} aria-label={T.decline} onClick={() => answer(false)}><Ic n="hang" size={22} /></button><button className="cbtn yes" title={T.answer} aria-label={T.answer} onClick={() => answer(true)}><Ic n="phone" size={20} /></button></span>
          </div>
        )}
        {memo ? <Memory hue={name => { const x = name === me.name ? me : friends.find(w => w.name === name); return x && { id: x.id, hue: x.hue }; }} /> : !here ? (
          <Friends snap={snap} convs={convs} tab={at} setTab={setTab} when={when} onOpen={go} onCall={id => { go(id); ring(false, id); }} onInfo={id => setSheet({ k: 'info', id })} />
        ) : !joined ? (
          <div className="asked">
            <RoomIcon name={here.name} size={80} /><h1>{here.name}</h1><p>{T.roomAsk(names(here.group!.owner), here.name)}</p>
            <span><button className="act" onClick={() => { ask({ do: 'room-answer', id: here.id, yes: false }).catch(() => {}); setOpen(''); }}>{T.roomNo}</button><button className="act ok" onClick={() => ask({ do: 'room-answer', id: here.id, yes: true }).catch(() => {})}>{T.roomJoin}</button></span>
          </div>
        ) : <>
          <header>
            <button className="ttl2" onClick={() => setSheet({ k: 'info', id: here.group?.id ?? here.id })} title={T.details}>
              {here.group ? <RoomIcon name={here.group.name} size={36} /> : <Avatar who={here.id} hue={here.friend!.hue} on={here.live} size={36} />}
              <span className="wt"><b>{here.channel ? <><Ic n={here.channel.quiet ? 'bell' : 'hash'} size={16} />{here.name}</> : here.name}{!!(here.friend ?? here.group)?.fade && <Ic n="timer" size={14} />}{pool && ` · ${T.pool}`}</b>
              <small>{here.friend ? (here.friend.blocked ? T.blocked : here.live ? wayName(here.friend.live) + (here.friend.live!.ms ? ` · ${here.friend.live!.ms} ms` : '') : here.friend.seen ? T.seen(when(here.friend.seen)) : T.never) : here.channel ? here.group!.name : here.group!.members.filter(m => m.id !== me.id).map(m => m.name).join(', ')}</small></span>
            </button>
            {!c && !ringing && (here.group?.going ? <button className="act ok" onClick={() => ring(false)}><Ic n="phone" size={15} />{T.comeIn}</button> : <><button className="hb" disabled={!here.live || here.friend?.blocked} title={here.live ? T.call : T.e.offline} aria-label={T.call} onClick={() => ring(false)}><Ic n="phone" size={20} /></button><button className="hb" disabled={!here.live || here.friend?.blocked} title={here.live ? T.video : T.e.offline} aria-label={T.video} onClick={() => ring(true)}><Ic n="cam" size={20} /></button></>)}
            {here.friend && here.live && !here.friend.blocked && <Push to={here.id} name={here.name} className="hb" onBad={setBad} />}
            {atCall && call.current && <button className={'hb' + (spoken ? ' on' : '')} aria-pressed={spoken} title={spoken ? M.spokenHide : M.spoken} aria-label={M.spoken} onClick={() => { setPool(false); setSeek(false); setSpoken(s => !s); }}><Ic n="type" size={19} /></button>}
            <button className={'hb' + (seek ? ' on' : '')} aria-pressed={seek} title={M.find + ' (Ctrl+F)'} aria-label={M.find} onClick={() => { setPool(false); setSeek(s => !s); }}><Ic n="search" size={19} /></button>
            <button className={'hb' + (pool ? ' on' : '')} aria-pressed={pool} title={T.poolOf} aria-label={T.poolOf} onClick={() => setPool(p => !p)}><Ic n="box" size={20} />{!pool && !!(here.friend ?? here.group)?.pool?.new && <em>{(here.friend ?? here.group)!.pool!.new}</em>}</button>
            <button className={'hb' + (side ? ' on' : '')} aria-pressed={side} title={T.people} aria-label={T.people} onClick={() => sideTo(!side)}><Ic n="people" size={20} /></button>
          </header>
          <div className="under">
            {pool ? <PoolPage x={here} ago={when} moving={moving} onBad={setBad} bad={bad} /> : <div className="convo">
              {seek && <Seek conv={here.id} name={say1} onGo={jump} onClose={() => { setSeek(false); area.current?.focus(); }} />}
              <Pins list={pins} conv={here.id} name={say1} onGo={jump} />
              {spoken && atCall && call.current ? <Spoken call={call.current} me={me} people={people} /> : <div className="msgs" ref={scroll} onScroll={e => { const el = e.currentTarget; if (stick.current && el.scrollHeight !== tall.current) { tall.current = el.scrollHeight; el.scrollTop = el.scrollHeight; return; } tall.current = el.scrollHeight; stick.current = el.scrollTop + el.clientHeight >= el.scrollHeight - 40; setLow(!stick.current); if (el.scrollTop < 80) more(); }}>
                <div className="col" role="log" aria-live="polite">
                  {(top || !msgs.length) && <div className="began">{here.group ? <Faces list={here.group.members.filter(m => m.id !== me.id)} size={72} /> : <Face who={here.id} hue={here.friend!.hue} on={here.live} size={72} />}<h1>{here.name}</h1><p>{msgs.length ? T.begin(here.name) : T.empty(here.name)}</p></div>}
                  {msgs.map((m, i) => {
                    const p = msgs[i - 1], day = !p || daysAgo(p.at, m.at) !== 0;
                    const r = m.re ? msgs.find(x => x.id === m.re) : undefined;
                    const head = day || !!r || !!p?.call || p?.from !== m.from || m.at - p.at > 300_000;
                    const w = people.get(m.from || me.id);
                    return (
                      <div key={m.id} className="mday">
                        {day && <div className="dayl"><span>{[T.today, T.yesterday][daysAgo(m.at, Date.now())] ?? dayName(m.at)}</span></div>}
                        <Message m={m} conv={here.id} me={me.id} name={names} head={head} when={stamp(m.at)} who={{ id: m.from || me.id, name: w?.name ?? '?', hue: w?.hue ?? 0, on: !!w?.live }} note={m === last ? receipt(m) : ''}
                          reTo={r ? { who: names(r.from || me.id), hue: people.get(r.from || me.id)?.hue ?? 0, text: r.gone ? T.gone : r.text || r.file?.name || '' } : undefined} moving={moving[m.id] ?? snap.moving?.find(x => x.id === m.id)} onReply={x => { if (edit) done(); setRe(x); area.current?.focus(); }} onGo={jump} onEdit={rewrite} onForward={x => setSheet({ k: 'forward', id: here.id, m: x })} onReport={x => setSheet({ k: 'report', id: x.from!, name: names(x.from!), conv: here.id })} />
                      </div>
                    );
                  })}
                </div>
              </div>}
              <div className="dock">
                <button className={'down' + (low ? ' on' : '')} tabIndex={low ? 0 : -1} aria-hidden={!low} title={T.down} aria-label={T.down} onClick={() => { stick.current = true; scroll.current?.scrollTo({ top: scroll.current.scrollHeight, behavior: 'smooth' }); }}><Ic n="chevd" sw={2} size={16} /></button>
                <Laters list={(snap.later ?? []).filter(l => l.conv === here.id)} onBack={(l: Later) => { if (edit) done(); setText(t => (t.trim() ? t + '\n' + l.text : l.text)); area.current?.focus(); }} />
                {!writes ? <div className="hush"><Ic n="bell" size={16} />{M.chQuietNow}</div> : <form className="composer" onSubmit={e => { e.preventDefault(); post(); }}>
                  {re && <div className="reb"><Ic n="answer" size={14} /><b>{re.from ? names(re.from) : T.you}</b><span>{re.text || re.file?.name}</span><button type="button" onClick={() => setRe(null)} aria-label={T.no} title={T.no}><Ic n="x" sw={2} size={13} /></button></div>}
                  {edit && <div className="reb"><Ic n="pen" size={14} /><b>{M.editing}</b><span>{edit.text}</span><button type="button" onClick={done} aria-label={T.no} title={T.no}><Ic n="x" sw={2} size={13} /></button></div>}
                  {link && !edit && <LinkCard l={link} onDrop={unlink} />}
                  <div className="cb">
                    {!rec && <><Plus onLater={() => setSheet({ k: 'later', id: here.id, text: edit ? '' : text, re: re?.id })} conv={here.id} off={!!here.friend?.blocked} onFile={pick} onPool={pickPool} onPoll={() => setSheet({ k: 'poll', id: here.id })} onBad={setBad} />
                    <textarea ref={area} rows={1} value={text} disabled={here.friend?.blocked} placeholder={here.friend?.blocked ? T.blocked : T.write(here.name)} aria-label={T.write(here.name)} onPaste={paste} onChange={e => write(e.target.value)} onKeyDown={e => { if (e.key === 'Enter' && !e.shiftKey && !composing(e)) { e.preventDefault(); post(); } if (e.key === 'ArrowUp' && !text && !edit) { const m = [...msgs].reverse().find(x => !x.from && x.text && !x.gone && !x.gift && !x.file && !x.call); if (m) { e.preventDefault(); rewrite(m); } } }} />
                    <span className="emow" onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setEmo(false); }}>
                      <button type="button" className={'rb' + (emo ? ' on' : '')} title={T.emoji} aria-label={T.emoji} aria-expanded={emo} disabled={here.friend?.blocked} onClick={() => setEmo(x => !x)}><Ic n="smile" size={21} /></button>
                      {emo && <span className="emos" role="group" aria-label={T.emoji}>{EMO.map(e => <button key={e} type="button" onClick={() => put(e)}>{e}</button>)}</span>}
                    </span></>}
                    {(rec || !text.trim()) && <Speak conv={here.id} off={!!here.friend?.blocked} rec={rec} onRec={on => { setRec(on); if (!on) setTimeout(() => area.current?.focus()); }} onBad={setBad} />}
                    {!rec && <button className="rb go" title={T.send} aria-label={T.send} disabled={!text.trim() || text.trim().length > (edit ? ONE : MOST)}><Ic n="send" sw={2} size={18} /></button>}
                  </div>
                  <Much n={text.trim().length} most={edit ? ONE : MOST} />
                </form>}
                <div className={'note' + (bad ? ' on' : '')} role="status">{bad || (typing?.conv === here.id ? <span className="typ"><i /><i /><i /><b>{T.typing(names(typing.from))}</b></span> : '\u00a0')}</div>
              </div>
            </div>}
          </div>
        </>}
        {over && (aim || (here && joined)) && <div className="dropv"><span><Ic n={pool && !aim ? 'box' : 'upload'} size={34} />{pool && !aim ? T.dropPool : T.dropTo(every.find(x => x.id === aim)?.name ?? here?.name ?? '')}</span></div>}
      </main>
      {side && !bigNow && here && joined && !tiny && <Grip k="people" after label={T.zPeople} value={sizes.people} onSize={sizeTo} />}
      {side && !bigNow && here && joined && !tiny && <Who msgs={msgs} arr={arr} onDress={() => setDress(true)} x={here} me={me.id} hue={me.hue} hearing={hearing} onBad={setBad} when={when} onInfo={() => setSheet({ k: 'info', id: here.group?.id ?? here.id })} onPool={() => setPool(true)} />}
      {dress && <Dress arr={arr} pieces={pieces} arrange={arrange} words={words} onWords={n => { setWords(n); localStorage.setItem('call.words', String(n)); }} onSizes={sizesBack} onClose={() => setDress(false)} />}

      {nudged && <div className={'nudged ' + nudged.kind} key={nudged.n} role="status"><i aria-hidden="true">{pushSign(nudged.kind)}</i><span><Face hue={nudged.hue} on size={26} /><b>{T.pushed[nudged.kind]?.(nudged.name) ?? nudged.name}</b></span></div>}
      <FirstTour id="call" ready={!sheet && !ringing && !c} />
      {sheet?.k === 'mood' && <Mood snap={snap} onClose={() => setSheet(null)} />}
      {sheet?.k === 'setup' && <Setup onDress={() => { setSheet(null); setDress(true); }} first={sheet.page} snap={snap} call={call.current} load={load} onClose={() => setSheet(null)} words={words} onWords={n => { setWords(n); localStorage.setItem('call.words', String(n)); }} onSizes={sizesBack} />}
      {sheet?.k === 'invite' && <Invite snap={snap} onClose={() => setSheet(null)} />}
      {sheet?.k === 'join' && <Join onClose={() => setSheet(null)} />}
      {sheet?.k === 'room' && <NewRoom friends={friends.filter(x => !x.blocked)} onClose={() => setSheet(null)} onMade={id => { setSheet(null); go(id); }} />}
      {sheet?.k === 'poll' && <PollNew conv={sheet.id} onClose={() => setSheet(null)} />}
      {sheet?.k === 'later' && <LaterNew conv={sheet.id} first={sheet.text} re={sheet.re} onClose={() => setSheet(null)} onDone={() => { setSheet(null); if (sheet.text) { setText(''); setRe(null); } }} />}
      {sheet?.k === 'forward' && <Forward m={sheet.m} from={sheet.id} convs={every} onClose={() => setSheet(null)} />}
      {sheet?.k === 'report' && <Report id={sheet.id} name={sheet.name} conv={sheet.conv} friend={friends.some(x => x.id === sheet.id && !x.blocked)} onClose={() => setSheet(null)} />}
      {sheet?.k === 'info' && convs.some(x => x.id === sheet.id) && <Info onReport={(id, name) => setSheet({ k: 'report', id, name, conv: sheet.id })} c={convs.find(x => x.id === sheet.id)!} me={me.id} friends={friends} onClose={() => setSheet(null)} onGone={() => { setSheet(null); go(''); }} />}
    </div>
  );
}

function ringText(r: Ring, s: Snap) {
  const room = r.room ?? s.groups?.find(g => g.id === r.conv)?.name;
  return room ? T.ringsRoom(r.name, room) : T.rings(r.name);
}

titleBar('MoonCall');
mount(<Window />);
