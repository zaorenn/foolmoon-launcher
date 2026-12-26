// The notch's extra panels, next to the clock or the player when it opens: MoonAgent, the shelf
// (files dropped on the notch, ready to be dragged somewhere else) and the weather.

import { motion, AnimatePresence } from 'motion/react';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { api, clip as clips, focus as focusNoise, lang, on as onEvent, timers, type Clip, type Output, type Timer, type PhoneState } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { pref, type TabId, withFriends, withInbox, withLoads } from '../ui/look';
import { PalDrop, palAt, PalGive } from './friends';
import { T as PW } from '../i18n/notch/friends';
import type { Pal } from '../call/pals';
import { Found, useFound } from './found';
import { cue } from '../ui/sound';
import { WAIT_T, WaitLines, WaitMaker, type Making, type Shown as Waiting } from './waits';
import * as i18n from '../i18n/notch/panels';
import { parseReminder } from './reminder';
import { SendTo } from './inbox';
import { Remake } from './remake';
import { TEXT as REMAKE } from '../i18n/notch/remake';

const L = lang();
const T = i18n.T[L], R = REMAKE[L], PN = PW[L];
const LOCALE = L === 'tr' ? 'tr-TR' : 'en-US';

export type Panel = TabId;

/**
 * The open notch's tabs in the order the wheel goes through them: the user's order, with MoonAgent
 * always one of them, and the shelf, the weather and the system panel only while they are on.
 */
export function panelsOf(l: { tabs?: TabId[]; shelf: boolean; weather: boolean; sys: boolean; inbox?: boolean; friends?: boolean; loads?: boolean }, pals = false): Panel[] {
  const on = (p: TabId) => (p === 'shelf' ? l.shelf : p === 'weather' ? l.weather : p === 'sys' ? l.sys : p === 'inbox' ? l.inbox !== false : p === 'friends' ? pals && l.friends !== false : p === 'loads' ? l.loads !== false : true);
  const order = (l.tabs?.length ? l.tabs : ['now', 'agent', 'shelf', 'weather', 'sys'] as TabId[]).filter((p, i, a) => a.indexOf(p) === i && on(p));
  // a panel switched on somewhere else, not yet placed by the user, goes at the end
  for (const p of ['now', 'agent', 'shelf', 'weather', 'sys'] as TabId[]) if (on(p) && !order.includes(p) && (p === 'now' || p === 'agent' || !l.tabs?.length || p === 'sys')) order.push(p);
  return withLoads(withFriends(withInbox(order, on('inbox')), on('friends')), on('loads'));
}

/**
 * Where the open notch is among its panels: the one showing has its name, the others a small
 * icon. Not buttons: the wheel turns from one to the next, and files dragged in open the shelf.
 * A dot on Moon says MoonAgent is still at work while another panel is in front.
 */
export function Pager({ panel, list, music, count, fresh = 0, waves = 0, busy, keys, side, top, pick }: { panel: Panel; list: Panel[]; music: boolean; count: number; fresh?: number; waves?: number; busy?: boolean; keys?: boolean; side?: false | 'row' | 'grid' | 'col'; top?: boolean; pick?: (p: Panel) => void }) {
  const icon = { now: music ? 'note' : 'moon', agent: 'sparkle', inbox: 'chats', friends: 'people', loads: 'down', shelf: 'box', weather: 'sun', sys: 'chip', clip: 'clip', focus: 'timer' };
  const label = { now: T.now, agent: T.agent, inbox: T.inbox, friends: T.friends, loads: T.loads, shelf: T.shelf, weather: T.weather, sys: T.sys, clip: T.clip, focus: T.focus };
  const showAllLabels = side === 'grid' || side === 'col' || !!top;
  return (
    <div className={'pager' + (side ? ' side side-' + side : top ? ' top' : '')} title={T.wheel}>
      {keys && !side && !top && <span className="kb pk">←</span>}
      {list.map(id => (
        <button key={id} type="button" tabIndex={-1} className={'pg' + (panel === id ? ' on' : '')} title={label[id]} aria-label={label[id]} aria-pressed={panel === id} onClick={e => { e.stopPropagation(); pick?.(id); }}>
          {panel === id && <motion.i className="hi" layoutId="pg-hi" transition={{ type: 'spring', stiffness: 600, damping: 40 }} />}
          <Ic n={icon[id]} sw={2} />
          {showAllLabels ? <span>{label[id]}</span> : panel === id && <motion.span initial={{ opacity: 0, width: 0 }} animate={{ opacity: 1, width: 'auto' }} transition={{ duration: 0.18 }}>{label[id]}</motion.span>}
          {id === 'shelf' && count > 0 && <em>{count}</em>}
          {id === 'inbox' && fresh > 0 && <em className="new">{fresh}</em>}
          {id === 'friends' && waves > 0 && <em className="new">{waves}</em>}
          {id === 'agent' && busy && panel !== 'agent' && <i className="busy" />}
        </button>
      ))}
      {keys && !side && !top && <span className="kb pk">→</span>}
    </div>
  );
}

// ---- What a tab knew last ----

const kept = new Map<string, unknown>();
/** State a tab still has when it is opened again. It opens at its full size with what it knew and brings that up to date; empty at
 *  first, it opened small and changed its size a moment later. */
function useKept<V>(key: string, first: V) {
  const [v, set] = useState<V>(() => (kept.has(key) ? (kept.get(key) as V) : first));
  const keep = useRef((next: V | ((was: V) => V)) => set(was => { const n = typeof next === 'function' ? (next as (was: V) => V)(was) : next; kept.set(key, n); return n; }));
  return [v, keep.current] as const;
}
const FIRST: Record<string, () => Promise<unknown>> = {
  clips: () => clips.list().then(l => l.slice(0, 5)),
  stats: () => invoke('sys_stats'),
  quick: () => invoke('quick_controls_get'),
  outputs: () => invoke('outputs_list').then(v => v ?? []),
  audio: () => invoke('audio_sessions_list').then(v => (Array.isArray(v) ? v.slice(0, 4) : [])),
};
/** The notch has just opened: what its other tabs show is asked for once, before anybody turns to them. */
export function warmTabs(list: Panel[]) {
  const want = [...(list.includes('clip') ? ['clips'] : []), ...(list.includes('sys') ? ['stats', 'quick', 'outputs', 'audio'] : [])];
  for (const k of want) if (!kept.has(k)) FIRST[k]().then(v => { if (!kept.has(k) && v) kept.set(k, v); }, () => {});
}

// ---- Clipboard ----

/** The last things copied, a click away from being pasted where the cursor is. */
export function ClipPanel({ on }: { on: boolean }) {
  const [list, setList] = useKept<Clip[] | null>('clips', null);
  const [done, setDone] = useState('');
  useEffect(() => {
    if (!on) return;
    let live = true;
    clips.list().then(l => { if (live) setList(l.slice(0, 5)); }, () => live && setList([]));
    return () => { live = false; };
  }, [on]);
  const paste = (c: Clip) => { clips.paste(c.id).then(() => { setDone(c.id); setTimeout(() => setDone(''), 1200); }, () => {}); };
  const copy = (e: React.MouseEvent, c: Clip) => { e.stopPropagation(); clips.copy(c.id).then(() => { setDone(c.id); setTimeout(() => setDone(''), 1200); }, () => {}); };
  const what = (c: Clip) => (c.kind === 'image' ? T.clipImage(c.w, c.h) : c.kind === 'files' ? T.clipFiles(c.files.length) : c.text.replace(/\s+/g, ' ').trim());
  return (
    <motion.div className="clipp" key="clip" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }} onClick={e => e.stopPropagation()}>
      <div className="ncap"><span>{T.clip}</span><span>{T.clipHint}</span></div>
      {list === null ? null : list.length === 0 ? <p className="cempty">{T.clipNone}</p> : (
        <ol>
          {list.map((c, i) => (
            <li key={c.id}>
              <button className={'crow' + (done === c.id ? ' ok' : '')} onClick={() => paste(c)} title={T.clipPaste}>
                <i className="cn">{i + 1}</i>
                {c.kind === 'color' ? <i className="csw" style={{ background: c.text }} /> : null}
                <span className="ct">{what(c)}</span>
                <small>{done === c.id ? T.copied : c.app}</small>
                <span className="ib cc" role="button" tabIndex={-1} onClick={e => copy(e, c)} title={T.clipCopy}><Ic n="copy" sw={2} size={12} /></span>
              </button>
            </li>
          ))}
        </ol>
      )}
    </motion.div>
  );
}

// ---- Focus ----

const MINS = [5, 10, 15, 20, 25, 30, 40, 45, 50, 60, 75, 90];

/**
 * A focus session set by hand: drag along the ruler (or turn the wheel over it) and the minutes
 * follow the pointer; letting go starts it. Running ones are listed with what is left.
 */
/** Today as the family saw it (src-tauri/src/day.rs). */
export type DaySum = { date: string; focusMin: number; downloads: string[]; notes: number; busy: [string, number][] };

/** Ay Saati: today in one line under the ruler, while no session runs. Nothing when the day holds nothing yet. */
function Today({ d }: { d: DaySum | null }) {
  if (!d || (!d.focusMin && !d.downloads.length && !d.notes)) return null;
  const h = Math.floor(d.focusMin / 60), m = d.focusMin % 60;
  return (
    <div className="today" role="group" aria-label={T.today}>
      <span className="tcap">{T.today}</span>
      {d.focusMin > 0 && <span className="tstat" title={T.focusTime}><Ic n="timer" sw={2} size={12} /><b>{h ? `${h}:${String(m).padStart(2, '0')}` : m}</b><small>{h ? T.hours : T.minutes}</small></span>}
      {d.downloads.length > 0 && <span className="tstat" title={d.downloads.slice(0, 5).join('\n')}><Ic n="down" sw={2} size={12} /><b>{d.downloads.length}</b><small>{T.dls}</small></span>}
      {d.notes > 0 && <span className="tstat"><Ic n="pen" sw={2} size={12} /><b>{d.notes}</b><small>{T.notesN}</small></span>}
      {d.busy[0] && <span className="tstat busy" title={T.busiest}><Ic n="pulse" sw={2} size={12} /><small>{d.busy[0][0]}</small></span>}
    </div>
  );
}

/** Akıllı Odak's kinds, in the order shown. */
const KINDS = ['work', 'game', 'present'] as const;

function QuickReminder({ onAdded, onWait }: { onAdded: () => void; onWait: () => void }) {
  const [text, setText] = useState('');
  const [err, setErr] = useState('');
  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    const parsed = parseReminder(text);
    setErr('');
    // "Blender kapanınca haber ver": not a time, but something to wait for
    if (!parsed) { invoke('wait_make', { text }).then(() => { setText(''); cue('done'); }, ex => setErr(/\s/.test(text.trim()) ? String(ex) : T.remErr)); return; }
    timers.start(parsed.duration, parsed.label || T.focus).then(() => { setText(''); cue('done'); onAdded(); }, ex => setErr(String(ex)));
  };
  return (
    <form className="qrem" onSubmit={submit}>
      <input
        value={text}
        placeholder={T.remPh}
        onFocus={() => api.notchFocus()}
        onChange={e => { setText(e.target.value); if (err) setErr(''); }}
      />
      <button type="submit" className="sbtn">{T.remAdd}</button>
      <button type="button" className="ib wt-plus" onClick={onWait} title={WAIT_T.make} aria-label={WAIT_T.make}><Ic n="wait" sw={2} size={13} /></button>
      {err && <small className="qrem-err" role="alert">{err}</small>}
    </form>
  );
}

/** Whether the PC is kept awake (src-tauri/src/awake.rs), and the switch of it. */
export function useAwake(): [Awake, (on: boolean) => void] {
  const [a, setA] = useKept<Awake>('awake', { on: false, until: 0 });
  useEffect(() => {
    const got = (s: Awake | null) => setA(s ?? { on: false, until: 0 });
    invoke<Awake | null>('awake_state').then(got, () => {});
    const un = onEvent<Awake>('awake', got);
    return () => { un.then(f => f()); };
  }, []);
  return [a, v => { invoke<Awake>('awake_set', { minutes: v ? 0 : null }).then(setA, () => {}); }];
}
export type Awake = { on: boolean; until: number };

type QuickState = { volume: number; muted: boolean; darkMode: boolean };

function QuickControls() {
  const [q, setQ] = useKept<QuickState | null>('quick', null);
  const [awake, setAwake] = useAwake();
  useEffect(() => {
    invoke<QuickState>('quick_controls_get').then(setQ, () => {});
  }, []);
  const setVol = (percent: number) => {
    setQ(cur => (cur ? { ...cur, volume: percent, muted: false } : cur));
    invoke<QuickState>('quick_volume_set', { percent }).then(setQ, () => {});
  };
  const toggleMute = () => invoke<QuickState>('quick_mute_toggle').then(setQ, () => {});
  const toggleDark = () => invoke<QuickState>('quick_dark_toggle').then(setQ, () => {});
  const openUri = (kind: string) => invoke('quick_open_uri', { kind }).catch(() => {});
  return (
    <div className="qctrl">
      <div className="qctrl-h"><span>{T.quickTitle}</span></div>
      {q && (
        <div className="qvol">
          <button type="button" className="amute" aria-label={q.muted ? T.unmuteApp : T.muteApp} onClick={toggleMute}>
            <Ic n={q.muted ? 'mute' : 'vol'} sw={2} size={13} />
          </button>
          <span className="aname">{T.qVol}</span>
          <input type="range" min={0} max={100} value={q.muted ? 0 : q.volume} style={{ '--v': (q.muted ? 0 : q.volume) / 100 } as React.CSSProperties} aria-label={T.qVol} onChange={e => setVol(+e.target.value)} />
          <small>{q.muted ? '0%' : q.volume + '%'}</small>
        </div>
      )}
      <div className="qtiles">
        <button type="button" className={'qtile' + (q?.darkMode ? ' on' : '')} aria-pressed={!!q?.darkMode} onClick={toggleDark}>
          <Ic n={q?.darkMode ? 'moon' : 'sun'} sw={2} size={12} /><span>{q?.darkMode ? T.qDark : T.qLight}</span>
        </button>
        <button type="button" className="qtile" onClick={() => openUri('wifi')}>
          <Ic n="globe" sw={2} size={12} /><span>{T.qWifi}</span>
        </button>
        <button type="button" className="qtile" onClick={() => openUri('bluetooth')}>
          <Ic n="link" sw={2} size={12} /><span>{T.qBt}</span>
        </button>
        <button type="button" className="qtile" onClick={() => openUri('nightlight')}>
          <Ic n="drop" sw={2} size={12} /><span>{T.qNight}</span>
        </button>
        <button type="button" className="qtile" onClick={() => openUri('lock')}>
          <Ic n="lock" sw={2} size={12} /><span>{T.qLock}</span>
        </button>
        <button type="button" className={'qtile' + (awake.on ? ' on' : '')} aria-pressed={awake.on} title={T.qAwakeTip} onClick={() => setAwake(!awake.on)}>
          <Ic n="cup" sw={2} size={12} /><span>{T.qAwake}</span>
        </button>
      </div>
    </div>
  );
}

export function FocusPanel({ list, now, day = null, kind = 'work', setKind = () => {}, waits = [], making = '', make = () => {} }: { list: Timer[]; now: number; day?: DaySum | null; kind?: string; setKind?: (k: string) => void; waits?: Waiting[]; making?: Making; make?: (m: Making) => void }) {
  const [i, setI] = useState(() => Math.max(0, MINS.indexOf(+(pref.get('focusMin', '25')))));
  const [drag, setDrag] = useState(false);
  const [noise, setNoise] = useState(() => pref.get('focusNoise', '') === '1');
  const rule = useRef<HTMLDivElement>(null);
  // held in a ref too: a quick press and release can come before the next render
  const held = useRef(false);
  const last = useRef(i);
  /** Ends a drag: its window listeners go, whatever ended it. */
  const end = useRef<() => void>(() => {});
  useEffect(() => () => end.current(), []);
  // the mark under the pointer; with the ruler gone (the tab changed mid-drag) the last one
  const at = (x: number) => {
    const el = rule.current;
    if (!el) return last.current;
    const r = el.getBoundingClientRect();
    return (last.current = Math.round(Math.min(1, Math.max(0, (x - r.left) / Math.max(1, r.width))) * (MINS.length - 1)));
  };
  const mine = list.filter(t => !t.alarm);
  const focusRun = mine.find(t => t.label === 'Odak' || t.label === 'Focus');
  const start = (k: number) => {
    pref.set('focusMin', String(MINS[k]));
    const go = () => timers.start(MINS[k] + 'm', T.focus).then(t => { if (noise) focusNoise.noise(true, t.id).catch(() => {}); cue('done'); }, () => {});
    if (focusRun) timers.cancel(focusRun.id).catch(() => {}).finally(go);
    else go();
  };
  if (making) return <div className="focus" onClick={e => e.stopPropagation()}><WaitMaker back={() => make('')} first={making === 'any' ? undefined : making} /></div>;
  return (
    <motion.div className="focus" key="focus" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }} onClick={e => e.stopPropagation()}>
      <div className="ncap"><span>{T.focus}</span><span>{drag ? T.focusLet : T.focusDrag}</span></div>
      <div className="fkinds" role="radiogroup" aria-label={T.focusKind}>
        {KINDS.map(k => (
          <button key={k} role="radio" aria-checked={kind === k} className={'fkind' + (kind === k ? ' on' : '')} title={T.kindTip[k]} onClick={() => setKind(k)}>{T.kinds[k]}</button>
        ))}
      </div>
      <div className="fbig"><b>{MINS[i]}</b><span>{T.minutes}</span>
        {focusRun ? (
          <button className="fstart" onClick={() => { timers.extend(focusRun.id, 300).then(() => cue('done'), () => {}); }}>{T.addFive}</button>
        ) : (
          <button className="fstart" onClick={() => start(i)}>{T.startFocus}</button>
        )}
        <button className={'fnoise' + (noise ? ' on' : '')} aria-pressed={noise} onClick={() => { setNoise(!noise); pref.set('focusNoise', noise ? '' : '1'); }}>{T.noise}</button>
      </div>
      <div className={'ruler' + (drag ? ' drag' : '')} ref={rule}
        onPointerDown={e => {
          if (e.button !== 0) return;
          end.current();
          held.current = true; setDrag(true); setI(at(e.clientX));
          // Followed on the window, so a release off the ruler ends it. The pointer leaving the notch (where its clicks fall
          // through to the desktop and no release ever comes back) or the window losing focus calls it off: no session starts.
          const move = (m: PointerEvent) => { if (held.current) setI(at(m.clientX)); };
          const off = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); document.removeEventListener('pointerleave', cancel); removeEventListener('blur', cancel); end.current = () => {}; };
          const cancel = () => { off(); if (held.current) { held.current = false; setDrag(false); } };
          const up = (u: PointerEvent) => { off(); if (!held.current) return; held.current = false; setDrag(false); start(at(u.clientX)); };
          end.current = cancel;
          addEventListener('pointermove', move); addEventListener('pointerup', up);
          document.addEventListener('pointerleave', cancel); addEventListener('blur', cancel);
        }}
        onWheel={e => { e.stopPropagation(); setI(k => Math.min(MINS.length - 1, Math.max(0, k + Math.sign(e.deltaY)))); }}>
        {MINS.map((m, k) => <i key={m} className={k === i ? 'on' : k < i ? 'in' : ''}><em>{m}</em></i>)}
        <motion.span className="knob" animate={{ left: `${(i / (MINS.length - 1)) * 100}%` }} transition={{ type: 'spring', stiffness: 700, damping: 38 }} />
      </div>
      <QuickReminder onAdded={() => {}} onWait={() => make('any')} />
      <WaitLines l={waits} />
      {mine.length > 0 && (
        <ul className="fruns">
          {mine.slice(0, 2).map(t => {
            const left = Math.max(0, t.ends - now), p = t.secs > 0 ? 1 - left / (t.secs * 1000) : 0;
            return <li key={t.id}><span className="fl">{t.label || T.focus}</span><span className="fbar"><i style={{ transform: `scaleX(${p})` }} /></span><b>{Math.floor(left / 60000)}:{String(Math.floor(left / 1000) % 60).padStart(2, '0')}</b><button className="ib" onClick={() => timers.cancel(t.id).catch(() => {})} title={T.stopTimer}><Ic n="x" sw={2} size={12} /></button></li>;
          })}
        </ul>
      )}
      {mine.length === 0 && waits.length < 2 && <Today d={day} />}
    </motion.div>
  );
}

// ---- System ----

export type Stats = { cpu: number; ram_used_mb: number; ram_total_mb: number; gpu: number | null; vram_used_mb: number | null; vram_total_mb: number; gpu_name: string; model: string | null };

/** The PC's readings, every second and a half while the panel shows (and not otherwise). */
export function useStats(on: boolean) {
  const [s, setS] = useKept<Stats | null>('stats', null);
  useEffect(() => {
    if (!on) return;
    let live = true, id = 0;
    const tick = () => invoke<Stats>('sys_stats').then(v => { if (live) { setS(v); id = window.setTimeout(tick, 1500); } }, () => { if (live) id = window.setTimeout(tick, 4000); });
    tick();
    return () => { live = false; clearTimeout(id); };
  }, [on]);
  return s;
}

const gb = (mb: number) => (mb / 1024).toLocaleString(LOCALE, { maximumFractionDigits: 1, minimumFractionDigits: 1 });
function Meter({ label, value, sub }: { label: string; value: number | null; sub: string }) {
  const v = value === null ? 0 : Math.max(0, Math.min(100, value));
  return (
    <div className={'meter' + (v > 85 ? ' hot' : '')}>
      <div className="gtop"><span>{label}</span><b>{value === null ? '—' : Math.round(v) + '%'}</b></div>
      <div className="gbar"><i style={{ transform: `scaleX(${v / 100})` }} /></div>
      <small>{sub}</small>
    </div>
  );
}

/** Tek tıkla temizlik (src-tauri/src/clean.rs): what can go, scanned when the tab opens. */
type CleanPart = { bytes: number; count: number };
type CleanScan = { temp: CleanPart; leftovers: CleanPart; bin: CleanPart };
const CLEAN_KEYS = ['temp', 'leftovers', 'bin'] as const;
const size = (b: number) => b >= 1 << 30 ? (b / (1 << 30)).toLocaleString(LOCALE, { maximumFractionDigits: 1 }) + ' GB' : b >= 1 << 20 ? Math.round(b / (1 << 20)) + ' MB' : Math.max(0, Math.round(b / 1024)) + ' KB';

/** One card: the waste the family can free, a busy program beside it, and one press for all that is chosen. */
export function CleanCard({ hog = null }: { hog?: { pid: number; name: string; cpu: number; mem?: number } | null }) {
  const [scan, setScan] = useKept<CleanScan | null>('scan', null);
  const [off, setOff] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [freed, setFreed] = useState<number | null>(null);
  const [sure, setSure] = useState(false);
  useEffect(() => { if (!sure) return; const t = setTimeout(() => setSure(false), 6000); return () => clearTimeout(t); }, [sure]);
  const look = () => invoke<CleanScan>('clean_scan').then(setScan, () => {});
  useEffect(() => { look(); }, []);
  if (!scan) return null;
  const parts = CLEAN_KEYS.filter(k => scan[k].count > 0);
  const chosen = parts.filter(k => !off.includes(k));
  const total = chosen.reduce((n, k) => n + scan[k].bytes, 0);
  if (!parts.length && !hog && freed === null) return null;
  // what is deleted does not come back: asked once more
  const run = () => {
    if (!sure) { setSure(true); return; }
    setSure(false); setBusy(true);
    invoke<number>('clean_run', { what: chosen }).then(n => { setFreed(n); cue('done'); look(); }, () => {}).finally(() => setBusy(false));
  };
  return (
    <div className="clean">
      <div className="cltop"><Ic n="trash" sw={2} size={13} /><span>{sure ? T.cleanAsk : freed !== null && !parts.length ? T.cleanFreed(size(freed)) : T.cleanCan(size(total))}</span><span className="sp" />
        {parts.length > 0 && <button className="sbtn" onClick={run} disabled={busy || !chosen.length}>{busy ? T.cleaning : sure ? T.cleanSure : T.clean}</button>}
      </div>
      {parts.length > 0 && (
        <div className="clparts">
          {parts.map(k => (
            <button key={k} className={'clpart' + (off.includes(k) ? '' : ' on')} aria-pressed={!off.includes(k)} title={T.cleanTip[k]} onClick={() => setOff(o => o.includes(k) ? o.filter(x => x !== k) : [...o, k])}>{T.cleanPart[k]} <b>{size(scan[k].bytes)}</b></button>
          ))}
        </div>
      )}
      {hog && (
        <div className="clhog"><span>{(hog.mem ? T.cleanMem : T.cleanHog)(hog.name.replace(/\.exe$/i, ''), hog.mem ?? hog.cpu)}</span><span className="sp" />
          <button className="sbtn" onClick={() => invoke('hog_close', { pid: hog.pid, name: hog.name, force: false }).catch(() => {})}>{T.cleanClose}</button>
        </div>
      )}
    </div>
  );
}

/** "Why is it slow?" (src-tauri/src/slow.rs): looked at for a second when asked, and what is in the way, with a way to close it. */
type Why = { kind: string; text: string; close: string };
export function SlowCard() {
  const [found, setFound] = useState<{ why: Why[]; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState<Record<string, string>>({});
  const box = useRef<HTMLDivElement>(null);
  // what it says may be below the edge of the tab
  useEffect(() => { if (found) box.current?.scrollIntoView({ block: 'nearest', behavior: 'smooth' }); }, [found]);
  const look = () => { setBusy(true); setSaid({}); invoke<{ why: Why[]; text: string }>('slow_why').then(setFound, () => {}).finally(() => setBusy(false)); };
  const close = (file: string) => { setSaid(s => ({ ...s, [file]: '…' })); invoke<string>('slow_close', { file }).then(t => setSaid(s => ({ ...s, [file]: t })), e => setSaid(s => ({ ...s, [file]: String(e) }))); };
  return (
    <div className="slow" ref={box}>
      <div className="cltop"><Ic n="pulse" sw={2} size={13} /><span>{T.slowAsk}</span><span className="sp" /><button className="sbtn" onClick={look} disabled={busy}>{busy ? T.slowLooks : found ? T.slowAgain : T.slowLook}</button></div>
      {found && (found.why.length ? found.why.map(w => (
        <div className="clhog" key={w.kind}><p>{(w.close && said[w.close]) || w.text}</p>{w.close && !said[w.close] && <button className="sbtn" onClick={() => close(w.close)}>{T.cleanClose}</button>}</div>
      )) : <p>{found.text}</p>)}
    </div>
  );
}

type AudioApp = { pid: number; name: string; volume: number; muted: boolean; active: boolean };

function AudioMixer() {
  const [apps, setApps] = useKept<AudioApp[]>('audio', []);
  useEffect(() => {
    let live = true, id = 0;
    const poll = () => invoke<AudioApp[]>('audio_sessions_list').then(list => {
      if (!live) return;
      setApps(Array.isArray(list) ? list.slice(0, 4) : []);
      id = window.setTimeout(poll, 2500);
    }, () => { if (live) id = window.setTimeout(poll, 5000); });
    poll();
    return () => { live = false; clearTimeout(id); };
  }, []);
  if (!apps.length) return null;
  const set = (pid: number, volume: number, muted: boolean) => {
    setApps(cur => cur.map(a => (a.pid === pid ? { ...a, volume, muted } : a)));
    invoke('audio_session_set', { pid, volume, muted }).catch(() => {});
  };
  return (
    <div className="amix">
      <div className="amix-h"><Ic n="vol" sw={2} size={12} /><span>{T.mixer}</span></div>
      {apps.map(a => (
        <div className={'arow' + (a.muted ? ' muted' : '')} key={a.pid}>
          <button type="button" className="amute" title={a.muted ? T.unmuteApp : T.muteApp} aria-label={a.muted ? T.unmuteApp : T.muteApp} onClick={() => set(a.pid, a.volume, !a.muted)}>
            <Ic n={a.muted ? 'mute' : 'vol'} sw={2} size={12} />
          </button>
          <span className="aname">{a.name}</span>
          <input type="range" min={0} max={100} value={a.muted ? 0 : a.volume} style={{ '--v': (a.muted ? 0 : a.volume) / 100 } as React.CSSProperties} aria-label={a.name} onChange={e => set(a.pid, +e.target.value, false)} />
          <small>{a.muted ? '0%' : a.volume + '%'}</small>
        </div>
      ))}
    </div>
  );
}

/** Where the sound comes out: one line that names it, and unfolds to move it somewhere else. Nothing with only one place. */
function Outputs() {
  const [l, setL] = useKept<Output[]>('outputs', []);
  const [open, setOpen] = useState(false);
  const [bad, setBad] = useState(false);
  const load = () => invoke<Output[] | null>('outputs_list').then(v => setL(v ?? []), () => {});
  useEffect(() => { load(); }, []);
  if (l.length < 2) return null;
  const icon = (o: Output) => (o.kind === 'headphones' ? 'ear' : o.kind === 'screen' ? 'screen' : 'vol');
  const now = l.find(o => o.on) ?? l[0];
  const go = (o: Output) => { setBad(false); setOpen(false); setL(c => c.map(x => ({ ...x, on: x.id === o.id }))); invoke<Output[]>('output_choose', { id: o.id }).then(setL, () => { setBad(true); load(); }); };
  return (
    <div className="outs">
      <button type="button" className="qout now" aria-expanded={open} title={T.outs} onClick={() => { if (!open) load(); setOpen(v => !v); }}>
        <Ic n={icon(now)} sw={2} size={12} /><small>{bad ? T.outBad : T.outs}</small><span>{now.name}</span><Ic n={open ? 'up' : 'chevd'} sw={2} size={11} />
      </button>
      {open && (
        <div className="olist" role="radiogroup" aria-label={T.outs}>
          {l.slice(0, 6).map(o => (
            <button type="button" role="radio" aria-checked={o.on} className={'qout' + (o.on ? ' on' : '')} key={o.id} title={o.name} onClick={() => go(o)}>
              <Ic n={icon(o)} sw={2} size={12} /><span>{o.name}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

export function SysPanel({ s, hog = null }: { s: Stats | null; hog?: { pid: number; name: string; cpu: number; mem?: number } | null }) {
  const [busy, setBusy] = useState(false);
  const unload = () => { setBusy(true); invoke('model_unload').finally(() => setBusy(false)); };
  const vramPct = s && s.vram_used_mb !== null && s.vram_total_mb ? (s.vram_used_mb / s.vram_total_mb) * 100 : null;
  return (
    <motion.div className="sys" key="sys" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }} onClick={e => e.stopPropagation()}>
      <div className="meters">
        <Meter label={T.cpu} value={s ? s.cpu : null} sub="" />
        <Meter label={T.ram} value={s && s.ram_total_mb ? (s.ram_used_mb / s.ram_total_mb) * 100 : null} sub={s ? `${gb(s.ram_used_mb)} / ${gb(s.ram_total_mb)} GB` : ''} />
        <Meter label={T.gpu} value={s ? s.gpu : null} sub={s?.gpu_name.replace(/^(NVIDIA|AMD|Intel\(R\))\s+/i, '').replace(/GeForce\s+/i, '') ?? ''} />
        <Meter label={T.vram} value={vramPct} sub={s && s.vram_used_mb !== null ? `${gb(s.vram_used_mb)} / ${gb(s.vram_total_mb)} GB` : ''} />
      </div>
      <div className="smodel">
        <Ic n="chip" sw={2} size={13} />
        <span>{s?.model ?? T.noModel}</span>
        <span className="sp" />
        {s?.model && <button className="sbtn" onClick={unload} disabled={busy}>{busy ? T.unloading : T.unload}</button>}
      </div>
      <QuickControls />
      <Outputs />
      <AudioMixer />
      <SlowCard />
      <CleanCard hog={hog} />
    </motion.div>
  );
}

// ---- Shelf ----

/** One thing on the family's shelf (src-tauri/src/shelf.rs): a file, or text or a link another app put there. */
export type ShelfItem = { kind: 'file' | 'text' | 'link'; path: string; name: string; dir: boolean; size: number; exists: boolean; added: number; from: string; thumb: string | null };
/** Text and links: copied with a click (the clipboard history keeps them too). */
const copyText = (s: string) => navigator.clipboard.writeText(s).catch(() => {});

/**
 * The shelf's items, and files being dragged over the notch right now (how many, or null). A thing
 * picked up anywhere else on the screen opens it too (`reach`): 0, as what it is is only told once it is here.
 */
export function useShelf(on: boolean, reach: boolean, dropped: () => void, toPal?: (pal: string, paths: string[], words?: string[]) => void) {
  const [aim, setAim] = useState('');
  const palRef = useRef(toPal);
  palRef.current = toPal;
  const [items, setItems] = useState<ShelfItem[]>([]);
  const [over, setOver] = useState<number | null>(null);
  const [carried, setCarried] = useState(false);
  const onRef = useRef(on);
  onRef.current = on;
  const droppedRef = useRef(dropped);
  droppedRef.current = dropped;
  useEffect(() => {
    invoke<ShelfItem[]>('shelf_list').then(setItems, () => {});
    // something put on the shelf elsewhere (a part of the screen from Lens)
    const off = onEvent('shelf-changed', () => invoke<ShelfItem[]>('shelf_list').then(setItems, () => {}));
    type Drag = { type: 'enter' | 'over' | 'leave' | 'drop'; paths: string[]; words?: string; position: { x: number; y: number } };
    // from the notch's own receiver (src-tauri/src/drops.rs), and from the browser part's where that one could not be put
    const own = onEvent<Drag>('notch-drop', p => heard(p)), un = getCurrentWebview().onDragDropEvent(e => heard(e.payload as Drag));
    const heard = (p: Drag) => {
      if (!onRef.current) return;
      // the friend's moon it is over, if it is over one
      const pal = p.type === 'over' || p.type === 'drop' ? palAt(p.position.x / devicePixelRatio, p.position.y / devicePixelRatio) : '';
      setAim(p.type === 'over' ? pal : '');
      if (p.type === 'drop' && pal && (p.paths.length || p.words) && palRef.current) { setOver(null); palRef.current(pal, p.paths, p.words ? [p.words] : []); return; }
      if (p.type === 'enter') setOver(p.paths.length || 1);
      else if (p.type === 'leave') setOver(null);
      else if (p.type === 'drop') {
        setOver(null);
        if (p.paths.length || p.words) (p.paths.length ? invoke<ShelfItem[]>('shelf_add', { paths: p.paths }) : invoke<ShelfItem[]>('shelf_note', { text: p.words })).then(v => { cue('drop'); setItems(v); }, () => {});
        droppedRef.current();
      }
    };
    // let go on the notch the drop is heard a moment after the button: it stays open until then
    let later = 0;
    const far = onEvent<boolean>('notch-carry', c => { clearTimeout(later); if (c) setCarried(true); else later = window.setTimeout(() => setCarried(false), 260); });
    return () => { clearTimeout(later); un.then(f => f()); own.then(f => f()); off.then(f => f()); far.then(f => f()); };
  }, []);
  return {
    items,
    over: over ?? (on && reach && carried ? 0 : null),
    aim,
    remove: (paths: string[]) => invoke<ShelfItem[]>('shelf_remove', { paths }).then(setItems, () => {}),
    clear: () => invoke<ShelfItem[]>('shelf_clear').then(setItems, () => {}),
    refresh: () => invoke<ShelfItem[]>('shelf_list').then(setItems, () => {}),
  };
}

/** Files that can be made into something else (src-tauri/src/remake/mod.rs). */
const MADE = /\.(png|jpe?g|jfif|webp|bmp|gif|ico|tiff?|hei[cf]|avif|mp4|mov|m4v|mkv|webm|avi|wmv|3gp|m?ts|mp3|m4a|aac|wav|flac|wma|ogg|opus|pdf)$/i;
const ext = (name: string) => { const i = name.lastIndexOf('.'); return i > 0 ? name.slice(i + 1).toUpperCase().slice(0, 4) : ''; };

/** Text or a link on the shelf: a click copies it; a link also opens with the other button. */
function Note({ it, remove, picked, choose }: { it: ShelfItem; remove: () => void; picked?: boolean; /** While one chooses what to send, a click is that. */ choose?: () => void }) {
  const [done, setDone] = useState(false);
  const copy = () => { copyText(it.path); setDone(true); setTimeout(() => setDone(false), 1200); };
  return (
    <motion.div
      layout
      className={'tile note ' + it.kind + (picked ? ' picked' : '') + (choose ? ' choose' : '')}
      role={choose ? 'button' : undefined}
      aria-pressed={choose ? !!picked : undefined}
      title={it.path.length > 400 ? it.path.slice(0, 400) + '…' : it.path}
      tabIndex={0}
      onKeyDown={e => { if (e.key === 'Enter') (choose ?? copy)(); else if (e.key === 'Delete') remove(); }}
      initial={{ opacity: 0, scale: 0.8, y: -18 }}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      exit={{ opacity: 0, scale: 0.7, y: -8 }}
      transition={{ type: 'spring', stiffness: 520, damping: 34 }}
      onClick={choose ?? copy}
    >
      <span className="thumb"><Ic n={done ? 'check' : it.kind === 'link' ? 'link' : 'type'} sw={1.8} /></span>
      <span className="tname">{done ? T.copied : it.name}</span>
      <span className="tact">
        {it.kind === 'link' && <button className="tb" title={T.openLink} onClick={e => { e.stopPropagation(); api.open(it.path); }}><Ic n="ext" sw={2} /></button>}
        <button className="tb" title={T.remove} onClick={e => { e.stopPropagation(); remove(); }}><Ic n="x" sw={2.2} /></button>
      </span>
    </motion.div>
  );
}

function Tile({ it, remove, picked, pick, choose }: { it: ShelfItem; remove: () => void; picked?: boolean; choose?: () => void; /** To be made into something else on its own. */ pick?: () => void }) {
  // A press that moves a few pixels becomes a drag into another app; a press that doesn't, opens it.
  const start = useRef<{ x: number; y: number; dragged: boolean } | null>(null);
  return (
    <motion.div
      layout
      className={'tile' + (it.exists ? '' : ' gone') + (picked ? ' picked' : '') + (choose ? ' choose' : '')}
      role={choose ? 'button' : undefined}
      aria-pressed={choose ? !!picked : undefined}
      title={it.exists ? it.path : `${it.path}\n${T.missing}`}
      tabIndex={0}
      onKeyDown={e => { if (e.key === 'Enter' && it.exists) { if (choose) choose(); else api.open(it.path); } else if (e.key === 'Delete') remove(); }}
      // dropped files fall into the shelf; a removed one lifts away
      initial={{ opacity: 0, scale: 0.8, y: -18 }}
      animate={{ opacity: 1, scale: 1, y: 0 }}
      exit={{ opacity: 0, scale: 0.7, y: -8 }}
      transition={{ type: 'spring', stiffness: 520, damping: 34 }}
      onPointerDown={e => { if (e.button === 0) start.current = { x: e.clientX, y: e.clientY, dragged: false }; }}
      onPointerMove={e => {
        const s = start.current;
        if (!s || s.dragged || !(e.buttons & 1) || !it.exists) return;
        if (Math.hypot(e.clientX - s.x, e.clientY - s.y) > 5) { s.dragged = true; invoke('shelf_drag', { paths: [it.path] }).catch(() => {}); }
      }}
      onPointerUp={() => { const s = start.current; start.current = null; if (s && !s.dragged && it.exists) { if (choose) choose(); else api.open(it.path); } }}
      onPointerLeave={() => { if (start.current && !start.current.dragged) start.current = null; }}
    >
      <span className="thumb">
        {it.thumb ? <img src={it.thumb} alt="" draggable={false} /> : <Ic n={it.dir ? 'folder' : 'doc'} sw={1.8} />}
        {!it.dir && it.thumb && ext(it.name) && <i className="ext">{ext(it.name)}</i>}
      </span>
      <span className="tname">{it.name}</span>
      <span className="tact">
        {it.exists && pick && <button className="tb" title={R.only} aria-pressed={!!picked} onPointerDown={e => e.stopPropagation()} onClick={e => { e.stopPropagation(); pick(); }}><Ic n="refresh" sw={2} /></button>}
        {it.exists && <button className="tb" title={T.reveal} onPointerDown={e => e.stopPropagation()} onClick={e => { e.stopPropagation(); api.reveal(it.path); }}><Ic n="folder" sw={2} /></button>}
        <button className="tb" title={T.remove} onPointerDown={e => e.stopPropagation()} onClick={e => { e.stopPropagation(); remove(); }}><Ic n="x" sw={2.2} /></button>
      </span>
    </motion.div>
  );
}

export function Shelf({ items, over, aim, remove, clear, pet, onAskFiles, phone, pals = [], give }: ReturnType<typeof useShelf> & { pals?: Pal[]; give?: (pal: string, paths: string[], words: string[]) => void; pet?: ReactNode; onAskFiles?: (paths: string[]) => void; phone?: PhoneState }) {
  const [copied, setCopied] = useState(false);
  const [own, setOwn] = useState('');
  const row = useRef<HTMLDivElement>(null);
  const liveFiles = items.filter(i => i.kind === 'file' && i.exists).map(i => i.path);
  const one = items.find(i => i.path === own && i.exists);
  const card = useFound(items, over === null);
  // to a friend: what goes is chosen first (the newest already is), then the moon it goes to. A folder cannot go.
  const goes = items.filter(i => i.kind !== 'file' || (i.exists && !i.dir));
  const [sel, setSel] = useState<string[] | null>(null);
  const mark = sel && goes.length ? goes.filter(i => sel.includes(i.path)) : null;
  const choose = (it: ShelfItem) => (mark && goes.includes(it) ? () => setSel(s => (s?.includes(it.path) ? s.filter(p => p !== it.path) : [...(s ?? []), it.path])) : undefined);
  const copyAll = () => {
    invoke('shelf_copy', { paths: liveFiles }).then(() => { setCopied(true); setTimeout(() => setCopied(false), 1400); }, () => {});
  };
  return (
    <motion.div className={'shelf' + (over !== null ? ' over' : mark ? ' giving' : '')} key="shelf" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }} onClick={e => e.stopPropagation()}>
      <div className="shead">
        {pet ?? <Ic n="box" sw={2} size={14} />}
        <b>{T.shelf}</b>
        {items.length > 0 && <small>{items.length}</small>}
        <span className="sp" />
        {items.length > 0 && (
          <>
            {give && pals.length > 0 && goes.length > 0 && <button className={'ib' + (mark ? ' on' : '')} aria-pressed={!!mark} onClick={() => setSel(mark ? null : [goes[0].path])} title={PN.give} aria-label={PN.give}><Ic n="people" sw={2} /></button>}
            {phone && <SendTo paths={liveFiles} phone={phone} />}
            {onAskFiles && liveFiles.length > 0 && (
              <button className="sbtn" onClick={() => onAskFiles(liveFiles)} title={T.askMoon}>{T.askMoon}</button>
            )}
            <button className="ib" onClick={copyAll} title={T.copyAll}><Ic n={copied ? 'check' : 'copy'} sw={2} /></button>
            <button className="ib" onClick={clear} title={T.clear}><Ic n="trash" sw={2} /></button>
          </>
        )}
      </div>
      {over !== null && <PalDrop pals={pals} aim={aim} />}
      {items.length === 0 || over !== null ? (
        <div className={'szone' + (aim ? ' dim' : '')}>
          <Ic n={over !== null ? 'down' : 'box'} sw={1.8} size={20} />
          <b>{over ? T.release(over) : T.drop}</b>
          {over === null && <small>{T.dropHint}</small>}
        </div>
      ) : (
        <div className="srow" ref={row} onWheel={e => { if (row.current && e.deltaY) { row.current.scrollLeft += e.deltaY; e.stopPropagation(); } }}>
          <AnimatePresence initial={false}>
            {items.map(it => it.kind === 'file' ? <Tile key={it.path} it={it} remove={() => remove([it.path])} choose={choose(it)} picked={mark ? mark.includes(it) : one === it} pick={!mark && liveFiles.length > 1 && MADE.test(it.name) ? () => setOwn(one === it ? '' : it.path) : undefined} /> : <Note key={it.kind + it.added} it={it} choose={choose(it)} picked={mark?.includes(it)} remove={() => remove([it.path])} />)}
          </AnimatePresence>
        </div>
      )}
      {over === null && mark && give && <PalGive pals={pals} ready={mark.length > 0} give={pal => { give(pal, mark.filter(i => i.kind === 'file').map(i => i.path), mark.filter(i => i.kind !== 'file').map(i => i.path)); setSel(null); }} />}
      {over === null && !mark && card && <Found c={card} />}
      {over === null && !mark && liveFiles.length > 0 && <Remake paths={one ? [one.path] : liveFiles} name={one?.name} all={one ? () => setOwn('') : undefined} />}
    </motion.div>
  );
}

// ---- Weather ----

export type Day = { date: string; code: number; text: string; max: number | null; min: number | null; rain: number | null };
export type Forecast = { place: string; temp: number | null; feels: number | null; humidity: number | null; wind: number | null; code: number; text: string; day: boolean; days: Day[] };

/** The city to show: the one the user typed, or a guess from the PC's time zone ("Europe/Istanbul"). */
export function weatherPlace() {
  const saved = pref.get('weather.place', '');
  if (saved) return saved;
  const tz = Intl.DateTimeFormat().resolvedOptions().timeZone || '';
  const city = tz.includes('/') && !tz.startsWith('Etc/') ? tz.split('/').pop()!.replace(/_/g, ' ') : '';
  return city;
}

export function useWeather(active: boolean) {
  const [place, setPlace] = useState(weatherPlace);
  const [data, setData] = useState<Forecast | null>(null);
  const [err, setErr] = useState('');
  const [busy, setBusy] = useState(false);
  // only the latest ask counts: the answer for a place just changed from came after the new one's
  // and put the old city back
  const seq = useRef(0);
  const load = (p: string) => {
    if (!p) return;
    const n = ++seq.current;
    setBusy(true);
    setErr('');
    invoke<Forecast>('weather_now', { place: p }).then(d => { if (n === seq.current) { setData(d); setBusy(false); } }, e => { if (n === seq.current) { setErr(String(e)); setBusy(false); } });
  };
  // Fetched when the panel is shown (the server keeps it ten minutes), and again every ten
  // minutes while it stays open.
  useEffect(() => {
    if (!active || !place) return;
    load(place);
    const t = setInterval(() => load(place), 10 * 60_000);
    return () => clearInterval(t);
  }, [active, place]);
  // A new place drops the old one's weather: a city that cannot be found said nothing and went on
  // showing the one before it. A refresh that fails keeps what it has.
  return { place, data, err, busy, retry: () => load(place), setPlace: (p: string) => { pref.set('weather.place', p); if (p !== place) setData(null); setPlace(p); } };
}

type SkyKind = 'clear' | 'partly' | 'cloud' | 'fog' | 'drizzle' | 'rain' | 'snow' | 'storm';
const skyOf = (code: number): SkyKind =>
  code === 0 ? 'clear' : code <= 2 ? 'partly' : code === 3 ? 'cloud' : code === 45 || code === 48 ? 'fog' : code >= 51 && code <= 57 ? 'drizzle' : (code >= 61 && code <= 67) || (code >= 80 && code <= 82) ? 'rain' : (code >= 71 && code <= 77) || code === 85 || code === 86 ? 'snow' : code >= 95 ? 'storm' : 'cloud';

const CLOUD = 'M7 18a4 4 0 0 1-.6-7.96A5.5 5.5 0 0 1 17 8.5a4.5 4.5 0 0 1 .5 8.97V18z';

/** A small drawn sky for a weather code, gently animated (rays turn, rain falls, snow drifts). */
export function Sky({ code, day = true, size = 44 }: { code: number; day?: boolean; size?: number }) {
  const k = skyOf(code);
  const sun = (cx: number, cy: number, r: number) => day ? (
    <g className="sun">
      <g className="rays" style={{ transformOrigin: `${cx}px ${cy}px` }}>
        {Array.from({ length: 8 }, (_, i) => {
          const a = (i * Math.PI) / 4;
          return <line key={i} x1={cx + Math.cos(a) * (r + 2.2)} y1={cy + Math.sin(a) * (r + 2.2)} x2={cx + Math.cos(a) * (r + 4.4)} y2={cy + Math.sin(a) * (r + 4.4)} />;
        })}
      </g>
      <circle cx={cx} cy={cy} r={r} />
    </g>
  ) : (
    <path className="moonc" d={`M${cx + r * 0.2} ${cy - r}a${r} ${r} 0 1 0 ${r * 0.8} ${r * 1.55}A${r * 0.8} ${r * 0.8} 0 0 1 ${cx + r * 0.2} ${cy - r}z`} />
  );
  return (
    <svg className={'sky ' + k} viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
      {k === 'clear' && sun(12, 12, 4.6)}
      {k === 'partly' && <>{sun(9, 9, 3.6)}<path className="cloud" d={CLOUD} transform="translate(2.5 3) scale(.82)" /></>}
      {(k === 'cloud' || k === 'fog') && <><path className="cloud back" d={CLOUD} transform="translate(4 -2) scale(.7)" /><path className="cloud" d={CLOUD} transform="translate(0 1)" /></>}
      {k === 'fog' && [19, 21.5].map((y, i) => <line key={y} className="fogl" x1={4 + i * 2} y1={y} x2={18 + i * 2} y2={y} style={{ animationDelay: `${i * 0.8}s` }} />)}
      {(k === 'drizzle' || k === 'rain' || k === 'snow' || k === 'storm') && <path className="cloud" d={CLOUD} transform="translate(0 -3)" />}
      {(k === 'drizzle' || k === 'rain') && [7, 11, 15, ...(k === 'rain' ? [9, 13] : [])].map((x, i) => (
        <line key={i} className="rain" x1={x} y1={17} x2={x - 1} y2={k === 'rain' ? 20 : 18.6} style={{ animationDelay: `${(i * 0.23) % 0.9}s` }} />
      ))}
      {k === 'snow' && [7, 12, 17].map((x, i) => <circle key={i} className="flake" cx={x} cy={18} r={1} style={{ animationDelay: `${i * 0.5}s` }} />)}
      {k === 'storm' && <path className="bolt" d="M12.5 15l-2.5 4h2.5l-1.5 4 4-5.5h-2.6l1.6-2.5z" />}
    </svg>
  );
}

const deg = (n: number | null) => (n === null || n === undefined ? '–' : `${Math.round(n)}°`);
/** A percentage the way each language writes it: %72 in Turkish, 72% in English. */
const pct = (n: number) => (L === 'tr' ? `%${Math.round(n)}` : `${Math.round(n)}%`);

/** The weather in a word for the bar: a small sky and the temperature. */
export function WeatherChip({ w }: { w: ReturnType<typeof useWeather> }) {
  if (!w.data || w.data.temp === null) return null;
  return <span className="wchip" title={w.data.text}><Sky code={w.data.code} day={w.data.day} size={15} />{deg(w.data.temp)}</span>;
}

export function Weather({ w, pet }: { w: ReturnType<typeof useWeather>; pet?: ReactNode }) {
  const [edit, setEdit] = useState(!w.place);
  const [draft, setDraft] = useState(w.place);
  const input = useRef<HTMLInputElement>(null);
  // The place box takes the keyboard when asked for (the pen, or a click into it), not because the
  // panel was turned to with no place set yet, and gives it back when done or when the panel goes,
  // unless another app has it by then. With the keyboard already on the notch (its keyboard mode)
  // there is nothing to take, and it stays there.
  const took = useRef(false);
  const take = () => { if (!took.current && !document.hasFocus()) { took.current = true; api.notchFocus(); } };
  const give = () => { if (took.current) { took.current = false; if (document.hasFocus()) api.notchLeave(); } };
  useEffect(() => {
    if (edit && w.place) { take(); requestAnimationFrame(() => input.current?.focus()); }
    if (!edit) give();
  }, [edit]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => give, []); // eslint-disable-line react-hooks/exhaustive-deps
  const d = w.data;
  const save = () => { const p = draft.trim(); if (p) { w.setPlace(p); setEdit(false); } };
  return (
    <motion.div className="weather" key="weather" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }} onClick={e => e.stopPropagation()}>
      {edit ? (
        <form className="wedit" onSubmit={e => { e.preventDefault(); save(); }}>
          <Ic n="globe" sw={2} size={14} />
          <input ref={input} value={draft} onChange={e => setDraft(e.target.value)} placeholder={T.whereHint} onPointerDown={take} onKeyDown={e => { if (e.key === 'Escape' && w.place) { e.stopPropagation(); setEdit(false); } }} />
          <span className="kb">↵</span>
        </form>
      ) : !d ? (
        <div className="wnone">
          {w.err ? <><span>{w.err}</span><button className="ib" onClick={w.retry} title={T.retry}><Ic n="refresh" sw={2} /></button><button className="ib" onClick={() => setEdit(true)} title={T.change}><Ic n="pen" sw={2} /></button></> : <span>{T.loading}<i className="dots"><i /><i /><i /></i></span>}
        </div>
      ) : (
        <>
          <div className="wnow">
            <Sky code={d.code} day={d.day} size={46} />
            <b className="wt">{deg(d.temp)}</b>
            <div className="wdesc">
              <span className="wtext">{d.text}</span>
              <small>{T.feels} {deg(d.feels)}{d.humidity !== null ? ` · ${pct(d.humidity)}` : ''}{d.wind !== null ? ` · ${Math.round(d.wind)} ${T.kmh}` : ''}</small>
            </div>
            <span className="sp" />
            {pet && <span className="wpet">{pet}</span>}
            <button className="wplace" onClick={() => { setDraft(w.place); setEdit(true); }} title={T.change}>{d.place.split(',')[0]}<Ic n="pen" sw={2} size={10} /></button>
          </div>
          <div className="wdays">
            {d.days.map((x, i) => (
              <div key={x.date} className="wday">
                <small>{i === 0 ? T.today : new Date(x.date + 'T12:00').toLocaleDateString(LOCALE, { weekday: 'short' })}</small>
                <Sky code={x.code} size={22} />
                <span><b>{deg(x.max)}</b> {deg(x.min)}</span>
                {!!x.rain && x.rain >= 20 && <em>{pct(x.rain)}</em>}
              </div>
            ))}
          </div>
        </>
      )}
    </motion.div>
  );
}
