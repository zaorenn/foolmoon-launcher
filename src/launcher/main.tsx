import { mount, readJSON } from '../ui/safe';
import { composing, fold, loose, uncap } from '../ui/text';
import { ringsAt } from '../ui/time';
import { appAlias } from './apps';
import { aka, guess, hits, keyed, learnable, match, score, settle, USES } from './rank';
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import '../ui/native';
import '../ui/tokens.css';
import './launcher.css';
import { api, type Ran, oneLanguage, voice as Voice, browser as Mb, emit, on, lang, store, files, lens, snap, live, meet, wm, settings, system, focus, youtube as Yt, timers as Tm, notes as Nt, moonnotes as Mn, seen as Sn, type BrowserSearch, type Output, type YtVideo, type SeenHit, type NoteHit, type Timer, type App, type Device, type PhoneState, type AgentInfo, type Snippet, type Quicklink, type FileHit, type InsideHit, type HabitSnapshot } from '../ui/bridge';
import { SnippetForm, LinkForm, DeskForm } from './forms';
import { ClipboardView } from './views/clipboard';
import { EmojiView, findEmoji, toned, nameOf, rememberEmoji, warmEmoji } from './views/emoji';
import { FilesView } from './views/files';
import { AppsView } from './views/apps';
import { ShotsView } from './views/shots';
import { textTask, customTask, replaces, type TextTask } from './textacts';
import type { AiCmd } from '../ui/look';
import { stir } from '../ui/ember';
import { NotesView } from './views/notes';
import { HelpView } from './views/help';
import { toPal } from './topal';
import { type Pal, usePals } from '../call/pals';
import { ask as callDo, doing, Face, RoomIcon, say as callWhy, T as CT } from '../call/parts';
import { listen } from '../call/hear';
import { TimeView } from './views/time';
import { MeetView } from './views/meet';
import { useMeet } from '../ui/meet';
import { withLuna } from '../ui/luna';
import { WM } from './wmcmds';
import { pagesFor, type Page } from './pages';
import { S as PG } from '../i18n/launcher/pages';
import { S as WP, PLACES, WIN } from '../i18n/launcher/winpages';
import { Logo } from '../ui/logo';
import { FirstTour, Tour, useTour } from '../ui/tour';
import { LiquidSelect } from '../ui/liquid';
import { Ic } from '../ui/icons';
import { calc } from './calc';
import { devTool, freshDev } from './devtools';
import { convert, loadRates, ratesDown, ratesStale } from './convert';
import { Menu, Keys, comboOf, matches, altDigit, firstInView, type Act } from './menu';
import { pref, applyTheme, watchLook, getLook, setKeyboardMode } from '../ui/look';
import { Preview, facts, usePreview } from './preview';
import { qrText } from './devtools';
import { curve, graphOf, plot, spanOf } from './sheet';
import { Graph } from './graph';
import { SheetView } from './views/sheet';
import { DescribeView } from './views/describe';
import { InsideView } from './views/inside';
import { StickyView } from './views/sticky';
import { TeachView } from './views/teach';
import { lessons, type Lesson } from '../ui/lessons';
import { ControlsView } from './views/controls';
import { isFilm } from '../ui/film';
import { TidyView } from './views/tidy';
import { Qr } from '../ui/qr';
import { T as PVT } from '../i18n/launcher/preview';
import { T as VFT } from '../i18n/launcher/views/files';
import * as i18n from '../i18n/launcher/main';
import { UNIT_NAMES } from '../i18n/launcher/units';

const L = lang();
const T = i18n.T[L];
const PV = PVT[L]; const VF = VFT[L];

type View = { k: 'root' } | { k: 'snippet'; item?: Snippet } | { k: 'link'; item?: Quicklink } | { k: 'desk' } | { k: 'clip' } | { k: 'emoji'; q?: string } | { k: 'meets' } | { k: 'files'; q?: string } | { k: 'notes'; tab?: 'notes' | 'todo' } | { k: 'apps'; q?: string } | { k: 'shots' } | { k: 'help' } | { k: 'time'; back?: number } | { k: 'sheet' } | { k: 'controls'; point?: boolean } | { k: 'inside'; q?: string; file?: string } | { k: 'tidy' } | { k: 'sticky'; file?: string } | { k: 'teach' } | { k: 'describe'; q?: string };
type Row = { key: string; cid?: string; sec: string; title: string; sub?: string; tag: string; icon: string; color: string; letter?: string; emo?: string; appId?: string; img?: string; pal?: Pal; thumb?: string; acts: Act[] };

const norm = loose;
/** A row's name with the letters the search matched marked. */
function Hl({ text, q }: { text: string; q: string }) {
  const r = q ? hits(text, q) : [];
  if (!r.length) return <>{text}</>;
  const out: React.ReactNode[] = [];
  let last = 0;
  r.forEach(([s, e], i) => { if (s > last) out.push(text.slice(last, s)); out.push(<mark key={i}>{text.slice(s, e)}</mark>); last = e; });
  if (last < text.length) out.push(text.slice(last));
  return <>{out}</>;
}

const hue = (s: string) => { let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) % 360; return h; };
const nf = (v: number) => new Intl.NumberFormat(L === 'tr' ? 'tr-TR' : 'en-US', { maximumFractionDigits: 8 }).format(v);
const pad = (n: number) => String(n).padStart(2, '0');
/** A length of time in words: "10 min", "1 h 30 min", "45 s". */
const span = (secs: number) => {
  const h = Math.floor(secs / 3600), m = Math.floor(secs / 60) % 60, s = Math.round(secs % 60);
  return [h && `${h} ${T.span.h}`, m && `${m} ${T.span.m}`, s && `${s} ${T.span.s}`].filter(Boolean).join(' ') || `0 ${T.span.s}`;
};
const unitName = (u?: string) => (u ? (UNIT_NAMES[L] as Record<string, string>)[u] : undefined);
// a currency by its name in the language: US Dollar, Türk lirası
const CUR_NAMES = new Intl.DisplayNames([L], { type: 'currency' });
const curName = (c?: string) => { try { return c ? CUR_NAMES.of(c) : undefined; } catch { return undefined; } };
/** A size for the calculator card's text, so a long answer (a UUID, a big number) shows whole. */
const fit = (s: string) => (s.length > 28 ? 'xs' : s.length > 17 ? 'sm' : undefined);
const clock = (ms: number) => { const s = Math.max(0, Math.round(ms / 1000)); return s >= 3600 ? `${Math.floor(s / 3600)}:${pad(Math.floor(s / 60) % 60)}:${pad(s % 60)}` : `${Math.floor(s / 60)}:${pad(s % 60)}`; };
/** "5m", "90 sn", "1h30m", "2 dk", "5 dakikalık" → seconds (mirrors system::parse_duration in Rust). */
export function secs(d: string) {
  const s = fold(d.trim());
  if (/^\d+(?:[.,]\d+)?$/.test(s)) return Math.round(parseFloat(s.replace(',', '.')) * 60);
  // "1:30" is a minute and a half, "1:30:00" an hour and a half
  if (/^\d+(?::\d{2}){1,2}$/.test(s)) { const t = s.split(':').map(Number).reduce((a, x) => a * 60 + x, 0); return t >= 1 && t <= 366 * 86400 ? t : 0; }
  let t = 0, ok = false;
  // a unit ends where letters end, so "1h30m" reads as both parts; "-lık" changes nothing
  for (const m of s.matchAll(/(\d+(?:[.,]\d+)?)\s*(h|hr|hours?|sa|saat|m|min|mins|minutes?|dk|dak|dakika|s|sec|secs|seconds?|sn|saniye)(?:l[ıiuü]k)?(?!\p{L})/gu)) {
    const v = parseFloat(m[1].replace(',', '.')); const u = m[2];
    t += v * (/^(h|hr|hour|hours|sa|saat)$/.test(u) ? 3600 : /^(s|sec|secs|second|seconds|sn|saniye)$/.test(u) ? 1 : 60); ok = true;
  }
  return ok && t >= 1 && t <= 366 * 86400 ? Math.round(t) : 0;
}
// "5 dakika çay", "10 dk sonra hatırlat", "in 20 minutes": a timer without the word "timer".
// Only spelled-out units count, so "5 m" (metres) and "100 usd" stay conversions.
const SPOKEN = /^(?:in\s+)?((?:\d+(?:[.,]\d+)?\s*(?:saniye|saat|sn|sa|dakika|dak|dk|seconds?|secs?|minutes?|mins?|hours?|hrs?)(?:l[ıiuü]k)?(?=\s|$)\s*)+)(.*)$/i;
const FILLER = new Set(['sonra', 'bana', 'hatırlat', 'hatirlat', 'hatırla', 'remind', 'me', 'to', 'about', 'later', 'zamanlayıcı', 'zamanlayici', 'zamanlayıcısı', 'timer', 'sayaç', 'sayac', 'kur', 'başlat', 'baslat', 'start', 'set', 'a', 'için', 'icin']);
// "1h", "2h30m", "4m30s tea": the short way of writing it. A lone "25m" or "90s" stays out (metres, the nineties).
const COMPACT = /^((?:\d+h)(?:\d+m)?(?:\d+s)?|\d+m\d+s)(?:\s+(.*))?$/i;
function spokenTimer(raw: string) {
  const s = uncap(raw.trim()), c = COMPACT.exec(s);
  if (c) { const d = secs(c[1]); return d ? { d, label: c[2] ?? '' } : null; }
  const m = SPOKEN.exec(s);
  if (!m) return null;
  const d = secs(m[1]);
  const label = raw.trim().slice(s.length - m[2].length).split(/\s+/).filter(w => w && !FILLER.has(w.toLocaleLowerCase('tr')) && !FILLER.has(fold(w))).join(' ');
  return d ? { d, label } : null;
}
/** An app with its names made ready for searching, once per list rather than per letter. */
const indexed = (a: App) => ({ a, own: keyed(a.name), other: keyed(appAlias(a.id, a.name)) });
const isUrl = (s: string) => /^(https?:\/\/)?[\w-]+(\.[\w-]+)+(\/\S*)?$/i.test(s) && !/\s/.test(s);
const YT_LEAD = /^(yt|youtube|çal|cal|oynat|dinle|şarkı|sarki|müzik|muzik|video|izle|play|watch)\s+(.+)$/i;
const YT_TAIL = /^(.+?)\s+(çal|cal|oynat|dinle|izle|şarkısı|sarkisi)$/i;
const YT_MUSIC_KW = /^(?:çal|cal|oynat|dinle|şarkı|sarki|şarkısı|sarkisi|müzik|muzik|play)$/i;
const YT_SKIP = /^(?:todo|to-do|yapılacak|yapilacak|yapılacaklar|yapilacaklar|note|not|timer|zamanlayıcı|zamanlayici|sayaç|sayac|focus|odak|odaklan|pomodoro|emoji|:|vol|volume|ses|port|help|yardım|yardim|kısayol|kisayol|shortcuts?)\b/i;
/** What to look for on YouTube, only when the words ask for it ("yt …", "… çal"): what is typed is otherwise nobody's business. */
function parseYt(raw: string): { query: string; music: boolean } | null {
  const s = uncap(raw.trim());
  if (!s || isUrl(s)) return null;
  const lead = YT_LEAD.exec(s);
  if (lead && lead[2].trim().length >= 2) {
    const kw = lead[1];
    const q = lead[2].trim();
    const tail = YT_TAIL.exec(q);
    if (tail && tail[1].trim().length >= 2) return { query: tail[1].trim(), music: YT_MUSIC_KW.test(kw) || YT_MUSIC_KW.test(tail[2]) };
    return { query: q, music: YT_MUSIC_KW.test(kw) };
  }
  const tail = YT_TAIL.exec(s);
  if (tail && tail[1].trim().length >= 2 && !YT_SKIP.test(s)) {
    return { query: tail[1].trim(), music: YT_MUSIC_KW.test(tail[2]) };
  }
  return null;
}

const look0 = getLook();
api.launcherLook(look0.width);

function Launcher() {
  const [q, setQ] = useState('');
  const shownAt = useRef(0);
  const [apps, setApps] = useState<App[]>([]);
  const [agents, setAgents] = useState<AgentInfo[]>([]);
  const [sel, setSel] = useState(0);
  const [flash, setFlash] = useState('');
  const [rev, setRev] = useState(0);
  const [snips, setSnips] = useState<Snippet[]>([]);
  const [links, setLinks] = useState<Quicklink[]>([]);
  const [view, setView] = useState<View>({ k: 'root' });
  const viewRef = useRef(view);
  viewRef.current = view;
  // going into a view (clipboard, files, emoji…) slides in from the right, coming back from the
  // left, so the way back is felt; the launcher opening still rises in place
  const prevK = useRef(view.k);
  useLayoutEffect(() => {
    const was = prevK.current;
    prevK.current = view.k;
    document.documentElement.dataset.nav = was === view.k ? '' : view.k === 'root' ? 'pop' : 'push';
  }, [view.k]);
  /** Dictation key held while the launcher is open: what it has heard so far. */
  const [dict, setDict] = useState<{ state: string; heard: string } | null>(null);
  const [onlySnips, setOnlySnips] = useState(false);
  /** The list was asked for with nothing typed (↓, Enter or the button at the end of the bar). */
  const [opened, setOpened] = useState(false);
  /** Where the sound can come out; asked for once each time the launcher opens, when something is typed. */
  const [outs, setOuts] = useState<Output[]>([]);
  const [ai, setAi] = useState(false);
  const [menu, setMenu] = useState<'' | 'acts' | 'main'>('');
  const [at, setAt] = useState<{ x: number; y: number } | undefined>(undefined);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [favs, setFavs] = useState<string[]>(() => readJSON<unknown[]>(pref.get('favs', '[]'), []).filter((x): x is string => typeof x === 'string'));
  const [theme, setTheme] = useState(pref.get('theme', 'blood'));
  const [winkey, setWinkey] = useState(pref.get('winkey', '1') === '1');
  const [agentId, setAgentId] = useState(pref.get('agent', 'moon'));
  const [toast, setToast] = useState('');
  const [fileHits, setFileHits] = useState<FileHit[]>([]);
  const [insideHits, setInsideHits] = useState<InsideHit[]>([]);
  /** MoonNotes is installed: notes go there and its documents are searched. Asked again each time the bar is empty. */
  const [mnHere, setMnHere] = useState(false);
  const [noteHits, setNoteHits] = useState<NoteHit[]>([]);
  /** Ekosistem araması: what the family's apps did lately that says the words (src-tauri/src/seen.rs). */
  const [famHits, setFamHits] = useState<SeenHit[]>([]);
  const [mbHits, setMbHits] = useState<BrowserSearch>({ running: false, tabs: [], visited: [] });
  const [ytHits, setYtHits] = useState<{ q: string; list: YtVideo[] }>({ q: '', list: [] });
  const [ytThumbs, setYtThumbs] = useState<Record<string, string>>({});
  const ytThumbAsked = useRef(new Set<string>());
  const [musicPlayerBg, setMusicPlayerBg] = useState(false);
  const [fileIcons, setFileIcons] = useState<Record<string, string>>({});
  const [aliases, setAliases] = useState<Record<string, string>>({});
  const [tmr, setTmr] = useState<Timer[]>([]);
  const [habits, setHabits] = useState<HabitSnapshot>({ boosts: {}, queries: {} });
  const [tick, setTick] = useState(0);
  const [keysOn, setKeysOn] = useState(getLook().keys);
  /** The first row in view: Alt+1 picks it, Alt+2 the one below, and so on. */
  const [top, setTop] = useState(0);
  const pendingDel = useRef('');
  const asked = useRef(new Set<string>());
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

  const reset = () => { freshDev(); setQ(''); setSel(0); setView({ k: 'root' }); setOnlySnips(false); setAi(false); setOpened(false); setMenu(''); list.current?.scrollTo(0, 0); };
  const load = () => { api.apps().then(setApps); store.snippets().then(setSnips); store.links().then(setLinks); settings.get().then(s => { setAliases(s.aliases ?? {}); setMusicPlayerBg(!!s.music_player); }); Tm.list().then(setTmr); invoke<PhoneState | null>('phone_state').then(s => setDevs((s?.devices ?? []).filter(d => d.here)), () => {}); api.habitsSnapshot().then(setHabits, () => {}); };
  // Back to root keeps the search text but selects it, so typing starts a fresh search.
  const back = () => { setView({ k: 'root' }); load(); requestAnimationFrame(() => { input.current?.focus(); input.current?.select(); }); };
  useEffect(() => {
    load();
    warmEmoji();
    api.winkey(winkey);
    const who = () => api.agents().then(a => setAgents(a.filter(x => x.installed)));
    who();
    const unWho = on('agents-changed', who);
    const retry = setInterval(() => { api.apps().then(a => { if (a.length) { setApps(a); clearInterval(retry); } }); }, 800);
    const unHide = on('launcher-hide', reset);
    const unOpen = on<string>('launcher-open', v => { if (v === 'clip' || v === 'emoji' || v === 'files' || v === 'apps' || v === 'shots' || v === 'meets' || v === 'time' || v === 'sheet' || v === 'controls' || v === 'tidy' || v === 'sticky' || v === 'teach' || v === 'describe' || v === 'inside') setView({ k: v }); else if (v === 'point') setView({ k: 'controls', point: true }); else if (v.startsWith('inside:')) setView({ k: 'inside', q: v.slice(7) }); else if (v.startsWith('describe:')) setView({ k: 'describe', q: v.slice(9) }); else if (v === 'notes' || v === 'todo') setView({ k: 'notes', tab: v }); else if (v === 'snippet-new') setView({ k: 'snippet' }); else if (v === 'text') { setView({ k: 'root' }); setQ('ai'); } });
    const unPref = on<{ k: string; v: string }>('fm-pref', ({ k, v }) => { if (k === 'theme') { setTheme(v); applyTheme(v); } if (k === 'winkey') setWinkey(v === '1'); if (k === 'agent') setAgentId(v); });
    const unTm = on<Timer[]>('timers', setTmr);
    // the clear room around it (launcher.css) looks like the desktop: a click there is a click beside the launcher
    const beside = (e: MouseEvent) => { if (e.target === document.body || e.target === document.documentElement) api.hideLauncher(); };
    addEventListener('mousedown', beside);
    const unLook = watchLook(l => { api.launcherLook(l.width); setKeysOn(l.keys); });
    // Letters typed while the window was still opening were held back by the keyboard hook; they
    // go in front of whatever has been typed into the box since.
    const unType = on<string>('launcher-type', t => setQ(q => (t === '\b' ? q.slice(0, -1) : q + t)));
    // Dictation while the launcher is open: the words are handed over rather than typed as keys.
    // In the search box they go after what is there; elsewhere (a note, a form) at the caret.
    const unDict = on<string>('launcher-dictated', t => {
      setDict(null);
      const el = document.activeElement;
      if (viewRef.current.k !== 'root' && (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement)) {
        const before = el.value.slice(0, el.selectionStart ?? el.value.length);
        document.execCommand('insertText', false, before && !/\s$/.test(before) ? ' ' + t : t);
        return;
      }
      setQ(q => (q && !/\s$/.test(q) ? `${q} ${t}` : q + t));
      requestAnimationFrame(() => { const i = input.current; if (i) { i.focus(); i.setSelectionRange(i.value.length, i.value.length); } });
    });
    const unDictState = on<{ state: string; agent: boolean }>('dict-state', p => setDict(d => (!p.agent && (p.state === 'listening' || p.state === 'transcribing') ? { state: p.state, heard: d?.heard ?? '' } : null)));
    const unDictText = on<{ text: string }>('dict-text', p => setDict(d => (d ? { ...d, heard: p.text } : d)));
    const un = on<boolean>('launcher-show', there => { shownAt.current = Date.now(); prevK.current = 'root'; document.documentElement.dataset.nav = ''; reset(); setRev(r => r + 1); load(); requestAnimationFrame(() => { if (!there) stir(document.querySelector<HTMLElement>('.lch'), 'open'); input.current?.focus(); take(Date.now() + 600); }); });
    // the keys flow to Windows' focus from the moment the held ones are taken, so they are taken only when that is here: a page just made is shown a moment before
    const take = (until: number) => { if (!document.hasFocus() && Date.now() < until) return void setTimeout(take, 8, until); invoke<string>('launcher_typed').then(t => { if (t) setQ(q => t + q); }, () => {}); };
    // only now can it be told to show: a page made by the press of its key waits for this (nap.rs)
    Promise.all([un, unType, unOpen]).then(() => invoke('launcher_ready')).catch(() => {});
    return () => { clearInterval(retry); removeEventListener('mousedown', beside); [un, unType, unDict, unDictState, unDictText, unHide, unOpen, unPref, unLook, unTm, unWho].forEach(p => p.then(f => f())); };
  }, []);

  const agent = agents.find(a => a.id === agentId) ?? agents[0];
  const hide = () => api.hideLauncher();
  const [devs, setDevs] = useState<Device[]>([]);
  const [desks, setDesks] = useState<{ id: string; name: string; seats: unknown[] }[]>([]);
  const [taught, setTaught] = useState<Lesson[]>([]);
  const [awake, setAwake] = useState(false);
  const met = useMeet();
  const pals = usePals();
  useEffect(() => {
    const get = () => { invoke<typeof desks>('desks_list').then(l => { if (Array.isArray(l)) setDesks(l); }, () => {}); };
    get();
    invoke<{ on: boolean } | null>('awake_state').then(a => setAwake(!!a?.on), () => {});
    const learn = () => { lessons().then(setTaught); };
    learn();
    const un = [on('desks', get), on('teach', learn), on<{ on: boolean }>('awake', a => setAwake(a.on))];
    return () => { un.forEach(u => u.then(f => f())); };
  }, []);
  const quitAt = useRef(0);
  /** Quits; while a call, a recording or a download goes on, only when it is asked for again within a few seconds. */
  const quit = () => {
    const sure = Date.now() - quitAt.current < 5000;
    api.quit(sure).then(what => { if (what) { quitAt.current = Date.now(); say(T.quitAgain(what)); } });
  };
  const say = (t: string) => { setToast(t); setTimeout(() => setToast(x => (x === t ? '' : x)), 1600); };
  const copyAndClose = (text: string) => { store.copy(text); say(T.copied); setTimeout(hide, 350); };
  // asking MoonAgent from here: its model loads and reads ahead while the question is typed
  useEffect(() => { if (ai && agent) invoke(agent.id === 'moon' ? 'moon_warm' : 'voice_warm').catch(() => {}); }, [ai, agent?.id]);
  const askAgent = (text: string) => { if (agent && text.trim()) { emit('agent-ask', { agent: agent.id, text: text.trim() }); hide(); } };
  const toggleFav = (key: string) => setFavs(f => { const n = f.includes(key) ? f.filter(x => x !== key) : [...f, key]; pref.set('favs', JSON.stringify(n)); return n; });
  // restart, shut down and the Recycle Bin ask to "confirm", not to "delete"
  const confirmDel = (key: string, fn: () => void, ask = T.delAgain) => {
    if (pendingDel.current === key) { pendingDel.current = ''; fn(); return; }
    pendingDel.current = key; say(ask); setTimeout(() => { if (pendingDel.current === key) pendingDel.current = ''; }, 2500);
  };
  const favAct = (key: string, sep = true): Act => ({ id: 'fav', title: favs.includes(key) ? T.unfav : T.fav, icon: 'star', keys: ['Ctrl', 'Shift', 'F'], sep, run: () => toggleFav(key) });

  // A sentence that is done without a model says what it does while it is typed: "WhatsApp'ı bir saat sustur", "indirme bitince
  // bilgisayarı kapat". Enter has it done by MoonAgent, and the notch answers.
  const [deed, setDeed] = useState<{ q: string; what: string; wait: boolean } | null>(null);
  useEffect(() => {
    const raw = q.trim();
    if (ai || onlySnips || !/\s/.test(raw) || raw.length > 160) { setDeed(null); return; }
    let live = true;
    const t = setTimeout(() => Voice.explain(raw).then(r => { if (live) setDeed(r ? { q: raw, what: 'what' in r ? r.what : T.deedOwn, wait: 'wait' in r } : null); }, () => {}), 90);
    return () => { live = false; clearTimeout(t); };
  }, [q, ai, onlySnips]);

  // Top file matches for the root search (the index lives in Rust; a query takes a few ms).
  useEffect(() => {
    const raw = q.trim();
    if (ai || onlySnips || raw.length < 3) { setFileHits([]); return; }
    let live = true;
    const t = setTimeout(() => files.search(raw).then(h => {
      if (!live) return;
      const top = h.slice(0, 5);
      setFileHits(top);
      const want = top.map(x => x.path).filter(p => !fileIcons[p]);
      if (want.length) files.icons(want).then(m => live && setFileIcons(o => ({ ...o, ...m })));
    }), 90);
    return () => { live = false; clearTimeout(t); };
  }, [q, ai, onlySnips]);
  // What Windows' own Run box would make of it: %appdata%, a path, shell:startup, regedit (src-tauri/src/winrun.rs)
  const [ran, setRan] = useState<(Ran & { q: string }) | null>(null);
  useEffect(() => {
    const raw = q.trim();
    if (ai || onlySnips || !raw) { setRan(null); return; }
    let live = true;
    const t = setTimeout(() => api.winRead(raw).then(r => live && setRan(r && { ...r, q: raw }), () => {}), 40);
    return () => { live = false; clearTimeout(t); };
  }, [q, ai, onlySnips]);
  // Files and pictures that say the words, for somebody who remembers what was in one and not its name.
  useEffect(() => {
    const raw = q.trim();
    if (ai || onlySnips || raw.length < 3) { setInsideHits([]); return; }
    let live = true;
    const t = setTimeout(() => files.inside(raw).then(h => {
      if (!live) return;
      setInsideHits(h.slice(0, 8));
      if (h.length) files.icons(h.slice(0, 8).map(x => x.path)).then(m => live && setFileIcons(o => ({ ...o, ...m })), () => {});
    }, () => {}), 140);
    return () => { live = false; clearTimeout(t); };
  }, [q, ai, onlySnips]);

  useEffect(() => { if (!q) Mn.here().then(setMnHere, () => {}); }, [q === '']);
  // What MoonNotes' documents say: a search there takes ~170 ms, so only after a pause in the typing.
  useEffect(() => {
    const raw = q.trim();
    if (!mnHere || ai || onlySnips || raw.length < 3 || raw.startsWith('-')) { setNoteHits([]); return; }
    let live = true;
    const t = setTimeout(() => Mn.find(raw).then(h => { if (live) setNoteHits(h.slice(0, 3)); }, () => {}), 220);
    return () => { live = false; clearTimeout(t); };
  }, [q, ai, onlySnips, mnHere]);
  useEffect(() => {
    const raw = q.trim();
    if (ai || onlySnips || raw.length < 2 || raw.startsWith('-')) { setFamHits([]); return; }
    let live = true;
    const t = setTimeout(() => Sn.find(raw).then(h => { if (live) setFamHits((h ?? []).slice(0, 5)); }, () => {}), 160);
    return () => { live = false; clearTimeout(t); };
  }, [q, ai, onlySnips]);
  useEffect(() => {
    const raw = q.trim();
    if (ai || onlySnips || raw.length < 2 || raw.startsWith('-')) { setMbHits({ running: false, tabs: [], visited: [] }); return; }
    let live = true;
    const t = setTimeout(() => Mb.search(raw).then(r => { if (live && r) setMbHits(r); }, () => {}), 140);
    return () => { live = false; clearTimeout(t); };
  }, [q, ai, onlySnips]);

  // Running timers count down in the list, while there is someone to see it.
  useEffect(() => { if (!tmr.length) return; const id = setInterval(() => { if (!document.hidden) setTick(t => t + 1); }, 1000); return () => clearInterval(id); }, [tmr.length]);

  const index = useMemo(() => apps.map(indexed), [apps]);

  const num = ai ? null : calc(q.trim(), L);
  const conv = ai || num !== null ? null : convert(q, L);
  const dev = ai || num !== null || conv ? null : devTool(q, L);
  // "port 3000": who holds it, asked of Windows as it is typed (undefined while asking)
  const portQ = ai ? 0 : Number(/^port\s+(\d{1,5})$/i.exec(q.trim())?.[1] ?? 0);
  const [portOwner, setPortOwner] = useState<{ pid: number; name: string; path: string } | null | undefined>(undefined);
  useEffect(() => {
    setPortOwner(undefined);
    if (!portQ || portQ > 65535) return;
    let live = true;
    const id = window.setTimeout(() => invoke<{ pid: number; name: string; path: string } | null>('port_owner', { port: portQ }).then(o => { if (live) setPortOwner(o); }, () => {}), 120);
    return () => { live = false; clearTimeout(id); };
  }, [portQ]);
  const port = portQ && portOwner !== undefined
    ? { left: `port ${portQ}`, right: portOwner ? `${portOwner.name} · PID ${portOwner.pid}` : T.portFree, copy: portOwner ? String(portOwner.pid) : '', l1: T.port, l2: portOwner ? portOwner.path : T.portNone }
    : null;
  // a text job ("düzelt", "tr …"): its result shows in a card while the query stays as typed
  const [tx, setTx] = useState<{ q: string; task: TextTask | 'custom'; cmd?: AiCmd; sel: boolean; state: 'grab' | 'think' | 'done' | 'err'; out: string; src: string } | null>(null);
  const txRun = useRef(0);
  const runTx = (task: TextTask | 'custom', text: string, sel = !text, cmd?: AiCmd) => {
    const id = ++txRun.current, live = () => txRun.current === id;
    setSel(0);
    setTx({ q, task, cmd, sel, state: text ? 'think' : 'grab', out: '', src: text });
    (text ? Promise.resolve(text) : invoke<string>('sel_grab'))
      .then(src => { if (!live()) return ''; setTx(x => x && { ...x, state: 'think', src }); return invoke<string>('text_task', { task, text: src, prompt: cmd?.prompt }); })
      .then(out => { if (live()) setTx(x => x && { ...x, state: 'done', out }); }, e => { if (live()) setTx(x => x && { ...x, state: 'err', out: String(e) }); });
  };
  useEffect(() => { if (tx && tx.q !== q) { txRun.current++; setTx(null); } }, [q]);
  const txOn = !ai && tx && tx.q === q ? tx : null;
  const txPuts = !!txOn && txOn.sel && (txOn.task === 'custom' || replaces(txOn.task));
  const txActs: Act[] = !txOn ? [] : txOn.state === 'done' ? [
    ...(txPuts ? [{ id: 't1', title: T.txPut, icon: 'enter', keys: ['↵'], run: () => { invoke('sel_put', { text: txOn.out }).catch(() => {}); } }] : []),
    { id: 't2', title: T.txCopy, icon: 'copy', keys: txPuts ? ['Ctrl', 'Shift', 'C'] : ['↵'], run: () => copyAndClose(txOn.out) },
    { id: 't3', title: T.txType, icon: 'enter', keys: ['Ctrl', '↵'], run: () => api.typeText(txOn.out) },
    { id: 't4', title: T.txAgain, icon: 'refresh', keys: ['Ctrl', 'R'], sep: true, run: () => runTx(txOn.task, txOn.src, txOn.sel, txOn.cmd) },
  ] : txOn.state === 'err' ? [{ id: 't4', title: T.txAgain, icon: 'refresh', keys: ['↵'], run: () => runTx(txOn.task, txOn.src, txOn.sel, txOn.cmd) }] : [];
  useEffect(() => { if (conv?.kind === 'currency' && conv.pending) loadRates().then(() => setTick(t => t + 1)); }, [conv?.kind, conv?.pending, conv?.from, conv?.to]);
  const answer = txOn ? { left: '', right: '', copy: txOn.out, l1: '', l2: '' }
    : num !== null ? { left: q.trim(), right: nf(num), copy: String(num), l1: T.expr, l2: T.result }
    : conv ? { left: conv.from, right: conv.value !== null ? `${nf(conv.kind === 'currency' ? Math.round(conv.value * 100) / 100 : Number(conv.value.toPrecision(6)))} ${conv.unit}` : conv.kind === 'time' ? conv.unit : '…', copy: conv.value !== null ? String(Math.round(conv.value * 1e6) / 1e6) : conv.unit, l1: conv.kind === 'time' ? T.tz : conv.kind === 'unit' ? unitName(conv.fromUnit) ?? T.conv : curName(conv.fromUnit) ?? T.conv, l2: conv.kind === 'currency' ? (conv.value === null && ratesDown() ? T.noRates : conv.pending && !ratesStale() ? T.rates : [curName(conv.unit), conv.pending && conv.at ? T.rateOf(new Date(conv.at).toLocaleDateString(L === 'tr' ? 'tr-TR' : 'en-US', { day: 'numeric', month: 'short' })) : conv.src === 'ECB' ? T.ecb : T.live].filter(Boolean).join(' · ')) : conv.kind === 'time' ? conv.to.split('/').pop()!.replace(/_/g, ' ') : unitName(conv.unit) ?? T.unit }
    : dev ?? port;
  const value = answer;
  const calcActs: Act[] = value === null ? [] : txOn ? txActs : [
    { id: 'c1', title: T.copyAnswer, icon: 'copy', keys: ['↵'], run: () => { store.copy(value.copy); setFlash(T.copied); setTimeout(() => { setFlash(''); hide(); }, 400); } },
    { id: 'c2', title: T.pasteAnswer, icon: 'enter', keys: ['Ctrl', '↵'], run: () => api.typeText(value.copy) },
    { id: 'c3', title: T.copyExpr, icon: 'copy', keys: ['Ctrl', 'Shift', 'C'], run: () => copyAndClose(q.trim()) },
    ...(port && portOwner ? [{ id: 'c4', title: T.portKill(portOwner.name), icon: 'x', keys: ['Ctrl', 'Shift', 'K'], sep: true, run: () => confirmDel('port' + portOwner.pid, () => { invoke('port_kill', { pid: portOwner.pid }).then(() => { setFlash(T.portKilled); setPortOwner(null); setTimeout(() => setFlash(''), 900); }, e => { setFlash(String(e)); setTimeout(() => setFlash(''), 2200); }); }, T.confirm) }] : []),
  ];

  const hasAnswer = value !== null;
  const ytSpec = useMemo(() => (ai || onlySnips || hasAnswer ? null : parseYt(q)), [q, ai, onlySnips, hasAnswer]);
  useEffect(() => {
    if (!ytSpec) { setYtHits({ q: '', list: [] }); return; }
    let live = true;
    const targetQ = ytSpec.query;
    const t = setTimeout(() => {
      Yt.search(targetQ, 6).then(list => {
        if (!live) return;
        const safe = list ?? [];
        setYtHits({ q: targetQ, list: safe });
        safe.forEach(v => {
          if (ytThumbAsked.current.has(v.id)) return;
          ytThumbAsked.current.add(v.id);
          Yt.thumb(v.id).then(url => { if (url) setYtThumbs(old => ({ ...old, [v.id]: url })); }, () => {});
        });
      }, () => { if (live) setYtHits({ q: targetQ, list: [] }); });
    }, 300);
    return () => { live = false; clearTimeout(t); };
  }, [ytSpec?.query]);
  // Timers count down every second, so they are kept out of the list below, which would otherwise
  // be searched and ranked again each time. Cancelling one asks once more, as deleting does.
  const timerRows: Row[] = useMemo(() => {
    const qq = norm(q.trim());
    if (ai || onlySnips) return [];
    return tmr.filter(t => !qq || score(t.label, qq) >= 2).map(t => ({ key: 't' + t.id, sec: T.timers, title: t.label, sub: t.alarm ? T.rings(ringsAt(t.ends, Date.now(), L)) : T.left(clock(t.ends - Date.now())), tag: T.timers, icon: 'timer', color: '#b8452f', acts: [
      { id: 'cancel', title: T.cancelTimer, icon: 'x', keys: ['↵'], run: () => confirmDel('t' + t.id, () => Tm.cancel(t.id), T.cancelAgain) },
    ] }));
  }, [tmr, tick, q, ai, onlySnips]);
  const found: Row[] = useMemo(() => {
    if (ai) return [];
    const raw = q.trim();
    const qq = norm(raw);
    const out: Row[] = [];
    const appRow = (a: App, sec: string): Row => {
      const key = 'a' + a.id;
      return { key, sec, appId: a.id, title: a.name, tag: T.app, icon: 'app', color: `hsl(${hue(a.name)} 45% 38%)`, letter: a.name.trim()[0]?.toUpperCase(), acts: [
        { id: 'open', title: T.openApp, icon: 'ext', keys: ['↵'], run: () => { api.launch(a.id); hide(); } },
        { id: 'admin', title: T.admin, icon: 'shield', keys: ['Ctrl', 'Shift', '↵'], run: () => { api.launch(a.id, true); hide(); } },
        favAct(key),
        { id: 'name', title: T.copyName, icon: 'copy', keys: ['Alt', 'Shift', 'C'], run: () => copyAndClose(a.name) },
        { id: 'un', title: T.uninstall, icon: 'trash', sep: true, run: () => { api.open('ms-settings:appsfeatures'); hide(); } },
      ] };
    };
    const palRow = (p: Pal, sec: string): Row => {
      const key = 'pal-' + p.id, open = () => { hide(); invoke('call_open', { conv: p.id }).catch(() => {}); };
      const did = (job: Promise<unknown>, told: string) => job.then(() => { say(told); setTimeout(hide, 700); }, e => say(callWhy(e)));
      return { key, sec, pal: p, title: p.name, sub: p.on ? doing(p.status) || (p.group ? '' : CT.online) : CT.away, tag: p.group ? T.palRoom : T.palTag, icon: 'chats', color: '', acts: [
        { id: 'write', title: T.palWrite, icon: 'pen', keys: ['↵'], run: () => setQ('@' + p.name + ' ') },
        { id: 'open', title: T.palOpen, icon: 'chats', keys: ['Ctrl', '↵'], run: open },
        ...(p.on ? [{ id: 'call', title: T.palCall, icon: 'phone', keys: ['Ctrl', 'Shift', 'C'], run: () => { callDo({ do: 'start', conv: p.id }).then(open, e => say(callWhy(e))); } }] : []),
        ...(p.on && p.status?.doing?.kind === 'music' ? [{ id: 'hear', title: T.palHear, icon: 'phones', run: () => { did(listen(p.id), CT.hWith(p.name)); } }] : []),
        ...(p.on && !p.group ? [{ id: 'wave', title: T.palWave, icon: 'hand', run: () => { did(callDo({ do: 'nudge', to: p.id, kind: 'wave' }), T.palWaved(p.name)); } }] : []),
        favAct(key),
      ] };
    };
    const snipRow = (x: Snippet, sec = T.snips): Row => {
      const key = 's' + x.id;
      return { key, sec, title: x.name, sub: x.keyword || x.text.replace(/\s+/g, ' ').slice(0, 60), tag: T.snip, icon: 'doc', color: '#8a3a2c', acts: [
        { id: 'paste', title: T.paste, icon: 'enter', keys: ['↵'], run: () => store.pasteSnippet(x.id) },
        // copied as it would be pasted: {date}, {clipboard} and the rest filled in
        { id: 'copy', title: T.copy, icon: 'copy', keys: ['Ctrl', '↵'], run: () => store.preview(x.text).then(t => copyAndClose(t ?? x.text), () => copyAndClose(x.text)) },
        { id: 'edit', title: T.edit, icon: 'pen', keys: ['Ctrl', 'E'], sep: true, run: () => setView({ k: 'snippet', item: x }) },
        favAct(key, false),
        { id: 'del', title: T.del, icon: 'trash', keys: ['Ctrl', 'X'], sep: true, run: () => confirmDel(key, () => store.deleteSnippet(x.id).then(load)) },
      ] };
    };
    const linkRow = (x: Quicklink, query: string, sec = T.results): Row => {
      const key = 'l' + x.id;
      const needs = x.url.includes('{query}');
      const go = () => { if (needs && !query) { setQ((x.keyword || x.name) + ' '); return; } store.openLink(x.id, query); };
      return { key, sec, title: query ? `${x.name}: “${query}”` : x.name, sub: query ? undefined : x.keyword, tag: T.link, icon: 'link', color: '#3b5bd8', acts: [
        { id: 'open', title: T.openLink, icon: 'ext', keys: ['↵'], run: go },
        { id: 'copy', title: T.copyUrl, icon: 'copy', keys: ['Ctrl', 'Shift', 'C'], run: () => store.linkUrl(x.id, query).then(copyAndClose).catch(() => {}) },
        { id: 'edit', title: T.edit, icon: 'pen', keys: ['Ctrl', 'E'], sep: true, run: () => setView({ k: 'link', item: x }) },
        favAct(key, false),
        { id: 'del', title: T.del, icon: 'trash', keys: ['Ctrl', 'X'], sep: true, run: () => confirmDel(key, () => store.deleteLink(x.id).then(load)) },
      ] };
    };
    const cmd = (key: string, title: string, icon: string, color: string, run: () => void, cid?: string, act = T.open): Row => ({ key, cid, sec: T.cmd, title, sub: cid && aliases[cid] ? aliases[cid] : undefined, tag: T.cmd, icon, color, acts: [{ id: 'open', title: act, icon: act === T.open ? 'ext' : 'enter', keys: ['↵'], run }, favAct(key)] });
    const sysCmd = (id: string, title: string, icon: string, danger = false): Row => ({ ...cmd('sys-' + id, title, icon, danger ? '#7a2630' : '#4b5563', () => (danger ? confirmDel('sys-' + id, () => system.run(id), T.confirm) : system.run(id)), 'sys:' + id, T.run), tag: T.sys });
    const cmds = [
      cmd('c-ns', T.newSnippet, 'pen', '#5b2b8a', () => setView({ k: 'snippet' }), 'snippet-new'),
      cmd('c-ss', T.searchSnips, 'doc', '#8a3a2c', () => { setOnlySnips(true); setQ(''); }),
      cmd('c-nl', T.newLink, 'link', '#3b5bd8', () => setView({ k: 'link' })),
      cmd('c-clip', T.clip, 'clip', '#b8452f', () => setView({ k: 'clip' }), 'clip'),
      cmd('c-emoji', T.emoji, 'smile', '#c98a1b', () => setView({ k: 'emoji' }), 'emoji'),
      cmd('c-files', T.files, 'folder', '#2f7d5b', () => setView({ k: 'files' }), 'files'),
      cmd('c-text', T.textCmd, 'sparkle', '#9c1d2a', () => setQ('ai'), 'text'),
      cmd('c-live', T.liveCmd, 'eye', '#2f7d5b', () => { hide(); live.start(); }, 'live'),
      cmd('c-lens', T.lensCmd, 'search', '#3b5bd8', () => { lens.open(); }, 'lens'),
      cmd('c-snap', T.snapCmd, 'crop', '#9c1d2a', () => { snap.start('snap'); }, 'snap'),
      cmd('c-words', T.wordsCmd, 'type', '#9c1d2a', () => { snap.start('snap:text'); }, 'snap:text'),
      cmd('c-color', T.colorCmd, 'drop', '#9c1d2a', () => { snap.start('snap:color'); }, 'snap:color'),
      cmd('c-full', T.fullCmd, 'full', '#9c1d2a', () => { snap.start('snap:full'); }, 'snap:full'),
      cmd('c-film', T.filmCmd, 'cam', '#9c1d2a', () => { snap.start('snap:film'); }, 'snap:film'),
      cmd('c-meet', met.since ? T.meetStop : T.meetCmd, 'mic', '#1f8f5a', () => { const go = () => meet.toggle().then(hide, e => say(String(e))); met.since ? go() : withLuna('meet', go); }, 'meet', met.since ? T.run : T.start),
      cmd('c-meets', T.meetsCmd, 'mic', '#1f8f5a', () => setView({ k: 'meets' }), 'meets'),
      cmd('c-draw', T.drawCmd, 'pen', '#9c1d2a', () => { snap.start('snap:draw'); }, 'snap:draw'),
      cmd('c-shots', T.shotsCmd, 'image', '#9c1d2a', () => setView({ k: 'shots' }), 'shots'),
      cmd('c-long', T.longCmd, 'below', '#9c1d2a', () => { snap.start('snap:long'); }, 'snap:long'),
      cmd('c-watch', T.watchCmd, 'eye', '#9c1d2a', () => { snap.start('snap:watch'); }, 'snap:watch'),
      cmd('c-mini', T.miniCmd, 'tiny', '#9c1d2a', () => { snap.start('snap:mini'); }, 'snap:mini'),
      cmd('c-controls', T.controlsCmd, 'square', '#4b5563', () => setView({ k: 'controls' }), 'controls'),
      cmd('c-sheet', T.sheetCmd, 'calc', '#3f4650', () => setView({ k: 'sheet' }), 'sheet'),
      cmd('c-tidy', T.tidyCmd, 'down', '#2f7d5b', () => setView({ k: 'tidy' }), 'tidy'),
      cmd('c-sticky', T.stickyCmd, 'pin', '#c98a1b', () => setView({ k: 'sticky' }), 'sticky'),
      cmd('c-subs', T.subsCmd, 'chats', '#2f7d5b', () => { hide(); invoke('hotkey_try', { cmd: 'subs' }).catch(() => {}); }, 'subs', T.run),
      cmd('c-teach', T.teachCmd, 'bulb', '#5b2b8a', () => { hide(); invoke('teach_watch').catch(e => say(String(e))); }, 'teach:new', T.start),
      cmd('c-taught', T.taughtCmd, 'bulb', '#5b2b8a', () => setView({ k: 'teach' }), 'teach'),
      cmd('c-describe', T.describeCmd, 'search', '#3b5bd8', () => setView({ k: 'describe' }), 'describe'),
      cmd('c-point', T.pointCmd, 'eye', '#4b5563', () => setView({ k: 'controls', point: true }), 'point'),
      cmd('c-inside', T.insideCmd, 'play', '#9c1d2a', () => setView({ k: 'inside' }), 'inside'),
      cmd('c-time', T.timeCmd, 'timer', '#3f4650', () => setView({ k: 'time' }), 'time'),
      cmd('c-notes', T.notesCmd, 'pen', '#9c1d2a', () => setView({ k: 'notes', tab: 'notes' }), 'notes'),
      cmd('c-todo', T.todoCmd, 'check', '#9c1d2a', () => setView({ k: 'notes', tab: 'todo' }), 'todo'),
      cmd('c-apps', T.familyCmd, 'moon', '#9c1d2a', () => setView({ k: 'apps' }), 'apps'),
      cmd('c-call', T.callCmd, 'phone', '#1f8f5a', () => { hide(); invoke('call_open', { conv: null }).catch(() => {}); }, 'call'),
      cmd('c-play', T.playCmd, 'play', '#5b2b8a', () => { hide(); invoke('play_open').catch(() => {}); }, 'play'),
      cmd('c-away', T.awayCmd, 'timer', '#4b5563', () => { invoke<boolean>('away_again').then(ok => (ok ? hide() : say(T.awayNone)), () => say(T.awayNone)); }, 'away'),
      cmd('c-help', T.helpCmd, 'keyb', '#4b5563', () => setView({ k: 'help' }), 'help'),
    ];
    // the desks: the windows and their places, set up by a press
    for (const d of desks) {
      const key = 'desk-' + d.id, c = cmd(key, T.desk(d.name), 'desk', '#3b5bd8', () => { hide(); invoke('desk_open', { id: d.id }).catch(() => {}); }, 'desk:' + d.id, T.deskOpen);
      cmds.push({ ...c, sub: c.sub ?? T.deskSub(d.seats.length), tag: T.deskTag, acts: [...c.acts, { id: 'del', title: T.del, icon: 'trash', keys: ['Ctrl', 'X'], sep: true, run: () => confirmDel(key, () => { invoke('desk_delete', { id: d.id }).catch(() => {}); }) }] });
    }
    for (const l of taught) cmds.push({ ...cmd('teach-' + l.id, l.name, 'bulb', '#5b2b8a', () => { hide(); invoke('teach_run', { id: l.id }).catch(e => say(String(e))); }, 'teach:' + l.id, T.run), tag: T.taughtTag });
    if (pals.length) cmds.push(cmd('c-pal', T.palCmd, 'chats', '#1f8f5a', () => setQ('@'), 'pal-write'));
    cmds.push(cmd('c-desk', T.deskNew, 'desk', '#3b5bd8', () => setView({ k: 'desk' })));
    if (desks.length) cmds.push(cmd('c-deskback', T.deskBack, 'undo', '#3b5bd8', () => { hide(); invoke('desk_back').catch(() => {}); }, 'desk-back', T.run));
    // what a paired phone or PC that is here can be asked
    for (const d of devs) {
      const phone = d.os === 'android' || d.os === 'ios', icon = phone ? 'mobile' : 'screen';
      const ask = (what: string) => () => { say(T.devBusy(d.name)); invoke<string>('device_do', { what, id: d.id, name: d.name }).then(t => { say(t); setTimeout(hide, 1100); }, e => say(String(e))); };
      cmds.push(cmd('dev-page-' + d.id, T.devPage(d.name), icon, '#3b5bd8', ask('page')), cmd('dev-clip-' + d.id, T.devClip(d.name), icon, '#b8452f', ask('clip')));
      if (phone) cmds.push(cmd('dev-ring-' + d.id, T.devRing(d.name), icon, '#1f8f5a', ask('ring')));
    }
    const sys = [
      sysCmd('lock', T.lock, 'lock'), sysCmd('sleep', T.sleep, 'moon'), sysCmd('restart', T.restart, 'refresh', true), sysCmd('shutdown', T.shutdown, 'power', true),
      sysCmd('sign-out', T.signout, 'ext', true), sysCmd('empty-trash', T.trash, 'trash', true), sysCmd('dark-mode', T.dark, 'sun'), sysCmd('awake', awake ? T.awakeOff : T.awake, 'cup'),
      sysCmd('volume-up', T.volUp, 'vol'), sysCmd('volume-down', T.volDown, 'vol'), sysCmd('mute', T.mute, 'mute'),
    ];
    const wmRow = (w: (typeof WM)[number]): Row => ({ key: 'w-' + w.id, cid: 'wm:' + w.id, sec: T.results, title: w.title, tag: T.win, icon: 'win', color: '#4b5563', acts: [
      { id: 'run', title: T.run, icon: 'enter', keys: ['↵'], run: () => { hide(); wm(w.id).catch(() => {}); } }, favAct('w-' + w.id),
    ] });
    const pageRow = (id: Page): Row => ({ ...cmd('pg-' + id, PG[L].page[id], 'moon', '#4b5563', () => { hide(); settings.open(id).catch(() => {}); }), tag: PG[L].tag });
    const winRow = (id: string, title: string): Row => ({ ...cmd('pgw-' + id, title, 'win', '#3b5bd8', () => { hide(); api.open('ms-settings:' + id); }), tag: WP[L].tag });
    const placeRow = (id: string, title: string): Row => ({ ...cmd('pgp-' + id, title, id === 'trash' ? 'trash' : 'folder', '#3b5bd8', () => { hide(); system.run('open:' + id).catch(() => {}); }), tag: WP[L].place });
    const byKey = (k: string) => {
      if (k.startsWith('pgp-')) { const w = PLACES.find(w => w[0] === k.slice(4)); return w && { ...placeRow(w[0], w[L === 'tr' ? 1 : 2]), sec: T.favs }; }
      if (k.startsWith('pgw-')) { const w = WIN.find(w => w[0] === k.slice(4)); return w && { ...winRow(w[0], w[L === 'tr' ? 1 : 2]), sec: T.favs }; }
      if (k.startsWith('pg-')) { const id = k.slice(3) as Page; return id in PG[L].page ? { ...pageRow(id), sec: T.favs } : undefined; }
      if (k.startsWith('a')) { const a = apps.find(x => 'a' + x.id === k); return a && appRow(a, T.favs); }
      // "sys-lock" starts with an s too: system commands are looked up with the commands below
      if (k.startsWith('s') && !k.startsWith('sys-')) { const s = snips.find(x => 's' + x.id === k); return s && snipRow(s, T.favs); }
      if (k.startsWith('l')) { const l = links.find(x => 'l' + x.id === k); return l && linkRow(l, '', T.favs); }
      if (k.startsWith('pal-')) { const p = pals.find(x => 'pal-' + x.id === k); return p && palRow(p, T.favs); }
      if (k.startsWith('w-')) { const w = WM.find(x => 'w-' + x.id === k); return w && { ...wmRow(w), sec: T.favs }; }
      const c = [...cmds, ...sys].find(x => x.key === k); return c && { ...c, sec: T.favs };
    };

    // "@elif geliyorum": one line to a friend, sent from here
    const to = onlySnips ? null : toPal(q, pals);
    if (to) {
      const p = to.pal;
      if (p && to.text) out.push({ key: 'pal-say', sec: T.palSec, pal: p, title: to.text, sub: p.on ? undefined : T.palLater(p.name), tag: T.palTo(p.name), icon: 'send', color: '', acts: [
        { id: 'send', title: T.palAct, icon: 'send', keys: ['↵'], run: () => { callDo({ do: 'say', conv: p.id, text: to.text, re: null }).then(() => { setQ(''); say(p.on ? T.palSent(p.name) : T.palLater(p.name)); setTimeout(hide, 800); }, e => say(callWhy(e))); } },
        { id: 'open', title: T.palOpen, icon: 'chats', keys: ['Ctrl', '↵'], run: () => { hide(); invoke('call_open', { conv: p.id }).catch(() => {}); } },
      ] });
      if (to.at) {
        const l = p ? [p] : pals.filter(x => !to.part || loose(x.name).split(/\s+/).some(w => w.startsWith(to.part)) || loose(x.name).startsWith(to.part));
        if (!(p && to.text)) l.slice(0, 9).forEach(x => out.push(p ? { ...palRow(x, T.palSec), sub: T.palPh } : palRow(x, T.palSec)));
        return out;
      }
    }

    if (onlySnips) {
      const parts = qq.split(/\s+/).filter(Boolean);
      snips.map(x => {
        const all = norm(x.name + ' ' + x.keyword + ' ' + x.text);
        return { x, s: !qq ? 1 : score(x.name + ' ' + x.keyword, qq, true) || (parts.every(p => all.includes(p)) ? 0.5 : 0) };
      }).filter(({ s }) => s > 0).sort((a, b) => b.s - a.s || b.x.uses - a.x.uses).forEach(({ x }) => out.push(snipRow(x)));
      return out;
    }
    if (!qq) {
      favs.map(byKey).forEach(r => r && out.push(r));
      const seen = new Set(out.map(r => r.key));
      // Adaptive suggestions: combine time-of-day, context, Markov transitions and decayed frecency
      // with app usage counts so the most likely next items rise to the top automatically.
      const sugg: { r: Row; s: number }[] = [];
      for (const [k, b] of Object.entries(habits.boosts)) {
        if (seen.has(k) || b <= 0 || !learnable(k)) continue;
        const r = byKey(k);
        if (r) sugg.push({ r: { ...r, sec: T.sugg }, s: b + 1 });
      }
      apps.filter(a => a.uses > 0 && !seen.has('a' + a.id)).forEach(a => {
        const k = 'a' + a.id;
        if (!sugg.some(x => x.r.key === k)) sugg.push({ r: appRow(a, T.sugg), s: Math.min(a.uses, 20) / 40 });
      });
      sugg.sort((a, b) => b.s - a.s).slice(0, 6).forEach(({ r }) => { seen.add(r.key); out.push(r); });
      cmds.filter(c => !seen.has(c.key)).forEach(c => out.push({ ...c, sec: T.cmd }));
      apps.filter(a => a.uses === 0 && !seen.has('a' + a.id)).slice(0, 40).forEach(a => out.push(appRow(a, T.apps)));
      return out;
    }
    // "yt kedi": a quicklink keyword followed by a query goes first (except yt/youtube when live YouTube results show above it).
    const sp = raw.indexOf(' ');
    const ytMatch = ytSpec && ytHits.q === ytSpec.query ? ytHits.list : [];
    const ytRows: Row[] = ytMatch.map(v => {
      const watchUrl = `https://www.youtube.com/watch?v=${v.id}`;
      const music = !!ytSpec?.music;
      const defaultBg = music || musicPlayerBg;
      const altBg = !defaultBg;
      return {
        key: 'yt-' + v.id,
        sec: T.ytSec,
        title: v.title,
        sub: [v.channel, v.views].filter(Boolean).join(' · '),
        tag: v.duration || 'YouTube',
        icon: 'play',
        color: '#c92a2a',
        thumb: ytThumbs[v.id] || v.thumb || undefined,
        acts: [
          { id: 'play', title: defaultBg ? T.ytPlayBg : T.ytPlay, icon: 'play', keys: ['↵'], run: () => { Yt.playNow(v.id, music, defaultBg).catch(() => api.open(watchUrl)); hide(); } },
          { id: 'alt', title: altBg ? T.ytPlayBg : T.ytPlayMb, icon: altBg ? 'vol' : 'globe', keys: ['Ctrl', '↵'], run: () => { Yt.playNow(v.id, music, altBg).catch(() => api.open(watchUrl)); hide(); } },
          { id: 'copy', title: T.copyUrl, icon: 'copy', keys: ['Ctrl', 'Shift', 'C'], run: () => copyAndClose(watchUrl) },
        ],
      };
    });
    if (ytSpec && ytRows.length) {
      out.push(...ytRows);
      const ytLink = links.find(x => x.id === 'youtube');
      if (ytLink) out.push({ ...linkRow(ytLink, ytSpec.query, T.ytSec), key: 'yt-all', title: T.ytAll, sub: ytSpec.query, tag: 'YouTube', icon: 'globe', color: '#c92a2a' });
    }
    if (sp > 0) {
      const kw = fold(raw.slice(0, sp)), rest = raw.slice(sp + 1).trim();
      const hit = links.find(x => x.keyword && fold(x.keyword) === kw);
      const skipYtQuick = ytRows.length > 0 && (kw === 'yt' || kw === 'youtube');
      if (hit && rest && !skipYtQuick) out.push(linkRow(hit, rest));
    }
    const cue = uncap(raw);
    // "todo buy milk" / "yapılacak süt al" goes straight onto the list, "note …" / "not …" into a note
    const td = /^(?:todo|to-do|yapılacak|yapilacak|yapılacaklar|yapilacaklar)\s+(.+)$/i.exec(raw);
    if (td) {
      const text = td[1].trim();
      out.push({ key: 'todo-new', sec: T.results, title: T.addTodo(text), tag: T.todoCmd, icon: 'check', color: '#9c1d2a', acts: [
        { id: 'add', title: T.add, icon: 'check', keys: ['↵'], run: () => { Nt.saveTodo({ text }).then(() => setView({ k: 'notes', tab: 'todo' }), () => {}); } },
      ] });
    }
    const nt = /^(?:note|not)\s+(.+)$/i.exec(raw);
    // ("not defteri" is an app, not a note that says "defteri", and "not yapıştır" is the sticky note)
    if (nt && !/^yap[ıi]şt[ıi]r$/i.test(nt[1].trim()) && !apps.some(a => loose(a.name).startsWith(loose(raw)))) {
      const text = nt[1].trim();
      const local = () => { Nt.save({ text }).then(() => setView({ k: 'notes', tab: 'notes' }), () => {}); };
      out.push({ key: 'note-new', sec: T.results, title: mnHere ? T.addNoteMn(text) : T.addNote(text), tag: mnHere ? 'MoonNotes' : T.notesCmd, icon: 'pen', color: '#9c1d2a', acts: [
        { id: 'add', title: T.add, icon: 'pen', keys: ['↵'], run: () => { if (!mnHere) { local(); return; } Mn.capture(text).then(ok => { if (!ok) { local(); return; } setQ(''); say(T.savedMn); setTimeout(hide, 650); }, local); } },
      ] });
    }
    if (isUrl(raw)) out.push({ key: 'url', sec: T.results, title: T.openUrl(raw), tag: T.web, icon: 'globe', color: '#3b74d8', acts: [
      { id: 'open', title: T.openLink, icon: 'ext', keys: ['↵'], run: () => { api.open(/^https?:/i.test(raw) ? raw : 'https://' + raw); hide(); } },
      { id: 'copy', title: T.copyUrl, icon: 'copy', keys: ['Ctrl', 'Shift', 'C'], run: () => copyAndClose(raw) },
    ] });
    const run = ran?.q === raw ? ran : null;
    const runRows = () => {
      if (!run) return;
      const prog = run.kind === 'program' || run.kind === 'file', go = (admin: boolean) => { api.winRun(raw, admin).then(hide, e => say(String(e))); };
      if (run.kind !== 'part') out.push({ key: 'run', sec: T.results, title: run.kind === 'program' ? raw : run.target, sub: run.kind === 'program' ? run.target : '', tag: T.runKind[run.kind], icon: prog ? 'win' : 'folder', color: '#4b5563', acts: [
        { id: 'open', title: T.open, icon: 'ext', keys: ['↵'], run: () => go(false) },
        ...(prog ? [{ id: 'admin', title: T.admin, icon: 'shield', keys: ['Ctrl', 'Shift', '↵'], run: () => go(true) }] : []),
        { id: 'path', title: T.copyPath, icon: 'copy', keys: ['Ctrl', 'Alt', 'C'], run: () => copyAndClose(run.target) },
      ] });
      run.inside.forEach(f => out.push({ key: 'run' + f.path, sec: T.results, title: f.name, sub: '', tag: f.dir ? T.folder : T.file, icon: f.dir ? 'folder' : 'doc', color: '#3f4650', acts: [
        { id: 'open', title: T.open, icon: 'ext', keys: ['↵'], run: () => { api.open(f.path); hide(); } },
        { id: 'reveal', title: T.reveal, icon: 'folder', keys: ['Ctrl', '↵'], run: () => { files.reveal(f.path); hide(); } },
        { id: 'path', title: T.copyPath, icon: 'copy', keys: ['Ctrl', 'Alt', 'C'], run: () => copyAndClose(f.path) },
      ] }));
    };
    if (run && run.kind !== 'program') runRows();
    // "yardım", "help", "kısayollar": the cheat sheet ("?" alone opens it straight away)
    if (/^(?:help|yard[ıi]m|k[ıi]sayol(?:lar)?|shortcuts?|ipu[çc]lar[ıi]|tips?)$/i.test(cue)) out.push({ ...cmds.find(c => c.key === 'c-help')!, key: 'help-q', sec: T.results });
    // "timer 5m tea" / "zamanlayıcı 5 dk çay"
    const tm = /^(?:timer|zamanlayıcı|zamanlayici|sayaç|sayac)\s+((?:\d+(?:[.,]\d+|(?::\d{2}){1,2})?\s*(?:saniye|saat|dakika|dak|dk|sn|sa|seconds?|secs?|minutes?|mins?|hours?|hrs?|h|m|s)?(?:l[ıiuü]k)?(?!\p{L})\s*)+)(.*)$/iu.exec(cue);
    // ("30 dakika sonra bilgisayarı kapat" is no timer: what it says is done then)
    const st = tm || hasAnswer || (deed?.wait && deed.q === raw) ? null : spokenTimer(raw);
    const ask = () => { emit('agent-ask', { agent: 'moon', text: raw }); hide(); };
    if ((tm && secs(tm[1])) || st) {
      const d = tm ? secs(tm[1]) : st!.d, label = tm ? raw.slice(raw.length - tm[2].length).trim() : st!.label;
      out.push({ key: 'timer-new', sec: T.results, title: T.timer(span(d), label), tag: T.timers, icon: 'timer', color: '#b8452f', acts: [
        { id: 'start', title: T.start, icon: 'timer', keys: ['↵'], run: () => { const go = () => { Tm.start(d + 's', label); hide(); }; if (st) Voice.explain(raw).then(r => (r && 'wait' in r ? ask() : go()), go); else go(); } },
      ] });
    }
    // "focus 25", "odak", "pomodoro 50": a timer, with brown noise under it if wanted
    const fc = /^(?:focus|odak|odaklan|pomodoro)(?:\s+(\d{1,3}))?\s*(?:dk|dakika|m|min|minutes?)?$/i.exec(cue);
    if (fc) {
      const m = Math.min(240, Math.max(1, Number(fc[1] ?? 25)));
      const go = (noise: boolean) => Tm.start(m + 'm', T.focusLabel).then(t => { if (noise) focus.noise(true, t.id).catch(() => {}); }, () => {});
      out.push({ key: 'focus', sec: T.results, title: T.focus(m), tag: T.focusSub, icon: 'timer', color: '#2f7d5b', acts: [
        { id: 'quiet', title: T.focusQuiet, icon: 'timer', keys: ['↵'], run: () => { go(false); hide(); } },
        { id: 'noise', title: T.focusNoise, icon: 'vol', keys: ['Ctrl', '↵'], run: () => { go(true); hide(); } },
        { id: 'stop', title: T.focusStop, icon: 'mute', keys: ['Ctrl', 'Shift', 'S'], sep: true, run: () => { focus.noise(false).catch(() => {}); hide(); } },
      ] });
    }
    // "düzelt", "özetle", "tr merhaba": the model works on the selection or on the text typed
    const tt = textTask(raw);
    if (tt) tt.tasks.forEach(t => out.push({ key: 'tx-' + t, sec: T.results, title: tt.text ? `${T.txOn[t]}: “${tt.text.length > 40 ? tt.text.slice(0, 40) + '…' : tt.text}”` : T.txSel[t], tag: T.txTag, icon: 'sparkle', color: '#9c1d2a', acts: [
      { id: 'run', title: T.txRun, icon: 'enter', keys: ['↵'], run: () => runTx(t, tt.text) },
    ] }));
    // the user's own commands from Settings: "mail toplantı ertelendi"
    const cc = customTask(raw, getLook().aiCmds ?? []);
    if (cc) {
      const name = cc.cmd.name.trim() || cc.cmd.key;
      out.push({ key: 'txc-' + cc.cmd.id, sec: T.results, title: cc.text ? `${name}: “${cc.text.length > 40 ? cc.text.slice(0, 40) + '…' : cc.text}”` : T.txCustom(name), tag: T.txTag, icon: 'sparkle', color: '#9c1d2a', acts: [
        { id: 'run', title: T.txRun, icon: 'enter', keys: ['↵'], run: () => runTx('custom', cc.text, !cc.text, cc.cmd) },
      ] });
    }
    // "emoji kalp" / ":ateş": the best few emoji right here, the rest one step away.
    const em = /^(?:emoji|:)\s*(\S.*)$/i.exec(cue);
    if (em) {
      findEmoji(em[1]).slice(0, 6).forEach(e => {
        const u = toned(e);
        out.push({ key: 'e' + e.u, sec: T.results, title: nameOf(e), tag: 'Emoji', icon: 'smile', color: '', emo: u, acts: [
          { id: 'paste', title: T.paste, icon: 'enter', keys: ['↵'], run: () => { rememberEmoji(u); api.typeText(u); } },
          { id: 'copy', title: T.copy, icon: 'copy', keys: ['Ctrl', '↵'], run: () => { rememberEmoji(u); copyAndClose(u); } },
        ] });
      });
      out.push({ ...cmds.find(c => c.key === 'c-emoji')!, key: 'e-more', sec: T.results, title: T.emojiAll(em[1]), acts: [{ id: 'open', title: T.open, icon: 'ext', keys: ['↵'], run: () => setView({ k: 'emoji', q: em[1] }) }] });
    }
    const gr = graphOf(raw);
    if (gr && curve(gr)) out.push({ key: 'graph', sec: T.results, title: raw, sub: T.graphSub, tag: T.graph, icon: 'pulse', color: '#4b5563', acts: [
      { id: 'table', title: T.graphCopy, icon: 'copy', keys: ['↵'], run: () => { const s = spanOf(gr); copyAndClose(['x\ty', ...plot(curve(gr)!, -s, s, 40).pts.flatMap(p => (p ? [p.map(v => +v.toPrecision(10)).map(v => (L === 'tr' ? String(v).replace('.', ',') : v)).join('\t')] : []))].join('\n')); } },
    ] });
    // "gözle tamamlandı", "watch done": a place on the screen, until that stands there
    const eye = /^(?:gözle|watch\s+for)\s+(.{2,40})$/i.exec(raw)?.[1].trim();
    if (eye) out.push({ ...cmd('watch-for', T.watchFor(eye), 'eye', '#9c1d2a', () => { snap.start('snap:watch:' + eye); }), sec: T.results });
    const code = qrText(raw);
    if (code) out.push({ key: 'qr', sec: T.results, title: T.qrOf(code), tag: 'QR', icon: 'image', color: '#4b5563', acts: [
      { id: 'pic', title: T.qrCopy, icon: 'image', keys: ['↵'], run: () => { invoke<boolean>('qr_copy', { text: code }).then(ok => { say(ok ? T.copied : T.qrLong); if (ok) setTimeout(hide, 650); }, () => {}); } },
      { id: 'copy', title: T.copy, icon: 'copy', keys: ['Ctrl', '↵'], run: () => copyAndClose(code) },
    ] });
    // "vol 40" / "ses 40"
    const vm = /^(?:vol|volume|ses)\s+(\d{1,3})%?$/i.exec(raw);
    if (vm) {
      const n = Math.min(100, +vm[1]);
      out.push({ key: 'vol-set', sec: T.results, title: T.setVol(n), tag: T.sys, icon: 'vol', color: '#4b5563', acts: [{ id: 'set', title: T.run, icon: 'enter', keys: ['↵'], run: () => system.run('volume:' + n) }] });
    }
    // "uyanık 2 saat", "awake 90m": kept awake for that long
    const aw = /^(?:awake|uyan[ıi]k|caffeine)\s+(\d.*)$/i.exec(cue), awFor = aw ? secs(aw[1]) : 0;
    if (awFor) out.push({ key: 'awake-for', sec: T.results, title: T.awakeFor(span(awFor)), sub: T.awakeSub, tag: T.sys, icon: 'cup', color: '#4b5563', acts: [{ id: 'set', title: T.run, icon: 'enter', keys: ['↵'], run: () => { hide(); invoke('awake_set', { minutes: Math.max(1, Math.round(awFor / 60)) }).catch(() => {}); } }] });
    /** `sure`: found as typed; the others are guesses at a slip of the fingers (see rank.ts). */
    if (deed && deed.q === raw && !out.length) out.push({ key: 'deed', sec: T.results, title: deed.what, tag: 'MoonAgent', icon: 'sparkle', color: '#9c1d2a', acts: [{ id: 'do', title: T.run, icon: 'enter', keys: ['↵'], run: ask }] });
    const ranked: { r: Row; s: number; sure: boolean }[] = [];
    // An exact alias puts its command on top.
    const aliasHit = Object.entries(aliases).find(([, a]) => a && norm(a) === qq)?.[0];
    if (aliasHit) {
      const r = [...cmds, ...sys].find(c => c.cid === aliasHit) ?? (aliasHit.startsWith('wm:') ? (() => { const w = WM.find(x => 'wm:' + x.id === aliasHit); return w && wmRow(w); })() : undefined);
      if (r) ranked.push({ r: { ...r, sec: T.results }, s: 100, sure: true });
    }
    // Adaptive habit bonus: decayed frecency + time-of-day + context + personal typo/query memory.
    const qHits = new Map<string, number>();
    const exactQ = habits.queries[qq];
    if (exactQ) exactQ.forEach(([k, b]) => qHits.set(k, b));
    else if (qq.length >= 2) {
      for (const [kQ, list] of Object.entries(habits.queries)) {
        if (kQ.startsWith(qq)) list.forEach(([k, b]) => qHits.set(k, Math.max(qHits.get(k) ?? 0, b * 0.45)));
      }
    }
    const hb = (k: string) => (habits.boosts[k] ?? 0) + (qHits.get(k) ?? 0);
    // the name shown first; its English or file name (calc, notepad) only when each word typed
    // starts one of its words
    const extra = (a: App) => Math.min(a.uses, 20) / 40 + (favs.includes('a' + a.id) ? 0.5 : 0) + hb('a' + a.id);
    for (const { a, own, other } of index) {
      const s = Math.max(match(own, qq)?.s ?? 0, aka(other, qq));
      if (s) ranked.push({ r: appRow(a, T.results), s: s + extra(a), sure: true });
    }
    pals.forEach(p => { const s = score(p.name, qq); if (s >= 2) ranked.push({ r: palRow(p, T.results), s: s + (p.on ? 0.3 : 0) + hb('pal-' + p.id), sure: true }); });
    links.forEach(x => { const s = score(x.name + ' ' + x.keyword, qq); if (s >= 2 && !out.some(r => r.key === 'l' + x.id)) ranked.push({ r: linkRow(x, ''), s: s + hb('l' + x.id), sure: true }); });
    snips.forEach(x => { const s = Math.max(score(x.name, qq), x.keyword && norm(x.keyword).startsWith(qq) ? 4 : 0); if (s) ranked.push({ r: snipRow(x, T.results), s: s + hb('s' + x.id), sure: true }); });
    // one letter or two start a dozen commands ("e" is Ekran… eight times): the ones never used wait behind the apps;
    // and “calc” or “hesap” is the calculator, until the calculation page was opened by it
    const shy = (k: string) => ((qq.length < 3 || k === 'c-sheet') && !hb(k) ? 1.5 : 0);
    // (a command the alias already put on top is not listed twice; one with no id never is the alias's)
    const byAlias = (c: Row) => !!aliasHit && c.cid === aliasHit;
    cmds.forEach(c => { const s = Math.max(score(c.title, qq), c.key === 'c-apps' && qq.length >= 2 ? score(T.familyWords, qq) : T.cmdWords[c.key] && qq.length >= 2 ? score(T.cmdWords[c.key], qq) - 0.5 : c.key.includes('desk') && qq.length >= 3 ? score(T.deskWords, qq) - 0.5 : 0); if (s >= 2 && !byAlias(c)) ranked.push({ r: { ...c, sec: T.results }, s: s + hb(c.key) - shy(c.key), sure: true }); });
    sys.forEach(c => { const s = score(c.title, qq); if (s >= 2 && !byAlias(c)) ranked.push({ r: { ...c, sec: T.results }, s: s - 0.1 + hb(c.key) - shy(c.key), sure: true }); });
    WM.forEach(w => { const s = Math.max(score(w.title, qq), qq.length >= 3 && norm(w.words).includes(qq) ? 1.5 : 0); if (s >= 1.5) ranked.push({ r: wmRow(w), s: s - 0.2 + hb('w-' + w.id), sure: true }); });
    // FoolMoon's own settings, by a page's name or by what is looked for on it
    const pages = pagesFor(raw, L);
    pages.ours.forEach(p => ranked.push({ r: { ...pageRow(p.id as Page), sec: T.results }, s: p.s - 0.2 + hb('pg-' + p.id), sure: true }));
    pages.places.forEach(p => ranked.push({ r: { ...placeRow(p.id, p.title), sec: T.results }, s: p.s - 0.1 + hb('pgp-' + p.id), sure: true }));
    pages.windows.forEach(p => ranked.push({ r: { ...winRow(p.id, p.title), sec: T.results }, s: p.s - 0.3 + hb('pgw-' + p.id), sure: true }));
    if (outs.length > 1) outs.forEach(o => {
      const s = Math.max(match(keyed(o.name), qq)?.s ?? 0, aka(keyed(T.outWords), qq));
      if (s >= 2) ranked.push({ r: { key: 'out-' + o.id, sec: T.results, title: T.outTo(o.name), sub: o.on ? T.outOn : '', tag: T.outTag, icon: o.on ? 'check' : 'vol', color: '#4b5563', acts: [{ id: 'run', title: T.outAct, icon: 'enter', keys: ['↵'], run: () => { invoke<Output[]>('output_choose', { id: o.id }).then(l => { setOuts(l); say(T.outDone(o.name)); setTimeout(hide, 500); }, () => say(T.outBad)); } }] }, s: s - (o.on ? 0.3 : 0), sure: true });
    });
    // Surface learned typo / personal abbreviation targets even when literal matching scored 0.
    for (const [k, b] of qHits) {
      if (b >= 2.0 && !ranked.some(x => x.r.key === k) && !out.some(x => x.key === k)) {
        const r = byKey(k);
        if (r) ranked.push({ r: { ...r, sec: T.results }, s: b + (habits.boosts[k] ?? 0), sure: true });
      }
    }
    // Nothing says it as typed: what it may have meant, with letters swapped, missing or wrong.
    if (!ranked.length && !out.length) {
      for (const { a, own } of index) { const g = guess(own, qq); if (g) ranked.push({ r: appRow(a, T.results), s: g.s + extra(a), sure: false }); }
      [...cmds, ...sys].forEach(c => { const g = guess(keyed(c.title), qq); if (g) ranked.push({ r: { ...c, sec: T.results }, s: g.s - 0.1 + hb(c.key), sure: false }); });
      links.forEach(x => { const g = guess(keyed(x.name), qq); if (g) ranked.push({ r: linkRow(x, ''), s: g.s + hb('l' + x.id), sure: false }); });
      snips.forEach(x => { const g = guess(keyed(x.name), qq); if (g) ranked.push({ r: snipRow(x, T.results), s: g.s + hb('s' + x.id), sure: false }); });
    }
    // a program stands first only where no app of that name is found: "notepad" is Notepad
    const late = run?.kind === 'program' && (!run.sure || ranked.some(x => x.sure && x.r.key.startsWith('a')));
    if (run?.kind === 'program' && !late) runRows();
    settle(ranked).slice(0, 9).forEach(({ r }) => out.push(r));
    if (late) runRows();

    noteHits.forEach(h => out.push({ key: 'mn' + h.doc + h.at, sec: T.notesSec, title: h.text || h.title, sub: h.text ? h.title : '', tag: 'MoonNotes', icon: 'pen', color: '#9c1d2a', acts: [
      { id: 'open', title: T.openInNotes, icon: 'ext', keys: ['↵'], run: () => { Mn.open(h.doc, h.at); hide(); } },
      { id: 'copy', title: T.copyText, icon: 'copy', keys: ['Ctrl', 'Shift', 'C'], run: () => copyAndClose(h.text || h.title) },
    ] }));
    const seenUrls = new Set<string>();
    mbHits.tabs.forEach(tab => {
      if (tab.url) seenUrls.add(tab.url);
      out.push({
        key: 'mbt-' + tab.id,
        sec: T.mbSec,
        title: tab.title || tab.url,
        sub: tab.url.replace(/^https?:\/\/(www\.)?/i, '').slice(0, 70),
        tag: T.mbTab,
        icon: 'globe',
        color: '#3b74d8',
        acts: [
          { id: 'switch', title: T.mbSwitch, icon: 'ext', keys: ['↵'], run: () => { Mb.go(tab.id).catch(() => {}); hide(); } },
          { id: 'copy', title: T.copyUrl, icon: 'copy', keys: ['Ctrl', 'Shift', 'C'], run: () => copyAndClose(tab.url) },
          { id: 'close', title: T.mbClose, icon: 'x', keys: ['Ctrl', 'X'], sep: true, run: () => { Mb.close(tab.id).then(ok => { if (ok) setMbHits(old => ({ ...old, tabs: old.tabs.filter(x => x.id !== tab.id) })); }, () => {}); } },
        ],
      });
    });
    const famUrls = new Set(famHits.filter(h => h.kind === 'page' && h.sub).map(h => h.sub));
    mbHits.visited.filter(h => !seenUrls.has(h.url) && !famUrls.has(h.url)).slice(0, 4).forEach(h => {
      seenUrls.add(h.url);
      out.push({
        key: 'mbh-' + h.url,
        sec: T.mbSec,
        title: h.title || h.url,
        sub: h.url.replace(/^https?:\/\/(www\.)?/i, '').slice(0, 70),
        tag: T.mbHist,
        icon: 'globe',
        color: '#4b5563',
        acts: [
          { id: 'open', title: T.openLink, icon: 'ext', keys: ['↵'], run: () => { api.open(h.url); hide(); } },
          { id: 'copy', title: T.copyUrl, icon: 'copy', keys: ['Ctrl', 'Shift', 'C'], run: () => copyAndClose(h.url) },
        ],
      });
    });
    famHits.forEach(h => {
      const icon = ({ page: 'globe', command: 'term', folder: 'folder', note: 'pen', download: 'down' } as Record<string, string>)[h.kind] ?? 'doc';
      const name = ({ moonbrowser: 'MoonBrowser', moonterm: 'MoonTerm', moonfiles: 'MoonFiles', moonnotes: 'MoonNotes', moonget: 'MoonGet' } as Record<string, string>)[h.app] ?? h.app;
      const acts = [];
      if (h.opens) acts.push({ id: 'open', title: T.famOpen[h.kind] ?? T.open, icon: 'ext', keys: ['↵'], run: () => { Sn.open(h.app, h.at).then(hide, () => { setToast(T.famGone); setTimeout(() => setToast(''), 3000); }); } });
      acts.push({ id: 'copy', title: T.copyText, icon: 'copy', keys: acts.length ? ['Ctrl', 'Shift', 'C'] : ['↵'], run: () => copyAndClose(h.kind === 'page' ? h.sub : h.title) });
      out.push({ key: 'fam' + h.app + h.at, sec: T.famSec, title: h.title, sub: (T.famKind[h.kind] ?? h.kind) + (h.sub ? ' · ' + h.sub.replace(/^C:\\Users\\[^\\]+/i, '~') : ''), tag: name, icon, color: '#3f4650', acts });
    });
    const named = new Set(fileHits.map(f => f.path));
    const said = insideHits.filter(f => !named.has(f.path)).slice(0, 3);
    if (fileHits.length || said.length) {
      const often = (f: FileHit) => hb('f' + f.path);
      const row = (f: FileHit, sec: string, sub: string) => out.push({ key: 'f' + f.path, sec, title: f.name, sub, tag: f.dir ? T.folder : T.file, icon: f.dir ? 'folder' : 'doc', color: '#3f4650', img: fileIcons[f.path], acts: [
        { id: 'open', title: T.open, icon: 'ext', keys: ['↵'], run: () => { api.open(f.path); hide(); } },
        { id: 'peek', title: 'Peek', icon: 'search', keys: ['Ctrl', 'P'], run: () => { files.peek(f.path).catch(e => { setToast(String(e) === 'missing' ? PV.noPeek : String(e)); setTimeout(() => setToast(''), 4000); }); } },
        { id: 'reveal', title: T.reveal, icon: 'folder', keys: ['Ctrl', '↵'], run: () => { files.reveal(f.path); hide(); } },
        { id: 'path', title: T.copyPath, icon: 'copy', keys: ['Ctrl', 'Alt', 'C'], run: () => copyAndClose(f.path) },
        ...(f.dir ? [] : [{ id: 'sticky', title: T.stickyAct, icon: 'pin', run: () => setView({ k: 'sticky', file: f.path }) }]),
        ...(isFilm(f.name) ? [{ id: 'inside', title: T.insideAct, icon: 'play', run: () => setView({ k: 'inside', file: f.path }) }] : []),
      ] });
      [...fileHits].sort((a, b) => often(b) - often(a)).forEach(f => row(f, T.filesSec, f.path.slice(0, f.path.lastIndexOf('\\')).replace(/^C:\\Users\\[^\\]+/i, '~')));
      said.forEach(f => row({ ...f, dir: false }, VF.inside, f.before + f.match + f.after));
      out.push({ ...cmds.find(c => c.key === 'c-files')!, key: 'f-more', sec: T.filesSec, title: T.moreFiles(raw.length > 24 ? raw.slice(0, 24) + '…' : raw), acts: [{ id: 'open', title: T.open, icon: 'ext', keys: ['↵'], run: () => setView({ k: 'files', q: raw }) }] });
    }

    // Fallbacks, like Raycast's "Use … with": the default web search comes first.
    const sec = T.useWith(raw.length > 24 ? raw.slice(0, 24) + '…' : raw);
    const engine = links.find(x => x.id === 'google') ?? links.find(x => x.url.includes('{query}'));
    // The agent is not among the results: it is asked with Tab, which the search bar says at its right end.
    if (engine) out.push({ ...linkRow(engine, raw, sec), key: 'fb-' + engine.id, title: T.searchIn(engine.name), sub: T.web, icon: 'globe', color: '#2a9bcf' });
    if (snips.length) out.push({ ...cmds[1], key: 'fb-snips', sec, sub: T.snips, acts: [{ id: 'open', title: T.open, icon: 'ext', keys: ['↵'], run: () => { setOnlySnips(true); } }] });
    links.filter(x => x.url.includes('{query}') && x.id !== engine?.id && ['youtube', 'wikipedia', 'maps'].includes(x.id)).forEach(x => out.push({ ...linkRow(x, raw, sec), key: 'fb-' + x.id, title: T.searchIn(x.name), sub: T.web, icon: 'globe' }));
    return out;
  }, [q, apps, index, snips, links, onlySnips, favs, ai, fileHits, insideHits, fileIcons, aliases, hasAnswer, agent?.id, habits, noteHits, famHits, mnHere, mbHits, ytSpec, ytHits, ytThumbs, musicPlayerBg, outs, devs, desks, awake, pals, deed, ran]);
  const rows = useMemo(() => (timerRows.length ? [...timerRows, ...found] : found), [timerRows, found]);

  useEffect(() => {
    const want = rows.map(r => r.appId).filter((id): id is string => !!id && !asked.current.has(id)).slice(0, 60);
    if (!want.length) return;
    want.forEach(id => asked.current.add(id));
    api.icons(want).then(m => setIcons(old => ({ ...old, ...m })));
  }, [rows]);

  const off = value !== null ? 1 : 0;
  const total = rows.length + off;
  // A launcher just opened starts below its timers: Enter opens the likeliest thing, not "cancel".
  const start = !ai && !q.trim() && value === null && found.length ? timerRows.length : 0;
  useEffect(() => { setSel(start); }, [q, ai, rev]);
  // timers arrive a moment after the window shows; a selection nobody moved yet moves with them
  const moved = useRef(false);
  useEffect(() => { moved.current = false; }, [q, ai, rev]);
  useEffect(() => { if (!moved.current) setSel(start); }, [start]);
  useEffect(() => { list.current?.querySelector<HTMLElement>(`[data-n="${sel}"]`)?.scrollIntoView({ block: 'nearest' }); }, [sel]);
  // "?" on its own is the cheat sheet, as in most apps
  useEffect(() => { if (q === '?' && !ai && view.k === 'root') { setQ(''); setView({ k: 'help' }); } }, [q, ai, view.k]);
  // One plain search bar until something is typed: no suggestions under it. Results open below with the first letter; the window
  // grows first and shrinks after the list has folded away, so nothing is cut off on the way.
  const [touring, toured] = useTour('launcher');
  const bare = view.k === 'root' && !q && !ai && !dict && !onlySnips && !menu && !opened && !touring;
  // the list asked for goes away with the first letter: emptied again, the bar is plain again
  useEffect(() => { if (q) setOpened(false); }, [q]);
  const typed = q.trim().length > 1;
  useEffect(() => { if (typed) invoke<Output[] | null>('outputs_list').then(l => setOuts(l ?? []), () => {}); }, [typed, rev]);
  useEffect(() => {
    if (!bare) { api.launcherFit(true).catch(() => {}); return; }
    const t = setTimeout(() => api.launcherFit(false).catch(() => {}), 150);
    return () => clearTimeout(t);
    // `rev` too: hidden, the window goes back to the bar by itself, so each time it is shown it is told again how much it needs
  }, [bare, rev]);
  // somebody who types knows what the box is for: the tour is over, and does not come back when the box is emptied
  useEffect(() => { if (touring && q) toured(); }, [touring, q]);
  const findTop = () => setTop(firstInView(list.current));
  useLayoutEffect(findTop, [rows, off, view.k]);

  const current: Row | null = value !== null && sel === 0 ? null : rows[sel - off] ?? null;
  // Every way of running a row goes through here (Enter, a click, Alt+number, the button at the
  // bottom, Ctrl+K and the right-click menu), so the launcher learns from all of them alike.
  const use = (row: Row | null, act: Act | undefined) => {
    if (!act) return;
    if (row && USES.has(act.id) && learnable(row.key)) api.habitsRecord(q.trim(), row.key).catch(() => {});
    act.run();
  };
  const acts: Act[] = ai ? [] : value !== null && sel === 0 ? calcActs : (current?.acts ?? []).map(a => ({ ...a, run: () => use(current, a) }));
  // The file picked shows beside the list. Only a row that is a file: "focus" and "f-more" start
  // with an f as well. This sits above the other views' early returns, where a hook has to be.
  const activeFile = !ai && view.k === 'root' && current ? [...fileHits, ...insideHits.map(f => ({ ...f, dir: false }))].find(x => 'f' + x.path === current.key) ?? null : null;
  const activePath = activeFile?.path;
  // the QR code of what was typed, beside its row: read off the screen with a phone
  const qr = !ai && view.k === 'root' && current?.key === 'qr' ? qrText(q.trim()) : null, [qrRows, setQrRows] = useState<string[] | null>(null);
  useEffect(() => {
    setQrRows(null);
    let live = true;
    if (qr) invoke<string[] | null>('qr_rows', { text: qr }).then(r => { if (live) setQrRows(r ?? []); }, () => {});
    return () => { live = false; };
  }, [qr]);
  const graph = !ai && view.k === 'root' && current?.key === 'graph' ? graphOf(q) : null;
  const activePv = usePreview(activePath);
  const actTitle = value !== null && sel === 0 ? T.result : current?.title ?? '';

  const mainActs: Act[] = [
    { id: 'refresh', title: T.refresh, icon: 'refresh', run: () => { api.refreshApps(); setTimeout(load, 1500); } },
    ...agents.map((g, i): Act => ({ id: 'ag-' + g.id, title: T.agent(g.name), icon: 'sparkle', sep: i === 0, on: agent?.id === g.id, run: () => { setAgentId(g.id); pref.set('agent', g.id); } })),
    { id: 'theme', title: T.theme(theme === 'new' ? 'New Moon' : 'Blood Moon'), icon: 'palette', sep: true, run: () => { const t = theme === 'new' ? 'blood' : 'new'; setTheme(t); applyTheme(t); pref.set('theme', t); } },
    { id: 'winkey', title: T.winkey, icon: 'keyb', on: winkey, run: () => { const v = !winkey; setWinkey(v); api.winkey(v); pref.set('winkey', v ? '1' : '0'); } },
    { id: 'keys', title: T.keysMode, icon: 'keyb', on: keysOn, run: () => { setKeysOn(!keysOn); setKeyboardMode(!keysOn); } },
    { id: 'settings', title: T.settings, icon: 'keyb', sep: true, keys: ['Ctrl', ','], run: () => settings.open() },
    { id: 'quit', title: T.quit, icon: 'power', sep: true, keys: ['Ctrl', 'Q'], run: quit },
  ];

  const pick = (i: number) => {
    if (i < 0 || i >= total) return;
    setSel(i);
    if (value !== null && i === 0) calcActs[0].run();
    else {
      const row = rows[i - off];
      use(row ?? null, row?.acts[0]);
    }
  };
  /** The Alt+number chip for row `i`, in keyboard mode, while it is one of the first nine in view. */
  const chip = (i: number) => (keysOn && i >= top && i < top + 9 ? <span className="kb kn">Alt+{i - top + 1}</span> : null);

  const onPath = ran?.q === q.trim() && (ran.kind === 'folder' || ran.kind === 'part');
  const onKey = (e: React.KeyboardEvent | KeyboardEvent) => {
    if (menu || composing(e)) return;
    // Alt from Alt+Space is often still down when the first letter is typed; that letter is
    // meant for the search box, not an Alt shortcut.
    if (e.altKey && !e.ctrlKey && !e.metaKey && e.key.length === 1 && Date.now() - shownAt.current < 700 && 'value' in e.target!) { e.preventDefault(); setQ(q => q + e.key); return; }
    const c = comboOf(e);
    // Alt+1…9 runs the first nine rows in view, without moving the selection there first.
    const d = altDigit(e);
    if (d && !ai && !bare) { e.preventDefault(); pick(top + d - 1); return; }
    if (c === 'Ctrl+K') { e.preventDefault(); if (acts.length) { setAt(undefined); setMenu('acts'); } return; }
    if (c === 'Ctrl+M') { e.preventDefault(); setAt(undefined); setMenu('main'); return; }
    if (c === 'Ctrl+Q') { e.preventDefault(); quit(); return; }
    if (c === 'Ctrl+,') { e.preventDefault(); settings.open(); return; }
    if (e.key === 'F1') { e.preventDefault(); setView({ k: 'help' }); return; }
    // nothing out of sight is run or picked: the first ↓ or Enter on the plain bar shows the list
    if (bare && (e.key === 'ArrowDown' || e.key === 'ArrowUp' || c === '↵')) { e.preventDefault(); setOpened(true); return; }
    if (e.key === 'ArrowDown') { e.preventDefault(); moved.current = true; setSel(s => (s + 1) % Math.max(1, total)); return; }
    if (e.key === 'ArrowUp') { e.preventDefault(); moved.current = true; setSel(s => (s - 1 + total) % Math.max(1, total)); return; }
    if (e.key === 'Escape') { e.preventDefault(); if (q) setQ(''); else if (ai) setAi(false); else if (onlySnips) setOnlySnips(false); else if (opened) setOpened(false); else hide(); return; }
    if (e.key === 'Tab' && !e.shiftKey) {
      e.preventDefault();
      // a path goes on with Tab, as in Explorer's address bar
      if (!ai && onPath && ran) {
        const f = ran.inside.find(x => 'run' + x.path === current?.key) ?? (ran.kind === 'part' ? ran.inside[0] : null);
        setQ(f ? f.path + (f.dir ? '\\' : '') : ran.target.replace(/\\?$/, '\\'));
        return;
      }
      if (!agent) { say(T.noAgent); return; }
      if (ai || !q.trim()) setAi(a => !a); else askAgent(q);
      return;
    }
    if (ai) { if (c === '↵') { e.preventDefault(); askAgent(q); } return; }
    if (e.key === 'Backspace' && !q && onlySnips) { setOnlySnips(false); return; }
    const hit = bare ? undefined : acts.find(a => matches(a, c));
    if (hit) { e.preventDefault(); hit.run(); }
  };

  // The search field only had its own key handler, so after a click on the list (or when the
  // window came back without it focused) Ctrl+K, Tab and Esc did nothing. Keys typed anywhere
  // in the window now go to it.
  const onKeyRef = useRef(onKey);
  onKeyRef.current = onKey;
  useEffect(() => {
    if (view.k !== 'root') return;
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t?.closest?.('input,textarea,select,[contenteditable]')) return;
      input.current?.focus();
      onKeyRef.current(e);
    };
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  }, [view.k]);
  const keepFocus = () => { if (!menu && document.activeElement === document.body && !getSelection()?.toString()) input.current?.focus(); };

  if (view.k === 'snippet') return <div className="lch slab rimmed"><SnippetForm item={view.item} onDone={back} /></div>;
  if (view.k === 'desk') return <div className="lch slab rimmed"><DeskForm onDone={back} /></div>;
  if (view.k === 'link') return <div className="lch slab rimmed"><LinkForm item={view.item} onDone={back} /></div>;
  if (view.k === 'clip') return <><ClipboardView onBack={back} hide={hide} /><FirstTour id="clip" /></>;
  if (view.k === 'shots') return <><ShotsView onBack={back} hide={hide} /><FirstTour id="shots" /></>;
  if (view.k === 'meets') return <MeetView onBack={back} />;
  if (view.k === 'sheet') return <SheetView onBack={back} />;
  if (view.k === 'controls') return <ControlsView onBack={back} point={view.point} />;
  if (view.k === 'inside') return <InsideView onBack={back} hide={hide} initial={view.q} file={view.file} key={view.q} />;
  if (view.k === 'tidy') return <TidyView onBack={back} />;
  if (view.k === 'sticky') return <StickyView onBack={back} file={view.file} />;
  if (view.k === 'teach') return <TeachView onBack={back} />;
  if (view.k === 'describe') return <DescribeView onBack={back} hide={hide} initial={view.q} key={view.q} />;
  if (view.k === 'time') return <TimeView onBack={back} hide={hide} initial={view.back} />;
  if (view.k === 'emoji') return <EmojiView onBack={back} hide={hide} initial={view.q} />;
  if (view.k === 'notes') return <NotesView onBack={back} initial={view.tab} key={view.tab} />;
  if (view.k === 'files') return <><FilesView onBack={back} hide={hide} initial={view.q} onSticky={file => setView({ k: 'sticky', file })} onInside={file => setView({ k: 'inside', file })} /><FirstTour id="files" /></>;
  if (view.k === 'apps') return <AppsView onBack={back} hide={hide} initial={view.q} />;
  if (view.k === 'help') return <HelpView onBack={back} onTry={t => { setView({ k: 'root' }); setQ(t); requestAnimationFrame(() => { const i = input.current; if (i) { i.focus(); i.setSelectionRange(t.length, t.length); } }); }} />;
  let lastSec = '';
  let n = off;
  const primary = acts[0];
  return (
    <div className={'lch slab rimmed' + (bare ? ' bare' : '')} key={rev} onMouseUp={keepFocus}>
      <div className="sbar">
        {dict ? <span className="dict"><Ic n="mic" sw={2} /></span> : ai ? <span className="chip ai"><Ic n="sparkle" sw={2} />{agent?.name}</span> : onlySnips ? <span className="chip">{T.snips}</span> : <Logo size={22} />}
        <input ref={input} autoFocus value={q} placeholder={dict ? dict.heard || (dict.state === 'listening' ? T.listening : T.writing) : ai ? T.aiPh(agent?.name ?? '') : T.ph} spellCheck={false} onChange={e => setQ(e.target.value)} onKeyDown={onKey}
          role="combobox" aria-autocomplete="list" aria-controls="lres" aria-expanded={!ai && !bare && total > 0} aria-activedescendant={!ai && !bare && total > 0 ? 'lr' + sel : undefined} />
        {bare && total > 0 && <button className="qa show" onClick={() => { setOpened(true); input.current?.focus(); }}>{T.sugg} <span className="kb">↓</span></button>}
        {(agent || onPath) && !ai && <span className="qa">{onPath ? T.runTab : T.ask(agent!.name)} <span className="kb">Tab</span></span>}
      </div>
      {/* how many were found, read out by a screen reader as the words are typed */}
      <span className="vh" role="status">{ai || !q.trim() ? '' : total ? T.found(total) : T.none}</span>
      <div className={activeFile || qr || graph ? 'fm-pv-split' : 'fm-pv-single'}>
      <div className="list" id="lres" role={ai ? undefined : 'listbox'} aria-label={T.results} ref={list} onScroll={findTop}>
        <LiquidSelect host={list} dep={`${sel}|${rev}|${q}`} find={() => list.current?.querySelector<HTMLElement>(`.row[data-n="${sel}"]`) ?? null} still={getLook().anim !== 'full'} />
        {ai && <div className="aihint"><Ic n="sparkle" sw={1.6} /><p>{agent ? T.aiHint(agent.name) : T.noAgent}</p></div>}
        {value !== null && (txOn ? (
          <div className={'txc' + (sel === 0 ? ' s' : '')} data-n={0} id="lr0" role="option" aria-selected={sel === 0} onMouseMove={() => setSel(0)} onClick={() => calcActs[0]?.run()} onContextMenu={e => { e.preventDefault(); setSel(0); setAt({ x: e.clientX, y: e.clientY }); setMenu('acts'); }}>
            <div className="txh"><Ic n="sparkle" sw={2} size={13} /><b>{txOn.task === 'custom' ? txOn.cmd?.name.trim() || txOn.cmd?.key : (txOn.sel ? T.txSel : T.txOn)[txOn.task]}</b><span>{txOn.state === 'grab' ? T.txGrab : txOn.state === 'think' ? T.txThink : ''}</span>{chip(0)}</div>
            {txOn.state === 'done' || txOn.state === 'err' ? <p className={txOn.state === 'err' ? 'err' : ''}>{txOn.out}</p> : <p className="wait">{txOn.src ? txOn.src.slice(0, 400) : '…'}</p>}
          </div>
        ) : (
          <div className={'calc' + (sel === 0 ? ' s' : '')} data-n={0} id="lr0" role="option" aria-selected={sel === 0} onMouseMove={() => setSel(0)} onClick={() => calcActs[0].run()} onContextMenu={e => { e.preventDefault(); setSel(0); setAt({ x: e.clientX, y: e.clientY }); setMenu('acts'); }}>
            <div><strong className={fit(value.left)}>{value.left}</strong><span>{value.l1}</span></div><div className={'ar' + (flash ? ' done' : '')}><i className="a">→</i><i className="b"><Ic n="check" sw={2.4} size={16} /></i></div><div className={flash ? 'shine' : ''}><strong className={fit(value.right)}>{value.right}</strong><span>{flash || value.l2}</span></div>
            {chip(0)}
          </div>
        ))}
        {rows.map(r => {
          const hlq = ai ? '' : norm(q.trim());
          const head = r.sec !== lastSec ? <div className="sec" role="presentation" key={'h' + r.sec + r.key}>{r.sec}</div> : null;
          lastSec = r.sec;
          const i = n++;
          return [head, (
            <div key={r.key} data-n={i} id={'lr' + i} role="option" aria-selected={i === sel} className={'row' + (i === sel ? ' s' : '')} onMouseMove={() => { moved.current = true; if (sel !== i) setSel(i); }} onClick={() => { setSel(i); use(r, r.acts[0]); }} onContextMenu={e => { e.preventDefault(); setSel(i); setAt({ x: e.clientX, y: e.clientY }); setMenu('acts'); }}>
              {r.thumb
                ? <img className="yt-th" src={r.thumb} alt="" draggable={false} />
                : (r.appId && icons[r.appId]) || r.img
                ? <img className="ai" src={r.img ?? icons[r.appId!]} alt="" draggable={false} />
                : r.pal ? <span className="pal-ic">{r.pal.group ? <RoomIcon name={r.pal.name} size={22} /> : <Face who={r.pal.id} hue={r.pal.hue} on={r.pal.on} size={20} />}</span>
                : r.emo ? <span className="ic emo">{r.emo}</span>
                : <span className="ic">{r.letter ? <b>{r.letter}</b> : <Ic n={r.icon} sw={2} />}</span>}
              <b><Hl text={r.title} q={hlq} /></b>{r.sub && <i>{r.sub}</i>}{favs.includes(r.key) && r.sec !== T.favs && <Ic n="star" sw={1.8} size={12} />}<em>{r.tag}</em>{chip(i)}
            </div>
          )];
        })}
        {!ai && !total && <div className="empty">{apps.length ? T.none : T.indexing}</div>}
      </div>
      {graph && <aside className="fm-pv-pane" aria-label={T.graph}><div className="fm-pv-body"><Graph src={graph} label={q.trim()} none={T.none} /></div></aside>}
      {qr && <aside className="fm-pv-pane" aria-label={T.qrOf(qr)}><div className="fm-pv-body">{qrRows && (qrRows.length ? <Qr className="fm-qr" rows={qrRows} label={T.qrOf(qr)} /> : <span className="pvno">{T.qrLong}</span>)}</div></aside>}
      {activeFile && (
        <aside className="fm-pv-pane" aria-label={PV.pane}>
          <div className="fm-pv-body"><Preview path={activeFile.path} name={activeFile.name} p={activePv} icon={fileIcons[activeFile.path]} /></div>
          <div className="fm-pv-meta">
            <strong title={activeFile.name}>{activeFile.name}</strong>
            <span>{facts(activePv)[0]?.[1] ?? (activeFile.dir ? T.folder : (activeFile.name.split('.').pop() ?? '').toUpperCase())}</span>
          </div>
        </aside>
      )}
      </div>
      <div className="foot">
        <button aria-expanded={menu === 'main'} className={'fbtn' + (menu === 'main' ? ' on' : '')} onClick={() => setMenu(m => (m === 'main' ? '' : 'main'))} aria-label={T.settings} title="Ctrl+M"><Ic n="list" sw={1.9} size={16} /></button>
        {keysOn && <Keys keys={['Ctrl', 'M']} />}
        {toast && <span className="toast">{toast}</span>}
        <span className="sp" />
        {ai ? <span className="pa">{T.send} <Keys keys={['↵']} /></span> : primary && <button className="pa" onClick={() => primary.run()}>{primary.title} <Keys keys={['↵']} /></button>}
        {acts.length > 1 && <><span className="bar" /><button aria-expanded={menu === 'acts'} className={'pa ab' + (menu === 'acts' ? ' on' : '')} onClick={() => { setAt(undefined); setMenu(m => (m === 'acts' ? '' : 'acts')); }}>{T.actions} <Keys keys={['Ctrl', 'K']} /></button></>}
      </div>
      {menu === 'acts' && <Menu title={actTitle} acts={acts} side="right" at={at} search={T.searchActs} onClose={() => { setMenu(''); setAt(undefined); input.current?.focus(); }} />}
      {touring && !q && !ai && !dict && !menu && <Tour id="launcher" onEnd={toured} />}
      {menu === 'main' && <Menu title={T.version} acts={mainActs} side="left" search={T.searchActs} onClose={() => { setMenu(''); input.current?.focus(); }} />}
    </div>
  );
}

oneLanguage().catch(() => {});
mount(<Launcher />);
