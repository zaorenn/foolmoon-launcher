// Settings ▸ MoonAgent: accounts connected with one press, in the user's own browser. OpenRouter does MoonAgent's work (Luna,
// src-tauri/src/router.rs); ChatGPT only talks and, by OpenAI's rules, is never part of what is paid for (src-tauri/src/chatgpt.rs).
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, on as hear, servers as SV, type Server } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { askLuna } from '../ui/look';
import { toLuna, useLuna } from '../ui/luna';
import { suggestFor } from './servers';
import { TEXT } from '../i18n/settings/accounts';
import './accounts.css';

type Stand = { id: string; model: string; month: number | null; left: number | null; problem: string };
type Gpt = { on: boolean; email: string; model: string; first?: boolean };
type Model = { slug: string; name: string };
const dollars = (L: string, n: number) => new Intl.NumberFormat(L, { style: 'currency', currency: 'USD', maximumFractionDigits: n < 1 && n > 0 ? 3 : 2 }).format(n);

export function AccountsCard({ L, flash, onUse, onChange }: { L: 'tr' | 'en'; flash: (t: string, bad?: boolean) => void; onUse: (kind: string, model: string) => void; onChange: () => void }) {
  const T = TEXT[L], luna = useLuna('router');
  const [router, setRouter] = useState<Stand | null>(null), [gpt, setGpt] = useState<Gpt | null>(null), [models, setModels] = useState<Model[]>([]);
  const [wait, setWait] = useState<'router' | 'gpt' | ''>(''), [err, setErr] = useState<{ of: string; text: string } | null>(null), [sure, setSure] = useState(false), [first, setFirst] = useState(false), [twice, setTwice] = useState(false);
  const look = () => invoke<Stand | null>('router_state').then(setRouter, () => {});
  useEffect(() => { look(); invoke<Gpt>('chatgpt_state').then(setGpt, () => {}); }, []);
  // OpenAI did not finish the first sign-in and its page is open once more: only the same account gets through there
  useEffect(() => { const u = hear('chatgpt-again', () => setTwice(true)); return () => { u.then(f => f()); }; }, []);
  const on = !!gpt?.on;
  useEffect(() => { if (on) invoke<Model[]>('chatgpt_models').then(m => setModels(m ?? []), e => setErr({ of: 'gpt', text: String(e) })); else setModels([]); }, [on]);
  useEffect(() => { if (!sure) return; const t = setTimeout(() => setSure(false), 2500); return () => clearTimeout(t); }, [sure]);

  const joinRouter = async () => {
    setErr(null); setWait('router');
    try {
      const r = await invoke<{ server: Server; models: string[] } | null>('router_connect');
      if (r) {
        const s = r.server.model ? r.server : await SV.save({ ...r.server, model: suggestFor('openrouter', r.models) });
        onUse('custom:' + s.id, s.model); onChange(); look(); flash(T.routerDone);
      }
    } catch (e) { setErr({ of: 'router', text: String(e) }); }
    setWait('');
  };
  const joinGpt = async (other: boolean) => {
    setErr(null); setTwice(false); setWait('gpt');
    try { const r = await invoke<Gpt | null>('chatgpt_connect', { other }); if (r) { setGpt(r); setFirst(!!r.first); } } catch (e) { setErr({ of: 'gpt', text: String(e) }); }
    setWait('');
  };
  const leave = async () => {
    if (!sure) { setSure(true); return; }
    setSure(false); setFirst(false);
    try { const told = await invoke<boolean>('chatgpt_leave'); setGpt(g => g && { ...g, on: false }); flash(told ? T.left1 : T.leftHalf, !told); } catch (e) { setErr({ of: 'gpt', text: String(e) }); }
  };
  const pick = (model: string) => { setGpt(g => g && { ...g, model }); invoke('chatgpt_model', { model }).catch(e => setErr({ of: 'gpt', text: String(e) })); };
  const waiting = (of: string) => wait === of && <p className="acw" role="status"><span>{of === 'gpt' && twice ? T.twice : T.wait}</span><button type="button" className="btn ghost sm" onClick={() => invoke('account_stop').catch(() => {})}>{T.stop}</button></p>;
  const wrong = (of: string) => err?.of === of && <p className="note bad" role="alert">{err.text}</p>;
  const sums = router && [router.month != null && T.month(dollars(L, router.month)), router.left != null && T.left(dollars(L, router.left))].filter(Boolean).join(' · ');

  return (
    <>
      <div className="grp">{T.title}</div>
      <section className="acct" aria-label={T.router}>
        <header><b>{T.router}</b>{!luna && <span className="badge">{T.luna}</span>}{router && <span className="acon"><i className={'dotc ' + (router.problem ? 'blood' : 'on')} />{router.problem ? '' : T.routerOn(router.model)}</span>}</header>
        <p>{T.routerSub}{!luna && ' ' + T.lunaSub}</p>
        {sums && <p className="acs">{sums}</p>}
        {router?.problem && <p className="note bad">{router.problem}</p>}
        {wait !== 'router' && <div className="acb">
          {(!router || router.problem) && <button type="button" className="btn sm" disabled={!!wait} onClick={async () => { if (luna || await askLuna()) joinRouter(); else toLuna(); }}>{!luna && <Ic n="lock" sw={2} size={13} />}{router ? T.again : T.routerGo}</button>}
          {router && <button type="button" className="btn ghost sm" onClick={() => api.open('https://openrouter.ai/settings/keys')}><Ic n="ext" sw={1.8} size={13} />{T.routerManage}</button>}
        </div>}
        {waiting('router')}{wrong('router')}
      </section>
      <section className="acct" aria-label="ChatGPT">
        <header><b>{T.gpt}</b>{on && <span className="acon"><i className="dotc on" />{T.gptOn}{gpt!.email && ' · ' + gpt!.email}</span>}</header>
        <p>{T.gptSub}</p>
        {first && <div className="acf" role="status"><b>{T.first}</b><p>{T.firstSub}</p><button type="button" className="btn sm" onClick={() => setFirst(false)}>{T.got}</button></div>}
        {wait !== 'gpt' && <div className="acb">
          {on ? <>
            <select className="sel" aria-label={T.model} value={gpt!.model} onChange={e => pick(e.target.value)}>
              <option value="">{T.auto}</option>
              {gpt!.model && !models.some(m => m.slug === gpt!.model) && <option value={gpt!.model}>{gpt!.model}</option>}
              {models.map(m => <option key={m.slug} value={m.slug}>{m.name}</option>)}
            </select>
            <button type="button" className="btn ghost sm" onClick={() => api.open('https://chatgpt.com/settings/usage')}><Ic n="ext" sw={1.8} size={13} />{T.manage}</button>
            <button type="button" className="btn ghost sm" onClick={leave}>{sure ? T.sure : T.leave}</button>
          </> : <>
            <button type="button" className="btn sm" disabled={!!wait} onClick={() => joinGpt(false)}>{T.gptGo}</button>
            {gpt?.email && <><span className="acm">{gpt.email}</span><button type="button" className="link" disabled={!!wait} onClick={() => joinGpt(true)}>{T.gptOther}</button></>}
          </>}
        </div>}
        {waiting('gpt')}{wrong('gpt')}
      </section>
    </>
  );
}
