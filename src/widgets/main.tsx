import { mount } from '../ui/safe';
import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import '../ui/native';
import '../ui/tokens.css';
import { on, settings } from '../ui/bridge';
import { pref, watchLook } from '../ui/look';
import { useOwn } from './glass';
import { dress, radiusOf } from './skins';
import { SIZES, isControl, readDesk, rest, settle, type Desk, type Placed } from './spec';
import { useRest } from './live';
import { Ic } from '../ui/icons';
import { lang } from '../ui/bridge';
import { TEXT } from '../i18n/widgets/main';
import { WidgetView } from './view';

/*
 * MoonWidgets on the desktop: one window under every other one, as large as the desktop but cut to
 * the widgets' own outlines, so a click between them is a click on the desktop and Windows itself
 * decides that, with nothing here watching the mouse.
 */
watchLook();
const T = TEXT[lang()];

/** Where the desktop without the taskbar begins on the screen the wallpaper fills. */
const corner = { x: Math.max(0, (screen as Screen & { availLeft?: number }).availLeft ?? 0), y: Math.max(0, (screen as Screen & { availTop?: number }).availTop ?? 0) };

const boxed = (glass: boolean) => (p: Placed) => { const [w, h] = SIZES[p.spec.size]; return { x: p.x, y: p.y, w: w * p.z, h: h * p.z, r: radiusOf(p.spec, glass) * p.z }; };

function Desktop() {
  const [desk, setDesk] = useState<Desk>(() => readDesk(localStorage.getItem('fm.widgets')));
  const [area, setArea] = useState([innerWidth, innerHeight]);
  const [wall, setWall] = useState('');
  // while Settings arranges them: a minus on each, and their buttons sleep
  const [edit, setEdit] = useState(() => pref.get('widgets.edit', '') === '1');
  const [held, setHeld] = useState<{ key: string; x: number; y: number } | null>(null);
  const grab = useRef<{ key: string; dx: number; dy: number; sx: number; sy: number; moved: boolean } | null>(null);
  useRest();

  useEffect(() => {
    const un = on<{ k: string; v: string }>('fm-pref', p => { if (p.k === 'widgets') setDesk(readDesk(p.v)); if (p.k === 'widgets.edit') setEdit(p.v === '1'); });
    const size = () => setArea([innerWidth, innerHeight]);
    addEventListener('resize', size);
    return () => { un.then(f => f()); removeEventListener('resize', size); };
  }, []);
  const own = useOwn(), box = boxed(own.on), sees = (p: Placed) => !!dress(p.spec, own.on).glass, liquid = (p: Placed) => !!dress(p.spec, own.on).liquid;
  // only what the live glass does not show needs the desktop's picture
  const glass = desk.items.some(p => sees(p) && !(liquid(p) && own.live));
  useEffect(() => {
    if (!glass) return;
    const load = () => { invoke<string | null>('wallpaper_thumb').then(s => setWall(s ?? ''), () => {}); };
    load();
    const un = on('wallpaper-changed', load);
    return () => { un.then(f => f()); };
  }, [glass]);

  // a smaller screen than the one they were put on: still all on it, and back in place on the large one
  const items = desk.items.map(p => settle(p, area[0], area[1]));
  const cut = JSON.stringify([...items.map(box), ...(edit ? items.map(p => ({ x: Math.max(0, p.x - 9), y: Math.max(0, p.y - 9), w: 26, h: 26, r: 13 })) : [])]);
  // liquid glass is drawn behind this window by the PC itself, live: whatever the desktop shows, a moving wallpaper too
  const panes = own.on && own.x.finish.clear > 0.01 ? JSON.stringify(items.filter(liquid).map(p => ({ ...box(p), ...(held?.key === p.key ? { x: held.x, y: held.y } : {}) }))) : '[]';
  const numbers = JSON.stringify(own.x.glass);
  useEffect(() => { invoke('widgets_glass', { panes: JSON.parse(panes), glass: JSON.parse(numbers), dark: !own.x.tokens.light }).catch(() => {}); }, [panes, numbers, own.x.tokens.light]);
  useEffect(() => { if (!held) invoke('widgets_shape', { rects: JSON.parse(cut) }).catch(() => {}); }, [cut, !held]);

  const down = (e: React.PointerEvent, p: Placed) => {
    if (e.button !== 0 || desk.locked) return;
    grab.current = { key: p.key, dx: e.clientX - p.x, dy: e.clientY - p.y, sx: e.clientX, sy: e.clientY, moved: false };
  };
  const move = (e: React.PointerEvent) => {
    const g = grab.current;
    if (!g) return;
    if (!g.moved) {
      if (Math.hypot(e.clientX - g.sx, e.clientY - g.sy) < 5) return;
      g.moved = true;
      // held on to only now: a press that stays where it is belongs to the button under it
      e.currentTarget.setPointerCapture(e.pointerId);
      // whole again while something is carried, or it would be cut off where it stood
      invoke('widgets_shape', { rects: [], whole: true }).catch(() => {});
    }
    setHeld({ key: g.key, x: e.clientX - g.dx, y: e.clientY - g.dy });
  };
  const up = useCallback(() => {
    const g = grab.current;
    grab.current = null;
    setHeld(h => {
      if (h && g?.moved) {
        const next: Desk = { ...desk, items: desk.items.map(p => (p.key === h.key ? rest({ ...p, x: h.x, y: h.y }, desk.items, area[0], area[1]) : p)) };
        queueMicrotask(() => { setDesk(next); pref.set('widgets', JSON.stringify(next)); });
      }
      return null;
    });
  }, [desk, area]);

  const drop = (p: Placed) => { const next: Desk = { ...desk, items: desk.items.filter(q => q.key !== p.key) }; setDesk(next); pref.set('widgets', JSON.stringify(next)); };
  return <>{items.map(p => {
    const h = held?.key === p.key ? held : null;
    return (
      <div key={p.key} className={'wd' + (h ? ' held' : '')} style={{ transform: `translate(${h?.x ?? p.x}px,${h?.y ?? p.y}px)` }} onPointerDown={e => down(e, p)} onPointerMove={move} onPointerUp={up} onPointerCancel={up} onLostPointerCapture={() => { if (grab.current?.moved) up(); }} onContextMenu={e => { e.preventDefault(); settings.open('widgets').catch(() => {}); }}>
        <WidgetView spec={p.spec} z={p.z} on={!edit || !isControl(p.spec)} back={{ src: wall, x: (h?.x ?? p.x) + corner.x, y: (h?.y ?? p.y) + corner.y, w: screen.width, h: screen.height }} />
        {edit && <button type="button" className="wd-off" style={{ left: Math.max(-9, -p.x), top: Math.max(-9, -p.y) }} aria-label={`${p.spec.name}: ${T.remove}`} onPointerDown={e => e.stopPropagation()} onClick={() => drop(p)}><Ic n="minus" sw={2.6} size={14} /></button>}
      </div>
    );
  })}</>;
}

mount(<Desktop />);
