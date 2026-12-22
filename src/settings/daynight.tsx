// Settings ▸ Appearance ▸ Day and night: two looks and when they change over (ui/daynight.ts).
import { useEffect, useState } from 'react';
import { on } from '../ui/bridge';
import { begin, change, hours, parse, read, slotLook, sun, write, type DayNight, type Phase, type Slot } from '../ui/daynight';
import { getLook, type Look } from '../ui/look';
import { Ic } from '../ui/icons';
import { Field, Toggle } from './field';
import { T as TEXT } from '../i18n/settings/daynight';
import './daynight.css';

/** A window drawn small, made of what the slot says. */
function Mini({ s, p, worn, words, go }: { s: Slot; p: Phase; worn: boolean; words: (typeof TEXT)['tr']; go: () => void }) {
  const t = slotLook(s).tokens;
  return (
    <button type="button" className={'dn-slot' + (worn ? ' on' : '')} aria-pressed={worn} onClick={go}>
      <span className="dn-win" style={{ background: t.canvas, color: t.ink1 }}>
        <i className="dn-bar" style={{ background: t.sunk }} /><i className="dn-row" style={{ background: t.raise }}><b style={{ background: t.accent }} /><u style={{ background: t.ink1 }} /></i>
        <i className="dn-row off"><b style={{ background: t.ink3 }} /><u style={{ background: t.ink3 }} /></i>
        <span className="dn-ic"><Ic n={p === 'day' ? 'sun' : 'moon'} sw={2} size={15} /></span>
      </span>
      <span className="dn-name"><b>{words[p]}</b><small>{worn ? words.now : words.wear}</small></span>
    </button>
  );
}

export function DayNightCard({ L, look, worn }: { L: 'tr' | 'en'; look: Look; worn: () => void }) {
  const T = TEXT[L];
  const [d, setD] = useState<DayNight>(read);
  useEffect(() => { const un = on<{ k: string; v: string }>('fm-pref', p => { if (p.k === 'daynight') setD(parse(p.v)); }); return () => { un.then(f => f()); }; }, []);
  const put = (p: Partial<DayNight>) => { const n = { ...d, ...p }; setD(n); write(n); };
  const s = sun(), [a, b] = hours(d, s);
  // the one that is on is drawn as it is now, with what was changed since it was put on
  const live = (p: Phase): Slot | null => { const x = d[p]; return x && d.worn === p ? { ...x, look: Object.fromEntries(Object.keys(x.look).map(k => [k, (look ?? getLook())[k as keyof Look]])) as Partial<Look> } : x; };
  return (
    <section className="dn" aria-label={T.title}>
      <Field title={T.title} sub={T.titleSub}><Toggle on={d.on} onChange={v => { if (v) { setD(begin(d)); worn(); } else put({ on: false }); }} /></Field>
      {d.on && <>
        <div className="dn-slots">
          {(['day', 'night'] as const).map(p => { const x = live(p); return x && <Mini key={p} p={p} s={x} worn={d.worn === p} words={T} go={() => { setD(change(d, p)); worn(); }} />; })}
        </div>
        <p className="muted dn-hint">{T.hint}</p>
        <Field title={T.when} sub={d.by === 'sun' ? (s ? T.sunAt : T.noSun)(a, b) : undefined}>
          <div className="seg">{([['sun', T.sun], ['hours', T.hours]] as const).map(([v, l]) => <button key={v} aria-pressed={d.by === v} className={d.by === v ? 'on' : ''} onClick={() => put({ by: v })}>{l}</button>)}</div>
        </Field>
        {d.by === 'hours' && <Field title={T.from}><input type="time" className="inp dn-t" aria-label={T.from} value={d.from} onChange={e => e.target.value && put({ from: e.target.value })} /></Field>}
        {d.by === 'hours' && <Field title={T.to}><input type="time" className="inp dn-t" aria-label={T.to} value={d.to} onChange={e => e.target.value && put({ to: e.target.value })} /></Field>}
        <Field title={T.windows} sub={T.windowsSub}><Toggle on={d.windows} onChange={v => put({ windows: v })} /></Field>
      </>}
    </section>
  );
}
