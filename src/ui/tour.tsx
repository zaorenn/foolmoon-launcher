// A short tour of a window, shown the first time it is opened: a card beside the thing it speaks of, a few steps
// at most, gone for good with one press. Settings ▸ Guide shows any of them again, or turns them all off.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from './icons';
import { emit, lang, on } from './bridge';
import { readJSON } from './safe';
import { placed, type Box } from './tourplace';
import * as i18n from '../i18n/ui/tour';
import './tour.css';

const T = i18n.T[lang()];
export type TourId = keyof typeof i18n.T.tr.tours;
/** What each step of a tour points at. A step whose thing is not there now is passed over. */
const AT: Record<TourId, string[]> = {
  launcher: ['.lch .sbar input', '.lch .list .row', '.lch .foot .ab', '.lch .foot .fbtn'],
  clip: ['.lch .sbar input', '.lch .list', '.lch .foot .ab'],
  files: ['.lch .sbar input', '.lch .foot .ab'],
  shots: ['.lch .list', '.lch .foot .ab'],
  chat: ['.side-head .ib', '.side-head .find', '.composer'],
  call: ['.lists .plus', '.meb .mewho', '.meb .sb:last-of-type'],
  play: ['.mw nav', '.mpfind', '.mw .mpi'],
  settings: ['.set nav .find', '.set nav .steps', '.set nav [data-k="privacy"]', '.set nav [data-k="guide"]'],
};
export const TOURS = Object.keys(AT) as TourId[];

const KEY = 'fm.tours';
type Kept = Partial<Record<TourId, 'done' | 'again'>> & { off?: boolean };
const kept = () => readJSON<Kept>(localStorage.getItem(KEY), {});
const keep = (k: Kept) => localStorage.setItem(KEY, JSON.stringify({ ...kept(), ...k }));
export const toursOff = () => !!kept().off;
export const setToursOff = (off: boolean) => keep({ off });
/** Shows a tour again the next time its window is seen, at once if it is open. */
export const tourAgain = (id: TourId) => { keep({ [id]: 'again' }); emit('fm-tour', id); };
const due = (id: TourId) => { const k = kept(); return k[id] === 'again' || (!k.off && !k[id]); };

/** Whether the tour of this window is still to be shown. */
export function useTour(id: TourId): [boolean, () => void] {
  const [is, set] = useState(() => due(id));
  useEffect(() => { const un = on<string>('fm-tour', x => { if (x === id) set(true); }); return () => { un.then(f => f()); }; }, [id]);
  return [is, () => { keep({ [id]: 'done' }); set(false); }];
}

const boxOf = (e: Element): Box => { const r = e.getBoundingClientRect(); return { x: r.left, y: r.top, w: r.width, h: r.height }; };
const seen = (q: string) => { const e = document.querySelector(q); return e && e.getClientRects().length ? e : null; };

export function Tour({ id, onEnd }: { id: TourId; onEnd: () => void }) {
  const [n, setN] = useState(0);
  const [at, setAt] = useState<{ box: Box; x: number; y: number } | null>(null);
  const card = useRef<HTMLDivElement>(null);
  const words = T.tours[id].steps;
  const later = (i: number) => AT[id].findIndex((q, k) => k > i && !!seen(q));
  const end = useRef(onEnd);
  end.current = onEnd;

  useLayoutEffect(() => {
    const look = () => {
      const e = seen(AT[id][n]), c = card.current;
      if (!e) { setAt(null); return; }
      if (!c) return;
      // no room for the card (the launcher is still only its bar): nothing is drawn rather than a piece of it
      if (c.offsetHeight + 16 > innerHeight || c.offsetWidth + 16 > innerWidth) { setAt(null); return; }
      const box = boxOf(e), p = placed(box, c.offsetWidth, c.offsetHeight, innerWidth, innerHeight);
      setAt(a => (a && a.x === p.x && a.y === p.y && a.box.x === box.x && a.box.y === box.y && a.box.w === box.w && a.box.h === box.h ? a : { box, ...p }));
    };
    look();
    // what it points at may come later, move or go
    const t = setInterval(look, 300);
    addEventListener('resize', look);
    return () => { clearInterval(t); removeEventListener('resize', look); };
  }, [id, n]);

  useEffect(() => {
    // before the window's own Esc, which would close it
    const k = (e: KeyboardEvent) => { if (e.key === 'Escape' && !e.isComposing) { e.preventDefault(); e.stopImmediatePropagation(); end.current(); } };
    addEventListener('keydown', k, true);
    return () => removeEventListener('keydown', k, true);
  }, []);

  // the thing of this step is not there: on to the next that is
  const next = later(n);
  useEffect(() => {
    if (at) return;
    const t = setTimeout(() => { if (seen(AT[id][n])) return; const i = later(n); if (i > 0) setN(i); }, 1200);
    return () => clearTimeout(t);
  });

  const w = words[n];
  // on the page itself: the launcher keeps clear room around its content, which moved the ring and the card by that much
  return createPortal(
    <>
      {at && <i className="tour-ring" aria-hidden="true" style={{ left: at.box.x - 4, top: at.box.y - 4, width: at.box.w + 8, height: at.box.h + 8 }} />}
      <div className={'tour' + (at ? '' : ' wait')} ref={card} role="dialog" aria-label={T.tours[id].name} aria-live="polite" style={at ? { left: at.x, top: at.y } : undefined} onMouseDown={e => e.stopPropagation()}>
        <b>{w[0]}</b>
        <p>{w[1]}</p>
        <div>
          <span className="tour-dots" aria-hidden="true">{words.map((_, i) => <i key={i} className={i === n ? 'on' : ''} />)}</span>
          {next > 0 && <button type="button" className="tour-skip" onClick={onEnd}>{T.skip}</button>}
          <button type="button" className="tour-go" onClick={() => { if (next > 0) return setN(next); invoke('trophies_did', { id: 'tour' }).catch(() => {}); onEnd(); }}>{next > 0 ? T.next : <><Ic n="check" sw={2.2} size={13} />{T.done}</>}</button>
        </div>
      </div>
    </>,
    document.body,
  );
}

/** The tour of a window, if it is still to be shown and `ready` says that now is a good time. */
export function FirstTour({ id, ready = true }: { id: TourId; ready?: boolean }) {
  const [is, end] = useTour(id);
  return is && ready ? <Tour id={id} onEnd={end} /> : null;
}
