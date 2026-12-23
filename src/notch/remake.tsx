// The shelf's files as something else: a photo as JPG, pictures as one PDF, a film as a GIF or only
// its sound (src-tauri/src/remake). What was made lands on the shelf beside them.
import { useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { lang } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { cue } from '../ui/sound';
import { TEXT } from '../i18n/notch/remake';
import './remake.css';

const T = TEXT[lang()];

/** What the files can be made into; empty while there is nothing sensible. */
export function useWays(paths: string[]) {
  const [ways, setWays] = useState<string[]>([]);
  const key = paths.join('|');
  useEffect(() => {
    let live = true;
    if (!key) { setWays([]); return; }
    invoke<string[] | null>('remake_ways', { paths }).then(w => { if (live) setWays(w ?? []); }, () => { if (live) setWays([]); });
    return () => { live = false; };
  }, [key]);
  return ways;
}

export function Remake({ paths, name, all }: { paths: string[]; /** The one file it is about, when it is one of several. */ name?: string; all?: () => void }) {
  const ways = useWays(paths);
  const [busy, setBusy] = useState('');
  const [at, setAt] = useState(0);
  const [end, setEnd] = useState<{ ok: boolean; t: string } | null>(null);
  const gone = useRef(0);
  useEffect(() => {
    const off = listen<number>('remake', e => setAt(e.payload));
    return () => { off.then(f => f()); clearTimeout(gone.current); };
  }, []);
  const make = (way: string) => {
    setBusy(way); setAt(0); setEnd(null);
    invoke<string[]>('remake', { paths, way }).then(
      made => { cue('drop'); setEnd({ ok: true, t: T.made(made.length) }); },
      e => setEnd({ ok: false, t: String(e) }),
    ).finally(() => { setBusy(''); clearTimeout(gone.current); gone.current = window.setTimeout(() => setEnd(null), 3200); });
  };
  if (!ways.length && !busy && !end) return null;
  return (
    <motion.div className="rmk" layout="position" initial={{ opacity: 0, y: -6 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.18 }}>
      <AnimatePresence mode="wait" initial={false}>
        {busy ? (
          <motion.div key="busy" className="rmk-go" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.12 }} role="progressbar" aria-valuenow={Math.round(at * 100)} aria-label={T.making(T.way[busy] ?? busy)}>
            <i style={{ transform: `scaleX(${Math.max(0.03, at)})` }} />
            <span>{T.making(T.way[busy] ?? busy)}</span>
            <button className="tb" title={T.stop} aria-label={T.stop} onClick={() => invoke('remake_stop').catch(() => {})}><Ic n="x" sw={2.2} /></button>
          </motion.div>
        ) : end ? (
          <motion.div key="end" className={'rmk-end' + (end.ok ? '' : ' bad')} role="status" initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.16 }}><Ic n={end.ok ? 'check' : 'warn'} sw={2.2} size={12} />{end.t}</motion.div>
        ) : (
          <motion.div key="ways" className="rmk-ways" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.12 }}>
            <span className="rmk-who" title={name}>{name ?? T.head(paths.length)}</span>
            {ways.map(w => <button key={w} className="sbtn" onClick={() => make(w)} title={T.tip[w]}>{T.way[w] ?? w.toUpperCase()}</button>)}
            {all && <button className="tb" title={T.all} aria-label={T.all} onClick={all}><Ic n="x" sw={2.2} /></button>}
          </motion.div>
        )}
      </AnimatePresence>
    </motion.div>
  );
}
