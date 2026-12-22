// The notch workshop: the notch's look and tabs set by handling a small copy of it. Drag it up or
// down to where it lives, pull its corner to round it, turn the wheel over it for what it shows at
// rest, drop a piece of material on it, and line its tabs up. Each move is saved as it is made, so
// the real notch at the top of the screen follows along.

import { motion, Reorder, useDragControls } from 'motion/react';
import { useEffect, useRef, useState } from 'react';
import { Ic } from '../ui/icons';
import { Moon } from '../ui/moon';
import { TAB_IDS, type Look, type TabId } from '../ui/look';
import { TEXT } from '../i18n/settings/notchlab';

type Words = (typeof TEXT)['tr'];
type Mat = Look['notch'];
const MATS: Mat[] = ['card', 'pill', 'glass', 'frost', 'paper', 'minimal', 'perch'];
const PLACES: Look['place'][] = ['island', 'top', 'bottom'];
const IDLE: Look['idleShow'][] = ['clock', 'date', 'moon'];
const LOCKED: TabId[] = ['now', 'agent'];
const ICON: Record<TabId, string> = { now: 'moon', agent: 'sparkle', shelf: 'box', weather: 'sun', clip: 'clip', focus: 'timer', sys: 'chip' };
/** Where each place puts the small notch on the small desk, from its top (px). */
const Y: Record<Look['place'], number> = { island: 34, top: 0, bottom: 128 };

/** The tabs that are on, in order, as the look says them (the old switches included). */
export function tabsOf(l: Look): TabId[] {
  const on = (p: TabId) => (p === 'shelf' ? l.shelf : p === 'weather' ? l.weather : p === 'sys' ? l.sys : true);
  const base = l.tabs?.length ? l.tabs : (['now', 'agent', 'shelf', 'weather', 'sys'] as TabId[]);
  const out = base.filter((p, i) => base.indexOf(p) === i && on(p));
  for (const p of LOCKED) if (!out.includes(p)) out.unshift(p);
  return out;
}

export function NotchLab({ look, upd, L }: { look: Look; upd: (p: Partial<Look>) => void; L: 'tr' | 'en' }) {
  const T: Words = TEXT[L];
  const desk = useRef<HTMLDivElement>(null);
  const pill = useRef<HTMLDivElement>(null);
  const [hint, setHint] = useState('');
  const [over, setOver] = useState(false);
  const [dragY, setDragY] = useState<number | null>(null);
  const r = Math.min(32, Math.max(10, look.notchRadius || 18));
  const idle = IDLE.indexOf(look.idleShow);
  const tabs = tabsOf(look);
  const off = TAB_IDS.filter(p => !tabs.includes(p));
  const now = new Date();
  const time = now.toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: '2-digit', minute: '2-digit' });

  // where a drop of the notch lands: the nearest of the three places
  const nearest = (y: number) => PLACES.reduce((a, b) => (Math.abs(Y[b] - y) < Math.abs(Y[a] - y) ? b : a));
  const setTabs = (t: TabId[]) => upd({ tabs: t, shelf: t.includes('shelf'), weather: t.includes('weather'), sys: t.includes('sys') });
  const toggle = (p: TabId) => { if (!LOCKED.includes(p)) setTabs(tabs.includes(p) ? tabs.filter(x => x !== p) : [...tabs, p]); };

  // the corner: dragged sideways, it rounds the notch from 10 to 32 px
  // the grip under the notch: pulled down it grows, pushed up it shrinks (85–120 %)
  const scale = Math.min(1.2, Math.max(0.85, look.notchScale || 1));
  const sizeDown = (e: React.PointerEvent) => {
    e.stopPropagation(); e.preventDefault();
    const y0 = e.clientY, s0 = scale;
    const move = (m: PointerEvent) => { const v = Math.round(Math.min(1.2, Math.max(0.85, s0 + (m.clientY - y0) / 200)) * 20) / 20; if (v !== look.notchScale) upd({ notchScale: v }); setHint(`${Math.round(v * 100)} %`); };
    const up = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); setHint(''); };
    addEventListener('pointermove', move); addEventListener('pointerup', up);
  };
  const cornerDown = (e: React.PointerEvent) => {
    e.stopPropagation(); e.preventDefault();
    const x0 = e.clientX, r0 = r;
    const move = (m: PointerEvent) => { const v = Math.round(Math.min(32, Math.max(10, r0 + (m.clientX - x0) / 3))); if (v !== look.notchRadius) upd({ notchRadius: v }); setHint(`${v} px`); };
    const up = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); setHint(''); };
    addEventListener('pointermove', move); addEventListener('pointerup', up);
  };
  // a piece of material dropped onto the notch
  const matDrop = (m: Mat, x: number, y: number) => {
    const b = pill.current?.getBoundingClientRect();
    if (b && x > b.left - 20 && x < b.right + 20 && y > b.top - 20 && y < b.bottom + 20) upd({ notch: m });
    setOver(false);
  };
  const hits = (x: number, y: number) => { const b = pill.current?.getBoundingClientRect(); return !!b && x > b.left - 20 && x < b.right + 20 && y > b.top - 20 && y < b.bottom + 20; };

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

  const place = dragY === null ? look.place : nearest(dragY);
  return (
    <div className="nlab">
      <div className="nl-desk" ref={desk} data-place={look.place}>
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
          onDrag={(_, i) => setDragY(Y[look.place] + i.offset.y)}
          onDragEnd={(_, i) => { const p = nearest(Y[look.place] + i.offset.y); setDragY(null); if (p !== look.place) upd({ place: p }); }}
          animate={{ top: Y[look.place] }}
          transition={{ type: 'spring', stiffness: 520, damping: 34 }}
          style={{ borderRadius: look.notch === 'minimal' ? 3 : look.place === 'top' ? `0 0 ${r}px ${r}px` : r, scale }}
          onMouseLeave={() => setHint('')}
          title={T.move + ' · ' + T.wheel}
          aria-label={T.move}
        >
          {look.notch !== 'minimal' && (
            <span className="nl-in">
              <Moon p={0.3} size={13} />
              {look.idleShow === 'date' && <em>{now.toLocaleDateString(L === 'tr' ? 'tr-TR' : 'en-US', { weekday: 'short', day: 'numeric', month: 'short' })}</em>}
              {look.idleShow !== 'moon' && <b>{time}</b>}
            </span>
          )}
          {look.notch !== 'minimal' && <i className="nl-corner" onPointerDown={cornerDown} title={T.corner} />}
          <i className="nl-size" onPointerDown={sizeDown} title={T.size} aria-label={T.size} />
        </motion.div>
        {hint && <span className="nl-hint">{hint}</span>}
        <div className="nl-bar"><i /><i /><i /><i /></div>
        <p className="nl-help"><span>↕ {T.move}</span><span>◢ {T.corner}</span><span>⇕ {T.size}</span><span>⟳ {T.wheel}</span></p>
      </div>

      <div className="nl-row nl-direct">
        <div className="nl-field full">
          <h4>{T.placeTitle}</h4>
          <div className="seg">{PLACES.map(p => <button key={p} aria-pressed={look.place === p} className={look.place === p ? 'on' : ''} onClick={() => upd({ place: p })}>{T[p]}</button>)}</div>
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
          <h4>{T.sizeTitle}<small>{Math.round(scale * 100)}%</small></h4>
          <div className="nl-slider">
            <input type="range" min={0.85} max={1.2} step={0.05} value={scale} style={{ '--v': (scale - 0.85) / (1.2 - 0.85) } as React.CSSProperties} aria-label={T.sizeTitle} onChange={e => upd({ notchScale: +e.target.value })} />
            {Math.abs(scale - 1) > 0.001 && <button className="btn ghost sm" onClick={() => upd({ notchScale: 1 })}>{T.reset}</button>}
          </div>
        </div>
        {look.notch !== 'minimal' && (
          <div className="nl-field">
            <h4>{T.radiusTitle}<small>{r} px</small></h4>
            <div className="nl-slider">
              <input type="range" min={10} max={32} step={1} value={r} style={{ '--v': (r - 10) / (32 - 10) } as React.CSSProperties} aria-label={T.radiusTitle} onChange={e => upd({ notchRadius: +e.target.value })} />
              {r !== 18 && <button className="btn ghost sm" onClick={() => upd({ notchRadius: 18 })}>{T.reset}</button>}
            </div>
          </div>
        )}
      </div>

      <div className="nl-row">
        <h4>{T.matTitle}<small>{T.matSub}</small></h4>
        <div className="nl-mats">
          {MATS.map(m => (
            <motion.button
              key={m}
              className={'nl-mat m-' + m + (look.notch === m ? ' on' : '')}
              drag dragSnapToOrigin dragMomentum={false} whileDrag={{ scale: 1.12, zIndex: 5 }}
              onDrag={(e, i) => setOver(hits(i.point.x - scrollX, i.point.y - scrollY))}
              onDragEnd={(e, i) => matDrop(m, i.point.x - scrollX, i.point.y - scrollY)}
              onClick={() => upd({ notch: m })}
              aria-pressed={look.notch === m}
            >
              <span className="nl-sw" /><b>{T[m]}</b>
            </motion.button>
          ))}
        </div>
      </div>

      <div className="nl-row">
        <h4>{T.tabsTitle}<small>{T.tabsSub}</small></h4>
        <Reorder.Group axis="x" values={tabs} onReorder={setTabs} className="nl-tabs">
          {tabs.map((p, i) => <Tab key={p} p={p} n={i + 1} T={T} locked={LOCKED.includes(p)} onTap={() => toggle(p)} />)}
        </Reorder.Group>
        {off.length > 0 && (
          <div className="nl-off"><small>{T.hidden}</small>
            {off.map(p => <button key={p} className="nl-tab off" onClick={() => toggle(p)}><Ic n={ICON[p]} sw={2} size={13} />{T[p]}<Ic n="plus" sw={2.2} size={11} /></button>)}
          </div>
        )}
      </div>

      <div className="nl-row">
        <h4>{T.openTitle}</h4>
        <div className="nl-open">
          {(['smart', 'last', 'first'] as const).map(o => (
            <button key={o} className={'nl-opt' + (look.tabOpen === o ? ' on' : '')} aria-pressed={look.tabOpen === o} onClick={() => upd({ tabOpen: o })}>
              <span className="nl-mini">{o === 'smart' ? <><i className="a" /><i /><i className="b" /></> : o === 'last' ? <><i /><i /><i className="a" /></> : <><i className="a" /><i /><i /></>}</span>
              <b>{T[o]}</b><small>{T[(o + 'Sub') as 'smartSub']}</small>
            </button>
          ))}
        </div>
      </div>
    </div>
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
