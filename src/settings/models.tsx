import { useEffect, useRef, useState } from 'react';
import { dec, models as M, on, pct, type Advice, type FastWay, type ModelFit, type ModelInfo, type ModelPull } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { Toggle } from './field';
import './models.css';
import * as i18n from '../i18n/settings/models';

const TEXT = i18n.TEXT;

type Pull = { status: string; pct: number; done: number; total: number; err?: string };
const gb = (b: number) => dec(b / 1e9, b >= 1e10 ? 0 : 1);

/** Hardware-aware model suggestions with one-click downloads through FoolMoon's own engine. */
export function ModelAdvice({ L, current, provider, fast, onFast, vision, onUse, compact }: { L: 'tr' | 'en'; current: string; /** Who runs the chosen model. */ provider?: string; /** Fast writing is on; called once it was changed. */ fast?: boolean; onFast?: () => void; vision: string; onUse: (id: string, role: 'agent' | 'vision', source: string) => void; compact?: boolean }) {
  const T = TEXT[L];
  const [a, setA] = useState<Advice | null>(null);
  const [pulls, setPulls] = useState<Record<string, Pull>>({});
  const [all, setAll] = useState(false);
  const [sure, setSure] = useState('');
  const [ask, setAsk] = useState(false);
  const [moving, setMoving] = useState(false);
  const onUseRef = useRef(onUse);
  onUseRef.current = onUse;
  const aRef = useRef<Advice | null>(null);
  aRef.current = a;
  const load = () => M.advice().then(setA);
  const settle = (id: string, status: 'paused' | 'error', err?: string) =>
    setPulls(o => ({ ...o, [id]: { ...(o[id] ?? { pct: 0, done: 0, total: 0 }), status, err } }));
  useEffect(() => {
    load();
    // The events, not the call, tell how a download ends: the page may have been reopened since it started.
    const u = on<ModelPull & { error?: string }>('model-pull', p => {
      if (p.status === 'success') {
        setPulls(o => { const n = { ...o }; delete n[p.id]; return n; });
        if (p.id !== 'engine') {
          const role = aRef.current?.models.find(x => x.model.id === p.id)?.model.role ?? 'agent';
          onUseRef.current(p.id, role, 'foolmoon');
        }
        load();
      } else if (p.status === 'cancelled') settle(p.id, 'paused');
      else if (p.status === 'error') settle(p.id, 'error', p.error);
      else setPulls(o => {
        const prev = o[p.id];
        return { ...o, [p.id]: { status: p.status, pct: p.pct < 0 ? prev?.pct ?? 0 : p.pct, done: p.done || prev?.done || 0, total: p.total || prev?.total || 0 } };
      });
    });
    return () => { u.then(f => f()); };
  }, []);
  // A download started in another window (setup or Settings) shows up here too.
  // downloads that were running before this page opened
  const running = (a?.pulling ?? []).join(',');
  useEffect(() => { const ids = (a?.pulling ?? []).filter(id => !pulls[id]); if (ids.length) setPulls(o => ({ ...o, ...Object.fromEntries(ids.map(id => [id, { status: 'starting', pct: 0, done: 0, total: 0 }])) })); }, [running]); // eslint-disable-line react-hooks/exhaustive-deps

  const pull = (m: { id: string }) => {
    setPulls(o => ({ ...o, [m.id]: { status: 'starting', pct: 0, done: 0, total: 0 } }));
    // Errors before the download starts ("already downloading", no room) come only from the call.
    (m.id === 'engine' ? M.getEngine() : M.pull(m.id)).catch(e => { const msg = String(e); settle(m.id, msg === 'cancelled' ? 'paused' : 'error', msg); });
  };
  /** What went wrong deleting or moving models, shown with the download errors until the next try. */
  const note = (k: '_remove' | '_move' | '_fast', err?: string) => setPulls(o => { const n = { ...o }; if (err) n[k] = { status: 'error', pct: 0, done: 0, total: 0, err }; else delete n[k]; return n; });
  const remove = (id: string) => {
    if (sure !== id) { setSure(id); setTimeout(() => setSure(s => (s === id ? '' : s)), 2500); return; }
    setSure('');
    note('_remove');
    // a model file another program holds open is not deleted: that is said, not passed over
    M.remove(id).then(() => { setPulls(o => { const n = { ...o }; delete n[id]; return n; }); load(); }, e => { note('_remove', String(e)); load(); });
  };
  const move = () => { setMoving(true); note('_move'); M.move().then(() => { setMoving(false); load(); }, e => { setMoving(false); note('_move', String(e)); }); };

  const setFast = (id: string, want: boolean, way: FastWay) => {
    setAsk(false);
    note('_fast');
    if (want && way === 'get') setPulls(o => ({ ...o, [id]: { status: 'starting', pct: 0, done: 0, total: 0 } }));
    // how a download ends is told by its events; the setting itself is kept at once
    M.fast(id, want).then(() => { if (want && way === 'ready' && provider !== 'foolmoon') onUse(id, 'agent', 'foolmoon'); }, e => { const msg = String(e); if (way === 'get' && want) settle(id, msg === 'cancelled' ? 'paused' : 'error', msg); else note('_fast', msg); }).then(load);
    setTimeout(() => onFast?.(), 300);
  };

  if (!a) return <div className="adv skel" aria-busy="true"><span className="spin" /></div>;
  const mb = (n: number) => Math.round(n / 1024);
  const byId = (id: string) => a.models.find(x => x.model.id === id);
  // the model fast writing is about: the chosen one, or the first that is here
  const run = current || a.models.find(x => x.source === 'foolmoon' && x.model.role === 'agent')?.model.id || '';
  const way: FastWay = byId(run)?.fast ?? (a.lm?.find(x => x.id === run)?.fast ? 'ready' : 'none');
  const fastGb = byId(run)?.fast_gb ?? 0;
  const agentSees = !!a.models.find(x => x.model.id === current)?.model.sees || /qwen3\.5|vl|vision|gemma3|llava/i.test(current);
  const busy = Object.values(pulls).some(p => !['error', 'paused'].includes(p.status));
  const errors = Object.entries(pulls).filter(([, p]) => p.status === 'error' && p.err).map(([, p]) => p.err!);

  // Plain functions, not components made inside this one: those would be a new kind of
  // component on every progress tick, so their buttons were rebuilt (and lost hover and focus).
  const going = (id: string, p: Pull, small?: boolean) => (
    <span className={'pwrap' + (small ? ' sm' : '')}>
      {!small && <span className="plabel2">{T.phase[p.status] ?? T.phase.model}</span>}
      <span className="pbar"><i style={{ width: `${Math.max(2, Math.round(p.pct * 100))}%` }} /></span>
      {!small && <small>{p.total ? `${gb(p.done)} / ${gb(p.total)} GB` : pct(Math.round(p.pct * 100))}</small>}
      <button className="x" title={T.cancel} aria-label={T.cancel} onClick={e => { if (e.detail < 2) M.cancel(id); }}><Ic n="x" sw={2.2} size={11} /></button>
    </span>
  );
  /** The right end of a card or row: progress, the action, or what went wrong. */
  const action = (x: Advice['models'][number], small?: boolean) => {
    const m = x.model, p = pulls[m.id];
    const used = m.role === 'agent' ? current === m.id : vision === m.id;
    // stopped part way, here or before Settings was opened: go on, or delete what came
    const left = !x.installed && !!x.partial;
    const discard = (left || p?.status === 'paused') && <button className={'x del' + (sure === m.id ? ' sure' : '')} title={sure === m.id ? T.sure : T.discard} aria-label={sure === m.id ? T.sure : T.discard} onClick={() => remove(m.id)}>{sure === m.id ? <span>{T.sure}</span> : <Ic n="trash" sw={1.8} size={12} />}</button>;
    if (p && (p.status === 'error' || p.status === 'paused')) {
      return <><button className={'btn sm' + (small ? ' ghost' : '')} onClick={() => pull(m)} title={p.status === 'paused' ? T.paused : p.err}><Ic n="refresh" sw={2} size={12} />{p.status === 'paused' ? T.resume : T.retry}</button>{discard}</>;
    }
    if (!p && left) {
      return <><button className={'btn sm' + (small ? ' ghost' : '')} onClick={() => pull(m)} title={T.partial(gb(x.partial!))}><Ic n="down" sw={2} size={13} />{T.resume}</button>{discard}</>;
    }
    if (p) return going(m.id, p, small);
    if (x.installed) {
      return <>
        {used ? <span className="inuse"><Ic n="check" sw={2.2} size={12} />{T.inUse}</span> : <button className={'btn sm' + (small ? ' ghost' : '')} onClick={() => onUse(m.id, m.role, x.source || 'foolmoon')}>{T.use}</button>}
        {small && x.source === 'foolmoon' && <button className={'x del' + (sure === m.id ? ' sure' : '')} title={sure === m.id ? T.sure : T.remove} aria-label={T.remove} onClick={() => remove(m.id)}>{sure === m.id ? <span>{T.sure}</span> : <Ic n="trash" sw={1.8} size={13} />}</button>}
      </>;
    }
    return <button className={'btn sm' + (small ? ' ghost' : '')} disabled={!!pulls[m.id] && !['error', 'paused'].includes(pulls[m.id].status) || (small && x.fit === 'no')} onClick={() => pull(m)}><Ic n="down" sw={2} size={13} />{T.get}</button>;
  };

  const card = (id: string, role: 'agent' | 'vision') => {
    const x = byId(id);
    if (!x) return null;
    const m = x.model;
    const used = role === 'agent' ? current === m.id : vision === m.id;
    return (
      <div className={'mcard ' + role + (used ? ' used' : '') + (pulls[m.id] ? ' pulling' : '')}>
        <div className="mch">
          <span className="mci"><Ic n={role === 'agent' ? 'sparkle' : 'eye'} size={16} /></span>
          <div className="mct"><small>{role === 'agent' ? T.agent : T.vision}</small><b>{m.name}</b></div>
          <span className="mmeta size">{dec(m.size_gb, 1)} GB</span>
        </div>
        {!compact && <p>{L === 'tr' ? m.tr : m.en}</p>}
        <div className="mcf">
          {!pulls[m.id] && <><span className={'fit ' + x.fit}><i />{T.fit[x.fit]}</span><span className="sp" /></>}
          {action(x)}
        </div>
      </div>
    );
  };

  return (
    <div className={'adv' + (compact ? ' compact' : '')}>
      <div className="advhead">
        <b>{T.title}</b>
        <span className="pcinfo">
          <span><Ic n="chip" size={13} />{a.pc.gpu ? `${a.pc.gpu}, ${mb(a.pc.vram_mb)} GB ${T.vram}` : T.noGpu}</span>
          <span>{mb(a.pc.ram_mb)} GB {T.ram}</span>
          {!compact && <span>{a.pc.cores} {T.cores}</span>}
        </span>
      </div>
      <div className="mcards">{card(a.agent, 'agent')}{card(a.vision, 'vision')}</div>
      {errors.map(e => <p className="note bad" key={e}><Ic n="alert" sw={2} size={13} />{e}</p>)}
      {!compact && (
        <div className="mwhere">
          <Ic n="folder" sw={1.8} size={13} />
          <span className="muted">{T.where}</span>
          <span className="mono" title={a.dir}>{a.dir}</span>
          <span className="muted">· {gb(a.free)} GB {T.free}</span>
          <span className="sp" />
          <button className="link" disabled={busy || moving} onClick={move}>{moving ? T.moving : T.move}</button>
        </div>
      )}
      {!compact && onFast && (
        <div className="fastw">
          <div className="lmhead">
            <div><b>{T.fast}</b><p className="muted note">{way === 'none' && !fast ? T.fastNone : T.fastSub}</p></div><span className="sp" />
            {pulls[run] && !['error', 'paused'].includes(pulls[run].status) ? going(run, pulls[run], true) : (way !== 'none' || fast) && <Toggle label={T.fast} on={!!fast} onChange={v => (v ? setAsk(true) : setFast(run, false, way))} />}
          </div>
          {fast && way === 'get' && !pulls[run] && <button className="btn sm ghost" onClick={() => setFast(run, true, way)}><Ic n="down" sw={2} size={13} />{T.fastGet(dec(fastGb, 1))}</button>}
          {ask && <div className="card fastask" role="alertdialog" aria-label={T.fastAsk}>
            <b><Ic n="alert" sw={2} size={14} />{T.fastAsk}</b>
            <ul>{[...(way === 'get' ? [T.fastSize(dec(fastGb, 1))] : []), ...T.fastWarn].map(x => <li key={x}>{x}</li>)}</ul>
            <div className="fastbtn"><button className="btn sm" onClick={() => setFast(run, true, way)}>{way === 'get' ? T.fastGet(dec(fastGb, 1)) : T.fastOn}</button><button className="btn sm ghost" onClick={() => setAsk(false)}>{T.fastNo}</button></div>
          </div>}
        </div>
      )}
      {!compact && !!a.lm?.length && (
        <div className="lmown">
          <div className="lmhead"><b>{T.lm}</b><span className="sp" />
            {!a.engine && (pulls.engine && !['error', 'paused'].includes(pulls.engine.status) ? going('engine', pulls.engine, true) : <button className="btn sm" onClick={() => pull({ id: 'engine' })}><Ic n="down" sw={2} size={13} />{T.getEngine}</button>)}
          </div>
          <p className="muted note">{a.engine ? T.lmSub : T.lmNeeds}</p>
          <div className="card mlist">
            {a.lm.map(x => (
              <div className="mrow2" key={x.id}>
                <Ic n={x.sees ? 'eye' : 'sparkle'} size={14} />
                <b title={x.id}>{x.id.split('/').pop()}</b>
                <span className="mmeta">{gb(x.size)} GB</span>
                <span className="sp" />
                {x.why ? <span className="lmwhy">{x.why}</span>
                  : current === x.id && provider === 'foolmoon' ? <span className="inuse"><Ic n="check" sw={2.2} size={12} />{T.inUse}</span>
                    : <button className="btn sm ghost" disabled={!a.engine} onClick={() => onUse(x.id, 'agent', 'foolmoon')}>{T.use}</button>}
              </div>
            ))}
          </div>
        </div>
      )}
      {!compact && <p className="muted note">{T.local}{agentSees ? ' ' + T.seesNote : ''}</p>}
      {!compact && <>
        <button className="link mall" onClick={() => setAll(v => !v)}><Ic n={all ? 'up' : 'chevd'} sw={2} size={12} />{all ? T.hide : T.all}</button>
        {all && (
          <div className="card mlist">
            {a.models.map(x => (
              <div className="mrow2" key={x.model.id}>
                <Ic n={x.model.role === 'agent' ? 'sparkle' : 'eye'} size={14} />
                <b>{x.model.name}</b>
                <span className="mmeta">{dec(x.model.size_gb, 1)} GB</span>
                <span className={'fit ' + x.fit}><i />{T.fit[x.fit]}</span>
                <span className="sp" />
                {action(x, true)}
              </div>
            ))}
          </div>
        )}
      </>}
    </div>
  );
}
