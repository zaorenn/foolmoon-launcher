import { useEffect, useState } from 'react';
import { api, servers as SV, type Probe, type Provider, type Server, type ServerView } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/settings/servers';

const TEXT = i18n.TEXT;

/**
 * Ready-made addresses; the ones on another computer only need its IP. `keys` is the service's
 * page for making a key; `prefer` picks a model that calls tools well and answers quickly when its
 * list comes back, the newest of the first kind it has.
 */
const PRESETS: { id: string; name: string; base: string; key: boolean; keys?: string; prefer?: RegExp[] }[] = [
  { id: 'lms', name: 'LM Studio', base: 'http://192.168.1.', key: false },
  { id: 'ollama', name: 'Ollama', base: 'http://192.168.1.', key: false },
  { id: 'strata', name: 'Strata', base: 'http://127.0.0.1:8080/v1', key: false },
  { id: 'openai', name: 'OpenAI', base: 'https://api.openai.com/v1', key: true, keys: 'https://platform.openai.com/api-keys', prefer: [/^gpt-5(\.\d+)?-mini$/, /^gpt-4\.1-mini$/, /^gpt-4o-mini$/] },
  { id: 'openrouter', name: 'OpenRouter', base: 'https://openrouter.ai/api/v1', key: true, keys: 'https://openrouter.ai/settings/keys', prefer: [/^glm-latest:free$/, /^gemma-\d+-31b-it:free$/, /^free$/, /^gemini-[\d.]+-flash$/] },
  { id: 'nvidia', name: 'NVIDIA', base: 'https://integrate.api.nvidia.com/v1', key: true, keys: 'https://build.nvidia.com/settings/api-keys', prefer: [/^glm-[\d.]+-flash$/, /^qwen[\d.]+-35b/, /^nemotron-[\d.]+-lightning/] },
  { id: 'groq', name: 'Groq', base: 'https://api.groq.com/openai/v1', key: true, keys: 'https://console.groq.com/keys', prefer: [/^gpt-oss-120b$/, /^llama-3\.3-70b-versatile$/, /^llama-4/] },
  { id: 'gemini', name: 'Gemini', base: 'https://generativelanguage.googleapis.com/v1beta/openai', key: true, keys: 'https://aistudio.google.com/apikey', prefer: [/^gemini-[\d.]+-flash$/, /^gemini-flash-latest$/] },
  { id: 'anthropic', name: 'Anthropic', base: 'https://api.anthropic.com/v1', key: true, keys: 'https://platform.claude.com/settings/keys', prefer: [/^claude-sonnet-[\d-]+$/, /^claude-haiku-[\d-]+$/] },
  { id: 'xai', name: 'xAI', base: 'https://api.x.ai/v1', key: true, keys: 'https://console.x.ai', prefer: [/^grok-[\d-]+-fast-non-reasoning$/, /^grok-4/] },
  { id: 'deepseek', name: 'DeepSeek', base: 'https://api.deepseek.com/v1', key: true, keys: 'https://platform.deepseek.com/api_keys', prefer: [/^deepseek-chat$/] },
  { id: 'mistral', name: 'Mistral', base: 'https://api.mistral.ai/v1', key: true, keys: 'https://console.mistral.ai/api-keys', prefer: [/^mistral-medium-latest$/, /^mistral-large-latest$/, /^mistral-small-latest$/] },
  { id: 'other', name: '', base: 'https://', key: true },
];

/** The service a key is of, where the key itself says so. */
export const serviceOf = (key: string) => ([[/^nvapi-[\w-]{20,}$/, 'nvidia'], [/^sk-or-[\w-]{20,}$/, 'openrouter'], [/^sk-ant-[\w-]{20,}$/, 'anthropic'], [/^sk-proj-[\w-]{20,}$/, 'openai'], [/^gsk_\w{20,}$/, 'groq'], [/^AIza[\w-]{30,}$/, 'gemini'], [/^xai-[\w-]{20,}$/, 'xai']] as const).find(([re]) => re.test(key.trim()))?.[1];

/** OpenRouter's models that cost nothing. */
const free = (m: string) => m.endsWith(':free') || m === 'openrouter/free';

/** The ready-made service an address belongs to, for a server saved earlier. */
const presetOf = (d: { preset: string; base: string }) => PRESETS.find(p => p.id === d.preset) ?? PRESETS.find(p => p.key && p.base !== 'https://' && host(p.base) === host(d.base));

/** A model's name without its maker ("openai/…") or release date ("…-20250929"). */
const stem = (id: string) => id.toLowerCase().split('/').pop()!.replace(/-\d{8}$|-\d{4}-\d{2}-\d{2}$/, '');

/** The model to start with: the newest of the first kind the preset prefers, its plain alias before a dated copy; else the first listed. */
function suggest(models: string[], prefer: RegExp[] = []): string {
  for (const re of prefer) {
    const hits = models.filter(m => re.test(stem(m)));
    if (hits.length) return hits.sort((a, b) => stem(b).localeCompare(stem(a), 'en', { numeric: true }) || a.length - b.length)[0];
  }
  return models[0] ?? '';
}

/** The same for a service of the list above, by its id. */
export const suggestFor = (id: string, models: string[]) => suggest(models, PRESETS.find(p => p.id === id)?.prefer);

type Draft = Server & { key: string; has_key: boolean; preset: string; drop?: boolean };
const blank = (): Draft => ({ id: '', name: 'LM Studio', base: 'http://192.168.1.', model: '', key: '', has_key: false, preset: 'lms' });
const cloud = (base: string) => base.trim().toLowerCase().startsWith('https://');
const host = (base: string) => base.replace(/^https?:\/\//, '').split('/')[0];
/** LM Studio and Ollama on another computer: the usual port when only the IP was typed. */
const withPort = (d: Draft) => {
  if (/:\d+/.test(host(d.base))) return d.base;
  const port = d.preset === 'lms' ? ':1234' : d.preset === 'ollama' ? ':11434' : '';
  // after the host, before any path: http://192.168.1.20/v1 → http://192.168.1.20:1234/v1
  return port ? d.base.replace(/^(\s*(?:https?:\/\/)?)([^/]+)/i, (_m, s: string, h: string) => s + h + port) : d.base;
};

/**
 * Model servers added by address, for Settings ▸ MoonAgent: list, add, test, edit, remove, and
 * pick one for MoonAgent.
 */
export function ServersCard({ L, providers, active, onUse, onChange }: { L: 'tr' | 'en'; providers: Provider[] | null; active: string; onUse: (kind: string, model: string) => void; onChange: () => void }) {
  const T = TEXT[L];
  const [list, setList] = useState<ServerView[]>([]);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [probe, setProbe] = useState<Probe | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState('');
  const [sure, setSure] = useState('');
  const [odd, setOdd] = useState(false);
  const load = () => SV.list().then(setList, () => {});
  useEffect(() => { load(); }, [providers]);

  const open = (d: Draft) => { setDraft(d); setProbe(null); setErr(''); };
  const pickPreset = (id: string) => {
    const p = PRESETS.find(x => x.id === id)!;
    const name = p.name || '';
    setDraft(d => d && { ...d, preset: id, name, base: p.base, model: '' });
    setProbe(null);
  };
  const test = async (it = draft) => {
    if (!it) return;
    setBusy(true); setErr('');
    const base = withPort(it);
    const r = await SV.probe(base, it.key, it.id).catch(e => ({ ok: false, models: [], error: String(e) }));
    setProbe(r);
    if (r.ok && !it.model && r.models.length) setDraft(d => d && { ...d, base, model: suggest(r.models, presetOf(d)?.prefer) });
    else setDraft(d => d && { ...d, base });
    setBusy(false);
  };
  /** A key put in on its own: its service is known by its beginning, tried at once, and only that service gets it. */
  const byKey = (v: string) => {
    const key = v.trim(), p = PRESETS.find(x => x.id === serviceOf(key));
    setOdd(!p && key.length > 12);
    if (!p) return;
    const d: Draft = { ...blank(), preset: p.id, name: p.name, base: p.base, key };
    open(d);
    test(d);
  };
  const save = async () => {
    if (!draft) return;
    setBusy(true); setErr('');
    try {
      const saved = await SV.save({ id: draft.id, name: draft.name, base: withPort(draft), model: draft.model }, draft.key ? draft.key : draft.drop ? '' : undefined);
      setDraft(null);
      await load();
      onChange();
      // a server added while none is chosen becomes MoonAgent's
      if (!active || !draft.id) onUse('custom:' + saved.id, saved.model);
    } catch (e) { setErr(String(e)); }
    setBusy(false);
  };
  const remove = async (id: string) => {
    if (sure !== id) { setSure(id); return; }
    setSure('');
    await SV.remove(id);
    await load();
    onChange();
  };

  const isCloud = draft ? cloud(draft.base) : false;
  const keyPage = draft ? presetOf(draft)?.keys : undefined;
  // every model the server listed, the one saved earlier first when it is not among them
  const listed = probe?.models.length ? (draft?.model && !probe.models.includes(draft.model) ? [draft.model, ...probe.models] : probe.models) : null;
  return (
    <>
      <div className="grp">{T.title}</div>
      <p className="muted note">{T.lead}</p>
      {list.map(s => {
        const p = providers?.find(x => x.kind === 'custom:' + s.id);
        const kind = 'custom:' + s.id;
        return (
          <div className="prov" key={s.id} title={s.problem || s.base}>
            <span className={'dotc ' + (p?.running ? 'on' : 'off')} />
            <b>{s.name || host(s.base)}</b>
            <span className="muted srvhost">{host(s.base)}{s.model ? ' · ' + s.model : ''}{p && !p.running ? ' · ' + T.off : ''}</span>
            <span className="sp" />
            {active === kind ? <span className="badge acc">{T.inUse}</span>
              : <button className="btn ghost sm" disabled={!p?.running} onClick={() => onUse(kind, s.model)}>{T.use}</button>}
            <button className="btn ghost sm" onClick={() => open({ ...s, key: '', preset: '' })}>{T.edit}</button>
            <button className="btn ghost sm" onClick={() => remove(s.id)}>{sure === s.id ? T.sure : T.remove}</button>
          </div>
        );
      })}
      {list.some(s => s.problem) && <p className="muted note bad">{list.filter(s => s.problem).map(s => `${s.name || host(s.base)}: ${s.problem}`).join(' ')}</p>}
      {!draft && <div className="srvkey">
        <input className="inp mono" type="password" autoComplete="off" spellCheck={false} aria-label={T.quick} placeholder={T.quick} onChange={e => byKey(e.target.value)} />
        <button className="btn ghost sm" type="button" title="build.nvidia.com" onClick={() => api.open(PRESETS.find(p => p.id === 'nvidia')!.keys!)}>{T.nvidiaKey}</button>
      </div>}
      {!draft && odd && <p className="muted note" role="status">{T.odd}</p>}
      {!draft && <button className="btn ghost" onClick={() => open(blank())}><Ic n="grow" sw={1.8} size={14} />{T.add}</button>}
      {draft && (
        <div className="card srvform">
          {!draft.id && (
            <label><span>{T.kind}</span>
              <select className="sel" value={draft.preset} onChange={e => pickPreset(e.target.value)}>
                {PRESETS.map(p => <option key={p.id} value={p.id}>{T.presets[p.id] ?? p.name}</option>)}
              </select>
            </label>
          )}
          <label><span>{T.name}</span><input className="inp" value={draft.name} onChange={e => setDraft({ ...draft, name: e.target.value })} /></label>
          <label><span>{T.base}</span><input className="inp mono" spellCheck={false} value={draft.base} onChange={e => { setDraft({ ...draft, base: e.target.value }); setProbe(null); }} placeholder="http://192.168.1.20:1234/v1" /></label>
          <label><span>{T.key}</span><input className="inp mono" type="password" autoComplete="off" spellCheck={false} value={draft.key} onChange={e => setDraft({ ...draft, key: e.target.value })} placeholder={draft.drop ? T.keyDropped : draft.has_key ? T.keySaved : presetOf(draft)?.keys ? T.keyPaste : T.keyNone} />
            {draft.has_key && !draft.key && !draft.drop && <button className="link" type="button" onClick={() => setDraft({ ...draft, drop: true })}>{T.keyDrop}</button>}
            {keyPage && !draft.has_key && <button className="link" type="button" title={keyPage} onClick={() => api.open(keyPage)}>{T.getKey}</button>}
          </label>
          <label><span>{T.model}</span>
            {listed
              ? <select className="sel mono" value={draft.model} onChange={e => setDraft({ ...draft, model: e.target.value })}>{listed.map(m => <option key={m} value={m}>{m}{free(m) ? ' · ' + T.free : ''}</option>)}</select>
              : <input className="inp mono" spellCheck={false} value={draft.model} onChange={e => setDraft({ ...draft, model: e.target.value })} placeholder={probe?.ok ? T.modelType : T.modelAuto} />}
          </label>
          {draft.preset === 'strata' ? (
            <div className="muted note">
              <p>{T.strata}</p>
              <ol>{T.strataSteps.map(s => <li key={s}>{s}</li>)}</ol>
              <p>{T.strataEnd} <button className="link" type="button" title="github.com/Niko1221/Strata" onClick={() => api.open('https://github.com/Niko1221/Strata')}>{T.strataGet}</button></p>
            </div>
          ) : <p className="muted note">{isCloud ? T.cloudHint : T.lanHint}</p>}
          {host(draft.base) === 'openrouter.ai' && <p className="muted note">{T.freeHint}</p>}
          {host(draft.base) === 'integrate.api.nvidia.com' && <p className="muted note">{T.nvidiaHint}</p>}
          {probe && <p className={'note ' + (probe.ok ? 'okt' : 'bad')}>{probe.ok ? T.ok(probe.models.length) : probe.error}{probe.ok && probe.error ? ' ' + probe.error : ''}</p>}
          {err && <p className="note bad">{err}</p>}
          <div className="srvbtns">
            <button className="btn ghost sm" disabled={busy || draft.base.length < 10} onClick={() => test()}>{busy ? T.testing : T.test}</button>
            <span className="sp" />
            <button className="btn ghost sm" onClick={() => setDraft(null)}>{T.cancel}</button>
            <button className="btn sm" disabled={busy || draft.base.length < 10} onClick={save}>{T.save}</button>
          </div>
        </div>
      )}
    </>
  );
}
