// Settings ▸ Achievements: what FoolMoon can do, as small goals, and what they open for the profile. Counted in src-tauri/src/trophies.rs.
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, settings } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { T as ALL } from '../i18n/settings/trophies';
import { T as CALL } from '../i18n/call/main';
import { G, type Goal, MoonAt, set, Tag, useTrophies } from '../call/tags';
import { Moon } from '../ui/moon';
import { Field, Toggle } from './field';
import { CardBox } from './sharecard';
import './trophies.css';

const T = ALL[lang()], C = CALL[lang()];
const GROUPS = ['start', 'hands', 'moon', 'day', 'style', 'call', 'play', 'safe', 'secret'];
const NAMES: Record<string, Record<string, string>> = { ink: G.inks, edge: C.pfEdges, cover: C.pfCovers, effect: C.pfEffects };

function show(go: string, goTab: (t: string) => void) {
  if (go === 'launcher') return void settings.tryKey('launcher').catch(() => {});
  if (go === 'play') return void invoke('play_open').catch(() => {});
  if (go === 'call') return void invoke('call_open', { conv: null }).catch(() => {});
  goTab(go);
}

function Row({ g, fresh, goTab }: { g: Goal; fresh: boolean; goTab: (t: string) => void }) {
  const has = g.at.length, hidden = g.group === 'secret' && !has, next = g.steps[Math.min(has, g.steps.length - 1)], all = has >= g.steps.length;
  if (hidden) return <div className="tr-row shut"><span className="tr-ic"><Ic n="lock" sw={1.8} size={16} /></span><span className="tr-t"><b>{T.secret}</b><small>{T.secretSub}</small></span></div>;
  return (
    <div className={'tr-row' + (has ? ' has s' + has : '')}>
      <span className="tr-ic"><Ic n={g.icon} sw={1.8} size={16} /></span>
      <span className="tr-t">
        <b>{g.name}{has > 0 && g.steps.length > 1 && <em>{T.step(has)}</em>}{fresh && <em className="new">{T.now}</em>}</b><small>{g.how}</small>
        <span className="tr-bar"><progress max={next} value={Math.min(g.n, next)} aria-label={g.name} /><small>{all ? T.all : `${Math.min(g.n, next).toLocaleString(lang())} / ${next.toLocaleString(lang())}`}</small></span>
      </span>
      {has > 0 ? <Tag id={`${g.id}.${has}`} /> : g.go && <button type="button" className="btn ghost sm" aria-label={`${T.show}: ${g.name}`} onClick={() => show(g.go, goTab)}>{T.show}</button>}
    </div>
  );
}

/** What a month says: how many days of it, and the six things done most beside how often one usually does them. */
export function told(m: Record<string, number>, goals: Goal[]) {
  const usual = (id: string) => goals.find(g => g.id === id)?.steps[0] ?? 1;
  return Object.keys(m).filter(id => m[id] > 0 && T.did[id]).sort((a, b) => m[b] / usual(b) - m[a] / usual(a)).slice(0, 6);
}
function MonthCard({ months, goals, onClose, flash }: { months: Record<string, Record<string, number>>; goals: Goal[]; onClose: () => void; flash: (t: string, bad?: boolean) => void }) {
  const all = Object.keys(months).sort().reverse(), [at, setAt] = useState(all[0]);
  const m = months[at], [y, mo] = at.split('-').map(Number), days = Math.max(1, m.days ?? 0), things = told(m, goals);
  const name = (k: string) => { const [y, mo] = k.split('-').map(Number); return new Date(y, mo - 1).toLocaleDateString(lang(), { month: 'long', year: 'numeric' }); };
  return <CardBox title={T.month} sub={T.monthSub} code="" name={`FoolMoon ${at}`} onClose={onClose} flash={flash}
    pic={<div className="tr-month">
      {/* (the moon is as full as the month was) */}
      <div className="tr-sky"><Moon p={0.5 * Math.min(1, days / new Date(y, mo, 0).getDate())} size={250} light="var(--pc)" dark="rgb(255 255 255 / .07)" /><b>{T.days(days)}</b></div>
      <div className="tr-told"><h4>{name(at)}</h4>
        {things.length ? <ul className={things.length < 4 ? 'few' : ''}>{things.map(id => <li key={id}><Ic n={goals.find(g => g.id === id)?.icon ?? 'star'} sw={1.8} size={17} /><b>{m[id].toLocaleString(lang())}</b><span>{T.did[id]}</span></li>)}</ul> : <p>{T.little}</p>}
        <div className="pc-foot"><Moon p={0.3} size={30} light="var(--pc)" dark="rgb(255 255 255 / .14)" /><span><b>FoolMoon</b><small>{T.free}</small></span></div></div>
    </div>}
    more={all.length > 1 && <select className="inp tr-pick" value={at} aria-label={T.pick} onChange={e => setAt(e.target.value)}>{all.map(k => <option key={k} value={k}>{name(k)}</option>)}</select>} />;
}

export function TrophiesTab({ goTab, flash }: { goTab: (t: string) => void; flash: (t: string, bad?: boolean) => void }) {
  const t = useTrophies(), [sure, setSure] = useState(false), [fresh, setFresh] = useState<string[]>([]), [card, setCard] = useState(false);
  const change = (what: string) => invoke<Parameters<typeof set>[0]>('trophies_set', { what }).then(set, () => {});
  // (what is new is marked while one looks at it, and only then)
  useEffect(() => { if (t?.new.length) { setFresh(f => [...f, ...t.new]); change('seen'); } }, [t]);
  if (!t) return null;
  const open = t.goals.filter(g => g.at.length).length, to = t.phases[t.phase + 1], from = t.phases[t.phase];
  return <>
    <p className="pv-lead">{T.lead}</p>
    <div className="tr-top">
      <MoonAt phase={t.phase} size={76} />
      <span><b>{t.names[t.phase]}</b><small>{T.points(t.points)} · {T.done(open, t.goals.length)}</small>
        <progress max={to ? to - from : 1} value={to ? t.points - from : 1} aria-label={t.names[t.phase]} /><small>{to ? T.next(to - t.points, t.names[t.phase + 1]) : T.top}</small></span>
      <button type="button" className="btn" onClick={() => settings.open('call').catch(() => {})}><Ic n="star" sw={1.8} size={14} />{T.wear}</button>
      {Object.keys(t.months ?? {}).length > 0 && <button type="button" className="btn ghost" onClick={() => setCard(true)}><Ic n="image" sw={1.8} size={14} />{T.month}</button>}
    </div>
    {card && <MonthCard months={t.months!} goals={t.goals} onClose={() => setCard(false)} flash={flash} />}
    {t.maker && <p className="tr-maker"><Tag id="maker" />{T.maker}</p>}
    {GROUPS.map(k => { const list = t.goals.filter(g => g.group === k); return list.length > 0 && <section key={k} className="tr-g" aria-label={T.groups[k]}><h3>{T.groups[k]}<small>{list.filter(g => g.at.length).length}/{list.length}</small></h3><div>{list.map(g => <Row key={g.id} g={g} fresh={fresh.some(n => n.startsWith(g.id + '.'))} goTab={goTab} />)}</div></section>; })}
    <section className="tr-g" aria-label={T.opens}><h3>{T.opens}</h3><p className="pv-lead">{T.opensSub}</p>
      <ul className="tr-won">{t.earned.map(e => <li key={e.kind + e.id} className={e.open ? 'open' : ''}><MoonAt phase={e.phase} size={20} /><span><b>{NAMES[e.kind]?.[e.id] ?? e.id}</b><small>{T.kinds[e.kind]} · {e.open ? T.got : T.at(t.names[e.phase])}</small></span>{!e.open && <Ic n="lock" size={13} />}</li>)}</ul></section>
    <Field title={T.count} sub={T.countSub} warn={t.off ? T.off : undefined}><Toggle on={!t.off} onChange={v => change(v ? 'on' : 'off')} /></Field>
    <Field title={T.tell} sub={T.tellSub}><Toggle on={!t.silent} onChange={v => change(v ? 'loud' : 'silent')} /></Field>
    <button type="button" className="btn ghost" onBlur={() => setSure(false)} onClick={() => { if (!sure) return setSure(true); setSure(false); setFresh([]); change('clear'); }}><Ic n="refresh" sw={1.8} size={14} />{sure ? T.sure : T.clear}</button>
  </>;
}
