// MoonAgent's conversations in a window of their own: the list on the left (new, open, rename,
// delete), the whole conversation on the right, and a box to carry on by typing, by voice, or in a
// spoken conversation. A question asked here runs through the notch like any other, so it shows
// its steps and speaks there too.
import { mount } from '../ui/safe';
import { FirstTour } from '../ui/tour';
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { emit } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import '../ui/native';
import '../ui/tokens.css';
import './chat.css';
import { titleBar } from '../ui/titlebar';
import { api, lang, links, on, type AgentInfo, type Skill } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { Moon } from '../ui/moon';
import { pref, watchLook } from '../ui/look';
import { Md, plain } from './md';
import { Cards, addBlock, type Block } from '../ui/cards';
import { composing, loose } from '../ui/text';
import { daysAgo } from '../ui/time';
import * as i18n from '../i18n/chat/main';
import { Mark, Who } from './who';
import { fileName, partsOf, shortModel, withFiles } from './parts';
import './who.css';

type ChatItem = { id: string; title: string; updated: number; asked: number; last: string; current: boolean; pinned?: boolean; by?: string };
type Said = { role: 'user' | 'assistant'; text: string; blocks?: Block[]; by?: string; model?: string };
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

/** What the user said, and the files that went with it. */
function Mine({ text }: { text: string }) {
  const { words, files } = partsOf(text);
  return <div className="ub">{words}{files.length > 0 && <span className="ubf">{files.map(f => <i key={f} title={f}><Ic n="attach" sw={1.9} size={11} />{fileName(f)}</i>)}</span>}</div>;
}

type Acts = { edit: () => void; again: () => void; copy: (i: number, text: string) => void; send: (t: string) => void };

// The conversation so far. Drawn apart from the answer coming in, so a long conversation is not
// drawn again for every word of it.
const Past = memo(function Past({ past, names, busy, asked, copied, speed, acts }: { past: Said[]; names: Record<string, string>; busy: boolean; asked: boolean; copied: number; speed: number | null; acts: Acts }) {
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
            <Mine text={m.text} />
          </div>
        : (
          <div key={i} className="msg ai">
            <span className="av"><Mark by={m.by ?? 'moon'} name={names[m.by ?? 'moon'] ?? m.by ?? ''} /></span>
            <div className="body">
              {(m.by || m.model) && <small className="by">{names[m.by ?? 'moon'] ?? m.by}{m.model && ' · ' + shortModel(m.model)}</small>}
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
  // who answers; what is added to the next message; the skills "/" offers; what was found in the conversations
  const [agents, setAgents] = useState<AgentInfo[]>([]), [who, setWho] = useState(chosen);
  const [files, setFiles] = useState<string[]>([]), [over, setOver] = useState(false);
  const [skills, setSkills] = useState<Skill[] | null>(null);
  const [only, setOnly] = useState(''), [hits, setHits] = useState<Record<string, string>>({});
  /** The agent of the turn that runs: what it tells is this conversation's, whoever is chosen meanwhile. */
  const turnOf = useRef('');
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

  const mine = (agent: string) => ours(agent) || agent === turnOf.current;
  const pick = (id: string) => { setWho(id); pref.set('agent', id); };
  const add = (l: string[] | null | undefined) => { if (l?.length) setFiles(f => [...new Set([...f, ...l])].slice(0, 8)); input.current?.focus(); };
  const load = () => {
    invoke<ChatItem[]>('chats_list').then(setChats, () => {});
    invoke<Said[]>('moon_history').then(setSaid, () => {});
  };
  const loadEars = () => invoke<{ on: boolean }>('wake_status').then(s => setEars(!!s.on), () => {});
  useEffect(() => {
    load();
    loadEars();
    input.current?.focus();
    const loadWho = () => api.agents().then(a => { const l = (a ?? []).filter(x => x.installed); setAgents(l); setWho(l.some(x => x.id === chosen()) ? chosen() : 'moon'); }, () => {});
    loadWho();
    // (in a test, or a window of a browser, there is nothing to drop on)
    const drop = Promise.resolve().then(() => getCurrentWebview().onDragDropEvent(e => {
      const p = e.payload;
      setOver(p.type === 'enter' || p.type === 'over');
      if (p.type === 'drop') add(p.paths);
    })).catch(() => () => {});
    const un = [
      drop,
      on('agents-changed', loadWho),
      on<{ k: string; v: string }>('fm-pref', p => { if (p.k === 'agent' && p.v) setWho(p.v); }),
      on('chats-changed', load),
      on<{ agent: string; update: { sessionUpdate: string; content?: { text?: string }; toolCallId?: string; title?: string; status?: string; block?: Block } }>('acp-update', p => {
        if (!mine(p.agent)) return;
        const u = p.update;
        setBusy(true);
        if (u.sessionUpdate === 'agent_message_chunk') { liveRef.current += u.content?.text ?? ''; setLive(liveRef.current); }
        if (u.sessionUpdate === 'agent_message_reset') { liveRef.current = ''; setLive(''); }
        if (u.sessionUpdate === 'rich_block' && u.block) { const b = u.block; setCards(c => addBlock(c, b)); }
        if (u.sessionUpdate === 'tool_call' && u.toolCallId) { const s = { id: u.toolCallId, title: u.title ?? '', status: u.status ?? 'pending' }; setSteps(ss => [...ss.filter(x => x.id !== s.id), s]); }
        if (u.sessionUpdate === 'tool_call_update' && u.toolCallId) setSteps(ss => ss.map(x => (x.id === u.toolCallId ? { ...x, title: u.title ?? x.title, status: u.status ?? x.status } : x)));
      }),
      on<{ agent: string; text: string }>('agent-ask', p => {
        turnOf.current = p.agent;
        if (sentRef.current && sentRef.current === p.text) { sentRef.current = ''; return; }
        begin(p.text);
      }),
      on<{ agent: string; state: string; detail?: string }>('acp-status', p => {
        // (another agent's program ending is not a turn)
        if (!mine(p.agent) || p.state === 'exited') return;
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
    const give = said === undefined ? files : [];
    const words = (said ?? draft).trim() || (give.length ? T.lookAt : '');
    if (!words || busyRef.current) return;
    busyRef.current = true;
    const text = withFiles(words, give, T.files, who === 'chatgpt');
    if (said === undefined) { setDraft(''); setFiles([]); }
    if (input.current) input.current.style.height = '';
    begin(text);
    sentRef.current = text;
    // the notch runs it, as it does a spoken or typed question, and shows its steps there too
    turnOf.current = who;
    emit('agent-ask', { agent: who, text, ...(give.length && who === 'chatgpt' ? { files: give } : {}) });
  };
  const stop = () => invoke('agent_cancel', { agent: turnOf.current || who }).catch(() => {});
  const fresh = () => invoke('chat_new').then(() => { setSaid([]); setErr(''); input.current?.focus(); }, () => {});
  // an earlier conversation goes on with whoever it was with, if that one is still here
  const open = (id: string) => invoke('chat_open', { id }).then(() => { const by = chats.find(c => c.id === id)?.by; if (by && by !== who && agents.some(a => a.id === by)) pick(by); setErr(''); stick.current = true; input.current?.focus(); }, e => setErr(String(e)));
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

  // the names are looked through at once, everything that was said a moment later
  useEffect(() => {
    if (q.trim().length < 2) { setHits({}); return; }
    let on = true;
    const t = setTimeout(() => invoke<{ id: string; text: string }[]>('chats_find', { q }).then(l => { if (on) setHits(Object.fromEntries((l ?? []).map(h => [h.id, h.text]))); }, () => {}), 160);
    return () => { on = false; clearTimeout(t); };
  }, [q, chats]);
  const names = useMemo<Record<string, string>>(() => ({ moon: 'MoonAgent', chatgpt: 'ChatGPT', ...Object.fromEntries(agents.map(a => [a.id, a.name])) }), [agents]);
  const kinds = useMemo(() => [...new Set(chats.map(c => c.by ?? 'moon'))], [chats]);
  const kind = kinds.length > 1 && kinds.includes(only) ? only : '';
  const shown = useMemo(() => {
    const k = loose(q.trim());
    const l = kind ? chats.filter(c => (c.by ?? 'moon') === kind) : chats;
    return k ? l.filter(c => hits[c.id] || loose(c.title + ' ' + c.last).includes(k)) : l;
  }, [chats, q, hits, kind]);
  // "/" at the start offers the skills MoonAgent and the others here can use (ChatGPT has none)
  const slash = who !== 'chatgpt' && /^\/[^\s/]*$/.test(draft) ? loose(draft.slice(1)) : null;
  useEffect(() => { if (slash !== null && !skills) links.skills().then(l => setSkills(l ?? []), () => setSkills([])); }, [slash !== null]);
  const offered = slash === null || !skills ? [] : skills.filter(s => loose(s.name + ' ' + s.description).includes(slash)).slice(0, 6);
  const [at, setAt] = useState(0);
  useEffect(() => setAt(0), [slash]);
  const useSkill = (s: Skill) => { setDraft(T.useSkill(s.name)); requestAnimationFrame(() => { const el = input.current; el?.focus(); el?.setSelectionRange(el.value.length, el.value.length); }); };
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
        {kinds.length > 1 && <div className="kinds" role="group" aria-label={T.who}>{['', ...kinds].map(k => <button key={k} aria-pressed={kind === k} className={kind === k ? 'on' : ''} onClick={() => setOnly(k)}>{k ? names[k] ?? k : T.all}</button>)}</div>}
        <div className="list">
          {!shown.length && <p className="none">{q ? T.noMatch : T.empty}</p>}
          {shown.map(c => {
            const g = c.pinned ? T.kept : groupOf(c.updated);
            const head = g !== group ? (group = g) : null;
            return (
              <div key={c.id}>
                {head && <div className="grp">{head}</div>}
                <div className={'item' + (c.current ? ' on' : '') + (hits[c.id] && q ? ' hit' : '')} title={plain(c.last)} role="button" tabIndex={editing === c.id ? -1 : 0} aria-current={c.current || undefined}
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
                        {kinds.length > 1 && <span className="im" title={names[c.by ?? 'moon'] ?? c.by}><Mark by={c.by ?? 'moon'} name={names[c.by ?? 'moon'] ?? c.by ?? ''} size={13} /></span>}
                        <span className="tt">{c.title || T.untitled}{hits[c.id] && q && <small>{plain(hits[c.id])}</small>}</span>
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
                <div className="keys"><span><kbd className="kb">Enter</kbd>{T.kSend}</span><span><kbd className="kb">Ctrl N</kbd>{T.kNew}</span><span><kbd className="kb">Ctrl V</kbd>{T.kFile}</span><span><kbd className="kb">/</kbd>{T.kSkill}</span><span><kbd className="kb">Esc</kbd>{T.kClose}</span></div>
              </div>
            )}
            <Past past={past} names={names} busy={busy} asked={!!asked} copied={copied} speed={speed} acts={acts} />
            {asked && <div className="msg user"><Mine text={asked} /></div>}
            {busy && (
              <div className={'msg ai' + (live ? ' live' : '')}>
                <span className="av busy"><Mark by={turnOf.current || who} name={names[turnOf.current || who] ?? ''} /></span>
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
          {slash !== null && skills && <div className="slash" role="listbox" aria-label={T.skills}>
            {offered.map((s, i) => <button key={s.name} type="button" role="option" aria-selected={i === at} className={i === at ? 'on' : ''} onPointerMove={() => setAt(i)} onClick={() => useSkill(s)}><b>{s.name}</b><span>{s.description}</span></button>)}
            {!offered.length && <p>{skills.length ? T.noMatch : T.noSkill}</p>}
          </div>}
          <form className={'composer' + (over ? ' over' : '') + (voice ? ' hearing' : '') + (talk ? ' talking' : '')} onSubmit={e => { e.preventDefault(); send(); }} onClick={() => !voice && input.current?.focus()}>
            {files.length > 0 && <div className="given" role="group" aria-label={T.attached}>{files.map(f => <span key={f} title={f}><Ic n="attach" sw={1.9} size={12} /><b>{fileName(f)}</b><button type="button" onClick={e => { e.stopPropagation(); setFiles(l => l.filter(x => x !== f)); }} title={T.unattach} aria-label={`${T.unattach}: ${fileName(f)}`}><Ic n="x" sw={2} size={10} /></button></span>)}</div>}
            {voice
              ? <Listening voice={voice} />
              : <textarea
                  ref={input}
                  rows={1}
                  value={draft}
                  placeholder={over ? T.dropHere : who === 'moon' ? T.ask : T.askWho(names[who] ?? who)}
                  spellCheck={false}
                  onFocus={() => invoke('moon_warm').catch(() => {})}
                  onChange={e => { setDraft(e.target.value); const t = e.target; t.style.height = 'auto'; t.style.height = Math.min(t.scrollHeight, 180) + 'px'; }}
                  onPaste={e => { if (!e.clipboardData.types.includes('text/plain')) { e.preventDefault(); invoke<string[]>('chat_paste').then(add, () => {}); } }}
                  onKeyDown={e => {
                    if (offered.length && !composing(e)) {
                      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); setAt(i => (i + (e.key === 'ArrowDown' ? 1 : -1) + offered.length) % offered.length); return; }
                      if ((e.key === 'Enter' && !e.shiftKey) || e.key === 'Tab') { e.preventDefault(); useSkill(offered[at] ?? offered[0]); return; }
                    }
                    if (e.key === 'Enter' && !e.shiftKey && !composing(e)) { e.preventDefault(); send(); } }}
                />}
            <div className="bar" onClick={e => e.stopPropagation()}>
              <button type="button" className="rb" onClick={() => invoke<string[]>('chat_pick').then(add, () => {})} title={T.attach} aria-label={T.attach}><Ic n="attach" sw={1.9} size={16} /></button>
              <Who T={T} agents={agents} who={who} pick={pick} disabled={busy} />
              <button type="button" className={'chip' + (talk ? ' on' : '')} onClick={toggleTalk} title={talk ? T.talkOff : T.talkOn} aria-pressed={talk}>
                <span className="eq" aria-hidden="true"><i /><i /><i /><i /></span>{T.talk}
              </button>
              <span className="grow" />
              <button type="button" className={'rb mic' + (voice ? ' rec' : '')} onClick={mic} disabled={busy && !voice} title={voice ? T.micSend : busy ? T.busyMic : T.mic}>
                <Ic n={voice?.state === 'listening' ? 'stop' : 'mic'} sw={1.9} size={16} />
              </button>
              {busy
                ? <button type="button" className="rb go stop" onClick={stop} title={T.stop}><Ic n="stop" sw={2} size={14} /></button>
                : <button type="submit" className="rb go" disabled={(!draft.trim() && !files.length) || !!voice} title={T.send}><Ic n="ask" sw={2.1} size={16} /></button>}
            </div>
          </form>
          <p className={'note' + (talk || who === 'chatgpt' ? ' on' : '')}>{who === 'chatgpt' ? <>{T.gptPlan} · <button type="button" onClick={() => { invoke('open_link', { target: 'https://chatgpt.com/settings/usage' }).catch(() => {}); }}>{T.gptUse}</button></> : talk ? T.talkNote : ' '}</p>
        </div>
      </main>
      <FirstTour id="chat" ready={!voice && !talk} />
    </div>
  );
}

titleBar('MoonAgent');
mount(<Chat />);
