// MoonPlay: every shop's games on one screen, with the time they were played, copies of their saves and what they cost everywhere.
// The window asks the engine for all of it (src-tauri/src/play); it connects to nobody itself, and nobody signs in anywhere.
import { mount } from '../ui/safe';
import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import '../ui/native';
import '../ui/tokens.css';
import './play.css';
import { titleBar } from '../ui/titlebar';
import { on } from '../ui/bridge';
import { AppIcon, Ic } from '../ui/icons';
import { watchLook } from '../ui/look';
import { FirstTour } from '../ui/tour';
import { GamePage } from './game';
import { HomePage } from './home';
import { type Game, L, type Lib, type Load, type Look, T } from './parts';
import { LoadsPage, WishPage } from './shops';
import { StorePage } from './store';

document.documentElement.lang = L;
watchLook();

type Tab = 'lib' | 'store' | 'wish' | 'loads';

function Switch({ is, title, sub, set }: { is: boolean; title: string; sub: string; set: (v: boolean) => void }) {
  return <button className="sw" role="switch" aria-checked={is} onClick={() => set(!is)}><span><b>{title}</b><small>{sub}</small></span><i /></button>;
}

function Window() {
  const [lib, setLib] = useState<Lib | null>(null);
  const [tab, setTab] = useState<Tab>('lib');
  // the games of one's own and the shops have each their own search
  const [words, setWords] = useState({ lib: '', store: '' });
  const [look, setLook] = useState<Look | null>(null);
  const [loads, setLoads] = useState<Load[]>([]);
  const [note, setNote] = useState<{ s: string; bad: boolean; n: number } | null>(null);
  const [setup, setSetup] = useState(false);
  const find = useRef<HTMLInputElement>(null);
  const from = useRef<HTMLElement | null>(null);
  const main = useRef<HTMLElement>(null);
  const where = tab === 'store' ? 'store' : 'lib', q = words[where];
  const setQ = useCallback((s: string) => { setWords(w => ({ ...w, [where]: s })); if (main.current) main.current.scrollTop = 0; }, [where]);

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

  const open = useCallback((l: Look) => { from.current = document.activeElement as HTMLElement; setLook(l); }, []);
  const close = useCallback(() => { setLook(null); from.current?.focus({ preventScroll: true }); }, []);
  const act = useCallback((g: Game, what: 'play' | 'install') => { invoke('play_do', { id: g.id, what }).then(() => { say(what === 'play' ? T.started(g.name) : T.sent(g.store)); if (what === 'install') load(); }, e => say(String(e), true)); }, [say, load]);
  const go = (t: Tab) => { setTab(t); setLook(null); if (main.current) main.current.scrollTop = 0; };
  // whatever is typed is looked for: no field has to be pressed first
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && setup) { setSetup(false); return; }
      const el = document.activeElement as HTMLElement | null;
      if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'f') { e.preventDefault(); find.current?.focus(); find.current?.select(); return; }
      if (e.isComposing || (e.ctrlKey && !e.altKey) || e.metaKey || [...e.key].length !== 1 || e.key === ' ' || /^(INPUT|TEXTAREA|SELECT)$/.test(el?.tagName ?? '')) return;
      if (look) setLook(null);
      if (tab !== 'lib' && tab !== 'store') setTab('lib');
      // (the letter itself goes into the field, as the field has the focus now)
      find.current?.focus();
    };
    addEventListener('keydown', k);
    return () => removeEventListener('keydown', k);
  }, [setup, look, tab]);

  if (!lib) return <div className="mw slab" aria-busy="true" />;
  const nav = (k: Tab, title: string, n = 0) => <button aria-current={tab === k ? 'page' : undefined} onClick={() => go(k)}>{title}{n > 0 && <em>{n}</em>}</button>;
  return (
    <div className="mw slab">
      <header className="top">
        <AppIcon id="moonplay" size={26} />
        <nav>{nav('lib', T.lib)}{nav('store', T.store)}{nav('wish', T.wish, lib.wish.length)}{nav('loads', T.loads, loads.length)}</nav>
        <span className="grow" />
        <label className="mpfind"><Ic n="search" size={16} /><input ref={find} value={q} maxLength={80} placeholder={where === 'store' ? T.findAll : T.find} aria-label={where === 'store' ? T.findAll : T.find} onChange={e => { if (tab !== where) go(where); setQ(e.target.value); }} onKeyDown={e => { if (e.key === 'Escape') { e.stopPropagation(); if (q) setQ(''); else e.currentTarget.blur(); } if (e.key === 'Enter' || e.key === 'ArrowDown') { e.preventDefault(); main.current?.querySelector<HTMLElement>('.covers button, .window button')?.focus(); } }} />{q && <button title={T.clear} aria-label={T.clear} onClick={() => setQ('')}><Ic n="x" size={14} /></button>}</label>
        <button className="mpi" aria-expanded={setup} title={T.setup} aria-label={T.setup} onClick={() => setSetup(!setup)}><Ic n="tune" size={18} /></button>
        {setup && <div className="mpset" role="dialog" aria-label={T.setup}>
          <Switch is={lib.copies} title={T.copies} sub={T.copiesSub} set={v => { invoke('play_set', { copies: v }).then(load); }} />
          <Switch is={lib.shared} title={T.shared} sub={T.sharedSub} set={v => { invoke('play_set', { shared: v }).then(load); }} />
        </div>}
      </header>
      <div className="mid">
        <main ref={main}>
          {tab === 'lib' && <HomePage lib={lib} q={q} look={look} open={open} close={close} act={act} />}
          {tab === 'store' && <StorePage lib={lib} q={q} look={look} open={open} say={say} />}
          {tab === 'wish' && <WishPage lib={lib} open={open} />}
          {tab === 'loads' && <LoadsPage loads={loads} act={id => { invoke('play_do', { id, what: 'show' }).catch(e => say(String(e), true)); }} />}
        </main>
        {look && <GamePage key={look.name + look.steam} look={look} lib={lib} onClose={close} reload={load} say={say} />}
      </div>
      <FirstTour id="play" ready={!look && !setup} />
      {note && <div className={'said' + (note.bad ? ' bad' : '')} role={note.bad ? 'alert' : 'status'} key={note.n}>{note.s}</div>}
    </div>
  );
}

titleBar('MoonPlay');
mount(<Window />);
