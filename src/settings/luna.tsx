// Settings ▸ Luna: what it opens, the code that opens it, and, for whoever makes FoolMoon, new codes to give away.
import { useEffect, useState, type FormEvent } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { Logo } from '../ui/logo';
import type { LunaState } from '../ui/luna';
import { LunaModel } from './lunamodel';
import { TEXT } from '../i18n/settings/luna';
import './luna.css';

type Plan = { plan: 'month' | 'year' | 'tr-month' | 'tr-year'; amount: number; currency: string };
const price = (L: 'tr' | 'en', p: Plan, by = 1) => new Intl.NumberFormat(L === 'tr' ? 'tr-TR' : 'en-US', { style: 'currency', currency: p.currency }).format(p.amount / 100 / by);

export function LunaTab({ L, go }: { L: 'tr' | 'en'; go: (page: 'look' | 'notch' | 'moon' | 'account' | 'keys') => void }) {
  const T = TEXT[L];
  const [s, setS] = useState<LunaState | null>(null), [code, setCode] = useState(''), [err, setErr] = useState(''), [said, setSaid] = useState(''), [busy, setBusy] = useState(false), [made, setMade] = useState('');
  useEffect(() => { invoke<LunaState>('luna_state').then(setS).catch(() => {}); const off = on<LunaState>('luna', setS); return () => { off.then(f => f()); }; }, []);
  // what it costs is asked of whoever sells it; without an answer nothing is offered
  const [plans, setPlans] = useState<Plan[]>([]), [paying, setPaying] = useState(false);
  useEffect(() => { invoke<Plan[]>('luna_plans').then(p => { if (Array.isArray(p)) setPlans(p); }).catch(() => {}); }, []);
  const pay = async (plan: string | null) => { setErr(''); setSaid(''); setPaying(true); try { await invoke('luna_pay', { plan }); setSaid(plan ? T.paying : ''); } catch (x) { setErr(String(x)); } setPaying(false); };
  const use = async (e: FormEvent) => {
    e.preventDefault(); setErr(''); setSaid(''); setBusy(true);
    try { setS(await invoke<LunaState>('luna_use', { code })); setCode(''); setSaid(T.opened); } catch (x) { setErr(String(x)); }
    setBusy(false);
  };
  const free = async () => { setErr(''); setSaid(''); setBusy(true); try { setS(await invoke<LunaState>('luna_try')); setSaid(T.opened); } catch (x) { setErr(String(x)); } setBusy(false); };
  const make = async () => { setErr(''); setSaid(''); try { setMade(await invoke<string>('luna_code')); } catch (x) { setErr(String(x)); } };
  const copy = () => { navigator.clipboard.writeText(made).then(() => setSaid(T.copied), () => {}); };
  const left = s?.left ?? 0, time = left > 86_400 ? T.days(Math.ceil(left / 86_400)) : T.hours(Math.max(1, Math.ceil(left / 3600)));
  const parts = [['palette', T.grain, T.grainSub, 'look'], ['notch', T.notch, T.notchSub, 'notch'], ['mic', T.voice, T.voiceSub, 'notch'], ['link', T.router, T.routerSub, 'moon'], ['cam', T.replay, T.replaySub, 'keys']] as const;
  // in lira, paid once; or from anywhere, renewed until it is stopped. Whoever reads Turkish sees the first one first.
  const lira = plans.filter(p => p.plan.startsWith('tr-')), world = plans.filter(p => !p.plan.startsWith('tr-'));
  const sold = ([['tr', T.trT, T.trSub, lira], ['any', T.anyT, T.anySub, world]] as const).slice().sort((a, b) => (L === 'tr' ? 0 : a[0] < b[0] ? -1 : 1));
  return (
    <div className="lunap">
      <div className="luna-top"><Logo size={92} /><div><p className="luna-say">{T.sub} {T.first}</p>
        {s && <p className={'luna-is' + (s.has ? ' on' : '')} role="status">{s.forever ? T.forever : left > 0 ? `${T.on} · ${time}` : s.has ? T.on : s.tried ? T.over : plans.length ? T.off : T.soon}</p>}</div></div>
      <ul className="luna-parts">{parts.map(([icon, name, sub, page]) => <li key={name}><Ic n={icon as never} sw={1.8} size={20} /><span><b>{name}</b><small>{sub}</small></span><button type="button" className="btn ghost sm" onClick={() => { go(page); if (page === 'moon') setTimeout(() => document.querySelector('.acct')?.scrollIntoView({ block: 'center' }), 300); }}>{T.see}</button></li>)}</ul>
      {s?.trial && <div className="luna-buy"><b>{T.tryT}</b><p>{T.trySub}</p><div><button type="button" className="btn" disabled={busy} onClick={free}>{T.tryT}</button></div></div>}
      {s && !s.forever && !s.paid && plans.length > 0 && (
        <section className="luna-buy" aria-label={T.buyT}>
          <b>{T.buyT}</b><p>{s.account ? T.buySub : <>{T.signInBuy} <button type="button" className="link" onClick={() => go('account')}>{T.toAccount}</button></>}</p>
          {sold.map(([k, name, sub, list]) => list.length > 0 && (
            <section key={k} aria-label={name}>
              {sold.every(x => x[3].length > 0) && <h4>{name}</h4>}
              <div>{list.map(p => { const year = p.plan.endsWith('year'); return <button key={p.plan} type="button" className={'btn' + (year ? '' : ' ghost')} disabled={paying || !s.account} onClick={() => pay(p.plan)}><b>{k === 'tr' ? (year ? T.oneYear(price(L, p)) : T.oneMonth(price(L, p))) : year ? T.yearly(price(L, p)) : T.monthly(price(L, p))}</b>{year && <small>{T.each(price(L, p, 12))}</small>}</button>; })}</div>
              <p>{sub}</p>
            </section>
          ))}
        </section>
      )}
      {s?.paid && <div className="luna-buy"><b>{T.member}</b><p>{T.memberSub}</p><div><button type="button" className="btn ghost" disabled={paying} onClick={() => pay(null)}>{T.manage}</button></div></div>}
      {s && <LunaModel L={L} has={s.has} />}
      {s && !s.forever && (
        <form className="luna-code" onSubmit={use}>
          <label htmlFor="luna-code">{T.code}</label>
          <p>{s.account ? T.tied : <>{T.signIn} <button type="button" className="link" onClick={() => go('account')}>{T.toAccount}</button></>}</p>
          <span><input id="luna-code" value={code} placeholder={T.ph} spellCheck={false} autoComplete="off" onChange={e => { setCode(e.target.value); setErr(''); }} /><button type="submit" className="btn" disabled={busy || !code.trim() || !s.account}>{T.use}</button></span>
        </form>
      )}
      {s?.maker && (
        <div className="luna-code">
          <b>{T.makeT}</b><p>{T.makeSub}</p>
          {made && <output className="luna-made">{made}</output>}
          <span><button type="button" className={'btn' + (made ? ' ghost' : '')} onClick={make}>{T.make}</button>{made && <button type="button" className="btn" onClick={copy}>{T.copy}</button>}</span>
          <p>{T.warn}</p>
        </div>
      )}
      {err && <p className="err" role="alert">{err}</p>}
      {said && <p className="luna-said" role="status">{said}</p>}
    </div>
  );
}
