// Settings ▸ Luna ▸ the model of Luna's own that understands what is said: which one is in use, a newer one, the one before; and, for
// whoever makes FoolMoon, bringing one and giving it to everybody.
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { dec, on } from '../ui/bridge';
import { TEXT } from '../i18n/settings/luna';

type State = { there: boolean; version: number; before: number; notes?: { tr?: string; en?: string } | null; size: number; off: boolean; busy: boolean; done: number; of: number; checked: number; err: string; maker: boolean };
const mb = (n: number) => dec(n / 1e6, 0) + ' MB';

export function LunaModel({ L, has }: { L: 'tr' | 'en'; has: boolean }) {
  const T = TEXT[L].model;
  const [s, setS] = useState<State | null>(null), [err, setErr] = useState(''), [said, setSaid] = useState(''), [sure, setSure] = useState(false);
  useEffect(() => { invoke<State>('mind_state').then(setS).catch(() => {}); const off = on<State>('luna-model', setS); return () => { off.then(f => f()); }; }, []);
  useEffect(() => { if (!sure) return; const t = setTimeout(() => setSure(false), 4000); return () => clearTimeout(t); }, [sure]);
  if (!s?.there || !has) return null;
  const run = async <R,>(cmd: string, then: (r: R) => string | void) => { setErr(''); setSaid(''); try { setSaid(then(await invoke<R>(cmd)) || ''); } catch (x) { setErr(String(x)); } };
  const look = () => run<boolean>('mind_look', n => n ? T.newer : T.newest);
  const share = () => { if (!sure) { setSure(true); return; } setSure(false); run<number>('mind_share', v => T.shared(v)); };
  const pct = s.of ? Math.min(100, Math.floor(s.done / s.of * 100)) : 0, bad = err || (s.busy ? '' : s.err);
  return (
    <section className="luna-code luna-model" aria-label={T.title}>
      <b>{T.title}</b>
      <p>{T.sub}</p>
      {s.version > 0 ? <p className="luna-has"><b>{T.version(s.version)}</b> · {mb(s.size)}{s.notes?.[L] && <><br />{s.notes[L]}</>}</p> : !s.busy && <p className="luna-has">{s.off ? T.deleted : s.checked && !s.err ? T.notYet : T.none}</p>}
      {s.busy && <div className="luna-load"><progress max={100} value={s.of ? pct : undefined} aria-label={T.title} /><small role="status">{!s.of ? T.looking : pct >= 100 ? T.checking : T.loading(mb(s.done), mb(s.of))}</small></div>}
      <span>
        <button type="button" className="btn ghost" disabled={s.busy} onClick={look}>{s.version || !s.off ? T.look : T.again}</button>
        {s.before > 0 && <button type="button" className="btn ghost" disabled={s.busy} onClick={() => run('mind_back', () => T.gone)}>{T.back(s.before)}</button>}
        {s.version > 0 && <button type="button" className="btn ghost" disabled={s.busy} onClick={() => run('mind_delete', () => {})}>{T.del}</button>}
      </span>
      {s.maker && <>
        <p>{T.makerSub}</p>
        <span>
          <button type="button" className="btn" disabled={s.busy} onClick={() => run<number | null>('mind_bring', v => v ? T.brought(v) : undefined)}>{T.bring}</button>
          {s.version > 0 && <button type="button" className="btn ghost" disabled={s.busy} onClick={share}>{sure ? T.sure(s.version) : T.share}</button>}
        </span>
      </>}
      {bad && <p className="err" role="alert">{bad}</p>}
      {said && !bad && <p className="luna-said" role="status">{said}</p>}
    </section>
  );
}
