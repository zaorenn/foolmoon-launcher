// Small pieces of the first-run setup: words that come up out of their line, the things to try, and the small notch at the top.
import { useEffect, useRef, useState } from 'react';
import { motion } from 'motion/react';
import { Ic } from '../ui/icons';
import { decoClass, dressVars, paleNotch, springOf } from '../ui/ndress';
import { worn, type Look } from '../ui/look';

export type L2 = 'tr' | 'en';
/** What the small notch at the top says about something that just happened. */
export type Say = (words: string, icon?: string) => void;

/** A heading whose words come up out of their line, one after the other. */
export const Rise = ({ text }: { text: string }) => (
  <h2 className="rise" aria-label={text}>{text.split(' ').map((w, n) => <span key={n + w} aria-hidden="true">{n ? ' ' : ''}<span className="w"><i style={{ '--i': n } as React.CSSProperties}>{w}</i></span></span>)}</h2>
);

/** Things to try; each is ticked when it was done. */
export function Tries({ list, done }: { list: string[]; done: boolean[] }) {
  return <ul className="tries">{list.map((t, n) => <li key={t} className={done[n] ? 'ok' : ''}><i aria-hidden="true">{done[n] && <Ic n="check" sw={3} size={10} />}</i>{t}</li>)}</ul>;
}

export const Switch = ({ on, set, name, sub, off }: { on: boolean; set: (v: boolean) => void; name: string; sub?: string; off?: boolean }) => (
  <label className="row-t"><button type="button" className={'sw' + (on ? ' on' : '')} role="switch" aria-checked={on} aria-label={name} disabled={off} onClick={e => { e.currentTarget.dataset.moved = '1'; set(!on); }} /><span><b>{name}</b>{sub && <small>{sub}</small>}</span></label>
);

/**
 * The setup's own notch, in the look being made: it rests with the step's name, opens under the pointer to all the steps, and says
 * what was just done. The same three things the real one does.
 */
export function TopNotch({ look, steps, at, go, says, label }: { look: Look; steps: string[]; at: number; go: (n: number) => void; says: { words: string; icon?: string } | null; label: string }) {
  const [open, setOpen] = useState(false);
  const inner = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 150, h: 30 });
  useEffect(() => {
    const el = inner.current;
    if (!el) return;
    const fit = () => setSize({ w: Math.ceil(el.scrollWidth), h: Math.ceil(el.offsetHeight) });
    fit();
    const ro = new ResizeObserver(fit);
    ro.observe(el);
    return () => ro.disconnect();
  }, [open, says, at, steps]);
  const r = open ? 20 : Math.min(look.notchRadius || 18, 16), kind = look.notch === 'minimal' ? 'pill' : look.notch;
  return (
    <motion.div className={'nl-pill topn m-' + kind + (open ? ' open' : '')} initial={false} animate={{ width: size.w, height: size.h, borderRadius: `0 0 ${r}px ${r}px` }} transition={springOf(look)}
      style={{ ...dressVars(look, paleNotch(look)), ...(kind === 'pill' && look.notchColor ? { background: look.notchColor } : {}), ...((kind === 'glass' || kind === 'frost') && worn().tokens.light ? { color: 'var(--ink)' } : {}) }}
      onPointerEnter={() => setOpen(true)} onPointerLeave={() => setOpen(false)} onFocus={() => setOpen(true)} onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false); }}>
      <i className={decoClass(look)} />
      <div className="topn-in" ref={inner} role="group" aria-label={label}>
        {open
          ? steps.map((s, n) => <button key={s} type="button" className={n === at ? 'on' : n < at ? 'been' : ''} aria-current={n === at ? 'step' : undefined} onClick={() => { go(n); setOpen(false); }}>{s}</button>)
          : <button type="button" className="topn-now" aria-live="polite" onClick={() => setOpen(true)}>
            {says ? <><Ic n={says.icon ?? 'check'} sw={2.2} size={13} />{says.words}</> : <><svg viewBox="0 0 16 16" width="13" height="13" aria-hidden="true"><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" strokeOpacity=".3" strokeWidth="2.4" /><circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" pathLength="1" strokeDasharray={`${Math.max(0.02, (at + 1) / steps.length)} 1`} transform="rotate(-90 8 8)" /></svg>{steps[at]}</>}
          </button>}
      </div>
    </motion.div>
  );
}
