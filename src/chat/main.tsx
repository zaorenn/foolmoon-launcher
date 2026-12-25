// MoonAgent's conversations in a window of their own: the list on the left (new, open, rename,
// delete), the whole conversation on the right, and a box to carry on by typing, by voice, or in a
// spoken conversation. A question asked here runs through the notch like any other, so it shows
// its steps and speaks there too.
import { mount } from '../ui/safe';
import { FirstTour } from '../ui/tour';
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { emit } from '@tauri-apps/api/event';
import '../ui/native';
import '../ui/tokens.css';
import './chat.css';
import { titleBar } from '../ui/titlebar';
import { lang, on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { Moon } from '../ui/moon';
import { pref, watchLook } from '../ui/look';
import { Md, plain } from './md';
import { Cards, addBlock, type Block } from '../ui/cards';
import { composing, loose } from '../ui/text';
import { daysAgo } from '../ui/time';
import * as i18n from '../i18n/chat/main';

type ChatItem = { id: string; title: string; updated: number; asked: number; last: string; current: boolean; pinned?: boolean };
type Said = { role: 'user' | 'assistant'; text: string; blocks?: Block[] };
type Step = { id: string; title: string; status: string };
type Voice = { state: 'listening' | 'transcribing'; t0: number };

/** Who answers as MoonAgent now, and whether what is said is the answer (not one it only asks something). */
const chosen = () => pref.get('agent', 'moon') || 'moon';
const ours = (agent: string) => agent === 'moon' || agent === chosen();

const L = lang();
document.documentElement.lang = L;
const T = i18n.T[L];

watchLook();

function groupOf(ms: number) {
  const ago = daysAgo(ms, Date.now());
  return ago <= 0 ? T.today : ago === 1 ? T.yesterday : ago < 7 ? T.week : T.older;
}
const loc = L === 'tr' ? 'tr-TR' : 'en-US';
const timeOf = (ms: number) => {
  const d = new Date(ms);
  return daysAgo(ms, Date.now()) === 0 ? d.toLocaleTimeString(loc, { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' }) : d.toLocaleDateString(loc, { day: 'numeric', month: 'short' });
};

// Moon drawn lit enough to read at a glance, whatever tonight's phase is
const LIT = 0.3;
const BARS = 34;
/** What is being heard, drawn on its own so the level updates don't redraw the conversation. */
function Listening({ voice }: { voice: Voice }) {
  const [levels, setLevels] = useState<number[]>(() => Array(BARS).fill(0));
  const [heard, setHeard] = useState('');
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const un = [
      on<number>('dict-level', l => setLevels(v => [...v.slice(1), Math.min(1, l * 1.6)])),
      on<{ text: string }>('dict-text', p => setHeard(p.text)),
    ];
    const id = setInterval(() => setNow(Date.now()), 500);
    return () => { un.forEach(u => u.then(f => f())); clearInterval(id); };
  }, []);
  const s = Math.max(0, Math.floor((now - voice.t0) / 1000));
  return (
    <div className={'hear ' + voice.state}>
      {voice.state === 'listening'
        ? <span className="bars" aria-hidden="true">{levels.map((l, i) => <i key={i} style={{ transform: `scaleY(${0.1 + l * 0.9})` }} />)}</span>
        : <span className="scan" aria-hidden="true" />}
      <span className="heard">{(heard.length > 90 ? '…' + heard.slice(-90) : heard) || (voice.state === 'listening' ? T.listening : T.transcribing)}</span>
      {voice.state === 'listening' && <span className="tm">{Math.floor(s / 60)}:{String(s % 60).padStart(2, '0')}</span>}
    </div>
  );
}

type Acts = { edit: () => void; again: () => void; copy: (i: number, text: string) => void; send: (t: string) => void };

// The conversation so far. Drawn apart from the answer coming in, so a long conversation is not
// drawn again for every word of it.
const Past = memo(function Past({ past, busy, asked, copied, speed, acts }: { past: Said[]; busy: boolean; asked: boolean; copied: number; speed: number | null; acts: Acts }) {
  const idle = !busy && !asked;
  const lastUser = past.map(m => m.role).lastIndexOf('user');
  return (
    <>
      {past.map((m, i) => {
        // the last question can be changed, and the last answer asked for again
        const lastQ = idle && m.role === 'user' && i === lastUser;
        const lastA = idle && m.role !== 'user' && i === past.length - 1;
        return m.role === 'user'
        ? <div key={i} className="msg user">
            {lastQ && <button className="uedit" onClick={acts.edit} title={T.edit} aria-label={T.edit}><Ic n="pen" sw={1.9} size={12} /></button>}
            <div className="ub">{m.text}</div>
          </div>
        : (
          <div key={i} className="msg ai">
            <span className="av"><Moon size={15} p={LIT} /></span>
            <div className="body">
              <div className="md"><Md text={m.text} /></div>
              <Cards blocks={m.blocks} wide onAsk={busy ? undefined : acts.send} />
              <div className={'tools' + (lastA ? ' last' : '')}>
                <button onClick={() => acts.copy(i, m.text)}><Ic n={copied === i ? 'check' : 'copy'} sw={1.9} size={12} />{copied === i ? T.copied : T.copy}</button>
                {lastA && <button onClick={acts.again}><Ic n="refresh" sw={1.9} size={12} />{T.again}</button>}
                {lastA && speed !== null && <span className="tps">{speed.toLocaleString(L)} {T.tps}</span>}
              </div>
            </div>
          </div>
        );
      })}
    </>
  );
});

function Chat() {
  const [chats, setChats] = useState<ChatItem[]>([]);
  const [said, setSaid] = useState<Said[]>([]);
  const [q, setQ] = useState('');
  const [draft, setDraft] = useState('');
  const [busy, setBusy] = useState(false);
  // the answer just finished, for a screen reader to read out: the words stream in one by one and
  // are not read as they come
  const [heard, setHeard] = useState('');
  const [asked, setAsked] = useState('');
  const [live, setLive] = useState('');
  /** The cards the answer coming in has shown so far. */
  const [cards, setCards] = useState<Block[]>([]);
  const [steps, setSteps] = useState<Step[]>([]);
  const [err, setErr] = useState('');
  const [editing, setEditing] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);
  const [voice, setVoiceState] = useState<Voice | null>(null);
  const [talk, setTalk] = useState(false);
  const [ears, setEars] = useState(false);
  const [copied, setCopied] = useState(-1);
  // how fast the last answer streamed, and whether the live turn's steps are all shown
  const [speed, setSpeed] = useState<number | null>(null);
  const [allSteps, setAllSteps] = useState(false);
  const [note, setNote] = useState('');
  const voiceRef = useRef<Voice | null>(null);
  const setVoice = (v: Voice | null) => { voiceRef.current = v; setVoiceState(v); };
  const liveRef = useRef('');
  /** The question this window just sent: its own agent-ask echo does not start it again. */
  const sentRef = useRef('');
  /** Bumped by every turn, so a slow history load from the last one cannot clear the next. */
  const turn = useRef(0);
  const busyRef = useRef(false);
  busyRef.current = busy;
  const box = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const stick = useRef(true);
  const [away, setAway] = useState(false);

  const load = () => {
    invoke<ChatItem[]>('chats_list').then(setChats, () => {});
    invoke<Said[]>('moon_history').then(setSaid, () => {});
  };
  const loadEars = () => invoke<{ on: boolean }>('wake_status').then(s => setEars(!!s.on), () => {});
  useEffect(() => {
    load();
    loadEars();
    input.current?.focus();
    const un = [
      on('chats-changed', load),
      on<{ agent: string; update: { sessionUpdate: string; content?: { text?: string }; toolCallId?: string; title?: string; status?: string; block?: Block } }>('acp-update', p => {
        if (!ours(p.agent)) return;
        const u = p.update;
        setBusy(true);
        if (u.sessionUpdate === 'agent_message_chunk') { liveRef.current += u.content?.text ?? ''; setLive(liveRef.current); }
        if (u.sessionUpdate === 'agent_message_reset') { liveRef.current = ''; setLive(''); }
        if (u.sessionUpdate === 'rich_block' && u.block) { const b = u.block; setCards(c => addBlock(c, b)); }
        if (u.sessionUpdate === 'tool_call' && u.toolCallId) { const s = { id: u.toolCallId, title: u.title ?? '', status: u.status ?? 'pending' }; setSteps(ss => [...ss.filter(x => x.id !== s.id), s]); }
        if (u.sessionUpdate === 'tool_call_update' && u.toolCallId) setSteps(ss => ss.map(x => (x.id === u.toolCallId ? { ...x, title: u.title ?? x.title, status: u.status ?? x.status } : x)));
      }),
      on<{ agent: string; text: string }>('agent-ask', p => {
        if (!ours(p.agent)) return;
        if (sentRef.current && sentRef.current === p.text) { sentRef.current = ''; return; }
        begin(p.text);
      }),
      on<{ agent: string; state: string; detail?: string }>('acp-status', p => {
        // (another agent's program ending is not a turn)
        if (!ours(p.agent) || p.state === 'exited') return;
        if (p.state === 'idle') {
          // a turn that failed (no model, the server gone) is not kept: its question and what went
          // wrong stay on screen instead of vanishing with the live answer
          const said = liveRef.current.trim();
          const failed = p.detail === 'error';
          const mine = turn.current;
          // the live answer stays until the saved conversation that holds it has loaded, so it
          // doesn't blink out and back
          invoke<ChatItem[]>('chats_list').then(setChats, () => {});
          invoke<Said[]>('moon_history').then(h => h, () => null).then(h => {
            if (h) setSaid(h);
            if (mine !== turn.current) return;
            setBusy(false); setSteps([]); setCards([]); liveRef.current = ''; setLive('');
            if (failed) setErr(said || T.failed); else { setAsked(''); setHeard(plain(said)); }
          });
        }
        else setBusy(true);
      }),
      // only what goes to Moon shows here; plain dictation types into whatever has the focus
      on<{ state: string; agent: boolean; text: string }>('dict-state', d => {
        if (d.state === 'listening' && d.agent) { setVoice({ state: 'listening', t0: Date.now() }); setErr(''); }
        else if (d.state === 'transcribing' && voiceRef.current) setVoice({ ...voiceRef.current, state: 'transcribing' });
        else {
          if (d.state === 'error' && voiceRef.current && d.text) setErr(d.text);
          setVoice(null);
        }
      }),
      on<boolean>('talk-state', v => setTalk(!!v)),
      on<{ agent: string; tps: number }>('moon-speed', p => { if (p.agent === 'moon') setSpeed(p.tps); }),
    ];
    // the notch keeps the conversation mode; ask it where it stands
    emit('talk-ask').catch(() => {});
    const keys = (e: KeyboardEvent) => {
      if (e.ctrlKey && (e.key === 'n' || e.key === 'N')) { e.preventDefault(); fresh(); }
      if (e.key !== 'Escape') return;
      // Esc stops listening first, then takes back a delete being asked about; then closes the
      // window, unless something is being typed or renamed
      if (voiceRef.current) { invoke('talk_stop').catch(() => {}); return; }
      if (document.querySelector('.sure')) { setConfirm(null); return; }
      if (!input.current?.value && !document.querySelector('.ren, .sure')) window.close();
    };
    const focus = () => loadEars();
    window.addEventListener('keydown', keys);
    window.addEventListener('focus', focus);
    return () => { un.forEach(u => u.then(f => f())); window.removeEventListener('keydown', keys); window.removeEventListener('focus', focus); };
  }, []);

  useLayoutEffect(() => {
    const el = box.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [said, live, steps, asked]);

  const begin = (text: string) => { turn.current++; setAsked(text); setBusy(true); setErr(''); setHeard(''); setSteps([]); setCards([]); setAllSteps(false); setSpeed(null); liveRef.current = ''; setLive(''); stick.current = true; };
  const send = (said?: string) => {
    const text = (said ?? draft).trim();
    if (!text || busyRef.current) return;
    busyRef.current = true;
    if (said === undefined) setDraft('');
    if (input.current) input.current.style.height = '';
    begin(text);
    sentRef.current = text;
    // the notch runs it, as it does a spoken or typed question, and shows its steps there too
    emit('agent-ask', { agent: chosen(), text });
  };
  const stop = () => invoke('agent_cancel', { agent: chosen() }).catch(() => {});
  const fresh = () => invoke('chat_new').then(() => { setSaid([]); setErr(''); input.current?.focus(); }, () => {});
  const open = (id: string) => invoke('chat_open', { id }).then(() => { setErr(''); stick.current = true; input.current?.focus(); }, e => setErr(String(e)));
  const remove = (id: string) => { setConfirm(null); invoke('chat_delete', { id }).catch(() => {}); };
  const pin = (c: ChatItem) => { invoke('chat_pin', { id: c.id, on: !c.pinned }).catch(() => {}); };
  const rename = (id: string, title: string) => { setEditing(null); if (title.trim()) invoke('chat_rename', { id, title }).catch(() => {}); };
  // one question by voice: it listens until a pause (or a second click) and sends what was said
  const mic = () => {
    if (voice?.state === 'listening') invoke('talk_send').catch(() => {});
    else if (!voice && !busy) invoke('talk_listen').catch(() => {});
  };
  const toggleTalk = () => {
    if (talk) { emit('talk-end').catch(() => {}); if (voice) invoke('talk_stop').catch(() => {}); }
    else { emit('talk-start').catch(() => {}); if (!busy && !voice) invoke('talk_listen').catch(() => {}); }
    setTalk(!talk);
  };
  const toggleEars = () => { setEars(!ears); invoke<boolean>('wake_toggle').then(setEars, () => setEars(ears)); };
  // the last question taken back: asked again as it was, or put back in the box to change
  const again = () => invoke<string>('chat_take_back').then(t => { invoke<Said[]>('moon_history').then(setSaid, () => {}); send(t); }, e => setErr(String(e)));
  const edit = () => invoke<string>('chat_take_back').then(t => {
    invoke<Said[]>('moon_history').then(setSaid, () => {});
    setSpeed(null);
    setDraft(t);
    requestAnimationFrame(() => { const el = input.current; if (el) { el.focus(); el.setSelectionRange(t.length, t.length); el.style.height = ''; el.style.height = Math.min(el.scrollHeight, 180) + 'px'; } });
  }, e => setErr(String(e)));
  const saveMd = () => invoke<string | null>('chat_export', { id: cur?.id ?? '' }).then(p => { if (p) { setNote(T.savedTo); setTimeout(() => setNote(''), 1600); } }, e => setErr(String(e)));
  const copy = (i: number, text: string) => navigator.clipboard.writeText(text).then(() => { setCopied(i); window.setTimeout(() => setCopied(c => (c === i ? -1 : c)), 1400); }, () => {});

  const shown = useMemo(() => {
    const k = loose(q.trim());
    return k ? chats.filter(c => loose(c.title + ' ' + c.last).includes(k)) : chats;
  }, [chats, q]);
  const cur = chats.find(c => c.current);
  // the question running now is drawn below the conversation, so the conversation leaves it out
  const past = useMemo(() => (asked && said.length && said[said.length - 1].role === 'user' && said[said.length - 1].text.endsWith(asked.trim()) ? said.slice(0, -1) : said), [said, asked]);
  // the same handlers for the whole life of the window, each calling the newest one
  const now = useRef<Acts>({ edit, again, copy, send: t => send(t) });
  now.current = { edit, again, copy, send: t => send(t) };
  const acts = useMemo<Acts>(() => ({ edit: () => now.current.edit(), again: () => now.current.again(), copy: (i, t) => now.current.copy(i, t), send: t => now.current.send(t) }), []);
  const state = steps.some(s => s.status === 'in_progress' || s.status === 'pending') ? T.working : T.thinking;
  const blank = !past.length && !asked;

  let group = '';
  return (
    <div className="cw slab">
      <aside className="side">
        <div className="side-head">
          <label className="find"><Ic n="search" sw={2} size={14} /><input value={q} onChange={e => setQ(e.target.value)} placeholder={T.search} spellCheck={false} /></label>
          <button className="ib" onClick={fresh} title={T.fresh} aria-label={T.fresh}><Ic n="compose" sw={1.8} size={17} /></button>
        </div>
        <div className="list">
          {!shown.length && <p className="none">{q ? T.noMatch : T.empty}</p>}
          {shown.map(c => {
            const g = c.pinned ? T.kept : groupOf(c.updated);
            const head = g !== group ? (group = g) : null;
            return (
              <div key={c.id}>
                {head && <div className="grp">{head}</div>}
                <div className={'item' + (c.current ? ' on' : '')} title={plain(c.last)} role="button" tabIndex={editing === c.id ? -1 : 0} aria-current={c.current || undefined}
                  onClick={() => !c.current && open(c.id)} onDoubleClick={() => setEditing(c.id)}
                  onKeyDown={e => { if (e.target !== e.currentTarget) return; if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); if (!c.current) open(c.id); } else if (e.key === 'F2') setEditing(c.id); else if (e.key === 'Delete') setConfirm(c.id); }}>
                  {editing === c.id
                    // Enter and Esc give the keyboard back to the list; leaving the box keeps the name, unless
                    // it was left with Esc
                    ? <input className="ren" autoFocus defaultValue={c.title} onClick={e => e.stopPropagation()}
                        onBlur={e => { if (e.currentTarget.dataset.cancel) setEditing(null); else rename(c.id, e.currentTarget.value); }}
                        onKeyDown={e => {
                          if (e.key !== 'Enter' && e.key !== 'Escape') return;
                          e.preventDefault();
                          e.stopPropagation();
                          if (e.key === 'Escape') e.currentTarget.dataset.cancel = '1';
                          const item = e.currentTarget.closest<HTMLElement>('.item');
                          if (item) item.focus(); else e.currentTarget.blur();
                        }} />
                    : <>
                        <span className="tt">{c.title || T.untitled}</span>
                        <span className="tm">{timeOf(c.updated)}</span>
                        <span className="acts" onClick={e => e.stopPropagation()}>
                          <button className={c.pinned ? 'on' : ''} aria-pressed={!!c.pinned} onClick={() => pin(c)} title={c.pinned ? T.unpin : T.pin} aria-label={c.pinned ? T.unpin : T.pin}><Ic n="pin" sw={1.9} size={13} /></button>
                          <button onClick={() => setEditing(c.id)} title={T.rename} aria-label={T.rename}><Ic n="pen" sw={1.9} size={13} /></button>
                          <button onClick={() => setConfirm(c.id)} title={T.del} aria-label={T.del}><Ic n="trash" sw={1.9} size={13} /></button>
                        </span>
                      </>}
                  {confirm === c.id && (
                    // as in Explorer, Delete then Enter deletes; Esc or Cancel goes back to the list
                    <span className="sure" onClick={e => e.stopPropagation()}
                      onKeyDown={e => { if (e.key === 'Escape') { e.stopPropagation(); setConfirm(null); e.currentTarget.closest<HTMLElement>('.item')?.focus(); } }}>
                      <span>{T.delAsk}</span><button className="yes" autoFocus onClick={() => remove(c.id)}>{T.yes}</button>
                      <button onClick={e => { setConfirm(null); e.currentTarget.closest<HTMLElement>('.item')?.focus(); }}>{T.no}</button>
                    </span>
                  )}
                </div>
              </div>
            );
          })}
        </div>
        <div className="side-foot">
          <button className={'ears' + (ears ? ' on' : '')} onClick={toggleEars} title={ears ? T.earsOn : T.earsOff} role="switch" aria-checked={ears}>
            <Moon size={15} p={LIT} light={ears ? undefined : 'var(--ink3)'} /><span>{T.ears}</span><i className="sw"><b /></i>
          </button>
        </div>
      </aside>

      <main>
        <header>
          <div className="ttl">
            <b>{cur?.title || T.untitled}</b>
            {cur && cur.asked > 0 && <small>{T.questions(cur.asked)} · {timeOf(cur.updated)}</small>}
          </div>
          {talk && <span className="pill talkp"><i />{T.talk}</span>}
          {busy && <span className="pill"><span className="shim">{state}</span></span>}
          {note && <span className="pill">{note}</span>}
          {!blank && !busy && <button className="ib" onClick={saveMd} title={T.save} aria-label={T.save}><Ic n="down" sw={1.8} size={16} /></button>}
        </header>
        <div className={'line' + (busy ? ' on' : '')} />
        <div className="msgs" ref={box} onScroll={e => { const el = e.currentTarget; stick.current = el.scrollTop + el.clientHeight >= el.scrollHeight - 30; setAway(el.scrollTop + el.clientHeight < el.scrollHeight - 160); }}>
          <div className={'col' + (blank ? ' blank' : '')}>
            {blank && (
              <div className="hello">
                <div className="orb"><Moon size={46} p={LIT} /></div>
                <h1>{T.hello}</h1>
                <p>{T.helloSub}</p>
                <div className="tries">{T.tries.map((x, i) => <button key={x} style={{ animationDelay: 120 + i * 50 + 'ms' }} onClick={e => { e.stopPropagation(); send(x); }}>{x}</button>)}</div>
                <div className="keys"><span><kbd className="kb">Enter</kbd>{T.kSend}</span><span><kbd className="kb">Ctrl N</kbd>{T.kNew}</span><span><kbd className="kb">Esc</kbd>{T.kClose}</span></div>
              </div>
            )}
            <Past past={past} busy={busy} asked={!!asked} copied={copied} speed={speed} acts={acts} />
            {asked && <div className="msg user"><div className="ub">{asked}</div></div>}
            {busy && (
              <div className={'msg ai' + (live ? ' live' : '')}>
                <span className="av busy"><Moon size={15} p={LIT} /></span>
                <div className="body">
                  {steps.length > 0 && (
                    <div className="thread">
                      {/* a long run of steps folds away: what is happening now stays in view */}
                      {steps.length > 3 && (
                        <button className="tsum" aria-expanded={allSteps} onClick={() => setAllSteps(v => !v)}>
                          <i /><span>{T.steps(steps.length)}</span><Ic n="chevd" sw={2.2} size={12} />
                        </button>
                      )}
                      {(allSteps || steps.length <= 3 ? steps : steps.slice(-2)).map(s => <div key={s.id} className={'tstep ' + s.status}><i /><span>{s.title}</span></div>)}
                    </div>
                  )}
                  {live ? <div className="md"><Md text={live} /></div> : <span className="shim think">{state}</span>}
                  <Cards blocks={cards} wide />
                </div>
              </div>
            )}
            {err && <p className="err" role="alert"><Ic n="alert" sw={1.9} size={13} />{err}</p>}
            <p className="vh" role="status">{heard}</p>
          </div>
        </div>
        <div className="dock">
          {/* reading back up while an answer comes in: one tap returns to the newest line */}
          <button className={'down' + (away ? ' on' : '')} aria-label={T.down} title={T.down} tabIndex={away ? 0 : -1}
            onClick={() => { const el = box.current; if (el) { stick.current = true; el.scrollTo({ top: el.scrollHeight, behavior: 'smooth' }); } }}>
            <Ic n="chevd" sw={2.2} size={15} />
          </button>
          <form className={'composer' + (voice ? ' hearing' : '') + (talk ? ' talking' : '')} onSubmit={e => { e.preventDefault(); send(); }} onClick={() => !voice && input.current?.focus()}>
            {voice
              ? <Listening voice={voice} />
              : <textarea
                  ref={input}
                  rows={1}
                  value={draft}
                  placeholder={T.ask}
                  spellCheck={false}
                  onFocus={() => invoke('moon_warm').catch(() => {})}
                  onChange={e => { setDraft(e.target.value); const t = e.target; t.style.height = 'auto'; t.style.height = Math.min(t.scrollHeight, 180) + 'px'; }}
                  onKeyDown={e => { if (e.key === 'Enter' && !e.shiftKey && !composing(e)) { e.preventDefault(); send(); } }}
                />}
            <div className="bar" onClick={e => e.stopPropagation()}>
              <button type="button" className={'chip' + (talk ? ' on' : '')} onClick={toggleTalk} title={talk ? T.talkOff : T.talkOn} aria-pressed={talk}>
                <span className="eq" aria-hidden="true"><i /><i /><i /><i /></span>{T.talk}
              </button>
              <span className="grow" />
              <button type="button" className={'rb mic' + (voice ? ' rec' : '')} onClick={mic} disabled={busy && !voice} title={voice ? T.micSend : busy ? T.busyMic : T.mic}>
                <Ic n={voice?.state === 'listening' ? 'stop' : 'mic'} sw={1.9} size={16} />
              </button>
              {busy
                ? <button type="button" className="rb go stop" onClick={stop} title={T.stop}><Ic n="stop" sw={2} size={14} /></button>
                : <button type="submit" className="rb go" disabled={!draft.trim() || !!voice} title={T.send}><Ic n="ask" sw={2.1} size={16} /></button>}
            </div>
          </form>
          <p className={'note' + (talk ? ' on' : '')}>{talk ? T.talkNote : ' '}</p>
        </div>
      </main>
      <FirstTour id="chat" ready={!voice && !talk} />
    </div>
  );
}

titleBar('MoonAgent');
mount(<Chat />);
