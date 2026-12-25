import { mount } from '../ui/safe';
import { useEffect, useRef, useState } from 'react';
import { Logo } from '../ui/logo';
import { flushSync } from 'react-dom';
import { startScene, type Scene } from './sky';
import { GO, HIT, blow, spread, strike, type Tone } from './strike';
import { markPics, paintMark, type MarkPics } from '../ui/mark';
import { PrivacyPick } from '../settings/privacy';
import { ModelAdvice } from '../settings/models';
import { OfflineDictation } from '../settings/dictation';
import { motion, AnimatePresence, MotionConfig, LayoutGroup } from 'motion/react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import '../ui/native';
import '../ui/tokens.css';
import './onboarding.css';
import { api, lang, moon, on, settings as S, uiLog, type Provider, type Settings } from '../ui/bridge';
import { applyLook, applyTheme, getLook, pref } from '../ui/look';
import { Ic } from '../ui/icons';
import { useAnim } from '../ui/anim';
import * as i18n from '../i18n/onboarding/main';

const TEXT = i18n.TEXT;

const STEPS = ['intro', 'look', 'private', 'winkey', 'agent', 'voice', 'done'] as const;
type Step = (typeof STEPS)[number];
const SPRING = { type: 'spring', stiffness: 260, damping: 30, mass: 0.9 } as const;
const EASE = [0.2, 0.9, 0.25, 1] as const;
const DICT_KEYS = ['RightAlt', 'RightCtrl', 'CapsLock', 'F13', 'Off'];
const PREF_MODELS = ['qwen3.5-9b', 'qwen3.5', 'qwen3-8b', 'qwen3', 'qwen2.5', 'llama3.1', 'llama3.2', 'gemma', 'mistral'];

/** The Windows key, pressed now and then, opening a small launcher that finds Spotify. */
function WinDemo({ on, q, app, settings }: { on: boolean; q: string; app: string; settings: string }) {
  const [t, setT] = useState(0);
  useEffect(() => {
    if (!on) { setT(0); return; }
    let n = 0;
    const id = setInterval(() => setT((n = (n + 1) % 14)), 280);
    return () => clearInterval(id);
  }, [on]);
  const pressed = on && t === 1;
  const open = on && t >= 2 && t <= 12;
  const typed = q.slice(0, Math.max(0, Math.min(q.length, t - 3)));
  return (
    <div className="windemo">
      <div className="kbd" aria-hidden="true">
        <Keycap k="Ctrl" /><Keycap k="Fn" /><span className={'cap win' + (on ? ' lit' : '') + (pressed ? ' down' : '')}><WinGlyph /></span><Keycap k="Alt" /><span className="space" /><Keycap k="Alt" /><Keycap k="Ctrl" />
      </div>
      <AnimatePresence>
        {open && (
          <motion.div className="minil" initial={{ opacity: 0, y: 10, scale: 0.97 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 6, scale: 0.98 }} transition={{ duration: 0.22, ease: EASE }}>
            <div className="mlbar"><Logo size={14} /><span>{typed}<i className="caret" /></span></div>
            <div className={'mlrow' + (typed.length >= 2 ? ' s' : '')}><span className="mlic spot" /><b>Spotify</b><em>{app}</em></div>
            {typed.length < 3 && <div className="mlrow"><span className="mlic" /><b>{settings}</b><em>{app}</em></div>}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

const WinGlyph = () => (
  <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><path fill="currentColor" d="M1 1h6.5v6.5H1zM8.5 1H15v6.5H8.5zM1 8.5h6.5V15H1zM8.5 8.5H15V15H8.5z" /></svg>
);

const ITEM = { a: { opacity: 0, y: 8 }, b: { opacity: 1, y: 0, transition: { duration: 0.35, ease: EASE } } };

function Keycap({ k, on }: { k: string; on?: boolean }) {
  return <span className={'cap' + (on ? ' on' : '')}>{k}</span>;
}

export type MoonAt = { x: number; y: number; s: number };
const MARK = 300;
/** The moon's centre and the radius of its disc, in 32nds of the mark. */
const C = 16, R = 9;
const inOut = (k: number) => (k < 0.5 ? 4 * k * k * k : 1 - (-2 * k + 2) ** 3 / 2);
/** Where the sea begins, as a share of the window's height: under the button on the intro, lower behind the steps. */
const SEA_INTRO = 0.87, SEA_STEPS = 0.91;
/** Anything the pointer can use: a click there is for it, not for the sky or the water. */
const UI = 'button, a, input, textarea, select, label, .drag';
const onUi = (t: EventTarget | null) => !!(t as Element | null)?.closest?.(UI);

/**
 * The scene: stars behind, the FoolMoon mark, and the sea in front of it. The mark is one object
 * through the whole setup: it sleeps without colour in the dark until the scratch of the website's
 * opening hits it (strike.ts); then it is all there and goes to its place over the sea. Later it rests large and faint behind the
 * steps, the line in its bar as long as the steps have come, and drops a little into the water at
 * each step. It watches the pointer, blinks now and then, a click on it makes it blink and drip,
 * and while models are looked for it looks around. A click in the sky sends a falling star, a click on the water splashes it.
 * `at` places it (pixels from the centre of the window, and a scale); its canvas is drawn as large
 * as `big`, the largest scale it takes, so it stays sharp. It only draws while something on it moves.
 */
function Sky({ still, step, at, big, phase, ripple, theme, scanning, level, sleep, wakeName, onGo, onMade, onWake }: { still: boolean; step: Step; at: MoonAt; big: number; phase: number; ripple: number; theme: string; scanning: boolean; level: number; sleep: boolean; wakeName: string; onGo: () => void; onMade: () => void; onWake: () => void }) {
  const stars = useRef<HTMLCanvasElement>(null);
  const sea = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const fx = useRef<HTMLCanvasElement>(null);
  const cv = useRef<HTMLCanvasElement>(null);
  const scene = useRef<Scene | null>(null);
  const kick = useRef(() => {});
  const st = useRef({ t0: 0, from: phase, to: phase, at: -1e9, rip: -1e9, blink: -1e9, look: [0, 0], want: [0, 0], made: false, lens: { x: C, y: C, k: 0, to: 0 }, scan: false, hit: still ? 1 : 0, sleep: false, held: 0 });
  const made = useRef(onMade);
  made.current = onMade;
  const go = useRef(onGo);
  go.current = onGo;
  const woke = useRef(onWake);
  woke.current = onWake;
  /** the first scene: the mark is large in the middle and has not gone to its place yet */
  const [asleep, setAsleep] = useState(!still);
  const tone = (t: Tone) => { if (box.current) box.current.dataset.tone = t; };
  const intro = step === 'intro';

  /** A drop leaves the moon's lower rim, `dx` units from its middle, and falls into the sea. */
  const drip = (r: number, dx = 0) => {
    const b = box.current, sc = scene.current;
    if (!b || !sc) return;
    const q = b.getBoundingClientRect(), u = q.width / 32;
    const x = Math.max(-R * 0.8, Math.min(R * 0.8, dx));
    sc.drop(q.x + (C + x) * u, q.y + (C + Math.sqrt(R * R - x * x) - 0.8) * u, r);
  };

  useEffect(() => {
    const sc = startScene(stars.current!, sea.current!, still);
    scene.current = sc;
    sc.follow(box.current);
    sc.horizon(intro ? SEA_INTRO : SEA_STEPS);
    if (still) { st.current.hit = 1; tone(''); setAsleep(false); made.current(); return () => { sc.stop(); scene.current = null; }; }
    // once, at the start: the website's opening. A key, a click or the wheel ends it at once.
    let left = false;
    const leave = () => { if (left) return; left = true; setAsleep(false); go.current(); };
    const timers = [setTimeout(leave, GO), setTimeout(() => made.current(), GO + 260)];
    const end = strike({ fx: fx.current!, mark: cv.current!, tone }, () => { st.current.hit = performance.now(); kick.current(); }, () => {});
    const skip = (e: Event) => {
      if (left || onUi(e.target) && e.type === 'pointerdown') return;
      e.preventDefault(); e.stopImmediatePropagation();
      timers.forEach(clearTimeout); end(); leave(); made.current();
    };
    const on = ['pointerdown', 'keydown', 'wheel'] as const;
    on.forEach(n => addEventListener(n, skip, { capture: true, passive: false }));
    return () => { on.forEach(n => removeEventListener(n, skip, true)); timers.forEach(clearTimeout); end(); sc.stop(); scene.current = null; };
  }, [still]);
  // a frame later: on the first one the theme (and so the accent colour) is not applied yet
  useEffect(() => { const r = requestAnimationFrame(() => scene.current?.accent()); return () => cancelAnimationFrame(r); }, [theme]);
  useEffect(() => { scene.current?.horizon(intro ? SEA_INTRO : SEA_STEPS); }, [intro]);
  useEffect(() => { scene.current?.path(intro ? 1 : 0.35 + 0.65 * phase); }, [intro, phase]);
  // a voice makes the water under the moon tremble
  useEffect(() => { if (step === 'voice') scene.current?.voice(level); }, [level, step]);

  useEffect(() => {
    const c = cv.current, g = c?.getContext('2d');
    if (!c || !g) return;
    let pics: MarkPics | null = null, gone = false;
    markPics().then(p => { if (gone) return; pics = p; if (!s.t0) s.t0 = performance.now(); draw(performance.now()); });
    const s = st.current;
    const size = Math.round(MARK * Math.max(1, big) * Math.min(2, devicePixelRatio || 1));
    c.width = c.height = size;
    let raf = 0;
    const draw = (now: number) => {
      raf = 0;
      if (!pics) return;
      // before the hit there is only the moon and its bar, whose light flickers like a bad lamp
      const t = still ? Infinity : s.hit ? 760 + now - s.hit : Math.min(700, (now - s.t0) * 1.4);
      const lamp = now - s.t0, bar = s.hit ? undefined : lamp < 400 ? 0 : lamp < 520 ? 0.9 : lamp < 640 ? 0.15 : 1;
      const pk = Math.min(1, (now - s.at) / 900);
      const lit = s.from + (s.to - s.from) * inOut(pk);
      const bk = (now - s.blink) / 170;
      const shut = bk >= 0 && bk < 1 ? 1 - Math.abs(1 - 2 * bk) : 0;
      s.held += ((s.sleep ? 0 : 1) - s.held) * (still ? 1 : 0.22);
      const open = (still ? 1 : s.hit ? inOut(Math.min(1, Math.max(0, (now - s.hit - 60) / 220))) : 0) * s.held;
      const ease = still ? 1 : 0.08;
      // looking for something: the eyes go slowly from side to side, a little up
      if (s.scan) s.want = [Math.sin(now / 520) * 0.85, -0.55];
      s.look = s.look.map((v, n) => v + (s.want[n] - v) * ease);
      const L = s.lens;
      L.k += (L.to - L.k) * (still ? 1 : 0.14);
      const rk = (now - s.rip) / 950;
      g.clearRect(0, 0, size, size);
      paintMark(g, pics, size, { t, open: open * (1 - shut), lx: s.look[0], ly: s.look[1], line: lit, wave: rk >= 0 && rk <= 1 ? rk : -1, near: L.k, bar });
      const moving = (s.hit ? t < 2300 : lamp < 800) || Math.abs((s.sleep ? 0 : 1) - s.held) > 0.01 || pk < 1 || shut > 0 || s.scan || (rk >= 0 && rk <= 1) || Math.abs(L.to - L.k) > 0.01
        || Math.abs(s.want[0] - s.look[0]) + Math.abs(s.want[1] - s.look[1]) > 0.004;
      if (moving && !still) raf = requestAnimationFrame(draw);
    };
    kick.current = () => { if (!raf) raf = requestAnimationFrame(draw); };
    if (still) return () => { gone = true; cancelAnimationFrame(raf); };
    /** where a pointer is in the mark's units, and whether it is on the disc */
    const local = (e: PointerEvent) => {
      const r = c.getBoundingClientRect(), u = r.width / 32;
      const x = (e.clientX - r.x) / u, y = (e.clientY - r.y) / u;
      return { r, x, y, on: Math.hypot(x - C, y - C) < R + 0.5 };
    };
    const move = (e: PointerEvent) => {
      const p = local(e);
      // it looks towards the pointer, a little
      const x = (e.clientX - (p.r.x + p.r.width / 2)) / 420, y = (e.clientY - (p.r.y + p.r.height * 0.36)) / 320;
      if (!s.scan) s.want = [Math.max(-1, Math.min(1, x)), Math.max(-1, Math.min(1, y))];
      s.lens.x = p.x; s.lens.y = p.y; s.lens.to = p.on && !onUi(e.target) ? 1 : 0;
      scene.current?.pointer(e.clientX, e.clientY);
      kick.current();
    };
    const down = (e: PointerEvent) => {
      const sc = scene.current;
      if (s.sleep || !s.hit) return;
      if (e.button !== 0 || !sc || onUi(e.target)) return;
      const p = local(e);
      if (p.on) { s.rip = s.blink = performance.now(); kick.current(); drip(3.4, p.x - C); }
      else if (e.clientY > sc.sea()) sc.splash(e.clientX, e.clientY);
      else sc.shoot(e.clientX, e.clientY);
    };
    const leave = () => { s.lens.to = 0; kick.current(); };
    let timer = 0;
    const blink = () => { timer = window.setTimeout(() => { s.blink = performance.now(); kick.current(); blink(); }, 2600 + Math.random() * 3800); };
    blink();
    addEventListener('pointermove', move);
    addEventListener('pointerdown', down);
    document.addEventListener('pointerleave', leave);
    return () => { gone = true; cancelAnimationFrame(raf); clearTimeout(timer); removeEventListener('pointermove', move); removeEventListener('pointerdown', down); document.removeEventListener('pointerleave', leave); };
  }, [still, big]);

  // the lit part follows the step, sweeping from one phase to the next
  useEffect(() => {
    const s = st.current, now = performance.now();
    const pk = Math.min(1, (now - s.at) / 900);
    s.from = s.from + (s.to - s.from) * inOut(pk);
    s.to = phase;
    s.at = still ? -1e9 : now;
    if (still) s.from = phase;
    kick.current();
  }, [phase]);

  useEffect(() => {
    const s = st.current;
    s.scan = scanning && !still;
    if (!s.scan) s.want = [0, 0];
    kick.current();
  }, [scanning]);

  // the last step: it sleeps again, without its colour. Held for a moment it wakes with a hit, and FoolMoon opens.
  const hold = useRef<{ end: () => void } | null>(null);
  useEffect(() => {
    if (asleep) return;
    const s = st.current;
    if (!s.hit) return;
    s.sleep = sleep; tone(sleep ? 'mono' : ''); kick.current();
  }, [sleep, asleep]);
  const press = (from: 'pointer' | 'key') => {
    if (hold.current || !st.current.sleep) return;
    const b = box.current!, t = setTimeout(() => {
      off(); hold.current = null;
      const wake = () => { st.current.sleep = false; st.current.rip = performance.now(); kick.current(); scene.current?.cheer(); };
      if (still) { tone(''); wake(); woke.current(); return; }
      blow({ fx: fx.current!, mark: cv.current!, tone }, false, wake, () => woke.current());
    }, still ? 350 : 900);
    b.dataset.held = '1';
    const up = () => { clearTimeout(t); off(); hold.current = null; };
    const names = from === 'key' ? ['keyup', 'blur'] : ['pointerup', 'pointercancel', 'blur'];
    const off = () => { delete b.dataset.held; names.forEach(n => removeEventListener(n, up)); };
    names.forEach(n => addEventListener(n, up));
    hold.current = { end: up };
  };
  useEffect(() => () => hold.current?.end(), []);

  // leaving the intro: a blink, a wave through the dots and one large drop into the sea
  useEffect(() => {
    if (!ripple) return;
    const s = st.current;
    s.rip = s.blink = performance.now();
    kick.current();
    drip(5.5, -0.5);
  }, [ripple]);

  // each step lets a drop fall from the moon; the last one lights the water up along its path
  const was = useRef(step);
  useEffect(() => {
    if (was.current === step || still) { was.current = step; return; }
    const back = STEPS.indexOf(step) < STEPS.indexOf(was.current);
    was.current = step;
    if (step === 'intro') return;
    if (step === 'done') { scene.current?.cheer(); st.current.rip = performance.now(); kick.current(); return; }
    const t = setTimeout(() => drip(2.6, (back ? 1 : -1) * (2 + Math.random() * 4)), 420);
    return () => clearTimeout(t);
  }, [step]);

  return (
    <div className="sky" aria-hidden={!sleep}>
      <motion.canvas ref={stars} className="stars" initial={still ? false : { opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 2.4, ease: 'easeOut' }} />
      <canvas ref={fx} className="fx" width={1} height={1} />
      <motion.div ref={box} className="marklayer" data-tone={still ? '' : 'mono'} initial={still ? false : { x: 0, y: 0, scale: at.s * 0.86 }} animate={{ x: at.x, y: at.y, scale: at.s, opacity: intro || sleep ? 1 : 0.2 }}
        transition={asleep ? { duration: HIT / 1000, ease: 'linear' } : { duration: 0.95, ease: [0.65, 0, 0.1, 1] }}>
        <i className="halo" />
        <canvas ref={cv} className="moon" />
        {sleep && <button className="wake" aria-label={wakeName} onPointerDown={e => { if (e.button === 0) press('pointer'); }} onKeyDown={e => { if ((e.key === ' ' || e.key === 'Enter') && !e.repeat) { e.preventDefault(); e.stopPropagation(); press('key'); } }}><svg viewBox="0 0 100 100" aria-hidden="true"><circle cx="50" cy="50" r="47" pathLength={1} /></svg></button>}
      </motion.div>
      <motion.canvas ref={sea} className="sea" initial={still ? false : { opacity: 0 }} animate={{ opacity: asleep ? 0 : 1 }} transition={{ duration: 1.6, ease: 'easeOut' }} />
    </div>
  );
}

type WordState = 'hidden' | 'in' | 'shown' | 'out';
const WORD = 'FoolMoon';

// The intro layout, in pixels from the centre of the window: the moon above, the title under it.
const MOON_Y = -94;
const MOON_S = 0.8;
/** The title's box: its height, the baseline, and the levels the liquid rises between. */
const TB = { h: 96, base: 70, top: 14, bottom: 76 };

/**
 * The title fills with liquid. Its outline comes up first, then the letters fill from the bottom
 * with a wave that settles as it reaches the top; a bright line marks the surface. When the steps
 * begin it drains away, sloshing on the way down.
 */
function Title({ state, onDone }: { state: WordState; onDone: () => void }) {
  const body = useRef<SVGPathElement>(null);
  const surf = useRef<SVGPathElement>(null);
  const ghost = useRef<SVGTextElement>(null);
  const lv = useRef(0);
  const done = useRef(onDone);
  done.current = onDone;
  useEffect(() => {
    const paint = (level: number, amp: number, t: number, outline: number) => {
      const y0 = TB.bottom - level * (TB.bottom - TB.top), w = Math.max(innerWidth, 1200);
      let d = '';
      for (let x = 0; x <= w; x += 12) {
        const y = y0 + amp * (Math.sin(x / 34 + t / 170) + 0.5 * Math.sin(x / 15 - t / 110));
        d += (x ? 'L' : 'M') + x + ' ' + y.toFixed(2);
      }
      surf.current?.setAttribute('d', d);
      body.current?.setAttribute('d', `${d}L${w} ${TB.h}L0 ${TB.h}Z`);
      ghost.current?.setAttribute('opacity', outline.toFixed(3));
    };
    if (state === 'hidden' || state === 'shown') {
      lv.current = state === 'shown' ? 1 : 0;
      paint(lv.current, 0, 0, 0);
      return;
    }
    const filling = state === 'in';
    const from = lv.current, t0 = performance.now();
    const delay = filling ? 380 : 0, dur = filling ? 1250 : 520;
    let raf = 0, told = false;
    const tick = (now: number) => {
      const k = Math.min(1, Math.max(0, (now - t0 - delay) / dur));
      // it pours in fast and settles; it drains with a pull
      const level = from + ((filling ? 1 : 0) - from) * (filling ? 1 - (1 - k) ** 3 : k * k);
      lv.current = level;
      const amp = filling ? 4.6 * (1 - k) ** 1.5 : 3.4 * Math.sin(Math.PI * Math.min(1, k * 1.2));
      const appear = filling ? Math.min(1, (now - t0) / 420) : 1 - k;
      paint(level, amp, now, 0.32 * appear * (1 - level ** 3));
      if (filling && !told && k >= 0.62) { told = true; done.current(); }
      if (k < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [state]);
  return (
    <h1 className={'title' + (state === 'hidden' ? ' off' : '')} aria-label={WORD}>
      <svg aria-hidden="true" width="100%" height={TB.h}>
        <defs>
          <clipPath id="tword"><text className="tw" x="50%" y={TB.base} textAnchor="middle">{WORD}</text></clipPath>
          <linearGradient id="tfill" gradientUnits="userSpaceOnUse" x1="0" y1="22" x2="0" y2="72">
            <stop offset="0" stopColor="#FFFFFF" />
            <stop offset="1" stopColor="#E6D2D3" />
          </linearGradient>
        </defs>
        <text ref={ghost} className="tw ghost" x="50%" y={TB.base} textAnchor="middle" opacity="0">{WORD}</text>
        <g clipPath="url(#tword)">
          <path ref={body} fill="url(#tfill)" />
          <path ref={surf} className="surf" fill="none" />
        </g>
      </svg>
    </h1>
  );
}

/** Words that come up out of their line, one after the other, as the website's headings do. */
function Rise({ text }: { text: string }) {
  return <h2 className="rise" aria-label={text}>{text.split(' ').map((w, n) => <span key={n + w} aria-hidden="true">{n ? ' ' : ''}<span className="w"><i style={{ '--i': n } as React.CSSProperties}>{w}</i></span></span>)}</h2>;
}

function Onboarding() {
  const [L, setL] = useState<'tr' | 'en'>(lang());
  const [langPick, setLangPick] = useState(pref.get('lang', ''));
  const T = TEXT[L];
  const [i, setI] = useState(0);
  const [dir, setDir] = useState(1);
  const [s, setS] = useState<Settings | null>(null);
  /** Saves one choice over the settings as they are now, so a change made in the Settings window meanwhile stays. */
  const change = (part: Partial<Settings>) => S.get().then(cur => { const n = { ...cur, ...part }; setS(n); return S.set(n); }).catch(e => uiLog('first run settings: ' + String(e)));
  const [theme, setTheme] = useState(pref.get('theme', 'blood'));
  const [winkey, setWinkey] = useState(pref.get('winkey', '1') === '1');
  const [prov, setProv] = useState<Provider[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const [model, setModel] = useState<{ kind: string; name: string } | null>(null);
  const again = useRef(false);
  const [dictKey, setDictKey] = useState('RightAlt');
  const [levels, setLevels] = useState<number[]>(() => Array(20).fill(0));
  const [heard, setHeard] = useState('');
  const [autostart, setAutostart] = useState(true);
  // follows the Look setting and Windows' own "less motion" while the tour is open
  const still = useAnim() !== 'full';
  const step: Step = STEPS[i];

  useEffect(() => {
    applyTheme(theme);
    applyLook(getLook());
    S.get().then(v => { setS(v); setDictKey(v.dict_key || 'RightAlt'); setAutostart(v.autostart || !v.onboarded);
      // opened again from Settings: what is chosen already stays chosen
      again.current = v.onboarded;
      if (v.onboarded && v.moon_model) setModel({ kind: v.moon_provider, name: v.moon_model });
    });
    const un = [
      on<number>('dict-level', l => setLevels(v => [...v.slice(1), l])),
      on<{ text: string }>('dict-text', p => setHeard(p.text)),
      on<{ state: string; text: string }>('dict-state', p => { if (p.state === 'done') setHeard(p.text); if (p.state === 'listening') setHeard(''); }),
    ];
    return () => un.forEach(u => u.then(f => f()));
  }, []);

  const scan = (start = false, kind = '') => {
    setScanning(true);
    moon.detect(start, kind).then(p => {
      setProv(p);
      setScanning(false);
      if (!model && !again.current) {
        const running = p.filter(x => x.running && x.models.length);
        for (const want of PREF_MODELS) {
          for (const x of running) {
            const m = x.models.find(n => n.toLowerCase().includes(want) && !/27b|r1/i.test(n));
            if (m) { setModel({ kind: x.kind, name: m }); return; }
          }
        }
        if (running[0]) setModel({ kind: running[0].kind, name: running[0].models[0] });
      }
    }, e => { uiLog('model scan: ' + String(e)); setProv([]); setScanning(false); });
  };
  useEffect(() => { if (step === 'agent' && !prov) scan(); }, [step]);
  // Back from Settings ▸ MoonAgent, where a service with the user's own key was added: it is
  // listed, and chosen when Settings made it MoonAgent's.
  const away = useRef(false);
  useEffect(() => {
    const back = () => {
      if (!away.current) return;
      away.current = false;
      moon.detect(false).then(p => { setProv(p); return S.get(); }).then(cur => {
        setS(cur);
        if (cur.moon_provider.startsWith('custom:') && cur.moon_model) setModel({ kind: cur.moon_provider, name: cur.moon_model });
      }, e => uiLog('model scan: ' + String(e)));
    };
    window.addEventListener('focus', back);
    return () => window.removeEventListener('focus', back);
  }, []);

  // The moon: above the title on the intro, then large and faint in the middle, behind the steps.
  const busy = useRef(false);
  const [moonAt, setMoonAt] = useState<MoonAt>(still ? { x: 0, y: MOON_Y, s: MOON_S } : { x: 0, y: 0, s: 1.3 });
  const [reveal, setReveal] = useState(false);
  const [word, setWord] = useState<WordState>('hidden');
  const [leaving, setLeaving] = useState(false);
  const [ripple, setRipple] = useState(0);
  const center: MoonAt = { x: 0, y: MOON_Y, s: MOON_S };
  /** on the last step it stands beside the words, asleep */
  const beside = (): MoonAt => ({ x: innerWidth * 0.29, y: -innerHeight * 0.03, s: Math.min(1.15, innerWidth * 0.36 / MARK) });
  const behind = (n = i): MoonAt => STEPS[n] === 'done' ? beside() : ({ x: innerWidth * 0.37, y: innerHeight * 0.04, s: Math.min(innerWidth, innerHeight) * 1.05 / MARK });
  const [big, setBig] = useState(() => behind(1).s);
  // once the mark has formed, the title comes up under it
  const onMade = () => setWord(still ? 'shown' : 'in');
  const onWord = () => { if (word === 'in') setReveal(true); };
  useEffect(() => { if (still && word === 'shown') setReveal(true); }, [word]);
  useEffect(() => {
    const fit = () => { setMoonAt(i === 0 ? center : behind()); setBig(behind(1).s); };
    addEventListener('resize', fit);
    return () => removeEventListener('resize', fit);
  }, [i]);

  const go = (d: number) => {
    if (busy.current) return;
    const n = Math.min(STEPS.length - 1, Math.max(0, i + d));
    if (n === i) return;
    setDir(d);
    // leaving the intro: the title blurs away, the moon blinks, a wave runs through its dots and
    // it glides back behind the steps as they come up
    if (d > 0 && i === 0 && !still) {
      busy.current = true;
      setLeaving(true);
      setWord('out');
      setRipple(k => k + 1);
      setTimeout(() => setMoonAt(behind(n)), 240);
      setTimeout(() => { setI(n); setLeaving(false); busy.current = false; }, 560);
      return;
    }
    setI(n);
    if (n === 0) { setWord(still ? 'shown' : 'in'); setMoonAt(center); } else setMoonAt(behind(n));
  };
  const chooseLang = (v: string) => {
    setLangPick(v);
    pref.set('lang', v);
    setL(v === 'tr' || v === 'en' ? v : navigator.language.toLowerCase().startsWith('tr') ? 'tr' : 'en');
  };
  const chooseTheme = (t: string, e: React.MouseEvent) => {
    const r = e.currentTarget.getBoundingClientRect();
    const at = e.clientX || e.clientY ? { x: e.clientX, y: e.clientY } : { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    if (t !== theme) spread(at, () => { flushSync(() => setTheme(t)); applyTheme(t); }, still);
    pref.set('theme', t);
  };
  const chooseWin = (v: boolean) => { setWinkey(v); api.winkey(v); pref.set('winkey', v ? '1' : '0'); };
  const chooseKey = (k: string) => {
    setDictKey(k);
    change({ dict_key: k });
  };
  // Finish pressed twice (a double click, or Enter and then a click) finishes once
  const finishing = useRef(false);
  const finish = async () => {
    if (finishing.current) return;
    finishing.current = true;
    // read again, so what was changed in the Settings window meanwhile is kept
    const cur = await S.get().catch(() => s);
    // a choice that could not be saved must not keep anyone on this page; it can be made again in Settings
    if (cur) await S.set({ ...cur, dict_key: dictKey, moon_provider: model?.kind ?? cur.moon_provider, moon_model: model?.name ?? cur.moon_model, lang: langPick, autostart }).catch(e => uiLog('first run settings: ' + String(e)));
    if (!again.current) pref.set('agent', 'moon');
    await S.finishOnboarding();
  };

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      // a held key, a word being composed, a text area, or a focused control (Enter on "Back"
      // presses Back) keep the key for themselves
      if (e.repeat || e.isComposing || busy.current || t.tagName === 'TEXTAREA') return;
      if (e.key === 'Enter' && t.closest('button,select,a,[role=switch],[role=radio],[role=option],[role=listbox]')) return;
      if (e.key === 'Enter') { e.preventDefault(); if (step === 'done') finish(); else go(1); }
      if (e.key === 'Escape' && i > 0 && t.tagName !== 'INPUT') go(-1);
    };
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  });

  const keyName = (k: string) => ({ RightAlt: T.rightAlt, RightCtrl: T.rightCtrl, CapsLock: 'Caps Lock', Off: T.off } as Record<string, string>)[k] ?? k;

  const pane = (() => {
    switch (step) {
      case 'look': return (
        <>
          <Rise text={T.lookT} /><p className="sub">{T.lookS}</p>
          <div className="seg big">
            {[['', T.langSys], ['tr', 'Türkçe'], ['en', 'English']].map(([v, l]) => <button key={v} aria-pressed={langPick === v} className={langPick === v ? 'on' : ''} onClick={() => chooseLang(v)}>{l}</button>)}
          </div>
          <div className="themes">
            {[['blood', 'Blood Moon', T.blood], ['new', 'New Moon', T.newm]].map(([v, name, d]) => (
              <button key={v} className={'theme ' + v + (theme === v ? ' on' : '')} onClick={e => chooseTheme(v, e)}>
                <span className="tm" aria-hidden="true">
                  <span className="tmbar"><Logo size={14} /><i /></span>
                  <span className="tmrow on"><em /><i /></span>
                  <span className="tmrow"><em /><i /></span>
                  <span className="tmrow"><em /><i /></span>
                </span>
                <b>{name}</b><small>{d}</small>
                {theme === v && <motion.span layoutId="tick" className="tick" transition={SPRING}><Ic n="check" sw={2.6} size={11} /></motion.span>}
              </button>
            ))}
          </div>
        </>
      );
      case 'private': return (
        <>
          <Rise text={T.pvT} /><p className="sub">{T.pvS}</p>
          <PrivacyPick L={L} />
          <p className="note">{T.pvNote}</p>
        </>
      );
      case 'winkey': return (
        <>
          <Rise text={T.winT} /><p className="sub">{T.winS}</p>
          <WinDemo on={winkey} q={T.demoQ} app={T.demoApp} settings={T.demoSettings} />
          <label className="row-t"><span><b>{T.winOn}</b><small>{winkey ? T.hookNote : T.winOff}</small></span><button className={'sw' + (winkey ? ' on' : '')} role="switch" aria-checked={winkey} onClick={e => { e.currentTarget.dataset.moved = '1'; chooseWin(!winkey); }} /></label>
        </>
      );
      case 'agent': return (
        <>
          <Rise text={T.agentT} /><p className="sub">{T.agentS}</p>
          <ModelAdvice L={L} compact current={model?.name ?? ''} vision={s?.vision_model ?? ''} onUse={(id, role, source) => {
            if (role === 'agent') setModel({ kind: source, name: id });
            else change({ vision_model: id });
            scan();
          }} />
          {(scanning || !prov) && <p className="muted"><span className="spin" />{T.scanning}</p>}
          {prov && !scanning && !prov.length && (
            <div className="getters">
              <p className="muted">{T.none}</p>
              <button className="btn ghost" onClick={() => api.open('https://lmstudio.ai')}>LM Studio <Ic n="ext" sw={2} size={12} /></button>
              <button className="btn ghost" onClick={() => api.open('https://ollama.com/download')}>Ollama <Ic n="ext" sw={2} size={12} /></button>
            </div>
          )}
          {prov && !scanning && prov.map(x => (
            <div className="prov" key={x.kind}>
              <header><span className={'dot ' + (x.running ? 'on' : '')} /><b>{x.name}</b><small>{x.kind === 'foolmoon' ? T.ready : x.running ? T.running : T.stopped}</small><span className="sp" />{!x.running && <button className="btn ghost sm" onClick={() => scan(true, x.kind)}>{T.startSrv}</button>}</header>
              {x.models.length ? (
                <div className="models">
                  {x.models.slice(0, 8).map(m => (
                    <button key={m} aria-pressed={model?.name === m && model.kind === x.kind} className={'model' + (model?.name === m && model.kind === x.kind ? ' on' : '')} onClick={() => setModel({ kind: x.kind, name: m })}>
                      <span className="radio" />{m}
                    </button>
                  ))}
                </div>
              ) : <small className="muted">{T.noModels}</small>}
            </div>
          ))}
          {prov && !scanning && (
            <div className="oblinks">
              <button className="link" onClick={() => scan()}><Ic n="refresh" sw={2} size={12} /> {T.rescan}</button>
              <button className="link" title={T.ownKeyTip} onClick={() => { away.current = true; S.open('moon'); }}><Ic n="lock" sw={2} size={12} /> {T.ownKey}</button>
            </div>
          )}
        </>
      );
      case 'voice': return (
        <>
          <Rise text={T.voiceT} /><p className="sub">{T.voiceS}</p>
          <div className="keychoice">
            {DICT_KEYS.map(k => <button key={k} aria-pressed={dictKey === k} className={dictKey === k ? 'on' : ''} onClick={() => chooseKey(k)}>{keyName(k)}</button>)}
          </div>
          {dictKey !== 'Off' && (
            <div className="try">
              <span className="wave">{levels.map((l, n) => <i key={n} style={{ transform: `scaleY(${0.12 + l * 0.88})` }} />)}</span>
              <textarea placeholder={T.tryIt} value={heard} onChange={e => setHeard(e.target.value)} rows={2} spellCheck={false} />
            </div>
          )}
          <OfflineDictation L={L} />
          <p className="note">{T.voiceNote}</p>
        </>
      );
      case 'done': return (
        <div className="finale">
          <Rise text={T.doneT} /><p className="sub">{T.doneS}</p>
          <motion.ul className="cheat" initial="a" animate="b" variants={{ b: { transition: { staggerChildren: 0.07, delayChildren: 0.15 } } }}>
            <motion.li variants={ITEM}><Keycap k={winkey ? '⊞' : 'Alt + Space'} /><span>{T.k1}</span></motion.li>
            <motion.li variants={ITEM}><Keycap k="Tab" /><span>{T.k2}</span></motion.li>
            {dictKey !== 'Off' && <motion.li variants={ITEM}><Keycap k={keyName(dictKey)} /><span>{T.k3}</span></motion.li>}
            {dictKey !== 'Off' && <motion.li variants={ITEM}><Keycap k={'Shift + ' + keyName(dictKey)} /><span>{T.k4}</span></motion.li>}
            <motion.li variants={ITEM}><Keycap k="Ctrl + K" /><span>{T.k5}</span></motion.li>
            {s?.hotkeys.clip && <motion.li variants={ITEM}><Keycap k={s.hotkeys.clip.split('+').join(' + ')} /><span>{T.k6}</span></motion.li>}
          </motion.ul>
          <p className="wakehint"><Ic n="hand" sw={1.8} size={15} />{T.wake}</p>
          <label className="row-t"><span><b>{T.autostart}</b></span><button className={'sw' + (autostart ? ' on' : '')} role="switch" aria-checked={autostart} onClick={e => { e.currentTarget.dataset.moved = '1'; setAutostart(!autostart); }} /></label>
        </div>
      );
      default: return null;
    }
  })();

  const intro = step === 'intro';
  return (
    <MotionConfig reducedMotion={still ? 'always' : 'user'}>
      <div className={'ob ' + step + (still ? ' still' : '')}>
        <Sky still={still} step={step} at={moonAt} big={big} phase={i === 0 ? 1 : i / (STEPS.length - 1)} ripple={ripple} theme={theme}
          scanning={step === 'agent' && (scanning || !prov)} level={levels[levels.length - 1]} sleep={step === 'done'} wakeName={T.wake}
          onGo={() => setMoonAt(c => (i === 0 ? center : c))} onMade={onMade} onWake={finish} />
        <div className="drag" data-tauri-drag-region />
        <button className="close" aria-label={T.close} title={T.close} onClick={() => getCurrentWindow().close()}><Ic n="x" sw={2} size={13} /></button>

        <LayoutGroup>
          <AnimatePresence initial={false}>
            {intro ? (
              <motion.div key="hero" className="hero" exit={{ opacity: 0, transition: { duration: 0.3 } }}>
                <Title state={word} onDone={onWord} />
                <motion.p className="tag" initial={{ opacity: 0, y: 8 }} animate={{ opacity: reveal && !leaving ? 1 : 0, y: reveal ? 0 : 8 }} transition={{ delay: leaving ? 0 : 0.1, duration: 0.7, ease: EASE }}>{T.tagline}</motion.p>
                <motion.div className="ctawrap" initial={{ opacity: 0, y: 10 }} animate={{ opacity: reveal && !leaving ? 1 : 0, y: reveal && !leaving ? 0 : 10 }} transition={{ delay: leaving ? 0 : 0.35, duration: 0.7, ease: EASE }}>
                  <button className="btn cta" onClick={() => go(1)}>{T.begin}<span className="kb">↵</span></button>
                </motion.div>
              </motion.div>
            ) : (
              <motion.div key="stage" className="stage" initial={{ opacity: 1 }} animate={{ opacity: 1 }}>
                <header className="obh" data-tauri-drag-region>
                  <motion.span className="mark sm" initial={{ opacity: 0, scale: 0.6 }} animate={{ opacity: 1, scale: 1 }} transition={{ delay: 0.4, duration: 0.6, ease: EASE }}><Logo size={28} /></motion.span>
                  <motion.b className="brandword" initial={{ opacity: 0, x: -6 }} animate={{ opacity: 1, x: 0 }} transition={{ delay: 0.5, duration: 0.6, ease: EASE }}>FoolMoon</motion.b>
                  <span className="sp" />
                  <AnimatePresence mode="wait" initial={false}>
                    <motion.span key={step} className="stepname" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }} transition={{ duration: 0.25 }}>{T.stepNames[i]}</motion.span>
                  </AnimatePresence>
                  
                </header>
                <AnimatePresence mode="wait" custom={dir} initial={true}>
                  <motion.section
                    key={step}
                    className="pane"
                    custom={dir}
                    variants={{
                      // forward slides in from the right and leaves to the left, back the other way
                      in: (d: number) => ({ opacity: 0, x: 44 * d, filter: 'blur(6px)' }),
                      at: { opacity: 1, x: 0, filter: 'blur(0px)', transition: { duration: 0.6, ease: EASE, staggerChildren: 0.05, delayChildren: 0.08 } },
                      out: (d: number) => ({ opacity: 0, x: -32 * d, filter: 'blur(4px)', transition: { duration: 0.24, ease: [0.5, 0, 0.75, 0] } }),
                    }}
                    initial="in" animate="at" exit="out"
                  >
                    {pane}
                  </motion.section>
                </AnimatePresence>
                <footer className="obf">
                  <motion.button className="btn ghost" initial={{ opacity: 0, x: -10 }} animate={{ opacity: 1, x: 0 }} transition={{ delay: 0.45, duration: 0.5, ease: EASE }} onClick={() => go(-1)}>{T.back}<span className="kb">Esc</span></motion.button>
                  <span className="sp" />
                  {step === 'agent' && !model && <button className="btn ghost" onClick={() => go(1)}>{T.skip}</button>}
                  <motion.button className="btn" initial={{ opacity: 0, x: 10 }} animate={{ opacity: 1, x: 0 }} transition={{ delay: 0.45, duration: 0.5, ease: EASE }} onClick={step === 'done' ? finish : () => go(1)}>
                    <AnimatePresence mode="wait" initial={false}>
                      <motion.span key={step === 'done' ? 'f' : 'n'} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }} transition={{ duration: 0.2 }}>{step === 'done' ? T.finish : T.next}</motion.span>
                    </AnimatePresence>
                    <span className="kb">↵</span>
                  </motion.button>
                </footer>
              </motion.div>
            )}
          </AnimatePresence>
        </LayoutGroup>
        <i className="vignette" />
      </div>
    </MotionConfig>
  );
}

mount(<Onboarding />);
