// Drawing on a screenshot: an arrow, a box, a line, words, something covered, a part cut out.
// A window of its own, as large as the picture needs; nothing of it is loaded until it is opened.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import '../ui/native';
import '../ui/tokens.css';
import './mark.css';
import { mount } from '../ui/safe';
import { lang, on, shots } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { watchLook } from '../ui/look';
import { boxOf, cropOf, letter, nothing, paint, straight, INKS, type Box, type Ink, type Pt, type Shape, type Tool } from './draw';
import * as i18n from '../i18n/mark/main';

const L = lang();
const T = i18n.T[L];
const TOOLS: { id: Tool; icon: string; key: string }[] = [
  { id: 'arrow', icon: 'arrow', key: 'a' }, { id: 'box', icon: 'square', key: 'b' }, { id: 'pen', icon: 'pen', key: 'p' },
  { id: 'text', icon: 'type', key: 't' }, { id: 'hide', icon: 'hide', key: 'h' }, { id: 'crop', icon: 'crop', key: 'c' },
];
const SIZES = [3, 5, 9];

function Mark() {
  const [path, setPath] = useState('');
  const [pic, setPic] = useState<ImageBitmap | null>(null);
  const [shapes, setShapes] = useState<Shape[]>([]);
  const [undone, setUndone] = useState<Shape[]>([]);
  const [tool, setTool] = useState<Tool>('arrow');
  const [ink, setInk] = useState<Ink>('red');
  const [size, setSize] = useState(1);
  const [typing, setTyping] = useState<{ at: Pt; s: string } | null>(null);
  const [zoom, setZoom] = useState(1);
  const [room, setRoom] = useState<[number, number]>([0, 0]);
  const [note, setNote] = useState<{ s: string; bad?: boolean } | null>(null);
  const [busy, setBusy] = useState(false);
  const canvas = useRef<HTMLCanvasElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  // everything that is settled, so that only the shape being drawn is painted while the pointer moves
  const settled = useRef<HTMLCanvasElement | null>(null);
  const live = useRef<Shape | null>(null);
  const now = useRef('');
  now.current = path;

  useEffect(() => {
    const load = () => {
      shots.markPath().then(async p => {
        if (!p) return;
        try {
          const b = await createImageBitmap(new Blob([await shots.image(p)]));
          setPath(p); setShapes([]); setUndone([]); setTyping(null); setZoom(1); setNote(null);
          setPic(old => { old?.close(); return b; });
        } catch (e) { setNote({ s: String(e), bad: true }); }
      }, e => setNote({ s: String(e), bad: true }));
    };
    load();
    const u = [on('mark-open', load)];
    return () => { u.forEach(x => x.then(f => f())); };
  }, []);
  useLayoutEffect(() => {
    const el = stage.current!;
    const o = new ResizeObserver(() => setRoom([el.clientWidth, el.clientHeight]));
    o.observe(el);
    return () => o.disconnect();
  }, []);
  useEffect(() => { if (!note || note.bad) return; const id = window.setTimeout(() => setNote(null), busy ? 60_000 : 5000); return () => clearTimeout(id); }, [note, busy]);

  const [w, h] = [pic?.width ?? 1, pic?.height ?? 1];
  const cut = cropOf(shapes, w, h);
  // while cutting, all of the picture is there to cut from
  const view: Box = tool === 'crop' ? { x: 0, y: 0, w, h } : cut;
  const fit = Math.min(1 / devicePixelRatio, Math.max(0.01, (room[0] - 56) / view.w), Math.max(0.01, (room[1] - 56) / view.h));
  const k = fit * zoom;
  /** How wide the picked stroke is in the picture's own pixels: about the same on the screen for any picture. */
  const wide = Math.max(2, Math.round(SIZES[size] * Math.max(1, Math.max(w, h) / 1500)));

  /** Puts together what is settled, then the shape in hand, onto the canvas. */
  const draw = () => {
    const c = canvas.current?.getContext('2d');
    if (!c || !settled.current) return;
    c.clearRect(0, 0, w, h);
    c.drawImage(settled.current, 0, 0);
    const s = live.current;
    if (s && s.t !== 'crop') paint(c, s, shapes.length + 1);
    const frame = s?.t === 'crop' ? boxOf([s.r.x, s.r.y], [s.r.x + s.r.w, s.r.y + s.r.h]) : tool === 'crop' ? cut : null;
    if (frame && (frame.w < w || frame.h < h || s)) {
      c.save();
      c.fillStyle = 'rgb(8 6 7 / .58)';
      c.beginPath(); c.rect(0, 0, w, h); c.roundRect(frame.x, frame.y, frame.w, frame.h, 2); c.fill('evenodd');
      c.lineWidth = 1.5 / k; c.strokeStyle = '#fff'; c.strokeRect(frame.x, frame.y, frame.w, frame.h);
      c.restore();
    }
  };
  useLayoutEffect(() => {
    if (!pic || !canvas.current) return;
    const b = settled.current ??= document.createElement('canvas');
    b.width = w; b.height = h;
    const c = b.getContext('2d', { willReadFrequently: shapes.some(s => s.t === 'hide') })!;
    c.drawImage(pic, 0, 0);
    shapes.forEach((s, i) => paint(c, s, i + 1));
    draw();
  }, [pic, shapes]);
  useLayoutEffect(draw, [tool, k]);

  const add = (s: Shape) => {
    if (nothing(s, 1 / k)) return;
    setShapes(a => [...a, s]);
    setUndone([]);
    // what is left is shown the size it will be
    if (s.t === 'crop') { setTool('arrow'); setZoom(1); }
  };
  const settle = () => { if (typing) { add({ t: 'text', at: typing.at, s: typing.s, ink, w: wide }); setTyping(null); } };
  const undo = () => { if (shapes.length) { setUndone(u => [...u, shapes[shapes.length - 1]]); setShapes(shapes.slice(0, -1)); } };
  const redo = () => { if (undone.length) { setShapes([...shapes, undone[undone.length - 1]]); setUndone(undone.slice(0, -1)); } };

  const at = (e: { clientX: number; clientY: number }): Pt => {
    const r = canvas.current!.getBoundingClientRect();
    return [(e.clientX - r.left) * w / r.width, (e.clientY - r.top) * h / r.height];
  };
  const down = (e: React.PointerEvent) => {
    if (e.button || !pic) return;
    if (typing) { settle(); return; }
    const a = at(e);
    if (tool === 'text') { e.preventDefault(); setTyping({ at: [a[0], a[1] - letter(wide) * 0.6], s: '' }); return; }
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const path: Pt[] = [a];
    let frame = 0;
    const move = (m: PointerEvent) => {
      const b = m.shiftKey && tool !== 'pen' ? straight(a, at(m), tool) : at(m);
      if (tool === 'pen') {
        for (const p of m.getCoalescedEvents?.() ?? [m]) path.push(at(p));
        live.current = { t: 'pen', p: path, ink, w: wide };
      } else if (tool === 'arrow') live.current = { t: 'arrow', a, b, ink, w: wide };
      else if (tool === 'box') live.current = { t: 'box', r: boxOf(a, b), ink, w: wide };
      else live.current = { t: tool as 'hide' | 'crop', r: boxOf(a, b) };
      frame ||= requestAnimationFrame(() => { frame = 0; draw(); });
    };
    const up = () => {
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerup', up);
      el.removeEventListener('pointercancel', up);
      cancelAnimationFrame(frame);
      const s = live.current;
      live.current = null;
      if (s && !nothing(s, 1 / k)) add(s.t === 'pen' ? { ...s, p: [...s.p] } : s); else draw();
    };
    el.addEventListener('pointermove', move);
    el.addEventListener('pointerup', up);
    el.addEventListener('pointercancel', up);
  };

  /** Covers what is private on it, each part a step of its own that can be taken back. */
  const hush = async () => {
    if (!pic || busy) return;
    settle();
    setBusy(true);
    setNote({ s: T.looking });
    const from = path;
    try {
      const found = await shots.private(path);
      if (from !== now.current) return;
      const has = (r: Box) => shapes.some(s => s.t === 'hide' && s.r.x <= r.x + 1 && s.r.y <= r.y + 1 && s.r.x + s.r.w >= r.x + r.w - 1 && s.r.y + s.r.h >= r.y + r.h - 1);
      const more = found.map(([x, y, w, h]) => ({ x, y, w, h })).filter(r => !has(r)).map(r => ({ t: 'hide', r }) as Shape);
      if (more.length) { setShapes(a => [...a, ...more]); setUndone([]); }
      setNote({ s: more.length ? T.hushed(more.length) : T.nothing });
    } catch (e) { setNote({ s: String(e), bad: true }); }
    finally { setBusy(false); }
  };

  const save = async () => {
    if (!pic || busy) return;
    setBusy(true);
    const all = typing && typing.s.trim() ? [...shapes, { t: 'text', at: typing.at, s: typing.s, ink, w: wide } as Shape] : shapes;
    setTyping(null);
    setShapes(all);
    try {
      const b = document.createElement('canvas');
      b.width = w; b.height = h;
      const c = b.getContext('2d')!;
      c.drawImage(pic, 0, 0);
      all.forEach((s, i) => paint(c, s, i + 1));
      const r = cropOf(all, w, h);
      const out = document.createElement('canvas');
      out.width = r.w; out.height = r.h;
      out.getContext('2d')!.drawImage(b, -r.x, -r.y);
      const blob = await new Promise<Blob>((ok, no) => out.toBlob(x => (x ? ok(x) : no(new Error(T.failed))), 'image/png'));
      await shots.save(path, new Uint8Array(await blob.arrayBuffer()));
      setNote({ s: T.saved });
    } catch (e) { setNote({ s: String(e instanceof Error ? e.message : e), bad: true }); }
    setBusy(false);
  };

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const c = e.ctrlKey && !e.altKey;
      const is = (x: string) => e.key.toLowerCase() === x;
      if (c && (is('s') || is('c') || e.key === 'Enter')) { e.preventDefault(); save(); return; }
      if (typing) return;
      if (c && is('z') && !e.shiftKey) { e.preventDefault(); undo(); return; }
      if (c && (is('y') || (is('z') && e.shiftKey))) { e.preventDefault(); redo(); return; }
      if (c && (is('0') || is('+') || is('=') || is('-'))) { e.preventDefault(); setZoom(z => (is('0') ? 1 : Math.min(8, Math.max(1, z * (is('-') ? 0.8 : 1.25))))); return; }
      if (c || e.altKey) return;
      if (is('s')) { hush(); return; }
      const t = TOOLS.find(t => is(t.key));
      if (t) { setTool(t.id); return; }
      if (is('1') || is('2') || is('3')) setInk((['red', 'black', 'white'] as Ink[])[Number(e.key) - 1]);
      if (e.key === 'Escape') shots.markClose();
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  });
  // Ctrl and the wheel look closer; React's own wheel handler may not stop the page from zooming
  useEffect(() => {
    const el = stage.current!;
    const wheel = (e: WheelEvent) => { if (e.ctrlKey) { e.preventDefault(); setZoom(z => Math.min(8, Math.max(1, z * Math.exp(-e.deltaY / 400)))); } };
    el.addEventListener('wheel', wheel, { passive: false });
    return () => el.removeEventListener('wheel', wheel);
  }, []);

  const tip = (s: string, key: string) => `${s} (${key})`;
  const plain = tool === 'hide' || tool === 'crop';
  return (
    <div className="mk">
      <header className="mkbar">
        <div className="mktools" role="radiogroup" aria-label={T.tools}>
          {TOOLS.map(t => <button key={t.id} role="radio" aria-checked={tool === t.id} aria-label={T[t.id]} title={tip(T[t.id], t.key.toUpperCase())} className={'mkt' + (tool === t.id ? ' on' : '')} onClick={() => { settle(); setTool(t.id); }}><Ic n={t.icon} sw={1.8} size={18} /></button>)}
        </div>
        <div className={'mkinks' + (plain ? ' off' : '')} role="radiogroup" aria-label={T.ink}>
          {(Object.keys(INKS) as Ink[]).map((c, i) => <button key={c} role="radio" aria-checked={ink === c} aria-label={T[c]} title={tip(T[c], String(i + 1))} disabled={plain} className={'mkink' + (ink === c ? ' on' : '')} onClick={() => setInk(c)}><i style={{ background: INKS[c] }} /></button>)}
          <span className="mksep" />
          {SIZES.map((s, i) => <button key={s} role="radio" aria-checked={size === i} aria-label={T.sizes[i]} title={T.sizes[i]} disabled={plain} className={'mkink' + (size === i ? ' on' : '')} onClick={() => setSize(i)}><b style={{ width: 4 + i * 4, height: 4 + i * 4 }} /></button>)}
        </div>
        <button className="mkhush" aria-label={T.hush} disabled={!pic || busy} title={tip(T.hushTip, 'S')} onClick={hush}><Ic n="shield" sw={1.8} size={16} /><span>{T.hush}</span></button>
        <span className="mkgap" />
        {note && <span className={'mknote' + (note.bad ? ' bad' : '')} role="status">{note.s}</span>}
        <button className="mkt" aria-label={T.undo} title={tip(T.undo, 'Ctrl+Z')} disabled={!shapes.length} onClick={undo}><Ic n="undo" sw={1.8} size={18} /></button>
        <button className="mkt" aria-label={T.redo} title={tip(T.redo, 'Ctrl+Y')} disabled={!undone.length} onClick={redo}><Ic n="redo" sw={1.8} size={18} /></button>
        <button className="mksave" disabled={!pic || busy} title={tip(T.save, 'Ctrl+S')} onClick={save}><Ic n="check" sw={2.2} size={15} />{T.save}</button>
      </header>
      <div className={'mkstage ' + tool} ref={stage}>
        {pic && <div className="mkpic" style={{ width: view.w * k, height: view.h * k }}>
          <canvas ref={canvas} width={w} height={h} aria-label={T.picture} role="img" onPointerDown={down} style={{ width: w * k, height: h * k, left: -view.x * k, top: -view.y * k }} />
          {typing && <textarea autoFocus aria-label={T.text} value={typing.s} spellCheck={false} rows={typing.s.split('\n').length} onChange={e => setTyping({ ...typing, s: e.target.value })}
            onKeyDown={e => { if (e.key === 'Escape') { e.stopPropagation(); settle(); } if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); if (!e.nativeEvent.isComposing) settle(); } }}
            style={{ left: (typing.at[0] - view.x) * k, top: (typing.at[1] - view.y) * k, fontSize: letter(wide) * k, color: INKS[ink], width: `${Math.max(3, ...typing.s.split('\n').map(x => x.length + 1))}ch` }} />}
        </div>}
      </div>
    </div>
  );
}

watchLook();
mount(<Mark />);
