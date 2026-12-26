// The button that says who answers, and the list it opens: MoonAgent with a model of this PC or of a service, ChatGPT, and the
// other assistants installed here. What is chosen holds everywhere (the notch, the launcher, "Hey Moon").
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { moon as MOON, settings as S, type AgentInfo, type Provider } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { Moon } from '../ui/moon';
import { useServer } from '../settings/order';
import { shortModel, some } from './parts';
import type { T as WORDS } from '../i18n/chat/main';

type Words = (typeof WORDS)['tr'];
type Gpt = { on: boolean; model: string };
type GptModel = { slug: string; name: string };

/** The mark of whoever answers: the moon, or the first letter. */
export function Mark({ by, name, size = 15 }: { by: string; name: string; size?: number }) {
  return by === 'moon' ? <Moon size={size} p={0.3} /> : <b className="mk" style={{ fontSize: Math.round(size * 0.74) }}>{name.slice(0, 1).toUpperCase()}</b>;
}

export function Who({ T, agents, who, pick, disabled }: { T: Words; agents: AgentInfo[]; who: string; pick: (id: string) => void; disabled: boolean }) {
  const [open, setOpen] = useState(false), [q, setQ] = useState('');
  const [cfg, setCfg] = useState<{ kind: string; model: string }>({ kind: '', model: '' });
  const [provs, setProvs] = useState<Provider[] | null>(null), [gpt, setGpt] = useState<Gpt | null>(null), [gptModels, setGptModels] = useState<GptModel[]>([]);
  const box = useRef<HTMLDivElement>(null);
  const read = () => {
    S.get().then(s => setCfg({ kind: s.moon_provider ?? '', model: s.moon_model ?? '' }), () => {});
    invoke<Gpt>('chatgpt_state').then(setGpt, () => {});
  };
  useEffect(() => { read(); window.addEventListener('focus', read); return () => window.removeEventListener('focus', read); }, []);
  useEffect(() => {
    if (!open) return;
    read(); setQ('');
    MOON.detect().then(p => setProvs(p ?? []), () => setProvs([]));
    invoke<GptModel[]>('chatgpt_models').then(m => setGptModels(m ?? []), () => setGptModels([]));
    const away = (e: PointerEvent) => { if (!box.current?.contains(e.target as Node)) setOpen(false); };
    window.addEventListener('pointerdown', away);
    return () => window.removeEventListener('pointerdown', away);
  }, [open]);
  const name = agents.find(a => a.id === who)?.name ?? 'MoonAgent';
  const model = who === 'moon' ? shortModel(cfg.model) : who === 'chatgpt' ? gptModels.find(m => m.slug === gpt?.model)?.name ?? gpt?.model ?? '' : '';
  const done = () => { setOpen(false); box.current?.querySelector('button')?.focus(); };
  const useMoon = (kind: string, m: string) => {
    pick('moon'); setCfg({ kind, model: m }); done();
    S.get().then(s => S.set(useServer(s, kind, m))).catch(read);
  };
  const useGpt = (m: string) => { pick('chatgpt'); if (m) { setGpt(g => g && { ...g, model: m }); invoke('chatgpt_model', { model: m }).catch(() => {}); } done(); };
  const row = (key: string, on: boolean, label: string, run: () => void, sub = '') => (
    <button key={key} type="button" role="menuitemradio" aria-checked={on} className={on ? 'on' : ''} onClick={run}><span>{label}</span>{sub && <small>{sub}</small>}{on && <Ic n="check" sw={2.2} size={13} />}</button>
  );
  const others = agents.filter(a => a.id !== 'moon' && a.id !== 'chatgpt');
  const run = (provs ?? []).filter(p => p.models.length);
  const many = run.some(p => p.models.length > 7);
  const keys = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') { e.stopPropagation(); e.nativeEvent.stopImmediatePropagation(); done(); return; }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    const all = [...(box.current?.querySelectorAll<HTMLElement>('.whom input,.whom button') ?? [])];
    const at = all.indexOf(document.activeElement as HTMLElement);
    e.preventDefault();
    all[(at + (e.key === 'ArrowDown' ? 1 : -1) + all.length) % all.length]?.focus();
  };
  return (
    <div className="who" ref={box} onKeyDown={open ? keys : undefined}>
      <button type="button" className="chip whob" aria-haspopup="menu" aria-expanded={open} disabled={disabled} title={T.who} onClick={() => setOpen(v => !v)}>
        <Mark by={who} name={name} /><span className="whon">{name}</span>{model && <small>{model}</small>}<Ic n="chevd" sw={2.1} size={12} />
      </button>
      {open && (
        <div className="whom" role="menu" aria-label={T.who}>
          {many && <label className="find"><Ic n="search" sw={2} size={13} /><input autoFocus value={q} onChange={e => setQ(e.target.value)} placeholder={T.whoFind} aria-label={T.whoFind} spellCheck={false} /></label>}
          <h5>MoonAgent</h5>
          {!provs && <p>{T.whoLook}</p>}
          {provs && !run.length && row('moon', who === 'moon', 'MoonAgent', () => { pick('moon'); done(); }, T.whoNone)}
          {run.map(p => {
            const now = who === 'moon' && (cfg.kind === p.kind || !cfg.kind) ? cfg.model : '';
            const { list, more } = some(p.models, q, now, q ? 12 : 5);
            return list.length > 0 && <div key={p.kind} role="group" aria-label={p.name}>
              <h6>{p.kind.startsWith('custom:') ? p.name : `${T.whoPc} · ${p.name}`}</h6>
              {list.map(m => row(p.kind + m, m === now, shortModel(m), () => useMoon(p.kind, m)))}
              {more > 0 && <p>{T.whoMore(more)}</p>}
            </div>;
          })}
          {provs && !run.some(p => p.kind.startsWith('custom:')) && row('join', false, T.whoRouter, () => { done(); invoke('settings_open', { page: 'moon' }).catch(() => {}); })}
          <h5>ChatGPT</h5>
          {gpt?.on || agents.some(a => a.id === 'chatgpt') ? <>
            <p>{T.whoGpt}</p>
            {gptModels.length ? gptModels.map(m => row('g' + m.slug, who === 'chatgpt' && (gpt?.model || gptModels[0].slug) === m.slug, m.name, () => useGpt(m.slug))) : row('gpt', who === 'chatgpt', 'ChatGPT', () => useGpt(''))}
          </> : row('gjoin', false, T.whoJoin, () => { done(); invoke('settings_open', { page: 'moon' }).catch(() => {}); })}
          {others.length > 0 && <><h5>{T.whoOther}</h5>{others.map(a => row(a.id, who === a.id, a.name, () => { pick(a.id); done(); }))}</>}
        </div>
      )}
    </div>
  );
}
