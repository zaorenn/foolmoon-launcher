import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, components as C, dec, dictation, on, pct as pctOf, type Component, type DictStatus, type Settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { brief, deviceNames } from '../ui/text';
import { Toggle } from './field';
import * as i18n from '../i18n/settings/dictation';

const T = i18n.T;

/**
 * What offline dictation still needs: the engine, and a model unless one is already there. The
 * model offered is the one Rust picked for this PC (large-v3-turbo on a strong one).
 */
const missing = (comps: Component[]) => {
  const model = comps.find(c => c.recommended && c.id.startsWith('model-'))?.id ?? 'model-small';
  const hasModel = comps.some(c => c.id.startsWith('model-') && c.installed);
  return ['whisper', ...(hasModel ? [] : [model])].filter(id => !comps.find(c => c.id === id)?.installed);
};

const Q = i18n.Q;

/** Offline dictation in one line, for the setup: whether it is ready, and the install if not. */
export function OfflineDictation({ L }: { L: 'tr' | 'en' }) {
  const t = Q[L];
  const [comps, setComps] = useState<Component[]>([]);
  const [st, setSt] = useState<DictStatus | null>(null);
  const [prog, setProg] = useState<[number, number] | null>(null);
  const [err, setErr] = useState('');
  const refresh = () => { C.list().then(setComps); dictation.status().then(setSt); };
  useEffect(() => {
    refresh();
    // Follows an install begun anywhere (Settings, an earlier visit), and looks again when one part finishes.
    const u = on<{ id: string; done: number; total: number }>('component-progress', p => {
      if (p.id !== 'whisper' && !p.id.startsWith('model')) return;
      setProg([p.done, p.total]);
      if (p.total && p.done >= p.total) setTimeout(() => { setProg(null); refresh(); }, 900);
    });
    return () => { u.then(f => f()); };
  }, []);
  const need = missing(comps);
  const size = need.map(id => comps.find(c => c.id === id)?.size ?? '').filter(Boolean).join(' + ');
  const get = async () => {
    setErr(''); setProg([0, 0]);
    try { for (const id of need) await C.install(id); }
    catch (e) { const m = String(e); if (m !== 'cancelled') setErr(m === 'busy' ? t.busy : m); }
    setProg(null); refresh();
  };
  if (!st || !comps.length) return null;
  const pct = prog && prog[1] ? Math.round((prog[0] / prog[1]) * 100) : null;
  return (
    <div className={'offdict' + (st.whisper ? ' ready' : '')}>
      {st.whisper ? <span className="ok"><Ic n="check" sw={2.4} size={13} />{t.ready}</span> : <>
        <p>{st.windows.length ? t.better : t.need}</p>
        {prog
          ? <span className="oprog"><span className="obar"><i style={{ width: `${Math.max(2, pct ?? 0)}%` }} /></span><small>{t.getting}{pct !== null ? ' ' + pctOf(pct) : '…'}</small></span>
          : <button className="btn sm" onClick={get}><Ic n="down" sw={2} size={13} />{t.get(size)}</button>}
        {err && <p className="bad">{err}</p>}
      </>}
    </div>
  );
}

/** What dictation can use on this PC, with the fix for each missing piece one click away. */
/**
 * The microphone picker, with a live level meter: "Dene" listens for a few seconds so it is easy
 * to see which device actually hears you.
 */
function MicPicker({ t, st, s, save }: { t: typeof T.tr; st: DictStatus; s: Settings; save: (s: Settings) => void }) {
  const [lv, setLv] = useState<number[] | null>(null);
  const [peak, setPeak] = useState(0);
  const [err, setErr] = useState('');
  const [gain, setGain] = useState(s.mic_gain || 1);
  useEffect(() => setGain(s.mic_gain || 1), [s.mic_gain]);
  const keepGain = () => { if (gain !== (s.mic_gain || 1)) save({ ...s, mic_gain: gain }); };
  const testing = lv !== null;
  useEffect(() => {
    const un = [
      on<number>('mic-level', v => {
        if (v < 0) { setLv(null); return; }
        setLv(a => [...(a ?? Array(28).fill(0)).slice(1), v]);
        setPeak(p => Math.max(p, v));
      }),
      on<string>('mic-level-error', e => { setErr(e); setLv(null); }),
    ];
    return () => { un.forEach(u => u.then(f => f())); };
  }, []);
  const def = st.mics.find(m => m.default);
  const short = deviceNames(st.mics.map(m => m.name));
  const known = !s.dict_mic || st.mics.some(m => m.id === s.dict_mic);
  const test = (id = s.dict_mic) => { setErr(''); setPeak(0); setLv(Array(28).fill(0)); dictation.testMic(id); };
  const done = !testing && peak > 0;
  return (
    <>
      <div className="drow">
        <span className={'dot ' + (st.mic ? 'on' : 'bad')} />
        <b>{t.mic}</b>
        {st.mics.length ? (
          <select className="sel micsel" value={known ? s.dict_mic : ''} onChange={e => { save({ ...s, dict_mic: e.target.value }); test(e.target.value); }}>
            <option value="">{t.sysMic(brief(short[st.mics.findIndex(m => m === def)] ?? '—', 24))}</option>
            {st.mics.map((m, i) => <option key={m.id} value={m.id} title={m.name}>{short[i]}</option>)}
          </select>
        ) : <span className="dv">{t.noMic}</span>}
        {st.mics.length ? <button className="btn ghost sm" disabled={testing} onClick={() => test()}><Ic n="mic" sw={2} size={13} />{testing ? t.testing : t.test}</button>
          : <button className="btn ghost sm" onClick={() => api.open('ms-settings:sound')}>{t.micFix}</button>}
      </div>
      {st.mics.length > 0 && (
        <div className="drow" title={t.gainSub}>
          <span className="dot" style={{ visibility: 'hidden' }} />
          <b>{t.gain}</b>
          <div className="range" style={{ marginLeft: 'auto' }}><input type="range" aria-label={t.gain} style={{ '--v': (gain - 0.5) / 3.50 } as React.CSSProperties} min={0.5} max={4} step={0.1} value={gain} onChange={e => setGain(Number(e.target.value))} onPointerUp={keepGain} onKeyUp={keepGain} /><span>{dec(gain, 1)}×</span></div>
        </div>
      )}
      {(testing || done || err) && (
        <div className="miclv">
          {testing ? <span className="lvbars">{lv!.map((v, i) => <i key={i} style={{ transform: `scaleY(${0.08 + Math.min(1, v) * 0.92})` }} />)}</span>
            : <span className={'lvmsg' + (err || peak < 0.05 ? ' bad' : '')}>{err || (peak < 0.05 ? t.silent : t.heard)}</span>}
        </div>
      )}
      {s.dict_mic && st.engine === 'windows' && <p className="dsum">{t.winMic}</p>}
    </>
  );
}

export function DictStatusCard({ L, comps, prog, errors, install, s, save }: { L: 'tr' | 'en'; comps: Component[]; prog: Record<string, [number, number, string]>; errors: Record<string, string>; install: (id: string) => Promise<boolean>; s: Settings; save: (s: Settings) => void }) {
  const t = T[L];
  const [st, setSt] = useState<DictStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const load = () => dictation.status().then(setSt);
  useEffect(() => { load(); }, [comps, s.dict_mic, s.dict_engine]);

  const need = missing(comps);
  const size = need.map(id => comps.find(c => c.id === id)?.size ?? '').filter(Boolean).join(' + ');
  const getWhisper = async () => {
    setBusy(true);
    for (const id of need) if (!(await install(id))) break;
    setBusy(false);
  };
  const running = Object.entries(prog).find(([id]) => id === 'whisper' || id.startsWith('model'));
  const pct = running && running[1][1] ? Math.round((running[1][0] / running[1][1]) * 100) : null;
  // A failed install says why right here, where the button was pressed.
  const failed = !running && !busy && !st?.whisper ? ['whisper', ...comps.filter(c => c.id.startsWith('model-')).map(c => c.id)].map(id => errors[id]).find(Boolean) : undefined;
  if (!st) return null;

  return (
    <div className="card dstat">
      <MicPicker t={t} st={st} s={s} save={save} />
      <div className="drow">
        <span className={'dot ' + (st.windows.length ? 'on' : 'off')} />
        <b>{t.win}</b>
        <span className="dv">{st.windows.length ? st.windows.join(', ') : t.noLang}</span>
        {!st.windows.length && <button className="btn ghost sm" onClick={() => api.open('ms-settings:regionlanguage')}>{t.addLang}</button>}
      </div>
      <div className="drow">
        <span className={'dot ' + (st.whisper ? 'on' : 'off')} />
        <b>{t.whisper}</b>
        <span className="dv">{st.whisper ? t.ready : running ? t.getting + (pct !== null ? ' ' + pctOf(pct) : '…') : ''}</span>
        {!st.whisper && !running && <button className="btn sm" disabled={busy || !need.length} onClick={getWhisper}><Ic n="down" sw={2} size={13} />{t.get(size)}</button>}
      </div>
      {running && pct !== null && <div className="dbar"><i style={{ width: pct + '%' }} /></div>}
      {failed && <p className="dsum bad">{failed}</p>}
      <p className={'dsum' + (st.problem && !running ? ' bad' : '')}>
        {!st.mic ? t.noMicNow : st.problem && !running ? t.blocked : st.engine ? t.uses(st.engine) : ''}
        <button className="link" onClick={load}>{t.check}</button>
      </p>
    </div>
  );
}

type WakeStatus = { on: boolean; listening: boolean; engine: string; small?: boolean; names: string[]; problem: string };
type Heard = { text: string; woke: boolean; rest: string; mine?: boolean };

const W = i18n.W;

/** Settings ▸ Dictation: the user's own wake words, and a live test of what the listener hears. */
export function WakeCard({ L, s, save }: { L: 'tr' | 'en'; s: Settings; save: (n: Settings) => void }) {
  const t = W[L];
  const [st, setSt] = useState<WakeStatus | null>(null);
  const [testing, setTesting] = useState(false);
  const [heard, setHeard] = useState<Heard[]>([]);
  const [ear, setEar] = useState<'' | 'busy' | string>('');
  const getEar = () => { setEar('busy'); C.install('ear').then(() => { setEar(''); load(); }, e => setEar(String(e))); };
  const load = () => invoke<WakeStatus>('wake_status').then(setSt, () => {});
  useEffect(() => { load(); }, [s.wake_word, s.wake_phrase, s.agent_name]);
  useEffect(() => {
    if (!testing) return;
    setHeard([]);
    invoke('wake_test', { on: true }).catch(() => {});
    const u = on<Heard>('wake-heard', h => setHeard(v => [h, ...v].slice(0, 4)));
    const poll = window.setInterval(load, 1500);
    const end = window.setTimeout(() => setTesting(false), 20000);
    return () => { u.then(f => f()); clearInterval(poll); clearTimeout(end); invoke('wake_test', { on: false }).catch(() => {}); load(); };
  }, [testing]);
  const builtIn = ['Hey Moon', ...(s.agent_name.trim() && !/^moon(agent)?$/i.test(s.agent_name.trim()) ? [s.agent_name.trim()] : [])].map(n => `“${n}”`).join(t.and);
  return <>
    <div className="field">
      <div className="ft"><b>{t.words}</b><small>{t.wordsSub(builtIn)}</small></div>
      <div className="fc"><input key={s.wake_phrase} aria-label={t.words} className="inp" style={{ width: 200 }} defaultValue={s.wake_phrase} placeholder={t.ph} maxLength={60} spellCheck={false}
        onBlur={e => { if (e.target.value.trim() !== (s.wake_phrase ?? '')) save({ ...s, wake_phrase: e.target.value.trim() }); }} onKeyDown={e => { if (e.key === 'Enter') e.currentTarget.blur(); }} /></div>
    </div>
    {s.wake_word && st?.engine === 'whisper' && st.small === false && <div className="field">
      <div className="ft"><b>{t.ear}</b><small>{t.earSub}</small>{ear && ear !== 'busy' && <small className="bad">{ear}</small>}</div>
      <div className="fc"><button className="btn sm" disabled={ear === 'busy'} onClick={getEar}>{ear === 'busy' ? <span className="spin" /> : <Ic n="down" sw={2} size={13} />}{t.earGet}</button></div>
    </div>}
    <div className="field wake">
      <div className="ft"><b>{t.test}</b><small>{t.testSub}</small>
        {st?.problem ? <small className="bad">{st.problem}</small> : st?.engine && <small>{st.engine === 'whisper' ? (st.small ? t.small : t.whisper) : t.windows}</small>}
        {testing && <div className="heard">
          {!heard.length && <span className="muted"><span className="spin" />{t.listening}</span>}
          {heard.map((h, i) => <span key={i + h.text} className={h.woke ? 'ok' : 'no'}>
            <Ic n={h.woke ? 'check' : 'x'} sw={2.2} size={11} /><em>“{h.text}”</em><b>{h.mine === false ? i18n.M[L].other : h.woke ? t.woke : t.no}</b>{h.woke && h.rest && <small>{t.then(h.rest)}</small>}
          </span>)}
        </div>}
      </div>
      <div className="fc"><button className={'btn sm' + (testing ? ' ghost' : '')} onClick={() => setTesting(v => !v)}><Ic n={testing ? 'stop' : 'mic'} sw={1.8} size={13} />{testing ? t.stop : t.start}</button></div>
    </div>
  </>;
}

type Mine = { known: boolean; on: boolean; steps: number; said: number };

/** Settings ▸ Dictation: a few sentences teach it the user's voice, and then only that one is answered (src-tauri/src/myvoice.rs). */
export function MyVoice({ L }: { L: 'tr' | 'en' }) {
  const t = i18n.M[L];
  const [st, setSt] = useState<Mine | null>(null);
  const [step, setStep] = useState<number | null>(null);
  const [lv, setLv] = useState(0);
  const [err, setErr] = useState('');
  const [said, setSaid] = useState('');
  const [sure, setSure] = useState(false);
  // which teaching is the current one: an answer to one that was stopped changes nothing
  const run = useRef(0);
  useEffect(() => {
    invoke<Mine>('myvoice_state').then(setSt, () => {});
    const u = on<number>('myvoice-level', setLv);
    return () => { u.then(f => f()); if (run.current) { run.current = -1; invoke('myvoice_stop').catch(() => {}); } };
  }, []);
  const stop = () => { run.current++; setStep(null); setErr(''); invoke('myvoice_stop').catch(() => {}); };
  const hear = async (from: number) => {
    const me = ++run.current;
    setErr(''); setSaid('');
    for (let i = from; ; ) {
      setStep(i); setLv(0);
      try {
        const s = await invoke<Mine>('myvoice_hear', { step: i });
        if (run.current !== me) return;
        setSt(s);
        // after the last one it is learned
        if (!s.said) { setStep(null); setSaid(t.done); return; }
        i = s.said;
      } catch (e) {
        const s = await invoke<Mine>('myvoice_state').catch(() => null);
        if (run.current === me) { if (s) setSt(s); setErr(String(e)); }
        return;
      }
    }
  };
  const set = (cmd: string, args?: Record<string, unknown>) => invoke<Mine>(cmd, args).then(s => { setSt(s); setSaid(''); }, e => setErr(String(e)));
  const forget = () => { if (sure) { setSure(false); set('myvoice_forget'); } else { setSure(true); setTimeout(() => setSure(false), 3000); } };
  if (!st) return null;
  return (
    <div className="field wake">
      <div className="ft"><b>{t.title}</b><small>{t.sub}</small>
        {step != null && !err && <div className="mvsay" role="status"><small>{t.step(step + 1, st.steps)}</small><b>{lv < 0 ? t.learning : `“${t.say[step]}”`}</b><i><u style={{ transform: `scaleX(${Math.max(0, lv)})` }} /></i></div>}
        {err && <small className="bad" role="alert">{err}</small>}
        {said && <small role="status">{said}</small>}
        <small>{t.note}</small>
      </div>
      <div className="fc mvbtns">
        {step != null ? <>
          {err && <button className="btn sm" onClick={() => hear(st.said)}>{t.retry}</button>}
          <button className="btn sm ghost" onClick={stop}>{t.stop}</button>
        </> : <>
          {st.known && <Toggle on={st.on} label={t.title} onChange={v => set('myvoice_on', { on: v })} />}
          <button className={'btn sm' + (st.known ? ' ghost' : '')} onClick={() => hear(0)}><Ic n="mic" sw={1.8} size={13} />{st.known ? t.again : t.teach}</button>
          {st.known && <button className="btn sm ghost" onClick={forget}>{sure ? t.sure : t.forget}</button>}
        </>}
      </div>
    </div>
  );
}

/** The user's word book: words added by typing them, removed by their ×. */
export function WordBook({ L, s, save }: { L: 'tr' | 'en'; s: Settings; save: (n: Settings) => void }) {
  const t = i18n.B[L];
  const [draft, setDraft] = useState('');
  const words = s.dict_words ?? [];
  const add = () => {
    const w = draft.trim().replace(/\s+/g, ' ');
    if (!w) return;
    if (!words.some(x => x.toLocaleLowerCase() === w.toLocaleLowerCase())) save({ ...s, dict_words: [...words, w] });
    setDraft('');
  };
  return (
    <div className="wbook">
      <div className="wb-words">
        {words.map(w => (
          <span key={w} className="wb-word">{w}<button aria-label={t.remove(w)} onClick={() => save({ ...s, dict_words: words.filter(x => x !== w) })}><Ic n="x" sw={2.2} size={10} /></button></span>
        ))}
        <input className="wb-add" value={draft} aria-label={t.add} placeholder={words.length ? t.addHint : t.add} maxLength={48}
          onChange={e => setDraft(e.target.value)}
          onKeyDown={e => { if (e.key === 'Enter' || e.key === ',') { e.preventDefault(); add(); } else if (e.key === 'Backspace' && !draft && words.length) save({ ...s, dict_words: words.slice(0, -1) }); }}
          onBlur={add} />
      </div>
      {!words.length && <p className="muted wb-none">{t.none}</p>}
    </div>
  );
}

type Said = { at: number; text: string; to: 'type' | 'agent'; engine: string };

/** What was dictated lately: a click copies it, its button forgets it. */
export function DictHistory({ L, s, save }: { L: 'tr' | 'en'; s: Settings; save: (n: Settings) => void }) {
  const t = i18n.B[L];
  const [list, setList] = useState<Said[] | null>(null);
  const [copied, setCopied] = useState(-1);
  const load = () => invoke<Said[]>('dictated').then(setList).catch(() => setList([]));
  useEffect(() => { load(); const off = on<{ state: string }>('dict-state', p => { if (p.state === 'done') setTimeout(load, 300); }); return () => { off.then(f => f()); }; }, []);
  const when = (at: number) => new Date(at * 1000).toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
  const forget = (x?: Said) => invoke<void>('dictated_forget', x ? { at: x.at, text: x.text } : {}).then(load);
  return (
    <div className="dhist">
      <div className="dh-head">
        <label className="dh-keep"><input type="checkbox" checked={!s.dict_history_off} onChange={e => save({ ...s, dict_history_off: !e.target.checked })} />{t.keep}</label>
        {!!list?.length && <button className="btn ghost sm" onClick={() => forget()}>{t.clear}</button>}
      </div>
      {list && !list.length && <p className="muted">{t.empty}</p>}
      <ol>
        {list?.map((x, i) => (
          <li key={x.at + x.text}>
            <button className="dh-text" onClick={() => navigator.clipboard.writeText(x.text).then(() => { setCopied(i); setTimeout(() => setCopied(-1), 1200); })}>
              <span>{x.text}</span>
              <small>{copied === i ? t.copied : `${when(x.at)} · ${x.to === 'agent' ? t.toAgent : t.typed}`}</small>
            </button>
            <button className="dh-x" aria-label={t.forget} title={t.forget} onClick={() => forget(x)}><Ic n="x" sw={2} size={11} /></button>
          </li>
        ))}
      </ol>
    </div>
  );
}
