// Settings ▸ Luna: the card one gets, in its light, and under it what stays free and what Luna costs. One choice, one button that says the
// sum. What a launch price becomes later is said in words: no crossed-out price that was never asked, and no clock that runs out.
import { useRef, useState, type CSSProperties, type KeyboardEvent } from 'react';
import { Ic } from '../ui/icons';
import type { LunaState } from '../ui/luna';
import { wornCard } from '../ui/lunacard';
import { TEXT } from '../i18n/settings/luna';
import { TEXT as CARD_T } from '../i18n/settings/lunacard';
import { Card, CardActs, Light, useCard, useMine, Bench } from './lunacard';
import './lunaplans.css';

export type Plan = { plan: 'year' | 'month' | 'tr-year'; amount: number; currency: string; /** What it will cost once the launch is over. */ later?: number; /** Whoever buys now was there first. */ first?: boolean; /** Shown, and not sold yet. */ soon?: boolean };
const money = (L: 'tr' | 'en', p: Plan, amount = p.amount) => new Intl.NumberFormat(L === 'tr' ? 'tr-TR' : 'en-US', { style: 'currency', currency: p.currency, minimumFractionDigits: amount % 100 ? 2 : 0 }).format(amount / 100);

export function LunaPlans({ L, s, plans, paying, opened, pay, account }: { L: 'tr' | 'en'; s: LunaState; plans: Plan[]; paying: boolean; /** It has opened just now. */ opened: boolean; pay: (plan: string) => void; account: () => void }) {
  const T = TEXT[L], C = CARD_T[L], row = useRef<HTMLDivElement>(null), [chosen, setChosen] = useState(''), [card, set] = useCard(), { who } = useMine(), [back, setBack] = useState(false), [shop, setShop] = useState(false);
  // what is running can be made longer near its end (a year in the last 30 days, a month in the last 7); the gate says the same
  const renew = !!s.paid, order = L === 'tr' ? ['tr-year', 'year', 'month'] : ['year', 'month', 'tr-year'];
  const sold = s.forever ? [] : plans.filter(p => p.plan in T.plans && (!renew || s.left <= (p.plan === 'month' ? 7 : 30) * 86_400)).sort((a, b) => order.indexOf(a.plan) - order.indexOf(b.plan));
  const on = sold.find(p => p.plan === chosen) ?? sold.at(0), month = plans.find(p => p.plan === 'month'), days = s.days ?? 0, over = !s.has && days > 0;
  const title = !sold.length ? C.yours : renew ? T.renewT : T.buyT;
  const saved = (p: Plan) => (p.plan === 'year' && month?.currency === p.currency ? 12 * month.amount - p.amount : 0);
  const keys = (e: KeyboardEvent) => {
    const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!by || !on) return;
    e.preventDefault();
    const i = (sold.indexOf(on) + by + sold.length) % sold.length;
    setChosen(sold[i].plan); (row.current?.children[i] as HTMLElement | undefined)?.focus();
  };
  const long = on?.plan === 'month' ? 30 : 365, until = new Date(Date.now() + long * 864e5).toLocaleDateString(L === 'tr' ? 'tr-TR' : 'en-US', { day: 'numeric', month: 'long', year: 'numeric' });
  // before it is paid for the card shows what would be bought; afterwards what one has
  const held = { card: s.has && !shop ? wornCard(card, true, days) : card, who, seed: s.card ?? '', days: s.has || over || !on ? days : long, over: over && !shop, first: s.first || (!s.has && !!on?.first), says: s.has || over || !on ? undefined : T.until(until), moon: s.has || over ? undefined : long / 365 };
  return (
    <section className="luna-buy" aria-label={title}>
      <Light card={held.card} over={held.over} className={'lpn-stage' + (opened ? ' born' : '')}>
        <header><h3>{title}</h3>
          {sold.length > 1 && <div className="lpn-sw" role="radiogroup" aria-label={T.howLong} ref={row} onKeyDown={keys} style={{ '--n': sold.length, '--i': sold.indexOf(on!) } as CSSProperties}>
            {sold.map(p => <button key={p.plan} type="button" role="radio" aria-checked={p === on} tabIndex={p === on ? 0 : -1} onClick={() => setChosen(p.plan)}>{T.plans[p.plan]}</button>)}</div>}
        </header>
        {shop ? <Bench held={held} set={set} has={s.has} back={back} /> : <Card {...held} back={back} />}
        <CardActs held={held} back={back} setBack={setBack} shop={shop} setShop={setShop} />
        {on && !shop && <div className="lpn-pair">
          <div className="lpn-free"><h4>FoolMoon</h4><b>{money(L, on, 0)}</b><p>{T.stays}</p></div>
          <div className="lpn-luna"><div key={on.plan} className="lpn-sum"><h4>Luna{on.later && <i>{T.launch}</i>}</h4><b>{money(L, on)}</b><span>{on.plan === 'month' ? T.perMonth : T.perYear}</span>
            <p>{[saved(on) > 0 && T.saves(money(L, on, saved(on))), on.plan === 'tr-year' && T.lira, on.plan === 'month' && T.days30, on.later && T.later(money(L, on, on.later))].filter(Boolean).join('. ')}.</p></div>
            {on.soon ? <button type="button" className="lpn-go" disabled>{T.soonBuy}</button> : s.account && s.second
              ? <button type="button" className="lpn-go" disabled={paying} onClick={() => pay(on.plan)}>{renew ? T.goRenew : T.goBuy}</button>
              : <><p className="lpn-first">{s.account ? T.secondBuy : T.signInBuy}</p><button type="button" className="lpn-go" onClick={account}>{s.account ? T.toSecond : T.toAccount}</button></>}
          </div>
        </div>}
      </Light>
      {on?.first && !s.first && <p className="lpn-note"><Ic n="star" sw={1.9} size={15} />{T.firstSub}</p>}
      {!s.has && <p className="lpn-note">{over ? C.ended : C.tryIt}</p>}
      {on && <ul className="lpn-sure">{([['refresh', T.sureOnce], ['undo', T.sureBack], ['lock', T.sureCard]] as const).map(([i, t]) => <li key={i}><Ic n={i} sw={1.9} size={15} />{t}</li>)}</ul>}
    </section>
  );
}
