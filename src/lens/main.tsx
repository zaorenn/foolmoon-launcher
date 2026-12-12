import { mount } from '../ui/safe';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import '../ui/native';
import '../ui/tokens.css';
import './lens.css';
import { lang, lens, on, type LensAction, type LensRect } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { watchLook } from '../ui/look';
import * as i18n from '../i18n/lens/main';

/*
 * Lens. The screen, frozen the moment it was called, fills this window; everything dims. Drag
 * around anything (a product, an error, a sentence in another language) and a bar comes up under
 * it: ask MoonAgent about it, take its text, translate it, search the web for it, copy it as a
 * picture or put it on the notch's shelf. Esc puts it all away.
 */

const L = lang();
const T = i18n.T[L];
/** A drag shorter than this, in either direction, is a click: nothing is picked. */
const MIN = 8;
const GAP = 12;

type Shot = { url: string; w: number; h: number };
type Box = { x: number; y: number; w: number; h: number };
type Out = { kind: 'text' | 'note' | 'error'; text: string; copied?: boolean };

const ACTS: { id: Exclude<LensAction, 'ask'>; icon: string; title: string }[] = [
  { id: 'text', icon: 'doc', title: T.text },
  { id: 'translate', icon: 'globe', title: T.translate },
  { id: 'search', icon: 'search', title: T.search },
  { id: 'copy', icon: 'copy', title: T.copy },
  { id: 'shelf', icon: 'box', title: T.shelf },
];

/** The box between two points, whichever way it was dragged. */
const span = (a: { x: number; y: number }, b: { x: number; y: number }): Box => ({ x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), w: Math.abs(a.x - b.x), h: Math.abs(a.y - b.y) });

function Lens() {
  const [shot, setShot] = useState<Shot | null>(null);
  const [box, setBox] = useState<Box | null>(null);
  const [dragging, setDragging] = useState(false);
  const [busy, setBusy] = useState<LensAction | null>(null);
  const [out, setOut] = useState<Out | null>(null);
  const [q, setQ] = useState('');
  // a question about the whole screen, asked before anything is drawn
  const [wq, setWq] = useState('');
  const [asking, setAsking] = useState(false);
  const [wErr, setWErr] = useState('');
  const from = useRef<{ x: number; y: number } | null>(null);
  const bar = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const [barAt, setBarAt] = useState<{ left: number; top: number; up: boolean } | null>(null);

  const reset = () => { setBox(null); setOut(null); setQ(''); setWq(''); setAsking(false); setWErr(''); setBusy(null); setDragging(false); from.current = null; };
  const load = () => {
    setShot(null);
    reset();
    lens.shot().then(setShot, () => lens.close());
  };
  useEffect(() => {
    load();
    const un = on('lens-new', load);
    return () => { un.then(f => f()); };
  }, []);

  const close = () => { reset(); lens.close(); };
  useEffect(() => {
    const k = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.preventDefault(); close(); } };
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  }, []);

  /** The box in the frozen screen's own pixels. */
  const rect = (b: Box): LensRect => {
    const kx = shot ? shot.w / window.innerWidth : 1;
    const ky = shot ? shot.h / window.innerHeight : 1;
    return { x: Math.round(b.x * kx), y: Math.round(b.y * ky), w: Math.round(b.w * kx), h: Math.round(b.h * ky) };
  };

  const down = (e: React.PointerEvent) => {
    if (e.button !== 0 || !shot) return;
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
    from.current = { x: e.clientX, y: e.clientY };
    setBox({ x: e.clientX, y: e.clientY, w: 0, h: 0 });
    setOut(null);
    setDragging(true);
  };
  const move = (e: React.PointerEvent) => {
    if (from.current) setBox(span(from.current, { x: e.clientX, y: e.clientY }));
  };
  const up = (e: React.PointerEvent) => {
    if (!from.current) return;
    const b = span(from.current, { x: e.clientX, y: e.clientY });
    from.current = null;
    setDragging(false);
    if (b.w < MIN || b.h < MIN) { setBox(null); return; }
    setBox(b);
    requestAnimationFrame(() => input.current?.focus());
  };

  // the bar sits under the box, or over it when there is no room below, inside the screen
  useLayoutEffect(() => {
    if (!box || dragging || !bar.current) { setBarAt(null); return; }
    const r = bar.current.getBoundingClientRect();
    const below = box.y + box.h + GAP;
    const up = below + r.height > window.innerHeight - GAP && box.y - GAP - r.height > GAP;
    const top = up ? box.y - GAP - r.height : Math.min(below, window.innerHeight - GAP - r.height);
    const left = Math.max(GAP, Math.min(box.x + box.w / 2 - r.width / 2, window.innerWidth - GAP - r.width));
    setBarAt({ left, top, up });
  }, [box, dragging, out]);

  /** The question typed before drawing goes to MoonAgent with the whole screen. */
  const askWhole = async () => {
    if (!shot || asking || !wq.trim()) return;
    setAsking(true);
    setWErr('');
    try { await lens.act('ask', { x: 0, y: 0, w: shot.w, h: shot.h }, wq); } catch (e) { setWErr(String(e)); }
    setAsking(false);
  };
  const act = async (a: LensAction) => {
    if (!box || busy) return;
    setBusy(a);
    setOut(null);
    try {
      const said = await lens.act(a, rect(box), a === 'ask' ? q : undefined);
      // the text is on the clipboard already
      if (a === 'text') setOut({ kind: 'text', text: said, copied: true });
      else if (a === 'translate') setOut({ kind: 'text', text: said });
      else if (a === 'copy') setOut({ kind: 'note', text: said || T.copied });
      else if (a === 'shelf') setOut({ kind: 'note', text: T.shelved });
      // search and ask put Lens away themselves
    } catch (e) {
      setOut({ kind: 'error', text: String(e) });
    }
    setBusy(null);
  };
  const copyOut = () => { if (out?.text) navigator.clipboard.writeText(out.text).then(() => setOut({ ...out, copied: true }), () => {}); };

  const picked = !!box && !dragging;
  return (
    <div className={'ln' + (box ? ' has' : '') + (dragging ? ' drag' : '')} onPointerDown={down} onPointerMove={move} onPointerUp={up}>
      {shot && <img className="ln-shot" src={shot.url} alt="" draggable={false} onLoad={() => lens.ready()} />}
      {!box && <div className="ln-veil" />}
      {shot && !box && (
        <div className="ln-hint" onPointerDown={e => e.stopPropagation()}>
          <div className="ln-hl">
            <Ic n="search" sw={2} size={14} />{T.hint}
            <button className="ln-esc" title={T.esc} aria-label={T.esc} onClick={close}><kbd>Esc</kbd></button>
          </div>
          <form className="ln-ask" onSubmit={e => { e.preventDefault(); askWhole(); }}>
            <Ic n="sparkle" sw={1.8} size={15} />
            <input autoFocus value={wq} onChange={e => setWq(e.target.value)} placeholder={T.askWhole} aria-label={T.askWhole} spellCheck={false} disabled={asking} />
            <button type="submit" className="ln-send" title={T.send} aria-label={T.send} disabled={asking || !wq.trim()}>{asking ? <span className="ln-spin" /> : <Ic n="send" sw={2} size={14} />}</button>
          </form>
          {wErr && <p className="ln-werr" role="alert">{wErr}</p>}
        </div>
      )}
      {box && (
        <div className={'ln-sel' + (picked ? ' set' : '')} style={{ left: box.x, top: box.y, width: box.w, height: box.h }} title={picked ? T.redraw : undefined}>
          {picked && <i className="ln-scan" />}
        </div>
      )}
      {picked && (
        <div ref={bar} className={'ln-bar' + (barAt ? ' on' : '') + (barAt?.up ? ' up' : '')} style={barAt ? { left: barAt.left, top: barAt.top } : { left: -9999, top: -9999 }} onPointerDown={e => e.stopPropagation()}>
          <form className="ln-ask" onSubmit={e => { e.preventDefault(); act('ask'); }}>
            <Ic n="sparkle" sw={1.8} size={15} />
            <input ref={input} value={q} onChange={e => setQ(e.target.value)} placeholder={T.ask} aria-label={T.ask} spellCheck={false} disabled={!!busy} />
            <button type="submit" className="ln-send" title={T.send} aria-label={T.send} disabled={!!busy}>{busy === 'ask' ? <span className="ln-spin" /> : <Ic n="send" sw={2} size={14} />}</button>
          </form>
          <div className="ln-acts">
            {ACTS.map(a => (
              <button key={a.id} className={'ln-act' + (busy === a.id ? ' busy' : '')} disabled={!!busy} onClick={() => act(a.id)}>
                {busy === a.id ? <span className="ln-spin" /> : <Ic n={a.icon} sw={1.8} size={14} />}{a.title}
              </button>
            ))}
          </div>
          {out && (
            <div className={'ln-out ' + out.kind} role={out.kind === 'error' ? 'alert' : 'status'}>
              {out.kind === 'text' ? <p>{out.text}</p> : <span>{out.text}</span>}
              {out.kind === 'text' && (out.copied ? <small className="ln-ok"><Ic n="check" sw={2} size={12} />{T.copied}</small> : <button className="ln-act" onClick={copyOut}><Ic n="copy" sw={1.8} size={13} />{T.copyAgain}</button>)}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

watchLook();
mount(<Lens />);
