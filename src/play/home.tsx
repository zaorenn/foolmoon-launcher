// The first page: the game one is about to play fills the window, the others stand in a row under it; below them the shelves, and at
// the end every game with the lists, the shops and the order one likes.
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Ic } from '../ui/icons';
import { loose } from '../ui/text';
import { Art, type Game, Hero, L, type Lib, type Look, since, size, span, steamOf, T } from './parts';
import { Nothing } from './shops';

type Part = 'all' | 'here' | 'fav' | 'never' | 'hidden';
type Sort = 'last' | 'time' | 'name' | 'size';
const SORTS: [Sort, string][] = [['last', T.byLast], ['time', T.byTime], ['name', T.byName], ['size', T.bySize]];
export const lookOf = (g: Game): Look => ({ name: g.name, steam: steamOf(g), art: '', game: g });
const typing = () => /^(INPUT|TEXTAREA)$/.test(document.activeElement?.tagName ?? '');

type P = { lib: Lib; q: string; look: Look | null; open: (l: Look) => void; close: () => void; act: (g: Game, what: 'play' | 'install') => void };

/** A game controller, while one is there and the window is in front: left and right, A plays, Y opens the game's page, B closes it. */
function usePad(on: { step: (n: number) => void; play: () => void; more: () => void; back: () => void }) {
  const f = useRef(on);
  f.current = on;
  useEffect(() => {
    let t = 0, held = '', since = 0;
    const look = () => {
      if (!document.hasFocus()) { held = '*'; return; }
      const p = navigator.getGamepads().find(x => x?.connected);
      if (!p) return;
      const b = (i: number) => p.buttons[i]?.pressed, x = p.axes[0] ?? 0;
      const now = b(15) || x > 0.6 ? 'right' : b(14) || x < -0.6 ? 'left' : b(0) ? 'a' : b(3) ? 'y' : b(1) ? 'b' : '';
      // (what is held down moves on after a moment; a button counts once, and not when it was pressed in another window)
      if (now === held ? !(now === 'left' || now === 'right') || Date.now() - since < 380 : held === '*' && now) return;
      if (now !== held) since = Date.now(); else since += 130;
      held = now;
      if (now === 'right') f.current.step(1); else if (now === 'left') f.current.step(-1); else if (now === 'a') f.current.play(); else if (now === 'y') f.current.more(); else if (now === 'b') f.current.back();
    };
    const set = () => { clearInterval(t); t = navigator.getGamepads?.().some(x => x?.connected) ? window.setInterval(look, 50) : 0; };
    set();
    addEventListener('gamepadconnected', set); addEventListener('gamepaddisconnected', set);
    return () => { clearInterval(t); removeEventListener('gamepadconnected', set); removeEventListener('gamepaddisconnected', set); };
  }, []);
}

function Stage({ lib, list, sel, set, look, open, close, act }: P & { list: Game[]; sel: Game; set: (g: Game) => void }) {
  const rail = useRef<HTMLDivElement>(null);
  const at = list.findIndex(g => g.id === sel.id);
  const step = useCallback((n: number) => { const g = list[Math.max(0, Math.min(list.length - 1, at + n))]; if (g) set(g); }, [list, at, set]);
  useEffect(() => {
    const r = rail.current, b = r?.children[at] as HTMLElement | undefined;
    if (r && b) r.scrollTo({ left: b.offsetLeft - r.clientWidth / 2 + b.clientWidth / 2, behavior: matchMedia('(prefers-reduced-motion:reduce)').matches ? 'auto' : 'smooth' });
  }, [at]);
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (typing() || look || e.ctrlKey || e.altKey || e.metaKey || (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight')) return;
      const inside = rail.current?.contains(document.activeElement);
      if (!inside && document.activeElement?.closest('.shelf,.seg,[role=group]')) return;
      e.preventDefault(); step(e.key === 'ArrowRight' ? 1 : -1);
      if (inside) requestAnimationFrame(() => rail.current?.querySelector<HTMLElement>('[aria-pressed=true]')?.focus({ preventScroll: true }));
    };
    addEventListener('keydown', k);
    return () => removeEventListener('keydown', k);
  }, [step, look]);
  // the wheel over the row goes through the games; at its ends, and everywhere else, it moves the page
  useEffect(() => {
    const r = rail.current!;
    let last = 0;
    const w = (e: WheelEvent) => {
      const n = Math.sign(e.deltaY || e.deltaX);
      if (!n || e.ctrlKey || at + n < 0 || at + n >= list.length) return;
      e.preventDefault();
      if (Date.now() - last > 70) { last = Date.now(); step(n); }
    };
    r.addEventListener('wheel', w, { passive: false });
    return () => r.removeEventListener('wheel', w);
  }, [step, at, list.length]);
  const playing = lib.now?.id === sel.id;
  const go = () => { if (!playing) act(sel, sel.installed ? 'play' : 'install'); };
  usePad({ step, play: () => { if (!look && sel.installed) go(); }, more: () => open(lookOf(sel)), back: close });
  return (
    <section className="stage" aria-label={sel.name}>
      <Hero id={sel.id} name={sel.name} />
      <div className="who" key={sel.id}>
        <h1>{sel.name}</h1>
        <p>{playing ? <b className="live">{T.now} · {span((Date.now() - lib.now!.since) / 60_000)}</b> : [sel.last > 0 && T.lastOn(since(sel.last)), sel.minutes ? span(sel.minutes) : T.noTime, sel.installed && sel.size > 0 && size(sel.size), sel.store].filter(Boolean).join(' · ')}</p>
      </div>
      <div className="does">
        <button className="go" disabled={playing} onClick={go}><Ic n={sel.installed ? 'play' : 'down'} size={19} />{sel.installed ? T.play : T.install}</button>
        <button onClick={() => open(lookOf(sel))}>{sel.installed ? T.more : T.moreFar}</button>
        <Dice lib={lib} not={sel} set={set} />
      </div>
      <div className="rail" ref={rail} role="group" aria-label={T.goOn}>{list.map(g => <button key={g.id} aria-label={g.name} title={g.name} aria-pressed={g.id === sel.id} onClick={() => set(g)} onDoubleClick={() => { if (g.installed && lib.now?.id !== g.id) act(g, 'play'); }}><Art id={g.id} name={g.name} /></button>)}</div>
    </section>
  );
}

/** "Pick a game for me": of those that are here; more often one that was not played for long. */
function Dice({ lib, not, set }: { lib: Lib; not: Game; set: (g: Game) => void }) {
  const roll = () => {
    const seen = lib.games.filter(g => g.id !== not.id && !lib.hidden.includes(g.id) && !lib.tools.includes(g.id) && !g.unsure), here = seen.filter(g => g.installed);
    const from = here.length > 2 ? here : seen;
    if (!from.length) return;
    const week = Date.now() / 1000 - 7 * 86400, all = from.flatMap(g => (g.last < week ? [g, g, g] : [g]));
    set(all[Math.floor(Math.random() * all.length)]);
  };
  return <button onClick={roll}><Ic n="sparkle" size={17} />{T.pickOne}</button>;
}

const Cover = ({ g, on, fav, sub, open, act }: { g: Game; on: boolean; fav: boolean; sub: string; open: P['open']; act: P['act'] }) => (
  <button aria-label={g.name} className={on ? 'on' : ''} data-off={g.installed ? undefined : 1} onClick={() => open(lookOf(g))} onDoubleClick={() => { if (g.installed) act(g, 'play'); }}>
    <Art id={g.id} name={g.name} />{fav && <Ic n="star" size={15} />}<b>{g.name}</b><small>{sub}</small>
  </button>
);

export function HomePage(p: P) {
  const { lib, q, look, open, act } = p;
  const [part, setPart] = useState<Part>('all');
  const [shop, setShop] = useState('');
  const [sort, setSort] = useState<Sort>(() => (SORTS.find(s => s[0] === localStorage.getItem('play.sort'))?.[0] ?? 'last'));
  const [pick, setPick] = useState<Game | null>(null);
  const hidden = useMemo(() => new Set(lib.hidden), [lib]);
  const fav = useMemo(() => new Set(lib.fav), [lib]);
  const seen = useMemo(() => lib.games.filter(g => !hidden.has(g.id)), [lib, hidden]);
  // (Wallpaper Engine and the like are in the list and in a search, never in front)
  const games = useMemo(() => seen.filter(g => !lib.tools.includes(g.id)), [seen, lib]);
  const inPart = useCallback((g: Game, x: Part) => (x === 'hidden' ? hidden.has(g.id) : !hidden.has(g.id) && (x === 'all' || (x === 'here' ? g.installed : x === 'fav' ? fav.has(g.id) : !g.minutes && !g.last))), [hidden, fav]);
  const shops = useMemo(() => [...new Set(seen.map(g => g.store))].sort(), [seen]);
  const words = loose(q).split(/\s+/).filter(Boolean);
  const list = useMemo(() => {
    const by: Record<Sort, (a: Game, b: Game) => number> = { last: (a, b) => b.last - a.last, time: (a, b) => b.minutes - a.minutes, size: (a, b) => (b.installed ? b.size : 0) - (a.installed ? a.size : 0), name: () => 0 };
    // (a search goes through all of them, whichever list is open)
    return lib.games.filter(g => (words.length ? !hidden.has(g.id) && words.every(x => loose(g.name).includes(x)) : inPart(g, part) && (!shop || g.store === shop))).sort((a, b) => by[sort](a, b) || a.name.localeCompare(b.name, L));

  }, [lib, part, shop, q, sort, inPart, hidden]);
  // what is played, then what was played last, then what is here
  const row = useMemo(() => {
    const l = games.filter(g => g.last || g.installed).sort((a, b) => +(b.id === lib.now?.id) - +(a.id === lib.now?.id) || b.last - a.last || +b.installed - +a.installed || a.name.localeCompare(b.name, L)).slice(0, 24);
    return l.length ? l : games.slice(0, 24);
  }, [games, lib.now]);
  const chosen = pick && seen.find(g => g.id === pick.id);
  const rail = useMemo(() => (chosen && !row.some(g => g.id === chosen.id) ? [chosen, ...row] : row), [row, chosen]);
  const sel = chosen ?? rail[0];
  const shelves = useMemo(() => {
    const month = Date.now() / 1000 - 60 * 86400;
    const time = games.filter(g => g.minutes > 0).sort((a, b) => b.minutes - a.minutes);
    return { time: time.length > 2 ? time.slice(0, 15) : [], fav: seen.filter(g => fav.has(g.id)), old: time.filter(g => g.minutes > 60 && g.last > 0 && g.last < month).slice(0, 12), never: games.filter(g => !g.minutes && !g.last && !g.unsure).sort((a, b) => +b.installed - +a.installed).slice(0, 12) };
  }, [games, seen, fav]);
  const two = lib.week.reduce((a, b) => a + b, 0), most = Math.max(1, ...lib.week);
  const line = (g: Game) => (g.minutes ? span(g.minutes) : g.store);
  const cover = (g: Game, sub: string) => <Cover g={g} on={look?.game?.id === g.id} fav={fav.has(g.id)} sub={sub} open={open} act={act} />;
  const grid = list.length ? <ul className="covers">{list.map(g => <li key={g.id}>{cover(g, sort === 'size' && g.installed && g.size ? size(g.size) : sort === 'last' && g.last ? since(g.last) : line(g))}</li>)}</ul> : null;
  const shelf = (title: string, l: Game[]) => l.length > 0 && <section aria-label={title}><h2>{title}</h2><ul className="shelf covers">{l.map(g => <li key={g.id}>{cover(g, g.last ? since(g.last) : line(g))}</li>)}</ul></section>;

  if (!lib.games.length && !lib.naming) return <div className="page"><Nothing icon="play" title={T.empty} sub={T.emptySub} /></div>;
  if (words.length) return <div className="page"><h2 className="first">{T.results(q.trim())}</h2>{grid ?? <Nothing icon="search" title={T.none} sub={T.noneFind} />}</div>;
  return <>
    {sel && <Stage {...p} list={rail} sel={sel} set={setPick} />}
    <div className="page shelves">
      {lib.naming > 0 && <p className="wait" role="status">{T.naming(lib.naming)}</p>}
      {shelves.time.length > 0 && <section aria-label={T.byTime}>
        <h2>{T.mostYours}<span className="weekly" title={T.week}><span className="bars" aria-hidden="true">{lib.week.map((m, i) => <i key={i} style={{ height: `${Math.max(8, (m / most) * 100)}%` }} data-on={m > 0 || undefined} />)}</span>{two ? T.weekOf(span(two)) : T.weekNone}</span></h2>
        <ul className="wides">{shelves.time.slice(0, 3).map(g => <li key={g.id}><button aria-label={g.name} onClick={() => open(lookOf(g))}><Hero id={g.id} name={g.name} /><span><b>{g.name}</b><small>{span(g.minutes)}</small></span></button>{g.installed && <button className="quick" title={`${T.play}: ${g.name}`} aria-label={`${T.play}: ${g.name}`} onClick={() => act(g, 'play')}><Ic n="play" size={18} /></button>}</li>)}</ul>
        {shelves.time.length > 3 && <ul className="shelf covers">{shelves.time.slice(3).map(g => <li key={g.id}>{cover(g, span(g.minutes))}</li>)}</ul>}
      </section>}
      {shelf(T.fav, shelves.fav)}{shelf(T.forgot, shelves.old)}{shelf(T.never, shelves.never)}
      <section aria-label={T.allGames}>
        <h2>{T.allGames}</h2>
        <div className="chips">
          <span role="group" aria-label={T.groups}>{([['all', T.all], ['here', T.here], ['fav', T.fav], ['never', T.never], ['hidden', T.hidden]] as [Part, string][]).filter(([k]) => k !== 'hidden' || hidden.size).map(([k, t]) => <button key={k} aria-pressed={part === k} onClick={() => setPart(k)}>{t}<small>{lib.games.filter(g => inPart(g, k)).length}</small></button>)}</span>
          {shops.length > 1 && <select value={shop} aria-label={T.shops} onChange={e => setShop(e.target.value)}><option value="">{T.everyShop}</option>{shops.map(s => <option key={s} value={s}>{s}</option>)}</select>}
          <span className="grow" />
          <span className="seg" role="group" aria-label={T.sort}>{SORTS.map(([k, t]) => <button key={k} aria-pressed={sort === k} onClick={() => { setSort(k); localStorage.setItem('play.sort', k); }}>{t}</button>)}</span>
        </div>
        {grid ?? <Nothing icon="search" title={T.none} sub={T.noneSub} />}
      </section>
    </div>
  </>;
}
