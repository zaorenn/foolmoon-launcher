import { useEffect, useRef, useState } from 'react';

/** How long the button is held for what cannot be taken back. */
const LONG = 1000;

/** A yes that is pressed and held, with the mouse, Enter or the space bar; a ring fills meanwhile. Let go early it says how. */
export function Hold({ name, how, onDone }: { name: string; how: string; onDone: () => void }) {
  const [held, setHeld] = useState(false), [short, setShort] = useState(false);
  const timer = useRef(0), done = useRef(onDone);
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
  useEffect(() => () => clearTimeout(timer.current), []);
  return (
    <button className={'ok hold' + (held ? ' held' : '')} aria-label={`${name}. ${how}`}
      onPointerDown={e => { if (e.button === 0) start(); }} onPointerUp={stop} onPointerLeave={stop} onPointerCancel={stop} onBlur={stop}
      onKeyDown={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); if (!e.repeat) start(); } }}
      onKeyUp={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); stop(); } }}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6" /><circle className="fill" cx="8" cy="8" r="6" pathLength={1} /></svg>
      {short || held ? how : name}
    </button>
  );
}
