import type { AgentInfo, Provider, Settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/settings/order';

/** The models on this PC, as one entry (src-tauri/src/moon/order.rs). */
const PC = 'pc';

/** The entry the model choice in Settings stands for. */
const entry = (kind: string) => (kind.startsWith('custom:') ? kind : PC);

/** Settings with another model server chosen: it is then the first one asked, where there is an order. */
export function useServer(s: Settings, kind: string, model: string): Settings {
  const order = s.moon_order ?? [];
  const first = entry(kind);
  return { ...s, moon_provider: kind, moon_model: model, ...(order.length ? { moon_order: [first, ...order.filter(o => o !== first)] } : {}) };
}

/** Settings ▸ MoonAgent: who is asked first, and who when that one does not answer. */
export function OrderCard({ L, s, save, providers, agents }: { L: 'tr' | 'en'; s: Settings; save: (n: Settings) => void; providers: Provider[] | null; agents: AgentInfo[] }) {
  const T = i18n.TEXT[L];
  const own = entry(s.moon_provider);
  const order = s.moon_order?.length ? s.moon_order : [own];
  // the one chosen above and nobody else: no order to keep
  const put = (o: string[]) => save({ ...s, moon_order: o.length === 1 && o[0] === own ? [] : o });
  const move = (i: number, by: number) => { const o = [...order]; [o[i], o[i + by]] = [o[i + by], o[i]]; put(o); };
  // (MoonAgent itself is who asks, and ChatGPT here only talks)
  const others = agents.filter(a => a.id !== 'moon' && a.id !== 'chatgpt');
  const local = (providers ?? []).filter(p => !p.kind.startsWith('custom:'));
  const about = (id: string): { name: string; sub: string; ok: boolean } => {
    if (id === PC) return { name: T.pc, sub: local.length || !providers ? T.pcSub : T.none, ok: local.some(p => p.installed || p.running) };
    const p = providers?.find(x => x.kind === id);
    if (p) return { name: p.name, sub: p.running ? p.models[0] ?? '' : T.off, ok: p.running };
    const a = others.find(x => x.id === id);
    return { name: a?.name ?? id.replace(/^custom:/, ''), sub: a?.installed ? T.agent : id.startsWith('custom:') ? T.off : T.gone, ok: !!a?.installed };
  };
  const free = [PC, ...(providers ?? []).filter(p => p.kind.startsWith('custom:')).map(p => p.kind), ...others.filter(a => a.installed).map(a => a.id)].filter(id => !order.includes(id));
  return (
    <>
      <div className="grp">{T.title}</div>
      <p className="muted note">{T.lead}</p>
      <ol className="askorder" aria-label={T.title}>
        {order.map((id, i) => {
          const a = about(id);
          return (
            <li className="prov" key={id}>
              <span className="nth">{i + 1}</span>
              <span className={'dotc ' + (a.ok ? 'on' : 'off')} />
              <b>{a.name}</b>
              <span className="muted srvhost">{a.sub}</span>
              <span className="sp" />
              {order.length > 1 && <>
                <button className="btn ghost sm" disabled={!i} aria-label={T.up(a.name)} title={T.up(a.name)} onClick={() => move(i, -1)}><Ic n="up" sw={1.8} size={14} /></button>
                <button className="btn ghost sm" disabled={i === order.length - 1} aria-label={T.down(a.name)} title={T.down(a.name)} onClick={() => move(i, 1)}><Ic n="chevd" sw={1.8} size={14} /></button>
                <button className="btn ghost sm" aria-label={T.drop(a.name)} title={T.drop(a.name)} onClick={() => put(order.filter(o => o !== id))}><Ic n="trash" sw={1.8} size={14} /></button>
              </>}
            </li>
          );
        })}
      </ol>
      {free.length > 0 && <>
        <p className="muted note">{T.add}</p>
        <div className="askmore">{free.map(id => <button className="btn ghost sm" key={id} onClick={() => put([...order, id])}><Ic n="plus" sw={1.8} size={14} />{about(id).name}</button>)}</div>
      </>}
      <p className="muted note">{order.some(o => o !== PC) ? T.away : T.more}</p>
    </>
  );
}
