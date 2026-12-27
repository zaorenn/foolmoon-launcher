// A shared screen in a call, with what everybody points at on it. It is only looked at until the pen is taken: with it, pressing
// makes a ripple there and dragging draws; both also show on the desktop of the one who shares.
import { useEffect, useRef } from 'react';
import { Ic } from '../ui/icons';
import { useCalm } from './calm';
import { draw, fitted, type Mark, type Marks } from './marks';

export function Shared({ s, own = false, of, marks, say, note, can, onBig, bigSay, leave, children }: { /** Nothing more of it: neither the picture nor the sound. */ leave?: { say: string; go: () => void }; /** The words of the button for the same. */ bigSay: string; /** What stands on the picture, at its right end. */ children?: React.ReactNode; s: MediaStream; /** It is one's own screen. */ own?: boolean; of: string; marks: Marks; say?: (m: Mark) => void; note: string; can?: string; /** A double click while it is only looked at. */ onBig?: () => void }) {
  const vid = useRef<HTMLVideoElement>(null), box = useRef<HTMLDivElement>(null), pic = useRef<HTMLCanvasElement>(null);
  const held = useRef<{ i: number; from: [number, number]; at: [number, number]; q: [number, number][]; on: boolean } | null>(null);
  const timer = useRef(0);
  useCalm(vid, s, own);
  const rect = () => { const v = vid.current!, b = box.current!; return fitted(v.videoWidth, v.videoHeight, b.clientWidth, b.clientHeight); };
  // drawn only while there is something to draw
  useEffect(() => {
    const c = pic.current!, x = c.getContext('2d')!;
    let id = 0;
    const paint = () => {
      const now = performance.now(), l = marks.on(of, now), b = box.current;
      id = 0;
      if (!b) return;
      const k = devicePixelRatio, w = Math.round(b.clientWidth * k), h = Math.round(b.clientHeight * k);
      if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
      x.setTransform(k, 0, 0, k, 0, 0);
      x.clearRect(0, 0, w, h);
      const r = rect();
      l.forEach(d => draw(x, d, r, now));
      if (l.length) id = requestAnimationFrame(paint);
    };
    const wake = () => { if (!id) id = requestAnimationFrame(paint); };
    marks.wake = wake;
    wake();
    return () => { cancelAnimationFrame(id); if (marks.wake === wake) marks.wake = () => {}; };
  }, [marks, of, s]);
  useEffect(() => () => clearInterval(timer.current), []);

  const at = (e: { clientX: number; clientY: number }): [number, number] | null => {
    const b = box.current!.getBoundingClientRect(), r = rect();
    const x = (e.clientX - b.left - r.x) / r.w, y = (e.clientY - b.top - r.y) / r.h;
    return x < 0 || y < 0 || x > 1 || y > 1 ? null : [Math.round(x * 1e4) / 1e4, Math.round(y * 1e4) / 1e4];
  };
  const flush = (end = false) => { const h = held.current; if (h?.on && (h.q.length || end)) say!({ i: h.i, of, p: h.q.splice(0), end }); };
  const down = (e: React.PointerEvent) => {
    const p = at(e);
    if (!can || !say || e.button || !p) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    held.current = { i: Math.floor(Math.random() * 2 ** 40), from: [e.clientX, e.clientY], at: p, q: [p], on: false };
    // a few pieces a second are enough, and the line stays while it is held still
    timer.current = window.setInterval(() => { const h = held.current; if (h?.on && !h.q.length) h.q.push(h.at); flush(); }, 60);
  };
  const move = (e: React.PointerEvent) => {
    const h = held.current;
    if (!h) return;
    if (!h.on && Math.hypot(e.clientX - h.from[0], e.clientY - h.from[1]) < 5) return;
    h.on = true;
    const all = e.nativeEvent.getCoalescedEvents?.() ?? [];
    for (const x of all.length ? all : [e]) { const p = at(x); if (p) { h.at = p; h.q.push(p); } }
    if (h.q.length > 48) flush();
  };
  const up = () => {
    const h = held.current;
    if (!h) return;
    clearInterval(timer.current);
    if (h.on) flush(true); else say!({ i: h.i, of, p: [h.at], ping: true, end: true });
    held.current = null;
  };
  return (
    <div ref={box} className={'scr' + (can && say ? ' can' : '')} onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up} onDoubleClick={() => { if (!can) onBig?.(); }}>
      <video ref={vid} muted autoPlay playsInline disablePictureInPicture />
      <canvas ref={pic} aria-hidden />
      {onBig && <button type="button" className="ib scrbig" title={bigSay} aria-label={bigSay} onPointerDown={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()} onClick={onBig}><Ic n="full" size={16} /></button>}
      {leave && <button type="button" className="scroff" onPointerDown={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()} onClick={leave.go}><Ic n="x" size={14} />{leave.say}</button>}
      {children && <div className="shvol" onPointerDown={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()}>{children}</div>}
      <small>{note}{can && say && <i>{can}</i>}</small>
    </div>
  );
}
