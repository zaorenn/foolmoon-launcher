// Tarif ederek bul: "the page with the green table I looked at last week" (src-tauri/src/describe.rs).
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, seen } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import * as i18n from '../../i18n/launcher/views/describe';

const L = lang();
const T = i18n.T[L];
type Found = { kind: string; title: string; sub: string; at: number; app: string; own: boolean };
type Answer = { found: Found[]; from: number | null; to: number | null; kind: string; color: string; words: string[] };
const ICON: Record<string, string> = { page: 'globe', picture: 'image', folder: 'folder', note: 'pen', command: 'term', download: 'down' };
const day = (t: number) => new Date(t).toLocaleDateString(L === 'tr' ? 'tr-TR' : 'en-US', { day: 'numeric', month: 'short' });
const where = (f: Found) => (f.kind === 'page' ? f.sub.split('/')[2]?.replace(/^www\./, '') : f.sub.slice(0, f.sub.lastIndexOf('\\')).replace(/^C:\\Users\\[^\\]+/i, '~')) || f.app;

export function DescribeView({ onBack, hide, initial = '' }: { onBack: () => void; hide: () => void; initial?: string }) {
  const [q, setQ] = useState(initial);
  const [a, setA] = useState<Answer | null>(null);
  const [busy, setBusy] = useState<'' | 'look' | 'think'>('');
  const [say, setSay] = useState('');
  const turn = useRef(0), list = useRef<HTMLDivElement>(null);
  const look = (text: string) => {
    const n = ++turn.current;
    setSay('');
    if (text.trim().length < 3) { setA(null); setBusy(''); return; }
    setBusy('look');
    invoke<Answer | null>('describe_find', { text }).then(r => { if (n === turn.current) setA(r); }, e => { if (n === turn.current) setSay(String(e)); }).finally(() => { if (n === turn.current) setBusy(''); });
  };
  useEffect(() => { const t = setTimeout(() => look(q), q === initial ? 0 : 600); return () => clearTimeout(t); }, [q]);
  const think = () => {
    const n = ++turn.current;
    setBusy('think'); setSay('');
    invoke<Found[] | null>('describe_think', { text: q }).then(f => { if (n !== turn.current) return; if (f?.length) setA(x => x && { ...x, found: f }); else setSay(T.nothing); }, () => { if (n === turn.current) setSay(T.noModel); }).finally(() => { if (n === turn.current) setBusy(''); });
  };
  const open = (f: Found) => (f.own ? seen.open(f.app, f.at) : invoke<void>('describe_open', { kind: f.kind, target: f.sub })).then(hide, () => setSay(T.gone));
  const key = (e: React.KeyboardEvent) => {
    const rows = [...(list.current?.querySelectorAll<HTMLElement>('.tlrow') ?? [])], i = rows.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'Escape') { e.preventDefault(); onBack(); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); rows[Math.min(rows.length - 1, i + 1)]?.focus(); }
    else if (e.key === 'ArrowUp' && i >= 0) { e.preventDefault(); (rows[i - 1] ?? e.currentTarget.querySelector('input'))?.focus(); }
    else if (e.key === 'Enter' && i < 0 && e.target instanceof HTMLInputElement) { e.preventDefault(); if (a?.found[0] && !busy) open(a.found[0]); }
  };
  const got = a && [a.from && (a.to! - a.from > 90_000_000 ? `${day(a.from)} – ${day(a.to! - 1)}` : day(a.from)), a.kind && T.kind[a.kind], a.color && T.color[a.color], ...a.words].filter(Boolean) as string[];
  return (
    <div className="lch slab rimmed describe" onKeyDown={key}>
      <div className="sbar">
        <button type="button" className="bk" onClick={onBack} aria-label={T.back} title={T.back}><Ic n="back" sw={2} /></button>
        <span className="chip"><Ic n="search" sw={1.8} />{T.title}</span>
        <input autoFocus value={q} placeholder={T.ph} aria-label={T.title} spellCheck={false} onChange={e => setQ(e.target.value)} />
      </div>
      {!!got?.length && <div className="dsgot" aria-label={T.got}>{got.map(g => <span key={g}>{g}</span>)}</div>}
      <div className="list tlbody" ref={list} aria-busy={!!busy}>
        {a?.found.map(f => (
          <button type="button" className="tlrow" key={f.kind + f.sub + f.at} title={f.sub} onClick={() => open(f)}>
            <span className="tlic"><Ic n={ICON[f.kind] ?? 'doc'} sw={1.8} size={14} /></span><span className="tlt">{f.title}</span><span className="tls">{where(f)}</span><span className="tlc">{day(f.at)}</span>
          </button>
        ))}
        {!a?.found.length && <p className="hnone">{busy === 'look' ? T.looking : a ? T.none : T.hint}</p>}
      </div>
      <div className="foot tdfoot"><span>{say || (a?.color && a.kind === 'page' ? T.noColor : T.note)}</span><span className="sp" />{!!a && <button type="button" className="mtgo" disabled={!!busy} onClick={think}><Ic n="sparkle" sw={1.8} size={13} />{busy === 'think' ? T.thinking : T.think}</button>}</div>
    </div>
  );
}
