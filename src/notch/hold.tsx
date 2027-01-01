import { useEffect, useRef, useState } from 'react';

/** How long the button is held for what cannot be taken back. */
const LONG = 1000;

/**
 * A yes that is slid to the end. Pressed and held, with the mouse, Enter or the space bar, it slides there by itself in a second. Let go
 * early it goes back and says how.
 */
export function Hold({ name, how, onDone }: { name: string; how: string; onDone: () => void }) {
  const [held, setHeld] = useState(false), [short, setShort] = useState(false);
  const timer = useRef(0), done = useRef(onDone), from = useRef<number | null>(null), el = useRef<HTMLButtonElement>(null);
  const [at, setAt] = useState<number | null>(null);
  done.current = onDone;
  const start = () => {
    if (timer.current) return;
    setHeld(true); setShort(false);
    timer.current = window.setTimeout(() => { timer.current = 0; setHeld(false); done.current(); }, LONG);
  };
  const stop = () => {
    if (!timer.current) return;
    clearTimeout(timer.current); timer.current = 0;
    setHeld(false); setShort(true);
  };
  /** How far the knob can go. */
  const room = () => Math.max(1, (el.current?.offsetWidth ?? 0) - 28);
  const drag = (e: React.PointerEvent) => {
    if (from.current === null) return;
    const d = (e.clientX - from.current) / (el.current!.getBoundingClientRect().width / el.current!.offsetWidth);
    if (at === null && Math.abs(d) < 5) return;
    clearTimeout(timer.current); timer.current = 0; setHeld(false);
    const part = Math.min(1, Math.max(0, d / room()));
    setAt(part);
    if (part === 1) { from.current = null; done.current(); }
  };
  const drop = () => {
    if (from.current === null) return;
    from.current = null;
    if (at !== null) { setAt(null); setShort(true); } else stop();
  };
  useEffect(() => () => clearTimeout(timer.current), []);
  return (
    <button ref={el} className={'ok hold' + (held ? ' held' : '') + (at !== null ? ' drag' : '')} aria-label={`${name}. ${how}`} style={at === null ? undefined : { '--at': at } as React.CSSProperties}
      onPointerDown={e => { if (e.button === 0) { from.current = e.clientX; e.currentTarget.setPointerCapture?.(e.pointerId); start(); } }} onPointerMove={drag} onPointerUp={drop} onPointerCancel={drop} onBlur={stop}
      onKeyDown={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); if (!e.repeat) start(); } }}
      onKeyUp={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); stop(); } }}>
      <i aria-hidden="true"><svg viewBox="0 0 16 16"><path d="M6 3.5 10.5 8 6 12.5" /></svg></i>
      <span>{short || held || at !== null ? how : name}</span>
    </button>
  );
}
