import { mount } from '../ui/safe';
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, Fragment } from 'react';
import { motion, AnimatePresence, MotionConfig } from 'motion/react';
import '../ui/native';
import '../ui/tokens.css';
import './notch.css';
import { api, on, emit, lang, pct, openFix, settings as Cfg, timers as Tm, type Timer, type AgentInfo, type AcpUpdate, type Permission, type ToolContent, type Message, type PetPack, inbox } from '../ui/bridge';
import { invoke } from '@tauri-apps/api/core';
import { Moon, phase, phaseName } from '../ui/moon';
import { Ic } from '../ui/icons';
import { gather, release } from '../ui/drop';
import { Speaker, type Line } from './speech';
import { Hold } from './hold';
import { onWorn, watchLook, motionMode, getLook, atBottom, notchGlass, pref, type Look } from '../ui/look';
import { stir } from '../ui/ember';
import { Pager, TabBoard } from './tabs';
import { FxLayer, FxLine } from './fxlayer';
import { fxOf } from '../ui/fx';
import { useLuna } from '../ui/luna';
import './fx.css';
import { TaskIsles, useTasks } from './taskbar';
import { ShotChip, useShot } from './shot';
import { keepPrefs } from '../ui/prefs';
import { follow, lay, type Lain } from './pane';
import { cue } from '../ui/sound';
import { useMeet } from '../ui/meet';
import { BesideChip, FilmChip, MeetChip, ReplayChip, useReplay, useBeside, useFilm } from './live';
import { CallChip, RingCard, useCalls } from './call';
import { CallIsle, useDesk } from './callisle';
import { SplitIsle } from './split';
import { useMusic, useLyricBox, useLine, useCoverTint, MusicBar, MusicCard, MiniPlayer, VolRow, control as mediaControl } from './music';
import { LiveWords } from './words';
import { SayLine, useWord } from './say';
import { composing } from '../ui/text';
import { ringsAt } from '../ui/time';
import { isGoodbye } from './bye';
import { useHearing } from '../call/hear';
import { HearRow, NudgeCard, PalsPanel, sendTo, useNudge } from './friends';
import { usePals } from '../call/pals';
import { say as palSay } from '../call/parts';
import { useDragOut } from './dragout';
import { LoadsPanel } from './loads';
import { T as PALS } from '../i18n/notch/friends';
import { InboxPanel, MsgCard, useAnswer, useInbox, usePhone } from './inbox';
import { ClipPanel, FocusPanel, type DaySum, panelsOf, Shelf, SysPanel, Weather, WeatherChip, warmTabs, useShelf, useAwake, useStats, useUses, useWeather, type Panel } from './panels';
import { PetFace, useBlink, type Mood } from '../pet/face';
import { PackPet, sharePet, usePetPack } from '../pet/pack';
import { useAnim } from '../ui/anim';
import { useFling } from './fling';
import { RecapCard, useRecap } from './recap';
import { DueCard, useDue, useWaits, WAIT_T, type Making } from './waits';
import { useDayNight } from './daynight';
import { kept, useDoze } from './doze';
import { settled } from './face';
import { Grow } from './grow';
import { DRESS_KEYS, SPRING as NSPRING, decoClass, dressVars, paleNotch, springOf } from '../ui/ndress';
import * as i18n from '../i18n/notch/main';
import { Md, plain } from '../chat/md';
import { Cards, addBlock, type Block } from '../ui/cards';

// Theme and appearance follow the settings (same storage, plus a live event when they change).
let setMotion: (m: 'user' | 'always') => void = () => {};
let setLookNow: (l: Look) => void = () => {};
watchLook(l => { setMotion(motionMode(l)); setLookNow(l); });
// what is set in the notch itself (the board of its tabs) shows at once, before the word of it has gone round the windows
let setHere = localStorage.getItem('fm.look');
onWorn(() => { const v = localStorage.getItem('fm.look'); if (v !== setHere) { setHere = v; setLookNow(getLook()); } });

const L = lang();
const T = i18n.T[L], PN = PALS[L];

type Step = { id: string; title: string; kind: string; status: string; detail?: string; t: number };
type Said = { role: string; text: string; blocks?: Block[] };
type PlanEntry = { content: string; status: string };
type Dict = { state: 'listening' | 'transcribing' | 'done' | 'error' | 'idle'; agent: boolean; engine: string; text: string; action?: string };
const BARS = 24;
const left = (ms: number) => {
  const s = Math.max(0, Math.round(ms / 1000)), h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), ss = String(s % 60).padStart(2, '0');
  return h ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`;
};
/** A timer's time left (1:30:00 from an hour on); an alarm says when it rings, as "07:00", not "614:23". */
const until = (t: Timer, now: number) => (t.alarm ? ringsAt(t.ends, now, L) : left(t.ends - now));

/**
 * The Moon Pet (or a pet from a pack) docked in the notch: it blinks, glances around, thinks while
 * MoonAgent works, talks while an answer is read, listens to dictation and smiles when the
 * pointer is on the notch.
 */
function NotchPet({ mood, size, pet }: { mood: Mood; size: number; pet: PetPack | null }) {
  const blink = useBlink();
  const [eye, setEye] = useState<[number, number]>([0, 0]);
  useEffect(() => {
    let t = 0;
    const loop = () => { t = window.setTimeout(() => { setEye(Math.random() < 0.4 ? [0, 0] : [Math.random() * 2 - 1, Math.random() * 1.2 - 0.6]); loop(); }, 1800 + Math.random() * 3200); };
    loop();
    return () => clearTimeout(t);
  }, []);
  if (pet) return <PackPet pet={pet} mood={mood} eye={eye} blink={blink} className={'npet m-' + mood} style={{ width: size, height: size }} />;
  return <PetFace mood={mood} eye={eye} blink={blink} id="npet" bare className={'npet m-' + mood} style={{ width: size, height: size }} />;
}

/** The docked pet can be pulled out of the notch: a short drag hands it back to the taskbar. */
function Grab({ children, out }: { children: React.ReactNode; out: () => void }) {
  const from = useRef<{ x: number; y: number } | null>(null);
  return (
    <span
      className="grab"
      title={T.undock}
      onPointerDown={e => { if (e.button !== 0) return; from.current = { x: e.clientX, y: e.clientY }; e.currentTarget.setPointerCapture(e.pointerId); }}
      onPointerMove={e => { const s = from.current; if (!s || Math.hypot(e.clientX - s.x, e.clientY - s.y) < 8) return; from.current = null; out(); }}
      onPointerUp={() => { from.current = null; }}
    >{children}</span>
  );
}

/** Can something under the pointer still scroll that way? Then the wheel is its own. */
function scrollsFirst(from: HTMLElement, top: HTMLElement, dy: number) {
  for (let n: HTMLElement | null = from; n && n !== top; n = n.parentElement) {
    const oy = getComputedStyle(n).overflowY;
    if ((oy === 'auto' || oy === 'scroll') && n.scrollHeight > n.clientHeight + 1 && (dy < 0 ? n.scrollTop > 0 : n.scrollTop + n.clientHeight < n.scrollHeight - 1)) return true;
  }
  return false;
}

const probe = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
/**
 * The notch's colour when it is solid, for the liquid drawn around it while it opens and closes.
 * See-through styles (glass, a pack's soft notch) get none: under them the liquid showed as a
 * dark slab that stayed behind the moving notch.
 */
function solidFill(el: HTMLElement) {
  if (!probe) return null;
  probe.clearRect(0, 0, 1, 1);
  probe.fillStyle = 'rgba(0, 0, 0, 0)';
  probe.fillStyle = getComputedStyle(el).backgroundColor;
  probe.fillRect(0, 0, 1, 1);
  const [r, g, b, a] = probe.getImageData(0, 0, 1, 1).data;
  return a >= 245 ? `rgb(${r} ${g} ${b})` : null;
}

/**
 * Live microphone level as one smooth wave, mirrored about its middle, newest on the right. Drawn
 * on a canvas: the old row of bars restyled a score of elements on every level and moved in steps.
 * With less motion it is drawn only when the level changes, without the travelling ripple.
 * Thirty pictures a second are plenty for a wave 22 pixels high: drawing one for every frame of a
 * fast screen, with a glow around it, took a third of a processor core while one was speaking.
 */
function Wave({ levels }: { levels: number[] }) {
  const cv = useRef<HTMLCanvasElement>(null);
  const want = useRef(levels);
  want.current = levels;
  const anim = useAnim();
  const paint = useRef<(now: number) => void>(() => {});
  useEffect(() => {
    const c = cv.current, g = c?.getContext('2d');
    if (!c || !g) return;
    const live = anim === 'full';
    let w = 0, h = 0, readAt = -1e9, drawn = -1e9, ink = '#fff', acc = '#fff';
    let grad: CanvasGradient | null = null, gradKey = '';
    const shown = want.current.map(() => 0);
    const fit = () => {
      const r = c.getBoundingClientRect(), d = devicePixelRatio || 1;
      w = r.width; h = r.height;
      c.width = Math.max(1, Math.round(w * d)); c.height = Math.max(1, Math.round(h * d));
      g.setTransform(d, 0, 0, d, 0, 0);
    };
    const ro = new ResizeObserver(fit);
    ro.observe(c); fit();
    paint.current = (now: number) => {
      // the colours follow the notch's style (a light paper notch draws in dark ink)
      if (now - readAt > 500) { const s = getComputedStyle(c); ink = s.color || '#fff'; acc = s.getPropertyValue('--acc2').trim() || ink; readAt = now; }
      const L = want.current, n = Math.max(2, L.length);
      const ease = live ? 1 - Math.pow(0.7, Math.min(100, Math.max(1, now - drawn)) / 16.7) : 1;
      drawn = now;
      for (let i = 0; i < n; i++) shown[i] = (shown[i] ?? 0) + ((L[i] ?? 0) - (shown[i] ?? 0)) * ease;
      g.clearRect(0, 0, w, h);
      if (w < 2 || h < 2) return;
      const key = w + ink + acc;
      if (key !== gradKey) {
        grad = g.createLinearGradient(0, 0, w, 0);
        grad.addColorStop(0, ink); grad.addColorStop(0.5, acc); grad.addColorStop(1, ink);
        gradKey = key;
      }
      const mid = h / 2, t = now / 1000, steps = Math.max(24, Math.round(w / 3));
      const amp = (k: number) => {
        const f = k * (n - 1), i = Math.floor(f), fr = f - i, sm = fr * fr * (3 - 2 * fr);
        const lv = shown[i] + ((shown[Math.min(n - 1, i + 1)] ?? 0) - shown[i]) * sm;
        const ripple = live ? 0.74 + 0.26 * Math.sin(k * 17 - t * 6.5) : 1;
        // quiet at both ends, so the wave grows out of a line rather than being cut off
        return (0.05 + 0.95 * lv) * Math.sin(Math.PI * k) * ripple * (mid - 1.5);
      };
      g.beginPath();
      for (let s = 0; s <= steps; s++) { const k = s / steps, y = mid - amp(k); if (s) g.lineTo(k * w, y); else g.moveTo(k * w, y); }
      for (let s = steps; s >= 0; s--) { const k = s / steps; g.lineTo(k * w, mid + amp(k)); }
      g.closePath();
      g.fillStyle = grad!;
      g.globalAlpha = 0.95;
      g.fill();
      g.globalAlpha = 0.3;
      g.fillRect(0, mid - 0.5, w, 1);
      g.globalAlpha = 1;
    };
    // a timer, not a frame callback: asking for the next frame keeps a fast screen's whole page awake
    const id = live ? window.setInterval(() => paint.current(performance.now()), 33) : 0;
    if (!live) paint.current(performance.now());
    return () => { clearInterval(id); ro.disconnect(); };
  }, [anim]);
  useEffect(() => { if (anim !== 'full') paint.current(performance.now()); }, [levels, anim]);
  return <canvas ref={cv} className="wave" aria-hidden="true" />;
}

type Phase = 'idle' | 'starting' | 'thinking' | 'working' | 'speaking' | 'done' | 'failed';

const KIND_ICON: Record<string, string> = { read: 'doc', edit: 'pen', delete: 'trash', move: 'move', search: 'search', execute: 'term', think: 'bulb', fetch: 'globe', switch_mode: 'move', other: 'dot' };
const SPRING = NSPRING.normal;
/** A question comes down from the notch's edge; allowed, it goes on to the right, denied, back to the left. */
const PERM = {
  in: { opacity: 0, y: -12, scale: 0.96 },
  at: { opacity: 1, y: 0, scale: 1 },
  out: (a: 'ok' | 'no') => ({ opacity: 0, x: a === 'ok' ? 40 : -40, scale: 0.97, transition: { duration: 0.28, ease: [0.5, 0, 0.75, 0] as const } }),
};
/** The pill's corner radius in each mode, in pixels, scaled from the user's resting notchRadius. */
const cornerOf = (mode: string, base = 18) => {
  const r = Math.min(32, Math.max(10, Math.round(base || 18)));
  return mode === 'agent' || mode === 'msg' || mode === 'recap' || mode === 'due' || mode === 'callin' || mode === 'upd' || mode === 'music' || mode === 'shelf' || mode === 'weather' || mode === 'sys' || mode === 'clip' || mode === 'focus' || mode === 'inbox' || mode === 'friends' || mode === 'loads' || mode === 'nudge'
    ? Math.min(32, r + 6)
    : mode === 'dict'
      ? Math.min(32, r + 3)
      : r;
};

/**
 * The gist of what a tool returned, for its step line. A list ("Open apps:\n- Chrome (chrome.exe)
 * 812 MB\n- …") becomes its items ("Chrome, Spotify, …") instead of just the heading.
 */
function gist(text: string) {
  const lines = text.split('\n').map(l => l.trim()).filter(Boolean);
  const items = lines.filter(l => /^[-•*]\s/.test(l)).map(l => l.replace(/^[-•*]\s+/, '').replace(/\s*[←→].*$/, '').replace(/\s+—\s.*$/, '').replace(/\s*\([^)]*\)\s*([\d.,]+\s*MB\b.*)?$/i, '').replace(/\s+[\d.,]+\s*MB\b.*$/i, '').trim());
  if (items.length && lines[0].endsWith(':')) return [...new Set(items.filter(Boolean))].join(', ');
  return lines.join(' · ');
}

function detailOf(content?: ToolContent[], locations?: { path: string }[]) {
  const loc = locations?.[0]?.path;
  if (loc) return loc.split(/[\\/]/).slice(-2).join('/');
  for (const c of content ?? []) {
    if (c.type === 'diff' && 'path' in c) return String(c.path).split(/[\\/]/).pop();
    if (c.type === 'content' && 'content' in c) { const t = (c.content as { text?: string }).text; if (t?.trim()) return gist(t).slice(0, 220); }
  }
  return undefined;
}

/** Text that comes in word by word, for tool results on the step lines. */
function Reveal({ text }: { text: string }) {
  const parts = text.split(/(\s+)/);
  let n = 0;
  return <>{parts.map((p, i) => (/^\s+$/.test(p) || !p ? p : <span key={i + p} className="rv" style={{ animationDelay: `${Math.min(n++, 24) * 45}ms` }}>{p}</span>))}</>;
}

/** MoonGet's downloads together, as it writes them to the shared downloads.json (src-tauri/src/notch.rs). */
type Downloads = { at: number; active: number; done: number; total: number; speed: number; finished?: { name: string; at: number; path?: string } | null };

/** MoonTask's quiet watch (the shared hog.json): a program keeping the processor busy for a long while. */
type Busy = { at: number; hog: { pid: number; name: string; cpu: number; mem?: number } | null };
/** Ay Akışı (src-tauri/src/flow.rs): what a family app was last doing, to go on with it. */
type Flow = { app: string; name: string; title: string; sub: string; at: number };
const FLOW_ICON: Record<string, string> = { moonbrowser: 'globe', moonfiles: 'folder', moonterm: 'term', moonnotes: 'pen' };
/** "5 dk" / "2 sa": how long ago, short. */
const ago = (ms: number, tr: boolean) => { const m = Math.max(1, Math.round(ms / 60000)); return m < 60 ? `${m} ${tr ? 'dk' : 'min'}` : `${Math.round(m / 60)} ${tr ? 'sa' : 'h'}`; };

/** A part done, as the timers' thin ring; with no size known yet a short arc turns instead. */
function PartRing({ part, spin }: { part: number; spin?: boolean }) {
  const C = 2 * Math.PI * 5.5;
  return (
    <svg className={'tring' + (spin ? ' spin' : '')} viewBox="0 0 14 14" width="13" height="13" aria-hidden="true">
      <circle cx="7" cy="7" r="5.5" className="tbg" />
      <circle cx="7" cy="7" r="5.5" className="tfg" strokeDasharray={C} strokeDashoffset={C * (1 - (spin ? 0.25 : part))} />
    </svg>
  );
}

/** How much of a timer has run, as a thin ring that fills as it counts down. Alarms (no length) stay full. */
function TimerRing({ t, now }: { t: Timer; now: number }) {
  const C = 2 * Math.PI * 5.5;
  const left = t.secs > 0 && !t.alarm ? Math.min(1, Math.max(0, (t.ends - now) / (t.secs * 1000))) : 1;
  return (
    <svg className="tring" viewBox="0 0 14 14" width="13" height="13" aria-hidden="true">
      <circle cx="7" cy="7" r="5.5" className="tbg" />
      <circle cx="7" cy="7" r="5.5" className="tfg" strokeDasharray={C} strokeDashoffset={C * (1 - left)} />
    </svg>
  );
}

/** One caption line, lit word by word in time with the voice; the word being said stays in view. */
function Caption({ line }: { line: Line }) {
  const k = useWord(line);
  const ref = useRef<HTMLParagraphElement>(null);
  useLayoutEffect(() => {
    const p = ref.current, box = p?.closest<HTMLElement>('.lyrics');
    const w = p?.querySelector<HTMLElement>('.w.now') ?? p?.querySelector<HTMLElement>('.w:last-child');
    if (!box || !w) return;
    const below = w.offsetTop + w.offsetHeight + 4 - (box.scrollTop + box.clientHeight);
    if (below > 0) box.scrollTop += below;
  }, [k, line]);
  if (!line.words.length) return <p className="cap" ref={ref}><span className="w on">{line.text}</span></p>;
  const parts: React.ReactNode[] = [];
  let last = 0;
  line.words.forEach((w, i) => {
    if (w.from > last) parts.push(line.text.slice(last, w.from));
    parts.push(<span key={i} className={'w' + (i < k ? ' on' : i === k ? ' now' : '')}>{line.text.slice(w.from, w.to)}</span>);
    last = w.to;
  });
  parts.push(line.text.slice(last));
  return <p className="cap" ref={ref}>{parts}</p>;
}

function StepIcon({ s }: { s: Step }) {
  return (
    <span className={'si ' + s.status + ' k-' + s.kind}>
      <Ic n={Object.hasOwn(KIND_ICON, s.kind) ? KIND_ICON[s.kind] : 'dot'} sw={2} />
      {(s.status === 'in_progress' || s.status === 'pending') && <svg className="ring" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10.5" /></svg>}
    </span>
  );
}

// The whole conversation on the wide Moon panel. Drawn apart from the answer coming in, so a long
// conversation is not drawn again for every word of it.
const History = memo(function History({ past, ask }: { past: Said[]; ask: (text: string) => void }) {
  return <>{past.map((m, i) => m.role === 'assistant' ? <Fragment key={i}><div className="bub assistant md tight"><Md text={m.text} /></div><Cards blocks={m.blocks} onAsk={ask} /></Fragment> : <p key={i} className={'bub ' + m.role}>{m.text}</p>)}</>;
});

function Notch() {
  const [agents, setAgents] = useState<AgentInfo[]>([]);
  const [agent, setAgent] = useState<string>('');
  /** The agent the running task went to, so stopping reaches it even after another is picked. */
  const runAgent = useRef('');
  const [ph, setPh] = useState<Phase>('idle');
  /** What is being started, when it says ("Loading the model"). */
  const [startNote, setStartNote] = useState('');
  const [prompt, setPrompt] = useState('');
  const [steps, setSteps] = useState<Step[]>([]);
  const [plan, setPlan] = useState<PlanEntry[]>([]);
  const [answer, setAnswer] = useState('');
  /** The cards this turn showed: products, pictures, a topic, a file, sources, what to ask next. */
  const [cards, setCards] = useState<Block[]>([]);
  const cardsRef = useRef(0);
  cardsRef.current = cards.length;
  const [lines, setLines] = useState<Line[]>([]);
  const [perm, setPerm] = useState<Permission | null>(null);
  /** "Yes" is heard for the card without the wake word. */
  const [permEars, setPermEars] = useState(false);
  const [permMore, setPermMore] = useState(false);
  /** A plain yes was said where the job itself has to be: counted, so the line knocks each time. */
  const [permNeeds, setPermNeeds] = useState(0);
  // what another agent calls its step is its own word for it: the whole of it is open from the start
  useEffect(() => setPermMore(!!perm && perm.agent !== 'moon'), [perm]);
  const permWaits = useRef<Permission[]>([]);
  const [hover, setHover] = useState(false);
  /** The notch has the keyboard (its shortcut, in keyboard mode): it is open as if the pointer were on it. */
  const [kb, setKbState] = useState(false);
  const kbRef = useRef(false);
  const setKb = (v: boolean) => { kbRef.current = v; setKbState(v); };
  /** A game or a video fills the screen (from Rust). */
  const [fs, setFs] = useState(false);
  /** What is in front (desktop, an app, a full-screen game) and whether the top edge called the notch back. */
  const [front, setFront] = useState('desk');
  const [peekOn, setPeekOn] = useState(false);
  /** The volume while the wheel turns it, shown for a moment. */
  const [vol, setVol] = useState<{ v: number; muted: boolean } | null>(null);
  const volTimer = useRef<number>(0);
  const lastWheel = useRef(0);
  const [typing, setTyping] = useState(false);
  const [draft, setDraft] = useState('');
  const [muted, setMuted] = useState(false);
  const [err, setErr] = useState('');
  const [now, setNow] = useState(new Date());
  const [reduce, setReduce] = useState(() => motionMode(getLook()));
  setMotion = setReduce;
  const [look, setLookState] = useState<Look>(getLook);
  setLookNow = setLookState;
  const [dict, setDict] = useState<Dict | null>(null);
  const [tmr, setTmr] = useState<Timer[]>([]);
  /** Today as the family saw it (Ay Saati, src-tauri/src/day.rs): in the Focus panel. */
  const [day, setDay] = useState<DaySum | null>(null);
  /** Akıllı Odak: the kind of focus session (src-tauri/src/system.rs): work, game or present. */
  const [kind, setKind] = useState('work');
  const [dl, setDl] = useState<Downloads | null>(null);
  /** The download that just finished, said for a few seconds. */
  const [dlDone, setDlDone] = useState('');
  /** The last finish already said (or there before the notch looked). */
  const dlSeen = useRef(kept.got ?? 0);
  const [, setDlTick] = useState(0);
  const [hogs, setHogs] = useState<Busy | null>(null);
  /** Programs closed or left alone from here: not shown again this time. */
  const [hogHidden, setHogHidden] = useState<number[]>(kept.hogs ?? []);
  const [flows, setFlows] = useState<Flow[]>([]);
  /** The ones put away ("Gizle"): by app and when, so the next thing that app does comes back. */
  const [flowHidden, setFlowHidden] = useState<string[]>(kept.flows ?? []);
  const [spaceInfo, setSpaceInfo] = useState<{ id: string; name: string; stone: string } | null>(null);
  useEffect(() => {
    invoke<{ id: string; name: string; stone: string } | null>('active_space_now').then(v => v && setSpaceInfo(v), () => {});
    const u = on<{ id: string; name: string; stone: string }>('space-changed', v => v && setSpaceInfo(v));
    return () => { u.then(f => f()); };
  }, []);
  const [hogState, setHogState] = useState<'' | 'closing' | 'still'>('');
  const [rang, setRang] = useState('');
  const [dictText, setDictText] = useState('');
  /** What MoonAgent did already while the rest is being said (early.rs). */
  const [dictDid, setDictDid] = useState<string[]>([]);
  const [levels, setLevels] = useState<number[]>(() => Array(BARS).fill(0));
  const [dictT0, setDictT0] = useState(0);
  const [msg, setMsg] = useState<Message | null>(null);
  const msgTimer = useRef<number>(0);
  // A focus session ("focus 25": a timer named Odak or Focus) holds messages back; they come when it ends, the last one shown.
  const focusOn = tmr.some(t => !t.alarm && (t.label === 'Odak' || t.label === 'Focus') && t.ends > Date.now());
  const focusRef = useRef(false);
  focusRef.current = focusOn;
  /** A presenting session: nothing sounds (read where the sound is made, after the render). */
  const presenting = useRef(false);
  presenting.current = focusOn && kind === 'present';
  const waitMsgs = useRef<Message[]>([]);
  const [waitN, setWaitN] = useState(0);
  /** How many more came during the session than the one shown. */
  const [heldMore, setHeldMore] = useState(0);
  // a newer FoolMoon: offered once per version and start; Later puts it off until the next start
  const [upd, setUpd] = useState<{ version: string; model?: number; notes?: { tr?: string; en?: string } } | null>(null);
  // Luna's model on its way: how much of it is here (1: being tried), 2 when it is in use
  const [mdlAt, setMdlAt] = useState<number | null>(null);
  const [updProg, setUpdProg] = useState<number | null>(null);
  const [updErr, setUpdErr] = useState('');
  const updTimer = useRef<number>(0);
  const updLater = useRef(kept.later ?? ''), bringing = useRef(false);
  const replyRef = useRef<HTMLInputElement>(null);
  const dtextRef = useRef<HTMLParagraphElement>(null);
  const [long, setLong] = useState(false);
  // Live dictation shows the end of what was said; older words slide out on the left.
  useLayoutEffect(() => { const el = dtextRef.current; if (!el) return; el.scrollLeft = el.scrollWidth; setLong(el.scrollWidth > el.clientWidth + 2); }, [dictText]);
  const dictTimer = useRef<number>(0);
  const rangTimer = useRef<number>(0);
  const pill = useRef<HTMLDivElement>(null), pin = useRef<HTMLDivElement>(null);
  const grow = useRef<Grow | null>(null);
  const sideRef = useRef<HTMLDivElement>(null);
  const [pillH, setPillH] = useState(44);
  /**
   * The box the pill had when the wheel moved to a smaller panel under the pointer. It stays part
   * of the notch until the pointer leaves it: otherwise the pointer was suddenly outside, the notch
   * closed, and while MoonAgent worked its bigger card opened under the pointer again, over and over.
   */
  const held = useRef<number[] | null>(null);
  const lastBox = useRef<number[] | null>(null);
  const reportHit = useRef(() => {});
  /** Where the glass under the notch belongs while it is drawn at this size. */
  const glassBox = useRef<(el: HTMLElement) => Lain[]>(() => [[0, 0, 0, 0, 0]]);
  const inputRef = useRef<HTMLInputElement>(null);
  const sp = useRef<Speaker | null>(null);
  const answerRef = useRef('');
  const finished = useRef(true); // no turn is running until one starts
  // Bumped by every turn; a turn replaced by a newer one leaves the card to it when it ends.
  const runSeq = useRef(0);
  /** The answer being read out is to something said, so talking over it cuts in. */
  const voiceRun = useRef(false);
  /** What is held to say something to MoonAgent, for the line under a question asked for by voice. */
  const [cmdKey, setCmdKey] = useState('');
  const bargeOn = useRef(false);
  const barge = (on: boolean) => { if (bargeOn.current !== on) { bargeOn.current = on; invoke('barge_watch', { on, talk: talkRef.current || talkAutoRef.current }).catch(() => {}); } };
  const collapse = useRef<number>(0);
  /** Something was handed on (text typed into an app, a reply sent, a task done): when the card
   *  closes, a drop falls from the notch towards where it went. Closing for nothing drops nothing. */
  const deliver = useRef(false);
  /** How the last question was answered, so its card leaves to that side. */
  const permAns = useRef<'ok' | 'no'>('no');
  /** A question card took the keyboard from another app, which gets it back once it is answered. */
  const permKeys = useRef(false);
  const leaveKeysRef = useRef<() => void>(() => {});
  const permRef = useRef(perm);
  permRef.current = perm;
  const permAnswer = useRef<(opt: string | null) => void>(() => {});
  /** The question that came while another was open, if there is one. */
  const nextPerm = () => {
    const p = permWaits.current.shift() ?? null;
    permRef.current = p;
    setPerm(p);
    if (p) cue('ask');
    return !!p;
  };
  /** The reply box of a message card took the keyboard; the app gets it back when the card goes. */
  const msgKeys = useRef(false);
  /** The list's reply box took it: the notch stays on the tab it is in. */
  const keepTab = useRef(false);
  /** Where the pet lives and where answers go (Settings ▸ Appearance ▸ Moon Pet). */
  const [petCfg, setPetCfg] = useState({ off: true, home: '', replies: '' });
  const [ears, setEars] = useState(false);
  /** Conversation mode: after each answer the notch listens again, hands-free. */
  const [talk, setTalkState] = useState(false);
  const talkRef = useRef(false);
  const talkAutoRef = useRef(false);
  const followed = useRef(false);
  // the conversations window shows it too, and turns it on and off through talk-start / talk-end
  const setTalk = (v: boolean) => { if (talkRef.current !== v) emit('talk-state', v); talkRef.current = v; setTalkState(v); };
  /** Moon Live: MoonAgent sees the screen with every message; shown here, with a click to stop. */
  const calls = useCalls();
  const desk = useDesk(!!calls.call);
  const isleRef = useRef<HTMLDivElement>(null);
  const [live, setLiveState] = useState(false);
  const liveRef = useRef(false);
  liveRef.current = live;
  const setLive = (v: boolean) => { setLiveState(v); invoke('live_set', { on: v }).catch(() => setLiveState(!v)); };
  const docked = !petCfg.off && petCfg.home === 'notch';
  const atPet = !petCfg.off && petCfg.home !== 'notch' && petCfg.replies !== 'notch';
  const atPetRef = useRef(atPet);
  const packPet = usePetPack();
  // the other FoolMoon apps show the same pet
  useEffect(() => { sharePet(packPet); }, [packPet]);
  atPetRef.current = atPet;
  /** MoonAgent is getting to know the user: its questions stay up long enough to answer. */
  const intro = useRef(false);
  /** What the last task changed, while it can be undone from here. */
  const [undoable, setUndoable] = useState<{ task: number; what: string[] } | null>(null);
  const undoRef = useRef(false);
  const [undoNote, setUndoNote] = useState('');
  /** How many steps the job just done has, while it can be kept as a recipe. */
  const [recipe, setRecipe] = useState<number | null>(null);
  /** The assistant's card shows the whole conversation, scrolled with the wheel. */
  const [wide, setWideState] = useState(false);
  const wideRef = useRef(false);
  /** The answer runs in one line; a click opened its card (until the next question). */
  const [sayFull, setSayFull] = useState(false);
  const stick = useRef(true);
  const setWide = (v: boolean) => { wideRef.current = v; stick.current = true; setWideState(v); };
  // All the lyrics, larger, on the player; kept for the next time it opens.
  const [lyrBig, setLyrBigState] = useState(() => localStorage.getItem('fm.lyrbig') === '1');
  const setLyrBig = (v: boolean) => { localStorage.setItem('fm.lyrbig', v ? '1' : '0'); setLyrBigState(v); };
  const [hist, setHist] = useState<Said[]>([]);
  // bumped when Moon's conversations change (a new one, another one opened in the chat window)
  const [chatsRev, setChatsRev] = useState(0);
  /** Conversations with agents other than MoonAgent, as seen from here (MoonAgent keeps its own). */
  const chatRef = useRef<HTMLDivElement>(null);
  /** The pet is being carried over the notch: let go and it moves in. */
  const [petNear, setPetNear] = useState(false);
  const pulled = useRef(0);
  const flingRef = useRef<{ back: () => void; atEdge: () => void }>({ back: () => {}, atEdge: () => {} });
  const hoverRef = useRef(false);
  hoverRef.current = hover;

  if (!sp.current) sp.current = new Speaker(L === 'tr' ? 'tr-TR' : 'en-US');

  useEffect(() => {
    const s = sp.current!;
    s.revive();
    s.onLine = l => {
      // a sentence shown at reading pace before its word timings came is replaced, not repeated
      setLines(ls => (!l ? [] : l.id !== -1 && ls.at(-1)?.id === l.id ? [...ls.slice(0, -1), l] : [...ls.slice(-2), l]));
      if (l && l.id !== -1 && voiceRun.current) barge(true);
      // on the taskbar the pet says the answer, as subtitles above it
      if (atPetRef.current) emit('pet-say', l ? { text: l.text, words: l.words, elapsed: performance.now() - l.t0 } : null);
    };
    const loadPet = () => Cfg.get().then(c => { setPetCfg({ off: c.pet_off, home: c.pet_home, replies: c.pet_replies }); setEars(!!c.wake_word); setCmdKey(c.agent_key && c.agent_key !== 'Off' ? c.agent_key : c.dict_key === 'Off' ? '' : 'Shift+' + (c.dict_key || 'RightAlt')); talkAutoRef.current = !!c.talk_auto; }, () => {});
    loadPet();
    s.onIdle = () => {
      if (!finished.current) return;
      barge(false);
      setPh(p => (p === 'speaking' ? 'done' : p));
      // in a conversation the answer is followed by listening for the next thing said
      if (talkRef.current) { if (!followed.current) { followed.current = true; window.setTimeout(() => { if (talkRef.current) invoke('talk_listen').catch(() => {}); }, 350); } }
      else scheduleCollapse();
    };
    const who = () => api.agents().then(a => {
      const inst = a.filter(x => x.installed);
      // an agent picked earlier and since removed falls back to MoonAgent; what is spoken goes to the same one
      const pick = inst.find(g => g.id === pref.get('agent', 'moon'))?.id || inst[0]?.id || '';
      setAgents(inst); setAgent(x => (inst.some(g => g.id === x) ? x : pick));
      if (pick) invoke('agent_choose', { id: pick }).catch(() => {});
    });
    who();
    Tm.list().then(setTmr);
    invoke<Busy | null>('notch_hog').then(b => { if (b) setHogs(b); }, () => {});
    invoke<Flow[]>('flow_list').then(f => setFlows(f ?? []), () => {});
    invoke<DaySum>('day_today').then(setDay, () => {});
    invoke<string>('focus_kind_get').then(k => k && setKind(k), () => {});
    // the Sounds switch, told to the family once FoolMoon is up (MoonFiles' copy chime follows it)
    invoke('set_sounds', { on: !!getLook().sounds }).catch(() => {});
    invoke<Downloads | null>('notch_downloads').then(d => { if (d) { dlSeen.current ||= d.finished?.at ?? 0; setDl(d); } }, () => {});
    const t = setInterval(() => setNow(new Date()), 15000), unkeep = keepPrefs();
    invoke<boolean>('live_get').then(setLiveState, () => {});
    const un = [
      on<{ agent: string; text: string; voice?: boolean; wake?: boolean; files?: string[] }>('agent-ask', p => {
        setDict(null);
        // A spoken request carries on a conversation that was started (or starts one, when that is
        // switched on), unless it was a goodbye. Listening again unasked would pick up the room.
        // One that came with the wake word is a one-off unless listening again is switched on.
        const keep = p.wake ? talkAutoRef.current : talkRef.current || talkAutoRef.current;
        if (p.voice && keep) setTalk(!isGoodbye(p.text));
        else setTalk(false);
        // a goodbye ends Moon Live too: it stops seeing the screen
        if (p.voice && liveRef.current && isGoodbye(p.text)) setLive(false);
        run(p.agent, p.text, !!p.voice, p.files);
      }),
      // the user spoke over the answer: it stops here; "dur" alone also ends the turn
      on<{ stop: boolean }>('barge-in', p => {
        bargeOn.current = false;
        sp.current!.hush();
        setLines([]);
        // (listening in the same picture: the whole answer would show for a moment)
        if (!p.stop) { setDictText(''); setDictDid([]); setDict({ state: 'listening', agent: true, engine: 'whisper', text: '', action: '' }); return; }
        api.cancel(runAgent.current || 'moon');
        setTalk(false);
        if (finished.current) { setPh(x => (x === 'speaking' ? 'done' : x)); scheduleCollapse(); }
      }),
      // the launcher or Settings picked another agent: typing here goes to it too
      on('agents-changed', who),
      on<{ k: string; v: string }>('fm-pref', p => { if (p.k === 'agent' && p.v) setAgent(p.v); }),
      on('talk-start', () => setTalk(true)),
      on('talk-ask', () => emit('talk-state', talkRef.current)),
      on('talk-end', () => { if (permRef.current) return; setTalk(false); scheduleCollapse(); }),
      on<Dict>('dict-state', d => {
        clearTimeout(dictTimer.current);
        if (d.state === 'listening') cue('start');
        if (d.state === 'done' || d.state === 'error') cue('stop');
        if (d.state === 'listening') { setDictText(''); setDictDid([]); setLevels(Array(BARS).fill(0)); setDictT0(Date.now()); deliver.current = false; }
        // a request to Moon is being spoken: its model loads meanwhile instead of after
        if (d.state === 'listening' && d.agent) invoke(pref.get('agent', 'moon') === 'moon' || liveRef.current ? 'moon_warm' : 'voice_warm').catch(() => {});
        if (d.state === 'done') deliver.current = !!d.text && !d.agent;
        if (d.state === 'idle') { setDict(null); return; }
        setDict(d);
        if (d.state === 'done' && d.text) setDictText(d.text);
        // The finished text stays long enough to read the last corrections.
        if (d.state === 'done' || d.state === 'error') dictTimer.current = window.setTimeout(() => setDict(null), d.state === 'error' ? (d.action ? 12000 : 7000) : d.text ? 2200 : 1400);
      }),
      on<Timer[]>('timers', setTmr),
      on<Downloads>('downloads', setDl),
      on<Busy>('hog', b => { setHogs(b); setHogState(''); }),
      on<Flow[]>('flow', f => setFlows(f ?? [])),
      on('chats-changed', () => setChatsRev(r => r + 1)),
      on<boolean>('live-state', v => setLiveState(!!v)),
      // a second timer that rings meanwhile gets its own eight seconds; the first one's end cleared it
      on<DaySum>('day', setDay),
      on<string>('focus-kind', setKind),
      on<Timer>('timer-done', t => { if (!t.alarm && (t.label === 'Odak' || t.label === 'Focus')) cue('focus'); setRang(t.label); clearTimeout(rangTimer.current); rangTimer.current = window.setTimeout(() => setRang(''), 8000); }),
      on<number>('dict-level', l => setLevels(v => [...v.slice(1), l])),
      on<Message>('message', m => {
        // somebody ringing does not wait for the end of a focus session, only for that of a presentation
        // and so somebody the user keeps close (Settings ▸ Notifications)
        const ring = m.kind === 'call' || m.kind === 'pair' || !!m.close;
        if (focusRef.current && !(ring && !presenting.current)) { waitMsgs.current.push(m); setWaitN(waitMsgs.current.length); return; }
        // a half-written answer keeps its card; the new one waits in the list
        if (busyMsg.current && !ring) return;
        setHeldMore(0); setMsg(m);
        clearTimeout(msgTimer.current);
        msgTimer.current = window.setTimeout(() => setMsg(x => (x?.id === m.id ? null : x)), m.kind === 'pair' || m.kind === 'offer' ? 180_000 : ring ? 45_000 : 9000);
      }),
      // answered or put away on the phone, or its app took it back
      on<number>('message-gone', id => { setMsg(x => (x?.id === id ? null : x)); waitMsgs.current = waitMsgs.current.filter(m => m.id !== id); setWaitN(waitMsgs.current.length); }),
      on<{ text: string }>('dict-text', p => setDictText(p.text)),
      on<string[]>('dict-did', setDictDid),
      on<{ version: string }>('update-available', u => {
        if (updLater.current === u.version) return;
        setUpd(u); setUpdErr('');
        clearTimeout(updTimer.current);
        updTimer.current = window.setTimeout(() => setUpd(x => (x?.version === u.version ? null : x)), 30000);
      }),
      on<{ version: number; notes?: { tr?: string; en?: string } }>('luna-model-new', m => {
        const u = { version: 'model ' + m.version, model: m.version, notes: m.notes };
        if (updLater.current === u.version) return;
        // (a newer FoolMoon is told first; the model comes by itself anyway)
        setUpd(x => (x && !x.model ? x : u)); setUpdErr(''); setMdlAt(null);
        clearTimeout(updTimer.current);
        updTimer.current = window.setTimeout(() => setUpd(x => (x?.version === u.version ? null : x)), 30000);
      }),
      on<{ version: number; busy: boolean; done: number; of: number }>('luna-model', s => {
        setMdlAt(a => (a === 2 ? 2 : s.busy ? (s.of ? Math.min(1, s.done / s.of) : a ?? 0) : null));
        // brought from Settings, or by itself
        if (!s.busy) setUpd(x => (x?.model && x.model <= s.version && !bringing.current ? null : x));
      }),
      on<{ progress: number | null; error: string }>('update-status', st => { setUpdProg(st.progress); setUpdErr(st.progress == null ? st.error : ''); }),
      on<{ agent: string; update: AcpUpdate }>('acp-update', p => onUpdate(p.update)),
      on<boolean>('notch-hover', h => { setHover(h); if (h) requestAnimationFrame(() => requestAnimationFrame(() => invoke('notch_opened').catch(() => {}))); if (!h && held.current) { held.current = null; reportHit.current(); } }),
      on('notch-keys', () => { flingRef.current.back(); setKb(true); }),
      on<boolean>('notch-fs', setFs),
      on<string>('notch-front', setFront),
      on('notch-peek', () => setPeekOn(true)),
      on('notch-grip', () => flingRef.current.atEdge()),
      on<boolean>('pet-near', setPetNear),
      on('settings-changed', () => loadPet()),
      on<boolean>('moon-intro', v => { intro.current = v; }),
      on<Permission>('acp-permission', p => { if (permRef.current && permRef.current.id !== p.id) { permWaits.current.push(p); return; } cue('ask'); permRef.current = p; setPerm(p); setPanel('agent'); if (!document.hasFocus()) permKeys.current = true; api.notchFocus(); }),
      // "evet" or "no" said while the card is open (yesno.rs); neither, and the card stays
      on<{ id: unknown; yes: boolean | null; needs?: string }>('perm-said', p => {
        const q = permRef.current;
        setDict(null);
        if (q && q.id === p.id && p.needs) setPermNeeds(n => n + 1);
        if (!q || q.id !== p.id || p.yes == null) return;
        const o = q.options.find(o => o.kind === (p.yes ? 'allow_once' : 'reject_once'));
        if (o || !p.yes) permAnswer.current(o?.optionId ?? null);
      }),
      on<{ id: unknown; yes: boolean }>('afar-allow', p => {
        const q = permRef.current;
        if (!q || q.wait || q.id !== p.id) return;
        const o = q.options.find(o => o.kind === (p.yes ? 'allow_once' : 'reject_once'));
        // (no "just this once" among them: the user looks at it here)
        if (o || !p.yes) permAnswer.current(o?.optionId ?? null);
      }),
      // a wait card that finished by itself (the user signed in) goes away
      on<{ id: unknown }>('acp-permission-done', p => {
        permWaits.current = permWaits.current.filter(x => x.id !== p.id);
        if (permRef.current?.id !== p.id) return;
        if (nextPerm()) return;
        if (permKeys.current) { permKeys.current = false; if (document.hasFocus()) leaveKeysRef.current(); }
      }),
      on<{ task: number; what: string[] } | null>('moon-undo', u => { undoRef.current = !!u; setUndoable(u); }),
      on<number | null>('moon-recipe', setRecipe),
      on<{ agent: string; state: string; detail?: string }>('acp-status', p => {
        if (p.state === 'starting' && finished.current) {
          // A turn begun somewhere else: start from a clean card instead of adding to the last one.
          clearTimeout(collapse.current);
          sp.current!.reset();
          answerRef.current = ''; finished.current = false;
          setSteps([]); setPlan([]); setAnswer(''); setLines([]); setErr(''); setPrompt('');
        }
        if (p.state === 'starting') { setPh('starting'); setStartNote(p.detail ?? ''); setPanel('agent'); }
        if (p.state === 'exited' && !finished.current) { setErr(T.exited); setPh('failed'); }
        // A turn this window did not start (or started before it was reopened) still ends cleanly.
        if (p.state === 'idle' && !finished.current) {
          setTimeout(() => {
            if (finished.current) return;
            finished.current = true;
            sp.current!.feed(answerRef.current, true);
            if (!sp.current!.speaking) { setPh(ph => (ph === 'idle' ? ph : 'done')); scheduleCollapse(); }
          }, 300);
        }
      }),
    ];
    // (a turn later: what the hooks below listen to is on its way then too)
    Promise.all(un).then(() => setTimeout(() => { invoke('notch_ready').catch(() => {}); settled(() => pill.current, !!notchGlass(getLook())).then(() => invoke('notch_drawn')).catch(() => {}); }), () => {});
    return () => { clearInterval(t); unkeep(); un.forEach(u => u.then(f => f())); s.dispose(); };
  }, []);

  useEffect(() => { if (dict?.state !== 'listening') return; const id = setInterval(() => setNow(new Date()), 250); return () => clearInterval(id); }, [dict?.state]);
  useEffect(() => { if (!tmr.length) return; const id = setInterval(() => setNow(new Date()), 1000); return () => clearInterval(id); }, [tmr.length]);
  // the session ended: what came meanwhile, the last one shown a little longer than usual
  useEffect(() => {
    if (focusOn || !waitMsgs.current.length) return;
    const list = waitMsgs.current;
    waitMsgs.current = [];
    setWaitN(0);
    const last = list[list.length - 1];
    setHeldMore(list.length - 1);
    cue('held');
    setMsg(last);
    clearTimeout(msgTimer.current);
    msgTimer.current = window.setTimeout(() => setMsg(x => (x?.id === last.id ? null : x)), 12000);
  }, [focusOn]);
  // A download that finished is named for ten seconds (long enough to be dragged away); one that finished before the notch looked, or long ago, is not.
  useEffect(() => {
    const f = dl?.finished;
    if (!f || f.at <= dlSeen.current) return;
    dlSeen.current = f.at;
    if (Date.now() - f.at > 15000) return;
    setDlDone(f.name);
    if (!presenting.current) cue('got');
    const t = setTimeout(() => setDlDone(''), 10000);
    return () => clearTimeout(t);
  }, [dl?.finished?.at]);
  // while one runs, a look every 5 s notices a MoonGet that went away without a word
  useEffect(() => { if (!dl?.active && !hogs?.hog) return; const id = setInterval(() => setDlTick(x => x + 1), 5000); return () => clearInterval(id); }, [dl?.active, !!hogs?.hog]);

  const scheduleCollapse = () => {
    clearTimeout(collapse.current);
    collapse.current = window.setTimeout(() => {
      // not while it is being read: the pointer on it keeps it open
      if (hoverRef.current || kbRef.current) return scheduleCollapse();
      if (!sp.current?.speaking) { setPh('idle'); setLines([]); }
    }, intro.current ? 60000 : undoRef.current ? 12000 : cardsRef.current ? 20000 : 7000);
  };

  const onUpdate = (u: AcpUpdate) => {
    switch (u.sessionUpdate) {
      case 'agent_message_chunk': {
        const t = (u as { content: { text?: string } }).content.text ?? '';
        answerRef.current += t;
        setAnswer(answerRef.current);
        sp.current!.feed(answerRef.current);
        setPh(p => (p === 'thinking' || p === 'working' || p === 'starting' ? 'speaking' : p));
        break;
      }
      case 'agent_message_reset':
        // the agent took back what it said (it claimed something it had not done)
        answerRef.current = '';
        setAnswer('');
        sp.current!.reset();
        break;
      case 'agent_thought_chunk':
        setPh(p => (p === 'starting' ? 'thinking' : p));
        break;
      case 'tool_call': {
        const c = u as Extract<AcpUpdate, { sessionUpdate: 'tool_call' }>;
        setSteps(ss => [...ss.filter(s => s.id !== c.toolCallId), { id: c.toolCallId, title: c.title, kind: c.kind ?? 'other', status: c.status ?? 'pending', detail: detailOf(c.content, c.locations), t: Date.now() }]);
        setPh('working');
        break;
      }
      case 'tool_call_update': {
        const c = u as Extract<AcpUpdate, { sessionUpdate: 'tool_call_update' }>;
        setSteps(ss => ss.map(s => (s.id === c.toolCallId ? { ...s, title: c.title ?? s.title, kind: c.kind ?? s.kind, status: c.status ?? s.status, detail: detailOf(c.content, c.locations) ?? s.detail } : s)));
        break;
      }
      case 'plan':
        setPlan((u as { entries: PlanEntry[] }).entries);
        break;
      case 'rich_block':
        setCards(c => addBlock(c, (u as unknown as { block: Block }).block));
        break;
    }
  };

  // the phone hears it when it asked, or when nobody is at the PC (afar.rs)
  const toPhone = (text: string, answer: string, failed = false) => { invoke('away_agent', { text: text.trim(), answer: answer.split('\n').map(plain).filter(Boolean).join('\n'), failed }).catch(() => {}); };
  const run = async (id: string, text: string, voice = false, files?: string[]) => {
    if (!id || !text.trim()) return;
    const seq = ++runSeq.current;
    voiceRun.current = voice;
    runAgent.current = id;
    barge(false);
    clearTimeout(collapse.current);
    sp.current!.reset();
    answerRef.current = ''; finished.current = false; followed.current = false;
    setAgent(id); setPrompt(text); setSteps([]); setPlan([]); setAnswer(''); setCards([]); setLines([]); dropPerms(); setErr(''); setTyping(false); setDraft(''); setUndoNote(''); setSayFull(false);
    setPh('thinking'); setPanel('agent');
    try {
      const stop = await api.prompt(id, text, files);
      if (seq !== runSeq.current) return;
      finished.current = true;
      sp.current!.feed(answerRef.current, true);
      if (stop === 'cancelled') { toPhone(text, T.stopped, true); setPh('done'); setErr(T.stopped); }
      else { toPhone(text, answerRef.current); deliver.current = true; cue('done'); if (!sp.current!.speaking) setPh('done'); }
      if (!sp.current!.speaking) scheduleCollapse();
    } catch (e) {
      if (seq !== runSeq.current) return;
      finished.current = true;
      toPhone(text, String(e), true);
      setErr(String(e)); setPh('failed'); scheduleCollapse();
    }
  };

  /** A follow-up or a comparison picked on a card goes to the agent that showed it. */
  const ask = (text: string) => run(runAgent.current || agent, text);
  /** A new request: what the one before still asked is answered with no, so nothing waits for it forever. */
  const dropPerms = () => {
    for (const p of [permRef.current, ...permWaits.current]) if (p) api.permission(p.agent, p.id, null);
    permWaits.current = []; permRef.current = null; setPerm(null);
  };
  // the same function for the life of the notch, calling the newest ask
  const askRef = useRef(ask);
  askRef.current = ask;
  const askNow = useMemo(() => (text: string) => askRef.current(text), []);
  const stop = () => { api.cancel(runAgent.current || agent); sp.current!.reset(); barge(false); };
  // answered, the keyboard goes back to where it was taken from: by the keyboard mode, or by the
  // card itself, which takes it so it can be answered with the keys. Clicked and left with the
  // notch, the next keys would go nowhere, and MoonAgent's next keys into the notch.
  const sayIt = perm?.phrase ? T.sayJob(perm.phrase) : T.sayYes;
  const answerPerm = (opt: string | null) => {
    permAns.current = perm?.options.find(o => o.optionId === opt)?.kind.startsWith('allow') ? 'ok' : 'no';
    if (perm) api.permission(perm.agent, perm.id, opt);
    if (nextPerm()) return;
    // only while the notch still has it: given to another app meanwhile, it stays there
    if (kbRef.current || (permKeys.current && document.hasFocus())) leaveKeys();
    permKeys.current = false;
  };
  // what is asked here can be answered on the phone too, and goes from it once it is answered
  permAnswer.current = answerPerm;
  useEffect(() => {
    if (!perm) return;
    invoke('afar_ask', { id: perm.id, title: perm.toolCall.title ?? '', detail: perm.toolCall.detail ?? null, wait: !!perm.wait }).catch(() => {});
    barge(false);
    setPermEars(false);
    setPermNeeds(0);
    let gone = false;
    invoke<boolean | null>('perm_open', { id: perm.id, title: perm.toolCall.title ?? '', wait: !!perm.wait, aloud: voiceRun.current && !finished.current, muted: sp.current!.muted }).then(on => { if (!gone) setPermEars(!!on); }, () => {});
    return () => { gone = true; invoke('afar_over', { id: perm.id }).catch(() => {}); invoke('perm_over', { id: perm.id }).catch(() => {}); };
  }, [perm]);
  const undo = () => {
    clearTimeout(collapse.current);
    setUndoable(null); undoRef.current = false;
    invoke<string>('moon_undo').then(setUndoNote, e => setUndoNote(String(e))).finally(scheduleCollapse);
  };
  /** Only the last of the changes; the rest stays and can be taken back after it. */
  const undoStep = () => { clearTimeout(collapse.current); invoke<string>('moon_undo', { step: true }).then(setUndoNote, e => setUndoNote(String(e))).finally(scheduleCollapse); };
  const [undoList, setUndoList] = useState(false);
  useEffect(() => { if (!undoable) setUndoList(false); }, [undoable]);
  const toggleMute = () => { const m = !muted; setMuted(m); sp.current!.muted = m; if (m) { api.stopSpeak(); barge(false); } };

  const active = ph !== 'idle' || typing;
  const [musicSeen, setMusicSeen] = useState(false);
  // With opening on hover turned off, turning the wheel over the notch opens it.
  const [rolled, setRolled] = useState(false);
  useEffect(() => { if (!hover) setRolled(false); }, [hover]);
  // Thrown away with the slingshot (fling.tsx) it stays away, except for what the user waits for
  const zoom = notchZoom(look.notchScale);
  const fxN = useLuna('notch'), fxV = useLuna('voice'), fx = useMemo(() => fxOf(look, fxN, fxV), [JSON.stringify(look.fx), fxN, fxV]);
  // how fast it opens and closes goes with the speed of its animations
  const spring = useMemo(() => { const s = springOf(look); return fx.speed === 1 ? s : { ...s, stiffness: s.stiffness * fx.speed ** 2, damping: s.damping * fx.speed }; }, [look.notchSpring, fx.speed]), dress = dressVars(look, paleNotch(look));
  const row = useRef<HTMLDivElement>(null), cords = useRef<SVGPathElement>(null);
  const waits = useWaits(), due = useDue();
  const fling = useFling({ on: look.fling !== false, low: atBottom(look.place), zoom, row, pill, cords, needed: !!perm || !!dict || !!calls.ring || !!due.d || live || kb || !!rang, pulled: () => { pulled.current = Date.now(); }, hover });
  flingRef.current = fling;
  const opens = (hover && !fling.flung && (look.hoverOpen || rolled)) || kb;
  const card = opens && musicSeen && look.music;
  const music = useMusic(look.music && look.lyrics);
  // taken out of the notch, the lyrics are in their own window and the notch shows the song's name again
  const lyrBox = useLyricBox(), lyrHere = look.lyrics && !lyrBox.on;
  // The open notch has panels for MoonAgent, the shelf and the weather, reached with the wheel; it
  // opens on the clock or the player again after a moment closed (on MoonAgent while it works).
  // Files dragged over it open the shelf.
  const [panel, setPanel] = useState<Panel>((kept.panel as Panel) ?? 'now');
  const pals = usePals();
  const hearing = useHearing();
  const list = panelsOf(look, pals.length > 0);
  const phone = usePhone();
  const filmed = useFilm(), over = useBeside(phone), replay = useReplay(), met = useMeet(), meets = met.since != null || !!met.work || !!met.failed;
  const news = useInbox(opens && panel === 'inbox');
  const push = useNudge(focusOn);
  const [palNote, setPalNote] = useState('');
  const toPal = (pal: string, paths: string[], words: string[] = []) => {
    const to = pals.find(p => p.id === pal), n = to?.name ?? '';
    setPanel('friends');
    sendTo(pal, paths, words).then(() => { cue('drop'); setPalNote(to?.on ? PN.gave(n) : paths.length ? PN.kept(n) : PN.later); }, e => setPalNote(palSay(e))).finally(() => window.setTimeout(() => setPalNote(''), 3200));
  };
  const shelf = useShelf(look.shelf, look.reach !== false, () => setPanel('shelf'), toPal);
  // Which tab the notch opens on next time: MoonAgent while it works; otherwise the last one seen,
  // the first one, or (the default) the one that fits: the player while a song plays, focus while
  // a focus session runs, else the first.
  const openOn = useRef<(p: Panel) => Panel>(p => p);
  openOn.current = p => {
    if (active) return 'agent';
    if (look.tabOpen === 'last') return list.includes(p) ? p : list[0];
    if (look.tabOpen === 'first') return list[0];
    if (music.track && look.music) return 'now';
    if (news.fresh && list.includes('inbox')) return 'inbox';
    if (tmr.some(t => !t.alarm) && list.includes('focus')) return 'focus';
    return list[0];
  };
  useEffect(() => { if (opens) return; const t = setTimeout(() => setPanel(p => openOn.current(p)), 700); return () => clearTimeout(t); }, [opens, active]);
  const pan = panel !== 'now' && list.includes(panel) ? panel : null;
  // (after it has opened, not while it moves)
  useEffect(() => { if (!opens) return; const t = setTimeout(() => warmTabs(list), 260); return () => clearTimeout(t); }, [opens]);
  // Which way the panels last moved: a new panel comes in from that side, so the wheel and the
  // arrow keys feel like moving along a row. 0 while closed: an opening notch lets its content down.
  const panIdx = list.indexOf(pan ?? 'now');
  const lastPan = useRef(panIdx);
  const slideDir = useRef(0);
  if (!opens) { slideDir.current = 0; lastPan.current = panIdx; }
  else if (panIdx !== lastPan.current) { slideDir.current = Math.sign(panIdx - lastPan.current); lastPan.current = panIdx; }
  // MoonAgent's card is one panel among the others while the notch is open, so the player, the
  // shelf and the weather stay a turn of the wheel away while it works; closed, it shows the work.
  const busy = active && (!opens || pan === 'agent');
  const recap = useRecap(look.recap !== false, focusOn);
  const [making, setMaking] = useState<Making>('');
  useEffect(() => { if (!opens || pan !== 'focus') setMaking(''); }, [opens, pan]);
  // an answer to the open question is heard on its card, where the question can still be read
  const hears = !!perm && !!dict?.agent;
  // An answer needs one line: the notch grows to the sides and shows it as it is said. What has to be answered, read as a whole or
  // looked at (a question, cards, what went wrong) and a card opened by hand need the card.
  const saying = look.notchSay !== 'card' && look.notch !== 'minimal' && ph !== 'idle' && ph !== 'failed' && !typing && !wide && !sayFull && !perm && !err && !cards.length && !intro.current && !petNear;
  const mode = hears ? 'agent' : dict ? 'dict' : calls.ring ? 'callin' : due.d && shelf.over === null && (!busy || due.d.until) ? 'due' : push.nudge && !busy && shelf.over === null ? 'nudge' : shelf.over !== null ? 'shelf' : busy ? (saying ? 'say' : 'agent') : msg ? 'msg' : recap.r ? 'recap' : upd ? 'upd' : vol && !card ? 'vol' : opens ? (pan ?? (card ? 'music' : 'peek')) : 'idle';
  // An empty message box closes again when the pointer leaves, instead of holding the card open.
  useEffect(() => {
    if (hover || kb || !typing || draft.trim() || ph !== 'idle') return;
    const t = setTimeout(() => setTyping(false), 1300);
    return () => clearTimeout(t);
  }, [hover, kb, typing, draft, ph]);
  const weather = useWeather(look.weather && (mode === 'weather' || mode === 'peek' || mode === 'idle'));
  useDayNight(look.weather);
  const stats = useStats(mode === 'sys');
  const petMood: Mood = rang ? 'alarm' : dict?.state === 'listening' || dict?.state === 'transcribing' ? 'listen' : ph === 'speaking' ? 'talk' : ph === 'thinking' || ph === 'working' || ph === 'starting' ? 'think' : hover ? 'happy' : 'idle';
  // the line being sung, for the resting pill; it wakes the notch only when a new line is due
  const idx = useLine(music.lines, music.track, look.music && lyrHere && mode === 'idle');
  const tint = useCoverTint(look.music ? music.cover : null, look.musicTint);
  // Step aside for a fullscreen game or video, unless something needs to be seen.
  // While a fullscreen game/video is in front (and fsHide is on), edge-peek never brings the
  // notch back, so moving the mouse to the top of the screen cannot open it or steal clicks.
  const copied = useShot();
  // For ordinary apps (hideApps), the pointer at the screen edge calls it back for a moment.
  // While MoonAgent sees the screen the notch stays, so that it always shows so.
  // (a MoonBrowser that fills the screen has its own notch there: this one steps aside for it as for a game, src-tauri/src/site.rs)
  const mine = !atBottom(look.place) && !look.taskbar && !fling.flung;
  useEffect(() => { invoke('site_mine', { on: mine }).catch(() => {}); }, [mine]);
  const fsHidden = (look.fsHide && fs) || (mine && front === 'site');
  const away = !fling.pulling && (fling.away || (mode === 'idle' && !live && (fsHidden || (!peekOn && !copied.shot && look.hideApps && !look.taskbar && look.place !== 'taskbar' && front !== 'desk'))));
  const nothing = ph === 'idle' && !talk && !draft.trim() && !muted && !waitN && !focusOn && !rang && !calls.call && filmed == null && met.since == null && !met.work && !upd && !dl?.active && !copied.shot && !kb && !hover;
  useDoze(away && !fling.pulling && nothing && !look.taskbar && look.place !== 'taskbar', fling.flung ? [] : look.hideApps ? ['desk'] : ['desk', 'app'], () => ({ later: updLater.current, hogs: hogHidden, flows: flowHidden, got: dlSeen.current, panel }),
    // seen and closed, with nothing in it that moves by itself: its picture can stand for it (the pet blinks, a song and a timer go on)
    !away && nothing && mode === 'idle' && !live && !docked && !petNear && !tmr.length && !(look.music && music.track?.playing) && !fling.pulling && !look.taskbar && look.place !== 'taskbar'
      ? { row, say: look.notch === 'minimal' || look.idleShow === 'moon' ? null : d => d.toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' }), most: look.weather ? 30 : 24 * 60, back: look.hideApps ? ['desk'] : look.fsHide === false ? ['desk', 'app', 'fs'] : ['desk', 'app'], low: atBottom(look.place) }
      : null);
  // changing how it looks calls it back, or the change could not be seen
  const wears = DRESS_KEYS.map(k => look[k]).join('|');
  const wore = useRef(wears);
  useEffect(() => { if (wore.current !== wears) { wore.current = wears; fling.back(); } }, [wears]);
  // called back over an app, it stays a moment before it steps aside again
  const wasFlung = useRef(fling.flung);
  useEffect(() => { if (wasFlung.current && !fling.flung) setPeekOn(true); wasFlung.current = fling.flung; }, [fling.flung]);
  useEffect(() => {
    if (!fsHidden) return;
    setPeekOn(false);
    setHover(false);
  }, [fsHidden]);
  // seeing left unused stops by itself; asking makes the notch hear of it
  useEffect(() => {
    if (!live) return;
    const id = window.setInterval(() => invoke<boolean>('live_get').then(setLiveState, () => {}), 60000);
    return () => clearInterval(id);
  }, [live]);
  useEffect(() => {
    if (!peekOn || hover) return;
    const t = setTimeout(() => setPeekOn(false), 1800);
    return () => clearTimeout(t);
  }, [peekOn, hover]);
  /**
   * The wheel over the notch: it goes from panel to panel (now, Moon, shelf, weather); over the
   * player's progress bar it turns the volume; a conversation that can still scroll scrolls first.
   */
  const spin = useRef({ sum: 0, t: 0 });
  const scrolled = useRef(0);
  const wheel = (e: React.WheelEvent) => {
    // a touchpad's sideways swipe turns the tabs too
    const dy = e.deltaY || e.deltaX;
    if (!dy) return;
    const target = e.target as HTMLElement;
    const t = Date.now();
    // a conversation or list that scrolls takes the wheel; one that has just run into its end keeps
    // it until the wheel rests, so a scroll does not carry on into the next panel
    if (scrollsFirst(target, e.currentTarget as HTMLElement, e.deltaY)) { scrolled.current = t; return; }
    if (t - scrolled.current < 500) { scrolled.current = t; return; }
    if (look.wheel && (mode === 'vol' || target.closest('.mslot'))) {
      if (t - lastWheel.current < 45) return; // a touchpad sends a stream of tiny steps
      lastWheel.current = t;
      volumeBy(e.deltaY < 0 ? 2 : -2);
      return;
    }
    if (!['idle', 'peek', 'music', 'shelf', 'weather', 'sys', 'agent', 'clip', 'focus', 'inbox', 'friends', 'loads'].includes(mode) || shelf.over !== null) return;
    if (!opens) { setRolled(true); return; }
    // One panel per notch of a mouse wheel; a touchpad's small steps add up to one.
    const s = spin.current;
    if (t - s.t > 220) s.sum = 0;
    s.t = t;
    s.sum += e.deltaMode === 1 ? dy * 16 : dy;
    if (Math.abs(s.sum) < 50 || t - lastWheel.current < 260) return;
    const dir = Math.sign(s.sum);
    s.sum = 0;
    lastWheel.current = t;
    step(dir);
  };
  /** One panel to the left or the right: a turn of the wheel, or ← → with the keyboard. */
  const step = (dir: number) => {
    const i = Math.max(0, list.indexOf(pan ?? 'now'));
    goTo(list[Math.min(list.length - 1, Math.max(0, i + dir))]);
  };
  /** Straight to a panel: a click on its tab. */
  const goTo = (p: Panel) => {
    const from = pan ?? 'now';
    if (p === from) return;
    if (hover && lastBox.current) {
      const [l, t, r, b] = lastBox.current;
      const k = held.current ?? [l, t, r, b];
      held.current = [Math.min(l, k[0]), Math.min(t, k[1]), Math.max(r, k[2]), Math.max(b, k[3])];
    }
    setPanel(p);
    if (from === 'agent') leaveAgent();
  };
  const volumeBy = (delta: number) => {
    invoke<{ volume: number; muted: boolean }>('volume_step', { delta }).then(s => {
      setVol({ v: s.volume, muted: s.muted });
      volLater(1400);
    }, () => {});
  };
  /**
   * Turning away from MoonAgent's panel puts the message box away (what was typed stays for next
   * time) and lets a finished answer go: it is in the history on the Moon panel, and it would
   * otherwise come back over the notch when the pointer leaves.
   */
  const leaveAgent = () => {
    setTyping(false);
    setWide(false);
    if (ph === 'done' || ph === 'failed') { clearTimeout(collapse.current); setPh('idle'); setLines([]); }
  };
  // The volume bar fades a moment after the wheel stops, but not while the pointer is on it.
  const volHeld = useRef(false);
  const volLater = (ms: number) => {
    clearTimeout(volTimer.current);
    if (!volHeld.current) volTimer.current = window.setTimeout(() => setVol(null), ms);
  };
  // Dragging sends at most one change at a time and then the latest value, not one per mouse move.
  const volSend = useRef({ busy: false, want: -1 });
  const volCtl = {
    hold: (on: boolean) => { volHeld.current = on; volLater(1100); },
    set: (v: number) => {
      setVol({ v, muted: false });
      const q = volSend.current;
      q.want = v;
      if (q.busy) return;
      const go = () => {
        const w = q.want;
        q.want = -1;
        q.busy = true;
        // what Windows reports back wins once the drag settles: at 0 it may still be muted
        invoke<{ volume: number; muted: boolean }>('volume_set', { percent: w })
          .then(s => { if (q.want < 0) setVol(o => o && { v: s.volume, muted: s.muted }); }, () => {})
          .finally(() => { q.busy = false; if (q.want >= 0) go(); });
      };
      go();
    },
  };
  useEffect(() => setMusicSeen(!!music.track), [music.track]);
  useEffect(() => { invoke('notch_place', { place: look.place }).catch(() => {}); }, [look.place]);

  // The whole conversation, while the card is wide (and the last of it on the resting Moon panel):
  // the same one whichever agent answers.
  const ended = ph === 'done' || ph === 'failed' || ph === 'idle';
  const resting = mode === 'agent' && ph === 'idle';
  useEffect(() => {
    if (!wide && !resting) return;
    invoke<Said[]>('moon_history').then(setHist, () => {});
  }, [wide, resting, agent, ended, chatsRev]);
  useEffect(() => { if (mode !== 'agent' && wideRef.current) setWide(false); }, [mode]);
  // It stays at the newest line unless scrolled up to read an older one.
  useLayoutEffect(() => {
    const el = chatRef.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [wide, hist, answer, cards, steps, plan, perm, err, undoable, recipe, undoNote]);
  // The turn on screen is drawn live below the history, so the history leaves it out.
  const idle = ph === 'idle';
  const tasks = useTasks(look.taskbar === true);
  const past = useMemo(() => {
    const want = prompt.trim();
    if (idle || !want) return hist;
    for (let i = hist.length - 1; i >= Math.max(0, hist.length - 3); i--) if (hist[i].role === 'user' && hist[i].text.endsWith(want)) return hist.slice(0, i);
    return hist;
  }, [hist, prompt, idle]);
  const pullOut = () => { pulled.current = Date.now(); invoke('pet_undock').catch(() => {}); };
  const playing = look.music && !!music.track?.playing && mode === 'idle';
  const lyrFull = lyrHere && (music.lines.length > 0 || !!music.lyr?.plain);
  const sung = lyrHere && idx >= 0 ? music.lines[idx].text || '♪' : lyrHere && music.cap ? music.cap : null;
  const updAt = upd?.model ? mdlAt : updProg;
  const holdUpd = (on: boolean) => { clearTimeout(updTimer.current); if (!on && updAt == null) updTimer.current = window.setTimeout(() => setUpd(null), 6000); };
  const updLaterNow = () => { if (upd) updLater.current = upd.version; clearTimeout(updTimer.current); setUpd(null); };
  const updNow = () => {
    clearTimeout(updTimer.current); setUpdErr('');
    if (upd?.model) {
      bringing.current = true; setMdlAt(0);
      invoke('mind_look').then(() => { setMdlAt(2); updTimer.current = window.setTimeout(() => { setUpd(x => (x?.model ? null : x)); setMdlAt(null); }, 3500); }, e => { setMdlAt(null); setUpdErr(String(e)); }).finally(() => { bringing.current = false; });
      return;
    }
    invoke('update_install').catch(e => setUpdErr(String(e)));
  };
  const ans = useAnswer(msg, how => { if (how === 'reply') { msgKeys.current = false; deliver.current = true; } setTimeout(() => { setMsg(null); if (kbRef.current) leaveKeysRef.current(); }, how === 'reply' ? 1400 : 700); });
  const busyMsg = useRef(false);
  busyMsg.current = !!msg && (!!ans.text || ans.state === 'sending' || !!msg.kind);
  const holdMsg = (on: boolean) => { clearTimeout(msgTimer.current); if (!on && !ans.text && !ans.thinking && !msg?.kind) msgTimer.current = window.setTimeout(() => setMsg(null), 4000); };
  // a card closed or gone by itself gives the keyboard back; after a reply was sent the chat app
  // already has it
  useEffect(() => {
    if (msg || !msgKeys.current) return;
    msgKeys.current = false;
    if (!kbRef.current && document.hasFocus()) leaveKeysRef.current();
  }, [msg]);
  /** The box of a message in the list takes the keyboard, and the notch stays open while it is written in. */
  const inboxKeys = () => { if (!kbRef.current) { keepTab.current = true; setKb(true); } api.notchFocus(); };

  // Liquid: opening pulls drops in from the sides; closing after a delivery lets a drop fall from the edge.
  const goo = useRef<SVGGElement>(null);
  const was = useRef(mode);
  useEffect(() => {
    const from = was.current;
    was.current = mode;
    const g = goo.current, el = pill.current;
    if (from === mode || reduce === 'always' || !g || !el) return;
    const big = (m: string) => m === 'dict' || m === 'msg' || m === 'recap' || m === 'due' || m === 'callin' || m === 'upd' || m === 'agent' || m === 'music' || m === 'shelf' || m === 'weather' || m === 'sys' || m === 'clip' || m === 'focus' || m === 'inbox' || m === 'friends' || m === 'loads' || m === 'nudge';
    // the notch's size setting zooms the page: what is measured is in the window's pixels, what is drawn in the page's
    const z = notchZoom(look.notchScale);
    const box = () => { const r = el.getBoundingClientRect(); return new DOMRect(r.x / z, r.y / z, r.width / z, r.height / z); };
    // Not el.style.borderRadius: while the pill springs, Motion rewrites it as percentages of the
    // new size, and read as pixels that drew the body with square corners poking out.
    const radius = cornerOf(mode, look.notchRadius);
    const fill = solidFill(el);
    if (!fill) return;
    if (big(from) && !big(mode)) {
      const handed = deliver.current;
      deliver.current = false;
      return !handed || atBottom(look.place) ? undefined : release(g, box, fill, getComputedStyle(el).getPropertyValue('--acc').trim() || '#E5383B', radius);
    }
    if (!big(from) && big(mode)) return gather(g, box, fill, radius);
  }, [mode]);

  // The size setting: the whole notch, resting and open, drawn larger or smaller.
  useLayoutEffect(() => {
    document.documentElement.style.zoom = String(notchZoom(look.notchScale));
  }, [look.notchScale]);

  // Its size follows what it shows, in real pixels (grow.ts).
  useLayoutEffect(() => {
    if (!pill.current || !pin.current) return;
    const g = (grow.current = new Grow(pill.current, pin.current));
    g.told = () => reportHit.current();
    g.drawn = () => { if (pill.current) follow(pill.current, () => glassBox.current(pill.current!)); };
    return g.follow();
  }, []);
  useLayoutEffect(() => {
    const g = grow.current;
    if (!g) return;
    g.set = { spring, still: reduce === 'always', px: 1 / (zoom * (devicePixelRatio || 1)), low: atBottom(look.place), topTabs: look.tabsPlace === 'top' };
    g.go();
  }, [mode, wide, lyrBig, reduce, zoom, look.place, look.tabsPlace, look.notchSpring, look.notch]);

  // Tell Rust where the pill is, so clicks elsewhere fall through to the desktop. The size it is
  // going to is used, not the one it is drawn at: while it grows, the first frame would report the
  // old, smaller size and leave its buttons unclickable.
  // While the notch is away nothing of it takes clicks.
  useLayoutEffect(() => {
    const el = pill.current;
    if (!el) return;
    const report = () => {
      // held by the slingshot the whole window is its own; thrown away only the grip at the edge is
      if (fling.pulling || fling.grip || away) api.notchBeside(0, 0, 0, 0);
      const isles = [...(el.parentElement?.querySelectorAll<HTMLElement>(':scope > .tside > .tisle, :scope > .split') ?? [])];
      if (fling.pulling || fling.grip || away) { api.notchIsles([]); lay(el, isles, notchGlass(look), null); }
      if (fling.pulling) return api.notchHit(0, 0, innerWidth, innerHeight);
      if (fling.grip) return api.notchHit(innerWidth / 2 - 56, atBottom(look.place) ? innerHeight - 20 : 0, 112, 20);
      if (away) return api.notchHit(-1000, -1000, 0, 0);
      // (offsets are in the page's own pixels; the notch's size setting zooms the page, so they are scaled to the window's)
      const z = notchZoom(look.notchScale);
      const box = (e: HTMLElement) => {
        let x = 0, y = 0;
        for (let n: HTMLElement | null = e; n; n = n.offsetParent as HTMLElement | null) { x += n.offsetLeft; y += n.offsetTop; }
        return [x * z, y * z, (x + e.offsetWidth) * z, (y + e.offsetHeight) * z];
      };
      // flush with the edge of the screen the corners there are square: the glass goes on past it
      const under = ([l, t, r, b]: number[], h: number): Lain => {
        const c = getComputedStyle(el), rd = Math.min(parseFloat(atBottom(look.place) ? c.borderTopLeftRadius : c.borderBottomLeftRadius) || 0, h / 2) * z, over = look.place === 'top' ? rd : 0;
        return [l, t - over, r - l, b - t + over, rd];
      };
      const isleBoxes = () => isles.map(i => { const [a, y1, x2, y2] = box(i); return [a, y1, x2 - a, y2 - y1] as const; });
      // (an island grows away from the notch while the notch grows: it is where it is drawn)
      const stuff = (b: Lain): Lain[] => [b, ...isleBoxes().map(([x, y, w, h], n): Lain => { const over = look.place === 'top' ? 12 * z : 0; return [x, y - over, w, h + over, look.place === 'top' ? 12 * z : Math.min(parseFloat(getComputedStyle(isles[n]).borderTopLeftRadius) || 0, 16) * z]; })];
      glassBox.current = e => stuff(under(box(e), e.offsetHeight));
      let [pl, pt, pr, pb] = box(el);
      const aim = grow.current?.aim, low = atBottom(look.place);
      // (it stays where its middle and its edge at the screen are)
      const dw = aim ? ((aim.w - el.offsetWidth) / 2) * z : 0, dh = aim ? (aim.h - el.offsetHeight) * z : 0;
      pl -= dw; pr += dw;
      if (low) pt -= dh; else pb += dh;
      const h = aim?.h ?? el.offsetHeight;
      if (h > 0) setPillH(prev => (Math.abs(prev - h) > 2 ? h : prev));
      // the call's island goes along at its other side
      const il = isleRef.current;
      if (il) { const [a, y1, x2, y2] = box(il); api.notchBeside(a - dw, y1, x2 - a, y2 - y1); } else api.notchBeside(0, 0, 0, 0);
      const sd = sideRef.current;
      let l = pl, t = pt, r = pr, b = pb;
      if (sd) {
        const [sl, st, sr, sb] = box(sd);
        l = Math.min(l, sl + dw); t = Math.min(t, low ? st - dh : st); r = Math.max(r, sr + dw); b = Math.max(b, low ? sb : sb + dh);
      }
      // the taskbar's islands (and any open tray/preview popovers) take clicks too
      const mid = (pl + pr) / 2;
      const pops = [...(el.parentElement?.querySelectorAll<HTMLElement>('.traypop, .tpop') ?? [])].map(p => {
        const [a, y1, x2, y2] = box(p);
        return [a, y1, x2 - a, y2 - y1] as const;
      });
      const aimed = [...isleBoxes().map(([x, y, w, h]) => [x + w / 2 < mid ? x - dw : x + dw, y, w, h] as const), ...pops];
      api.notchIsles(aimed);
      lastBox.current = [l, t, r, b];
      lay(el, isles, notchGlass(look), 'growing' in el.dataset ? glassBox.current(el) : stuff(under([pl, pt, pr, pb], h)));
      const k = held.current;
      if (k) api.notchHit(Math.min(l, k[0]), Math.min(t, k[1]), Math.max(r, k[2]) - Math.min(l, k[0]), Math.max(b, k[3]) - Math.min(t, k[1]));
      else api.notchHit(l, t, r - l, b - t);
    };
    reportHit.current = report;
    report();
    const onHit = () => report();
    window.addEventListener('fm-notch-hit', onHit);
    const around = [sideRef.current, isleRef.current, ...(el.parentElement?.querySelectorAll<HTMLElement>(':scope > .tside') ?? [])].filter(e => !!e);
    const ro = around.length ? new ResizeObserver(report) : null;
    around.forEach(e => ro?.observe(e));
    return () => { window.removeEventListener('fm-notch-hit', onHit); ro?.disconnect(); };
  }, [away, look.taskbar, look.notchScale, look.place, look.tabsPlace, mode, petNear, opens, !!calls.call && !!desk, fling.pulling, fling.grip, look.notch, look.material, look.finish, look.stone]);

  /** The keyboard goes back to the window that had it; the notch closes as when the pointer leaves. */
  const leaveKeys = () => {
    setKb(false);
    (document.activeElement as HTMLElement | null)?.blur?.();
    api.notchLeave().catch(() => {});
  };
  leaveKeysRef.current = leaveKeys;
  /**
   * Keys while the notch has the keyboard: ← → move between the panels, Esc gives the keyboard
   * back. On the player Space plays and pauses, Ctrl+← → skip, ↑ ↓ change the volume and L shows
   * all the lyrics; on the clock or MoonAgent's panel typing starts a message, and Ctrl+Z undoes the last task; on
   * the weather asking for a place typing goes into its box. Tab walks
   * the buttons, and in a question card ← → move between its answers.
   */
  const keyboard = (e: KeyboardEvent) => {
    const el = e.target as HTMLElement;
    const field = !!el.closest?.('input,textarea,select');
    if (e.key === 'Escape') {
      e.preventDefault();
      if (msg && mode === 'msg') setMsg(null);
      if (mode === 'recap') recap.close();
      if (mode === 'due') due.stop();
      if (!draft.trim()) setTyping(false);
      leaveKeys();
      return;
    }
    if (field) return;
    const plain = !e.ctrlKey && !e.altKey && !e.metaKey;
    const side = e.key === 'ArrowLeft' ? -1 : e.key === 'ArrowRight' ? 1 : 0;
    const card = el.closest?.('.perm');
    if (card && side) {
      e.preventDefault();
      const bs = [...card.querySelectorAll<HTMLButtonElement>('button')];
      bs[(bs.indexOf(el as HTMLButtonElement) + side + bs.length) % bs.length]?.focus();
      return;
    }
    if (plain && side) { e.preventDefault(); step(side); return; }
    // 1…9 go straight to a tab, in the order the pager shows them
    if (plain && opens && /^[1-9]$/.test(e.key) && list[+e.key - 1]) { e.preventDefault(); goTo(list[+e.key - 1]); return; }
    if (mode === 'music') {
      if (e.key === ' ' && el.tagName !== 'BUTTON') { e.preventDefault(); mediaControl('play-pause'); return; }
      if (e.ctrlKey && side) { e.preventDefault(); mediaControl(side < 0 ? 'previous' : 'next'); return; }
      if ((e.key === 'ArrowUp' || e.key === 'ArrowDown') && !e.altKey) { e.preventDefault(); volumeBy(e.key === 'ArrowUp' ? 2 : -2); return; }
      if (plain && e.key.toLowerCase() === 'l' && lyrFull) { e.preventDefault(); setLyrBig(!lyrBig); return; }
    }
    if (mode === 'agent' || mode === 'say' || mode === 'peek') {
      if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'z' && undoable && ended) { e.preventDefault(); undo(); return; }
      if (e.key === 'Enter' && el.tagName !== 'BUTTON') { e.preventDefault(); openInput(); return; }
      if (plain && e.key.length === 1 && e.key !== ' ' && agents.length) { e.preventDefault(); setDraft(d => d + e.key); openInput(); return; }
    }
    if (mode === 'weather' && plain && e.key.length === 1 && e.key !== ' ') {
      // focused now, the box gets this key too
      pill.current?.querySelector<HTMLInputElement>('.wedit input')?.focus();
    }
  };
  const onKey = (e: KeyboardEvent) => {
    if (composing(e)) return;
    if (e.key === 'Escape' && wideRef.current) return setWide(false);
    if (e.key === 'Escape' && mode === 'music' && lyrBig && lyrFull) return setLyrBig(false);
    if (kbRef.current) return keyboard(e);
    if (e.key === 'Escape') { setTalk(false); if (ph !== 'idle' && ph !== 'done' && ph !== 'failed') stop(); else { setTyping(false); setPh('idle'); setMsg(null); setPanel('now'); sp.current!.reset(); } }
  };
  const keyRef = useRef(onKey);
  keyRef.current = onKey;
  useEffect(() => {
    const k = (e: KeyboardEvent) => keyRef.current(e);
    // a click somewhere else, or Alt+Tab, takes the keyboard away
    const blur = () => { if (kbRef.current) setKb(false); };
    window.addEventListener('keydown', k);
    window.addEventListener('blur', blur);
    return () => { window.removeEventListener('keydown', k); window.removeEventListener('blur', blur); };
  }, []);
  // Taking the keyboard opens the panel that matters: a message to answer, a question, otherwise
  // the tab the opening rule picks (the work in progress, the player, a running focus session…).
  useEffect(() => {
    if (!kb) { keepTab.current = false; return; }
    if (keepTab.current) return;
    if (msg && replyRef.current) { replyRef.current.focus(); return; }
    setPanel(p => (perm ? 'agent' : openOn.current(p)));
  }, [kb]);
  // In keyboard mode a question takes the keyboard too, with the focus on the answer that changes
  // nothing: a stray Enter typed into another app cannot allow anything.
  useEffect(() => {
    if (!perm || !look.keys) return;
    setKb(true);
    const id = requestAnimationFrame(() => pill.current?.querySelector<HTMLButtonElement>('.perm button.no')?.focus());
    return () => cancelAnimationFrame(id);
  }, [perm, look.keys]);

  const openInput = () => { setTyping(true); setPanel('agent'); api.notchFocus(); invoke(agent === 'moon' ? 'moon_warm' : 'voice_warm').catch(() => {}); requestAnimationFrame(() => inputRef.current?.focus()); };
  /** The docked pet, for whichever card the notch shows. */
  const petAt = (size: number) => (docked ? <Grab out={pullOut}><NotchPet mood={petMood} size={size} pet={packPet} /></Grab> : null);
  // a notch of grain: its light blooms as it opens, follows the voice, and flows while an answer or a song is on
  const wide0 = mode !== 'idle' && mode !== 'vol';
  const opened = useRef(false);
  useEffect(() => { if (wide0 || opened.current) stir(pill.current, wide0 ? 'open' : 'close'); opened.current = wide0; }, [wide0]);
  const heard = mode === 'dict' && dict?.state === 'listening' ? 0.2 + 0.8 * Math.min(1, levels[levels.length - 1] ?? 0) : mode === 'dict' && dict?.state === 'transcribing' ? 0.5 : (mode === 'agent' || mode === 'say') && (ph === 'thinking' || ph === 'starting') ? 0.45 : mode === 'music' && playing ? 0.22 : 0;
  useEffect(() => { stir(pill.current, heard); }, [heard]);
  // (beside the notch the taskbar's islands stand: its tabs go inside)
  const sideTabs = look.tabsPlace === 'side' && !look.taskbar;
  const topTabs = look.tabsPlace === 'top';
  const sideShape: 'icons' | 'col' = pillH < list.length * 28 + 32 ? 'icons' : 'col';
  // the board the tabs are arranged on; it goes with the notch
  const [board, setBoard] = useState<{ at?: Panel } | null>(null);
  useEffect(() => { if (mode === 'idle') setBoard(null); }, [mode]);
  const pagerOn = !petNear && (mode === 'peek' || mode === 'music' || (mode === 'shelf' && shelf.over === null) || mode === 'weather' || mode === 'sys' || mode === 'clip' || mode === 'focus' || mode === 'inbox' || mode === 'friends' || mode === 'loads' || (mode === 'agent' && opens));
  const [awake, setAwake] = useAwake(), uses = useUses();
  const boardOn = pagerOn && board && <TabBoard key={board.at ?? ''} look={look} at={board.at} close={() => setBoard(null)} />;
  const pager = pagerOn && <Pager look={look} arrange={at => setBoard(b => (b && !at ? null : { at }))} panel={pan ?? 'now'} list={list} music={!!card} count={shelf.items.length} fresh={news.fresh} waves={pals.reduce((n, p) => n + p.unread + p.fresh, 0)} busy={ph !== 'idle' && ph !== 'done' && ph !== 'failed'} keys={kb} side={sideTabs ? sideShape : false} top={topTabs} pick={goTo} />;
  const toggleEars = (e: React.MouseEvent) => { e.stopPropagation(); setEars(!ears); invoke<boolean>('wake_toggle').then(setEars, () => setEars(ears)); };
  const name = agents.find(a => a.id === agent)?.name ?? agent;
  const label = { idle: '', starting: startNote || T.starting, thinking: T.thinking, working: T.working, speaking: T.speaking, done: T.done, failed: T.failed }[ph];
  const shown = wide ? steps : steps.slice(-5);
  const hidden = steps.length - shown.length;
  /** The step under way, for the one line. */
  const now1 = ph === 'working' ? [...steps].reverse().find(s => s.status === 'in_progress' || s.status === 'pending') : undefined;
  const p = phase();
  const next = tmr.length ? tmr.reduce((a, b) => (a.ends < b.ends ? a : b)) : null;
  const nowMs = Date.now();
  // A download that says it runs but was not written for 15 s was left by a MoonGet that is gone (it writes every 5 s).
  const dlLive = dl && dl.active > 0 && nowMs - dl.at < 15000 ? dl : null;
  const dlPart = dlLive && dlLive.total > 0 ? Math.min(1, dlLive.done / dlLive.total) : null;
  const dlSpeed = dlLive ? `${(dlLive.speed / 1048576).toFixed(1)} ${T.mbps}` : '';
  // MoonTask writes it again every 30 s while it lasts: one older than 90 s was left by a MoonTask that is gone
  // presenting: the screen is the audience's; a busy program waits for the session's end
  const hogNow = !(focusOn && kind === 'present') && hogs?.hog && nowMs - hogs.at < 90000 && !hogHidden.includes(hogs.hog.pid) ? hogs.hog : null;
  const hogName = hogNow ? hogNow.name.replace(/\.exe$/i, '') : '';
  // told of for the memory it holds, or for the processor it keeps busy
  const hogPart = hogNow ? pct(hogNow.mem ?? hogNow.cpu) : '', hogTip = hogNow ? (hogNow.mem ? T.hogMemTip : T.hogTip)(hogName, hogPart) : '', hogSays = hogNow?.mem ? T.hogMem(hogPart) : T.hogBusy(hogPart);
  const closeHog = () => {
    if (!hogNow || hogState === 'closing') return;
    const { pid, name } = hogNow, force = hogState === 'still';
    setHogState('closing');
    invoke<string>('hog_close', { pid, name, force }).then(r => {
      if (r === 'still') { setHogState('still'); return; }
      setHogHidden(h => [...h, pid]); setHogState('');
    }, () => setHogState(''));
  };
  const quietHog = () => { if (!hogNow) return; invoke('hog_quiet', { name: hogNow.name }).catch(() => {}); setHogHidden(h => [...h, hogNow.pid]); setHogState(''); };
  const hogChip = hogNow ? <span className="tmr hogc" title={hogTip}><Ic n="pulse" sw={2} size={12} /><span className="dlt">{hogName}</span><em>{hogPart}</em></span> : null;
  const hogCard = hogNow ? (
    <span className="hogcard" role="group" aria-label={hogTip}>
      <Ic n="pulse" sw={2} size={14} />
      <span className="hc-t"><b>{hogName}</b><small>{hogState === 'still' ? T.hogStill : hogSays}</small></span>
      <button className="hc-go" disabled={hogState === 'closing'} onClick={closeHog}>{hogState === 'closing' ? T.hogClosing : hogState === 'still' ? T.hogForce : T.hogClose}</button>
      <button className="hc-no" onClick={quietHog}>{T.hogLeave}</button>
    </span>
  ) : null;
  // Ay Akışı: the latest thing a family app was doing, while nothing more pressing (a busy program, a download) is in the tray
  const flowNow = !hogNow && !dlDone && !dlLive ? flows.find(f => !flowHidden.includes(f.app + f.at)) ?? null : null;
  const goOn = (f: Flow) => { invoke('flow_open', { app: f.app }).catch(() => {}); setFlowHidden(h => [...h, f.app + f.at]); };
  const flowCard = flowNow ? (
    <span className="hogcard flowcard" role="group" title={T.flowTip(flowNow.name, flowNow.sub || flowNow.title)}>
      <Ic n={(FLOW_ICON[flowNow.app] ?? 'app') as never} sw={2} size={14} />
      <span className="hc-t"><b>{flowNow.title}</b><small>{T.flowAgo(flowNow.name, ago(nowMs - flowNow.at, L === 'tr'))}</small></span>
      <button className="hc-go" onClick={() => goOn(flowNow)}>{T.flowGo}</button>
      <button className="hc-no" aria-label={T.flowNo} title={T.flowNo} onClick={() => setFlowHidden(h => [...h, flowNow.app + flowNow.at])}><Ic n="x" sw={2.2} size={11} /></button>
    </span>
  ) : null;
  const toLoads = () => { if (look.loads !== false) setPanel('loads'); else invoke('family_open', { id: 'moonget' }).catch(() => {}); };
  const dlOut = useDragOut(dlDone ? dl?.finished?.path : null);
  // with a song in the resting notch the timer stands beside it, and with either of them the download does
  const canSplit = look.split !== false && mode === 'idle' && !petNear && !away && !calls.call && !look.taskbar && look.notch !== 'minimal';
  const split = !canSplit ? null : playing && (rang || next) ? 'timer' : (playing || rang || next) && (dlDone || dlLive) ? 'dl' : null;
  // where it stands takes clicks, also once it has come to rest or is gone
  useLayoutEffect(() => { reportHit.current(); }, [split]);
  const dlChip = ((!rang && !next) || split === 'dl') && (dlDone || dlLive) ? (
    <span
      className={'tmr dl' + (dlDone ? ' got' : '') + (dlOut.on ? ' drags' : '')}
      {...dlOut.does}
      role="button"
      tabIndex={0}
      style={dlOut.on ? undefined : { cursor: 'pointer' }}
      title={dlDone ? `${T.downloaded}: ${dlDone}` : dlSpeed}
      onClick={e => { e.stopPropagation(); toLoads(); }}
      onKeyDown={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); e.stopPropagation(); toLoads(); } }}
    >
      {dlDone ? <Ic n="check" sw={2.4} size={12} /> : <PartRing part={dlPart ?? 0} spin={dlPart == null} />}
      <span className="dlt">{dlDone || (dlPart == null ? `${T.downloading} · ${dlSpeed}` : `${pct(Math.floor(dlPart * 100))} · ${dlSpeed}`)}</span>
      {!dlDone && dlLive && dlLive.active > 1 && <em>×{dlLive.active}</em>}
    </span>
  ) : null;
  const tmrChip = (rang || next) && <span className={'tmr' + (rang ? ' rang' : '')}>{rang || !next ? <Ic n="timer" sw={2} size={12} /> : <TimerRing t={next} now={nowMs} />}{rang || until(next!, nowMs)}{focusOn && waitN > 0 && <em className="held" title={T.heldTip(waitN)}>+{waitN}</em>}</span>;
  /** Resting with nothing to show but the moon. */
  const bare = mode === 'idle' && !playing && !rang && !next && filmed == null && !meets && !replay && !over && look.idleShow === 'moon';

  return (
    // Motion measures in the window's pixels and moves in the page's; unscaled, the notch jumped off its place while it opened
    <MotionConfig reducedMotion={reduce} transformPagePoint={pt => ({ x: pt.x / zoom, y: pt.y / zoom })}>
    <div className={'stage' + (away ? ' away' : '') + (fling.flung && !fling.pulling ? ' flung' : '') + (fling.pulling ? ' pulling' : '') + (atBottom(look.place) ? ' low' : '')}>
      <svg className="goo" aria-hidden="true">
        <defs><filter id="goo" x="-30%" y="-60%" width="160%" height="260%"><feGaussianBlur stdDeviation="4" /><feColorMatrix values="1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  0 0 0 18 -7" /></filter></defs>
        <g ref={goo} filter="url(#goo)" />
      </svg>
      <svg className="cords" aria-hidden="true"><path ref={cords} /></svg>
      {fling.grip && <button className="fgrip" onPointerDown={fling.gripDown} onClick={e => { if (e.detail === 0) fling.back(); }} title={T.flingBack} aria-label={T.flingBack}><i /></button>}
      <div className="notch-row" ref={row} style={fx.speed === 1 ? undefined : { ['--fxs' as string]: 1 / fx.speed }}>
      <FxLayer fx={fx} pill={pill} song={music.track?.title ?? ''} playing={look.music && !!music.track?.playing && (mode === 'idle' || mode === 'peek' || mode === 'music')} voice={levels[levels.length - 1] ?? 0} listening={mode === 'dict' && dict?.state === 'listening'} idle={mode === 'idle'} away={away} place={look.place === 'taskbar' ? 'bottom' : look.place} tint={tint} />
      <div
        ref={pill}
        data-slide={slideDir.current}
        data-fxo={fx.open === 'today' ? undefined : fx.open}
        data-fxt={fx.turn === 'today' ? undefined : fx.turn}
        className={'pill ' + mode + (mode === 'agent' && ph !== 'idle' ? ' ' + ph : '') + (playing ? ' playing' : '') + (bare ? ' bare' : '') + (tint && (playing || mode === 'music') ? ' tinted' : '') + (mode === 'agent' && wide ? ' wide' : '') + (live ? ' seeing' : '') + (mode === 'music' && lyrBig && lyrFull ? ' lbig' : '') + (petNear ? ' petnear' : '')}
        onPointerDown={fling.down}
        onClick={() => { if ((mode === 'idle' || mode === 'peek') && Date.now() - pulled.current > 600) openInput(); }}
        onWheel={wheel}
        style={{ borderRadius: cornerOf(mode, look.notchRadius), ...dress, ...(tint ? { ['--mc' as string]: tint } : spaceInfo?.stone ? { ['--mc' as string]: spaceInfo.stone } : {}) }}
      >
        <span className="silkn" aria-hidden="true"><i /></span>
        <i className={decoClass(look)} />
        <div className="pin" ref={pin}>
        {mode === 'dict' && dict && (
      <motion.div className={'dict ' + dict.state + (dict.agent ? ' toagent' : '') + (dictText || dict.state === 'error' ? ' has-text' : '')} key="dict" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.16 }}>
            <div className="drow">
              {petAt(20)}
              <span className="rec">{dict.state === 'done' ? <Ic n="check" sw={2.6} /> : dict.state === 'error' ? '!' : dict.agent ? <Ic n="sparkle" sw={2.2} /> : <i />}</span>
              {dict.state === 'listening' ? (fx.voice === 'wave' ? <Wave levels={levels} /> : <FxLine fx={fx} level={levels[levels.length - 1] ?? 0} wait={false} />) : dict.state === 'transcribing' ? (fx.wait === 'scan' ? <span className="scan" /> : <FxLine fx={fx} level={0} wait />) : <span className="st">{dict.state === 'done' ? (dict.agent ? T.toAgent : T.typed) : T.failed}</span>}
              {dict.state === 'transcribing' && <span className="dtime">{T.transcribing}</span>}
              {dict.state === 'listening' && <span className="dtime">{dict.agent && !dictText ? T.hey : left(now.getTime() - dictT0)}</span>}
            </div>
            <AnimatePresence initial={false}>
              {(dictText || dict.state === 'error') && (
                <motion.p key="t" ref={dtextRef} className={'dtext' + (dict.state === 'error' ? ' bad' : '') + (long ? ' long' : '')} initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: 'auto' }} exit={{ opacity: 0, height: 0 }} transition={SPRING}>
                  {dict.state === 'error' ? <span>{dict.text}</span> : <LiveWords text={dictText} />}
                  {dict.state === 'error' && dict.action && <button className="fix" onClick={e => { e.stopPropagation(); openFix(dict.action!).catch(() => {}); setDict(null); }}>{T.fix}</button>}
                </motion.p>
              )}
            </AnimatePresence>
            {dictDid.length > 0 && <ul className="ddid" role="status">{dictDid.map((x, i) => <li key={i + x}><Ic n="check" sw={2.6} size={11} />{x}</li>)}</ul>}
          </motion.div>
        )}
        {mode === 'callin' && calls.ring && <RingCard key={'ring' + calls.ring.id} r={calls.ring} pet={petAt(22)} />}
        {mode === 'nudge' && push.nudge && <NudgeCard key={'nudge' + push.nudge.n} n={push.nudge} close={push.close} hold={push.hold} />}
        {mode === 'msg' && msg && <MsgCard key={'msg' + msg.id} m={msg} a={ans} held={heldMore > 0 ? T.heldMore(heldMore) : ''} pet={petAt(22)} box={replyRef} hold={holdMsg} focus={() => { holdMsg(true); msgKeys.current = true; api.notchFocus(); }} close={put => { if (put) inbox.dismiss(msg.id); setMsg(null); }} />}
        {mode === 'due' && due.d && <DueCard key={'due' + due.d.id} s={due} pet={petAt(22)} />}
        {mode === 'recap' && recap.r && <RecapCard key="recap" r={recap.r} pet={petAt(22)} close={recap.close} hold={recap.hold} />}
        {mode === 'upd' && upd && (
      <motion.div className="msg upd" key={'upd' + upd.version} initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }} onMouseEnter={() => holdUpd(true)} onMouseLeave={() => holdUpd(false)} onClick={e => e.stopPropagation()}>
            <div className="mhead">
              <span className="app" style={{ ['--tint' as string]: 'var(--acc2)' }}><Moon p={0.3} size={17} /></span>
              <div className="who"><b>{upd.model ? T.mdlTitle(upd.model) : T.updTitle(upd.version)}</b><small>{upd.model ? upd.notes?.[L] || T.mdlSub : T.updSub}</small></div>
              <span className="sp" />
              {updAt == null && <button className="ib" onClick={updLaterNow} title={T.updLater}><Ic n="x" sw={2} /></button>}
            </div>
            {updAt == null
              ? <div className="uacts"><button className="ubtn go" onClick={updNow}><Ic n="down" sw={2} size={13} />{T.updNow}</button><button className="ubtn" onClick={updLaterNow}>{T.updLater}</button></div>
              : <div className="uprog"><span><i style={{ transform: `scaleX(${Math.min(1, updAt)})` }} /></span><small role="status">{updAt > 1 ? T.mdlDone : updAt === 1 ? (upd.model ? T.mdlTry : T.updRestart) : T.updLoading(Math.round(updAt * 100))}</small></div>}
            {updErr && <p className="err" role="alert">{updErr}</p>}
          </motion.div>
        )}
        {/* over the panel on every tab, the clock's too: the row is always the same one */}
        {topTabs && !boardOn && mode !== 'idle' && mode !== 'vol' && mode !== 'msg' && mode !== 'recap' && mode !== 'due' && mode !== 'callin' && mode !== 'nudge' && mode !== 'upd' && pager}
        {(mode === 'idle' || mode === 'peek') && (
      <motion.div layout="position" className="bar" key="bar">
            {docked ? <Grab out={pullOut}><NotchPet mood={petMood} size={mode === 'peek' ? 24 : 20} pet={packPet} /></Grab> : <Moon p={p} size={mode === 'peek' ? 20 : 16} />}
            {petNear && <span className="dockhint">{T.dockHere}</span>}
            {copied.shot && !petNear && <ShotChip shot={copied.shot} hold={copied.hold} drop={copied.drop} tip={T.shotTip} ocrTip={T.shotOcr} />}
            {live && !petNear && (mode === 'peek'
              ? <button className="liveb" onClick={e => { e.stopPropagation(); setLive(false); }} title={T.liveOff} aria-label={T.liveOff}><i />{T.liveSees}</button>
              : <button className="livedot" onClick={e => { e.stopPropagation(); setLive(false); }} title={T.liveSees + ' · ' + T.liveOff} aria-label={T.liveOff}><i /></button>)}
            {!petNear && uses.map(u => { const say = (u.cam && u.mic ? T.usesBoth : u.cam ? T.usesCam : T.usesMic)(u.name); return <button key={u.name} className={'usesb' + (u.cam ? ' cam' : '')} onClick={e => { e.stopPropagation(); api.open(`ms-settings:privacy-${u.cam ? 'webcam' : 'microphone'}`); }} title={say} aria-label={say}><Ic n={u.cam ? 'cam' : 'mic'} sw={2} size={12} /><span className={mode === 'peek' ? '' : 'soon'}>{u.name}</span></button>; }).slice(0, 2)}
            {awake.on && !petNear && <button className="cupm" onClick={e => { e.stopPropagation(); setAwake(false); }} title={T.awakeTip} aria-label={T.awakeTip}><Ic n="cup" sw={2} size={12} /></button>}
            <AnimatePresence initial={false}>
              {mode === 'peek' && !petNear && (
      <motion.div className="peek" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.12 }}>
                  <b>{now.toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' })}</b>
                  <span>{now.toLocaleDateString(L === 'tr' ? 'tr-TR' : 'en-US', { weekday: 'short', day: 'numeric', month: 'short' })} · {phaseName(L, p)}</span>
                  {look.weather && <WeatherChip w={weather} />}
                  {agents[0] && <span className="kb">{(agents.find(g => g.id === (localStorage.getItem('fm.agent') || 'moon')) ?? agents[0]).name}</span>}
                </motion.div>
              )}
            </AnimatePresence>
            {mode === 'peek' && !petNear && (
              <button aria-pressed={ears} className={'ib ear' + (ears ? ' on' : '')} title={ears ? T.earsOff : T.earsOn} onClick={toggleEars}>
                <Ic n={ears ? 'ear' : 'earoff'} sw={2} size={13} />
              </button>
            )}
            {!petNear && calls.call && !desk && <CallChip c={calls.call} now={nowMs} />}
            {!petNear && filmed != null && <FilmChip since={filmed} />}
            {mode === 'idle' && !petNear && meets && <MeetChip m={met} />}
            {mode === 'idle' && !petNear && replay && filmed == null && <ReplayChip />}
            {mode === 'idle' && !petNear && over && <BesideChip b={over} />}
            {mode === 'idle' && !petNear && split !== 'timer' && tmrChip}
            {mode === 'idle' && !petNear && waits.length > 0 && <span className="wt-chip" title={WAIT_T.idle(waits.length)} aria-label={WAIT_T.idle(waits.length)}><Ic n="wait" sw={2} size={12} /></span>}
            {mode === 'idle' && !petNear && news.fresh > 0 && <span className="newn" title={T.freshTip(news.fresh)}><i />{news.fresh > 9 ? '9+' : news.fresh}</span>}
            {mode === 'idle' && !petNear && split !== 'dl' && dlChip}
            {mode === 'idle' && !petNear && !rang && !next && !dlChip && hogChip}
            {mode === 'peek' && !petNear && (hogCard || flowCard)}
            {playing && !petNear && <MusicBar track={music.track!} cover={music.cover} line={sung} />}
            {mode === 'idle' && !petNear && !playing && !rang && !next && !dlChip && !hogChip && !calls.call && filmed == null && !meets && !over && look.idleShow !== 'moon' && (
              <span className="clock">
                {look.weather && <WeatherChip w={weather} />}
                {look.idleShow === 'date' && <em>{now.toLocaleDateString(L === 'tr' ? 'tr-TR' : 'en-US', { weekday: 'short', day: 'numeric', month: 'short' })}</em>}
                {now.toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' })}
              </span>
            )}
          </motion.div>
        )}

        {mode === 'vol' && vol && (
      <motion.div className="bar vbar" key="vol" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.14 }}>
            {petAt(20)}
            <VolRow v={vol.v} muted={vol.muted} ctl={volCtl} />
          </motion.div>
        )}

        {mode === 'music' && music.track && <MusicCard track={music.track} cover={music.cover} lines={music.lines} plain={music.lyr?.plain ?? ''} cap={music.cap} lyricsOn={look.lyrics} box={lyrBox} big={lyrBig} onBig={setLyrBig} vol={vol} volCtl={volCtl} T={T} pet={petAt(22)} foot={<HearRow h={hearing} />} />}
        {mode === 'shelf' && <Shelf {...shelf} phone={phone} pals={pals} give={toPal} pet={petAt(18)} onAskFiles={paths => { setDraft(T.askFiles(paths.slice(0, 4).join(', '))); openInput(); }} />}
        {mode === 'weather' && <Weather w={weather} pet={petAt(30)} />}
        {mode === 'sys' && <SysPanel s={stats} hog={hogs?.hog && nowMs - hogs.at < 90000 ? hogs.hog : null} />}
        {mode === 'loads' && <LoadsPanel focus={inboxKeys} pet={petAt(18)} />}
        {mode === 'friends' && <PalsPanel pals={pals} focus={inboxKeys} note={palNote} pet={petAt(18)} hearing={hearing} call={calls.call} desk={desk} />}
        {mode === 'inbox' && <InboxPanel list={news.list} phone={phone} now={nowMs} focus={inboxKeys} />}
        {mode === 'clip' && <ClipPanel on />}
        {mode === 'focus' && <FocusPanel waits={waits} making={making} make={setMaking} list={tmr} now={nowMs} day={day} kind={kind} setKind={k => { setKind(k); invoke('focus_kind_set', { kind: k }).catch(() => {}); }} />}
        {mode === 'say' && (
          <div className="sayb" key="say" role="button" tabIndex={-1} title={T.sayOpen} onClick={() => setSayFull(true)}>
            <span className={'orb ' + ph + (docked ? ' haspet' : '')}>{petAt(20) ?? <Moon p={ph === 'done' ? 0.5 : p} size={18} />}</span>
            {lines.length > 0 ? <SayLine key={lines[lines.length - 1].t0} line={lines[lines.length - 1]} />
              : now1 ? <span className="sayw">{now1.title}</span>
              : answer ? <span className="sayw">{plain(answer).slice(0, 120)}</span>
              : <><span className="sayq">{prompt}</span><span className="sayw">{label}</span></>}
            {(ph === 'thinking' || ph === 'starting') && <i className="dots"><i /><i /><i /></i>}
            <span className="sp" />
            {live && <button className="livedot" onClick={e => { e.stopPropagation(); setLive(false); }} title={T.liveOff} aria-label={T.liveOff}><i /></button>}
            {undoable && ph === 'done'
              ? <button className="sayu" onClick={e => { e.stopPropagation(); setSayFull(true); undo(); }} title={T.undoTip}><Ic n="back" sw={2} size={12} />{T.undo}</button>
              : ph !== 'done' ? <button className="ib" onClick={e => { e.stopPropagation(); stop(); }} title={T.stop} aria-label={T.stop}><Ic n="stop" sw={2} /></button>
              : <button className="ib" onClick={e => { e.stopPropagation(); setTalk(false); setPh('idle'); setPanel('now'); sp.current!.reset(); }} title={T.close} aria-label={T.close}><Ic n="x" sw={2} /></button>}
          </div>
        )}
        {mode === 'agent' && (
      <motion.div className="agent" key="agent" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.12 }}>
            {/* the conversation's mark beside the eye or the green mark leaves little room: it shrinks to its dot */}
            <header className={talk ? 'crowd' : undefined}>
              <span className={'orb ' + ph + (docked ? ' haspet' : '')}>{docked ? <Grab out={pullOut}><NotchPet mood={petMood} size={26} pet={packPet} /></Grab> : <Moon p={ph === 'done' ? 0.5 : p} size={22} />}</span>
              <b>{name}</b>
              {label && <motion.span key={label} className="st" initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }}><span className="stx">{label}</span>{(ph === 'thinking' || ph === 'starting') && <i className="dots"><i /><i /><i /></i>}</motion.span>}
              <span className="sp" />
              {talk && <span className="talkb" title={T.talk}><i /><span className="tx">{T.talk}</span></span>}
              {live && <button className="liveb" onClick={e => { e.stopPropagation(); setLive(false); }} title={T.liveOff} aria-label={T.liveOff}><i />{T.liveSees}</button>}
              <button aria-pressed={ears} className={'ib' + (ears ? ' on' : '')} onClick={toggleEars} title={ears ? T.earsOff : T.earsOn}><Ic n={ears ? 'ear' : 'earoff'} sw={2} /></button>
              {wide && ended && <button className="ib" onClick={() => invoke('chat_new').catch(() => {})} title={T.fresh}><Ic n="plus" sw={2} /></button>}
              <button aria-pressed={wide} className={'ib' + (wide ? ' on' : '')} onClick={() => setWide(!wide)} title={wide ? T.shrink + ' · Esc' : T.grow}><Ic n={wide ? 'shrink' : 'grow'} sw={2} /></button>
              {<button className="ib" onClick={() => invoke('chat_window').catch(() => {})} title={T.full}><Ic n="full" sw={2} /></button>}
              {/* while it sees, the green mark is the switch */}
              {agent === 'moon' && !live && <button className="ib" onClick={() => setLive(true)} title={T.liveOn} aria-label={T.liveOn}><Ic n="eye" sw={2} /></button>}
              <button aria-pressed={talk} className={'ib' + (talk ? ' on' : '')} onClick={() => { if (talk) { setTalk(false); invoke('talk_stop').catch(() => {}); } else { setTalk(true); if (ph === 'done' || ph === 'failed' || ph === 'idle') invoke('talk_listen').catch(() => {}); } }} title={talk ? T.talkOff : T.talkOn}><Ic n="mic" sw={2} /></button>
              <button className="ib" onClick={toggleMute} title={muted ? T.unmute : T.mute}><Ic n={muted ? 'mute' : 'vol'} sw={2} /></button>
              {ph !== 'idle' && ph !== 'done' && ph !== 'failed' && <button className="ib" onClick={stop} title={T.stop}><Ic n="stop" sw={2} /></button>}
              <button className="ib" onClick={() => { setTalk(false); setWide(false); setTyping(false); setPh('idle'); setPanel('now'); sp.current!.reset(); }} title={T.close + ' · Esc'} aria-label={T.close}><Ic n="x" sw={2} /></button>
            </header>

            <div className={wide ? 'chat' : 'turn'} ref={chatRef} onScroll={e => { const el = e.currentTarget; stick.current = el.scrollTop + el.clientHeight >= el.scrollHeight - 24; }}>
            {wide && <History past={past} ask={askNow} />}
            {wide && !past.length && !(prompt && ph !== 'idle') && <p className="empty">{T.empty}</p>}
            {!wide && resting && !typing && (past.length ? past.slice(-2).map((m, i) => <p key={i} className={'bub last ' + m.role}>{m.role === 'assistant' ? plain(m.text) : m.text}</p>) : <p className="empty">{T.empty}</p>)}
            {prompt && ph !== 'idle' && <p className={wide ? 'bub user' : 'you'}>{prompt}</p>}

            {plan.length > 0 && (
              <div className="plan">
                {plan.map((e, i) => <span key={i} className={'pe ' + e.status}><i />{e.content}</span>)}
              </div>
            )}

            {steps.length > 0 && (
              <ol className="steps">
                {hidden > 0 && <li className="more">+{hidden}</li>}
                <AnimatePresence initial={false}>
                  {shown.map(s => (
                    <motion.li key={s.id} layout initial={{ opacity: 0, x: -10, height: 0 }} animate={{ opacity: 1, x: 0, height: 26 }} exit={{ opacity: 0 }} transition={SPRING} className={s.status}>
                      <StepIcon s={s} />
                      <span className="tt">{s.title}</span>
                      {s.detail && <span className="dt" title={s.detail} key={s.detail}><Reveal text={s.detail} /></span>}
                      {s.status === 'completed' && <svg className="ck" viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>}
                      {s.status === 'failed' && <span className="fx">!</span>}
                    </motion.li>
                  ))}
                </AnimatePresence>
              </ol>
            )}

            <AnimatePresence custom={permAns.current}>
              {perm && (
      <motion.div className="perm" custom={permAns.current} variants={PERM} initial="in" animate="at" exit="out" transition={SPRING}>
                  <Ic n={perm.wait ? 'smile' : 'shield'} sw={2} />
                  <div><small>{perm.wait ? T.yourTurn : T.needs}{perm.toolCall.detail && <button className="more" aria-expanded={permMore} onClick={() => setPermMore(v => !v)}>{permMore ? T.less : T.details}</button>}</small><b>{perm.toolCall.title ?? perm.toolCall.kind}</b></div>
                  <span className="sp" />
                  {perm.options.map(o => perm.hold && o.kind.startsWith('allow') ? <Hold key={o.optionId} name={o.name} how={T.holdIt} onDone={() => answerPerm(o.optionId)} /> : (
                    <button key={o.optionId} className={o.kind.startsWith('allow') ? 'ok' : 'no'} onClick={() => answerPerm(o.optionId)}>{o.name}</button>
                  ))}
                  {permMore && perm.toolCall.detail && <pre className="pdet">{perm.toolCall.detail}</pre>}
                  <span className="pkeys" aria-hidden="true"><kbd>←</kbd><kbd>→</kbd> {T.pick} · <kbd>↵</kbd> {T.answer}</span>
                  {(hears || permEars || permNeeds > 0 || (voiceRun.current && (ears || cmdKey))) && <span className={'pears' + (permNeeds ? ' needs' : '')} key={permNeeds} role="status"><Ic n="mic" sw={2} size={13} />{(permEars || permNeeds > 0) && !hears ? sayIt : !hears ? T.howYes(ears, cmdKey, perm.phrase || undefined) : dict?.state === 'listening' ? sayIt : dictText || sayIt}</span>}
                </motion.div>
              )}
            </AnimatePresence>

            {!wide && lines.length > 0 && !atPet && (
              <div className="lyrics" aria-live="polite">
                <AnimatePresence initial={false} mode="popLayout">
                  {lines.slice(-2).map((l, i, a) => (
      <motion.div key={l.t0} layout initial={{ opacity: 0, y: 18 }} animate={{ opacity: i === a.length - 1 ? 1 : 0.32, y: 0, scale: i === a.length - 1 ? 1 : 0.94 }} exit={{ opacity: 0, y: -14 }} transition={SPRING} style={{ transformOrigin: 'left center' }}>
                      <Caption line={l} />
                    </motion.div>
                  ))}
                </AnimatePresence>
              </div>
            )}

            {/* before the voice has its first sentence ready (a neural one takes seconds) the answer is there to read */}
            {wide ? answer && <div className="bub assistant md tight"><Md text={answer} /></div> : !atPet && answer && !lines.length && <div className="ans md tight"><Md text={answer} /></div>}
            {ph !== 'idle' && <Cards blocks={cards} onAsk={ask} />}
            {err && <p className="err" role="alert">{err}</p>}
            <AnimatePresence>
            {undoable && (ph === 'done' || ph === 'failed' || ph === 'idle') && (
      <motion.div className="undo" key="undo" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, x: -30, transition: { duration: 0.34, ease: [0.5, 0, 0.75, 0] } }}>
                {undoable.what.length > 1
                  ? <button className="ulab" aria-expanded={undoList} onClick={() => setUndoList(v => !v)}>{undoable.what.slice(-2).join(' · ')}{undoable.what.length > 2 ? ` +${undoable.what.length - 2}` : ''}</button>
                  : <span title={undoable.what[0]}>{undoable.what[0]}</span>}
                {undoable.what.length > 1 && <button onClick={undoStep} title={T.undoStepTip}>{T.undoStep}</button>}
                <button onClick={undo} title={T.undoTip}><Ic n="back" sw={2} size={12} />{undoable.what.length > 1 ? T.undoAll : T.undo}</button>
                {undoList && <ol>{undoable.what.map((x, i) => <li key={i + x}>{x}</li>)}</ol>}
              </motion.div>
            )}
            </AnimatePresence>
            {recipe != null && (ph === 'done' || ph === 'idle') && <button className="keepit" title={T.keepTip} onClick={() => { clearTimeout(collapse.current); setRecipe(null); invoke<string>('teach_keep').then(setUndoNote, e => setUndoNote(String(e))).finally(scheduleCollapse); }}><Ic n="bulb" sw={1.8} size={12} />{T.keep(recipe)}</button>}
            {undoNote && <motion.p className="note" initial={{ opacity: 0, x: 14 }} animate={{ opacity: 1, x: 0 }} transition={{ delay: 0.2, ...SPRING }}>{undoNote}</motion.p>}
            </div>

            {((look.music && music.track) || next || rang || dlChip || hogCard || flowCard) && (
              <div className="tray">
                {hogCard}
                {flowCard}
                {dlChip}
                {look.music && music.track && <MiniPlayer track={music.track} cover={music.cover} T={T} />}
                {(rang || next) && <span className={'tmr' + (rang ? ' rang' : '')}>{rang || !next ? <Ic n="timer" sw={2} size={12} /> : <TimerRing t={next} now={nowMs} />}{rang || until(next!, nowMs)}</span>}
              </div>
            )}

            {(typing || ph === 'done' || ph === 'failed' || ph === 'idle') && (
              <form className="ask" onSubmit={e => { e.preventDefault(); run(live ? 'moon' : agent, draft); if (kbRef.current) leaveKeys(); }}>
                {agents.length > 1 && (
                  <select value={agent} onChange={e => { setAgent(e.target.value); pref.set('agent', e.target.value); }}>
                    {agents.map(a => <option key={a.id} value={a.id}>{a.name}</option>)}
                  </select>
                )}
                <input ref={inputRef} value={draft} onChange={e => setDraft(e.target.value)} placeholder={agents.length ? T.ask(name) : T.noAgent} disabled={!agents.length} onFocus={() => clearTimeout(collapse.current)} onPointerDown={() => { if (!typing) openInput(); }} />
                {agent === 'chatgpt' && !live && <button type="button" className="askplan" onClick={() => api.open('https://chatgpt.com/settings/usage')} title={T.gptSite} aria-label={T.gptSite}>{T.gptPlan}<Ic n="ext" sw={2} size={11} /></button>}
                <span className="kb">↵</span>
              </form>
            )}
          </motion.div>
        )}
        {boardOn || (!sideTabs && !topTabs && pager)}
        </div>
      </div>
      {look.taskbar && (
        <TaskIsles tasks={tasks} text={T.tray} call={calls.call && desk ? isleRef : null} deco={decoClass(look)} zoom={zoom} style={{ ...dress, borderRadius: look.place === 'top' ? undefined : cornerOf('idle', look.notchRadius) }} />
      )}
      {calls.call && desk && <CallIsle c={calls.call} d={desk} box={isleRef} radius={look.place === 'top' ? 0 : Math.min(16, cornerOf('idle', look.notchRadius))} />}
      <AnimatePresence onExitComplete={() => reportHit.current()}>
        {split && (
          <SplitIsle key={split} box={isleRef} radius={look.place === 'top' ? 0 : Math.min(16, cornerOf('idle', look.notchRadius))} spring={spring} still={() => reportHit.current()} label={split === 'dl' ? T.downloading : rang || T.timerNow}
            open={() => { if (split === 'dl') { toLoads(); if (look.loads === false) return; } else setPanel('now'); setKb(true); }}>
            {split === 'dl' ? dlChip : tmrChip}
          </SplitIsle>
        )}
      </AnimatePresence>
      {sideTabs && pagerOn && (
        <motion.div
          className={'side-pager s-' + sideShape}
          ref={sideRef}
          initial={{ opacity: 0, x: -6, scale: 0.96 }}
          animate={{ opacity: 1, x: 0, scale: 1 }}
          transition={spring}
          style={{
            borderRadius: look.place === 'top'
              ? `0 0 ${Math.min(22, cornerOf(mode, look.notchRadius))}px ${Math.min(22, cornerOf(mode, look.notchRadius))}px`
              : Math.min(22, cornerOf(mode, look.notchRadius)),
          }}
          onWheel={wheel}
          onClick={e => e.stopPropagation()}
        >
          {pager}
        </motion.div>
      )}
      </div>
    </div>
    </MotionConfig>
  );
}

mount(<Notch />);

/** The notch's size setting as a zoom, kept where the open notch still fits its window. */
export function notchZoom(s: number | undefined) {
  return Math.min(1.2, Math.max(0.85, s || 1));
}
