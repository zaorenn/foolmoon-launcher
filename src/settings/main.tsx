import { mount } from '../ui/safe';
import { useContext, useEffect, useLayoutEffect, useRef, useState } from 'react';
import '../ui/native';
import '../ui/tokens.css';
import './settings.css';
import { titleBar } from '../ui/titlebar';
import { api, components as C, dec, files, lang, pct, moon, on, packs, settings as S, type AgentInfo, type Component, type Provider, type Settings, type FileStatus } from '../ui/bridge';
import { Moon } from '../ui/moon';
import { Logo } from '../ui/logo';
import { LiquidSelect } from '../ui/liquid';
import { OrderCard, useServer } from './order';
import { ServersCard } from './servers';
import { ModelAdvice } from './models';
import { Ic } from '../ui/icons';
import { WM } from '../launcher/wmcmds';
import { PAGE_WORDS } from '../launcher/pages';
import { invoke } from '@tauri-apps/api/core';
import { SpeechTab } from './speech';
import { DictHistory, DictStatusCard, MyVoice, WakeCard, WordBook } from './dictation';
import { B as DICT_B } from '../i18n/settings/dictation';
import { PersonaCard } from './persona';
import { PacksCard, usePacks } from './packs';
import { PetHabits, PetMaker, PetMind } from './petmaker';
import { T as PET_T } from '../i18n/pet/studio';
import { StudioCard } from './studio';
import { GlassLab } from './glasslab';
import { LookPick } from './lookpick';
import { NotchLab } from './notchlab';
import { TEXT as NOTCHLAB_T } from '../i18n/settings/notchlab';
import { AppLooks } from './applooks';
import { DayNightCard } from './daynight';
import { T as DN_T } from '../i18n/settings/daynight';
import { Field, FieldName, Toggle } from './field';
import { past, type Put } from './undo';
import { TEXT as APPLOOK_T } from '../i18n/settings/applooks';
import { LinksTab } from './connections';
import { UpdateCard } from './update';
import { Jobs } from './jobs';
import { PermsCard } from './perms';
import { HookCard } from './hook';
import { WinKeysCard } from './winkeys';
import { ResCard, EnginesIdle } from './res';
import { ACCENTS, NOTCHES, PALE_STONES, STONES, LOOK, applyTheme, choosePackTheme, getLook, isGlass, oneKind, toKind, pref, setLook, setKeyboardMode, readLook, watchChoices, watchLook, type Kind, type Look } from '../ui/look';
import { composing, loose } from '../ui/text';
import * as i18n from '../i18n/settings/main';
import { TEXT as PACKS_T } from '../i18n/settings/packs';
import { TEXT as MARKET_T } from '../i18n/settings/market';
import { MarketTab } from './market';
import { WidgetsTab } from './widgets';
import { CallTab } from './call';
import { T as CALL_T } from '../i18n/call/main';
import { TEXT as WIDGETS_T } from '../i18n/settings/widgets';
import { TEXT as STUDIO_T } from '../i18n/settings/studio';
import { T as PERMS_T } from '../i18n/settings/perms';
import { TX as SPEECH_T } from '../i18n/settings/speech';
import { M as MYVOICE_T, W as WAKE_T } from '../i18n/settings/dictation';
import { T as HOOK_T } from '../i18n/settings/hook';
import { T as WIN_T } from '../i18n/settings/winkeys';
import { T as UPDATE_T } from '../i18n/settings/update';
import { T as RES_T } from '../i18n/settings/res';
import { TEXT as VC_T } from '../i18n/settings/voicecmds';
import { VoiceCmdsTab } from './voicecmds';
import { AccountTab } from './account';
import { LunaTab } from './luna';
import { AccountsCard } from './accounts';
import { TEXT as LUNA_T } from '../i18n/settings/luna';
import { TEXT as FX_T } from '../i18n/settings/fxlab';
import { PrivacyTab } from './privacy';
import { TrophiesTab } from './trophies';
import { SUPPORT, writeUs } from '../ui/support';
import { GuideTab } from './guide';
import { FirstTour } from '../ui/tour';
import { WinShellHub } from './winshell';
import { T as WS_T } from '../i18n/settings/winshell';
import { DevicesTab } from './devices';
import { APP_IDS, APP_ICONS, AppSettings, findInApps, useAppSets, type AppId, type AppSet } from './appsets';
import { useCards } from './sharecard';
import { NoticesTab } from './notices';
import { TEXT as NOTICES_T } from '../i18n/settings/notices';
import { Corners } from './corners';
import { Keymap } from './keymap';
import { Desks, type Desk } from './desks';
import { lessons, type Lesson } from '../ui/lessons';
import { TEXT as DESKS_T } from '../i18n/settings/desks';
import { Home } from './home';
import { TEXT as HOME_T } from '../i18n/settings/home';
import { T as DEVICES_T } from '../i18n/settings/devices';
import { T as ACCT_T } from '../i18n/settings/account';
import { T as PRIV_T } from '../i18n/settings/privacy';
import { T as TROPHY_T } from '../i18n/settings/trophies';
import { T as GUIDE_T } from '../i18n/settings/guide';
import { T as TOUR_T } from '../i18n/ui/tour';

const L = lang();
const T = i18n.T[L];

type Tab = 'luna' | 'general' | 'market' | 'notch' | 'dock' | 'widgets' | 'notices' | 'call' | 'devices' | 'look' | 'moon' | 'links' | 'speech' | 'voice' | 'cmds' | 'comps' | 'keys' | 'windows' | 'search' | 'privacy' | 'account' | 'trophies' | 'guide' | 'about' | AppId;
// Four of the eight lines on the left are groups. The one the open page belongs to stands open; the others are a line each,
// so what is on the left can be read at a glance.
type Group = 'desk' | 'moonset' | 'near' | 'pc' | 'apps';
const GROUPS: Record<Group, string> = { desk: 'palette', moonset: 'chip', near: 'chats', pc: 'win', apps: 'box' };
const PAGES: { id: Tab; icon: string; group?: Group; part?: boolean }[] = [
  { id: 'general', icon: 'home' }, { id: 'market', icon: 'shop' },
  { id: 'look', icon: 'palette', group: 'desk' }, { id: 'notch', icon: 'notch', group: 'desk' }, { id: 'dock', icon: 'dock', group: 'desk' }, { id: 'widgets', icon: 'app', group: 'desk' },
  { id: 'moon', icon: 'chip', group: 'moonset' }, { id: 'speech', icon: 'vol', group: 'moonset' }, { id: 'voice', icon: 'mic', group: 'moonset' }, { id: 'cmds', icon: 'talk', group: 'moonset' }, { id: 'links', icon: 'link', group: 'moonset' },
  { id: 'notices', icon: 'bell', group: 'near' }, { id: 'devices', icon: 'mobile', group: 'near' }, { id: 'call', icon: 'phone', group: 'near' },
  { id: 'windows', icon: 'win', group: 'pc' }, { id: 'keys', icon: 'keyb', group: 'pc' }, { id: 'search', icon: 'search', group: 'pc' }, { id: 'comps', icon: 'box', group: 'pc' },
  ...APP_IDS.map(id => ({ id, icon: APP_ICONS[id], group: 'apps' as const })),
  // `part`: a little room above it, where another kind of page begins
  { id: 'privacy', icon: 'shield', part: true }, { id: 'account', icon: 'smile' }, { id: 'trophies', icon: 'star' }, { id: 'luna', icon: 'moon' }, { id: 'guide', icon: 'bulb' }, { id: 'about', icon: 'sparkle' },
];
const groupOf = (t: Tab) => PAGES.find(p => p.id === t)?.group;
// Accounts open in a later version: until a build has the service behind it, or somebody is signed in, there is
// no Account page, and nothing in Settings speaks of one.
// Of the other apps only those on this PC have a page.
const tabsFor = (account: boolean, apps: string[]) => PAGES
  .filter(p => (p.group === 'apps' ? apps.includes(p.id) : p.id !== 'account' || account));
let TABS = tabsFor(false, []);

/** The lines on the left. A group that opens lets its pages in from above, and the lines under it make room. */
function Pages({ nav, tab, off, go }: { nav: React.RefObject<HTMLElement | null>; tab: Tab; off: boolean; go: (t: Tab) => void }) {
  const open = groupOf(tab), last = useRef<Partial<Record<Group, Tab>>>({}), was = useRef(new Map<string, number>());
  if (open) last.current[open] = tab;
  useLayoutEffect(() => {
    const now = new Map<string, number>(), lines = [...nav.current?.querySelectorAll<HTMLElement>(':scope > button') ?? []];
    const move = was.current.size > 0 && getLook().anim === 'full';
    let i = 0;
    for (const el of lines) {
      const k = el.dataset.k!, y = el.offsetTop, y0 = was.current.get(k);
      now.set(k, y);
      if (!move || y0 === y) continue;
      if (y0 === undefined) el.animate([{ opacity: 0, transform: 'translateY(-7px)' }, { opacity: 1, transform: 'none' }], { duration: 200, delay: 22 * i++, easing: 'cubic-bezier(.2,.8,.2,1)', fill: 'backwards' });
      else el.animate([{ transform: `translateY(${y0 - y}px)` }, { transform: 'none' }], { duration: 240, easing: 'cubic-bezier(.2,.8,.2,1)' });
    }
    was.current = now;
  });
  const lines: React.ReactNode[] = [];
  let g: Group | undefined;
  for (const t of TABS) {
    if (t.group && t.group !== g) {
      const k = t.group, first = t.id;
      lines.push(<button key={k} data-k={k} aria-expanded={open === k} className={'gr' + (open === k ? ' open' : '')} onClick={() => go(open === k ? first : last.current[k] ?? first)}><Ic n={GROUPS[k]} sw={1.8} size={16} /><span>{T[k]}</span><Ic n="chevd" sw={2} size={12} /></button>);
    }
    g = t.group;
    if (t.group && t.group !== open) continue;
    if (t.part) lines.push(<div key="other-sep" className="nav-sep">{T.otherGrp}</div>);
    lines.push(<button key={t.id} data-k={t.id} aria-current={tab === t.id && !off ? 'page' : undefined} className={[tab === t.id && !off && 'on', t.group && 'in'].filter(Boolean).join(' ')} onClick={() => go(t.id)}>{!t.group && <Ic n={t.icon} sw={1.8} size={16} />}{T[t.id]}</button>);
  }
  return <>{lines}</>;
}

watchLook();

const GLYPH: Record<string, string> = { ArrowLeft: '←', ArrowRight: '→', ArrowUp: '↑', ArrowDown: '↓', Enter: '↵', Space: 'Space', Backspace: '⌫', Comma: ',', Period: '.', Minus: '-', Equal: '=', Slash: '/', Semicolon: ';', Quote: "'", BracketLeft: '[', BracketRight: ']', Backslash: '\\', Backquote: '`' };
const pretty = (combo: string) => combo.split('+').map(k => GLYPH[k] ?? k);
const keyName = (code: string) => code.replace(/^Key/, '').replace(/^Digit/, '').replace(/^Numpad(\d)$/, '$1');
const DICT_KEYS = ['RightAlt', 'RightCtrl', 'CapsLock', 'ScrollLock', 'Pause', 'Insert', 'F13', 'F14', 'F15', 'F16', 'F17', 'F18', 'F19', 'F20', 'F21', 'F22', 'F23', 'F24'];
const keyLabel = (k: string) => ({ RightAlt: T.rightAlt, RightCtrl: T.rightCtrl, ScrollLock: 'Scroll Lock', CapsLock: 'Caps Lock' } as Record<string, string>)[k] ?? k;
// Download progress in the same decimal megabytes as the sizes shown next to each component.
const mb = (n: number) => dec(n / 1e6, n > 1e8 ? 0 : 1) + ' MB';
const MODS = ['ControlLeft', 'ControlRight', 'AltLeft', 'AltRight', 'ShiftLeft', 'ShiftRight', 'MetaLeft', 'MetaRight'];

/** A slider with its number; the filled part of its groove follows the thumb. */
function Range({ min, max, step, value, show, onChange }: { min: number; max: number; step?: number; value: number; show: (v: number) => string; onChange: (v: number) => void }) {
  const name = useContext(FieldName);
  return <div className="range"><input type="range" aria-labelledby={name} min={min} max={max} step={step} value={value} style={{ '--v': (value - min) / (max - min) } as React.CSSProperties} onChange={e => onChange(Number(e.target.value))} /><span>{show(value)}</span></div>;
}

const onThisPc = (base: string) => /^https?:\/\/(127\.\d+\.\d+\.\d+|localhost|\[::1\])(:|\/|$)/i.test(base);

/** Why the vision model chosen will not be asked to look, as MoonAgent decides it (moon/vision.rs):
 * two models on this PC need several allowed, and FoolMoon's engine holds one model at a time. */
function visionWhy(s: Settings, providers: Provider[] | null | undefined): string {
  if (!s.vision_model || !providers) return '';
  const vision = providers.find(p => p.models.includes(s.vision_model));
  const agent = providers.find(p => p.kind === s.moon_provider && p.models.includes(s.moon_model)) ?? providers.find(p => p.models.includes(s.moon_model));
  if (!vision || !agent || (vision.base === agent.base && s.vision_model === s.moon_model)) return '';
  if (vision.kind === 'foolmoon' && agent.kind === 'foolmoon') return T.visionOneEngine;
  if (onThisPc(vision.base) && onThisPc(agent.base) && !s.many_models) return T.visionNeedsMany;
  return '';
}

/** Settings most people never need, folded away under Advanced. Settings search unfolds it for
 * the setting it finds; otherwise it stays as the user last left it. */
function More({ id, children }: { id: string; children: React.ReactNode }) {
  const [open, setOpen] = useState(() => localStorage.getItem('fm.more.' + id) === '1');
  const ref = useRef<HTMLElement>(null);
  useEffect(() => {
    const el = ref.current, unfold = () => setOpen(true);
    el?.addEventListener('fm-open', unfold);
    return () => el?.removeEventListener('fm-open', unfold);
  }, []);
  const toggle = () => { localStorage.setItem('fm.more.' + id, open ? '0' : '1'); setOpen(!open); };
  return (
    <section ref={ref} className={'more' + (open ? ' open' : '')}>
      <button className="moreb" aria-expanded={open} onClick={toggle}><Ic n="chevd" sw={2} size={13} />{T.more}</button>
      <div className="morec" hidden={!open}>{children}</div>
    </section>
  );
}

function Recorder({ value, failed, onChange }: { value?: string; failed: boolean; onChange: (v: string | null) => void }) {
  const [rec, setRec] = useState(false);
  const [hint, setHint] = useState('');
  const ref = useRef<HTMLButtonElement>(null);
  const key = (e: React.KeyboardEvent) => {
    if (!rec) { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); setRec(true); } else if (e.key === 'Backspace' || e.key === 'Delete') onChange(null); return; }
    e.preventDefault(); e.stopPropagation();
    if (MODS.includes(e.code)) return;
    if (e.key === 'Escape') { setRec(false); setHint(''); return; }
    if ((e.key === 'Backspace' || e.key === 'Delete') && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) { onChange(null); setRec(false); return; }
    const k = keyName(e.code);
    const fkey = /^F\d{1,2}$/.test(k);
    if (!fkey && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey) { setHint(T.needMod); return; }
    onChange([e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Win', k].filter(Boolean).join('+'));
    setRec(false); setHint('');
  };
  return (
    <span className="recw">
      <button ref={ref} className={'rec' + (rec ? ' on' : '') + (failed ? ' bad' : '')} onClick={() => setRec(r => !r)} onBlur={() => { setRec(false); setHint(''); }} onKeyDown={key} title={failed ? T.taken : undefined}>
        {rec ? <span className="ph">{hint || T.press}</span> : value ? <span className="keys">{pretty(value).map((k, i) => <span key={i} className="kb">{k}</span>)}</span> : <span className="ph">{T.record}</span>}
      </button>
      {value && !rec ? <button className="x" aria-label={T.clear} title={T.clear} onClick={() => onChange(null)}><Ic n="x" sw={2} size={12} /></button> : <span className="xgap" />}
    </span>
  );
}

const asTab = (id: string) => TABS.find(t => t.id === id)?.id;

type Key = keyof typeof T;
/** Which settings each page holds, by the label they show; what the search looks through. */
const INDEX: Partial<Record<Tab, Key[]>> = {
  general: ['language', 'setup', 'agent', 'clipSkip', 'clipDays', 'focusSites', 'dues', 'errs', 'hogQuiet'],
  market: [], dock: [], widgets: [], notices: [], call: [], devices: [], notch: ['notchColor', 'taskbar', 'taskbarSub', 'hoverOpen', 'fling', 'split', 'reach', 'recap', 'wheel', 'fsHide', 'hideApps', 'sounds', 'music', 'lyrics', 'musicTint'],
  look: ['theme', 'accent', 'tint', 'font', 'lens', 'compact', 'width', 'anim', 'pet', 'petWhich', 'petHome', 'petReplies', 'petSize', 'petWander', 'petNight'],
  moon: ['computerUse', 'gameInput', 'permsFind', 'musicPlayer', 'ytSignIn', 'manyModels', 'visionModel', 'provider', 'model', 'think', 'ctx', 'aiCmds', 'reset'],
  links: [], speech: [],
  voice: ['dictKey', 'agentKey', 'dictStyle', 'engine', 'dictModel', 'dictLang', 'wake', 'wakeGames', 'talk', 'early', 'barge', 'vad'],
  cmds: [], comps: [], keys: ['hookFind', 'keysMode', 'notchKeys', 'lensKey', 'textKey', 'liveKey'], windows: ['gap', 'layouts'], search: ['evTitle', 'roots', 'clear'], privacy: [], account: [], trophies: [], guide: [], about: ['betaFind', 'licence', 'resFind', 'data', 'sealFiles', 'logs', 'backup'],
};
/** Settings that a page's cards draw, with their words in the cards' own files. */
const CARDS: [Tab, Record<string, unknown>, string[]][] = [
  ['look', { petMake: PET_T[L].open, petHabits: PET_T[L].habits.title, petMind: PET_T[L].mind.title, petOwn: PET_T[L].figure.own, petOwnSub: PET_T[L].figure.ownSub }, ['petMake', 'petHabits', 'petMind', 'petOwn']],
  ['windows', DESKS_T[L], ['title', 'start', 'others']], ['general', HOME_T[L], ['win', 'weight', 'start', 'sounds']],
  ['notices', NOTICES_T[L], ['codes', 'chats', 'all', 'phone', 'closeTitle', 'quietTitle', 'laterTitle']],
  ['devices', DEVICES_T[L], ['on', 'addTitle', 'mine', 'remote', 'clips', 'everyone', 'files', 'pair']], ['call', CALL_T[L], ['sOn', 'sName', 'sColour', 'mMusic', 'mPlay', 'mFocus', 'sWays', 'sHide', 'sFolder']], ['look', DN_T[L], ['title', 'windows']], ['look', STUDIO_T[L], ['title', 'light', 'depth', 'gloss', 'grain', 'clear', 'looks', 'shareTitle', 'radius']], ['market', MARKET_T[L], ['ready', 'people', 'shareTitle', 'codeTitle']], ['widgets', WIDGETS_T[L], ['show', 'lock', 'sets', 'make', 'codeTitle']], ['notch', NOTCHLAB_T[L], ['matTitle', 'tabsTitle', 'tabsPlaceTitle', 'openTitle', 'placeTitle', 'idleTitle', 'sizeTitle', 'radiusTitle', 'looksTitle', 'patternTitle', 'edgeTitle', 'faceTitle', 'springTitle', 'glowTitle', 'widthTitle']], ['look', PACKS_T[L], ['add', 'exp']], ['look', APPLOOK_T[L], ['grp', 'give', 'colour']], ['moon', PERMS_T[L], ['steps', 'minutes']], ['speech', SPEECH_T[L], ['reply', 'speed']], ['voice', DICT_B[L], ['book', 'fillers', 'history']],
  ['trophies', TROPHY_T[L], ['count', 'tell', 'opens']], ['guide', TOUR_T[L], ['title', 'first']], ['luna', LUNA_T[L], ['title', 'grain', 'notch', 'voice', 'code']], ['notch', FX_T[L], ['title', 'musicT', 'beatT', 'chargeT', 'openT', 'turnT', 'voiceT', 'aroundT', 'waitT']], ['privacy', PRIV_T[L], ['group', 'full', 'half', 'crescent', 'new']], ['voice', WAKE_T[L], ['words', 'test']], ['voice', { myvoice: MYVOICE_T[L].title }, ['myvoice']], ['cmds', VC_T[L], ['mine', 'builtIn', 'tryTitle']], ['keys', HOOK_T[L], ['games']], ['keys', { ...WIN_T[L].what, ...WIN_T[L] }, ['title', 'snap', 'full', 'words', 'color', 'film', 'draw', 'card', 'keep', 'replay']], ['dock', Object.fromEntries(Object.entries(WS_T[L].sw).map(([k, v]) => [k, v[0]])), Object.keys(WS_T[L].sw)], ['dock', WS_T[L], ['startTitle', 'menuStyles', 'plateTitle', 'startCols', 'startIcons', 'startHeight', 'looks', 'keepLogos', 'gatherTitle', 'dockGap', 'dockFloat', 'dockRim', 'iconTitle', 'markTitle', 'startLogo', 'statusTitle', 'dockTint', 'dockShadow', 'dockLively', 'dockBand', 'itemsTitle', 'useTitle', 'dockEnabled', 'dockPos', 'dockStyle', 'dockSize', 'dockSurface', 'dockOpacity', 'dockRadius', 'dockMagnify', 'dockAlign', 'dockSearch', 'dockAutohide', 'slideHide', 'dockHyper', 'dockLabels', 'dockTitles', 'dockDivider', 'dockTrayCompact', 'dockAdaptive', 'dockOwnStart', 'dockOwnCc', 'dockOwnCal']], ['windows', WS_T[L], ['appsTitle', 'shellGuard', 'taskReplace', 'quiet', 'classicMenu', 'noBing', 'cleanBar', 'showExt', 'fastAnim', 'taskbarLeft', 'clockSeconds', 'endTask', 'noAds', 'noRecent', 'noTransparency', 'fastMenus', 'fastStartup', 'noShake', 'noSnapBar', 'openThisPc', 'compactExplorer', 'showHidden']], ['about', UPDATE_T[L], ['family', 'auto', 'beta']], ['about', RES_T[L], ['idle']], ['account', ACCT_T[L], ['title', 'urlTitle']], ['guide', GUIDE_T[L], ['title', 'notchShapeTitle', 'notchTabsTitle', 'mbGlanceTitle', 'mbVpnTitle']],
];
/** Other words people look for a setting with, in either language, by the setting's own name. */
const AKA: Record<string, string> = {
  ...PAGE_WORDS,
  petMind: 'personality kişilik sohbet konuş talk memory hafıza local ai yerel yapay zeka', myvoice: 'speaker voice recognition ses tanıma sesimi tanı enrol voiceprint', petMake: 'studio stüdyo draw çiz avatar chibi anime karakter character create oluştur', petOwn: 'fbx vrm glb vroid model mmd companion yoldaş avatar karakter', petHabits: 'routine rutin alışkanlık offer öneri learn öğren',
  replay: 'instant replay last 30 seconds shadowplay record kayıt son 30 saniye video anlık tekrar', fling: 'hide gizle sapan click through tıklama', reach: 'drag drop file shelf sürükle dosya raf aç', recap: 'away yokken özet summary missed kaçırdıklarım', dockTint: 'colour color renk', startLogo: 'start button icon moon squares başlat düğmesi simge ay kare', looksTitle: 'preset hazır', looks: 'preset hazır', keepLogos: 'icons simge logo start başlat keep koru',
  closeTitle: 'vip focus odak öncelikli priority favori', laterTitle: 'snooze ertele hatırlat remind',
  group: 'gizlilik privacy security güvenlik',
  accent: 'theme colour tema rengi', anim: 'motion hareket akıcı performance', font: 'yazı tipi zoom scale ölçek', sounds: 'ses efekti', start: 'startup başlangıç açılış autostart oturum', win: 'start menu başlat launcher key', weight: 'hafif dengeli tam light full ram bellek memory performans performance hız speed',
  title: 'workspace çalışma alanı düzen layout pencere restore', awake: 'caffeine uyku sleep',
  quiet: 'ram cpu memory bellek performance performans explorer uyku sleep background arka plan', shellGuard: 'explorer shell kabuk', taskReplace: 'task manager görev yöneticisi', noAds: 'ads reklam öneri', dockAutohide: 'gizle hide', gatherTitle: 'capsules kapsül ada island centre ortala', dockGap: 'gap boşluk space', dockFloat: 'yüzen floating margin', iconTitle: 'icons line mono çizgi simge', markTitle: 'running indicator nokta çubuk', dockOpacity: 'saydam transparent',
  dictKey: 'mikrofon microphone voice typing', backup: 'yedek sync', roots: 'folder klasör index', classicMenu: 'context menu sağ tık', fastStartup: 'boot açılış', noTransparency: 'blur bulanık saydam',
};
const word = (from: Record<string, unknown>, k: string) => { const v = from[k]; return typeof v === 'string' ? v : ''; };
const text = (k: string) => word(T as Record<string, unknown>, k);
type Hit = { tab: Tab; title: string; sub: string; page?: string };
function findSettings(q: string, apps: AppSet[]): Hit[] {
  const words = loose(q.trim()).split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const out: Hit[] = [];
  for (const { id, group } of TABS) {
    const page = text(id), of = group ? text(group) : '';
    const entries: [Record<string, unknown>, string][] = [[T as Record<string, unknown>, ''], ...(INDEX[id] ?? []).map(k => [T, k] as [Record<string, unknown>, string]), ...CARDS.filter(c => c[0] === id).flatMap(([, from, keys]) => keys.map(k => [from, k] as [Record<string, unknown>, string]))];
    for (const [from, k] of entries) {
      const title = k ? word(from, k) : page, sub = k ? word(from, k + 'Sub') : '';
      if (!title) continue;
      const hay = loose([page, of, title, sub, AKA[k || id] ?? ''].join(' '));
      if (words.every(w => hay.includes(w))) out.push({ tab: id, title, sub });
    }
  }
  // what the label itself says comes before what only its page or its note says
  const lq = words.join(' ');
  const said = (h: Hit) => Number(!loose(h.title).includes(lq));
  return [...out.sort((a, b) => said(a) - said(b)).slice(0, 30), ...findInApps(apps, q).sort((a, b) => said(a) - said(b)).slice(0, 30)];
}
/** Commands that end the session or cannot be undone are not tried from Settings. */
const RISKY = ['sys:sleep', 'sys:restart', 'sys:shutdown', 'sys:sign-out', 'sys:empty-trash', 'sys:lock'];

function App() {
  const [tab, setTab] = useState<Tab>(() => asTab(location.hash.slice(1)) ?? 'general');
  const [account, setAccount] = useState(false);
  const sets = useAppSets();
  const [appPage, setAppPage] = useState<Partial<Record<AppId, string>>>({});
  TABS = tabsFor(account, sets.all.map(a => a.id));
  const asked = useRef(false);
  useEffect(() => {
    if (!sets.all.length || asked.current) return;
    asked.current = true;
    const t = asTab(location.hash.slice(1));
    if (t && groupOf(t) === 'apps') setTab(t);
  }, [sets.all]);
  const ofApp = sets.all.find(a => a.id === tab);
  useEffect(() => {
    invoke<{ configured: boolean; signedIn: boolean } | null>('cloud_status').then(c => {
      if (!c?.configured && !c?.signedIn) return;
      setAccount(true);
      if (location.hash === '#account') setTab('account');
    }, () => {});
  }, []);
  // a lock on something of Luna's leads to what opens it
  useEffect(() => {
    if (location.hash === '#luna') setTab('luna');
    const go = () => setTab('luna');
    window.addEventListener('luna-page', go);
    return () => window.removeEventListener('luna-page', go);
  }, []);
  const nav = useRef<HTMLElement>(null);
  const [q, setQ] = useState('');
  const findBox = useRef<HTMLInputElement>(null);
  const hits = q.trim() ? findSettings(q, sets.all) : null;
  // the setting a search result points at: shown, and lit for a moment, once its page is drawn
  const [want, setWant] = useState('');
  useEffect(() => {
    if (!want) return;
    const id = window.setTimeout(() => {
      const el = [...document.querySelectorAll<HTMLElement>('main .field, main .hm-t, main .hm-wt')].find(f => f.querySelector('.ft b, .hm-w b, .hm-wh b')?.textContent === want);
      // one folded away under Advanced is unfolded first
      const fold = el?.closest<HTMLElement>('.more:not(.open)');
      fold?.dispatchEvent(new Event('fm-open'));
      const show = () => { if (!el) return; el.scrollIntoView({ block: 'center', behavior: getLook().anim === 'full' ? 'smooth' : 'auto' }); el.classList.add('found'); setTimeout(() => el.classList.remove('found'), 1600); };
      if (fold) setTimeout(show, 40); else show();
      setWant('');
    }, 60);
    return () => clearTimeout(id);
  }, [want, tab]);
  const go = (h: Hit) => { setQ(''); setTab(h.tab); if (h.page) setAppPage(p => ({ ...p, [h.tab]: h.page })); if (h.title !== text(h.tab)) setWant(h.title); };
  const [s, setS] = useState<Settings | null>(null);
  const [failed, setFailed] = useState<string[]>([]);
  const [checks, setChecks] = useState<Record<string, string>>({});
  const [keyTest, setKeyTest] = useState<'' | 'busy' | 'done'>('');
  // Hold-to-talk keys light up here once a press of theirs started listening.
  const [heard, setHeard] = useState<{ dict?: boolean; agent?: boolean }>({});
  useEffect(() => {
    if (tab !== 'voice') return;
    const u = on<{ state: string; agent: boolean }>('dict-state', p => { if (p.state === 'listening') setHeard(h => ({ ...h, [p.agent ? 'agent' : 'dict']: true })); });
    return () => { u.then(f => f()); };
  }, [tab]);
  const heardChip = (which: 'dict' | 'agent') => heard[which] ? <span className="kok"><Ic n="check" sw={2.4} size={11} />{T.keyWorks}</span> : <span className="khint">{T.keyTry}</span>;
  const [theme, setTheme] = useState(pref.get('theme', 'blood'));
  const [winkey, setWinkey] = useState(pref.get('winkey', '1') === '1');
  const [agents, setAgents] = useState<AgentInfo[]>([]);
  const [agentId, setAgentId] = useState(pref.get('agent', 'moon'));
  const [root, setRoot] = useState('');
  const [rootErr, setRootErr] = useState('');
  const [idx, setIdx] = useState<FileStatus>({ ready: false, count: 0, everything: false });
  const [evBusy, setEvBusy] = useState(false);
  const [evNote, setEvNote] = useState('');
  const [toast, setToast] = useState<{ t: string; bad: boolean } | null>(null);
  const toastT = useRef(0);
  const [dataDir, setDataDir] = useState('');
  const [focusDefaults, setFocusDefaults] = useState<string[]>([]);
  const [siteDraft, setSiteDraft] = useState('');
  const [hogQuiet, setHogQuiet] = useState<string[]>([]);
  useEffect(() => {
    if (tab !== 'general') return;
    invoke<string[]>('focus_default_sites').then(v => { if (Array.isArray(v)) setFocusDefaults(v); }, () => {});
    invoke<string[]>('hog_quiet_list').then(v => { if (Array.isArray(v)) setHogQuiet(v); }, () => {});
  }, [tab]);
  const [desks, setDesks] = useState<Desk[]>([]);
  const [taught, setTaught] = useState<Lesson[]>([]);
  useEffect(() => { if (tab === 'keys') invoke<Desk[]>('desks_list').then(l => { if (Array.isArray(l)) setDesks(l); }, () => {}); if (tab === 'keys') lessons().then(setTaught); }, [tab]);
  const [providers, setProviders] = useState<Provider[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const [comps, setComps] = useState<Component[]>([]);
  const [look, setLookState] = useState<Look>(getLook);
  const [petPref, setPetPref] = useState<{ size: 'S' | 'M' | 'L'; wander: boolean; night: boolean }>(() => { try { return { size: 'M', wander: true, night: true, ...JSON.parse(localStorage.getItem('fm.pet') || '{}') }; } catch { return { size: 'M', wander: true, night: true }; } });
  const updPet = (p: Partial<typeof petPref>) => { const n = { ...petPref, ...p }; setPetPref(n); pref.set('pet', JSON.stringify(n)); };
  const upd = (p: Partial<Look>) => { const n = oneKind({ ...look, ...p }); setLookState(n); setLook(n); };
  // the taskbar goes over with the rest: clear for glass, solid beside a theme
  const dockKind = (glass: boolean) => {
    type Shell = { dock: { enabled: boolean; opaque: boolean } };
    invoke<Shell>('winshell_status').then(async s => {
      if (!s?.dock?.enabled || s.dock.opaque === !glass) return;
      window.dispatchEvent(new CustomEvent('fm-winshell', { detail: await invoke<Shell>('winshell_set_dock', { patch: { opaque: !glass } }) }));
    }).catch(() => {});
  };
  const wearKind = (k: Kind) => { const was = isGlass(look); upd(toKind(look, k)); if (was !== (k === 'glass')) dockKind(k === 'glass'); };
  // the theme too: the notch changes it at sunset (Day and night)
  useEffect(() => { const un = watchLook(setLookState), th = on<{ k: string; v: string }>('fm-pref', p => { if (p.k === 'theme') setTheme(p.v); }); return () => { un.then(f => f()); th.then(f => f()); }; }, []);
  const packList = usePacks();
  /** A built-in theme, or "pack:<id>" for the theme of an added pack (its look comes with it). */
  const pickTheme = async (v: string) => {
    if (v.startsWith('pack:')) {
      const p = await packs.get(v.slice(5)).catch(() => null);
      if (!p?.theme) return;
      setLookState(choosePackTheme(v.slice(5), p.name, p.theme));
    } else { applyTheme(v); pref.set('theme', v); }
    setTheme(v);
  };
  const [prog, setProg] = useState<Record<string, [number, number, string]>>({});
  const [compErr, setCompErr] = useState<Record<string, string>>({});

  useEffect(() => {
    S.get().then(got);
    S.dataDir().then(setDataDir);
    api.agents().then(a => setAgents(a.filter(x => x.installed)));
    // quick while the file index is being built, then only now and then for its count
    let id = 0;
    // asked often while there is something to wait for: the index, or Everything loading its own
    const t = () => files.status().then(s => { setIdx(s); id = window.setTimeout(t, s.ready && (s.everything || !s.installed) ? 15000 : 1500); }, () => { id = window.setTimeout(t, 5000); });
    t();
    const esc = (e: KeyboardEvent) => {
      const el = document.activeElement as HTMLElement | null;
      // In a field, Escape leaves the field (which saves it) rather than closing Settings with
      // what was typed; a menu or the shortcut recorder that handled it keeps it.
      const field = !!el && (el.matches('input:not([type=checkbox]):not([type=radio]):not([type=range]), textarea, select') || el.isContentEditable);
      if (e.key === 'Escape' && !e.defaultPrevented && !el?.classList.contains('rec')) { if (field) el.blur(); else window.close(); }
      if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'f') { e.preventDefault(); findBox.current?.focus(); findBox.current?.select(); return; }
      const k = e.key.toLowerCase();
      if (e.ctrlKey && !e.altKey && !field && !e.defaultPrevented && (k === 'z' || k === 'y')) { e.preventDefault(); undoRef.current(k === 'z' && !e.shiftKey); return; }
      const dir = e.ctrlKey && (e.key === 'Tab' || e.key === 'PageDown' || e.key === 'PageUp') ? (e.key === 'PageUp' || (e.key === 'Tab' && e.shiftKey) ? -1 : 1) : 0;
      if (dir) { e.preventDefault(); setTab(cur => TABS[(TABS.findIndex(x => x.id === cur) + dir + TABS.length) % TABS.length].id); }
    };
    window.addEventListener('keydown', esc);
    // Other windows can point at a page ("Fix it" on a dictation error opens Dictation).
    const page = on<string>('settings-page', p => { const t = asTab(p); if (t) setTab(t); });
    // MoonAgent can change its personality from a conversation; show what it set.
    const changed = on('settings-changed', () => S.get().then(got));
    return () => { clearTimeout(id); window.removeEventListener('keydown', esc); page.then(f => f()); changed.then(f => f()); };
  }, []);

  const scan = (start = false, kind = '') => {
    setScanning(true);
    // a scan that fails leaves the Detect button usable again and says why
    moon.detect(start, kind).then(p => { setProviders(p); setScanning(false); api.agents().then(a => setAgents(a.filter(x => x.installed)), () => {}); }, e => { setScanning(false); flash(String(e), true); });
  };
  // the list, and what downloads stopped part way hold (Install continues them; until then they took
  // space nothing showed)
  const [left, setLeft] = useState(0);
  const loadComps = () => { C.list().then(setComps); C.leftovers().then(setLeft, () => {}); };
  useEffect(() => { if (tab === 'moon' && !providers) scan(); if (tab === 'comps' || tab === 'voice' || tab === 'speech') loadComps(); }, [tab]);
  useEffect(() => { const u = on<{ id: string; done: number; total: number; msg?: string }>('component-progress', p => setProg(o => ({ ...o, [p.id]: [p.done, p.total, p.msg ?? o[p.id]?.[2] ?? ''] }))); return () => { u.then(f => f()); }; }, []);
  const installComp = (id: string) => {
    setCompErr(e => ({ ...e, [id]: '' })); setProg(o => ({ ...o, [id]: [0, 0, ''] }));
    // "busy": the same install is already on its way (Install pressed twice); it goes on, and its
    // own call ends the progress and says how it went
    return C.install(id).then(() => 'ok', e => { const m = String(e); if (m !== 'cancelled' && m !== 'busy') setCompErr(x => ({ ...x, [id]: T.failedInstall + ': ' + m })); return m; })
      .then(r => { if (r !== 'busy') { setProg(o => { const n = { ...o }; delete n[id]; return n; }); loadComps(); } return r === 'ok'; });
  };
  // Remove asks once more: a click on it by mistake deleted a download of up to a few GB
  const [removing, setRemoving] = useState('');
  const removeComp = (id: string) => {
    if (removing !== id) { setRemoving(id); setTimeout(() => setRemoving(r => (r === id ? '' : r)), 2500); return; }
    setRemoving('');
    C.remove(id).then(() => setCompErr(x => ({ ...x, [id]: '' })), e => setCompErr(x => ({ ...x, [id]: String(e) }))).finally(loadComps);
  };
  const clearLeft = () => {
    if (removing !== '_left') { setRemoving('_left'); setTimeout(() => setRemoving(r => (r === '_left' ? '' : r)), 2500); return; }
    setRemoving('');
    C.clear().then(n => { flash(T.freed(dec(n / 1e9, 1))); loadComps(); }, e => flash(String(e), true));
  };
  const hasWhisper = comps.some(c => c.id === 'whisper' && c.installed) && comps.some(c => c.id.startsWith('model') && c.installed);
  const whisperModels = comps.filter(c => c.id.startsWith('model-'));
  const modelBusy = Object.keys(prog).some(id => id.startsWith('model-'));
  // A model that is not there yet is downloaded first, and picked once it is.
  const pickModel = (id: string) => {
    if (!s) return;
    if (!id || whisperModels.find(c => c.id === id)?.installed) { save({ ...s, dict_model: id }); return; }
    installComp(id).then(ok => { if (ok) S.get().then(cur => save({ ...cur, dict_model: id })); });
  };
  // long enough to read, and a newer note is not cut short by the one before
  const flash = (t: string, bad = false) => { setToast({ t, bad }); clearTimeout(toastT.current); toastT.current = window.setTimeout(() => setToast(null), Math.min(7000, Math.max(1400, t.length * 60))); };
  // the windows' own choices (look, theme, pet…) live in their storage, so they travel from here
  const exportBackup = () => {
    const prefs: Record<string, string> = {};
    for (let i = 0; i < localStorage.length; i++) { const k = localStorage.key(i); if (k?.startsWith('fm.')) prefs[k] = localStorage.getItem(k) ?? ''; }
    invoke<string | null>('backup_export', { prefs }).then(p => { if (p) flash(T.saved); }, e => flash(String(e), true));
  };
  const importBackup = () => invoke<{ prefs: Record<string, string>; items: number } | null>('backup_import').then(r => {
    if (!r) return;
    const lookBefore = localStorage.getItem('fm.look');
    for (const [k, v] of Object.entries(r.prefs)) localStorage.setItem(k, v);
    // the other windows take the look and theme as they would from here
    const look = r.prefs['fm.look'], theme = r.prefs['fm.theme'];
    if (theme) pref.set('theme', theme);
    S.get().then(got);
    flash(T.restored(r.items));
    // a look spoilt in the file (edited by hand) is passed over: it stopped the restore half way,
    // with the settings on screen no longer those on disk and nothing said
    if (look) { try { const l = readLook(look); setLookState(l); setLook(l); } catch { if (lookBefore === null) localStorage.removeItem('fm.look'); else localStorage.setItem('fm.look', lookBefore); } }
    // The choices the other windows and FoolMoon itself act on are passed on as picking them here
    // does: written to storage alone, the agent picked, the Win key and the pet stayed as they were.
    const kept = (k: string) => r.prefs['fm.' + k];
    const agent = kept('agent'), wk = kept('winkey'), pet = kept('pet');
    if (agent) { setAgentId(agent); pref.set('agent', agent); }
    if (wk === '0' || wk === '1') { setWinkey(wk === '1'); api.winkey(wk === '1'); pref.set('winkey', wk); }
    if (pet) { try { setPetPref({ size: 'M', wander: true, night: true, ...JSON.parse(pet) }); } catch { /* the pet window reads what it can */ } pref.set('pet', pet); }
    for (const k of ['favs', 'weather.place']) { const v = kept(k); if (v !== undefined) pref.set(k, v); }
    // a backup in the other language turns every window to it, as picking it here does; they stayed
    // in the old one until FoolMoon was started again
    const lang2 = r.prefs['fm.lang'];
    if ((lang2 === 'tr' || lang2 === 'en') && lang2 !== L) pref.set('lang', lang2);
  }, e => flash(String(e), true));

  // Where each shortcut stands; with press, Windows is asked to deliver each one for real.
  const loadChecks = (press = false) => S.checkKeys(press).then(l => {
    setChecks(Object.fromEntries(l.map(c => [c.cmd, c.state])));
    setFailed(l.filter(c => c.state === 'taken' || c.state === 'invalid').map(c => c.cmd));
    return l;
  });
  const runKeyTest = () => { setKeyTest('busy'); loadChecks(true).finally(() => setKeyTest('done')); };
  useEffect(() => { if (tab === 'keys') { setKeyTest(''); loadChecks(); } }, [tab]);

  // Settings as last read from or written to disk. A save sends only what changed since, on top
  // of what is stored now, so a change made meanwhile in another window (setup, the notch,
  // MoonAgent) is not written back over.
  const saved = useRef<Settings | null>(null);
  function got(v: Settings) { saved.current = v; setS(v); }
  const putSettings: Put = async v => {
    const m = { ...(await S.get()), ...(v as Partial<Settings>) };
    got(m);
    setFailed(await S.set(m));
    if (tab === 'keys') loadChecks();
  };
  // What is changed here can be taken back (undo.ts). The windows' own choices each say how they are put back.
  past.page = tab;
  const [, stepped] = useState(0);
  useEffect(() => {
    const puts: Record<string, (v: string | null) => unknown> = {
      themepack: v => { if (v === null) localStorage.removeItem('fm.themepack'); else localStorage.setItem('fm.themepack', v); },
      theme: v => { applyTheme(v ?? 'blood'); pref.set('theme', v ?? 'blood'); setTheme(v ?? 'blood'); },
      look: v => { const l = readLook(v ?? '{}'); setLook(l); setLookState(l); },
      winkey: v => { const w = v !== '0'; setWinkey(w); pref.set('winkey', w ? '1' : '0'); return api.winkey(w); },
      agent: v => { setAgentId(v ?? 'moon'); pref.set('agent', v ?? 'moon'); },
      pet: v => { setPetPref({ size: 'M', wander: true, night: true, ...JSON.parse(v ?? '{}') }); pref.set('pet', v ?? '{}'); },
      daynight: v => pref.set('daynight', v ?? '{}'),
    };
    watchChoices((k, before, after) => { const put = puts[k]; if (put) past.record(k, before, after, v => put(v as string | null)); });
    past.onChange = () => stepped(n => n + 1);
    return () => { watchChoices(() => {}); past.onChange = () => {}; };
  }, []);
  const undo = (back: boolean) => past.go(back).then(st => {
    if (!st) return;
    const p = asTab(st.page);
    if (p) { setQ(''); setTab(p); }
    flash((back ? T.undone : T.redone)(p ? T[p] : ''));
  }, e => flash(String(e), true));
  const undoRef = useRef(undo);
  undoRef.current = undo;
  const save = (n: Settings) => {
    setS(n);
    const base = saved.current as Record<string, unknown> | null;
    const diff = Object.fromEntries(Object.entries(n).filter(([k, v]) => !base || JSON.stringify(v) !== JSON.stringify(base[k])));
    // (a new language reloads every window, this one with its steps)
    if (base && !('lang' in diff)) past.record('s:' + Object.keys(diff).sort().join(), Object.fromEntries(Object.keys(diff).map(k => [k, base[k]])), diff, putSettings);
    return S.get()
      .then(cur => ({ ...cur, ...diff }) as Settings, () => n)
      .then(m => { saved.current = m; setS(m); return S.set(m); })
      .then(f => { setFailed(f); if (!f.length) flash(T.saved); }, e => flash(String(e), true));
  };
  const setKey = (cmd: string, v: string | null) => {
    if (!s) return;
    const hk = { ...s.hotkeys };
    // Cleared shortcuts are kept as "" so a built-in default (Ctrl+Shift+V) does not come back.
    // a combo another command has moves here, and that is said: it was taken from there without a word
    const from = v ? Object.keys(hk).filter(k => k !== cmd && hk[k] === v) : [];
    if (v) { for (const k of from) hk[k] = ''; hk[cmd] = v; } else hk[cmd] = '';
    save({ ...s, hotkeys: hk }).then(() => {
      setKeyTest(''); loadChecks();
      if (v && from.length) flash(T.keyMoved(pretty(v).join('+'), from.map(cmdTitle).join(', ')));
    });
  };
  // Typing a path works, but picking the folder is what most people expect.
  const browseRoot = async () => {
    const p = await files.pickFolder(root.trim() || undefined).catch(() => null);
    if (p && s && !s.roots.includes(p)) { setRootErr(''); setRoot(''); save({ ...s, roots: [...s.roots, p] }); }
  };
  const addRoot = async () => {
    const p = root.trim().replace(/[\\/]+$/, '');
    if (!p || !s) return;
    const ok = await files.exists(p);
    if (!ok) { setRootErr(T.notDir); return; }
    setRootErr(''); setRoot('');
    if (!s.roots.includes(p)) save({ ...s, roots: [...s.roots, p] });
  };

  const dropped = useCards(p => { setQ(''); setTab(p); }, flash);
  const launcherCmds = [{ id: 'clip', title: T.clip, icon: 'clip' }, { id: 'emoji', title: T.emoji, icon: 'smile' }, { id: 'files', title: T.filesCmd, icon: 'folder' }, { id: 'snap', title: T.snapCmd, icon: 'crop' }, { id: 'snap:text', title: T.wordsCmd, icon: 'type' }, { id: 'snap:color', title: T.colorCmd, icon: 'drop' }, { id: 'snap:full', title: T.fullCmd, icon: 'full' }, { id: 'snap:film', title: T.filmCmd, icon: 'cam' }, { id: 'snap:draw', title: T.drawCmd, icon: 'pen' }, { id: 'snap:long', title: T.longCmd, icon: 'below' }, { id: 'snap:watch', title: T.watchCmd, icon: 'eye' }, { id: 'snap:mini', title: T.miniCmd, icon: 'tiny' }, { id: 'controls', title: T.controlsCmd, icon: 'square' }, { id: 'sheet', title: T.sheetCmd, icon: 'calc' }, { id: 'tidy', title: T.tidyCmd, icon: 'down' }, { id: 'sticky', title: T.stickyCmd, icon: 'pin' }, { id: 'subs', title: T.subsCmd, icon: 'chats' }, { id: 'teach:new', title: T.teachCmd, icon: 'bulb' }, { id: 'teach', title: T.taughtCmd, icon: 'bulb' }, { id: 'describe', title: T.describeCmd, icon: 'search' }, { id: 'point', title: T.pointCmd, icon: 'eye' }, { id: 'inside', title: T.insideCmd, icon: 'play' }, { id: 'shots', title: T.shotsCmd, icon: 'image' }, { id: 'meet', title: T.meetCmd, icon: 'mic' }, { id: 'meets', title: T.meetsCmd, icon: 'mic' }, { id: 'apps', title: T.familyCmd, icon: 'moon' }, { id: 'call', title: 'MoonCall', icon: 'phone' }, { id: 'text', title: T.textKey, icon: 'sparkle' }, { id: 'notes', title: T.notesCmd, icon: 'pen' }, { id: 'todo', title: T.todoCmd, icon: 'check' }, { id: 'snippet-new', title: T.snippet, icon: 'pen' }];
  const sysCmds = [['desktop', T.deskShow, 'desk'], ['tasks', T.tasksCmd, 'win'], ['lock', T.lock, 'lock'], ['screen-off', T.screenOff, 'screen'], ['sleep', T.sleep, 'moon'], ['dark-mode', T.dark, 'sun'], ['volume-up', T.volUp, 'vol'], ['volume-down', T.volDown, 'vol'], ['mute', T.mute, 'mute'], ['play-pause', T.playPause, 'vol'], ['next', T.nextTrack, 'vol'], ['empty-trash', T.trash, 'trash'], ['wake', T.wakeCmd, 'ear'], ['awake', T.awakeCmd, 'cup'], ['restart', T.restart, 'refresh'], ['shutdown', T.shutdown, 'power'], ['sign-out', T.signout, 'ext']].map(([id, title, icon]) => ({ id: 'sys:' + id, title, icon }));
  /** All a corner of the screen or an idle key can be given. */
  const jobs = [{ id: 'launcher', title: T.openLauncher, icon: 'search' }, ...launcherCmds, { id: 'notch', title: T.notchKeys, icon: 'keyb' }, { id: 'lens', title: T.lensKey, icon: 'search' }, { id: 'live', title: T.liveKey, icon: 'eye' }, ...sysCmds, ...taught.map(l => ({ id: 'teach:' + l.id, title: T.taughtOne(l.name), icon: 'bulb' })), ...desks.map(d => ({ id: 'desk:' + d.id, title: T.deskCmd(d.name), icon: 'desk' })), ...(desks.length ? [{ id: 'desk-back', title: T.deskBack, icon: 'undo' }] : [])];
  const cmdTitle = (id: string) => [...launcherCmds, ...sysCmds].find(c => c.id === id)?.title
    ?? taught.filter(l => 'teach:' + l.id === id).map(l => T.taughtOne(l.name))[0]
    ?? (id === 'desk-back' ? T.deskBack : id.startsWith('desk:') ? T.deskCmd(desks.find(d => 'desk:' + d.id === id)?.name ?? '?') : undefined)
    ?? WM.find(w => 'wm:' + w.id === id)?.title ?? ({ notch: T.notchKeys, lens: T.lensKey, live: T.liveKey } as Record<string, string>)[id] ?? id;
  const setAlias = (cmd: string, v: string) => {
    if (!s) return;
    const a = { ...(s.aliases ?? {}) };
    const t = v.trim();
    if (t) a[cmd] = t; else delete a[cmd];
    save({ ...s, aliases: a });
  };
  const chip = (id: string) => {
    const st = checks[id];
    if (!st) return null;
    if (st === 'taken') return <span className="kerr">{T.taken}</span>;
    if (st === 'invalid') return <span className="kerr">{T.invalidKey}</span>;
    if (st === 'silent') return <span className="kerr">{T.silentKey}</span>;
    return keyTest === 'done' ? <span className="kok"><Ic n="check" sw={2.4} size={11} />{T.works}</span> : null;
  };
  const keyStates = Object.values(checks);
  const keySummary = keyTest === 'busy' ? T.testing : keyTest === 'done' ? (keyStates.every(x => x === 'ok') ? T.allWork(keyStates.length) : T.someFail(keyStates.filter(x => x !== 'ok').length)) : T.testKeysSub;
  const row = (id: string, title: string, icon: string) => (
    <div className="krow" key={id}>
      <span className="ki"><Ic n={icon} sw={1.8} size={14} /></span><span className="kt">{title}</span>
      {chip(id)}
      {!RISKY.includes(id) && <button className="ktry" title={T.tryKey} aria-label={T.tryKey} onClick={() => S.tryKey(id)}><Ic n="play" sw={1.8} size={11} /></button>}
      <input key={s?.aliases?.[id] ?? ''} className="alias" defaultValue={s?.aliases?.[id] ?? ''} placeholder={T.alias} spellCheck={false} onBlur={e => { if ((s?.aliases?.[id] ?? '') !== e.target.value.trim()) setAlias(id, e.target.value); }} onKeyDown={e => { if (e.key === 'Enter') (e.target as HTMLInputElement).blur(); }} />
      <Recorder value={s?.hotkeys[id]} failed={failed.includes(id)} onChange={v => setKey(id, v)} />
    </div>
  );

  return (
    <div className="set slab">
      <nav ref={nav}>
        <LiquidSelect host={nav} dep={tab + (hits ? ':find' : '')} find={() => nav.current?.querySelector<HTMLElement>('button.on') ?? null} still={getLook().anim !== 'full'} />
        <div className="brand"><Logo size={24} /><b>FoolMoon</b>
          <span className="steps">
            <button onClick={() => undo(true)} disabled={!past.canUndo} title={T.undoIt + ' · Ctrl+Z'} aria-label={T.undoIt}><Ic n="undo" sw={2} size={14} /></button>
            <button onClick={() => undo(false)} disabled={!past.canRedo} title={T.redoIt + ' · Ctrl+Y'} aria-label={T.redoIt}><Ic n="redo" sw={2} size={14} /></button>
          </span>
        </div>
        <label className="find">
          <Ic n="search" sw={1.8} size={13} />
          <input ref={findBox} value={q} placeholder={T.find} aria-label={T.find} spellCheck={false}
            onChange={e => setQ(e.target.value)}
            onKeyDown={e => {
              if (e.key === 'Escape' && q) { e.preventDefault(); setQ(''); }
              else if (e.key === 'Enter' && hits?.length && !composing(e)) go(hits[0]);
              else if (e.key === 'ArrowDown' && hits?.length) { e.preventDefault(); document.querySelector<HTMLElement>('main .fhit')?.focus(); }
            }} />
          <span className="kb">Ctrl F</span>
        </label>
        <Pages nav={nav} tab={tab} off={!!hits} go={t => { setQ(''); setTab(t); }} />
        <span className="sp" />
        <Jobs />
        {toast && <div className={'toast' + (toast.bad ? ' bad' : '')} role={toast.bad ? 'alert' : 'status'}>{toast.t}</div>}
      </nav>
      <FirstTour id="settings" ready={!hits} />
      {hits && <main className="finds" role="listbox" aria-label={T.find}
        onKeyDown={e => {
          const all = [...e.currentTarget.querySelectorAll<HTMLElement>('.fhit')], i = all.indexOf(document.activeElement as HTMLElement);
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); const n = i + (e.key === 'ArrowDown' ? 1 : -1); if (n < 0) findBox.current?.focus(); else all[Math.min(n, all.length - 1)]?.focus(); }
          else if (e.key === 'Escape') { e.preventDefault(); setQ(''); findBox.current?.focus(); }
        }}>
        <h1>{T.find}</h1>
        {hits.length ? hits.map((h, i) => (
          <button key={h.tab + i} className="fhit" role="option" aria-selected="false" onClick={() => go(h)}>
            <span className="ki"><Ic n={TABS.find(t => t.id === h.tab)!.icon} sw={1.8} size={14} /></span>
            <span className="ft"><b>{h.title}</b><small>{h.title === text(h.tab) ? '' : text(h.tab)}{h.sub ? (h.title === text(h.tab) ? '' : ' · ') + h.sub : ''}</small></span>
          </button>
        )) : <p className="muted">{T.noFind}</p>}
      </main>}
      <main key={tab} hidden={!!hits}>
        <h1>{T[tab]}</h1>
        {tab === 'general' && s && <>
          <Home L={L} s={s} setS={setS} save={save} look={look} upd={upd} theme={theme} pickTheme={pickTheme} wearKind={wearKind} winkey={winkey} setWinkey={setWinkey} go={p => setTab(p)} flash={flash} />
          <div className="grp">{HOME_T[L].rest}</div>
          <Field title={T.language} sub={T.languageSub}>
            <select className="sel" value={s.lang} onChange={e => { const v = e.target.value; save({ ...s, lang: v }).finally(() => pref.set('lang', v)); }}>
              <option value="">{T.sysLang}</option><option value="tr">Türkçe</option><option value="en">English</option>
            </select>
          </Field>
          <More id="general">
            <Field title={T.setup} sub={T.setupSub}><button className="btn ghost sm" onClick={() => invoke('onboarding_open')}><Ic n="sparkle" sw={1.8} size={14} />{T.run}</button></Field>
            <Field title={T.agent} sub={T.agentSub}>
              {agents.length ? <select className="sel" value={agentId || agents[0].id} onChange={e => { setAgentId(e.target.value); pref.set('agent', e.target.value); }}>{agents.map(a => <option key={a.id} value={a.id}>{a.name}</option>)}</select> : <span className="muted">{T.noAgent}</span>}
            </Field>
            <Field title={T.clipSkip} sub={T.clipSkipSub}>
              <input key={(s.clip_skip ?? []).join(',')} className="inp" defaultValue={(s.clip_skip ?? []).join(', ')} placeholder={T.clipSkipPh} spellCheck={false}
                onBlur={e => { const v = e.target.value.split(',').map(x => x.trim()).filter(Boolean); if (v.join(',') !== (s.clip_skip ?? []).join(',')) save({ ...s, clip_skip: v }); }}
                onKeyDown={e => { if (e.key === 'Enter') (e.target as HTMLInputElement).blur(); }} />
            </Field>
            <Field title={T.clipDays} sub={T.clipDaysSub}>
              <select className="sel" value={s.clip_days ?? 0} onChange={e => save({ ...s, clip_days: Number(e.target.value) })}>
                {[0, 1, 7, 30, 90].map(d => <option key={d} value={d}>{d ? T.days(d) : T.forever}</option>)}
              </select>
            </Field>
            <Field title={T.focusSites} sub={T.focusSitesSub}>
              <div className="chip-ed">
                <div className="wb-words">
                  {((s.focus_sites ?? focusDefaults) || []).map(d => (
                    <span key={d} className="wb-word">{d}<button type="button" aria-label={T.clear} onClick={() => {
                      const cur = s.focus_sites ?? focusDefaults;
                      save({ ...s, focus_sites: cur.filter(x => x !== d) });
                    }}><Ic n="x" sw={2} size={11} /></button></span>
                  ))}
                  <input className="wb-add" value={siteDraft} placeholder={T.focusSitesPh} spellCheck={false}
                    onChange={e => setSiteDraft(e.target.value)}
                    onKeyDown={e => {
                      if (e.key !== 'Enter') return;
                      const d = siteDraft.trim().toLowerCase().replace(/^https?:\/\//, '').replace(/^www\./, '').split(/[/?#]/)[0];
                      setSiteDraft('');
                      if (!d || !d.includes('.')) return;
                      const cur = s.focus_sites ?? focusDefaults;
                      if (!cur.includes(d)) save({ ...s, focus_sites: [...cur, d] });
                    }} />
                </div>
                {s.focus_sites != null && <button type="button" className="btn ghost sm" onClick={() => save({ ...s, focus_sites: null })}>{T.focusSitesReset}</button>}
              </div>
            </Field>
            <Field title={T.dues} sub={T.duesSub}><Toggle on={!s.no_dues} label={T.dues} onChange={v => save({ ...s, no_dues: !v })} /></Field>
            <Field title={T.errs} sub={T.errsSub}><Toggle on={!s.no_errors} label={T.errs} onChange={v => save({ ...s, no_errors: !v })} /></Field>
            <Field title={T.hogQuiet} sub={T.hogQuietSub}>
              {hogQuiet.length ? (
                <div className="wb-words">
                  {hogQuiet.map(name => (
                    <span key={name} className="wb-word">{name}<button type="button" aria-label={T.clear} onClick={() => {
                      invoke<string[]>('hog_quiet_remove', { name }).then(list => setHogQuiet(list ?? hogQuiet.filter(x => x !== name)), () => {});
                    }}><Ic n="x" sw={2} size={11} /></button></span>
                  ))}
                </div>
              ) : <span className="muted">{T.hogQuietEmpty}</span>}
            </Field>
          </More>
        </>}
        {tab === 'look' && <>
          <LookPick L={L} theme={theme} look={look} onMoon={pickTheme} onKind={wearKind} onLook={upd} />
          {isGlass(look) && <GlassLab L={L} theme={theme} look={look} onLook={upd} />}
          <Field title={T.accent} sub={T.accentSub}>
            <div className="swatches">
              <button aria-pressed={!look.accent} className={'swc theme' + (!look.accent ? ' on' : '')} onClick={() => upd({ accent: '' })} title={T.fromTheme} aria-label={T.fromTheme} />
              {ACCENTS.map(c => <button key={c} title={c} aria-label={c} aria-pressed={look.accent === c} className={'swc' + (look.accent === c ? ' on' : '')} style={{ background: c }} onClick={() => upd({ accent: c })} />)}
              <label className="swc pick" title={T.custom}><input type="color" value={look.accent || '#e5383b'} onChange={e => upd({ accent: e.target.value })} /></label>
            </div>
          </Field>
          <DayNightCard L={L} look={look} worn={() => { setLookState(getLook()); setTheme(pref.get('theme', 'blood')); }} />
          <More id="look">
          <StudioCard L={L} theme={theme} look={look} onLook={upd} pickTheme={pickTheme} flash={flash} />
          {!isGlass(look) && <Field title={T.tint} sub={T.tintSub}>
            <div className="swatches">
              <button aria-pressed={!look.stone} className={'swc theme tn' + (!look.stone ? ' on' : '')} onClick={() => upd({ stone: '' })} title={T.fromTheme} aria-label={T.fromTheme} />
              {(look.material === 'ceramic' || look.material === 'paper' ? PALE_STONES : STONES).map(c => <button key={c} title={c} aria-label={c} aria-pressed={look.stone === c} className={'swc' + (look.stone === c ? ' on' : '')} style={{ background: c }} onClick={() => upd({ stone: c })} />)}
              <label className="swc pick" title={T.custom}><input type="color" value={look.stone || '#1e1b1c'} onChange={e => upd({ stone: e.target.value })} /></label>
            </div>
          </Field>}
          <AppLooks L={L} flash={flash} />
          </More>
          <div className="grp">{T.windowGrp}</div>
          <Field title={T.font}><Range min={85} max={125} step={5} value={look.font} show={pct} onChange={v => upd({ font: v })} /></Field>
          <Field title={T.lens} sub={T.lensSub}><Toggle on={!!look.lens} onChange={v => upd({ lens: v })} /></Field>
          <Field title={T.compact} sub={T.compactSub}><Toggle on={look.compact} onChange={v => upd({ compact: v })} /></Field>
          <Field title={T.width}><Range min={640} max={960} step={10} value={look.width} show={v => v + ' px'} onChange={v => upd({ width: v })} /></Field>
          <Field title={T.anim}>
            <div className="seg">{([['full', T.aFull], ['reduced', T.aReduced], ['off', T.aOff]] as const).map(([v, l]) => <button key={v} aria-pressed={look.anim === v} className={look.anim === v ? 'on' : ''} onClick={() => upd({ anim: v })}>{l}</button>)}</div>
          </Field>
          {s && <>
            <div className="grp">{T.petGrp}</div>
            <Field title={T.pet} sub={T.petSub}><Toggle on={!s.pet_off} onChange={v => { setS({ ...s, pet_off: !v }); invoke('pet_show', { on: v }).catch(() => {}); }} /></Field>
            <PetMaker s={s} list={packList} flash={flash} changed={() => S.get().then(got)} />
            {!s.pet_off && <>
              {packList.some(p => p.pet) && <Field title={T.petWhich}>
                <div className="seg">{[['', T.moonPet], ...packList.filter(p => p.pet).map(p => [p.id, p.pet])].map(([v, l]) => <button key={v} aria-pressed={(s.pet_pack || '') === v} className={(s.pet_pack || '') === v ? 'on' : ''} onClick={() => save({ ...s, pet_pack: v })}>{l}</button>)}</div>
              </Field>}
              <Field title={T.petHome} sub={T.petHomeSub}>
                <div className="seg">{([['', T.hDesk], ['notch', T.hNotch]] as const).map(([v, l]) => <button key={v} aria-pressed={(s.pet_home || '') === v} className={(s.pet_home || '') === v ? 'on' : ''} onClick={() => { setS({ ...s, pet_home: v }); invoke('pet_home', { home: v }).catch(() => {}); }}>{l}</button>)}</div>
              </Field>
              {s.pet_home !== 'notch' && <Field title={T.petReplies} sub={T.petRepliesSub}>
                <div className="seg">{([['', T.rPet], ['notch', T.rNotch]] as const).map(([v, l]) => <button key={v} aria-pressed={(s.pet_replies === 'notch' ? 'notch' : '') === v} className={(s.pet_replies === 'notch' ? 'notch' : '') === v ? 'on' : ''} onClick={() => save({ ...s, pet_replies: v })}>{l}</button>)}</div>
              </Field>}
            </>}
            {!s.pet_off && s.pet_home !== 'notch' && <>
              <Field title={T.petSize}>
                <div className="seg">{(['S', 'M', 'L'] as const).map(v => <button key={v} aria-pressed={petPref.size === v} className={petPref.size === v ? 'on' : ''} onClick={() => updPet({ size: v })}>{v}</button>)}</div>
              </Field>
              <Field title={T.petWander}><Toggle on={petPref.wander} onChange={v => updPet({ wander: v })} /></Field>
              <Field title={T.petNight} sub={T.petNightSub}><Toggle on={petPref.night} onChange={v => updPet({ night: v })} /></Field>
              <PetMind /><PetHabits />
            </>}
          </>}
          {s && <PacksCard L={L} s={s} list={packList} theme={theme} look={look} pickTheme={pickTheme} pickPet={id => save({ ...s, pet_pack: id })} flash={flash} />}
          <button className="btn ghost" onClick={() => upd({ ...LOOK })}><Ic n="refresh" sw={1.8} size={14} />{T.resetLook}</button>
        </>}
        {tab === 'market' && <MarketTab L={L} look={look} theme={theme} list={packList} pickTheme={pickTheme} setLook={(l, t) => { setLookState(l); setLook(l); if (t) setTheme(t); }} flash={flash} />}
        {tab === 'widgets' && s && <WidgetsTab L={L} s={s} onShown={v => setS({ ...s, widgets: v })} flash={flash} />}
        {tab === 'devices' && <DevicesTab flash={flash} />}
        {tab === 'call' && s && <CallTab Field={Field} Toggle={Toggle} onSwitch={v => setS({ ...s, call: v })} flash={flash} />}
        {tab === 'notch' && <>
          <NotchLab look={look} upd={upd} L={L}>
            {(look.notch === 'pill' || look.notch === 'perch') && (
              <Field title={T.notchColor} sub={T.notchColorSub}>
                <div className="swatches">
                  <button aria-pressed={!look.notchColor} className={'swc theme nc' + (!look.notchColor ? ' on' : '')} onClick={() => upd({ notchColor: '' })} title={T.fromTheme} aria-label={T.fromTheme} />
                  {NOTCHES.map(c => <button key={c} title={c} aria-label={c} aria-pressed={look.notchColor === c} className={'swc' + (look.notchColor === c ? ' on' : '')} style={{ background: c }} onClick={() => upd({ notchColor: c })} />)}
                  <label className="swc pick" title={T.custom}><input type="color" value={look.notchColor || '#050405'} onChange={e => upd({ notchColor: e.target.value })} /></label>
                </div>
              </Field>
            )}
            <Field title={T.taskbar} sub={T.taskbarSub}><Toggle on={look.taskbar === true} onChange={v => upd({ taskbar: v })} /></Field>
            {look.taskbar === true && (
              <p className="dock-note"><Ic n="shield" sw={1.8} size={14} />{T.dockAutoOff}</p>
            )}
            <Field title={T.hoverOpen} sub={T.hoverOpenSub}><Toggle on={look.hoverOpen} onChange={v => upd({ hoverOpen: v })} /></Field>
            <Field title={T.fsHide} sub={T.fsHideSub}><Toggle on={look.fsHide} onChange={v => upd({ fsHide: v })} /></Field>
            <Field title={T.music} sub={T.musicSub}><Toggle on={look.music} onChange={v => upd({ music: v })} /></Field>
            {look.music && <Field title={T.lyrics} sub={T.lyricsSub}><Toggle on={look.lyrics} onChange={v => upd({ lyrics: v })} /></Field>}
            <More id="notch">
              <Field title={T.fling} sub={T.flingSub}><Toggle on={look.fling !== false} onChange={v => upd({ fling: v })} /></Field>
              <Field title={T.split} sub={T.splitSub}><Toggle on={look.split !== false} onChange={v => upd({ split: v })} /></Field>
              <Field title={T.reach} sub={T.reachSub}><Toggle on={look.reach !== false} onChange={v => upd({ reach: v })} /></Field>
              <Field title={T.recap} sub={T.recapSub}><Toggle on={look.recap !== false} onChange={v => upd({ recap: v })} /></Field>
              <Field title={T.wheel} sub={T.wheelSub}><Toggle on={look.wheel} onChange={v => upd({ wheel: v })} /></Field>
              <Field title={T.hideApps} sub={T.hideAppsSub}><Toggle on={look.hideApps} onChange={v => upd({ hideApps: v })} /></Field>
              <Field title={T.sounds} sub={T.soundsSub}><Toggle on={look.sounds} onChange={v => { upd({ sounds: v }); invoke('set_sounds', { on: v }).catch(() => {}); }} /></Field>
              {look.music && <Field title={T.musicTint} sub={T.musicTintSub}><Toggle on={look.musicTint} onChange={v => upd({ musicTint: v })} /></Field>}
            </More>
          </NotchLab>
        </>}
        {tab === 'moon' && s && <>
          <p className="lead">{T.moonLead}</p>
          <ModelAdvice L={L} current={s.moon_model} provider={s.moon_provider} fast={!!s.engine_fast} onFast={() => S.get().then(got)} vision={s.vision_model} onUse={(id, role, source) => { const n = role === 'vision' ? { ...s, vision_model: id } : useServer(s, source, id); save(n); scan(); }} />
          <PersonaCard L={L} s={s} save={save} />
          <div className="grp">{T.computer}</div>
          <Field title={T.computerUse} sub={T.computerUseSub}><Toggle on={!s.computer_off} onChange={v => save({ ...s, computer_off: !v })} /></Field>
          {!s.computer_off && <Field title={T.gameInput} sub={T.gameInputSub}><Toggle on={!!s.game_input} onChange={v => save({ ...s, game_input: v })} /></Field>}
          <PermsCard s={s} save={save} Field={Field} />
          <div className="grp">{T.musicGrp}</div>
          <Field title={T.musicPlayer} sub={T.musicPlayerSub}><Toggle on={!!s.music_player} onChange={v => save({ ...s, music_player: v })} /></Field>
          {!!s.music_player && <Field title={T.ytSignIn} sub={T.ytSignInSub}><button className="btn ghost sm" onClick={() => invoke('player_sign_in').catch(() => {})}><Ic n="lock" sw={1.8} size={14} />{T.signIn}</button></Field>}
          <div className="grp">{T.servers}</div>
          {providers && !providers.length && <p className="muted">{T.noProvider}</p>}
          {providers?.filter(p => !p.kind.startsWith('custom:')).map(p => (
            <div className="prov" key={p.kind}>
              <span className={'dotc ' + (p.running ? 'on' : 'off')} /><b>{p.name}</b><span className="muted">{p.kind === 'foolmoon' ? T.ready : p.running ? T.running : T.stopped}{', '}{p.models.length ? T.nModels(p.models.length) : T.noModels}</span>
              <span className="sp" />
              {!p.running && <button className="btn ghost sm" onClick={() => scan(true, p.kind)}>{T.start}</button>}
            </div>
          ))}
          <AccountsCard L={L} flash={flash} onChange={() => scan()} onUse={(kind, model) => S.get().then(cur => save(useServer(cur, kind, model))).then(() => scan())} />
          <ServersCard L={L} providers={providers} active={s.moon_provider} onChange={() => scan()} onUse={(kind, model) => S.get().then(cur => save(useServer(cur, kind, model))).then(() => scan())} />
          <OrderCard L={L} s={s} save={save} providers={providers} agents={agents} />
          <Field title={T.aiCmds} sub={T.aiCmdsSub}><button className="btn ghost sm" onClick={() => upd({ aiCmds: [...(look.aiCmds ?? []), { id: Date.now().toString(36), key: '', name: '', prompt: '' }] })}><Ic n="plus" sw={1.8} size={14} />{T.aiAdd}</button></Field>
          {(look.aiCmds ?? []).map(c => {
            const set = (p: Partial<typeof c>) => upd({ aiCmds: (look.aiCmds ?? []).map(x => (x.id === c.id ? { ...x, ...p } : x)) });
            return (
              <div className="aicmd" key={c.id}>
                <input className="inp kw" defaultValue={c.key} placeholder={T.aiKey} aria-label={T.aiKey} spellCheck={false} onBlur={e => { const v = e.target.value.trim().split(/\s+/)[0] ?? ''; if (v !== c.key) set({ key: v }); }} />
                <input className="inp" defaultValue={c.name} placeholder={T.aiName} aria-label={T.aiName} onBlur={e => { if (e.target.value.trim() !== c.name) set({ name: e.target.value.trim() }); }} />
                <textarea className="inp" defaultValue={c.prompt} placeholder={T.aiPrompt} aria-label={T.aiPrompt} rows={2} onBlur={e => { if (e.target.value.trim() !== c.prompt) set({ prompt: e.target.value.trim() }); }} />
                <button className="btn ghost sm" aria-label={T.aiDel} title={T.aiDel} onClick={() => upd({ aiCmds: (look.aiCmds ?? []).filter(x => x.id !== c.id) })}><Ic n="trash" sw={1.8} size={14} /></button>
              </div>
            );
          })}
          <More id="moon">
          <Field title={T.provider} sub={T.providerSub}>
            <select className="sel" value={s.moon_provider} onChange={e => save(useServer(s, e.target.value, ''))}>
              <option value="">{T.auto}</option>
              {providers?.map(p => <option key={p.kind} value={p.kind}>{p.name}</option>)}
            </select>
          </Field>
          <Field title={T.model} sub={T.modelSub}>
            <select className="sel" value={s.moon_model} onChange={e => { const m = e.target.value; const p = providers?.find(x => x.models.includes(m)); save(useServer(s, m ? p?.kind ?? s.moon_provider : s.moon_provider, m)); }}>
              <option value="">{T.auto}</option>
              {providers?.filter(p => !s.moon_provider || p.kind === s.moon_provider).flatMap(p => p.models.map(m => <option key={p.kind + m} value={m}>{m}</option>))}
            </select>
          </Field>
          <Field title={T.think} sub={T.thinkSub}><Toggle on={!s.agent_quick} onChange={v => save({ ...s, agent_quick: !v })} /></Field>
          <Field title={T.ctx} sub={T.ctxSub}>
            <select className="sel" value={s.moon_ctx ?? 0} onChange={e => save({ ...s, moon_ctx: Number(e.target.value) })}>
              <option value={0}>{T.auto}</option>
              {[8192, 16384, 32768, 65536, 131072].map(n => <option key={n} value={n}>{n / 1024}K</option>)}
            </select>
          </Field>
          <Field title={T.manyModels} sub={T.manyModelsSub}><Toggle on={!!s.many_models} onChange={v => save({ ...s, many_models: v })} /></Field>
          <Field title={T.visionModel} sub={T.visionModelSub} warn={visionWhy(s, providers)}>
            <select className="sel" value={s.vision_model} onChange={e => save({ ...s, vision_model: e.target.value })}>
              <option value="">{T.none}</option>
              {providers?.flatMap(p => p.models.map(m => <option key={p.kind + m} value={m}>{m}</option>))}
            </select>
          </Field>
          <Field title={T.reset} sub={T.resetSub}><button className="btn ghost sm" onClick={() => moon.reset().then(() => flash(T.resetDone))}><Ic n="refresh" sw={1.8} size={14} />{T.reset}</button></Field>
          </More>
          <button className="btn ghost" disabled={scanning} onClick={() => scan()}><Ic n="refresh" sw={1.8} size={14} />{T.detect}</button>
        </>}
        {tab === 'links' && <LinksTab L={L} flash={flash} />}
        {tab === 'speech' && s && <SpeechTab L={L} s={s} save={save} comps={comps} prog={prog} compErr={compErr} install={installComp} cancel={(id: string) => C.cancel(id)} />}
        {tab === 'voice' && s && <>
          <p className="lead">{T.voiceLead(keyLabel(s.dict_key || 'RightAlt'), s.agent_key && s.agent_key !== 'Off' && s.agent_key !== (s.dict_key || 'RightAlt') ? keyLabel(s.agent_key) : '')}</p>
          <DictStatusCard L={L} comps={comps} prog={prog} errors={compErr} install={installComp} s={s} save={save} />
          <Field title={T.dictKey} sub={T.dictKeySub}>
            {s.dict_key !== 'Off' && heardChip('dict')}
            <select className="sel" value={s.dict_key || 'RightAlt'} onChange={e => { setHeard(h => ({ ...h, dict: false })); save({ ...s, dict_key: e.target.value }); }}>
              {DICT_KEYS.map(k => <option key={k} value={k} disabled={k === s.agent_key}>{keyLabel(k)}</option>)}
              <option value="Off">{T.off}</option>
            </select>
          </Field>
          <Field title={T.agentKey} sub={T.agentKeySub}>
            {s.agent_key && s.agent_key !== 'Off' && heardChip('agent')}
            <select className="sel" value={s.agent_key || 'Off'} onChange={e => { setHeard(h => ({ ...h, agent: false })); save({ ...s, agent_key: e.target.value === 'Off' ? '' : e.target.value }); }}>
              <option value="Off">{T.off}</option>
              {DICT_KEYS.map(k => <option key={k} value={k} disabled={k === (s.dict_key || 'RightAlt')}>{keyLabel(k)}</option>)}
            </select>
          </Field>
          <Field title={T.dictStyle} sub={T.dictStyleSub}>
            <select className="sel" value={s.dict_style ?? ''} onChange={e => save({ ...s, dict_style: e.target.value })}>
              {(['', 'fix', 'formal', 'mail', 'casual'] as const).map((id, i) => <option key={id} value={id}>{T.dictStyles[i]}</option>)}
            </select>
          </Field>
          <Field title={T.engine} sub={T.engineSub}>
            <select className="sel" value={s.dict_engine} onChange={e => save({ ...s, dict_engine: e.target.value })}>
              <option value="">{T.engAuto}</option>
              <option value="windows">{T.engWin}</option>
              <option value="whisper" disabled={!hasWhisper}>{T.engWhisper}</option>
            </select>
          </Field>
          {comps.some(c => c.id === 'whisper' && c.installed) && whisperModels.length > 0 && <Field title={T.dictModel} sub={T.dictModelSub}>
            <select className="sel" value={whisperModels.some(c => c.id === s.dict_model && c.installed) ? s.dict_model : ''} disabled={modelBusy} onChange={e => pickModel(e.target.value)}>
              <option value="">{T.auto}</option>
              {whisperModels.map(c => <option key={c.id} value={c.id}>{c.name.replace(/^Whisper model(i)? /, '')}{c.installed ? '' : ' · ' + T.dlModel(c.size)}</option>)}
            </select>
          </Field>}
          <Field title={T.dictLang}>
            <select className="sel" value={s.dict_lang} onChange={e => save({ ...s, dict_lang: e.target.value })}>
              <option value="">{T.langAuto}</option><option value="tr">Türkçe</option><option value="en">English</option>
            </select>
          </Field>
          <div className="grp">{DICT_B[L].book}</div>
          <p className="muted note">{DICT_B[L].bookSub}</p>
          <WordBook L={L} s={s} save={save} />
          <Field title={DICT_B[L].fillers} sub={DICT_B[L].fillersSub}><Toggle on={!s.dict_fillers_keep} onChange={v => save({ ...s, dict_fillers_keep: !v })} /></Field>
          <div className="grp">{DICT_B[L].history}</div>
          <p className="muted note">{DICT_B[L].historySub}</p>
          <DictHistory L={L} s={s} save={save} />
          <div className="grp">{T.wake}</div>
          <Field title={T.wake} sub={T.wakeSub}><Toggle on={!!s.wake_word} onChange={v => save({ ...s, wake_word: v })} /></Field>
          <WakeCard L={L} s={s} save={save} />
          <MyVoice L={L} />
          <Field title={T.talk} sub={T.talkSub}><Toggle on={!!s.talk_auto} onChange={v => save({ ...s, talk_auto: v })} /></Field>
          <More id="voice">
            {s.wake_word && <Field title={T.wakeGames} sub={T.wakeGamesSub}><Toggle on={!!s.wake_in_games} onChange={v => save({ ...s, wake_in_games: v })} /></Field>}
            <Field title={T.early} sub={T.earlySub}><Toggle on={!s.early_off} onChange={v => save({ ...s, early_off: !v })} /></Field>
            <Field title={T.barge} sub={T.bargeSub}><Toggle on={!s.barge_off} onChange={v => save({ ...s, barge_off: !v })} /></Field>
            <Field title={T.vad} sub={T.vadSub}>
              <div className="range"><input type="range" style={{ '--v': ((s.vad_ms || 1200) / 1000 - 0.4) / 3.60 } as React.CSSProperties} min={0.4} max={4} step={0.1} value={(s.vad_ms || 1200) / 1000} onChange={e => setS({ ...s, vad_ms: Math.round(Number(e.target.value) * 1000) })} onPointerUp={() => save(s)} onKeyUp={() => save(s)} /><span>{dec((s.vad_ms || 1200) / 1000, 1)} {T.sec}</span></div>
            </Field>
          </More>
          <p className="muted note">{T.winNote}</p>
        </>}
        {tab === 'notices' && s && <NoticesTab L={L} s={s} save={save} go={p => setTab(p)} />}
        {tab === 'cmds' && s && <VoiceCmdsTab L={L} s={s} save={save} commands={[
          { title: VC_T[L].groupLauncher, items: [...launcherCmds, { id: 'notch', title: T.notchKeys }, { id: 'lens', title: T.lensKey }, { id: 'live', title: T.liveKey }] },
          { title: VC_T[L].groupSys, items: sysCmds },
          { title: VC_T[L].groupWm, items: WM.map(w => ({ id: 'wm:' + w.id, title: w.title })) },
        ]} />}
        {tab === 'comps' && <>
          <p className="lead">{T.compsLead}</p>
          {left > 0 && !Object.keys(prog).length && (
            <div className="leftover"><small className="muted">{T.leftovers(dec(left / 1e9, 1))}</small><button className={'btn ghost sm' + (removing === '_left' ? ' danger' : '')} onClick={clearLeft}>{removing === '_left' ? T.removeSure : T.remove}</button></div>
          )}
          <div className="card">
            {comps.map(c => {
              const p = prog[c.id];
              return (
                <div className="comp" key={c.id}>
                  <span className="ki"><Ic n={c.id === 'whisper' ? 'mic' : 'box'} sw={1.8} size={14} /></span>
                  <div className="ct">
                    <b>{c.name}{c.recommended && <span className="badge acc">{T.recommended}</span>}</b>
                    <small>{T.source}: <button className="link mono" onClick={() => api.open(c.source)}>{c.source.replace('https://', '')}</button> · {c.size}</small>
                    {p && <span className={'pbar' + (p[1] ? '' : ' ind')}><i style={{ width: p[1] ? (p[0] / p[1]) * 100 + '%' : undefined }} /></span>}
                    {p && <small className="mono plog">{p[1] ? mb(p[0]) + ' / ' + mb(p[1]) : p[2] || mb(p[0])}</small>}
                    {compErr[c.id] && <small className="bad">{compErr[c.id]}</small>}
                  </div>
                  {/* the second click of a double click on Install lands here: it does not cancel */}
                  {p ? <button className="btn ghost sm" onClick={e => { if (e.detail < 2) C.cancel(c.id); }}>{T.cancel}</button>
                    : c.installed ? <><span className="ok">{T.installed}</span><button className={'btn ghost sm' + (removing === c.id ? ' danger' : '')} onClick={() => removeComp(c.id)}>{removing === c.id ? T.removeSure : T.remove}</button></>
                    : <button className="btn sm" onClick={() => installComp(c.id)}>{T.install}</button>}
                </div>
              );
            })}
          </div>
        </>}
        {tab === 'keys' && s && <>
          <p className="lead">{T.hotkeysSub}</p>
          <Field title={T.keysMode} sub={T.keysModeSub}><Toggle on={look.keys} onChange={v => { setLookState({ ...look, keys: v }); setKeyboardMode(v).then(() => loadChecks(), () => {}); }} /></Field>
          <div className={'ktest' + (keyTest === 'done' && keyStates.some(x => x !== 'ok') ? ' bad' : '')}>
            <button className="btn sm" disabled={keyTest === 'busy'} onClick={runKeyTest}><Ic n={keyTest === 'busy' ? 'timer' : 'check'} sw={2} size={14} />{T.testKeys}</button>
            <span>{keySummary}</span>
          </div>
          <div className="grp">{T.launcherGrp}</div>
          <div className="card">
            <div className="krow">
              <span className="ki"><Ic n="search" sw={1.8} size={14} /></span><span className="kt">{T.openLauncher}</span>
              {chip('launcher')}
              <span className="kspace" />
              <span className="recw"><span className="rec fixed"><span className="keys">{['Alt', 'Space'].map(k => <span key={k} className="kb">{k}</span>)}</span></span><span className="xgap" /></span>
            </div>
            {launcherCmds.map(c => row(c.id, c.title, c.icon))}
            {desks.map(d => row('desk:' + d.id, T.deskCmd(d.name), 'desk'))}
            {desks.length > 0 && row('desk-back', T.deskBack, 'undo')}
            {taught.map(l => row('teach:' + l.id, T.taughtOne(l.name), 'bulb'))}
            {row('notch', T.notchKeys, 'keyb')}
            {row('lens', T.lensKey, 'search')}
            {row('live', T.liveKey, 'eye')}
          </div>
          <Keymap L={L} s={s} save={save} cmds={jobs} />
          <WinKeysCard s={s} save={save} Field={Field} Toggle={Toggle} />
          <div className="grp">{T.sysGrp}</div>
          <div className="card">{sysCmds.map(c => row(c.id, c.title, c.icon))}</div>
          <div className="grp">{T.wmGrp}</div>
          <div className="card">{WM.map(w => row('wm:' + w.id, w.title, 'win'))}</div>
          <More id="keys"><HookCard s={s} save={save} Field={Field} Toggle={Toggle} /></More>
        </>}
        {tab === 'dock' && <WinShellHub page="dock" look={look} updLook={upd} flash={flash} />}
        {tab === 'windows' && s && <>
          <Desks L={L} flash={flash} toKeys={() => setTab('keys')} />
          <Corners L={L} s={s} save={save} look={look} cmds={jobs} />
          <WinShellHub page="windows" look={look} updLook={upd} flash={flash} quiet={!!s.quiet_shell} setQuiet={v => save({ ...s, quiet_shell: v })} />
          <p className="lead">{T.wmLead}</p>
          <Field title={T.gap} sub={T.gapSub}>
            <span className="wmprev" style={{ '--g': `${Math.max(1, s.gap / 2)}px` } as React.CSSProperties} aria-hidden><i /><i /><i /></span>
            <div className="range"><input type="range" style={{ '--v': (s.gap - 0) / 32.00 } as React.CSSProperties} min={0} max={32} value={s.gap} onChange={e => setS({ ...s, gap: Number(e.target.value) })} onPointerUp={() => save(s)} onKeyUp={() => save(s)} /><span>{s.gap} px</span></div>
          </Field>
          <Field title={T.layouts} sub={T.layoutsSub}>
            {WM.some(w => s.hotkeys['wm:' + w.id]) && <span className="muted wmkeys">{T.withKeys(WM.filter(w => s.hotkeys['wm:' + w.id]).length, WM.length)}</span>}
            <button className="btn ghost sm" onClick={() => setTab('keys')}><Ic n="keyb" sw={1.8} size={13} />{T.toKeys}</button>
          </Field>
        </>}
        {tab === 'search' && s && <>
          <Field title={T.evTitle} sub={T.evSub}>
            {idx.everything ? <span className="muted">{T.evOn}</span>
              : evBusy ? <span className="muted">{T.evBusy}</span>
              : idx.installed ? <span className="muted">{T.evLoading}</span>
              : <button className="btn sm" onClick={() => { setEvBusy(true); setEvNote(''); files.everything().then(() => files.status().then(setIdx), e => setEvNote(String(e))).finally(() => setEvBusy(false)); }}><Ic n="down" sw={1.8} size={13} />{T.evGet}</button>}
          </Field>
          {evNote && <p className="err" role="alert">{evNote}</p>}
          <Field title={T.roots} sub={T.rootsSub}><span className="muted">{idx.everything ? T.evIdle : T.index(idx.count, idx.ready)}</span></Field>
          <div className="card">
            {s.roots.map(r => <div className="krow" key={r}><span className="ki"><Ic n="folder" sw={1.8} size={14} /></span><span className="kt mono">{r}</span><button className="x" aria-label={T.clear} title={T.clear} onClick={() => save({ ...s, roots: s.roots.filter(x => x !== r) })}><Ic n="x" sw={2} size={12} /></button></div>)}
            <div className="krow add"><input value={root} placeholder={T.addRoot} spellCheck={false} onChange={e => { setRoot(e.target.value); setRootErr(''); }} onKeyDown={e => e.key === 'Enter' && addRoot()} />{root.trim() ? <button className="btn" onClick={addRoot}>{T.add}</button> : <button className="btn" onClick={browseRoot}><Ic n="folder" sw={1.8} size={14} />{T.browse}</button>}</div>
          </div>
          {rootErr && <p className="err" role="alert">{rootErr}</p>}
          <button className="btn ghost" onClick={() => files.reindex()}><Ic n="refresh" sw={1.8} size={14} />{T.reindex}</button>
        </>}
        {tab === 'privacy' && <PrivacyTab />}
        {tab === 'account' && <AccountTab onRestored={() => S.get().then(got)} />}
        {tab === 'luna' && <LunaTab L={L} go={setTab} />}
        {tab === 'trophies' && <TrophiesTab flash={flash} goTab={p => { const t = asTab(p); if (t) setTab(t); }} />}
        {tab === 'guide' && <GuideTab account={account} goTab={p => { const t = asTab(p); if (t) setTab(t); }} />}
        {tab === 'about' && <>
          <div className="about"><Logo size={64} /><div><b>FoolMoon {__APP_VERSION__}</b><p>{T.aboutText}</p></div></div>
          {s && <UpdateCard s={s} save={save} Field={Field} Toggle={Toggle} />}
          <Field title={T.licence} sub={T.licenceSub}><button className="btn ghost sm" onClick={() => api.open('https://github.com/zaorenn/foolmoon-launcher')}><Ic n="globe" sw={1.8} size={14} />{T.sourceCode}</button></Field>
          {SUPPORT && <Field title={T.help} sub={T.helpSub}><button className="btn ghost sm" onClick={() => writeUs('FoolMoon')}><Ic n="mail" sw={1.8} size={14} />{T.helpGo}</button></Field>}
          <ResCard Field={Field} />
          <Field title={T.backup} sub={T.backupSub}>
            <div className="row2">
              <button className="btn ghost sm" onClick={exportBackup}><Ic n="down" sw={1.8} size={14} />{T.exportB}</button>
              <button className="btn ghost sm" onClick={importBackup}><Ic n="upload" sw={1.8} size={14} />{T.importB}</button>
            </div>
          </Field>
          <More id="about">
            {s && <EnginesIdle s={s} save={save} Field={Field} />}
            {s && <Field title={T.sealFiles} sub={T.sealFilesSub}><Toggle on={!s.plain_files} onChange={v => save({ ...s, plain_files: !v })} /></Field>}
            <Field title={T.data}><button className="btn ghost path" onClick={() => dataDir && api.open(dataDir)}><Ic n="folder" sw={1.8} size={14} />{dataDir}</button></Field>
            <Field title={T.logs} sub={T.logsSub}><button className="btn ghost sm" onClick={() => dataDir && api.open(dataDir + '\\logs')}><Ic n="folder" sw={1.8} size={14} />{T.logs}</button></Field>
          </More>
        </>}
        {ofApp && <AppSettings a={ofApp} L={L} page={appPage[ofApp.id] ?? ''} setPage={id => setAppPage(p => ({ ...p, [ofApp.id]: id }))}
          changed={(k, v) => sets.changed(ofApp.id, k, v)} flash={flash} dock={() => setTab('dock')} />}
      </main>
      {dropped}
    </div>
  );
}

titleBar();
mount(<App />);
