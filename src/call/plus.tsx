// What the plus beside the composer offers: a file, the look that is on, a widget of one's own, a
// quiet hour together, something for the pool.
import { useEffect, useRef, useState } from 'react';
import { myLook } from '../settings/entry';
import { Ic } from '../ui/icons';
import { encode, readDesk, readOwn, type Spec } from '../widgets/spec';
import { WidgetView } from '../widgets/view';
import { SIZES } from '../widgets/spec';
import { sit } from './gift';
import { ask, M, say, T } from './parts';

/** The widgets that can be given: one's own, and those hanging on the desktop. */
const widgets = (): Spec[] => {
  const l = [...readOwn(localStorage.getItem('fm.widgets.own')), ...readDesk(localStorage.getItem('fm.widgets')).items.map(p => p.spec)], seen = new Set<string>();
  return l.filter(x => { const k = JSON.stringify([x.name, x.layers, x.skin, x.accent]); return !seen.has(k) && !!seen.add(k); }).slice(0, 12);
};

export function Plus({ conv, off, onFile, onPool, onPoll, onLater, onBad }: { conv: string; off: boolean; onFile: () => void; onPool: () => void; onPoll: () => void; onLater: () => void; onBad: (t: string) => void }) {
  const [open, setOpen] = useState<'' | 'all' | 'widget' | 'focus'>('');
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => { setOpen(''); }, [conv]);
  const give = (kind: string, g: { name: string; code: string }) => ask({ do: 'give', conv, kind, ...g });
  const look = () => { setOpen(''); myLook().then(g => give('look', g)).catch(e => onBad(say(e))); };
  const focus = (min: number) => { setOpen(''); const until = Date.now() + min * 60_000; give('focus', { name: T.gMins(min), code: String(until) }).then(() => sit(until), e => onBad(say(e))); };
  const mine = open === 'widget' ? widgets() : [];
  const item = (icon: string, t: string, sub: string, go: () => void, first = false) => <button type="button" role="menuitem" autoFocus={first} onClick={go}><Ic n={icon} size={18} /><span><b>{t}</b><small>{sub}</small></span></button>;
  return (
    <span className="plusw" ref={box} onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setOpen(''); }} onKeyDown={e => { if (e.key === 'Escape' && open) { e.stopPropagation(); setOpen(''); box.current?.querySelector('button')?.focus(); } }}>
      <button type="button" className={'rb plus' + (open ? ' on' : '')} title={T.plus} aria-label={T.plus} aria-haspopup="menu" aria-expanded={!!open} disabled={off} onClick={() => setOpen(o => (o ? '' : 'all'))}><Ic n="plus" sw={2.4} size={15} /></button>
      {open === 'all' && <span className="pmenu" role="menu" aria-label={T.plus}>
        {item('attach', T.attach, T.attachSub, () => { setOpen(''); onFile(); }, true)}
        {item('box', T.toPool, T.toPoolSub, () => { setOpen(''); onPool(); })}
        {item('list', T.gPoll, T.plSub, () => { setOpen(''); onPoll(); })}
        {item('timer', M.later, M.laterSub, () => { setOpen(''); onLater(); })}
        {item('palette', T.giveLook, T.giveLookSub, look)}
        {item('square', T.giveWidget, T.giveWidgetSub, () => setOpen('widget'))}
        {item('note', T.giveSong, T.giveSongSub, () => { setOpen(''); ask({ do: 'give-song', conv }).catch(e => onBad(say(e))); })}
        {item('timer', T.gFocus, T.giveFocusSub, () => setOpen('focus'))}
      </span>}
      {open === 'focus' && <span className="pmenu row3" role="menu" aria-label={T.gFocus}>{[25, 50, 90].map((m, i) => <button key={m} type="button" role="menuitem" autoFocus={!i} onClick={() => focus(m)}><b>{m}</b><small>{T.gMin}</small></button>)}</span>}
      {open === 'widget' && <span className="pmenu wids" role="menu" aria-label={T.giveWidget}>
        {mine.map((x, i) => { const [w, h] = SIZES[x.size]; return <button key={i} type="button" role="menuitem" autoFocus={!i} title={x.name} aria-label={x.name} onClick={() => { setOpen(''); give('widget', { name: x.name, code: encode(x) }).catch(e => onBad(say(e))); }}><WidgetView spec={x} z={Math.min(112 / w, 76 / h)} /></button>; })}
        {!mine.length && <button type="button" role="menuitem" autoFocus className="nowid" onClick={() => setOpen('all')}>{T.noWidget}</button>}
      </span>}
    </span>
  );
}
