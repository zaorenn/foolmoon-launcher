// What the shops have: their offers, Epic's free games, a search in all of them, the games that are followed, and the downloads they do.
import { useCallback, useEffect, useMemo, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { loose } from '../ui/text';
import { Art, cost, day, type Game, type Lib, type Load, type Look, money, type Price, size, T } from './parts';

type Deal = { name: string; steam: string; art: string; price: Price };
type Gift = { name: string; art: string; soon: boolean; from: number | null; until: number | null; url: string };
type Deals = { list: Deal[]; free: Gift[]; silent: string[]; money: string };

const Nothing = ({ icon, title, sub, children }: { icon: string; title: string; sub?: string; children?: React.ReactNode }) => <div className="nothing"><Ic n={icon} size={34} sw={1.4} /><b>{title}</b>{sub && <p>{sub}</p>}{children}</div>;
export { Nothing };

/** Whether a shop's game is in the library already. */
const ownedBy = (games: Game[]) => { const ids = new Set(games.filter(g => !g.unsure).map(g => g.id)), names = new Set(games.filter(g => !g.unsure).map(g => loose(g.name))); return (d: { steam: string; name: string }) => (!!d.steam && ids.has('steam:' + d.steam)) || names.has(loose(d.name)); };

export function DealsPage({ lib, open, say }: { lib: Lib; open: (l: Look) => void; say: (s: string, bad?: boolean) => void }) {
  const [d, setD] = useState<Deals | null>(null);
  const [bad, setBad] = useState('');
  const [shop, setShop] = useState('');
  const [sort, setSort] = useState<'pick' | 'off' | 'price'>('pick');
  const [q, setQ] = useState('');
  const [hits, setHits] = useState<Look[] | null>(null);
  const load = useCallback(() => { setBad(''); invoke<Deals>('play_deals').then(setD, e => setBad(String(e))); }, []);
  useEffect(() => { load(); }, [load]);
  useEffect(() => {
    setHits(null);
    if (q.trim().length < 2) return;
    let live = true;
    const t = setTimeout(() => { invoke<Look[]>('play_search', { q }).then(x => { if (live) setHits(x); }, e => { if (live) { setHits([]); say(String(e), true); } }); }, 350);
    return () => { live = false; clearTimeout(t); };
  }, [q, say]);
  const mine = useMemo(() => ownedBy(lib.games), [lib.games]);
  const shops = useMemo(() => [...new Set(d?.list.map(x => x.price.shop) ?? [])], [d]);
  const list = useMemo(() => {
    const l = (d?.list ?? []).filter(x => !shop || x.price.shop === shop);
    if (sort === 'off') return [...l].sort((a, b) => b.price.off - a.price.off);
    if (sort === 'price') return [...l].sort((a, b) => (a.price.here ?? 1e9) - (b.price.here ?? 1e9));
    // one from each shop in turn, so that no shop fills the first rows
    const by = shops.map(s => l.filter(x => x.price.shop === s)), out: Deal[] = [];
    for (let i = 0; out.length < l.length; i++) for (const b of by) if (b[i]) out.push(b[i]);
    return out;
  }, [d, shop, shops, sort]);
  const searching = q.trim().length > 1;
  return (
    <div className="page">
      <div className="bar"><label className="mpfind"><Ic n="search" size={17} /><input value={q} maxLength={80} placeholder={T.findAll} aria-label={T.findAll} onChange={e => setQ(e.target.value)} onKeyDown={e => { if (e.key === 'Escape' && q) { e.stopPropagation(); setQ(''); } }} />{q && <button title={T.clear} aria-label={T.clear} onClick={() => setQ('')}><Ic n="x" size={14} /></button>}</label></div>
      {searching ? <>
        <h2>{T.results(q.trim())}</h2>
        {!hits ? <p className="wait">{T.priceLooks}</p> : hits.length ? <ul className="hits">{hits.map(h => <li key={h.name}><button onClick={() => open({ ...h, game: lib.games.find(g => g.id === 'steam:' + h.steam) })}><Art url={h.art} name={h.name} /><b>{h.name}</b>{mine(h) && <em>{T.own}</em>}</button></li>)}</ul> : <Nothing icon="search" title={T.noResults} />}
      </> : bad ? <Nothing icon="alert" title={bad}><button className="mpb" onClick={load}>{T.again}</button></Nothing> : !d ? <p className="wait">{T.dealsLook}</p> : <>
        {d.free.length > 0 && <><h2>{T.gifts}</h2><ul className="gifts">{d.free.map(g => <li key={g.name}><button title={T.toShop('Epic')} onClick={() => { invoke('play_shop', { url: g.url }).catch(e => say(String(e), true)); }}><Art url={g.art} name={g.name} /><span><b>{g.name}</b><small className={g.soon ? '' : 'free'}>{g.soon ? T.soon(g.from ? day(g.from) : '') : g.until ? T.until(day(g.until)) : T.free}</small></span></button></li>)}</ul></>}
        <div className="chips" role="group" aria-label={T.shops}>{['', ...shops].map(s => <button key={s} aria-pressed={shop === s} onClick={() => setShop(s)}>{s || T.all}</button>)}<span className="grow" /><span className="seg" role="group" aria-label={T.sort}>{([['pick', T.byPick], ['off', T.byOff], ['price', T.byPrice]] as const).map(([k, t]) => <button key={k} aria-pressed={sort === k} onClick={() => setSort(k)}>{t}</button>)}</span></div>
        <ul className="deals">{list.map(x => <li key={x.price.shop + x.name}><button onClick={() => open({ name: x.name, steam: x.steam, art: x.art, game: lib.games.find(g => g.id === 'steam:' + x.steam) })}>
          <Art url={x.art} name={x.name} />
          <span className="what"><b>{x.name}</b><small>{[x.price.shop, x.price.us && T.us, mine(x) && T.own].filter(Boolean).join(' · ')}</small></span>
          <span className="sum"><i className="off">−{x.price.off}%</i><s>{money(x.price.was, x.price.cur)}</s><b>{cost(x.price, d.money)}</b></span>
        </button></li>)}</ul>
        <p className="low">{[T.from, d.silent.length > 0 && T.silent(d.silent.join(', '))].filter(Boolean).join(' · ')}</p>
      </>}
    </div>
  );
}

export function WishPage({ lib, open }: { lib: Lib; open: (l: Look) => void }) {
  if (!lib.wish.length) return <div className="page"><Nothing icon="bell" title={T.wishNone} sub={T.wishNoneSub} /></div>;
  const list = [...lib.wish].sort((a, b) => (b.best?.off ?? -1) - (a.best?.off ?? -1));
  return (
    <div className="page"><ul className="deals">{list.map(w => {
      const p = w.best;
      return <li key={w.steam + w.name}><button onClick={() => open({ name: w.name, steam: w.steam, art: w.art, game: lib.games.find(g => g.id === 'steam:' + w.steam) })}>
        <Art url={w.art} name={w.name} />
        <span className="what"><b>{w.name}</b><small>{p ? [p.shop, p.us && T.us, w.target !== null && T.aim(w.target.toLocaleString())].filter(Boolean).join(' · ') : T.waits}</small></span>
        {p && <span className="sum">{p.off > 0 && <i className="off">−{p.off}%</i>}{p.off > 0 && <s>{money(p.was, p.cur)}</s>}<b>{p.now === 0 ? T.free : money(p.now, p.cur)}</b></span>}
      </button></li>;
    })}</ul></div>
  );
}

export function LoadsPage({ loads, act }: { loads: Load[]; act: (id: string) => void }) {
  if (!loads.length) return <div className="page"><Nothing icon="down" title={T.loadsNone} sub={T.loadsNoneSub} /></div>;
  return (
    <div className="page"><ul className="pulls">{loads.map(l => {
      const part = l.total > 0 ? l.done / l.total : 0;
      return <li key={l.id}><Art id={l.id} name={l.name} /><div><b>{l.name}</b><small title={l.about ? T.about : undefined}>{[l.store, T.states[l.state] ?? l.state, l.total > 0 && (l.about ? '≈ ' : '') + T.of(size(l.done), size(l.total))].filter(Boolean).join(' · ')}</small>
        <span className="meter" role="progressbar" aria-label={l.name} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(part * 100)}><i style={{ transform: `scaleX(${part})` }} /></span></div>
        <button className="mpb" onClick={() => act(l.id)}>{T.openShop(l.store)}</button></li>;
    })}</ul></div>
  );
}
