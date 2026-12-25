// The store: looks and widgets people made. What is listed, liking, reporting and taking one's own out again; Discover and the
// widget shelf show it each in their own way.
import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, type Pack } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { TEXT } from '../i18n/settings/store';
import './store.css';

export const S = TEXT[lang()];
export type Good = { id: string; kind: 'look' | 'widget'; name: string; about: string; by: string; code: string; tags: string[]; likes: number; uses: number; liked: boolean; mine: boolean; hidden: boolean; /** Somebody is to look at it before it is shown again. */ waits?: boolean; pack?: Pack };
type Order = 'liked' | 'used' | 'new' | 'mine';
const PAGE = 36;

export function useStore(kind: Good['kind'], on: boolean, words: string) {
  const [order, setOrder] = useState<Order>('liked');
  const [list, setList] = useState<Good[] | null>(null), [bad, setBad] = useState(false), [more, setMore] = useState(false);
  const [q, setQ] = useState(words.trim()), turn = useRef(0);
  useEffect(() => { const id = setTimeout(() => setQ(words.trim()), 300); return () => clearTimeout(id); }, [words]);
  const load = useCallback((skip = 0) => {
    const mine = ++turn.current;
    if (!skip) setList(null);
    setBad(false);
    invoke<Good[] | null>('store_list', { kind, order, words: q, skip }).then(l => {
      if (mine !== turn.current) return;
      const got = l ?? [];
      // a spoilt one is left out of a page, so a page a little short is not the last
      setMore(got.length > PAGE / 2);
      setList(o => (skip && o ? [...o, ...got.filter(g => !o.some(x => x.id === g.id))] : got));
    }, () => { if (mine === turn.current) { setBad(true); setMore(false); setList(o => (skip ? o : [])); } });
  }, [kind, order, q]);
  useEffect(() => { if (on) load(); }, [on, load]);
  const patch = useCallback((id: string, p: Partial<Good> | null) => setList(o => o && (p ? o.map(g => (g.id === id ? { ...g, ...p } : g)) : o.filter(g => g.id !== id))), []);
  const used = useCallback((id: string) => { invoke<boolean>('store_mark', { id, what: 'use', on: true }).catch(() => {}); }, []);
  return { order, setOrder, list, bad, words: q, more, load, patch, used };
}
export type Store = ReturnType<typeof useStore>;

/** The order, and what to say when there is nothing to show. */
export function StoreHead({ s, onMore }: { s: Store; onMore?: boolean }) {
  if (onMore) return s.more && s.list?.length ? <button type="button" className="btn ghost sm st-more" onClick={() => s.load(s.list!.length)}>{S.more}</button> : null;
  return <>
    <div className="seg st-order" role="group" aria-label={S.order}>{(['liked', 'used', 'new', 'mine'] as const).map(o => <button key={o} type="button" aria-pressed={s.order === o} className={s.order === o ? 'on' : ''} onClick={() => s.setOrder(o)}>{S.orders[o]}</button>)}</div>
    {s.list && !s.list.length && <div className="mk-note" role="status"><span>{s.bad ? S.offline : s.words ? S.none : s.order === 'mine' ? S.mineEmpty : S.empty}</span>{s.bad && <button type="button" className="btn ghost sm" onClick={() => s.load()}><Ic n="refresh" sw={1.9} size={13} />{S.again}</button>}</div>}
  </>;
}

/** Liking, reporting and taking out. `small`: only the pictures, for a widget's caption. */
export function GoodActs({ g, s, flash, small, onReport }: { g: Good; s: Store; flash: (t: string, bad?: boolean) => void; small?: boolean; onReport: (g: Good) => void }) {
  const [ask, setAsk] = useState(false), [busy, setBusy] = useState(false);
  const like = () => {
    setBusy(true);
    invoke<boolean>('store_mark', { id: g.id, what: 'like', on: !g.liked }).then(ok => { if (ok) s.patch(g.id, { liked: !g.liked, likes: Math.max(0, g.likes + (g.liked ? -1 : 1)) }); else flash(S.signIn, true); }, e => flash(String(e), true)).finally(() => setBusy(false));
  };
  const drop = () => { if (!ask) { setAsk(true); return; } setAsk(false); invoke('store_drop', { id: g.id }).then(() => { s.patch(g.id, null); flash(S.dropped); }, e => flash(String(e), true)); };
  const again = () => { setBusy(true); invoke<string>('store_again', { id: g.id }).then(r => { flash(S.asked[r] ?? S.asked.none, r !== 'ok' && r !== 'wait'); if (r === 'ok') s.patch(g.id, { hidden: false }); if (r === 'wait') s.patch(g.id, { waits: true }); }, e => flash(String(e), true)).finally(() => setBusy(false)); };
  const cls = small ? 'wp-ic' : 'btn ghost sm', px = small ? 13 : 14;
  return <>
    <button type="button" className={cls + ' st-like' + (g.liked ? ' on' : '')} disabled={busy} aria-pressed={g.liked} aria-label={`${g.name}: ${g.liked ? S.liked : S.like} (${g.likes})`} title={g.liked ? S.liked : S.like} onClick={like}><Ic n="star" sw={1.9} size={px} />{(!small || g.likes > 0) && <span>{g.likes}</span>}</button>
    {g.mine && g.hidden && !g.waits && <button type="button" className={cls} disabled={busy} aria-label={`${g.name}: ${S.ask}`} title={S.ask} onClick={again}><Ic n="refresh" sw={1.9} size={px} />{!small && S.ask}</button>}
    {g.mine
      ? <button type="button" className={cls + (ask ? ' sure' : '')} aria-label={`${g.name}: ${ask ? S.sure : S.drop}`} title={ask ? S.sure : S.drop} onBlur={() => setAsk(false)} onClick={drop}><Ic n={ask && small ? 'check' : 'trash'} sw={1.8} size={px} />{!small && (ask ? S.sure : S.drop)}</button>
      : <button type="button" className={cls} aria-label={`${g.name}: ${S.report}`} title={S.report} onClick={() => onReport(g)}><Ic n="alert" sw={1.8} size={px} />{!small && S.report}</button>}
  </>;
}

export function GoodReport({ g, flash, onClose }: { g: Good; flash: (t: string, bad?: boolean) => void; onClose: () => void }) {
  const [why, setWhy] = useState(''), [words, setWords] = useState(''), [busy, setBusy] = useState(false);
  const go = (e: React.FormEvent) => {
    e.preventDefault(); setBusy(true);
    invoke<string>('store_report', { kind: 'item', about: g.id, why, words, proof: [] }).then(r => { flash(S.said[r] ?? S.said.form, r !== 'ok'); if (r === 'ok') onClose(); }, e => flash(String(e), true)).finally(() => setBusy(false));
  };
  return (
    <form className="st-rep" onSubmit={go} aria-label={`${S.report}: ${g.name}`} onKeyDown={e => { if (e.key === 'Escape') { e.stopPropagation(); onClose(); } }}>
      <b>{S.report}: {g.name}</b>
      <span className="mk-tags" role="radiogroup" aria-label={S.why}>{Object.keys(S.whys).map((w, i) => <button key={w} type="button" role="radio" autoFocus={!i} aria-checked={why === w} className={'mk-tag' + (why === w ? ' on' : '')} onClick={() => setWhy(w)}>{S.whys[w]}</button>)}</span>
      <span className="mk-line"><input className="inp" value={words} maxLength={1000} placeholder={S.words} aria-label={S.words} onChange={e => setWords(e.target.value)} /><button className="btn sm" disabled={!why || busy}>{S.send}</button><button type="button" className="btn ghost sm" onClick={onClose}>{S.cancel}</button></span>
    </form>
  );
}
