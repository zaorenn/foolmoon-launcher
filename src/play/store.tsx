// The shop window: what all shops have, each game once and with its lowest price. The pointer resting on a game shows it moving; a
// press opens what every shop asks for it. The shops are asked page by page, as far as one looks.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { loose } from '../ui/text';
import { Art, cost, day, type Found, type Game, Glance, type Lib, type Look, money, type Price, shopName, T } from './parts';
import { Nothing } from './shops';

type Row = { key: string; name: string; steam: string; art: string; prices: Price[] };
type Shelf = { list: Row[]; more: boolean; silent: string[]; money: string };
type Gift = { name: string; art: string; soon: boolean; from: number | null; until: number | null; url: string };
type Kind = 'deal' | 'top' | 'new' | 'free';
type Say = (s: string, bad?: boolean) => void;

const KINDS: [Kind, string][] = [['deal', T.onSale], ['top', T.top], ['new', T.fresh], ['free', T.free]];
const SHOPS = ['', 'Steam', 'Epic', 'GOG', 'Microsoft', 'Fanatical', 'Green Man Gaming', 'Gamesplanet', 'GameBillet', 'GamersGate', 'IndieGala', 'DreamGame', 'WinGameStore', 'AllYouPlay', 'Ubisoft'];
const DOLLARS = [1, 2, 3, 5, 8, 10, 15, 20, 30, 40, 60];
const idOf = (r: Row) => (r.steam ? 'steam:' + r.steam : r.key);
const one = (a: Row, b: Row) => (a.steam && b.steam ? a.steam === b.steam : a.key === b.key);

/** Whether a shop's game is in the library already. */
const ownedBy = (games: Game[]) => { const ids = new Set(games.filter(g => !g.unsure).map(g => g.id)), names = new Set(games.filter(g => !g.unsure).map(g => loose(g.name))); return (d: { steam: string; name: string }) => (!!d.steam && ids.has('steam:' + d.steam)) || names.has(loose(d.name)); };

/* What every shop asks for a game, for the games that are seen: twelve in one question, one question at a time. Kept for half an hour,
   as the engine keeps it, so that a game has the same price here and on its own page. */
const filled = new Map<string, { at: number; f: Found }>();
const waiting = new Map<string, Row>();
/** Where each stands on the page: the upper ones are asked for first. */
const place = new Map<string, number>();
const heard = new Set<() => void>();
let asking = false, soon = 0;
/** The games in sight; one that a shop did not answer for is asked again in a while, a few times. */
const seen = new Map<string, Row>();
const tries = new Map<string, number>();
const AGAIN = 45_000;
const fresh = (id: string) => { const x = filled.get(id); return x && Date.now() - x.at < 1.7e6 ? x.f : undefined; };
function ask() {
  soon = 0;
  if (asking || !waiting.size) return;
  asking = true;
  const some = [...waiting].sort((a, b) => (place.get(a[0]) ?? 0) - (place.get(b[0]) ?? 0)).slice(0, 12);
  some.forEach(([k]) => waiting.delete(k));
  invoke<Found[]>('play_fill', { games: some.map(([, r]) => ({ name: r.name, steam: r.steam })) })
    .then(l => { some.forEach(([k], i) => { if (l[i]) filled.set(k, { at: Date.now(), f: l[i] }); }); heard.forEach(f => f()); again(some.filter((_, i) => l[i]?.silent.length)); }, () => {})
    .finally(() => { asking = false; ask(); });
}
function again(l: [string, Row][]) {
  if (l.length) setTimeout(() => { for (const [k] of l) { const r = seen.get(k), n = tries.get(k) ?? 0; if (r && n < 3) { tries.set(k, n + 1); want(k, r); } } }, AGAIN);
}
const want = (id: string, r: Row) => { waiting.set(id, r); soon ||= window.setTimeout(ask, 120); };
const fill = (r: Row) => {
  const id = idOf(r), f = fresh(id);
  seen.set(id, r);
  if (!f || (f.silent.length && Date.now() - filled.get(id)!.at > AGAIN)) want(id, r);
  return () => { seen.delete(id); waiting.delete(id); };
};

/** All that is known of a game's prices, the cheapest first. A shop that did not answer keeps the price its list told. */
function pricesOf(r: Row): Price[] {
  const f = fresh(idOf(r));
  if (!f) return r.prices;
  const more = f.silent.length ? r.prices.filter(p => !f.prices.some(x => x.shop === p.shop)) : [];
  const l = [...f.prices, ...more];
  return l.length ? l.sort((a, b) => (a.here ?? 1e12) - (b.here ?? 1e12) || +a.us - +b.us) : r.prices;
}

function Card({ r, at, shop, home, own, on, open }: { r: Row; at: number; shop: string; home: string; own: boolean; on: boolean; open: () => void }) {
  const box = useRef<HTMLLIElement>(null);
  const [rest, setRest] = useState(false);
  const t = useRef(0);
  useEffect(() => {
    let off = () => {};
    const see = new IntersectionObserver(e => { off(); off = e.at(-1)!.isIntersecting ? fill(r) : () => {}; }, { rootMargin: '120px' });
    see.observe(box.current!);
    return () => { see.disconnect(); off(); clearTimeout(t.current); };
  }, [r]);
  useEffect(() => { place.set(idOf(r), at); }, [r, at]);
  const l = pricesOf(r), p = l[0], known = fresh(idOf(r))?.silent.length === 0;
  // the others in one line: the shop one is in first
  const rest2 = l.slice(1).sort((a, b) => +(b.shop === shop) - +(a.shop === shop)), few = rest2.slice(0, 2);
  const enter = () => { clearTimeout(t.current); t.current = window.setTimeout(() => setRest(true), 260); };
  const leave = () => { clearTimeout(t.current); setRest(false); };
  return (
    <li ref={box}><button className={on ? 'on' : ''} onClick={open} onPointerEnter={e => { if (e.pointerType !== 'touch') enter(); }} onPointerLeave={leave} onFocus={e => { if (e.currentTarget.matches(':focus-visible')) enter(); }} onBlur={leave}>
      <span className="pic"><Art url={r.art} name={r.name} />{rest && <Glance name={r.name} steam={r.steam} />}{own && <em>{T.own}</em>}</span>
      <b className="name">{r.name}</b>
      <span className="best"><strong>{cost(p, home)}</strong><span>{shopName(p.shop)}</span>{p.us && p.now > 0 && <span className="us" title={T.usSub}>{T.us}</span>}{p.off > 0 && <i className="off">−{p.off}%</i>}</span>
      <small>{few.length ? few.map(x => `${shopName(x.shop)} ${cost(x, home)}`).join(' · ') + (rest2.length > 2 ? ` · ${T.andMore(rest2.length - 2)}` : '') : known ? T.onlyHere : fresh(idOf(r)) ? T.someSilent : T.priceLooks}</small>
    </button></li>
  );
}

export function StorePage({ lib, q, look, open, say }: { lib: Lib; q: string; look: Look | null; open: (l: Look) => void; say: Say }) {
  const [kind, setKind] = useState<Kind>('deal');
  const [shop, setShop] = useState('');
  const [sort, setSort] = useState<'pick' | 'off' | 'price'>('pick');
  const [top, setTop] = useState(DOLLARS.length);
  const [rows, setRows] = useState<Row[] | null>(null);
  const [home, setHome] = useState('USD');
  const [more, setMore] = useState(false);
  const [bad, setBad] = useState('');
  const [silent, setSilent] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [gifts, setGifts] = useState<Gift[]>([]);
  const [, hear] = useState(0);
  const run = useRef({ n: 0, page: 0, busy: false, dry: 0 });
  const end = useRef<HTMLDivElement>(null);
  const word = q.trim().length > 1 ? q.trim() : '';
  const pass = shop === 'Microsoft';

  useEffect(() => { const f = () => hear(n => n + 1); heard.add(f); return () => { heard.delete(f); }; }, []);
  useEffect(() => { invoke<Gift[]>('play_gifts').then(setGifts, () => {}); }, []);
  const next = useCallback((first: boolean) => {
    const r = run.current;
    if (r.busy && !first) return;
    if (first) { r.n++; r.page = 0; r.dry = 0; }
    const n = r.n;
    r.busy = true; setBusy(true); setBad('');
    const got = word ? invoke<Shelf>('play_search', { q: word }) : invoke<Shelf>('play_shelf', { kind: pass ? 'top' : kind, shop, page: r.page });
    got.then(s => {
      if (r.n !== n) return;
      r.page++;
      setHome(s.money); setMore(s.more); setSilent(s.silent);
      setRows(old => { const out = first || !old ? [] : [...old]; for (const x of s.list) if (!out.some(o => one(o, x))) out.push(x); r.dry = out.length > (old?.length ?? 0) || first ? 0 : r.dry + 1; return out; });
    }, e => { if (r.n === n) { setBad(String(e)); setMore(false); } }).finally(() => { if (r.n === n) { r.busy = false; setBusy(false); } });
  }, [kind, shop, word, pass]);
  useEffect(() => { setRows(null); setMore(false); const t = setTimeout(() => next(true), word ? 350 : 0); return () => { clearTimeout(t); run.current.n++; }; }, [next, word]);

  const mine = useMemo(() => ownedBy(lib.games), [lib.games]);
  // the steps of the price, in one's own money
  const rate = useMemo(() => { if (home === 'USD') return 1; const p = rows?.flatMap(r => r.prices).find(x => x.cur === 'USD' && x.here && x.now > 0); return p ? p.here! / p.now : 0; }, [rows, home]);
  const cap = (i: number) => { const v = DOLLARS[i] * rate, d = 10 ** Math.max(0, Math.floor(Math.log10(v)) - 1); return Math.round(v / d) * d; };
  const most = top < DOLLARS.length && rate ? cap(top) : Infinity;
  // (put in order when it is asked for and not when a price comes, or the games would jump away from the pointer)
  const order = useMemo(() => {
    const l = rows ?? [];
    if (sort === 'pick') return l;
    const k = new Map(l.map(r => { const p = pricesOf(r)[0]; return [r, sort === 'off' ? -p.off : p.here ?? 1e12]; }));
    return [...l].sort((a, b) => k.get(a)! - k.get(b)!);
  }, [rows, sort]);
  const list = order.filter(r => most === Infinity || (pricesOf(r)[0].here ?? Infinity) <= most);

  useLayoutEffect(() => {
    if (!more || busy || !end.current) return;
    const see = new IntersectionObserver(e => { if (e.some(x => x.isIntersecting) && run.current.dry < 4 && run.current.page < 40) next(false); }, { rootMargin: '700px' });
    see.observe(end.current);
    return () => see.disconnect();
  }, [more, busy, next, list.length]);

  const openRow = (r: Row) => open({ name: r.name, steam: r.steam, art: r.art, buy: true, game: lib.games.find(g => (r.steam ? g.id === 'steam:' + r.steam : loose(g.name) === loose(r.name))) });
  const free = !word && (!shop || shop === 'Epic') && (kind === 'deal' || kind === 'free') ? gifts : [];
  return (
    <div className="store">
      <aside aria-label={T.shops}>
        <div role="group" aria-label={T.shops}>{SHOPS.map(s => <button key={s} aria-pressed={!word && shop === s} disabled={!!word} onClick={() => setShop(s)}>{s ? shopName(s) : T.everyShop}</button>)}</div>
        {rate > 0 && <label className="most"><b>{T.priceMost}</b><input type="range" min={0} max={DOLLARS.length} step={1} value={top} aria-valuetext={most === Infinity ? T.anyPrice : money(most, home)} onChange={e => setTop(+e.target.value)} /><small>{most === Infinity ? T.anyPrice : T.upTo(money(most, home).replace(/[.,]00/, ''))}</small></label>}
      </aside>
      <div className="page">
        <div className="chips">
          {word ? <h2 className="first">{T.results(word)}</h2> : pass ? <p className="low">{T.passOnly}</p> : <span role="group" aria-label={T.lists}>{KINDS.map(([k, t]) => <button key={k} aria-pressed={kind === k} onClick={() => setKind(k)}>{t}</button>)}</span>}
          <span className="grow" />
          <span className="seg" role="group" aria-label={T.sort}>{([['pick', T.byPick], ['off', T.byOff], ['price', T.byPrice]] as const).map(([k, t]) => <button key={k} aria-pressed={sort === k} onClick={() => setSort(k)}>{t}</button>)}</span>
        </div>
        {free.length > 0 && <section aria-label={T.gifts}><h2 className="first">{T.gifts}</h2><ul className="gifts">{free.map(g => <li key={g.name}><button title={T.toShop('Epic')} onClick={() => { invoke('play_shop', { url: g.url }).catch(e => say(String(e), true)); }}><Art url={g.art} name={g.name} /><span><b>{g.name}</b><small className={g.soon ? '' : 'free'}>{g.soon ? g.from ? T.soon(day(g.from)) : '' : [T.free, g.until && T.until(day(g.until))].filter(Boolean).join(' · ')}</small></span></button></li>)}</ul></section>}
        {bad && !rows ? <Nothing icon="alert" title={bad}><button className="mpb" onClick={() => next(true)}>{T.again}</button></Nothing>
          : !rows ? <ul className="window" aria-busy="true" aria-label={T.shopsLook}>{Array.from({ length: 9 }, (_, i) => <li key={i} className="ghost" />)}</ul>
          : list.length ? <ul className="window">{list.map((r, i) => <Card key={idOf(r)} r={r} at={i} shop={shop} home={home} own={mine(r)} on={!!look && look.name === r.name && look.steam === r.steam} open={() => openRow(r)} />)}</ul>
          : !busy && !more && <Nothing icon="search" title={word ? T.noResults : T.noneShop} />}
        <div ref={end} className="end">{rows && (bad ? <p role="alert">{bad} <button className="mpb" onClick={() => next(false)}>{T.again}</button></p> : busy ? <p className="wait" role="status">{T.shopsLook}</p> : more && <button className="mpb" onClick={() => { run.current.dry = 0; next(false); }}>{T.moreGames}</button>)}</div>
        {rows && <p className="low">{[T.from, silent.length > 0 && T.silent(silent.map(shopName).join(', '))].filter(Boolean).join(' · ')}</p>}
      </div>
    </div>
  );
}
