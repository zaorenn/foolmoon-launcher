// The box of pieces under a workshop's stage. A piece is carried onto the notch or the dock, or thrown at it: it keeps
// the speed of the hand, falls, bounces off the walls, and takes hold when it meets its target. Clicked, or chosen with
// the keyboard, it flies there by itself. Nothing runs while nothing flies.
import './toybox.css';
import { useEffect, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from 'react';
import { Ic } from '../ui/icons';

export type Toy = { id: string; name: string; on?: boolean; color?: string; face: ReactNode; use: () => void };
export type Shelf = { id: string; name: string; icon: string; paint?: boolean; toys: Toy[]; /** one paint dropped on another */ mix?: (a: string, b: string) => void };
type Fly = { toy: Toy; paint: boolean; x: number; y: number; vx: number; vy: number; home: { x: number; y: number }; held: boolean; hops: number; t0: number };

export const still = () => document.documentElement.dataset.anim === 'off' || document.documentElement.dataset.anim === 'reduced';

/** Follows the pointer until it lets go. */
export function follow(e: React.PointerEvent, move: (dx: number, dy: number, e: PointerEvent) => void, end?: (dx: number, dy: number, e: PointerEvent) => void) {
  const x0 = e.clientX, y0 = e.clientY, id = e.pointerId;
  const m = (ev: PointerEvent) => { if (ev.pointerId === id) move(ev.clientX - x0, ev.clientY - y0, ev); };
  const u = (ev: PointerEvent) => {
    if (ev.pointerId !== id) return;
    removeEventListener('pointermove', m); removeEventListener('pointerup', u); removeEventListener('pointercancel', u);
    end?.(ev.clientX - x0, ev.clientY - y0, ev);
  };
  addEventListener('pointermove', m); addEventListener('pointerup', u); addEventListener('pointercancel', u);
}

/** Bits that fly off where a piece took hold, or that fall when the look is shaken off. */
export function sparks(stage: HTMLElement | null, x: number, y: number, colors: string[], fall = false) {
  if (!stage || still()) return;
  for (let i = 0; i < (fall ? 16 : 10); i++) {
    const s = document.createElement('i');
    s.className = 'tb-spark';
    s.style.cssText = `left:${x - 3}px;top:${y - 3}px;background:${colors[i % colors.length]}`;
    stage.append(s);
    const a = Math.random() * 6.283, r = 26 + Math.random() * 40, dx = Math.cos(a) * r * (fall ? 1.8 : 1);
    s.animate(fall
      ? [{ transform: 'none' }, { transform: `translate(${dx}px,-14px)`, offset: 0.25 }, { transform: `translate(${dx * 1.5}px,150px)`, opacity: 0 }]
      : [{ transform: 'none' }, { transform: `translate(${dx}px,${Math.sin(a) * r}px) scale(.2)`, opacity: 0 }],
    { duration: fall ? 760 : 480, easing: fall ? 'cubic-bezier(.5,0,.9,.6)' : 'cubic-bezier(.1,.7,.3,1)' }).onfinish = () => s.remove();
  }
}

const MARGIN = 14, FALL = 1700;

export function Toybox({ shelves, stage, target, onOver, label }: { shelves: Shelf[]; stage: RefObject<HTMLElement | null>; target: () => DOMRect | undefined; onOver?: (on: boolean) => void; label: string }) {
  const [at, setAt] = useState(shelves[0].id);
  const [flying, setFlying] = useState<Fly | null>(null);
  const [near, setNear] = useState('');
  const fly = useRef<Fly | null>(null);
  const el = useRef<HTMLDivElement>(null);
  const toysEl = useRef<HTMLDivElement>(null);
  const raf = useRef(0);
  const live = useRef(shelves);
  live.current = shelves;
  const shelf = shelves.find(s => s.id === at) ?? shelves[0];

  const box = () => stage.current!.getBoundingClientRect();
  const put = () => { const f = fly.current; if (f && el.current) el.current.style.transform = `translate(${f.x - 16}px,${f.y - 16}px) rotate(${f.held ? 0 : (f.vx * (performance.now() - f.t0)) / 9000}deg)`; };
  const touches = (f: Fly, more = MARGIN) => {
    const t = target(), b = box();
    return !!t && f.x > t.left - b.left - more && f.x < t.right - b.left + more && f.y > t.top - b.top - more && f.y < t.bottom - b.top + more;
  };
  const gone = () => { cancelAnimationFrame(raf.current); raf.current = 0; fly.current = null; setFlying(null); setNear(''); onOver?.(false); };
  const land = (f: Fly) => {
    sparks(stage.current, f.x, f.y, [f.toy.color || 'var(--acc2)', '#ffffff', 'var(--acc)']);
    // the piece as it is now, not as it was when it was picked up
    (live.current.flatMap(s => s.toys).find(t => t.id === f.toy.id) ?? f.toy).use();
    gone();
  };
  const run = () => {
    let last = performance.now();
    const tick = (now: number) => {
      const f = fly.current;
      if (!f || f.held) { raf.current = 0; return; }
      // small steps, so a fast throw cannot pass through the target between two frames
      let left = Math.min(0.05, (now - last) / 1000); last = now;
      const b = box(), floor = (toysEl.current?.getBoundingClientRect().top ?? b.bottom) - b.top + 18;
      while (left > 0) {
        const dt = Math.min(0.004, left); left -= dt;
        f.vy += FALL * dt; f.x += f.vx * dt; f.y += f.vy * dt;
        if (f.x < 16 || f.x > b.width - 16) { f.x = Math.min(b.width - 16, Math.max(16, f.x)); f.vx *= -0.6; }
        if (f.y < 16) { f.y = 16; f.vy = Math.abs(f.vy) * 0.5; }
        if (touches(f)) { land(f); return; }
        if (f.y > floor && f.vy > 0) { f.y = floor; f.vy *= -0.45; f.vx *= 0.7; f.hops++; }
      }
      put();
      if (f.hops > 3 || now - f.t0 > 2600) { homeward(f); return; }
      raf.current = requestAnimationFrame(tick);
    };
    raf.current = requestAnimationFrame(tick);
  };
  /** To a point in a curve, then `done`. */
  const glide = (f: Fly, to: { x: number; y: number }, ms: number, arc: number, done: () => void) => {
    const from = { x: f.x, y: f.y }, t0 = performance.now();
    const tick = (now: number) => {
      if (fly.current !== f) return;
      const k = Math.min(1, (now - t0) / ms), e = 1 - (1 - k) ** 2;
      f.x = from.x + (to.x - from.x) * e; f.y = from.y + (to.y - from.y) * e - Math.sin(k * Math.PI) * arc;
      put();
      if (k < 1) raf.current = requestAnimationFrame(tick); else done();
    };
    raf.current = requestAnimationFrame(tick);
  };
  const homeward = (f: Fly) => glide(f, f.home, 260, 30, gone);
  useEffect(() => () => cancelAnimationFrame(raf.current), []);
  useEffect(put, [flying]);

  const start = (toy: Toy, from: Element, paint: boolean): Fly => {
    const b = box(), r = from.getBoundingClientRect(), x = r.left + r.width / 2 - b.left, y = r.top + r.height / 2 - b.top;
    cancelAnimationFrame(raf.current);
    const f: Fly = { toy, paint, x, y, vx: 0, vy: 0, home: { x, y }, held: true, hops: 0, t0: performance.now() };
    fly.current = f; setFlying(f);
    return f;
  };
  /** The paint in the box under a carried one. */
  const under = (f: Fly) => {
    if (!f.paint || !shelf.mix) return '';
    const b = box();
    for (const t of toysEl.current?.querySelectorAll<HTMLElement>('[data-toy]') ?? []) {
      const r = t.getBoundingClientRect();
      if (t.dataset.toy !== f.toy.id && f.x + b.left > r.left && f.x + b.left < r.right && f.y + b.top > r.top && f.y + b.top < r.bottom) return t.dataset.toy!;
    }
    return '';
  };
  const carry = (e: React.PointerEvent, f: Fly) => {
    const trail: { x: number; y: number; t: number }[] = [];
    f.held = true; cancelAnimationFrame(raf.current);
    const set = (ev: { clientX: number; clientY: number }) => {
      const b = box();
      f.x = ev.clientX - b.left; f.y = ev.clientY - b.top;
      trail.push({ x: f.x, y: f.y, t: performance.now() }); if (trail.length > 6) trail.shift();
      put(); onOver?.(touches(f)); setNear(under(f));
    };
    set(e);
    follow(e, (_x, _y, ev) => set(ev), () => {
      if (fly.current !== f) return;
      const now = performance.now(), a = trail.find(p => now - p.t < 90) ?? trail[trail.length - 1], dt = Math.max(0.016, (now - a.t) / 1000);
      const mixed = under(f);
      f.held = false; f.t0 = now; f.hops = 0;
      if (mixed && shelf.mix) { sparks(stage.current, f.x, f.y, [f.toy.color ?? '#fff']); shelf.mix(f.toy.id, mixed); gone(); return; }
      if (touches(f)) { land(f); return; }
      if (still()) { gone(); return; }
      const cap = (v: number) => Math.max(-2600, Math.min(2600, v));
      f.vx = cap((f.x - a.x) / dt); f.vy = cap((f.y - a.y) / dt);
      run();
    });
  };
  const moved = useRef(false);
  const press = (e: React.PointerEvent<HTMLElement>, toy: Toy, paint: boolean) => {
    if (e.button !== 0) return;
    moved.current = false;
    const face = e.currentTarget.querySelector('.tb-face') ?? e.currentTarget;
    follow(e, (dx, dy, ev) => {
      if (moved.current || Math.hypot(dx, dy) < 6) return;
      moved.current = true;
      carry(ev as unknown as React.PointerEvent, start(toy, face, paint));
    });
  };
  const send = (from: Element, toy: Toy, paint: boolean) => {
    if (moved.current) { moved.current = false; return; }
    if (still()) { toy.use(); return; }
    const f = start(toy, from.querySelector('.tb-face') ?? from, paint), t = target(), b = box();
    f.held = false;
    if (!t) { land(f); return; }
    glide(f, { x: t.left + t.width / 2 - b.left, y: t.top + t.height / 2 - b.top }, 340, 46, () => land(f));
  };

  return (
    <>
      <div className="tb" role="group" aria-label={label}>
        <div className="tb-shelves" role="tablist">
          {shelves.map(s => <button key={s.id} type="button" role="tab" aria-selected={s.id === shelf.id} className={s.id === shelf.id ? 'on' : ''} onClick={() => setAt(s.id)}><Ic n={s.icon} size={12} sw={2} />{s.name}</button>)}
        </div>
        <div className="tb-toys" ref={toysEl} onWheel={e => { const t = e.currentTarget; if (e.deltaY && t.scrollWidth > t.clientWidth) t.scrollLeft += e.deltaY; }}>
          {shelf.toys.map(t => (
            <button key={t.id} type="button" data-toy={t.id} aria-pressed={!!t.on} title={t.name} draggable={false}
              className={'tb-toy' + (t.on ? ' on' : '') + (flying?.toy.id === t.id ? ' away' : '') + (near === t.id ? ' near' : '')}
              onPointerDown={e => press(e, t, !!shelf.paint)} onClick={e => send(e.currentTarget, t, !!shelf.paint)}>
              <span className={'tb-face' + (shelf.paint ? ' paint' : '')} style={t.color ? { background: t.color } : undefined}>{t.face}</span>
              {!shelf.paint && <small>{t.name}</small>}
            </button>
          ))}
        </div>
      </div>
      {flying && (
        <div ref={el} className="tb-fly" aria-hidden="true" onPointerDown={e => { e.preventDefault(); if (fly.current) carry(e, fly.current); }}>
          <span className={'tb-face' + (flying.paint ? ' paint' : '')} style={flying.toy.color ? { background: flying.toy.color } : undefined}>{flying.toy.face}</span>
        </div>
      )}
    </>
  );
}

/** A light carried around the target: the nearer it is held, the higher the value. A slider that moves the value moves it too. */
export function Lamp({ value, set, stage, target, min = 46, reach = 190, ice, name, words }: { value: number; set: (v: number) => void; stage: RefObject<HTMLElement | null>; target: () => DOMRect | undefined; min?: number; reach?: number; ice?: boolean; name: string; words: string }) {
  const [turn, setTurn] = useState(ice ? -2.5 : 0.62);
  const [, look] = useState(0);
  useEffect(() => { look(1); }, []); // the stage is measured once it is there
  const b = stage.current?.getBoundingClientRect(), t = target();
  if (!b || !t) return null;
  const cx = t.left + t.width / 2 - b.left, cy = t.top + t.height / 2 - b.top, half = t.width / 2;
  const far = min + (1 - value) * reach;
  // around a wide thing the way is an oval, so "near" is near on every side of it
  const x = Math.min(b.width - 16, Math.max(16, cx + Math.cos(turn) * (half + far) * (ice ? 0.8 : 1))), y = Math.max(16, cy + Math.sin(turn) * far * 0.7);
  const down = (e: React.PointerEvent) => {
    e.preventDefault(); e.stopPropagation();
    follow(e, (_dx, _dy, ev) => {
      const px = ev.clientX - b.left - cx, py = (ev.clientY - b.top - cy) / 0.7;
      const side = Math.max(0, Math.abs(px) - half);
      setTurn(Math.atan2(py, Math.sign(px) * Math.max(side, 1)));
      set(Math.round(Math.min(1, Math.max(0, 1 - (Math.hypot(side, py) - min) / reach)) * 20) / 20);
    });
  };
  const key = (e: React.KeyboardEvent) => { const d = e.key === 'ArrowUp' || e.key === 'ArrowRight' ? 0.05 : e.key === 'ArrowDown' || e.key === 'ArrowLeft' ? -0.05 : 0; if (d) { e.preventDefault(); set(Math.round(Math.min(1, Math.max(0, value + d)) * 20) / 20); } };
  return <button type="button" role="slider" aria-label={name} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(value * 100)} aria-valuetext={words} title={`${name}: ${words}`} className={'tb-lamp' + (ice ? ' ice' : '')} style={{ left: x, top: y, '--lv': value } as CSSProperties} onPointerDown={down} onKeyDown={key}><Ic n={ice ? 'drop' : 'sun'} size={13} sw={2.2} /></button>;
}

/** Two #rrggbb paints half and half. */
export const mixed = (a: string, b: string) => '#' + [1, 3, 5].map(i => Math.round((parseInt(a.slice(i, i + 2), 16) + parseInt(b.slice(i, i + 2), 16)) / 2).toString(16).padStart(2, '0')).join('');

/** The looks the user made and kept, under a name of their own. */
export function useKept<T>(key: string) {
  const read = (): { id: string; name: string; look: T }[] => { try { const v = JSON.parse(localStorage.getItem(key) || '[]'); return Array.isArray(v) ? v.filter(x => x && typeof x.id === 'string' && typeof x.name === 'string' && x.look) : []; } catch { return []; } };
  const [list, setList] = useState(read);
  const save = (l: typeof list) => { setList(l); localStorage.setItem(key, JSON.stringify(l)); };
  return {
    list,
    add: (name: (n: number) => string, look: T) => { let n = 1; while (list.some(x => x.name === name(n))) n++; save([...list, { id: Date.now().toString(36), name: name(n), look }]); },
    rename: (id: string, name: string) => save(list.map(x => (x.id === id && name.trim() ? { ...x, name: name.trim().slice(0, 24) } : x))),
    drop: (id: string) => save(list.filter(x => x.id !== id)),
  };
}
