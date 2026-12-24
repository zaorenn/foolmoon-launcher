// Settings ▸ MoonCall: on or off, who you are to your friends, and how two PCs find each other.
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, emit, on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { ask, Face, Hue, say, type Snap, T } from '../call/parts';
import './call.css';

type Helpers = 'free' | 'own' | 'off';

/** How two PCs find each other; the engine starts again with it, so not during a call. */
export function Ways({ snap, load, onBad, Field, Toggle }: Parts & { snap: Snap; load: () => void; onBad: (t: string) => void }) {
  const w = snap.ways!;
  const [own, setOwn] = useState(w.own);
  const [busy, setBusy] = useState(false);
  const ways = (helpers: Helpers, hide: boolean) => { setBusy(true); invoke('call_ways', { helpers, own, hide }).then(load, e => onBad(say(e))).finally(() => setBusy(false)); };
  const pick = (h: Helpers, title: string, sub: string) => (
    <button key={h} role="radio" aria-checked={w.helpers === h} disabled={busy} className={'cw-way' + (w.helpers === h ? ' on' : '')} onClick={() => ways(h, h !== 'off' && w.hide)}><i /><span><b>{title}</b><small>{sub}</small></span></button>
  );
  return <>
    <h3>{T.sWays}</h3>
    <p className="cw-sub">{T.sWaysSub}</p>
    <div className="cw-ways" role="radiogroup" aria-label={T.sWays}>{pick('free', T.wFree, T.wFreeSub)}
      <button role="radio" aria-checked={w.helpers === 'own'} disabled={busy || !own.trim()} className={'cw-way' + (w.helpers === 'own' ? ' on' : '')} onClick={() => ways('own', w.hide)}><i /><span><b>{T.wOwn}</b><small>{T.wOwnSub}</small></span></button>
      <label className="cw-own"><input value={own} placeholder="https://relay.example.com" aria-label={T.wOwnSub} spellCheck={false} onChange={e => setOwn(e.target.value)} />{w.helpers === 'own' && own.trim() !== w.own && <button className="btn" disabled={busy} onClick={() => ways('own', w.hide)}>{T.apply}</button>}</label>
      {pick('off', T.wOff, T.wOffSub)}
    </div>
    <Field title={T.sHide} sub={T.sHideSub}><Toggle on={w.hide} label={T.sHide} onChange={v => { if (!busy && w.helpers !== 'off') ways(w.helpers, v); }} /></Field>
  </>;
}
type Parts = { Field: (p: { title: string; sub?: string; warn?: string; children: React.ReactNode }) => React.ReactNode; Toggle: (p: { on: boolean; onChange: (v: boolean) => void; label?: string }) => React.ReactNode };

export function CallTab({ Field, Toggle, onSwitch, flash }: Parts & { onSwitch: (v: boolean) => void; flash: (t: string, bad?: boolean) => void }) {
  const [snap, setSnap] = useState<Snap | null>(null);
  const [name, setName] = useState('');
  const [busy, setBusy] = useState(false);
  const load = () => invoke<Snap | null>('call_state').then(s => { setSnap(s); if (s?.me) setName(s.me.name); }, () => {});
  useEffect(() => {
    load();
    let t = 0;
    const un = on<{ t: string }>('call', e => { if (e.t === 'state') { clearTimeout(t); t = window.setTimeout(load, 120); } });
    return () => { clearTimeout(t); un.then(f => f()); };
  }, []);
  const turn = (v: boolean) => { setBusy(true); invoke('call_switch', { on: v }).then(() => onSwitch(v), () => flash(T.hiFail, true)).then(load).finally(() => setBusy(false)); };
  const me = (n: string, hue: number) => ask({ do: 'me', name: n, hue }).then(load, e => flash(say(e), true));
  const share = (p: Partial<{ music: boolean; focus: boolean; play: boolean }>) => ask({ do: 'share', music: false, focus: false, play: false, ...snap?.share, ...p }).then(load, e => flash(say(e), true));
  const w = snap?.ways, runs = !!snap?.on && !!snap.runs;
  return (
    <>
      <Field title={T.sOn} sub={T.sOnSub}><Toggle on={!!snap?.on} label={T.sOn} onChange={v => { if (!busy) turn(v); }} /></Field>
      {!runs && <ul className="cw-know">{[T.hi2, T.hi3, T.hi4, T.hi5].map(t => <li key={t}>{t}</li>)}</ul>}
      {runs && snap?.me && w && <>
        <div className="cw-me">
          <Face hue={snap.me.hue} on size={54} />
          <label><span>{T.sName}</span><input value={name} maxLength={32} spellCheck={false} onChange={e => setName(e.target.value)} onBlur={() => { if (name.trim() && name.trim() !== snap.me!.name) me(name.trim(), snap.me!.hue); }} onKeyDown={e => { if (e.key === 'Enter') e.currentTarget.blur(); }} /><small>{T.sNameSub}</small></label>
          <button className="btn" onClick={() => invoke('call_open', { conv: null }).catch(() => {})}><Ic n="phone" size={14} />{T.sOpen}</button>
        </div>
        <Field title={T.sColour}><Hue value={snap.me.hue} onChange={h => me(snap.me!.name, h)} /></Field>
        <Field title={T.mMusic} sub={T.mMusicSub}><Toggle on={!!snap.share?.music} label={T.mMusic} onChange={v => share({ music: v })} /></Field>
        <Field title={T.mPlay} sub={T.mPlaySub}><Toggle on={!!snap.share?.play} label={T.mPlay} onChange={v => share({ play: v })} /></Field>
        <Field title={T.mFocus} sub={T.mFocusSub}><Toggle on={!!snap.share?.focus} label={T.mFocus} onChange={v => share({ focus: v })} /></Field>
        <Ways snap={snap} load={load} onBad={t => flash(t, true)} Field={Field} Toggle={Toggle} />
        <Field title={T.sTake} sub={T.sTakeSub}><Toggle on={!!snap.welcome} label={T.sTake} onChange={v => ask({ do: 'welcome', on: v }).then(load, e => flash(say(e), true))} /></Field>
        <Field title={T.sFolder} sub={snap.folder}><button className="btn" onClick={() => api.open(snap.folder).catch(e => flash(String(e), true))}>{T.sFolderShow}</button></Field>
        {snap.keep && <Field title={T.dKeep} sub={!snap.keep.saved ? T.bkNoKeySub : snap.keep.with.length || snap.keep.server?.at ? T.bkSafe(snap.keep.with.length + (snap.keep.server?.at ? 1 : 0)) : T.bkNoneSub}><button className="btn" onClick={() => invoke('call_open', { conv: null }).then(() => emit('call-setup', 'keep')).catch(() => {})}>{T.bkBarGo}</button></Field>}
        <p className="cw-sub">{T.sKept}</p>
      </>}
    </>
  );
}
