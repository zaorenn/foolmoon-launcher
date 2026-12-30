// The first run. One picture lies behind the whole window (forge.ts): a grainy ball that becomes the FoolMoon mark while the look, the
// key, the taskbar and the notch are made in front of it. It starts black and red and turns into whatever is chosen.
import { mount } from '../ui/safe';
import { Suspense, lazy, useEffect, useRef, useState } from 'react';
import { AnimatePresence, MotionConfig, motion } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import '../ui/native';
import '../ui/tokens.css';
import '../settings/settings.css';
import './onboarding.css';
import { api, lang, moon, on, settings as S, uiLog, type Provider, type Settings } from '../ui/bridge';
import { ACCENTS, applyLook, applyTheme, choice, getLook, isGlass, onWorn, oneKind, pref, readTheme, setLook, watchLuna, wearable, worn, type Look } from '../ui/look';
import { MATERIALS, resolve, type MaterialId } from '../ui/material';
import { useLuna } from '../ui/luna';
import { Ic } from '../ui/icons';
import { Logo } from '../ui/logo';
import { useAnim } from '../ui/anim';
import { PRESETS, type Preset } from '../settings/studio';
import { PrivacyPick, type Veil } from '../settings/privacy';
import { ModelAdvice } from '../settings/models';
import { OfflineDictation } from '../settings/dictation';
import { TEXT, type Part } from '../i18n/onboarding/main';
import { TEXT as STUDIO_T, wordOf } from '../i18n/settings/studio';
import { T as PET_T } from '../i18n/pet/studio';
import { TEXT as LUNA_T } from '../i18n/settings/luna';
import { T as PRIVACY_T } from '../i18n/settings/privacy';
import { ballPic, paintOf, startForge, type Forge } from './forge';
import { OPENING, STEPS, WIDE, filmTo, leaving as goodbye, opening, sceneOf, type Step } from './film';
import { Rise, Switch, TopNotch, type L2 } from './parts';

const PetStudio = lazy(() => import('../pet/studio').then(m => ({ default: m.PetStudio })));

const load = () => import('./steps');
const WinStep = lazy(() => load().then(m => ({ default: m.WinStep })));
const BarStep = lazy(() => load().then(m => ({ default: m.BarStep })));
const NotchStep = lazy(() => load().then(m => ({ default: m.NotchStep })));
const Tricks = lazy(() => load().then(m => ({ default: m.Tricks })));

const DICT_KEYS = ['RightAlt', 'RightCtrl', 'CapsLock', 'F13', 'Off'];
const PREF_MODELS = ['qwen3.5-9b', 'qwen3.5', 'qwen3-8b', 'qwen3', 'qwen2.5', 'llama3.1', 'llama3.2', 'gemma', 'mistral'];
/** A small ball of each look, drawn once. */
const pics = new Map<string, string>();
const ball = (key: string, make: () => ReturnType<typeof resolve>) => { let p = pics.get(key); if (p === undefined) { p = ballPic(paintOf(make())); pics.set(key, p); } return p; };

function Setup() {
  const [L, setL] = useState<L2>(lang());
  const [langPick, setLangPick] = useState(pref.get('lang', ''));
  const T = TEXT[L], ST = STUDIO_T[L], LT = LUNA_T[L];
  const [i, setI] = useState(() => { const n = STEPS.indexOf(sessionStorage.getItem('ob.step') as Step); sessionStorage.removeItem('ob.step'); return Math.max(0, n); });
  const [dir, setDir] = useState(1);
  const step: Step = STEPS[i], [petName, setPetName] = useState('');
  const [s, setS] = useState<Settings | null>(null);
  /** Saves one choice over the settings as they are now, so a change made in the Settings window meanwhile stays. */
  const change = (part: Partial<Settings>) => S.get().then(cur => { const n = { ...cur, ...part }; setS(n); return S.set(n); }).catch(e => uiLog('first run settings: ' + String(e)));
  const [theme, setTheme] = useState(pref.get('theme', 'blood'));
  const [look, setLk] = useState<Look>(getLook);
  const [winkey, setWinkey] = useState(pref.get('winkey', '1') === '1');
  const [winTried, setWinTried] = useState({ tap: false, hold: false });
  const [prov, setProv] = useState<Provider[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const [model, setModel] = useState<{ kind: string; name: string } | null>(null);
  /** Somebody who knows FoolMoon already: nothing of theirs changes but what they change here. */
  const again = useRef(false);
  const [knows, setKnows] = useState(false);
  const picked = useRef(new Set<string>());
  const [dictKey, setDictKey] = useState('RightAlt');
  const [levels, setLevels] = useState<number[]>(() => Array(24).fill(0));
  const [heard, setHeard] = useState('');
  const [autostart, setAutostart] = useState(true);
  const [veil, setVeil] = useState<Veil>('');
  const [star, setStar] = useState(0);
  const [code, setCode] = useState<string | null>(null), [codeErr, setCodeErr] = useState('');
  const luna = useLuna(), pals = useLuna('companion');
  // follows the Look setting and Windows' own "less motion" while the setup is open
  const still = useAnim() !== 'full', stillNow = useRef(still);
  stillNow.current = still;

  /* ---- what the small notch at the top says ---- */
  const [says, setSays] = useState<{ words: string; icon?: string } | null>(null);
  const hush = useRef(0);
  const say = (words: string, icon?: string) => { setSays({ words, icon }); clearTimeout(hush.current); hush.current = window.setTimeout(() => setSays(null), 2600); };

  /* ---- the picture ---- */
  const canvas = useRef<HTMLCanvasElement>(null), forge = useRef<Forge | null>(null), pressed = useRef({ x: 0, y: 0, at: -1e9 });
  const [flat, setFlat] = useState(false);
  const began = useRef(false);
  /** The first film runs, and the words wait for it. */
  const [dawn, setDawn] = useState(() => i === 0 && !still);
  const here = () => ({ veil, star, w: innerWidth, h: innerHeight });
  useEffect(() => {
    applyTheme(theme); applyLook(getLook()); watchLuna();
    const f = startForge(canvas.current!, paintOf(worn()), () => stillNow.current, () => setFlat(true));
    forge.current = f;
    if (dawn) f.film(opening(here()), sceneOf('hello', here())); else f.pose(sceneOf(STEPS[i], here()));
    const press = (e: PointerEvent) => { pressed.current = { x: e.clientX, y: e.clientY, at: performance.now() }; };
    const move = (e: PointerEvent) => { f.look((e.clientX / innerWidth - 0.72) * 2, (0.48 - e.clientY / innerHeight) * 2); };
    // (a ball changes the theme and the look one after the other: only what comes out of both is painted)
    let due = 0;
    const dressed = onWorn(() => { cancelAnimationFrame(due); due = requestAnimationFrame(() => { const p = pressed.current, near = performance.now() - p.at < 900; f.paint(paintOf(worn()), near ? { x: p.x, y: p.y } : { x: innerWidth, y: innerHeight }); }); });
    const seen = on<{ k: string; v: string }>('fm-pref', p => { if (p.k === 'theme') { applyTheme(p.v); setTheme(p.v); } if (p.k === 'look') { applyLook(getLook()); setLk(getLook()); } });
    addEventListener('pointerdown', press, true); addEventListener('pointermove', move);
    return () => { f.stop(); dressed(); seen.then(u => u()); removeEventListener('pointerdown', press, true); removeEventListener('pointermove', move); };
  }, []);
  const eyes = useRef(false);
  eyes.current = i >= STEPS.indexOf('agent');
  const were = useRef<Step>(step);
  useEffect(() => {
    // another step is a film; anything else about this one (a level, the window's size) just goes to its place
    if (were.current !== step) { const was = were.current; were.current = step; forge.current?.film(filmTo(step, was, here()), sceneOf(step, here())); return; }
    const set = () => forge.current?.pose(sceneOf(step, here()));
    if (began.current) set(); else began.current = true;
    addEventListener('resize', set);
    return () => removeEventListener('resize', set);
  }, [i, veil, star]);
  useEffect(() => { forge.current?.calm(); }, [still]);
  // the workshop's window looks out on the picture: the picture is told where it is
  useEffect(() => {
    if (!WIDE.includes(step)) return;
    let was = '', raf = 0;
    const look = () => { const r = document.querySelector('.ob :is(.ws-stage,.nl-desk,.sl-desk,.desk)')?.getBoundingClientRect(), k = r ? [r.x, r.y, r.width, r.height].map(Math.round).join() : ''; if (r && k !== was) { was = k; forge.current?.view({ x: r.x, y: r.y, w: r.width, h: r.height }); } };
    const soon = () => { cancelAnimationFrame(raf); raf = requestAnimationFrame(look); };
    const mo = new MutationObserver(soon), el = document.querySelector('.ob');
    if (el) mo.observe(el, { childList: true, subtree: true });
    addEventListener('scroll', soon, true); addEventListener('resize', soon);
    // (it comes up into its place first: it is followed until it is there)
    soon(); const late = setInterval(look, 60), enough = setTimeout(() => clearInterval(late), 1900);
    return () => { mo.disconnect(); clearInterval(late); clearTimeout(enough); cancelAnimationFrame(raf); removeEventListener('scroll', soon, true); removeEventListener('resize', soon); };
  }, [step]);
  // the first film: a press of anything goes straight to its end
  useEffect(() => {
    if (!dawn) return;
    const done = () => { setDawn(false); forge.current?.hurry(); };
    const id = setTimeout(() => setDawn(false), OPENING * 1000);
    addEventListener('pointerdown', done, true); addEventListener('keydown', done, true);
    return () => { clearTimeout(id); removeEventListener('pointerdown', done, true); removeEventListener('keydown', done, true); };
  }, [dawn]);
  useEffect(() => { if (!eyes.current || still || WIDE.includes(step)) return; const id = setInterval(() => { if (!document.hidden) forge.current?.blink(); }, 5200); return () => clearInterval(id); }, [step, still]);

  /* ---- what is known, and what comes in ---- */
  useEffect(() => {
    S.get().then(v => { setS(v); setDictKey(v.dict_key || 'RightAlt'); setAutostart(v.autostart || !v.onboarded);
      // opened again from Settings: what is chosen already stays chosen
      again.current = v.onboarded; setKnows(v.onboarded);
      if (v.onboarded) setAutostart(v.autostart);
      // somebody new begins in the look whose ball is marked, its black notch included
      else if (!localStorage.getItem('fm.look')) upd(PRESETS[0].look);
      if (v.onboarded && v.moon_model) setModel({ kind: v.moon_provider, name: v.moon_model });
    });
    const un = [
      on<number>('dict-level', l => { setLevels(v => [...v.slice(1), l]); forge.current?.pose({ wave: Math.min(1, l * 1.6) }); }),
      on<{ text: string }>('dict-text', p => setHeard(p.text)),
      on<{ state: string; text: string }>('dict-state', p => { if (p.state === 'done') { setHeard(p.text); forge.current?.pose({ wave: 0 }); if (p.text) said.current(); } if (p.state === 'listening') setHeard(''); }),
    ];
    return () => un.forEach(u => u.then(f => f()));
  }, []);
  const said = useRef(() => {});
  said.current = () => say(T.saidVoice, 'mic');
  // the level is read when its step is left, and now for the sentence of somebody who comes again
  useEffect(() => { invoke<Veil | null>('veil_get').then(v => setVeil(v ?? ''), () => {}); }, [step]);

  const scan = (start = false, kind = '') => {
    setScanning(true);
    moon.detect(start, kind).then(p => {
      setProv(p); setScanning(false);
      if (model || again.current) return;
      const runs = p.filter(x => x.running && x.models.length);
      for (const want of PREF_MODELS) for (const x of runs) {
        const m = x.models.find(n => n.toLowerCase().includes(want) && !/27b|r1/i.test(n));
        if (m) { setModel({ kind: x.kind, name: m }); return; }
      }
      if (runs[0]) setModel({ kind: runs[0].kind, name: runs[0].models[0] });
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

  /* ---- choices ---- */
  function upd(p: Partial<Look>) { const n = oneKind({ ...getLook(), ...p }); setLk(n); setLook(n); }
  const shut = (m?: MaterialId) => m === 'grain' && !luna;
  const wear = (p: Preset) => {
    if (shut(p.look.material)) { setCode(c => c ?? ''); return; }
    applyTheme(p.base); pref.set('theme', p.base); setTheme(p.base); upd(p.look); say(T.saidLook(p.name), 'palette');
  };
  const made = (m: MaterialId) => { if (shut(m)) { setCode(c => c ?? ''); return; } upd({ material: m, finish: {}, stone: '' }); say(T.saidLook(ST[wordOf(m)]), 'palette'); };
  const wearing = PRESETS.find(p => theme === p.base && look.material === p.look.material && (look.accent || '') === (p.look.accent || '') && (look.stone || '') === (p.look.stone || ''));
  const chooseLang = (v: string) => {
    const was = lang();
    setLangPick(v); pref.set('lang', v); change({ lang: v });
    const n = v === 'tr' || v === 'en' ? v : navigator.language.toLowerCase().startsWith('tr') ? 'tr' : 'en';
    // the workshops read their words once: a language picked after they were there starts the page again, on this step
    if (n !== was && loaded.current) { sessionStorage.setItem('ob.step', step); location.reload(); return; }
    setL(n);
  };
  const loaded = useRef(false);
  const chooseWin = (v: boolean) => { setWinkey(v); api.winkey(v); pref.set('winkey', v ? '1' : '0'); };
  const useCode = async (e: React.FormEvent) => { e.preventDefault(); setCodeErr(''); try { await invoke('luna_use', { code }); setCode(null); say(LT.opened, 'moon'); } catch (x) { setCodeErr(String(x)); } };

  const go = (n: number) => {
    const to = Math.min(STEPS.length - 1, Math.max(0, n));
    if (to === i || leaving) return;
    if (to > 0) { loaded.current = true; load().catch(() => {}); }
    setDir(to > i ? 1 : -1); setI(to); setCode(null);
  };
  // Finish pressed twice (a double click, or Enter and then a click) finishes once
  const finishing = useRef(false);
  const [leaving, setLeaving] = useState(false);
  const finish = async () => {
    if (finishing.current) return;
    finishing.current = true;
    // read again, so what was changed in the Settings window meanwhile is kept
    const cur = await S.get().catch(() => s);
    // a choice that could not be saved must not keep anyone on this page; it can be made again in Settings
    const mine = (k: string) => !again.current || picked.current.has(k);
    if (cur) await S.set({ ...cur, ...(mine('key') ? { dict_key: dictKey } : {}), ...(mine('model') && model ? { moon_provider: model.kind, moon_model: model.name } : {}), ...(again.current ? {} : { lang: langPick }), ...(mine('start') ? { autostart } : {}) }).catch(e => uiLog('first run settings: ' + String(e)));
    if (!again.current) pref.set('agent', 'moon');
    // the mark goes up into the notch, where it lives from now on
    if (!still) { setLeaving(true); forge.current?.film(goodbye(), { x: 0.5, y: 0.985, s: 7, flood: 0, silk: 0, rays: 0, floor: 0, stars: 0 }); await new Promise(r => setTimeout(r, 760)); }
    await S.finishOnboarding();
  };

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      // a held key, a word being composed, a field, or a focused control (Enter on "Back" presses Back) keep the key for themselves
      if (e.repeat || e.isComposing || t.closest('textarea,input')) return;
      if (e.key === 'Enter' && t.closest('button,select,a,[role=switch],[role=radio],[role=option],[role=listbox]')) return;
      if (e.key === 'Enter') { e.preventDefault(); if (step === 'done') finish(); else go(i + 1); }
      if (e.key === 'Escape' && i > 0) go(i - 1);
    };
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  });

  const keyName = (k: string) => ({ RightAlt: T.rightAlt, RightCtrl: T.rightCtrl, CapsLock: 'Caps Lock', Off: T.off } as Record<string, string>)[k] ?? k;
  const level = PRIVACY_T[L][({ '': 'full', half: 'half', crescent: 'crescent', new: 'new' } as const)[veil] ?? 'full'];
  const common = { T, L, say };

  const pane = (() => {
    switch (step) {
      case 'hello': return (
        <>
          <Rise text={knows ? T.newT : T.helloT} /><p className="sub">{knows ? T.newS : T.helloS}</p>
          <div className="seg" role="group" aria-label={T.langName}>
            {[['', T.langSys], ['tr', 'Türkçe'], ['en', 'English']].map(([v, l]) => <button key={v} type="button" aria-pressed={langPick === v} className={langPick === v ? 'on' : ''} onClick={() => chooseLang(v)}>{l}</button>)}
          </div>
        </>
      );
      case 'look': return (
        <>
          <Rise text={T.lookT} /><p className="sub">{T.lookS}</p>
          <div className="balls" role="group" aria-label={T.balls}>
            {PRESETS.map(p => (
              <button key={p.id} type="button" aria-pressed={wearing?.id === p.id} className={wearing?.id === p.id ? 'on' : ''} title={shut(p.look.material) ? LT.locked : undefined} onClick={() => wear(p)}>
                <img src={ball(p.id, () => resolve(choice({ ...look, ...p.look } as Look, readTheme(p.base))))} alt="" draggable={false} /><span>{p.name}{shut(p.look.material) && <i className="lunamark"><Ic n="moon" sw={2.4} size={9} /></i>}</span>
              </button>
            ))}
          </div>
          {code !== null && (
            <form className="code" onSubmit={useCode}><p>{T.lunaNeeds}</p><span><input value={code} placeholder={LT.ph} aria-label={LT.code} spellCheck={false} autoComplete="off" onChange={e => { setCode(e.target.value); setCodeErr(''); }} /><button type="submit" className="btn ghost" disabled={!code.trim()}>{LT.use}</button></span>{codeErr && <p className="err" role="alert">{codeErr}</p>}</form>
          )}
          <div className="made"><h3>{T.madeOf}</h3><div className="mats" role="group" aria-label={T.madeOf}>
            {MATERIALS.map(m => <button key={m} type="button" aria-pressed={wearable(look).material === m} className={wearable(look).material === m ? 'on' : ''} title={shut(m) ? LT.locked : undefined} onClick={() => made(m)}>{ST[wordOf(m)]}{shut(m) && <i className="lunamark"><Ic n="moon" sw={2.4} size={9} /></i>}</button>)}
          </div></div>
          <div className="made"><h3>{T.colour}</h3><div className="dots" role="group" aria-label={T.colour}>
            {ACCENTS.map(c => <button key={c} type="button" title={c} aria-label={c} aria-pressed={worn().tokens.accent.toLowerCase() === c.toLowerCase()} className={'swc' + (worn().tokens.accent.toLowerCase() === c.toLowerCase() ? ' on' : '')} style={{ background: c }} onClick={() => upd({ accent: c })} />)}
            <label className="swc pick" title={T.custom}><input type="color" aria-label={T.custom} value={worn().tokens.accent} onChange={e => upd({ accent: e.target.value })} /></label>
          </div></div>
        </>
      );
      case 'win': return <WinStep {...common} on={winkey} set={chooseWin} press={d => { forge.current?.pose({ press: d ? 1 : 0 }); if (!d) forge.current?.pulse(0.765, 0.5, 0.42); }} tried={winTried} done={k => setWinTried(t => ({ ...t, [k]: true }))} />;
      case 'bar': return <BarStep {...common} look={look} fresh={!knows} />;
      case 'notch': return <NotchStep {...common} look={look} upd={upd} />;
      case 'pet': return <><Rise text={T.petT} /><p className="sub">{petName ? T.petIs(petName) : T.petS}</p>{!pals && <p className="sub">{PET_T[L].luna}</p>}<PetStudio small done={setPetName} /></>;
      case 'tricks': return <Tricks {...common} look={look} grew={setStar} />;
      case 'private': return (
        <div className="pv" onClick={() => setTimeout(() => invoke<Veil | null>('veil_get').then(v => setVeil(v ?? ''), () => {}), 120)}>
          <Rise text={T.pvT} /><p className="sub">{T.pvS}</p>
          <PrivacyPick L={L} />
          <p className="note">{T.pvNote}</p>
        </div>
      );
      case 'agent': return (
        <>
          <Rise text={T.agentT} /><p className="sub">{T.agentS}</p>
          <ModelAdvice L={L} compact current={model?.name ?? ''} vision={s?.vision_model ?? ''} onUse={(id, role, source) => {
            if (role === 'agent') { picked.current.add('model'); setModel({ kind: source, name: id }); }
            else change({ vision_model: id });
            scan();
          }} />
          {(scanning || !prov) && <p className="muted"><span className="spin" />{T.scanning}</p>}
          {prov && !scanning && !prov.length && (
            <div className="getters">
              <p className="muted">{T.none}</p>
              <button type="button" className="btn ghost" onClick={() => api.open('https://lmstudio.ai')}>LM Studio <Ic n="ext" sw={2} size={12} /></button>
              <button type="button" className="btn ghost" onClick={() => api.open('https://ollama.com/download')}>Ollama <Ic n="ext" sw={2} size={12} /></button>
            </div>
          )}
          {prov && !scanning && prov.map(x => (
            <div className="prov" key={x.kind}>
              <header><span className={'dot ' + (x.running ? 'on' : '')} /><b>{x.name}</b><small>{x.kind === 'foolmoon' ? T.ready : x.running ? T.running : T.stopped}</small><span className="sp" />{!x.running && <button type="button" className="btn ghost sm" onClick={() => scan(true, x.kind)}>{T.startSrv}</button>}</header>
              {x.models.length ? (
                <div className="models">
                  {x.models.slice(0, 8).map(m => (
                    <button key={m} type="button" aria-pressed={model?.name === m && model.kind === x.kind} className={'model' + (model?.name === m && model.kind === x.kind ? ' on' : '')} onClick={() => { picked.current.add('model'); setModel({ kind: x.kind, name: m }); }}>
                      <span className="radio" />{m}
                    </button>
                  ))}
                </div>
              ) : <small className="muted">{T.noModels}</small>}
            </div>
          ))}
          {prov && !scanning && (
            <div className="oblinks">
              <button type="button" className="link" onClick={() => scan()}><Ic n="refresh" sw={2} size={12} /> {T.rescan}</button>
              <button type="button" className="link" title={T.ownKeyTip} onClick={() => { away.current = true; S.open('moon'); }}><Ic n="lock" sw={2} size={12} /> {T.ownKey}</button>
            </div>
          )}
        </>
      );
      case 'voice': return (
        <>
          <Rise text={T.voiceT} /><p className="sub">{T.voiceS}</p>
          <div className="keychoice" role="group" aria-label={T.voiceKey}>
            {DICT_KEYS.map(k => <button key={k} type="button" aria-pressed={dictKey === k} className={dictKey === k ? 'on' : ''} onClick={() => { setDictKey(k); picked.current.add('key'); change({ dict_key: k }); }}>{keyName(k)}</button>)}
          </div>
          {dictKey !== 'Off' && (
            <div className="try">
              <span className="wave" aria-hidden="true">{levels.map((l, n) => <i key={n} style={{ transform: `scaleY(${0.1 + l * 0.9})` }} />)}</span>
              <textarea placeholder={T.tryIt} aria-label={T.tryIt} value={heard} onChange={e => setHeard(e.target.value)} rows={2} spellCheck={false} />
            </div>
          )}
          <OfflineDictation L={L} />
          <p className="note">{T.voiceNote}</p>
        </>
      );
      case 'done': {
        const words = T.say({ lang: T.thisLang, look: wearing?.name ?? ST[wordOf(wearable(look).material)], win: winkey, key: dictKey === 'Off' ? '' : keyName(dictKey), level });
        const keys: [string, string][] = [[winkey ? 'Win' : 'Alt + Space', T.k1], ['Tab', T.k2], ...(dictKey === 'Off' ? [] : [[keyName(dictKey), T.k3], ['Shift + ' + keyName(dictKey), T.k4]] as [string, string][]), ['Ctrl + K', T.k5], ...(s?.hotkeys.clip ? [[s.hotkeys.clip.split('+').join(' + '), T.k6]] as [string, string][] : [])];
        return (
          <>
            <h2 className="deal" aria-label={T.doneT}>{words.map((w: Part, n) => (typeof w === 'string' ? <span key={n}>{w}</span> : <button key={n} type="button" title={T.names[w[0]]} onClick={() => go(STEPS.indexOf(w[0]))}>{w[1]}</button>))}</h2>
            <p className="sub">{T.doneS}</p>
            <ul className="cheat" aria-label={T.keys}>{keys.map(([k, what]) => <li key={what}><kbd>{k}</kbd>{what}</li>)}</ul>
            <Switch on={autostart} set={v => { picked.current.add('start'); setAutostart(v); }} name={T.autostart} />
          </>
        );
      }
    }
  })();

  const wide = WIDE.includes(step);
  return (
    <MotionConfig reducedMotion={still ? 'always' : 'user'}>
      <div className={'ob ' + step + (wide ? ' wide' : '') + (still ? ' still' : '') + (leaving ? ' leaving' : '') + (dawn ? ' dawn' : '') + (isGlass(look) ? ' clear' : '')}>
        <canvas className="scene" ref={canvas} style={flat ? { visibility: 'hidden' } : undefined} aria-hidden="true" />
        {flat && <div className={'flat' + (wide ? ' small' : '')} aria-hidden="true"><Logo size={wide ? 80 : 300} /></div>}
        <div className="obdrag" data-tauri-drag-region />
        <button type="button" className="close" aria-label={T.close} title={T.close} onClick={() => getCurrentWindow().close()}><Ic n="x" sw={2} size={13} /></button>
        <TopNotch look={look} steps={STEPS.map(x => T.names[x])} at={i} go={go} says={says} label={T.steps} />

        <AnimatePresence mode="wait" custom={dir} initial={true}>
          <motion.section key={step} className="pane" custom={dir}
            variants={{ in: { opacity: 1 }, at: { opacity: 1 }, out: (d: number) => ({ opacity: 0, x: -34 * d, scale: 1 + 0.03 * d, transition: { duration: 0.24, ease: [0.5, 0, 0.75, 0] } }) }}
            initial="in" animate="at" exit="out">
            <div className="pane-in"><Suspense fallback={null}>{pane}</Suspense></div>
          </motion.section>
        </AnimatePresence>
        <footer className="obf">
          <button type="button" className="btn main" onClick={step === 'done' ? finish : () => go(i + 1)}>{step === 'done' ? T.finish : i ? T.next : T.begin}</button>
          {i > 0 && <button type="button" className="btn ghost" onClick={() => go(i - 1)}>{T.back}</button>}
          {i === 0 && <button type="button" className="btn ghost" onClick={() => go(STEPS.length - 1)}>{knows ? T.quickKeep : T.quick}</button>}
        </footer>
      </div>
    </MotionConfig>
  );
}

mount(<Setup />);
