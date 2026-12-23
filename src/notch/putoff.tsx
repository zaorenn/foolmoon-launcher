// What else can be done with a notification: have it come back later, silence whoever sent it, or let
// them through a focus session. The rules are Rust's (src-tauri/src/notices.rs); Settings ▸ Notifications lists them.

import { useEffect, useState } from 'react';
import { lang, notices, on, type Message, type Notices } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { T as TEXT } from '../i18n/notch/putoff';
import { laters } from './smart';

const L = lang();
const T = TEXT[L];

const NONE: Notices = { quiet: [], close: [], later: [] };
export function useNotices(): Notices {
  const [n, set] = useState(NONE);
  useEffect(() => {
    const load = () => { notices.get().then(r => r && set(r), () => {}); };
    load();
    const un = on('notices', load);
    return () => { un.then(f => f()); };
  }, []);
  return n;
}

const same = (a: string, b: string) => a.trim().toLocaleLowerCase(L) === b.trim().toLocaleLowerCase(L);
const midnight = () => { const d = new Date(); d.setHours(24, 0, 0, 0); return d.getTime(); };
export const clock = (t: number) => new Date(t).toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' });
/** "14:30", or with the day when it is not today. */
export const when = (t: number) => (t < midnight() ? clock(t) : new Date(t).toLocaleDateString(L === 'tr' ? 'tr-TR' : 'en-US', { weekday: 'short' }) + ' ' + clock(t));

/** Later, quiet, close: three short rows under a notification. `gone`: it left the list by what was pressed. */
export function PutOff({ m, rules, gone }: { m: Message; rules: Notices; gone: () => void }) {
  // a person, when there is one; the app otherwise
  const [who, setWho] = useState<'from' | 'app'>(m.from && m.kind !== 'call' ? 'from' : 'app');
  const from = who === 'from' ? m.from : '';
  const rule = rules.quiet.find(r => same(r.app, m.app) && same(r.from, from));
  const near = !!m.from && rules.close.some(r => same(r.app, m.app) && same(r.from, m.from));
  const quiet = (until: number | null) => { notices.quiet(m.app, from, until).catch(() => {}); };
  return (
    <div className="iput">
      <div className="ipr" role="group" aria-label={T.later}>
        <span><Ic n="timer" sw={2} size={13} />{T.later}</span>
        {laters(new Date()).map(l => <button key={l.id} type="button" className="ichip" title={when(l.at)} onClick={() => notices.putOff(m.id, l.at).then(gone, () => {})}>{T.at[l.id]}</button>)}
      </div>
      <div className="ipr" role="group" aria-label={T.quiet}>
        <span><Ic n="belloff" sw={2} size={13} />{T.quiet}</span>
        {m.from && m.kind !== 'call' && (
          <button type="button" className="ichip own ipwho" onClick={() => setWho(w => (w === 'from' ? 'app' : 'from'))} title={T.whoTip}><b>{who === 'from' ? m.from : m.app}</b><Ic n="chevd" sw={2} size={11} /></button>
        )}
        {rule
          ? <button type="button" className="ichip go" onClick={() => quiet(null)}><Ic n="check" sw={2.2} size={12} />{rule.until ? T.until(when(rule.until)) : T.always}<Ic n="x" sw={2.2} size={11} /></button>
          : <>
            <button type="button" className="ichip" onClick={() => quiet(Date.now() + 3_600_000)}>{T.hour}</button>
            <button type="button" className="ichip" onClick={() => quiet(midnight())}>{T.today}</button>
            <button type="button" className="ichip" onClick={() => quiet(0)}>{T.always}</button>
          </>}
      </div>
      {m.from && m.reply && (
        <div className="ipr">
          <span><Ic n="star" sw={2} size={13} />{T.close}</span>
          <button type="button" className={'ichip' + (near ? ' go' : '')} aria-pressed={near} onClick={() => notices.close(m.app, m.from, !near).catch(() => {})}>{near ? T.closeOn(m.from) : T.closeOff}</button>
        </div>
      )}
    </div>
  );
}

/** What was put off: one line under the list, all of it when pressed. */
export function Waiting({ list }: { list: Notices['later'] }) {
  const [open, setOpen] = useState(false);
  if (!list.length) return null;
  return (
    <div className="iwait">
      <button type="button" className="iwh" aria-expanded={open} onClick={() => setOpen(o => !o)}><Ic n="timer" sw={2} size={13} /><b>{T.waiting(list.length)}</b><small>{T.first(when(list[0].at))}</small><Ic n="chevd" sw={2} size={12} /></button>
      {open && (
        <ul>{list.map(l => (
          <li key={l.m.id}>
            <time>{when(l.at)}</time><span><b>{l.m.from || l.m.app}</b> {l.m.text}</span>
            <button type="button" className="ib" onClick={() => notices.later(l.m.id, true)} title={T.now} aria-label={`${T.now}: ${l.m.from || l.m.app}`}><Ic n="undo" sw={2} size={12} /></button>
            <button type="button" className="ib" onClick={() => notices.later(l.m.id, false)} title={T.forget} aria-label={`${T.forget}: ${l.m.from || l.m.app}`}><Ic n="x" sw={2} size={12} /></button>
          </li>
        ))}</ul>
      )}
    </div>
  );
}
