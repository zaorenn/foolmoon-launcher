// The practice step of the setup: a little desktop on which four things FoolMoon does are done by hand. Nothing of it is real: no
// file, no window and no song of this PC is touched. The sum and the unit in its search are worked out by the launcher's own code.
import { useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { Ic } from '../ui/icons';
import { Logo } from '../ui/logo';
import { calc } from '../launcher/calc';
import { convert } from '../launcher/convert';
import { decoClass, dressVars, paleNotch, springOf } from '../ui/ndress';
import type { Look } from '../ui/look';
import type { TEXT } from '../i18n/onboarding/main';
import { Rise, Tries, type L2, type Say } from './parts';

const done = [false, false, false, false];
/** How much of the four was done, 0…1: the star is that large. */
export const practised = () => done.filter(Boolean).length / 4;
type At = { x: number; y: number };

/** Follows a hold of the pointer until it is let go; the arrow keys do the same in steps. */
function pull(e: React.PointerEvent, move: (dx: number, dy: number) => void, end: (dx: number, dy: number, moved: boolean) => void) {
  if (e.button !== 0) return;
  e.preventDefault();
  const x = e.clientX, y = e.clientY, el = e.currentTarget as HTMLElement;
  let moved = false;
  el.setPointerCapture(e.pointerId);
  const m = (ev: PointerEvent) => { moved ||= Math.hypot(ev.clientX - x, ev.clientY - y) > 4; if (moved) move(ev.clientX - x, ev.clientY - y); };
  const u = (ev: PointerEvent) => { el.removeEventListener('pointermove', m); el.removeEventListener('pointerup', u); el.removeEventListener('pointercancel', u); end(ev.clientX - x, ev.clientY - y, moved); };
  el.addEventListener('pointermove', m); el.addEventListener('pointerup', u); el.addEventListener('pointercancel', u);
}

export function Tricks({ T, L, say, look, grew }: { T: (typeof TEXT)['tr']; L: L2; say: Say; look: Look; grew: (k: number) => void }) {
  const desk = useRef<HTMLDivElement>(null);
  const [, again] = useState(0);
  const [file, setFile] = useState<At | null>(null), [held, setHeld] = useState(done[0]);
  const [win, setWin] = useState<At | null>(null), [side, setSide] = useState<'' | 'l' | 'r'>(''), [near, setNear] = useState<'' | 'l' | 'r'>('');
  const [line, setLine] = useState<At | null>(null), [out, setOut] = useState<At | null>(null);
  const [q, setQ] = useState('');
  const [more, setMore] = useState(-1);
  const tick = (n: number) => { if (done[n]) return; done[n] = true; again(v => v + 1); grew(practised()); say(done.every(Boolean) ? T.allDone : T.saidStep[n], done.every(Boolean) ? 'star' : 'check'); };

  const box = () => desk.current!.getBoundingClientRect();
  const onShelf = (e: At) => { const b = box(), x = 26 + 32 + e.x, y = 74 + 34 + e.y; return Math.abs(x - b.width / 2) < 170 && y < 130; };
  const dragFile = (e: React.PointerEvent) => pull(e, (x, y) => setFile({ x, y }), (x, y, moved) => { setFile(null); if (moved && onShelf({ x, y })) { setHeld(true); tick(0); } });
  const sideOf = (x: number): '' | 'l' | 'r' => { const b = box(), left = b.width - 236 - 30 + x; return left < 6 ? 'l' : left + 236 > b.width - 6 ? 'r' : ''; };
  const dragWin = (e: React.PointerEvent) => { if (side) { setSide(''); return; } pull(e, (x, y) => { setWin({ x, y }); setNear(sideOf(x)); }, x => { const s = sideOf(x); setNear(''); setWin(null); if (s) { setSide(s); tick(1); } }); };
  const dragLine = (e: React.PointerEvent) => pull(e, (x, y) => setLine({ x, y }), (x, y) => { setLine(null); if (y > 54) { const b = box(); setOut({ x: Math.min(b.width / 2 - 110, Math.max(-b.width / 2 + 110, x)), y: Math.min(b.height - 110, y) }); tick(2); } });

  const sum = q.trim() ? calc(q.replace(/×/g, '*').replace(/÷/g, '/'), L) : null, unit = sum === null && q.trim() ? convert(q, L) : null;
  const answer = sum !== null ? sum.toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US', { maximumFractionDigits: 6 }) : unit ? (unit.unit && unit.value === null ? unit.unit : `${unit.value?.toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US', { maximumFractionDigits: 3 })} ${unit.unit}`) : '';
  const asked = (v: string) => { setQ(v); const s = v.trim() ? calc(v.replace(/×/g, '*').replace(/÷/g, '/'), L) ?? convert(v, L) : null; if (s !== null) tick(3); };

  const shelf = !!file, kind = look.notch === 'minimal' ? 'pill' : look.notch, r = Math.min(24, look.notchRadius || 18);
  return (
    <>
      <Rise text={T.tricksT} /><p className="sub">{T.tricksS}</p>
      <div className="ob-play">
        <div className="desk" ref={desk} role="group" aria-label={T.deskName}>
          <i className="desk-sun" />
          {near && <i className={'desk-snap ' + near} />}
          <motion.div className={'nl-pill dn m-' + kind} initial={false} animate={{ width: shelf ? 320 : 210, height: shelf ? 104 : 30, borderRadius: `0 0 ${r}px ${r}px` }} transition={springOf(look)}
            style={{ ...dressVars(look, paleNotch(look)), ...(kind === 'pill' && look.notchColor ? { background: look.notchColor } : {}) }}>
            <i className={decoClass(look)} />
            {shelf ? <span className={'dn-shelf' + (onShelf(file) ? ' near' : '')}><Ic n="down" sw={2} size={16} />{T.shelf}</span>
              : <span className="dn-row">{held && <em title={T.held}><Ic n="image" sw={2} size={11} />1</em>}{!out && <button type="button" className="dn-line" title={T.tLyric} style={line ? { transform: `translate(${line.x}px,${line.y}px) scale(${1 + Math.min(0.5, Math.max(0, line.y) / 200)})` } : undefined} onPointerDown={dragLine} onKeyDown={e => { if (e.key === 'ArrowDown') { e.preventDefault(); setOut({ x: 0, y: 90 }); tick(2); } }}>{T.lyric}</button>}{out && <span className="dn-eq"><i /><i /><i /></span>}</span>}
          </motion.div>
          {out && <button type="button" className="desk-line" title={T.lyric} style={{ left: `calc(50% + ${out.x}px)`, top: out.y + 14 }} onPointerDown={e => { const o = out; pull(e, (x, y) => setOut({ x: o.x + x, y: Math.max(0, o.y + y) }), (_x, _y, moved) => { if (!moved || o.y + _y < 24) setOut(null); }); }}>{T.lyric}</button>}
          {!held && <button type="button" className={'desk-file' + (file ? ' held' : '')} style={file ? { transform: `translate(${file.x}px,${file.y}px) rotate(-4deg)` } : undefined} onPointerDown={dragFile} onKeyDown={e => { if (e.key === 'ArrowUp') { e.preventDefault(); setHeld(true); tick(0); } }}><i><Ic n="image" sw={1.8} size={20} /></i>{T.file}</button>}
          <div className={'desk-win' + (side ? ' ' + side : '')} style={win ? { transform: `translate(${win.x}px,${win.y}px)`, transition: 'none' } : undefined}>
            <button type="button" className="desk-bar" title={T.tSnap} onPointerDown={dragWin} onKeyDown={e => { const k = e.key === 'ArrowLeft' ? 'l' : e.key === 'ArrowRight' ? 'r' : ''; if (k) { e.preventDefault(); setSide(k); tick(1); } }}><Ic n="doc" sw={2} size={12} />{T.winName}</button>
            <ul>{T.winLines.map(l => <li key={l}>{l}</li>)}</ul>
          </div>
          <div className="desk-find">
            <AnimatePresence>{answer && <motion.output initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }}><Ic n="check" sw={2.4} size={12} /><b>{answer}</b></motion.output>}</AnimatePresence>
            <label><Logo size={17} /><input value={q} placeholder={T.ask} aria-label={T.tFind} spellCheck={false} onChange={e => asked(e.target.value)} /></label>
          </div>
        </div>
        <Tries list={[T.tFile, T.tSnap, T.tLyric, T.tFind]} done={done} />
      </div>
      <h3>{T.restT}</h3>
      <div className="rest">{T.rest.map(([icon, name], n) => <button key={name} type="button" className={more === n ? 'on' : ''} aria-expanded={more === n} onClick={() => setMore(more === n ? -1 : n)} onPointerEnter={() => setMore(n)}><Ic n={icon} sw={1.9} size={14} />{name}</button>)}</div>
      <p className="rest-says" aria-live="polite">{T.rest[more]?.[2]}</p>
    </>
  );
}
