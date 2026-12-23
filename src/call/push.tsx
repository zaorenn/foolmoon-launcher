// A small push: one press opens the six of them, one more sends it. The hand that went out flies off.
import { useEffect, useRef, useState } from 'react';
import { Ic } from '../ui/icons';
import { ask, PUSH, say, T } from './parts';

export function Push({ to, name, className = 'rnd', onBad }: { to: string; name: string; className?: string; onBad?: (t: string) => void }) {
  const [open, setOpen] = useState(false);
  const [fly, setFly] = useState<{ e: string; n: number } | null>(null);
  const t = useRef(0);
  useEffect(() => () => clearTimeout(t.current), []);
  const go = (kind: string, e: string) => {
    setOpen(false);
    ask({ do: 'nudge', to, kind }).then(() => { setFly({ e, n: Date.now() }); clearTimeout(t.current); t.current = window.setTimeout(() => setFly(null), 900); }, x => onBad?.(say(x)));
  };
  return (
    <span className="push" onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false); }} onKeyDown={e => { if (e.key === 'Escape' && open) { e.stopPropagation(); setOpen(false); } }}>
      <button type="button" className={className + (open ? ' on' : '')} title={T.push} aria-label={`${T.push}: ${name}`} aria-expanded={open} onClick={() => setOpen(o => !o)}><Ic n="hand" size={className === 'rnd' ? 17 : 20} /></button>
      {open && <span className="pushes" role="group" aria-label={T.push}>{PUSH.map(([k, e], i) => <button key={k} type="button" style={{ ['--i' as string]: i }} title={T.pushes[k]} aria-label={T.pushes[k]} onClick={() => go(k, e)}>{e}</button>)}</span>}
      {fly && <i key={fly.n} className="flown" aria-hidden="true">{fly.e}</i>}
    </span>
  );
}
