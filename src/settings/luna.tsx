// Settings ▸ Luna: what it opens, the code that opens it, and, for whoever makes FoolMoon, new codes to give away.
import { useEffect, useRef, useState, type FormEvent } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { on } from '../ui/bridge';
import { Logo } from '../ui/logo';
import type { LunaState } from '../ui/luna';
import { SUPPORT, writeUs } from '../ui/support';
import { LunaModel } from './lunamodel';
import { LunaPlans, type Plan } from './lunaplans';
import { LunaStage, type Page } from './lunastage';
import { TEXT } from '../i18n/settings/luna';
import './luna.css';

export function LunaTab({ L, go }: { L: 'tr' | 'en'; go: (page: Page) => void }) {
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
  const [asking, setAsking] = useState(false);
  const refund = async () => { setErr(''); setSaid(''); setPaying(true); try { setS(await invoke<LunaState>('luna_refund')); setSaid(T.refunded); } catch (x) { setErr(String(x)); } setAsking(false); setPaying(false); };
  const make = async () => { setErr(''); setSaid(''); try { setMade(await invoke<string>('luna_code')); } catch (x) { setErr(String(x)); } };
  const copy = () => { navigator.clipboard.writeText(made).then(() => setSaid(T.copied), () => {}); };
  const left = s?.left ?? 0, time = left > 86_400 ? T.days(Math.ceil(left / 86_400)) : T.hours(Math.max(1, Math.ceil(left / 3600)));
  // it opened while this page was being looked at: a moment of its own
  const [opened, setOpened] = useState(false), had = useRef<boolean>(null);
  useEffect(() => {
    if (!s) return;
    if (had.current === false && s.has) setOpened(true);
    had.current = s.has;
  }, [s]);
  useEffect(() => { if (!opened) return; const t = window.setTimeout(() => setOpened(false), 2800); return () => clearTimeout(t); }, [opened]);
  return (
    <div className="lunap">
      <div className="luna-top"><Logo size={92} /><div><p className="luna-say">{T.sub} {T.first}</p>
        {s && <p className={'luna-is' + (s.has ? ' on' : '')} role="status">{s.forever ? T.forever : left > 0 ? `${T.on} · ${time}` : s.has ? T.on : s.tried ? T.over : plans.length && !plans[0].soon ? T.off : T.soon}</p>}</div></div>
      <LunaStage L={L} go={go} opened={opened} />
      {s?.full && <p className="luna-full" role="status">{T.full}</p>}
      {s?.trial && <div className="luna-try"><div><b>{T.tryFirst}</b><p>{T.trySub}</p></div><button type="button" className="btn" disabled={busy} onClick={free}>{T.tryT}</button></div>}
      {s && <LunaPlans L={L} s={s} plans={plans} paying={paying} opened={opened} pay={pay} account={() => go('account')} />}
      {s?.paid && <div className="luna-mine"><b>{T.member}</b><p role={asking ? 'alert' : undefined}>{asking ? T.refundSure(Math.max(1, Math.ceil((s.back ?? 0) / 86_400))) : T.memberSub}</p><div>{asking
        ? <><button type="button" className="btn" disabled={paying} onClick={() => setAsking(false)}>{T.refundNo}</button><button type="button" className="btn ghost" disabled={paying} onClick={refund}>{T.refundYes}</button></>
        : <><button type="button" className="btn ghost" disabled={paying} onClick={() => pay(null)}>{T.manage}</button>{SUPPORT && <button type="button" className="btn ghost" onClick={() => writeUs('Luna')}>{T.help}</button>}{!!s.back && <button type="button" className="btn ghost" disabled={paying} onClick={() => setAsking(true)}>{T.refund}</button>}</>}</div></div>}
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
