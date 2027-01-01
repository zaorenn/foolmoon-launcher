import { mount } from '../ui/safe';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import '../ui/native';
import '../ui/tokens.css';
import './pet.css';
import { lang, on, settings } from '../ui/bridge';
import { phaseName } from '../ui/moon';
import { PetFace, type Mood, type Said } from './face';
import { PackPet, usePetPack } from './pack';
import { useAnim } from '../ui/anim';
import { watchLook } from '../ui/look';
import { figureOf } from './body/figure';
import { TRICKS, sound, trickMs, type Trick } from './made';
import { newYear, whatNext } from './life';
import { bondOf, meet } from './bond';
import * as i18n from '../i18n/pet/main';

/*
 * Moon Pet. A small obsidian moon that floats above the taskbar. A thin red rim follows the
 * real moon phase of the day. It wanders, sits, yawns and sleeps on its own, follows
 * the cursor with its eyes, blushes when petted, can be picked up and dropped, and reacts to
 * what FoolMoon is doing: it listens while you dictate, thinks while MoonAgent works, talks
 * while an answer is read out and jumps when a timer rings.
 */

const L = lang();
const T = i18n.T[L];

const clock = () => new Date().toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' });
const pick = <X,>(a: X[]) => a[Math.floor(Math.random() * a.length)];
const rand = (a: number, b: number) => a + Math.random() * (b - a);

type PetPref = { size: 'S' | 'M' | 'L'; wander: boolean; night: boolean };
const PREF0: PetPref = { size: 'M', wander: true, night: true };
const readPref = (): PetPref => { try { return { ...PREF0, ...JSON.parse(localStorage.getItem('fm.pet') || '{}') }; } catch { return PREF0; } };
const SIZES = { S: 78, M: 98, L: 124 };
const W = 220;
/** The window is this high (pet.rs); a 3D figure uses all of it, any other pet the lower 220. */
const H = 340;
const TALL = { S: 165, M: 205, L: 245 };

/**
 * MoonAgent's answer as subtitles above the pet, lit word by word in time with the voice. The
 * notch sends each line as it starts being read (with how long ago it started, since the two
 * windows' clocks differ); the word being said stays in view.
 */
function Sub({ said }: { said: Said & { t0: number } }) {
  const [k, setK] = useState(-1);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!said.words.length) { setK(Infinity); return; }
    // one timer to the next word's start, not a check on every frame while the voice speaks
    let id = 0;
    const tick = () => {
      const t = performance.now() - said.t0;
      let i = -1;
      while (i + 1 < said.words.length && said.words[i + 1].start_ms <= t) i++;
      setK(i);
      if (i < said.words.length - 1) id = window.setTimeout(tick, Math.max(16, said.words[i + 1].start_ms - t));
    };
    tick();
    return () => clearTimeout(id);
  }, [said]);
  useLayoutEffect(() => {
    const b = box.current, w = b?.querySelector<HTMLElement>('.w.now');
    if (b && w) b.scrollTop = Math.max(0, w.offsetTop + w.offsetHeight - b.clientHeight + 2);
  }, [k]);
  const parts: React.ReactNode[] = [];
  let last = 0;
  said.words.forEach((w, i) => {
    if (w.from > last) parts.push(said.text.slice(last, w.from));
    parts.push(<span key={i} className={'w' + (i < k ? ' on' : i === k ? ' now' : '')}>{said.text.slice(w.from, w.to)}</span>);
    last = w.to;
  });
  parts.push(said.text.slice(last));
  return <div className="sub" ref={box}>{said.words.length ? parts : <span className="w on">{said.text}</span>}</div>;
}

/** What the pet asks (src-tauri/src/routine.rs). */
type Offer = { key: string; kind: 'app' | 'song' | 'music' | 'focus' | 'break' | 'dark'; what: string; after: string; sure: boolean };
type Particle = { id: number; kind: 'heart' | 'star' | 'note'; x: number; dx: number };

/** Moods that only breathe: their loops run on a slow clock (see `useCalm`). */
const CALM = new Set<Mood>(['idle', 'sit', 'sleep', 'look', 'yawn']);

/**
 * The calm moods' float and shadow, and the sleeping z-s, moved ten times a second from a timer.
 * As CSS animations they made the compositor draw every frame for as long as the pet sat on the
 * taskbar; at this pace the motion is just as smooth (it moves well under a pixel per step) for a
 * fraction of the work. The two are layers of their own and only their transform is set, so the
 * picture of the moon is not painted again. Livelier moods keep their CSS animations.
 */
/** `still`: nobody has been at the PC for a long while, so it is drawn once and holds its pose. */
function useCalm(stage: React.RefObject<HTMLDivElement | null>, mood: Mood, still: boolean) {
  const anim = useAnim();
  useEffect(() => {
    const el = stage.current;
    if (!el || !CALM.has(mood) || anim !== 'full') return;
    const t0 = performance.now() - 1100;
    // 0 → 1 → 0 over a period, eased at both ends like the old keyframes
    const wave = (t: number, period: number) => 0.5 - 0.5 * Math.cos((t / period) * 2 * Math.PI);
    const hop = el.querySelector<HTMLElement>('.hopper'), ground = el.querySelector<HTMLElement>('.ground');
    const rest = mood === 'sit' || mood === 'sleep' || mood === 'yawn';
    const own = [hop, ground].filter(x => x !== null);
    if (!rest) for (const x of own) x.style.willChange = 'transform';
    let was = '';
    const tick = () => {
      if (document.hidden) return;
      const t = (performance.now() - t0) / 1000;
      if (!rest) {
        const f = wave(t, 4.2), y = `translateY(${(-4 - 5 * f).toFixed(1)}px)`;
        if (y !== was) { was = y; if (hop) hop.style.transform = y; if (ground) ground.style.transform = `scaleX(${(1 - 0.14 * f).toFixed(3)})`; }
      }
      if (mood === 'sleep') el.querySelectorAll<HTMLElement>('.zzz b').forEach((b, i) => {
        // each z rises and fades over 3.2 s, a third of the way behind the one before
        const p = (((t - i * 1.05) % 3.2) + 3.2) % 3.2 / 3.2, e = p * p;
        b.style.opacity = (p < 0.25 ? (p / 0.25) * 0.85 : 0.85 * (1 - (p - 0.25) / 0.75)).toFixed(3);
        b.style.transform = `translate(${(12 * e).toFixed(2)}px,${(8 - 30 * e).toFixed(2)}px)`;
      });
    };
    tick();
    // the next mood moves them in its own way
    const let_go = () => { for (const x of own) { x.style.transform = ''; x.style.willChange = ''; } };
    // sitting still or yawning, there is nothing for the clock to do
    if (still || (rest && mood !== 'sleep')) return let_go;
    const id = window.setInterval(tick, 100);
    return () => { clearInterval(id); let_go(); };
  }, [mood, anim, still]);
}

function Pet() {
  const [mood, setMood] = useState<Mood>('idle');
  const [dir, setDir] = useState(1);
  const [eye, setEye] = useState<[number, number]>([0, 0]);
  const [blink, setBlink] = useState(false);
  const [hover, setHover] = useState(false);
  const [bubble, setBubble] = useState('');
  const [sub, setSub] = useState<(Said & { t0: number }) | null>(null);
  const subT = useRef(0);
  const [menu, setMenu] = useState(false);
  // whether "Hey Moon" is listening, for the menu; read again whenever the menu opens
  const [ears, setEars] = useState(false);
  useEffect(() => { if (menu) settings.get().then(s => setEars(!!s.wake_word), () => {}); }, [menu]);
  // with the keyboard hook off the Win key opens the Start menu, so the tip about it would mislead
  const hookOff = useRef(false);
  useEffect(() => {
    const read = () => settings.get().then(s => { hookOff.current = !!s.hook_off; }, () => {});
    read();
    const un = on('settings-changed', read);
    return () => { un.then(f => f()); };
  }, []);
  const [parts, setParts] = useState<Particle[]>([]);
  const [squash, setSquash] = useState(0);
  // something is playing: the calm moods nod along
  const [music, setMusic] = useState(false);
  useEffect(() => { invoke<{ track: { playing?: boolean } | null }>('media_now').then(s => setMusic(!!s.track?.playing), () => {}); }, []);
  const [pref, setPrefState] = useState<PetPref>(readPref);
  const packPet = usePetPack();
  const temper = packPet?.recipe ? sound(packPet.recipe).temper : 'curious';
  const [trick, setTrick] = useState<Trick | ''>(''), trickT = useRef(0);
  const [offer, setOffer] = useState<Offer | null>(null), offerT = useRef(0);
  const moodRef = useRef(mood); moodRef.current = mood;
  // its own words (src-tauri/src/petmind.rs): today's lines, and a box to write to it
  const [mind, setMind] = useState(false), [write, setWrite] = useState(false), own = useRef<string[]>([]);
  const name = packPet?.name ?? '', days = bondOf().days, me = useMemo(() => ({ name, temper, days }), [name, temper, days]);
  useEffect(() => {
    let t = 0;
    const ask = async () => {
      own.current = await invoke<string[]>('petmind_lines', { pet: me }).catch(() => []) ?? [];
      // a model is not loaded while the PC is starting, and a new day gets new lines
      t = window.setTimeout(ask, 60 * 60_000);
    };
    t = window.setTimeout(ask, 120_000);
    return () => clearTimeout(t);
  }, [me]);
  useEffect(() => { if (menu) invoke<{ on: boolean } | null>('petmind_get').then(m => setMind(!!m?.on), () => {}); }, [menu]);
  useEffect(() => {
    if (!write) return;
    invoke('petmind_write', { on: true }).catch(() => {});
    return () => { invoke('petmind_write', { on: false }).catch(() => {}); };
  }, [write]);
  // woken: for a moment the air around it cracks open, as in a drawn film
  const [jolt, setJolt] = useState(false), slept = useRef(false);
  useEffect(() => {
    const up = slept.current && mood !== 'sleep'; slept.current = mood === 'sleep';
    if (!up) return;
    setJolt(true);
    const t = window.setTimeout(() => setJolt(false), 340);
    return () => { clearTimeout(t); setJolt(false); };
  }, [mood]);
  const stage = useRef<HTMLDivElement>(null);
  // nobody at the PC for ten minutes (pet.rs): no breathing, no blinking until someone is back
  const [still, setStill] = useState(false);
  useEffect(() => { const un = on<boolean>('pet-still', setStill); return () => { un.then(f => f()); }; }, []);
  useCalm(stage, mood, still);
  const busy = useRef<{ agent: number; talk: boolean; listen: boolean; alarm: number; asleep: boolean }>({ agent: 0, talk: false, listen: false, alarm: 0, asleep: false });
  const bubbleT = useRef(0), lastDl = useRef(0);
  const nid = useRef(1);
  const [away, setAway] = useState(false);
  useEffect(() => { const un = on<boolean>('pet-away', setAway); return () => { un.then(f => f()); }; }, []);
  const figure = !!figureOf(packPet?.recipe), size = figure ? TALL[pref.size] : SIZES[pref.size], broad = figure ? size * 0.5 : size;
  const live = useMemo(() => ({ still: still || away, tall: size, foot: 24, width: W, height: H }), [still, away, size]);

  const say = useCallback((text: string, ms = 2600) => { setBubble(text); clearTimeout(bubbleT.current); bubbleT.current = window.setTimeout(() => setBubble(''), ms); }, []);
  const burst = useCallback((kind: Particle['kind'], n = 1) => {
    const add = Array.from({ length: n }, () => ({ id: nid.current++, kind, x: rand(-18, 18), dx: rand(-14, 14) }));
    setParts(o => [...o, ...add]);
    setTimeout(() => setParts(o => o.filter(x => !add.includes(x))), 1600);
  }, []);
  /** A trick, for a pet made in the studio; another one hops. */
  const play = useCallback((k: Trick, ms = trickMs(k)) => {
    clearTimeout(trickT.current); setTrick(''); requestAnimationFrame(() => setTrick(k));
    trickT.current = window.setTimeout(() => setTrick(''), ms);
  }, []);
  const settle = useCallback(() => {
    const b = busy.current;
    setMood(b.alarm ? 'alarm' : b.listen ? 'listen' : b.agent ? 'think' : b.talk ? 'talk' : b.asleep ? 'sleep' : 'idle');
  }, []);
  /** Background moods only replace each other, never a reaction to FoolMoon. */
  const free = () => ['idle', 'sit', 'look', 'yawn', 'walk', 'hop', 'happy'].includes(moodRef.current);

  // Report where the moon is, so clicks elsewhere fall through to the desktop.
  useEffect(() => {
    if (menu || offer || write) { invoke('pet_hit', { x: 0, y: 0, w: W, h: window.innerHeight }).catch(() => {}); return; }
    const top = window.innerHeight - size - 22;
    invoke('pet_hit', { x: (W - broad) / 2 - 4, y: top - (figure ? 0 : 18), w: broad + 8, h: size + (figure ? 16 : 34) }).catch(() => {});
  }, [size, broad, figure, menu, offer, write]);

  // Greeting.
  useEffect(() => {
    const h = new Date().getHours();
    const was = bondOf(), b = meet();
    const word = b.days !== was.days && [7, 30, 100, 365].includes(b.days) ? T.days(b.days) : newYear() ? T.newYear : h >= 5 && h < 11 ? T.morning : pick(T.hello);
    setTimeout(() => { say(word, 3200); play(b.days !== was.days || newYear() ? 'cheer' : 'wave'); }, 900);
  }, [say, play]);
  // Blinking, while someone is there to see it.
  useEffect(() => {
    if (still) return;
    let t = 0;
    const loop = () => { t = window.setTimeout(() => { setBlink(true); setTimeout(() => setBlink(false), 140); loop(); }, rand(2400, 6000)); };
    loop();
    return () => clearTimeout(t);
  }, [still]);

  // Settings from other windows.
  useEffect(() => {
    const un = on<{ k: string; v: string }>('fm-pref', x => { if (x.k === 'pet') setPrefState(readPref()); });
    return () => { un.then(f => f()); };
  }, []);

  // Events from the native side and the rest of FoolMoon.
  useEffect(() => {
    const subs = [
      on<[number, number]>('pet-cursor', ([x, y]) => {
        const d = Math.hypot(x, y) || 1, k = Math.min(1, d / 260);
        setEye([(x / d) * k, (y / d) * k]);
      }),
      on<boolean>('pet-hover', h => {
        setHover(h);
        if (h && free()) { invoke('pet_stop').catch(() => {}); setMood('happy'); }
        if (!h && moodRef.current === 'happy') settle();
      }),
      on<{ moving: boolean; dir: number; falling: boolean }>('pet-step', s => {
        if (s.dir) setDir(s.dir);
        if (s.falling) setMood('drag');
        else if (s.moving && free()) setMood('walk');
      }),
      on('pet-arrived', () => { if (moodRef.current === 'walk') settle(); }),
      // a click anywhere off the pet closes its menu, as it does any menu
      on('pet-click-away', () => { setMenu(false); setWrite(false); }),
      // set straight on the page: it changes many times a second while the pet is carried
      on<number>('pet-swing', v => stage.current?.style.setProperty('--swing', String(v))),
      on<{ playing?: boolean } | null>('media', t => setMusic(!!t?.playing)),
      on<boolean>('pet-land', final => {
        setSquash(final ? 1 : 0.6); setTimeout(() => setSquash(0), 260);
        if (final && moodRef.current === 'drag') { setMood('dizzy'); burst('star', 3); setTimeout(settle, 1500); }
      }),
      on<boolean>('pet-idle', idle => {
        busy.current.asleep = idle;
        if (idle) { if (free()) setMood('sleep'); }
        else if (moodRef.current === 'sleep') { setMood('yawn'); setTimeout(() => { say(T.back); settle(); }, 1400); }
      }),
      on<{ state: string }>('dict-state', d => { busy.current.listen = d.state === 'listening' || d.state === 'transcribing'; settle(); }),
      on<{ update?: { sessionUpdate?: string } }>('acp-update', u => {
        const k = u.update?.sessionUpdate;
        if (k === 'tool_call' || k === 'tool_call_update' || k === 'agent_thought_chunk' || k === 'plan') {
          clearTimeout(busy.current.agent);
          busy.current.agent = window.setTimeout(() => { busy.current.agent = 0; settle(); }, 3500);
          settle();
        }
      }),
      on<Said | null>('pet-say', s => {
        clearTimeout(subT.current);
        // the last line stays a moment after the voice stops
        if (s) setSub({ ...s, t0: performance.now() - s.elapsed });
        else subT.current = window.setTimeout(() => setSub(null), 1600);
      }),
      on('tts-start', () => { busy.current.talk = true; clearTimeout(busy.current.agent); busy.current.agent = 0; settle(); }),
      on('tts-end', () => { busy.current.talk = false; setTimeout(settle, 250); }),
      on<Offer>('pet-offer', o => {
        busy.current.asleep = false;
        if (o.sure) { say(T.asEver, 3000); invoke('routine_do', { key: o.key, said: 'yes' }).catch(() => {}); return; }
        clearTimeout(offerT.current); setMenu(false); setBubble(''); setOffer(o); settle(); play('wave');
        // not answered is no answer: it goes away by itself and nothing is learned from it
        offerT.current = window.setTimeout(() => setOffer(null), 25000);
      }),
      on('pet-act', () => { setMood('hop'); play('flip', 1200); burst('star', 3); setTimeout(settle, 1300); }),
      on<{ finished?: { at: number; name: string } | null }>('downloads', d => {
        const f = d.finished;
        if (!f || f.at === lastDl.current) return;
        const first = !lastDl.current && Date.now() - f.at > 20000;
        lastDl.current = f.at;
        if (!first && free()) { say(T.downloaded(f.name.length > 34 ? f.name.slice(0, 32) + '…' : f.name), 4200); play('cheer'); burst('star', 3); }
      }),
      on<{ app: string; from: string; text: string }>('message', m => {
        if (!free() && moodRef.current !== 'sleep') return;
        busy.current.asleep = false;
        setMood('hop'); burst('star', 1);
        const cs = [...m.text], t = cs.length > 46 ? cs.slice(0, 44).join('').trimEnd() + '…' : m.text;
        say(`${m.from || m.app}: ${t}`, 5200);
        setTimeout(settle, 700);
      }),
      on<{ label?: string }>('timer-done', t => {
        clearTimeout(busy.current.alarm);
        busy.current.alarm = window.setTimeout(() => { busy.current.alarm = 0; settle(); }, 5000);
        say((t?.label || clock()), 5000);
        settle();
      }),
    ];
    return () => subs.forEach(s => s.then(f => f()));
  }, [settle, burst, say, play]);

  // Its own little life: wander, sit, hop, look around, yawn, nap at night.
  useEffect(() => {
    let t = 0;
    const next = () => {
      t = window.setTimeout(async () => {
        if (document.hidden || menu || offer || write || hover || !free() || moodRef.current === 'walk') return next();
        const h = new Date().getHours();
        const night = pref.night && (h >= 0 && h < 6);
        const { doing, trick: k } = whatNext(temper, { walk: pref.wander, music });
        if ((night && Math.random() < 0.6) || doing === 'nap') { busy.current.asleep = true; setMood('sleep'); return next(); }
        if (doing === 'walk') {
          const here = await invoke<number>('pet_spot').catch(() => 0.5);
          const to = Math.min(0.98, Math.max(0.02, here + rand(-0.3, 0.3)));
          invoke('pet_walk', { x: to, speed: rand(42, 70) }).catch(() => {});
          if (Math.random() < 0.15) say(T.lines[4](phaseName(L), clock()));
        } else if (doing === 'hop' || (doing === 'trick' && !packPet?.recipe)) { setMood('hop'); setTimeout(settle, 700); }
        else if (doing === 'trick') play(k!);
        else if (doing === 'chat' && newYear() && Math.random() < 0.5) { say(T.newYear, 4200); play('cheer'); }
        else if (doing === 'chat') say(pick(own.current.length ? own.current : T.tempers[temper]), own.current.length ? 4200 : 2600);
        else if (doing === 'look') { setMood('look'); setTimeout(settle, 2200); }
        else if (doing === 'sit') { setMood('sit'); setTimeout(settle, rand(4000, 9000)); }
        else { setMood('yawn'); setTimeout(settle, 1500); }
        next();
      }, rand(5000, 12000));
    };
    next();
    return () => clearTimeout(t);
  }, [pref, menu, offer, write, hover, settle, say, play, temper, music, packPet]);

  // Pointer: click to play, drag to carry, double-click for the launcher, right-click for a menu.
  const down = useRef<{ x: number; y: number; t: number } | null>(null);
  const lastClick = useRef(0);
  const onDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    setMenu(false);
    down.current = { x: e.screenX, y: e.screenY, t: performance.now() };
  };
  const onMove = (e: React.PointerEvent) => {
    const d = down.current;
    if (d && Math.hypot(e.screenX - d.x, e.screenY - d.y) > 5) {
      down.current = null;
      invoke('pet_stop').catch(() => {});
      setMood('drag');
      getCurrentWindow().startDragging().catch(() => {});
    }
  };
  const onUp = () => {
    if (!down.current) return;
    down.current = null;
    const now = performance.now();
    if (now - lastClick.current < 320) { invoke('pet_action', { action: 'launcher' }).catch(() => {}); lastClick.current = 0; return; }
    lastClick.current = now;
    if (busy.current.alarm) { clearTimeout(busy.current.alarm); busy.current.alarm = 0; setBubble(''); settle(); return; }
    if (moodRef.current === 'sleep') { busy.current.asleep = false; setMood('yawn'); setTimeout(settle, 1400); return; }
    setMood('hop'); burst('heart', 2);
    { const b = meet(true); if (b.pats % 5 === 0) play(b.pats % 10 ? 'love' : 'spin'); }
    if (Math.random() < 0.7) say(pick(T.lines.filter((_, i) => !(hookOff.current && i === 2)))(phaseName(L), clock()));
    setTimeout(settle, 700);
  };

  const answer = (said: string) => {
    const o = offer; clearTimeout(offerT.current); setOffer(null);
    if (!o) return;
    if (said === 'yes' || said === 'always') { say(T.watch, 3000); invoke('routine_do', { key: o.key, said }).catch(e => { say(String(e).slice(0, 60), 4000); setMood('dizzy'); setTimeout(settle, 1500); }); }
    else { invoke('routine_do', { key: o.key, said }).catch(() => {}); say(said === 'never' ? T.neverOk : T.noOk); }
  };
  const tell = async (text: string) => {
    setWrite(false);
    if (!text.trim()) return;
    busy.current.asleep = false; busy.current.agent = -1; settle(); setBubble('');
    try { const r = await invoke<string>('petmind_talk', { pet: me, text }); say(r, 3500 + r.length * 65); play('wave'); } catch (e) { say(String(e).slice(0, 160), 7000); }
    busy.current.agent = 0; settle();
  };
  // anywhere in the window: above the pet there is room that belongs to nothing
  useEffect(() => {
    if (!menu) return;
    const off = (e: PointerEvent) => { if (!(e.target as HTMLElement).closest?.('.menu')) setMenu(false); };
    window.addEventListener('pointerdown', off);
    return () => window.removeEventListener('pointerdown', off);
  }, [menu]);
  const setPref = (n: Partial<PetPref>) => {
    const v = { ...pref, ...n };
    setPrefState(v);
    localStorage.setItem('fm.pet', JSON.stringify(v));
  };

  return (
    <div ref={stage} className={'stage m-' + mood + (pref.size === 'S' ? ' small' : '') + (packPet ? ' pack' : '') + (figure ? ' tall' : '') + (music && CALM.has(mood) && mood !== 'sleep' ? ' groove' : '')} style={{ ['--lean' as string]: dir }} onContextMenu={e => { e.preventDefault(); setMenu(m => !m); }}>
      {offer ? <div className="offer" role="dialog" aria-label={T.ask}><p>{T.offers[offer.kind](offer.what, offer.after.startsWith('hour:') ? '' : offer.after)}</p><div><button className="yes" onClick={() => answer('yes')}>{T.yes}</button><button onClick={() => answer('no')}>{T.no}</button>{offer.key.includes('|') && <button onClick={() => answer('always')}>{T.always}</button>}<button onClick={() => answer('never')}>{T.never}</button></div></div> : sub ? <Sub key={sub.t0} said={sub} /> : bubble && <div className="bubble" key={bubble}>{bubble}</div>}
      {write && <form className="bubble petsay" onSubmit={e => { e.preventDefault(); tell(new FormData(e.currentTarget).get('t') as string); }}>
        <input name="t" autoFocus maxLength={400} autoComplete="off" placeholder={T.talkTo(name)} aria-label={T.talkTo(name)} onKeyDown={e => { if (e.key === 'Escape') setWrite(false); }} />
      </form>}
      <div className="petwrap" style={{ width: broad, height: size }} onPointerDown={onDown} onPointerMove={onMove} onPointerUp={onUp}>
        <div className="ground" />
        <div className={'hopper'}>
          {packPet
            ? <PackPet pet={packPet} live={live} mood={hover && free() && !trick ? 'happy' : mood} trick={trick} eye={eye} blink={blink} dir={dir} className={'moon' + (squash ? ' squash' : '')} style={{ ['--sq' as string]: squash }} />
            : <PetFace mood={mood} eye={eye} blink={blink} dir={dir} happy={hover && free()} className={'moon' + (squash ? ' squash' : '')} style={{ ['--sq' as string]: squash }} />}
          {jolt && <div className="jolt" />}
          {mood === 'think' && <div className="orbit"><i /><i /><i /></div>}
          {mood === 'listen' && <div className="rings"><i /><i /></div>}
          {mood === 'sleep' && <div className="zzz"><b>z</b><b>z</b><b>Z</b></div>}
          {mood === 'talk' && <div className="waves"><i /><i /></div>}
          {mood === 'alarm' && <div className="alarm"><i /><i /></div>}
          {parts.map(x => <span key={x.id} className={'part ' + x.kind} style={{ left: `calc(50% + ${x.x}px)`, ['--dx' as string]: x.dx + 'px' }}>{x.kind === 'heart' ? '♥' : '✦'}</span>)}
        </div>
      </div>
      {menu && <div className="menu">
        <button onClick={() => { setMenu(false); invoke('pet_action', { action: 'launcher' }).catch(() => {}); }}>{T.launcher}</button>
        <button onClick={() => { setMenu(false); if (mood === 'sleep') { busy.current.asleep = false; settle(); } else { busy.current.asleep = true; setMood('sleep'); } }}>{mood === 'sleep' ? T.wake : T.sleep}</button>
        {mind && <button onClick={() => { setMenu(false); setWrite(true); }}>{T.talk}</button>}
        {packPet?.recipe != null && <button onClick={() => { setMenu(false); play(pick([...TRICKS])); }}>{T.trick}</button>}
        <button onClick={() => { setMenu(false); play('work', 4000); say(T.focusOn); invoke('timer_start', { duration: '25m', label: T.focusLabel }).catch(() => {}); }}>{T.focus}</button>
        <button onClick={() => { setPref({ wander: !pref.wander }); setMenu(false); }}>{pref.wander ? T.walkOff : T.walkOn}</button>
        <button onClick={() => { setMenu(false); invoke<boolean>('wake_toggle').then(setEars, () => {}); }}>{ears ? T.earsOff : T.earsOn}</button>
        <button onClick={() => { setMenu(false); settings.open(); }}>{T.settings}</button>
        <button onClick={() => { setMenu(false); invoke('pet_home', { home: 'notch' }).catch(() => {}); }}>{T.dock}</button>
        <button onClick={() => { setMenu(false); invoke('pet_show', { on: false }).catch(() => {}); }}>{T.hide}</button>
      </div>}
    </div>
  );
}

watchLook();
mount(<Pet />);
