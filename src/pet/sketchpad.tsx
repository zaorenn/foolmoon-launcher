// Drawing a pet by hand (sketch.ts gives it its joints). The other half of the page shows it alive while it is drawn.
import { useEffect, useMemo, useRef, useState } from 'react';
import { lang } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { useBlink } from './face';
import { PARTS, PLAIN, TRICKS, drawPet, type Recipe, type Trick } from './made';
import { BOX, PLACES, split, type Layers } from './sketch';
import * as i18n from '../i18n/pet/sketch';

const N = 560, INKS = ['#2a2430', '#ffffff', '#f7d9c4', '#f28ba0', '#e5484d', '#ff9d3c', '#ffd766', '#7fb069', '#38a9c9', '#5a6fd6', '#8f7bd6', '#8a5a3c'];
type Tool = 'pen' | 'fill' | 'rub';

/** Fills what is closed around a point, a little under the line that closes it. */
function pour(c: CanvasRenderingContext2D, x: number, y: number, ink: string) {
  const img = c.getImageData(0, 0, N, N), d = img.data, at = (Math.floor(y) * N + Math.floor(x)) * 4, was = [d[at], d[at + 1], d[at + 2], d[at + 3]], to = [1, 3, 5].map(i => parseInt(ink.slice(i, i + 2), 16));
  const near = (i: number) => (was[3] < 40 ? d[i + 3] < 130 : d[i + 3] > 130 && Math.abs(d[i] - was[0]) + Math.abs(d[i + 1] - was[1]) + Math.abs(d[i + 2] - was[2]) < 60);
  const seen = new Uint8Array(N * N), stack = [at / 4], edge: number[] = [];
  let open = false;
  while (stack.length) {
    const p = stack.pop()!;
    if (seen[p]) continue;
    if (!near(p * 4)) { edge.push(p); continue; }
    seen[p] = 1;
    const px = p % N;
    if (px === 0 || px === N - 1 || p < N || p >= N * (N - 1)) { open = true; continue; }
    stack.push(p - 1, p + 1, p - N, p + N);
  }
  // nothing closes it: the whole page would be filled
  if (open && was[3] < 40) return false;
  for (let p = 0; p < seen.length; p++) if (seen[p]) d.set([...to, 255], p * 4);
  for (const p of edge) { const a = d[p * 4 + 3] / 255; if (a < 1) d.set([...to.map((v, i) => Math.round(v * (1 - a) + d[p * 4 + i] * a)), 255], p * 4); }
  c.putImageData(img, 0, 0);
  return true;
}
function toLayers(c: CanvasRenderingContext2D): Layers {
  const out: Layers = {}, o = document.createElement('canvas');
  o.width = o.height = N;
  for (const [l, px] of split(c.getImageData(0, 0, N, N).data, N)) { o.getContext('2d')!.putImageData(new ImageData(px as Uint8ClampedArray<ArrayBuffer>, N, N), 0, 0); out[l] = o.toDataURL('image/webp', 0.9); }
  return out;
}

export function PetSketch({ keep, busy }: { keep: (name: string, recipe: Recipe, layers: Layers, bare: boolean) => void; busy: boolean }) {
  const T = i18n.T[lang()], page = useRef<HTMLCanvasElement>(null), past = useRef<ImageData[]>([]), blink = useBlink();
  const [tool, setTool] = useState<Tool>('pen'), [ink, setInk] = useState(INKS[0]), [size, setSize] = useState(9), [twin, setTwin] = useState(true), [bare, setBare] = useState(false);
  const [layers, setLayers] = useState<Layers>({}), [name, setName] = useState(''), [note, setNote] = useState(''), [r, setR] = useState<Recipe>({ ...PLAIN, eyes: 'shine', cheeks: 'blush' });
  const [act, setAct] = useState<{ trick: Trick; n: number } | null>(null), t = useRef(0), last = useRef<[number, number] | null>(null);
  const g = () => page.current!.getContext('2d', { willReadFrequently: true })!;
  const alive = () => { clearTimeout(t.current); setLayers(toLayers(g())); };
  const play = (trick: Trick) => { setAct(a => ({ trick, n: (a?.n ?? 0) + 1 })); setTimeout(() => setAct(null), 2300); };
  const back = () => { const p = past.current.pop(); if (p) { g().putImageData(p, 0, 0); alive(); } };
  useEffect(() => () => clearTimeout(t.current), []);
  const at = (e: { clientX: number; clientY: number }): [number, number] => { const b = page.current!.getBoundingClientRect(); return [(e.clientX - b.x) / b.width * N, (e.clientY - b.y) / b.height * N]; };
  // the middle of the body, 64 in the drawing's box, is where the page is folded
  const other = (x: number) => 2 * ((64 - BOX.x) / BOX.w) * N - x;
  const line = (a: [number, number], b: [number, number]) => {
    const c = g();
    c.globalCompositeOperation = tool === 'rub' ? 'destination-out' : 'source-over';
    Object.assign(c, { strokeStyle: ink, lineWidth: tool === 'rub' ? size * 2.2 : size, lineCap: 'round', lineJoin: 'round' });
    for (const f of twin ? [(x: number) => x, other] : [(x: number) => x]) { c.beginPath(); c.moveTo(f(a[0]), a[1]); c.lineTo(f(b[0]) + 0.01, b[1]); c.stroke(); }
    c.globalCompositeOperation = 'source-over';
  };
  const down = (e: React.PointerEvent) => {
    if (e.button) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    past.current.push(g().getImageData(0, 0, N, N)); if (past.current.length > 24) past.current.shift();
    setNote('');
    const p = at(e);
    if (tool === 'fill') { const ok = pour(g(), p[0], p[1], ink); if (!ok) { past.current.pop(); setNote(T.open); } else if (twin && Math.abs(other(p[0]) - p[0]) > 40) pour(g(), other(p[0]), p[1], ink); alive(); return; }
    last.current = p; line(p, p);
  };
  const move = (e: React.PointerEvent) => {
    if (!last.current) return;
    for (const s of e.nativeEvent.getCoalescedEvents?.() ?? [e.nativeEvent]) { const p = at(s), a = last.current, q: [number, number] = [a[0] + (p[0] - a[0]) * 0.55, a[1] + (p[1] - a[1]) * 0.55]; line(a, q); last.current = q; }
  };
  const up = (e: React.PointerEvent) => {
    if (!last.current) return;
    // the smoothed line trails behind the pen: it ends where the pen did
    if (e.type === 'pointerup') line(last.current, at(e));
    last.current = null; clearTimeout(t.current); t.current = window.setTimeout(alive, 60);
  };
  const some = Object.keys(layers).length > 0;
  const live = useMemo(() => (some ? drawPet(r, { id: 'drawn', layers, bare, blink, trick: act?.trick ?? '' }) : ''), [r, layers, bare, blink, act, some]);
  const pct = (v: number, from: number) => ((v - from) / BOX.w) * 100 + '%';
  return (
    <section className="petsketch" aria-label={T.title}>
      <div className="pkpage">
        <div className="pkguide" aria-hidden="true">
          <i className="mid" style={{ left: pct(30, BOX.x), top: pct(30, BOX.y), width: pct(68, 0), height: pct(82, 0) }}><b>{T.places.body}</b></i>
          {(Object.keys(PLACES) as (keyof typeof PLACES)[]).map(k => { const [a, b, c, d] = PLACES[k]; return <i key={k} className={layers[k] ? 'has' : ''} style={{ left: pct(a, BOX.x), top: pct(b, BOX.y), width: pct(c - a, 0), height: pct(d - b, 0) }}><b>{T.places[k]}</b></i>; })}
        </div>
        <canvas ref={page} width={N} height={N} aria-label={T.page} onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={up} />
      </div>
      <div className="pkside">
        <div className="pktools" role="group" aria-label={T.tools}>
          {(['pen', 'fill', 'rub'] as const).map(k => <button type="button" key={k} aria-pressed={tool === k} className={'btn ghost sm' + (tool === k ? ' on' : '')} onClick={() => setTool(k)}>{T[k]}</button>)}
          <button type="button" className={'btn ghost sm' + (twin ? ' on' : '')} aria-pressed={twin} onClick={() => setTwin(!twin)}>{T.twin}</button>
          <button type="button" className="btn ghost sm" onClick={back}><Ic n="refresh" sw={1.8} size={13} />{T.undo}</button>
        </div>
        <div className="psinks">{INKS.map(c => <button type="button" key={c} aria-label={c} aria-pressed={ink === c} style={{ background: c }} onClick={() => { setInk(c); if (tool === 'rub') setTool('pen'); }} />)}<input type="color" aria-label={T.colour} value={ink} onChange={e => setInk(e.target.value)} /></div>
        <label className="pssize"><span>{T.size}</span><input type="range" min={3} max={44} value={size} onChange={e => setSize(+e.target.value)} /></label>
        <div className="pklive">{some ? <button type="button" className="pslive" key={act?.n} aria-label={T.alive} onClick={() => play(TRICKS[Math.floor(Math.random() * TRICKS.length)])} dangerouslySetInnerHTML={{ __html: live }} /> : <p className="muted">{T.empty}</p>}</div>
        <div className="pktools" role="group" aria-label={T.face}>
          {PARTS.eyes.map(v => <button type="button" key={v} title={v} aria-pressed={!bare && r.eyes === v} className={'btn ghost sm' + (!bare && r.eyes === v ? ' on' : '')} onClick={() => { setBare(false); setR({ ...r, eyes: v }); }}>{T.eyes[v]}</button>)}
          <button type="button" aria-pressed={bare} className={'btn ghost sm' + (bare ? ' on' : '')} onClick={() => setBare(!bare)}>{T.ownFace}</button>
        </div>
        <div className="psacts"><input className="inp psname" value={name} maxLength={24} placeholder={T.name} aria-label={T.name} onChange={e => setName(e.target.value)} /><button type="button" className="btn main sm" disabled={busy || !some} onClick={() => { play('cheer'); keep(name.trim() || T.unnamed, r, layers, bare); }}>{T.save}</button></div>
        {note && <p className="muted" role="status">{note}</p>}
      </div>
    </section>
  );
}
