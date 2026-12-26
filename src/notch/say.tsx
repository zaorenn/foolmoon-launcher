// What an agent says, in one line in the notch: as tall as the resting notch, as wide as the sentence, lit word by word in time
// with the voice. A sentence wider than the notch may be slides along under the word being said.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Line } from './speech';
import { slideOf } from './slide';
import './say.css';

/** The word of `line` being said now, -1 before the first. One timer to the next word, not a look on every frame. */
export function useWord(line: Line | undefined): number {
  const [k, setK] = useState(-1);
  useEffect(() => {
    if (!line) return;
    if (!line.words.length) { setK(Infinity); return; }
    let id = 0;
    const tick = () => {
      const t = performance.now() - line.t0;
      let i = -1;
      while (i + 1 < line.words.length && line.words[i + 1].start_ms <= t) i++;
      setK(i);
      if (i < line.words.length - 1) id = window.setTimeout(tick, Math.max(16, line.words[i + 1].start_ms - t));
    };
    tick();
    return () => clearTimeout(id);
  }, [line]);
  return k;
}

export function SayLine({ line }: { line: Line }) {
  const k = useWord(line);
  const room = useRef<HTMLSpanElement>(null), text = useRef<HTMLSpanElement>(null);
  const [x, setX] = useState(0);
  const [long, setLong] = useState(false);
  useLayoutEffect(() => {
    const r = room.current, t = text.current;
    if (!r || !t) return;
    const put = () => {
      const w = t.querySelector<HTMLElement>('.now') ?? (k > 0 ? t.querySelector<HTMLElement>('.w:last-child') : null);
      setLong(t.scrollWidth > r.clientWidth + 1);
      setX(w ? slideOf(t.scrollWidth, r.clientWidth, w.offsetLeft, w.offsetLeft + w.offsetWidth) : 0);
    };
    put();
    // (the notch is still on its way to its new width)
    let f = 0;
    const ro = new ResizeObserver(() => { cancelAnimationFrame(f); f = requestAnimationFrame(put); });
    ro.observe(r);
    return () => { ro.disconnect(); cancelAnimationFrame(f); };
  }, [k, line]);
  const parts: React.ReactNode[] = [];
  let last = 0;
  line.words.forEach((w, i) => {
    if (w.from > last) parts.push(line.text.slice(last, w.from));
    parts.push(<span key={i} className={'w' + (i < k ? ' on' : i === k ? ' now' : '')}>{line.text.slice(w.from, w.to)}</span>);
    last = w.to;
  });
  parts.push(line.words.length ? line.text.slice(last) : <span key="all" className="w on">{line.text}</span>);
  return (
    <span className={'sayl' + (long ? ' long' : '')} ref={room}>
      <span className="sayt" ref={text} style={x ? { transform: `translateX(${-x}px)` } : undefined}>{parts}</span>
    </span>
  );
}
