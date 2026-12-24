// MoonPlay: every shop's games on one screen, with the time they were played, copies of their saves and what they cost everywhere.
// The window asks the engine for all of it (src-tauri/src/play); it connects to nobody itself, and nobody signs in anywhere.
import { mount } from '../ui/safe';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import '../ui/native';
import '../ui/tokens.css';
import './play.css';
import { titleBar } from '../ui/titlebar';
import { on } from '../ui/bridge';
import { AppIcon, Ic } from '../ui/icons';
import { watchLook } from '../ui/look';
import { loose } from '../ui/text';
import { GamePage } from './game';
import { Art, type Game, L, type Lib, type Load, type Look, since, size, span, steamOf, T } from './parts';
import { DealsPage, LoadsPage, Nothing, WishPage } from './shops';

document.documentElement.lang = L;
watchLook();

type Tab = 'lib' | 'deals' | 'wish' | 'loads';
type Part = 'all' | 'here' | 'fav' | 'never' | 'hidden';
type Sort = 'last' | 'time' | 'name' | 'size';
const SORTS: [Sort, string][] = [['last', T.byLast], ['time', T.byTime], ['name', T.byName], ['size', T.bySize]];

function Switch({ is, title, sub, set }: { is: boolean; title: string; sub: string; set: (v: boolean) => void }) {
  return <button className="sw" role="switch" aria-checked={is} onClick={() => set(!is)}><span><b>{title}</b><small>{sub}</small></span><i /></button>;
}

function Window() {
  const [lib, setLib] = useState<Lib | null>(null);
  const [tab, setTab] = useState<Tab>('lib');
  const [part, setPart] = useState<Part>('all');
  const [shop, setShop] = useState('');
  const [sort, setSort] = useState<Sort>(() => (SORTS.find(s => s[0] === localStorage.getItem('play.sort'))?.[0] ?? 'last'));
  const [q, setQ] = useState('');
  const [look, setLook] = useState<Look | null>(null);
  const [loads, setLoads] = useState<Load[]>([]);
  const [note, setNote] = useState<{ s: string; bad: boolean; n: number } | null>(null);
  const [setup, setSetup] = useState(false);
  const find = useRef<HTMLInputElement>(null);
  const from = useRef<HTMLElement | null>(null);

  const say = useCallback((s: string, bad = false) => setNote({ s, bad, n: Date.now() }), []);
  const load = useCallback(() => { invoke<Lib>('play_list').then(setLib, e => say(String(e), true)); }, [say]);
  useEffect(() => { if (!note) return; const t = setTimeout(() => setNote(null), 4500); return () => clearTimeout(t); }, [note]);
  useEffect(() => { load(); const un = on<{ t: string }>('play', () => load()); addEventListener('focus', load); return () => { un.then(f => f()); removeEventListener('focus', load); }; }, [load]);
  // names that did not come (no connection) are asked for again after a while
  const naming = lib?.naming ?? 0;
  useEffect(() => { if (!naming) return; const t = setInterval(load, 65_000); return () => clearInterval(t); }, [naming, load]);
  // the downloads: closely while the page is open, now and then otherwise, not at all while the window is hidden
  const had = useRef(0);
  useEffect(() => {
    const look = () => { if (!document.hidden) invoke<Load[]>('play_loads').then(l => { setLoads(l); if (l.length < had.current) load(); had.current = l.length; }, () => {}); };
    look();
    const t = setInterval(look, tab === 'loads' ? 1000 : 6000);
    return () => clearInterval(t);
  }, [tab, load]);

  const open = (l: Look) => { from.current = document.activeElement as HTMLElement; setLook(l); };
  const close = () => { setLook(null); from.current?.focus(); };
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key.toLowerCase() === 'f') { e.preventDefault(); (tab === 'lib' ? find.current : document.querySelector<HTMLInputElement>('.page .mpfind input'))?.focus(); }
      if (e.key === 'Escape' && setup) setSetup(false);
    };
    addEventListener('keydown', k);
    return () => removeEventListener('keydown', k);
  }, [tab, setup]);

  const hidden = useMemo(() => new Set(lib?.hidden), [lib]);
  const fav = useMemo(() => new Set(lib?.fav), [lib]);
  const inPart = useCallback((g: Game, p: Part) => (p === 'hidden' ? hidden.has(g.id) : !hidden.has(g.id) && (p === 'all' || (p === 'here' ? g.installed : p === 'fav' ? fav.has(g.id) : !g.minutes && !g.last))), [hidden, fav]);
  const shops = useMemo(() => [...new Set(lib?.games.filter(g => !hidden.has(g.id)).map(g => g.store))].sort(), [lib, hidden]);
  const list = useMemo(() => {
    const w = loose(q).split(/\s+/).filter(Boolean);
    const l = (lib?.games ?? []).filter(g => inPart(g, part) && (!shop || g.store === shop) && w.every(x => loose(g.name).includes(x)));
    const by: Record<Sort, (a: Game, b: Game) => number> = { last: (a, b) => b.last - a.last, time: (a, b) => b.minutes - a.minutes, size: (a, b) => (b.installed ? b.size : 0) - (a.installed ? a.size : 0), name: () => 0 };
    return l.sort((a, b) => by[sort](a, b) || a.name.localeCompare(b.name, L));
  }, [lib, part, shop, q, sort, inPart]);
  const two = lib?.week.reduce((a, b) => a + b, 0) ?? 0, most = Math.max(1, ...(lib?.week ?? []));

  if (!lib) return <div className="mw slab" aria-busy="true" />;
  const nav = (k: Tab, icon: string, title: string, n = 0) => <button aria-current={tab === k ? 'page' : undefined} onClick={() => { setTab(k); setLook(null); }}><Ic n={icon} size={18} /><span>{title}</span>{n > 0 && <em>{n}</em>}</button>;
  return (
    <div className="mw slab">
      <nav>
        <div className="brand"><AppIcon id="moonplay" size={30} /><b>MoonPlay</b></div>
        {nav('lib', 'play', T.lib)}{nav('deals', 'shop', T.deals)}{nav('wish', 'bell', T.wish, lib.wish.length)}{nav('loads', 'down', T.loads, loads.length)}
        {tab === 'lib' && lib.games.length > 0 && <>
          <h2>{T.groups}</h2>
          {([['all', T.all], ['here', T.here], ['fav', T.fav], ['never', T.never], ['hidden', T.hidden]] as [Part, string][]).filter(([k]) => k !== 'hidden' || hidden.size).map(([k, t]) => <button className="sub" key={k} aria-pressed={part === k} onClick={() => setPart(k)}><span>{t}</span><small>{lib.games.filter(g => inPart(g, k)).length}</small></button>)}
          {shops.length > 1 && <><h2>{T.shops}</h2>{shops.map(s => <button className="sub" key={s} aria-pressed={shop === s} onClick={() => setShop(shop === s ? '' : s)}><span>{s}</span><small>{lib.games.filter(g => g.store === s && !hidden.has(g.id)).length}</small></button>)}</>}
        </>}
        <span className="grow" />
        <div className="weekly" title={T.week}><span className="bars" aria-hidden="true">{lib.week.map((m, i) => <i key={i} style={{ height: `${Math.max(6, (m / most) * 100)}%` }} data-on={m > 0 || undefined} />)}</span><small>{two ? T.weekOf(span(two)) : T.weekNone}</small></div>
        <button aria-expanded={setup} onClick={() => setSetup(!setup)}><Ic n="tune" size={18} /><span>{T.setup}</span></button>
        {setup && <div className="mpset" role="dialog" aria-label={T.setup}>
          <Switch is={lib.copies} title={T.copies} sub={T.copiesSub} set={v => { invoke('play_set', { copies: v }).then(load); }} />
          <Switch is={lib.shared} title={T.shared} sub={T.sharedSub} set={v => { invoke('play_set', { shared: v }).then(load); }} />
        </div>}
      </nav>
      <main>
        {tab === 'lib' && (lib.games.length || lib.naming ? <div className="page">
          <div className="bar">
            <label className="mpfind"><Ic n="search" size={17} /><input ref={find} value={q} maxLength={80} placeholder={T.find} aria-label={T.find} onChange={e => setQ(e.target.value)} onKeyDown={e => { if (e.key === 'Escape' && q) { e.stopPropagation(); setQ(''); } if (e.key === 'Enter' && list[0]) open({ name: list[0].name, steam: steamOf(list[0]), art: '', game: list[0] }); }} />{q && <button title={T.clear} aria-label={T.clear} onClick={() => setQ('')}><Ic n="x" size={14} /></button>}</label>
            <span className="seg" role="group" aria-label={T.sort}>{SORTS.map(([k, t]) => <button key={k} aria-pressed={sort === k} onClick={() => { setSort(k); localStorage.setItem('play.sort', k); }}>{t}</button>)}</span>
          </div>
          {lib.now && <button className="nowbar" onClick={() => { const g = lib.games.find(x => x.id === lib.now!.id); if (g) open({ name: g.name, steam: steamOf(g), art: '', game: g }); }}><i /><b>{lib.now.name}</b><span>{T.now} · {span((Date.now() - lib.now.since) / 60_000)}</span></button>}
          {lib.naming > 0 && <p className="wait" role="status">{T.naming(lib.naming)}</p>}
          {list.length ? <ul className="covers">{list.map(g => (
            <li key={g.id}><button aria-label={g.name} className={look?.game?.id === g.id ? 'on' : ''} data-off={g.installed ? undefined : 1} onClick={() => open({ name: g.name, steam: steamOf(g), art: '', game: g })} onDoubleClick={() => { if (g.installed) invoke('play_do', { id: g.id, what: 'play' }).then(() => say(T.started(g.name)), e => say(String(e), true)); }}>
              <Art id={g.id} name={g.name} />{fav.has(g.id) && <Ic n="star" size={15} />}
              <b>{g.name}</b><small>{sort === 'size' && g.installed && g.size ? size(g.size) : sort === 'last' && g.last ? since(g.last) : g.minutes ? span(g.minutes) : g.store}</small>
            </button></li>
          ))}</ul> : !lib.naming && <Nothing icon="search" title={T.none} sub={T.noneSub} />}
        </div> : <div className="page"><Nothing icon="play" title={T.empty} sub={T.emptySub} /></div>)}
        {tab === 'deals' && <DealsPage lib={lib} open={open} say={say} />}
        {tab === 'wish' && <WishPage lib={lib} open={open} />}
        {tab === 'loads' && <LoadsPage loads={loads} act={id => { invoke('play_do', { id, what: 'show' }).catch(e => say(String(e), true)); }} />}
      </main>
      {look && <GamePage key={look.name + look.steam} look={look} lib={lib} onClose={close} reload={load} say={say} />}
      {note && <div className={'said' + (note.bad ? ' bad' : '')} role={note.bad ? 'alert' : 'status'} key={note.n}>{note.s}</div>}
    </div>
  );
}

titleBar('MoonPlay');
mount(<Window />);
