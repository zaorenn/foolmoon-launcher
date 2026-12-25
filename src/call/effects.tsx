// What drifts over a card while somebody looks at it: snow, petals, sparks… Drawn with a few elements the compositor moves by itself.
// It plays once for some ten seconds, and again when the pointer comes to the card, so an open chat costs nothing.
import { useEffect, useRef, useState } from 'react';
import './effects.css';

const MANY: Record<string, number> = { snow: 18, petals: 12, sparks: 16, fireflies: 12, bubbles: 12, rain: 22, hearts: 11, confetti: 20, aurora: 3, shooting: 5, moons: 12, lanterns: 9, stardust: 24 };
/** The ones everybody has; the others come with the phases of one's moon (tags.tsx). */
export const EFFECTS = Object.keys(MANY).slice(0, 10);
/** Always the same scatter for the same place, so nothing jumps when the card is drawn anew. */
const at = (i: number, k: number) => { const x = Math.sin(i * 127.1 + k * 311.7) * 43758.5453; return x - Math.floor(x); };

export function Effect({ kind }: { kind?: string }) {
  const box = useRef<HTMLSpanElement>(null), [turn, setTurn] = useState(0), last = useRef(0);
  useEffect(() => {
    const card = box.current?.parentElement;
    last.current = performance.now();
    const again = () => { if (performance.now() - last.current > 11_000) { last.current = performance.now(); setTurn(n => n + 1); } };
    card?.addEventListener('pointerenter', again);
    return () => card?.removeEventListener('pointerenter', again);
  }, [kind]);
  const n = MANY[kind ?? ''];
  if (!n) return null;
  return <span ref={box} className={'fx ' + kind} aria-hidden="true">{Array.from({ length: n }, (_, i) => <i key={turn + '.' + i} style={{ ['--x' as string]: `${((i + at(i, 1)) / n * 100).toFixed(1)}%`, ['--y' as string]: `${(at(i, 2) * 100).toFixed(1)}%`, ['--s' as string]: (0.6 + at(i, 3) * 0.8).toFixed(2), ['--w' as string]: `${(at(i, 4) * 60 - 30).toFixed(0)}px`, ['--d' as string]: `${(at(i, 5) * 3.6).toFixed(2)}s`, ['--c' as string]: Math.floor(at(i, 6) * 5) * 72 }} />)}</span>;
}
