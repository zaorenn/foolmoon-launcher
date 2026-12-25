// One game: play it, its hours, the copies of its saves, and what it costs in every shop.
import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { files, on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { Art, cost, day, type Found, Glance, type Lib, type Look, LOC, money, shopName, since, size, span, T, type Wish } from './parts';

type Copy = { file: string; at: number; kind: string; size: number };
type Saves = { places: string[]; own: boolean; list: Copy[] };

function SaveBox({ id, playing, say }: { id: string; playing: boolean; say: (s: string, bad?: boolean) => void }) {
  const [s, setS] = useState<Saves | null>(null);
  const [ask, setAsk] = useState<{ file: string; what: 'back' | 'drop' } | null>(null);
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => { invoke<Saves>('play_saves', { id }).then(setS, () => {}); }, [id]);
  useEffect(() => { load(); const un = on<{ t: string; id?: string }>('play', e => { if (e.t === 'saved' && e.id === id) load(); }); return () => { un.then(f => f()); }; }, [load, id]);
  const run = (p: Promise<unknown>, done?: (r: unknown) => string) => { setBusy(true); setAsk(null); p.then(r => { if (done) say(done(r)); }, e => say(String(e), true)).finally(() => { setBusy(false); load(); }); };
  if (!s) return null;
  return (
    <section className="mpbox" aria-label={T.saves}>
      <h3><Ic n="undo" size={16} />{T.saves}<small>{T.savesSub}</small></h3>
      {s.places.length ? s.places.map(p => <p className="path" key={p} title={p}>{p}</p>) : <p>{T.noPlace}</p>}
      <div className="row">
        <button className="mpb main" disabled={busy || !s.places.length} onClick={() => run(invoke<boolean>('play_save', { id }), r => (r ? T.copied : T.same))}>{T.copy}</button>
        <button className="mpb" disabled={busy} onClick={() => { files.pickFolder(s.places[0]).then(d => { if (d) run(invoke('play_place', { id, dirs: [d] })); }, () => {}); }}>{T.pick}</button>
        {s.own && <button className="mpb" disabled={busy} onClick={() => run(invoke('play_place', { id, dirs: [] }))}>{T.guess}</button>}
      </div>
      {s.list.length ? <ul className="copies">{s.list.map(c => (
        <li key={c.file}>
          {ask?.file === c.file ? <>
            <span className="q" role="alert">{ask.what === 'back' ? T.backAsk : T.dropAsk}</span>
            <button className="mpb main" autoFocus onClick={() => (ask.what === 'back' ? run(invoke('play_restore', { id, file: c.file }), () => T.backDone) : run(invoke('play_save_drop', { id, file: c.file })))}>{T.yes}</button>
            <button className="mpb" onClick={() => setAsk(null)}>{T.no}</button>
          </> : <>
            <span><b>{new Date(c.at).toLocaleString(LOC, { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' })}</b><small>{T.kinds[c.kind] ?? c.kind} · {size(c.size)}</small></span>
            <button className="mpb" disabled={busy || playing} onClick={() => setAsk({ file: c.file, what: 'back' })}>{T.back}</button>
            <button className="mpi" disabled={busy} title={T.drop} aria-label={T.drop} onClick={() => setAsk({ file: c.file, what: 'drop' })}><Ic n="trash" size={16} /></button>
          </>}
        </li>
      ))}</ul> : <p>{T.noCopies}</p>}
    </section>
  );
}

function Follow({ look, wish, home, done, say }: { look: Look; wish?: Wish; home: string; done: () => void; say: (s: string, bad?: boolean) => void }) {
  const [text, setText] = useState(wish?.target ? wish.target.toLocaleString(LOC, { useGrouping: false }) : '');
  const set = (off: boolean) => {
    const n = parseFloat(text.replace(',', '.'));
    invoke('play_wish', { name: look.name, steam: look.steam, art: look.art, target: Number.isFinite(n) ? n : null, off }).then(done, e => say(String(e), true));
  };
  if (!wish) return <button className="mpb" onClick={() => set(false)}><Ic n="bell" size={16} />{T.follow}</button>;
  return (
    <form className="follow" onSubmit={e => { e.preventDefault(); set(false); }}>
      <label><span>{T.target}<small>{T.targetSub}</small></span><input value={text} inputMode="decimal" maxLength={9} placeholder={home} onChange={e => setText(e.target.value.replace(/[^\d.,]/g, ''))} /></label>
      <button className="mpb">{T.save}</button><button type="button" className="mpb" onClick={() => set(true)}><Ic n="belloff" size={16} />{T.unfollow}</button>
    </form>
  );
}

function Prices({ look, wish, done, say }: { look: Look; wish?: Wish; done: () => void; say: (s: string, bad?: boolean) => void }) {
  const [f, setF] = useState<Found | null>(null);
  const [bad, setBad] = useState('');
  const load = useCallback(() => { setBad(''); setF(null); let live = true; invoke<Found>('play_prices', { name: look.name, steam: look.steam }).then(x => { if (live) setF(x); }, e => { if (live) setBad(String(e)); }); return () => { live = false; }; }, [look.name, look.steam]);
  useEffect(() => load(), [load]);
  const us = f ? Math.min(...f.prices.filter(p => p.cur === 'USD').map(p => p.now)) : 0;
  return (
    <section className="mpbox" aria-label={T.prices} aria-busy={!f && !bad}>
      <h3><Ic n="shop" size={16} />{T.prices}</h3>
      {bad ? <p className="bad" role="alert">{bad} <button className="mpb" onClick={load}>{T.again}</button></p> : !f ? <p className="wait">{T.priceLooks}</p> : <>
        {f.prices.length ? <ul className="costs">{f.prices.map((p, i) => (
          <li key={p.shop}><button title={T.toShop(shopName(p.shop))} onClick={() => { invoke('play_shop', { url: p.url }).catch(e => say(String(e), true)); }}>
            <span><b>{shopName(p.shop)}{i === 0 && p.now > 0 && f.prices.length > 1 && <em>{T.best}</em>}</b><small title={p.us ? T.usSub : undefined}>{[p.title, p.us && T.us, p.off > 0 && p.until > 0 && T.until(day(p.until))].filter(Boolean).join(' · ')}</small></span>
            {p.off > 0 && <i className="off">−{p.off}%</i>}
            <span className="sum">{p.off > 0 && <s>{money(p.was, p.cur)}</s>}<b>{cost(p, f.money)}</b>{p.cur !== f.money && p.now > 0 && p.here !== null && <small>{money(p.now, p.cur)}</small>}</span>
          </button></li>
        ))}</ul> : <p>{T.noPrices}</p>}
        {f.low && f.prices.length > 0 && <p className="low">{us <= f.low.now ? T.lowNow : T.low(f.low.here === null ? money(f.low.now, 'USD') : '≈ ' + money(f.low.here, f.money), day(f.low.at))}</p>}
        {f.silent.length > 0 && <p className="low">{T.silent(f.silent.map(shopName).join(', '))}</p>}
        {f.prices.some(p => p.now > 0) && <Follow key={String(wish?.target)} look={look} wish={wish} home={f.money} done={done} say={say} />}
      </>}
    </section>
  );
}

export function GamePage({ look, lib, onClose, reload, say }: { look: Look; lib: Lib; onClose: () => void; reload: () => void; say: (s: string, bad?: boolean) => void }) {
  const g = look.game && (lib.games.find(x => x.id === look.game!.id) ?? look.game);
  const wish = lib.wish.find(w => (look.steam ? w.steam === look.steam : w.name.toLowerCase() === look.name.toLowerCase()));
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { box.current?.focus(); }, [look.name]);
  const act = (what: string, ok?: string) => { invoke('play_do', { id: g!.id, what }).then(() => { if (ok) say(ok); if (what !== 'folder' && what !== 'page') reload(); }, e => say(String(e), true)); };
  const mark = (list: string, is: boolean) => { invoke('play_mark', { id: g!.id, list, on: is }).then(reload, e => say(String(e), true)); };
  const fav = !!g && lib.fav.includes(g.id), hid = !!g && lib.hidden.includes(g.id), playing = !!g && lib.now?.id === g.id, two = g ? lib.recent[g.id] ?? 0 : 0;
  return (
    <aside className="game" aria-label={look.name} tabIndex={-1} ref={box} onKeyDown={e => { if (e.key === 'Escape') { e.stopPropagation(); onClose(); } }}>
      {(!g || look.buy) && <div className="pic"><Art url={look.art} name={look.name} /><Glance name={look.name} steam={look.steam} /></div>}
      <header>{g && !look.buy && <Art id={g.id} name={look.name} />}
        <div><h2>{look.name}</h2>
          {g && <p>{playing ? <b className="live">{T.now}</b> : g.minutes ? span(g.minutes) : T.noTime}</p>}
          <button className="mpi x" title={T.close} aria-label={T.close} onClick={onClose}><Ic n="x" size={16} /></button>
          {g && <div className="row">
            {g.installed ? <button className="mpb main big" disabled={playing} onClick={() => act('play', T.started(g.name))}><Ic n="play" size={17} />{T.play}</button> : <button className="mpb main big" onClick={() => act('install', T.sent(g.store))}><Ic n="down" size={17} />{T.install}</button>}
            <button className="mpi" aria-pressed={fav} title={fav ? T.favOff : T.favOn} aria-label={fav ? T.favOff : T.favOn} onClick={() => mark('fav', !fav)}><Ic n="star" size={17} /></button>
          </div>}
        </div>
      </header>
      {g && !look.buy && <>
        <dl>
          <div><dt>{T.shop}</dt><dd>{g.store}</dd></div>
          {g.last > 0 && <div><dt>{T.last}</dt><dd>{since(g.last)}</dd></div>}
          {two > 0 && <div><dt>{T.week}</dt><dd>{span(two)}</dd></div>}
          {g.installed && g.size > 0 && <div><dt>{T.size}</dt><dd>{size(g.size)}</dd></div>}
        </dl>
        {g.unsure && <p className="note">{T.unsure}</p>}
        <div className="row more">
          {g.installed && <button className="mpb" onClick={() => act('folder')}><Ic n="folder" size={16} />{T.folder}</button>}
          {g.page && <button className="mpb" onClick={() => act('page')}><Ic n="link" size={16} />{T.page}</button>}
          <button className="mpb" onClick={() => mark('hidden', !hid)}><Ic n={hid ? 'eye' : 'hide'} size={16} />{hid ? T.unhide : T.hide}</button>
          {g.installed && <button className="mpb" onClick={() => act('remove')}><Ic n="trash" size={16} />{T.remove}</button>}
        </div>
        {g.installed && <SaveBox key={g.id} id={g.id} playing={playing} say={say} />}
      </>}
      <Prices look={look} wish={wish} done={reload} say={say} />
    </aside>
  );
}
