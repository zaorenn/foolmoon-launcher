// The settings of the other FoolMoon apps, on pages of their own here (src-tauri/src/appsets.rs): what each app put up on its sheet. A
// change is asked of the app, which carries it out itself, at once when it runs and at its next start when it does not.

import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import { Ic } from '../ui/icons';
import { on } from '../ui/bridge';
import { APPSETS_T } from '../i18n/settings/appsets';
import { Field, Toggle } from './field';
import { basicsOf, changedOf, countOf } from './basics';
import { past } from './undo';
import './appsets.css';

type Lang = keyof typeof APPSETS_T;
export type AppId = 'moonfiles' | 'moonbrowser' | 'moonterm' | 'moontask' | 'moonnotes' | 'moonget';
export const APP_IDS: AppId[] = ['moonfiles', 'moonbrowser', 'moonterm', 'moontask', 'moonnotes', 'moonget'];
export const APP_ICONS: Record<AppId, string> = { moonfiles: 'folder', moonbrowser: 'globe', moonterm: 'term', moontask: 'pulse', moonnotes: 'pen', moonget: 'down' };

export type AppValue = boolean | number | string | null;
export interface AppItem {
  key: string; title: string; sub: string;
  kind: 'switch' | 'choice' | 'slider' | 'number' | 'text' | 'color';
  value: AppValue; default: AppValue;
  choices: { value: AppValue; label: string }[];
  range: { min: number; max: number; step: number } | null;
  words: string; later: boolean;
}
export interface AppPage { id: string; title: string; part: string; open: string; items: AppItem[] }
export interface AppSet {
  id: AppId; name: string; running: boolean; ready: boolean;
  sheet: { app: string; version: string; lang: string; pages: AppPage[] };
  wishes: Record<string, AppValue>;
}

/** As it is read: an app leaves out what says nothing (no choices, no note). */
function whole(a: AppSet): AppSet {
  const items = (l: AppItem[] = []) => l.map(i => ({ ...i, sub: i.sub ?? '', kind: i.kind ?? 'switch', value: i.value ?? null, default: i.default ?? null, choices: i.choices ?? [], range: i.range ?? null, words: i.words ?? '', later: !!i.later }));
  const pages = (a.sheet.pages ?? []).map(p => ({ ...p, part: p.part ?? '', open: p.open ?? '', items: items(p.items) }));
  return { ...a, wishes: a.wishes ?? {}, sheet: { ...a.sheet, pages } };
}

const low = (s: string) => s.toLocaleLowerCase('tr').normalize('NFD').replace(/\p{M}/gu, '').replace(/ı/g, 'i');
const has = (i: AppItem, words: string[]) => { const all = low(`${i.title} ${i.sub} ${i.words}`); return words.every(w => all.includes(w)); };

/** The settings of the apps that have every word of `q`. */
export function findInApps(all: AppSet[], q: string): { tab: AppId; page: string; title: string; sub: string }[] {
  const words = low(q).split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  return all.flatMap(a => a.sheet.pages.flatMap(p => p.items.filter(i => has(i, words)).map(i => ({ tab: a.id, page: p.id, title: i.title, sub: p.title }))));
}

/** What the row shows: what was asked for, until the app has it. */
export const shown = (a: AppSet, i: AppItem): AppValue => {
  if (!(i.key in a.wishes)) return i.value;
  return a.wishes[i.key] ?? i.default;
};

function Entry({ at, item, name, set }: { at: AppValue; item: AppItem; name: string; set: (v: AppValue) => void }) {
  const [text, setText] = useState(String(at ?? ''));
  const done = useRef(false);
  useEffect(() => setText(String(at ?? '')), [at]);
  const send = () => {
    if (done.current) { done.current = false; return; }
    if (item.kind !== 'number') { if (text !== String(at ?? '')) set(text); return; }
    const n = Number(text.replace(',', '.')), r = item.range;
    if (!text.trim() || !Number.isFinite(n)) return setText(String(at ?? ''));
    const v = r ? Math.min(r.max, Math.max(r.min, n)) : n;
    setText(String(v));
    if (v !== at) set(v);
  };
  return (
    <input className={'inp' + (item.kind === 'number' ? ' num' : '')} value={text} aria-label={name} spellCheck={false} inputMode={item.kind === 'number' ? 'decimal' : 'text'}
      onChange={e => setText(e.target.value)} onBlur={send}
      onKeyDown={e => {
        if (e.key === 'Enter') e.currentTarget.blur();
        else if (e.key === 'Escape') { e.stopPropagation(); done.current = true; setText(String(at ?? '')); e.currentTarget.blur(); }
      }} />
  );
}

/** Moves with the finger, and asks the app only where it is let go: a sheet is not written for every step. */
function Slide({ at, item, set }: { at: number; item: AppItem; set: (v: AppValue) => void }) {
  const [v, setV] = useState(at);
  const r = item.range!;
  useEffect(() => setV(at), [at]);
  const label = item.choices.find(c => c.value === v)?.label ?? String(Math.round(v * 1000) / 1000);
  const send = () => { if (v !== at) set(v); };
  return (
    <div className="range">
      <input type="range" aria-label={item.title} style={{ '--v': (v - r.min) / (r.max - r.min) } as React.CSSProperties} aria-valuetext={label} min={r.min} max={r.max} step={r.step} value={v}
        onChange={e => setV(Number(e.target.value))} onPointerUp={send} onKeyUp={send} onBlur={send} />
      <span>{label}</span>
    </div>
  );
}

function Colour({ at, name, set }: { at: string; name: string; set: (v: AppValue) => void }) {
  const [v, setV] = useState(at);
  const box = useRef<HTMLInputElement>(null);
  const now = useRef(set);
  now.current = set;
  useEffect(() => setV(at), [at]);
  // (React's onChange is every step in the picker; the browser's own `change` is its close)
  useEffect(() => {
    const el = box.current;
    const f = () => now.current(el!.value);
    el?.addEventListener('change', f);
    return () => el?.removeEventListener('change', f);
  }, []);
  return <input ref={box} type="color" className="as-col" aria-label={name} value={/^#[0-9a-f]{6}/i.test(v) ? v.slice(0, 7) : '#000000'} onChange={e => setV(e.target.value)} />;
}

function Row({ a, item, L, set }: { a: AppSet; item: AppItem; L: Lang; set: (v: AppValue) => void }) {
  const T = APPSETS_T[L];
  const at = shown(a, item), waits = item.key in a.wishes && !a.running;
  const own = item.default !== null && at !== item.default;
  const control = item.kind === 'switch' ? <Toggle on={at === true} onChange={set} />
    : item.kind === 'choice' ? (
      <select className="sel" aria-label={item.title} value={item.choices.findIndex(c => c.value === at)} onChange={e => set(item.choices[Number(e.target.value)].value)}>
        {!item.choices.some(c => c.value === at) && <option value={-1} disabled>{String(at ?? '')}</option>}
        {item.choices.map((c, n) => <option key={n} value={n}>{c.label}</option>)}
      </select>
    )
      : item.kind === 'slider' && item.range ? <Slide at={Number(at)} item={item} set={set} />
        : item.kind === 'color' ? <Colour at={String(at ?? '')} name={item.title} set={set} />
          : <Entry at={at} item={item} name={item.title} set={set} />;
  const sub = [item.sub, item.later ? T.later : '', waits ? T.waits(a.name) : ''].filter(Boolean).join(' · ');
  return (
    <Field title={item.title} sub={sub || undefined}>
      <span className="as-c">
        {own && <button className="as-back" title={T.reset} aria-label={`${T.reset}: ${item.title}`} onClick={() => set(null)}><Ic n="undo" sw={1.8} size={13} /></button>}
        {control}
      </span>
    </Field>
  );
}

/** Whether the apps' pages show every setting, in this window's own store. */
const ALL = 'fm.appsets.all';

function Few({ a, few, T, row, whole }: { a: AppSet; few: AppItem[]; T: (typeof APPSETS_T)[Lang]; row: (i: AppItem) => React.ReactNode; whole: () => void }) {
  // one that is put back to its default stays where it is until the page is opened again
  const kept = useRef({ id: a.id, keys: new Set<string>() });
  if (kept.current.id !== a.id) kept.current = { id: a.id, keys: new Set() };
  for (const i of changedOf(a, few)) kept.current.keys.add(i.key);
  const mine = a.sheet.pages.flatMap(p => p.items).filter(i => kept.current.keys.has(i.key));
  return <>
    <section className="as-page"><div className="grp">{T.basics}</div>{few.map(row)}</section>
    {mine.length > 0 && <section className="as-page"><div className="grp">{T.mine}</div>{mine.map(row)}</section>}
    <button className="btn as-all" onClick={whole}>{T.all(countOf(a))}</button>
  </>;
}

export function AppSettings({ a, L, page, setPage, changed, flash, dock }: {
  a: AppSet; L: Lang; page: string; setPage: (id: string) => void;
  /** Shows the wish at once; the app's own answer follows. */
  changed: (key: string, value: AppValue) => void;
  flash: (t: string, bad?: boolean) => void;
  dock: () => void;
}) {
  const T = APPSETS_T[L];
  const [q, setQ] = useState('');
  const [all, setAll] = useState(() => localStorage.getItem(ALL) === '1');
  const pages = a.sheet.pages;
  const now = pages.find(p => p.id === page) ?? pages[0];
  const words = useMemo(() => low(q).split(/\s+/).filter(Boolean), [q]);
  const parts = useMemo(() => {
    const all: { name: string; pages: AppPage[] }[] = [];
    for (const p of pages) {
      const at = all.find(x => x.name === p.part);
      if (at) at.pages.push(p); else all.push({ name: p.part, pages: [p] });
    }
    return all;
  }, [pages]);
  const open = (id: string) => invoke('appset_open', { app: a.id, page: id }).catch(e => flash(String(e), true));

  const ask = (key: string, value: AppValue) => {
    changed(key, value);
    return invoke('appset_wish', { app: a.id, key, value }).catch(e => flash(T.failed(a.name) + ' ' + String(e), true));
  };
  const set = (item: AppItem, value: AppValue) => {
    past.record(`${a.id}:${item.key}`, shown(a, item), value ?? item.default, v => ask(item.key, v as AppValue));
    void ask(item.key, value);
  };

  if (!a.ready || !now) return (
    <div className="as-none">
      <p className="muted">{T.none(a.name)}</p>
      <button className="btn" onClick={() => open('')}>{T.openApp(a.name)}</button>
    </div>
  );
  const part = parts.find(p => p.pages.includes(now))!;
  // the few most people look for come first; a page that was asked for (by a search, say) is shown as it is
  const few = all || page || words.length ? null : basicsOf(a);
  const whole = (on: boolean) => { localStorage.setItem(ALL, on ? '1' : '0'); setAll(on); setPage(''); };
  const row = (i: AppItem) => <Row key={i.key} a={a} item={i} L={L} set={v => set(i, v)} />;
  const list = words.length ? pages.map(p => ({ p, items: p.items.filter(i => has(i, words)) })).filter(x => x.items.length) : [{ p: now, items: now.items }];
  return <>
    <div className="as-top">
      <label className="as-find"><Ic n="search" sw={1.8} size={13} />
        <input className="inp" value={q} placeholder={T.find(a.name)} aria-label={T.find(a.name)} spellCheck={false} onChange={e => setQ(e.target.value)}
          onKeyDown={e => { if (e.key === 'Escape' && q) { e.stopPropagation(); setQ(''); } }} />
      </label>
      <button className="btn ghost sm" onClick={() => open(words.length ? '' : now.id)}>{T.openIn}</button>
    </div>
    {!a.running && <p className="as-off">{T.off(a.name)}</p>}
    {few && <Few a={a} few={few} T={T} row={row} whole={() => whole(true)} />}
    {!few && !words.length && parts.length > 1 && <div className="as-parts" role="tablist" aria-label={a.name}>
      {parts.map(p => <button key={p.name} role="tab" aria-selected={p === part} className={p === part ? 'on' : ''} onClick={() => setPage(p.pages[0].id)}>{p.name || a.name}</button>)}
    </div>}
    {!few && !words.length && part.pages.length > 1 && <div className="as-pages" role="tablist" aria-label={part.name}>
      {part.pages.map(p => <button key={p.id} role="tab" aria-selected={p === now} className={p === now ? 'on' : ''} onClick={() => setPage(p.id)}>{p.title}</button>)}
    </div>}
    {a.id === 'moonfiles' && now.id.startsWith('shell/dock') && !few && !words.length && <button className="as-link" onClick={dock}><Ic n="dock" sw={1.8} size={13} />{T.dock}</button>}
    {!few && list.map(({ p, items }) => (
      <section key={p.id} className="as-page">
        {(words.length > 0 || part.pages.length > 1) && <div className="grp">{words.length ? `${p.part === p.title || !p.part ? '' : p.part + ' · '}${p.title}` : p.title}</div>}
        {items.map(row)}
      </section>
    ))}
    {!list.length && <p className="muted">{T.nothing}</p>}
    {!few && !words.length && basicsOf(a) && <button className="as-link as-all" onClick={() => whole(false)}>{T.fewer}</button>}
  </>;
}

/** The apps of this PC with their settings, read anew whenever one of them puts its sheet up. */
export function useAppSets() {
  const [all, setAll] = useState<AppSet[]>([]);
  const read = () => invoke<AppSet[]>('appsets').then(l => { if (Array.isArray(l)) setAll(l.map(whole)); }).catch(() => { });
  useEffect(() => {
    void read();
    const off = on<string>('app-settings', id => {
      void invoke<AppSet>('appset', { app: id }).then(a => a && setAll(l => l.some(x => x.id === a.id) ? l.map(x => (x.id === a.id ? whole(a) : x)) : l)).catch(() => { });
    });
    // whether an app runs is read again when the window is looked at
    window.addEventListener('focus', read);
    return () => { off.then(f => f()); window.removeEventListener('focus', read); };
  }, []);
  const changed = (id: AppId, key: string, value: AppValue) => setAll(l => l.map(a => (a.id === id ? { ...a, wishes: { ...a.wishes, [key]: value } } : a)));
  return { all, changed };
}
