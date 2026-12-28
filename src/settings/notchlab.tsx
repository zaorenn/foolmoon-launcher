// The notch workshop: the notch's look and tabs set by handling a small copy of it. Drag it up or
// down to where it lives, pull its corner to round it, turn the wheel over it for what it shows at
// rest, drop a piece of material on it, and line its tabs up. Each move is saved as it is made, so
// the real notch at the top of the screen follows along. Everything Settings lists below can also be
// done on the stage: its sides, corner and grip are pulled, the light is carried nearer, pieces from
// the box are thrown at it, and a good shake takes them all off again.

import { usePinned } from './pinned';
import { toLuna, useLuna } from '../ui/luna';
import './luna.css';
import { invoke } from '@tauri-apps/api/core';
import { motion, Reorder, useDragControls } from 'motion/react';
import { useEffect, useRef, useState } from 'react';
import { Ic } from '../ui/icons';
import { Moon } from '../ui/moon';
import { TAB_IDS, withFriends, withInbox, withLoads, type Look, type TabId } from '../ui/look';
import { DRESS_KEYS, EDGES, FACE, FACES, NOTCH_LOOKS, PATTERNS, SPRINGS, decoClass, dressVars, glowOf, paleNotch, springOf, widthOf, worn, type NotchLook } from '../ui/ndress';
import { Lamp, Toybox, follow, mixed, sparks, useKept, type Shelf, type Toy } from './toybox';
import { FxLab } from './fxlab';
import { LOCKED_TABS, NOTCHES, isGlass, notchFits, tabsOf, tabsPatch } from '../ui/look';
import { TEXT } from '../i18n/settings/notchlab';

type Words = (typeof TEXT)['tr'];
type Mat = Look['notch'];
const MATS: Mat[] = ['card', 'pill', 'glass', 'frost', 'paper', 'minimal', 'perch', 'grain'];
const PLACES: Look['place'][] = ['island', 'top', 'bottom'];
// in the Windows taskbar looks the same on the small desk as above it, so it is picked by its button and not dropped there
const IDLE: Look['idleShow'][] = ['clock', 'date', 'moon'];
/** Paints beside the notch's own colours; one dropped on another mixes a new one. */
const PAINTS = ['#a81f2b', '#d9632f', '#e0b23c', '#3f7d4e', '#1d6f78', '#2f55b0', '#6a3fa0', '#b8487a', '#f1efec', '#8a8f98'];
const ICON: Record<TabId, string> = { now: 'moon', agent: 'sparkle', inbox: 'chats', friends: 'people', loads: 'down', shelf: 'box', weather: 'sun', clip: 'clip', focus: 'timer', sys: 'chip' };
/** Where each place puts the small notch on the small desk, from its top (px). */
const Y: Record<Look['place'], number> = { island: 34, top: 0, bottom: 128, taskbar: 128 };

/** The ready looks beside windows of liquid glass: the same dresses, on a notch of glass. */
const inGlass: NotchLook[] = NOTCH_LOOKS.map(p => (notchFits(p.look.notch, true) ? p : { ...p, look: { ...p.look, notch: 'glass' } }));

/** `brief`: the parts one plays with (the first setup); every number of it is in Settings. `children` is the rest of the page, which the preview stays over. */
export function NotchLab({ look, upd, L, brief = false, children }: { look: Look; upd: (p: Partial<Look>) => void; L: 'tr' | 'en'; brief?: boolean; children?: React.ReactNode }) {
  const T: Words = TEXT[L];
  const desk = useRef<HTMLDivElement>(null);
  const pill = useRef<HTMLDivElement>(null);
  const [hint, setHint] = useState('');
  const stage = useRef<HTMLDivElement>(null);
  usePinned(stage, desk);
  const [over, setOver] = useState(false);
  const mine = useKept<Partial<Look>>('fm.myNotch');
  const [paints, setPaints] = useState<string[]>([]);
  const [dragY, setDragY] = useState<number | null>(null);
  const r = Math.min(32, Math.max(10, look.notchRadius || 18));
  const idle = IDLE.indexOf(look.idleShow);
  const tabs = tabsOf(look);
  // beside windows of liquid glass the notch is of glass, beside any other it is not
  const glass = isGlass(look), mats = MATS.filter(m => notchFits(m, glass));
  const ready = glass ? inGlass : NOTCH_LOOKS.filter(p => notchFits(p.look.notch, false));
  const off = TAB_IDS.filter(p => !tabs.includes(p));
  const luna = useLuna(), wearMat = (m: Mat) => (m === 'grain' && !luna ? toLuna() : upd({ notch: m }));
  const now = new Date();
  const time = now.toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: '2-digit', minute: '2-digit' });

  // where a drop of the notch lands: the nearest of the three places
  const nearest = (y: number) => PLACES.reduce((a, b) => (Math.abs(Y[b] - y) < Math.abs(Y[a] - y) ? b : a));
  const setTabs = (t: TabId[]) => upd(tabsPatch(t));
  const toggle = (p: TabId) => { if (!LOCKED_TABS.includes(p)) setTabs(tabs.includes(p) ? tabs.filter(x => x !== p) : [...tabs, p]); };

  // the corner: dragged sideways, it rounds the notch from 10 to 32 px
  // the grip under the notch: pulled down it grows, pushed up it shrinks (85–120 %)
  const scale = Math.min(1.2, Math.max(0.85, look.notchScale || 1));
  const sizeDown = (e: React.PointerEvent) => {
    e.stopPropagation(); e.preventDefault();
    const s0 = scale;
    follow(e, (_x, dy) => { const v = Math.round(Math.min(1.2, Math.max(0.85, s0 + dy / 200)) * 20) / 20; upd({ notchScale: v }); setHint(`${Math.round(v * 100)} %`); }, () => setHint(''));
  };
  // its sides: pulled apart it widens (90–360 px), pushed together it is as wide as what it shows
  const wide = widthOf(look);
  const sideDown = (e: React.PointerEvent, side: 1 | -1) => {
    e.stopPropagation(); e.preventDefault();
    const w0 = wide || 150;
    follow(e, dx => { const v = Math.round((w0 + (2 * side * dx) / scale) / 5) * 5; const w = v < 100 ? 0 : Math.min(360, v); upd({ notchWidth: w }); setHint(w ? `${w} px` : T.widthAuto); }, () => setHint(''));
  };
  const cornerDown = (e: React.PointerEvent) => {
    e.stopPropagation(); e.preventDefault();
    const r0 = r;
    follow(e, dx => { const v = Math.round(Math.min(32, Math.max(10, r0 + dx / 3))); upd({ notchRadius: v }); setHint(`${v} px`); }, () => setHint(''));
  };

  // the wheel over the small notch cycles idleShow, ignoring unmodified wheel events right after the Settings page itself scrolled
  const turn = useRef<(dy: number) => void>(() => {});
  turn.current = dy => { const v = IDLE[(idle + (dy > 0 ? 1 : IDLE.length - 1)) % IDLE.length]; upd({ idleShow: v }); setHint(T[v]); };
  useEffect(() => {
    const el = pill.current; if (!el) return;
    const scroller = el.closest('main');
    let last = 0;
    let lastPageScroll = 0;
    const onScroll = () => { lastPageScroll = Date.now(); };
    const w = (e: WheelEvent) => {
      const t = Date.now();
      if (!e.altKey && !e.shiftKey && t - lastPageScroll < 250) return;
      e.preventDefault();
      if (t - last < 220) return;
      last = t;
      turn.current(e.deltaY);
    };
    scroller?.addEventListener('scroll', onScroll, { passive: true });
    el.addEventListener('wheel', w, { passive: false });
    return () => {
      scroller?.removeEventListener('scroll', onScroll);
      el.removeEventListener('wheel', w);
    };
  }, []);

  const wearing = worn(look, isGlass(look) ? inGlass : NOTCH_LOOKS);
  /** Puts on a ready look; the way back is the look worn before the first one tried. */
  const before = useRef<Partial<Look> | null>(null);
  const [tried, setTried] = useState(false);
  const wear = (p: { look: Partial<Look> }) => { remember(); upd(p.look); };
  const seg = <V extends string>(title: string, list: readonly V[], cur: V, words: Record<V, string>, pick: (v: V) => void, style?: (v: V) => React.CSSProperties) => (
    <div className="nl-field full">
      <h4>{title}</h4>
      <div className="seg nl-wrap">{list.map(v => <button key={v} aria-pressed={cur === v} className={cur === v ? 'on' : ''} style={style?.(v)} onClick={() => pick(v)}>{words[v]}</button>)}</div>
    </div>
  );
  const remember = () => { if (!before.current) before.current = Object.fromEntries(DRESS_KEYS.map(k => [k, look[k] ?? NOTCH_LOOKS[0].look[k]])) as Partial<Look>; setTried(true); };
  const goBack = () => { if (before.current) upd(before.current); before.current = null; setTried(false); };
  // shaken from side to side while held, everything it wears falls off
  const shake = useRef({ x: 0, way: 0, turns: 0, at: 0 });
  const shaken = (x: number) => {
    const s = shake.current, now = performance.now(), d = x - s.x;
    if (now - s.at > 260) s.turns = 0;
    if (Math.abs(d) < 12) return;
    if (Math.sign(d) !== s.way) { s.turns++; s.way = Math.sign(d); }
    s.x = x; s.at = now;
    if (s.turns < 6) return;
    s.turns = 0;
    const b = stage.current?.getBoundingClientRect(), p = pill.current?.getBoundingClientRect();
    if (b && p) sparks(stage.current, p.left + p.width / 2 - b.left, p.top + p.height / 2 - b.top, [look.notchColor || '#fff', 'var(--acc)', 'var(--acc2)'], true);
    remember();
    upd({ notchColor: '', notchEdge: 'line', notchGlow: 0, notchPattern: 'none', notchFace: '', notchWidth: 0, notchSpring: 'normal' });
    setHint(T.shaken); setTimeout(() => setHint(''), 1200);
  };
  /** Any look at all, with parts that go together. */
  const luck = () => {
    const any = <V,>(l: readonly V[]) => l[Math.floor(Math.random() * l.length)];
    remember();
    upd({ ...any(ready).look, notch: any(glass ? (['glass', 'perch'] as const) : (['pill', 'pill', 'card', 'paper', 'frost'] as const)), notchColor: any(['', ...NOTCHES, ...paints]), notchPattern: any(PATTERNS), notchEdge: any(EDGES), notchFace: any(FACES), notchSpring: any(SPRINGS), notchRadius: 10 + Math.floor(Math.random() * 23), notchGlow: any([0, 0, 0.3, 0.6, 1]) });
  };
  const toy = (id: string, name: string, on: boolean, face: React.ReactNode, use: () => void, color?: string): Toy => ({ id, name, on, face, use, color });
  const ic = (n: string) => <Ic n={n} size={15} sw={1.9} />;
  const flip = (k: 'hoverOpen' | 'wheel' | 'fsHide' | 'hideApps' | 'music' | 'lyrics' | 'musicTint' | 'fling' | 'reach', n: string) => toy(k, T.does[k], look[k] !== false, ic(n), () => upd({ [k]: look[k] === false }));
  // paint shows only on the solid notch and the liquid one, so it brings the first with it
  const paint = (c: string) => upd({ notchColor: c, ...(look.notch === 'pill' || look.notch === 'perch' ? {} : { notch: 'pill' as const }) });
  const shelves: Shelf[] = [
    { id: 'mat', name: T.matTitle, icon: 'square', toys: mats.map(m => toy(m, T[m], look.notch === m, <span className={'nl-mat m-' + m + ' tiny'}><span className="nl-sw" /></span>, () => wearMat(m))) },
    { id: 'paint', name: T.paint, icon: 'drop', paint: true, mix: (a, b) => { const c = mixed(a, b); setPaints(l => (l.includes(c) ? l : [c, ...l].slice(0, 12))); setHint(T.mixed); setTimeout(() => setHint(''), 1200); },
      toys: [...paints, ...NOTCHES, ...PAINTS.filter(c => !NOTCHES.includes(c))].map(c => toy(c, c, look.notchColor === c, null, () => paint(c), c)) },
    { id: 'pattern', name: T.patternTitle, icon: 'sparkle', toys: PATTERNS.map(v => toy('p-' + v, T.patterns[v], (look.notchPattern ?? 'none') === v, <span className="nl-chip" style={dressVars({ ...look, notchGlow: 0 }, false)}><i className={`ndeco p-${v} e-line`} /></span>, () => upd({ notchPattern: v }))) },
    { id: 'edge', name: T.edgeTitle, icon: 'crop', toys: EDGES.map(v => toy('e-' + v, T.edges[v], (look.notchEdge ?? 'line') === v, <span className="nl-chip" style={dressVars({ ...look, notchGlow: 0 }, false)}><i className={`ndeco p-none e-${v}`} /></span>, () => upd({ notchEdge: v }))) },
    { id: 'face', name: T.faceTitle, icon: 'type', toys: FACES.map(v => toy('f-' + v, T.faces[v], (look.notchFace ?? '') === v, <b style={FACE[v] ? { fontFamily: FACE[v] } : undefined}>Aa</b>, () => upd({ notchFace: v }))) },
    { id: 'spring', name: T.springTitle, icon: 'pulse', toys: SPRINGS.map(v => toy('s-' + v, T.springs[v], (look.notchSpring ?? 'normal') === v, ic({ normal: 'move', calm: 'moon', springy: 'pulse', snap: 'arrow' }[v]), () => upd({ notchSpring: v }))) },
    { id: 'idle', name: T.idleTitle, icon: 'eye', toys: IDLE.map(v => toy('i-' + v, T[v], look.idleShow === v, ic(v === 'clock' ? 'timer' : v === 'date' ? 'list' : 'moon'), () => upd({ idleShow: v }))) },
    { id: 'tabs', name: T.tabsTitle, icon: 'app', toys: [...TAB_IDS.filter(p => !LOCKED_TABS.includes(p)).map(p => toy('t-' + p, T[p], tabs.includes(p), ic(ICON[p]), () => toggle(p))),
      ...(['inside', 'top', 'side'] as const).map(v => toy('tp-' + v, v === 'inside' ? T.tabsInside : v === 'top' ? T.tabsTop : T.tabsSide, (look.tabsPlace ?? 'inside') === v, ic(v === 'inside' ? 'notch' : v === 'top' ? 'up' : 'next'), () => upd({ tabsPlace: v }))),
      ...(['smart', 'last', 'first'] as const).map(v => toy('o-' + v, T[v], look.tabOpen === v, ic(v === 'smart' ? 'bulb' : v === 'last' ? 'back' : 'star'), () => upd({ tabOpen: v })))] },
    { id: 'does', name: T.doesTitle, icon: 'tune', toys: [flip('hoverOpen', 'move'), flip('fling', 'arrow'), flip('reach', 'box'), flip('wheel', 'refresh'), flip('fsHide', 'full'), flip('hideApps', 'hide'),
      toy('sounds', T.does.sounds, look.sounds, ic('vol'), () => { upd({ sounds: !look.sounds }); invoke('set_sounds', { on: !look.sounds }).catch(() => {}); }), flip('music', 'note'), flip('lyrics', 'talk'), flip('musicTint', 'palette')] },
    { id: 'luck', name: T.luckTitle, icon: 'star', toys: [toy('luck', T.luck, false, <b>?</b>, luck), ...(tried ? [toy('back', T.lookBack, false, ic('undo'), goBack)] : [])] },
  ];
  const target = () => pill.current?.getBoundingClientRect();
  const place = dragY === null ? look.place : nearest(dragY);
  const pillW = wide || (look.idleShow === 'moon' ? 64 : look.idleShow === 'date' ? 190 : 150);
  return (
    <div className="nlab">
      <div className="nl-desk" ref={stage} data-place={look.place} style={{ ['--pinr' as string]: '16px' }}>
        <div className="nl-air" ref={desk}>
        {/* the three places, shown while the notch is held */}
        {PLACES.map(p => <div key={p} className={'nl-slot' + (dragY !== null ? ' show' : '') + (place === p ? ' near' : '')} style={{ top: Y[p] }}><span>{T[p]}</span></div>)}
        <motion.div
          ref={pill}
          className={'nl-pill m-' + look.notch + (over ? ' over' : '')}
          drag="y"
          dragConstraints={desk}
          dragElastic={0.08}
          dragMomentum={false}
          dragSnapToOrigin
          onDragStart={() => setDragY(Y[look.place])}
          onDrag={(_, i) => { setDragY(Y[look.place] + i.offset.y); shaken(i.point.x); }}
          onDragEnd={(_, i) => { const p = nearest(Y[look.place] + i.offset.y); setDragY(null); if (p !== look.place) upd({ place: p }); }}
          animate={{ top: Y[look.place] }}
          transition={springOf(look)}
          style={{ ...dressVars(look, paleNotch(look)), ...(look.notch === 'pill' && look.notchColor ? { background: look.notchColor } : {}), borderRadius: look.notch === 'minimal' ? 3 : look.place === 'top' ? `0 0 ${r}px ${r}px` : r, scale, ...(look.notch === 'minimal' ? {} : { width: pillW, marginLeft: -pillW / 2 }) }}
          onMouseLeave={() => setHint('')}
          title={T.move + ' · ' + T.wheel}
          aria-label={T.move}
        >
          {look.notch !== 'minimal' && <i className={decoClass(look)} />}
          {look.notch !== 'minimal' && (
            <span className="nl-in">
              <Moon p={0.3} size={13} />
              {look.idleShow === 'date' && <em>{now.toLocaleDateString(L === 'tr' ? 'tr-TR' : 'en-US', { weekday: 'short', day: 'numeric', month: 'short' })}</em>}
              {look.idleShow !== 'moon' && <b>{time}</b>}
            </span>
          )}
          {look.notch !== 'minimal' && <i className="nl-corner" onPointerDown={cornerDown} title={T.corner} />}
          {look.notch !== 'minimal' && <><i className="nl-side l" onPointerDown={e => sideDown(e, -1)} title={T.side} /><i className="nl-side r" onPointerDown={e => sideDown(e, 1)} title={T.side} /></>}
          <i className="nl-size" onPointerDown={sizeDown} title={T.size} aria-label={T.size} />
        </motion.div>
        {hint && <span className="nl-hint">{hint}</span>}
        <div className="nl-bar"><i /><i /><i /><i /></div>
        <p className="nl-help"><span>↕ {T.move}</span><span>◢ {T.corner}</span><span>⇕ {T.size}</span><span>⟳ {T.wheel}</span><span>≋ {T.shake}</span></p>
        <Lamp value={glowOf(look)} set={v => upd({ notchGlow: v })} stage={desk} target={target} name={T.glowTitle} words={`${Math.round(glowOf(look) * 100)}%`} />
        </div>
        <Toybox shelves={shelves} stage={stage} target={target} onOver={setOver} label={T.box} />
      </div>

      <div className="nl-row">
        <h4>{T.looksTitle}<small>{T.looksSub(ready.length)}</small></h4>
        <div className="nl-looks">
          {mine.list.map(p => (
            <span key={p.id} className="nl-mine">
              <LookCard p={{ ...p, look: { ...NOTCH_LOOKS[0].look, ...p.look } } as NotchLook} on={DRESS_KEYS.every(k => (look[k] ?? NOTCH_LOOKS[0].look[k]) === p.look[k])} time={time} go={() => wear(p)} />
              <button className="nl-minex" title={T.dropMine} aria-label={`${T.dropMine}: ${p.name}`} onClick={() => mine.drop(p.id)}><Ic n="x" sw={2.4} size={10} /></button>
            </span>
          ))}
          {ready.map(p => <LookCard key={p.id} p={p} on={wearing === p.id} time={time} go={() => wear(p)} />)}
        </div>
        <button className="btn ghost sm nl-undo" onClick={() => mine.add(T.mineName, Object.fromEntries(DRESS_KEYS.map(k => [k, look[k] ?? NOTCH_LOOKS[0].look[k]])) as Partial<Look>)}><Ic n="plus" sw={2} size={12} />{T.keepMine}</button>
        {tried && <button className="btn ghost sm nl-undo" onClick={goBack}><Ic n="back" sw={2} size={12} />{T.lookBack}</button>}
      </div>

      {!brief && <div className="nl-row nl-direct">
        <div className="nl-field full">
          <h4>{T.placeTitle}</h4>
          <div className="seg">{([...PLACES, 'taskbar'] as const).map(p => <button key={p} aria-pressed={look.place === p} className={look.place === p ? 'on' : ''} onClick={() => upd({ place: p })}>{T[p]}</button>)}</div>
        </div>
        <div className="nl-field full">
          <h4>{T.idleTitle}</h4>
          <div className="seg">{IDLE.map(v => <button key={v} aria-pressed={look.idleShow === v} className={look.idleShow === v ? 'on' : ''} onClick={() => upd({ idleShow: v })}>{T[v]}</button>)}</div>
        </div>
        <div className="nl-field">
          <h4>{T.tabsPlaceTitle}</h4>
          <div className="seg">
            {(['inside', 'top', 'side'] as const).map(v => (
              <button key={v} aria-pressed={(look.tabsPlace ?? 'inside') === v} className={(look.tabsPlace ?? 'inside') === v ? 'on' : ''} onClick={() => upd({ tabsPlace: v })}>
                {v === 'inside' ? T.tabsInside : v === 'top' ? T.tabsTop : T.tabsSide}
              </button>
            ))}
          </div>
        </div>
        <div className="nl-field">
          <h4>{T.tabNamesTitle}</h4>
          <div className="seg">{(['all', 'on', 'none'] as const).map(v => <button key={v} aria-pressed={(look.tabNames ?? 'all') === v} className={(look.tabNames ?? 'all') === v ? 'on' : ''} onClick={() => upd({ tabNames: v })}>{T.tabNames[v]}</button>)}</div>
        </div>
        <div className="nl-field">
          <h4>{T.tabSizeTitle}</h4>
          <div className="seg">{(['s', 'm', 'l'] as const).map(v => <button key={v} aria-pressed={(look.tabSize ?? 'm') === v} className={(look.tabSize ?? 'm') === v ? 'on' : ''} onClick={() => upd({ tabSize: v })}>{T.tabSizes[v]}</button>)}</div>
        </div>
        <div className="nl-field">
          <h4>{T.sizeTitle}<small>{Math.round(scale * 100)}%</small></h4>
          <div className="nl-slider">
            <input type="range" min={0.85} max={1.2} step={0.05} value={scale} style={{ '--v': (scale - 0.85) / (1.2 - 0.85) } as React.CSSProperties} aria-label={T.sizeTitle} onChange={e => upd({ notchScale: +e.target.value })} />
            {Math.abs(scale - 1) > 0.001 && <button className="btn ghost sm" onClick={() => upd({ notchScale: 1 })}>{T.reset}</button>}
          </div>
        </div>
        {look.notch !== 'minimal' && <>
          {seg(T.patternTitle, PATTERNS, look.notchPattern ?? 'none', T.patterns, v => upd({ notchPattern: v }))}
          {seg(T.edgeTitle, EDGES, look.notchEdge ?? 'line', T.edges, v => upd({ notchEdge: v }))}
          {seg(T.faceTitle, FACES, look.notchFace ?? '', T.faces, v => upd({ notchFace: v }), v => (FACE[v] ? { fontFamily: FACE[v] } : {}))}
        </>}
        {seg(T.sayTitle, ['side', 'card'] as const, look.notchSay ?? 'side', T.says, v => upd({ notchSay: v }))}
        {seg(T.springTitle, SPRINGS, look.notchSpring ?? 'normal', T.springs, v => upd({ notchSpring: v }))}
        <div className="nl-field">
          <h4>{T.glowTitle}<small>{Math.round(glowOf(look) * 100)}%</small></h4>
          <div className="nl-slider"><input type="range" min={0} max={1} step={0.05} value={glowOf(look)} style={{ '--v': glowOf(look) } as React.CSSProperties} aria-label={T.glowTitle} onChange={e => upd({ notchGlow: +e.target.value })} /></div>
        </div>
        {look.notch !== 'minimal' && <div className="nl-field">
          <h4>{T.widthTitle}<small>{widthOf(look) ? `${widthOf(look)} px` : T.widthAuto}</small></h4>
          <div className="nl-slider"><input type="range" min={80} max={360} step={10} value={widthOf(look) || 80} style={{ '--v': ((widthOf(look) || 80) - 80) / 280 } as React.CSSProperties} aria-label={T.widthTitle} onChange={e => upd({ notchWidth: +e.target.value > 80 ? +e.target.value : 0 })} /></div>
        </div>}
        {look.notch !== 'minimal' && (
          <div className="nl-field">
            <h4>{T.radiusTitle}<small>{r} px</small></h4>
            <div className="nl-slider">
              <input type="range" min={10} max={32} step={1} value={r} style={{ '--v': (r - 10) / (32 - 10) } as React.CSSProperties} aria-label={T.radiusTitle} onChange={e => upd({ notchRadius: +e.target.value })} />
              {r !== 18 && <button className="btn ghost sm" onClick={() => upd({ notchRadius: 18 })}>{T.reset}</button>}
            </div>
          </div>
        )}
      </div>}

      <div className="nl-row">
        <h4>{T.matTitle}<small>{T.matSub}</small></h4>
        <div className="nl-mats">
          {mats.map(m => (
            <button
              key={m}
              className={'nl-mat m-' + m + (look.notch === m ? ' on' : '')}
              onClick={() => wearMat(m)}
              aria-pressed={look.notch === m}
            >
              <span className="nl-sw" /><b>{T[m]}{m === 'grain' && !luna && <i className="lunamark"><Ic n="moon" sw={2.4} size={9} /></i>}</b>
            </button>
          ))}
        </div>
      </div>

      <div className="nl-row">
        <h4>{T.tabsTitle}<small>{T.tabsSub}</small></h4>
        <Reorder.Group axis="x" values={tabs} onReorder={setTabs} className="nl-tabs">
          {tabs.map((p, i) => <Tab key={p} p={p} n={i + 1} T={T} locked={LOCKED_TABS.includes(p)} onTap={() => toggle(p)} />)}
        </Reorder.Group>
        {off.length > 0 && (
          <div className="nl-off"><small>{T.hidden}</small>
            {off.map(p => <button key={p} className="nl-tab off" onClick={() => toggle(p)}><Ic n={ICON[p]} sw={2} size={13} />{T[p]}<Ic n="plus" sw={2.2} size={11} /></button>)}
          </div>
        )}
      </div>

      {!brief && <div className="nl-row">
        <h4>{T.openTitle}</h4>
        <div className="nl-open">
          {(['smart', 'last', 'first'] as const).map(o => (
            <button key={o} className={'nl-opt' + (look.tabOpen === o ? ' on' : '')} aria-pressed={look.tabOpen === o} onClick={() => upd({ tabOpen: o })}>
              <span className="nl-mini">{o === 'smart' ? <><i className="a" /><i /><i className="b" /></> : o === 'last' ? <><i /><i /><i className="a" /></> : <><i className="a" /><i /><i /></>}</span>
              <b>{T[o]}</b><small>{T[(o + 'Sub') as 'smartSub']}</small>
            </button>
          ))}
        </div>
      </div>}
      {!brief && look.notch !== 'minimal' && <FxLab look={look} upd={upd} L={L} />}
      {children && <div>{children}</div>}
    </div>
  );
}

/** A ready look, drawn small with the same sheets as the real notch. */
function LookCard({ p, on, time, go }: { p: NotchLook; on: boolean; time: string; go: () => void }) {
  const l = p.look as Look, r = Math.min(32, l.notchRadius) * 0.72;
  return (
    <button className={'nl-look at-' + l.place + (on ? ' on' : '')} aria-pressed={on} onClick={go}>
      <span className="nl-lstage">
        <span className={'nl-pill nl-lp m-' + l.notch} style={{ ...dressVars(l, paleNotch(l)), ...(l.notch === 'pill' && l.notchColor ? { background: l.notchColor } : {}), borderRadius: l.notch === 'minimal' ? 3 : l.place === 'top' ? `0 0 ${r}px ${r}px` : r, ...(l.notch === 'minimal' ? {} : { width: l.idleShow === 'moon' ? 34 : widthOf(l) ? 104 : 74 }) }}>
          {l.notch !== 'minimal' && <><i className={decoClass(l)} /><span className="nl-in"><Moon p={0.3} size={10} />{l.idleShow !== 'moon' && <b>{time}</b>}</span></>}
        </span>
      </span>
      <b>{p.name}</b>
    </button>
  );
}

function Tab({ p, n, T, locked, onTap }: { p: TabId; n: number; T: Words; locked: boolean; onTap: () => void }) {
  const ctl = useDragControls();
  const moved = useRef(false);
  return (
    <Reorder.Item value={p} className={'nl-tab' + (locked ? ' locked' : '')} dragListener={false} dragControls={ctl} whileDrag={{ scale: 1.08, boxShadow: '0 12px 24px -10px rgb(0 0 0 / .5)' }}
      onPointerDown={e => { moved.current = false; ctl.start(e); }} onDrag={() => { moved.current = true; }}
      onClick={() => { if (!moved.current) onTap(); }} title={locked ? T.always : undefined}>
      <em>{n}</em><Ic n={ICON[p]} sw={2} size={13} />{T[p]}{locked ? <Ic n="lock" sw={2} size={10} /> : <Ic n="x" sw={2.2} size={10} />}
    </Reorder.Item>
  );
}
