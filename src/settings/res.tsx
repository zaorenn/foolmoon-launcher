// Settings ▸ About: what FoolMoon uses of this PC right now, part by part, with a button that
// gives an engine's memory back at once, and (under Advanced) how long unused engines are kept.
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, type Settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/settings/res';

type Part = { kind: string; mb: number; cpu: number; procs: number };
type Usage = { parts: Part[]; mb: number; cpu: number };

/** Minutes that mean "keep them" (res::NEVER). */
const NEVER = 9999;

const T = i18n.T[lang()];

const UNLOADS = new Set(['model', 'dictation', 'voice']);
const ICONS: Record<string, string> = { app: 'moon', windows: 'win', model: 'chip', dictation: 'mic', voice: 'vol', services: 'box' };

const size = (mb: number) => mb >= 1024 ? `${(mb / 1024).toLocaleString(lang(), { maximumFractionDigits: 1 })} GB` : `${mb} MB`;
const pct = (c: number) => c.toLocaleString(lang(), { maximumFractionDigits: 1 });

type FieldT = (p: { title: string; sub?: string; children: React.ReactNode }) => React.ReactElement;

/** How long unused engines are kept, under Advanced. */
export function EnginesIdle({ s, save, Field }: { s: Settings; save: (n: Settings) => void; Field: FieldT }) {
  return (
    <Field title={T.idle} sub={T.idleSub}>
      <select className="sel" value={s.engines_idle || 10} onChange={e => save({ ...s, engines_idle: Number(e.target.value) })}>
        {[2, 5, 10, 30, 60].map(m => <option key={m} value={m}>{T.min(m)}</option>)}
        <option value={NEVER}>{T.never}</option>
      </select>
    </Field>
  );
}

export function ResCard({ Field }: { Field: FieldT }) {
  const [u, setU] = useState<Usage | null>(null);
  const [busy, setBusy] = useState('');
  useEffect(() => {
    let live = true;
    const look = () => invoke<Usage | null>('resources').then(v => { if (live && v) setU(v); }, () => {});
    look();
    // processor use is measured between two looks, so the second one has it
    const id = window.setInterval(() => { if (!document.hidden) look(); }, 3000);
    return () => { live = false; clearInterval(id); };
  }, []);
  const unload = (kind: string) => {
    setBusy(kind);
    invoke<boolean>('engine_unload', { kind }).finally(() => invoke<Usage | null>('resources').then(v => { if (v) setU(v); setBusy(''); }, () => setBusy('')));
  };
  const unloadIdle = () => {
    setBusy('idle');
    invoke<number>('engines_unload_idle').finally(() => invoke<Usage | null>('resources').then(v => { if (v) setU(v); setBusy(''); }, () => setBusy('')));
  };
  return (
    <>
      <Field title={T.title} sub={u ? T.now(size(u.mb), pct(u.cpu)) : undefined}>
        <button className="btn ghost sm" disabled={busy === 'idle'} onClick={unloadIdle}>{T.freeIdle}</button>
      </Field>
      {u && (
        <div className="card res" aria-live="off">
          {u.parts.map(p => (
            <div className="krow" key={p.kind}>
              <span className="ki"><Ic n={ICONS[p.kind] ?? 'dot'} sw={1.8} size={13} /></span>
              <span className="kt">{T.kinds[p.kind] ?? p.kind}</span>
              <span className="rnum">{size(p.mb)}</span>
              <span className="rnum cpu">{T.cpu(pct(p.cpu))}</span>
              {UNLOADS.has(p.kind)
                ? <button className="btn ghost sm" title={T.unloadSub} disabled={busy === p.kind} onClick={() => unload(p.kind)}>{T.unload}</button>
                : <span className="rgap" />}
            </div>
          ))}
        </div>
      )}
    </>
  );
}
