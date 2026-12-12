import { useEffect, useRef, useState } from 'react';
import { api, voice, type App, type Settings, type VoiceCmd, type VoiceGroup, type VoiceMeaning } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { composing } from '../ui/text';
import * as i18n from '../i18n/settings/voicecmds';

const TEXT = i18n.TEXT;

type Kind = Exclude<VoiceCmd['kind'], ''>;
const KINDS: { id: Kind; icon: string }[] = [{ id: 'app', icon: 'app' }, { id: 'open', icon: 'globe' }, { id: 'type', icon: 'compose' }, { id: 'cmd', icon: 'moon' }, { id: 'do', icon: 'list' }];

/** One of FoolMoon's commands a voice command may run, as Settings ▸ Shortcuts names it. */
export type Cmd = { id: string; title: string };
export type CmdGroup = { title: string; items: Cmd[] };

const phrases = (say: string) => say.split(/[,\n]/).map(p => p.trim()).filter(Boolean);
const steps = (arg: string) => arg.split('\n').map(s => s.trim()).filter(Boolean);
const clip = (t: string, n = 40) => (t.length > n ? t.slice(0, n - 1) + '…' : t);

/** What saying a phrase does, asked a moment after the typing stops; a stale answer is dropped. */
function useMeaning(text: string): VoiceMeaning | undefined {
  const [m, setM] = useState<{ text: string; m: VoiceMeaning } | null>(null);
  useEffect(() => {
    const q = text.trim();
    if (!q) return;
    let live = true;
    const id = window.setTimeout(() => voice.explain(q).then(r => { if (live) setM({ text: q, m: r ?? null }); }, () => { if (live) setM({ text: q, m: null }); }), 220);
    return () => { live = false; clearTimeout(id); };
  }, [text]);
  return m && m.text === text.trim() ? m.m : undefined;
}

/** A line of a list of commands, checked: done without a model or not. */
function Step({ text, list, T }: { text: string; list: VoiceCmd[]; T: (typeof TEXT)['en'] }) {
  const m = useMeaning(text);
  // one of the user's lists does not run another (intent.rs run_own)
  const nested = !!m && 'own' in m && m.own != null && list[m.own]?.kind === 'do';
  const ok = !!m && !nested && ('what' in m || m.own != null);
  return (
    <li className={m === undefined ? '' : ok ? 'ok' : 'no'}>
      <Ic n={m === undefined ? 'dot' : ok ? 'check' : 'alert'} sw={2} size={12} />
      <span>{text}</span>
      {m !== undefined && <small>{ok ? (m && 'what' in m ? m.what : T.stepOk) : nested ? T.stepNested : T.stepNo}</small>}
    </li>
  );
}

/**
 * Settings ▸ Voice commands: what can be said with no model, in one place. The user's own
 * commands (a phrase that opens an app, a site or a folder, types a text, runs one of FoolMoon's
 * commands or several voice commands in turn), FoolMoon's own with sentences that do them, and a
 * box that tells what anything said would do.
 */
export function VoiceCmdsTab({ L, s, save, commands }: { L: 'tr' | 'en'; s: Settings; save: (n: Settings) => Promise<unknown>; commands: CmdGroup[] }) {
  const T = TEXT[L];
  const list = s.voice_cmds ?? [];
  const [catalog, setCatalog] = useState<VoiceGroup[]>([]);
  const [apps, setApps] = useState<App[]>([]);
  const [q, setQ] = useState('');
  const meaning = useMeaning(q);
  // the command being written: its place in the list, or -1 for a new one
  const [form, setForm] = useState<{ at: number; c: VoiceCmd } | null>(null);
  const [err, setErr] = useState('');
  const [note, setNote] = useState('');
  const [sure, setSure] = useState(-1);
  const tryBox = useRef<HTMLInputElement>(null);
  const sayBox = useRef<HTMLInputElement>(null);

  useEffect(() => {
    voice.catalog().then(c => setCatalog(c ?? []), () => {});
    api.apps().then(a => setApps(a ?? []), () => {});
  }, []);
  useEffect(() => { if (form) sayBox.current?.focus(); }, [form?.at]);

  const cmdTitle = (id: string) => commands.flatMap(g => g.items).find(c => c.id === id)?.title ?? id;
  const summary = (c: VoiceCmd) => {
    const a = c.arg.trim();
    switch (c.kind) {
      case 'app': return T.sumApp(a);
      case 'open': return T.sumOpen(a);
      case 'type': return T.sumType(clip(a.replace(/\s+/g, ' ')));
      case 'cmd': return T.sumCmd(cmdTitle(a));
      case 'do': return T.sumDo(steps(c.arg).length);
      default: return '';
    }
  };

  const put = (next: VoiceCmd[]) => save({ ...s, voice_cmds: next });
  const startNew = () => { setForm({ at: -1, c: { say: '', kind: 'app', arg: '', off: false } }); setErr(''); setNote(''); };
  const startEdit = (i: number) => { setForm({ at: i, c: { ...list[i] } }); setErr(''); setNote(''); };
  const set = (p: Partial<VoiceCmd>) => setForm(f => (f ? { ...f, c: { ...f.c, ...p } } : f));
  const drop = (i: number) => {
    if (sure !== i) { setSure(i); window.setTimeout(() => setSure(x => (x === i ? -1 : x)), 2500); return; }
    setSure(-1);
    // the command being edited keeps its place in the list
    if (form?.at === i) setForm(null);
    else if (form && form.at > i) setForm({ ...form, at: form.at - 1 });
    put(list.filter((_, j) => j !== i));
  };

  const submit = async () => {
    if (!form) return;
    // on or off is the row's switch, which may have changed while the form was open
    const c = { ...form.c, say: phrases(form.c.say).join(', '), arg: form.c.kind === 'type' ? form.c.arg : form.c.arg.trim(), off: form.at >= 0 ? !!list[form.at]?.off : false };
    if (!c.say) { setErr(T.needSay); return; }
    if (!c.arg.trim()) { setErr(T.needArg); return; }
    if (c.kind === 'open' && /^\s*(javascript|vbscript|data):/i.test(c.arg)) { setErr(T.badOpen); return; }
    // the same words as another of the user's commands would never reach this one; FoolMoon's own
    // command of the same words gives way to the user's, which is said so
    const shadowed: string[] = [];
    for (const p of phrases(c.say)) {
      const m = await voice.explain(p).catch(() => null);
      if (m && 'own' in m && m.own != null && m.own !== form.at && list[m.own] && !list[m.own].off) { setErr(T.taken(p)); return; }
      if (m && 'what' in m) shadowed.push(T.shadows(p, m.what));
    }
    const next = form.at < 0 ? [...list, c] : list.map((x, j) => (j === form.at ? c : x));
    setErr('');
    setForm(null);
    setNote(shadowed.join(' '));
    await put(next);
  };

  const tryIt = (text: string) => { setQ(text); tryBox.current?.focus(); };
  const said = q.trim() ? meaning : undefined;

  return <>
    <p className="lead">{T.lead}</p>

    <label className="vc-try">
      <Ic n="mic" sw={1.8} size={15} />
      <input ref={tryBox} value={q} placeholder={T.tryPh} aria-label={T.tryTitle} spellCheck={false} onChange={e => setQ(e.target.value)} onKeyDown={e => { if (e.key === 'Escape' && q) { e.preventDefault(); setQ(''); } }} />
    </label>
    {q.trim() && said !== undefined && (
      <p className={'vc-res ' + (said ? 'ok' : 'no')} role="status">
        <Ic n={said ? 'check' : 'alert'} sw={2} size={13} />
        {said && 'what' in said ? said.what : said && said.own != null && list[said.own] ? `${T.tryOwn}: ${summary(list[said.own])}` : T.tryNone}
      </p>
    )}

    <div className="grp">{T.mine}</div>
    <p className="msub muted">{T.mineSub}</p>
    {!list.length && !form && <p className="muted">{T.none}</p>}
    {list.map((c, i) => (
      <div className={'prov lk-srv vc-row' + (c.off ? ' off' : '')} key={i}>
        <span className={'dotc ' + (c.off ? 'off' : 'on')} />
        <span className="vc-t"><b>{phrases(c.say).join(' · ')}</b><small>{summary(c)}</small></span>
        <span className="sp" />
        <button className="x" title={T.edit} aria-label={T.edit} onClick={() => startEdit(i)}><Ic n="pen" sw={1.8} size={13} /></button>
        <button className={'sw' + (c.off ? '' : ' on')} role="switch" aria-checked={!c.off} aria-label={phrases(c.say)[0] ?? ''} title={c.off ? T.off : T.on} onClick={() => put(list.map((x, j) => (j === i ? { ...x, off: !x.off } : x)))} />
        <button className={'x' + (sure === i ? ' sure' : '')} title={T.remove} aria-label={sure === i ? T.sure : T.remove} onClick={() => drop(i)}>{sure === i ? T.sure : <Ic n="trash" sw={1.8} size={14} />}</button>
      </div>
    ))}
    {note && <p className="msub muted vc-note" role="status">{note}</p>}
    {!form && <div className="row lk-row"><button className="btn ghost sm" onClick={startNew}><Ic n="plus" sw={1.8} size={14} />{T.add}</button></div>}

    {form && (
      <div className="lk-form vc-form" onKeyDown={e => { if (e.key === 'Escape') { e.preventDefault(); setForm(null); } }}>
        <label className="vc-f"><span>{T.say}</span>
          <input ref={sayBox} className="inp" value={form.c.say} placeholder={T.sayPh} spellCheck={false} onChange={e => set({ say: e.target.value })} onKeyDown={e => { if (e.key === 'Enter' && !composing(e)) submit(); }} />
          <small>{T.sayHint}</small>
        </label>
        <div className="vc-f"><span>{T.does}</span>
          <div className="lk-tiles vc-kinds" role="radiogroup" aria-label={T.does}>
            {KINDS.map(k => (
              <button key={k.id} role="radio" aria-checked={form.c.kind === k.id} className={'lk-tile' + (form.c.kind === k.id ? ' on' : '')} onClick={() => { if (form.c.kind !== k.id) set({ kind: k.id, arg: '' }); }}>
                <b><Ic n={k.icon} sw={1.8} size={14} />{T[k.id]}</b>
                <small>{T[`${k.id}Sub` as const]}</small>
              </button>
            ))}
          </div>
        </div>
        {form.c.kind === 'app' && <>
          <input className="inp" list="vc-apps" value={form.c.arg} placeholder={T.appPh} aria-label={T.app} spellCheck={false} onChange={e => set({ arg: e.target.value })} onKeyDown={e => { if (e.key === 'Enter' && !composing(e)) submit(); }} />
          <datalist id="vc-apps">{apps.map(a => <option key={a.id} value={a.name} />)}</datalist>
        </>}
        {form.c.kind === 'open' && <input className="inp" value={form.c.arg} placeholder={T.openPh} aria-label={T.open} spellCheck={false} onChange={e => set({ arg: e.target.value })} onKeyDown={e => { if (e.key === 'Enter' && !composing(e)) submit(); }} />}
        {form.c.kind === 'type' && <textarea className="inp" value={form.c.arg} placeholder={T.typePh} aria-label={T.type} onChange={e => set({ arg: e.target.value })} />}
        {form.c.kind === 'cmd' && (
          <select className="sel" value={form.c.arg} aria-label={T.cmd} onChange={e => set({ arg: e.target.value })}>
            <option value="" disabled>{T.cmdPick}</option>
            {commands.map(g => <optgroup key={g.title} label={g.title}>{g.items.map(c => <option key={c.id} value={c.id}>{c.title}</option>)}</optgroup>)}
          </select>
        )}
        {form.c.kind === 'do' && <>
          <textarea className="inp" value={form.c.arg} placeholder={T.doPh} aria-label={T.do} spellCheck={false} onChange={e => set({ arg: e.target.value })} />
          {steps(form.c.arg).length > 0 && <ul className="vc-steps">{steps(form.c.arg).map((st, i) => <Step key={i + st} text={st} list={list} T={T} />)}</ul>}
        </>}
        <div className="row">
          <button className="btn sm" onClick={submit}><Ic n="check" sw={2} size={14} />{T.save}</button>
          <button className="btn ghost sm" onClick={() => setForm(null)}>{T.cancel}</button>
          {err && <span className="lk-err" role="alert">{err}</span>}
        </div>
      </div>
    )}

    <div className="grp">{T.builtIn}</div>
    <p className="msub muted">{T.builtInSub}</p>
    <div className="vc-cat">
      {catalog.map(g => (
        <section key={g.title} className="card vc-g">
          <h3>{g.title}</h3>
          {g.items.map(it => (
            <div key={it.title} className="vc-it">
              <span className="vc-itt">{it.title}</span>
              <span className="vc-ex">{it.say.map(x => <button key={x} onClick={() => tryIt(x)}>{x}</button>)}</span>
            </div>
          ))}
        </section>
      ))}
    </div>
  </>;
}
