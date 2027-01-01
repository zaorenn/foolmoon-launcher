// The window is arranged while one looks at it: this stands at its right, and what is chosen changes at once beside it.
import { useEffect, useRef, useState } from 'react';
import { Ic } from '../ui/icons';
import { type Arrange, type Card, FRESH, lift, readArrange } from './arrange';
import { L, T } from './parts';
import { WORDS } from './setup';

const KEY = 'call.arrange';
export function useArrange() {
  const [arr, set] = useState(() => readArrange(localStorage.getItem(KEY)));
  return { arr, arrange: (p: Partial<Arrange>) => set(a => { const n = { ...a, ...p }; localStorage.setItem(KEY, JSON.stringify(n)); return n; }) };
}

/** A small drawing of the window with one part of it filled: x, y, width, height of each part, the last one filled. */
const Sketch = ({ parts }: { parts: [number, number, number, number][] }) => (
  <svg viewBox="0 0 60 38" aria-hidden="true">{parts.map(([x, y, w, h], i) => <rect key={i} x={x} y={y} width={w} height={h} rx={2.5} className={i === parts.length - 1 ? 'hot' : ''} />)}</svg>
);
type Pick2<V extends string> = [V, string, [number, number, number, number][]];
function Choice<V extends string>({ name, value, of, onPick }: { name: string; value: V; of: Pick2<V>[]; onPick: (v: V) => void }) {
  return (
    <section>
      <h3>{name}</h3>
      <div className="drpick" role="radiogroup" aria-label={name}>
        {of.map(([v, label, parts]) => <button key={v} role="radio" aria-checked={value === v} onClick={() => onPick(v)}><Sketch parts={parts} /><span>{label}</span></button>)}
      </div>
    </section>
  );
}

export function Dress({ arr, pieces, arrange, words, onWords, onSizes, onClose }: { arr: Arrange; pieces: boolean; arrange: (p: Partial<Arrange>) => void; words: number; onWords: (n: number) => void; onSizes: () => void; onClose: () => void }) {
  const box = useRef<HTMLElement>(null);
  useEffect(() => { const was = document.activeElement as HTMLElement | null; box.current?.focus(); return () => was?.focus?.(); }, []);
  const flip = (c: Card) => arrange({ off: arr.off.includes(c) ? arr.off.filter(x => x !== c) : [...arr.off, c] });
  return (
    <aside ref={box} className="dress isl" tabIndex={-1} role="dialog" aria-label={T.aTitle} onKeyDown={e => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); onClose(); } }}>
      <header><h2>{T.aTitle}</h2><button className="ib" title={T.close} aria-label={T.close} onClick={onClose}><Ic n="x" sw={2} size={14} /></button></header>
      <div className="drs">
        <Choice name={T.aLook} value={pieces ? 'pieces' : 'whole'} onPick={look => arrange({ look })} of={[['pieces', T.aPieces, [[2, 3, 13, 32], [47, 3, 11, 32], [18, 27, 26, 8], [18, 3, 26, 21]]], ['whole', T.aWhole, [[2, 3, 56, 32]]]]} />
        <Choice name={T.aCall} value={arr.call} onPick={call => arrange({ call })} of={[['side', T.aSide, [[40, 4, 16, 30], [4, 4, 33, 30]]], ['below', T.aBelow, [[4, 24, 52, 10], [4, 4, 52, 17]]]]} />
        <Choice name={T.aTalk} value={arr.talk} onPick={talk => arrange({ talk })} of={[['bubble', T.aBubble, [[4, 4, 28, 8], [4, 26, 22, 8], [26, 15, 30, 8]]], ['line', T.aLine, [[4, 5, 44, 4], [4, 13, 36, 4], [4, 29, 40, 4], [4, 21, 48, 4]]]]} />
        <Choice name={T.aList} value={arr.list} onPick={list => arrange({ list })} of={[['left', T.aLeft, [[22, 4, 34, 30], [4, 4, 15, 30]]], ['right', T.aRight, [[4, 4, 34, 30], [41, 4, 15, 30]]]]} />
        <Choice name={T.aRoom} value={arr.room} onPick={room => arrange({ room })} of={[['wide', T.aWide, [[4, 4, 52, 7], [4, 27, 52, 7], [4, 15.5, 52, 7]]], ['tight', T.aTight, [[4, 4, 52, 5], [4, 11, 52, 5], [4, 25, 52, 5], [4, 18, 52, 5]]]]} />
        <section>
          <h3>{T.zWords}</h3>
          <span className="seg2" role="radiogroup" aria-label={T.zWords}>{WORDS.map(n => <button key={n} role="radio" aria-checked={words === n} className={words === n ? 'on' : ''} onClick={() => onWords(n)}>{L === 'tr' ? `%${n}` : `${n}%`}</button>)}</span>
        </section>
        <section>
          <h3>{T.aCards}</h3>
          <ul>{arr.cards.map((c, i) => <li key={c}>
            <span>{T.aCard[c]}</span>
            <button className="ib" disabled={!i} title={T.aUp} aria-label={`${T.aCard[c]}: ${T.aUp}`} onClick={() => arrange({ cards: lift(arr.cards, c) })}><Ic n="up" sw={2} size={14} /></button>
            <button type="button" className="sw2" role="switch" aria-checked={!arr.off.includes(c)} aria-label={T.aCard[c]} onClick={() => flip(c)}><i /></button>
          </li>)}</ul>
        </section>
        <button className="act fit" onClick={() => { arrange(FRESH); onWords(100); onSizes(); }}>{T.zReset}</button>
      </div>
    </aside>
  );
}
