import { useEffect, useMemo, useState } from 'react';
import { clip, on, lang, api, type Clip } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import { loose } from '../../ui/text';
import { daysAgo } from '../../ui/time';
import { Split, Dropdown, type Item } from './split';
import type { Act } from '../menu';
import { diff } from '../diff';
import * as i18n from '../../i18n/launcher/views/clipboard';

const L = lang();
const T = i18n.T[L];

const norm = loose;
/** How much of a long text the preview draws: all of a copied log froze the launcher. */
const PREVIEW = 20_000;
const words = (c: Clip) => c.kind === 'text' || c.kind === 'code' || c.kind === 'link';
const countChars = (s: string) => { let n = 0; for (const _ of s) n++; return n; };
const countWords = (s: string) => { let n = 0; for (const _ of s.matchAll(/\S+/g)) n++; return n; };
const icon: Record<string, string> = { text: 'doc', link: 'link', code: 'term', color: 'palette', image: 'app', files: 'doc' };
const fmtTime = (t: number) => new Date(t).toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US', { day: 'numeric', month: 'short', hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' });
const dayOf = (t: number) => { const ago = daysAgo(t, Date.now()); return ago <= 0 ? T.today : ago === 1 ? T.yesterday : T.older; };
const titleOf = (c: Clip) => c.kind === 'image' ? `${T.image} ${c.w}×${c.h}` : c.kind === 'files' ? c.files.map(f => f.split('\\').pop()).join(', ') : c.text.replace(/\s+/g, ' ').trim().slice(0, 120);

export function ClipboardView({ onBack, hide }: { onBack: () => void; hide: () => void }) {
  const [items, setItems] = useState<Clip[]>([]);
  const [q, setQ] = useState('');
  const [kind, setKind] = useState('all');
  const [img, setImg] = useState<Record<string, string>>({});
  const [armed, setArmed] = useState(false);
  // the text the others are held against
  const [mark, setMark] = useState('');
  const load = () => clip.list().then(setItems);
  // while paused nothing copied is kept: for passwords, or a screen share
  const [until, setUntil] = useState(0);
  useEffect(() => {
    load();
    clip.paused().then(setUntil, () => {});
    const u = [on('clip-changed', load), on<number>('clip-paused', setUntil)];
    return () => { u.forEach(p => p.then(f => f())); };
  }, []);
  useEffect(() => { if (!until) return; const id = window.setTimeout(() => setUntil(0), Math.max(0, until - Date.now())); return () => clearTimeout(id); }, [until]);
  const pauseAct: Act = until
    ? { id: 'pause', title: T.resume, icon: 'play', keys: ['Ctrl', 'Shift', 'H'], sep: true, run: () => { clip.pause(0).then(setUntil); } }
    : { id: 'pause', title: T.pause, icon: 'pause', keys: ['Ctrl', 'Shift', 'H'], sep: true, run: () => { clip.pause(15).then(setUntil); } };
  // what reading an image's text did, shown in the footer for a moment
  const [note, setNote] = useState('');
  useEffect(() => { if (!note || note === T.reading) return; const id = window.setTimeout(() => setNote(''), 3500); return () => clearTimeout(id); }, [note]);
  const failed = (e: unknown) => {
    const m = String(e);
    setNote(m === 'clipboard busy' ? T.busy : m === 'no-clip' ? T.gone : m.includes('not ready') ? T.notSaved : m);
    load();
  };
  const readText = (c: Clip) => {
    setNote(T.reading);
    clip.ocr(c.id).then(t => setNote(t.trim() ? T.read(t.split('\n').length) : T.noText), failed);
  };
  const untilText = until ? new Date(until).toLocaleTimeString(L === 'tr' ? 'tr-TR' : 'en-US', { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' }) : '';

  // what each entry is searched by, made once per list rather than for every entry on every key
  const hay = useMemo(() => new Map(items.map(c => [c.id, norm(c.text + ' ' + c.files.join(' ') + ' ' + c.app)])), [items]);
  const shown = useMemo(() => {
    const qq = norm(q.trim());
    return items
      .filter(c => kind === 'all' || (kind === 'pinned' ? c.pinned : c.kind === kind))
      .filter(c => !qq || (hay.get(c.id) ?? '').includes(qq))
      .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.time - a.time);
  }, [items, hay, q, kind]);

  const actsFor = (c: Clip): Act[] => {
    const a: Act[] = [
      { id: 'paste', title: T.paste, icon: 'enter', keys: ['↵'], run: () => { clip.paste(c.id).catch(failed); } },
      { id: 'copy', title: T.copy, icon: 'copy', keys: ['Ctrl', '↵'], run: () => { clip.copy(c.id).then(hide, failed); } },
    ];
    if (c.kind === 'link') a.push({ id: 'open', title: T.openLink, icon: 'ext', keys: ['Ctrl', 'O'], run: () => { api.open(/^https?:/.test(c.text.trim()) ? c.text.trim() : 'https://' + c.text.trim()); hide(); } });
    if (words(c)) a.push({ id: 'diff', title: mark === c.id ? T.diffEnd : T.diff, icon: 'tune', keys: ['Ctrl', 'D'], run: () => { setMark(mark === c.id ? '' : c.id); setNote(mark === c.id ? '' : T.diffNow); } });
    if (c.kind === 'image') a.push({ id: 'ocr', title: T.ocr, icon: 'doc', keys: ['Ctrl', 'T'], run: () => readText(c) });
    if (c.kind === 'files') a.push(
      { id: 'open', title: T.openFile, icon: 'ext', keys: ['Ctrl', 'O'], run: () => { api.open(c.files[0]); hide(); } },
      { id: 'reveal', title: T.reveal, icon: 'doc', keys: ['Ctrl', 'Shift', 'O'], run: () => { api.reveal(c.files[0]); hide(); } },
    );
    a.push(
      { id: 'pin', title: c.pinned ? T.unpin : T.pin, icon: 'star', keys: ['Ctrl', 'Shift', 'P'], sep: true, run: () => clip.pin(c.id).then(load, failed) },
      { id: 'del', title: T.del, icon: 'trash', keys: ['Ctrl', 'X'], sep: true, run: () => clip.remove(c.id).then(load, failed) },
      { id: 'clear', title: armed ? T.again : T.clear, icon: 'trash', keys: ['Ctrl', 'Shift', 'X'], run: () => { if (armed) { clip.clear().then(load, failed); setArmed(false); } else { setArmed(true); setTimeout(() => setArmed(false), 2500); } } },
      pauseAct,
    );
    return a;
  };

  const its: Item[] = shown.map(c => ({
    key: c.id,
    section: c.pinned ? T.pinned : dayOf(c.time),
    icon: c.kind === 'color' ? <span className="ic sw" style={{ background: c.text.trim() }} /> : <span className="ic glyph"><Ic n={icon[c.kind]} sw={1.8} /></span>,
    title: titleOf(c),
    accessory: c.id === mark ? <Ic n="tune" sw={1.8} size={12} /> : c.pinned ? <Ic n="star" sw={1.8} size={12} /> : undefined,
    acts: actsFor(c),
  }));

  const onSelect = (it?: Item) => {
    const c = it && items.find(x => x.id === it.key);
    if (c?.kind === 'image' && !img[c.id]) clip.image(c.id).then(u => u && setImg(m => ({ ...m, [c.id]: u })));
  };

  const detail = (it: Item) => {
    const c = items.find(x => x.id === it.key);
    if (!c) return null;
    const held = mark !== c.id && words(c) ? items.find(x => x.id === mark) : undefined;
    const meta: [string, string][] = [[T.source, c.app || '—'], [T.type, ({ text: T.text, link: T.link, code: T.code, color: T.color, image: T.image, files: T.files } as Record<string, string>)[c.kind]]];
    if (c.kind === 'text' || c.kind === 'link' || c.kind === 'code') meta.push([T.chars, String(countChars(c.text))], [T.words, String(countWords(c.text))]);
    if (c.kind === 'image') meta.push([T.size, `${c.w}×${c.h}`]);
    if (c.kind === 'files') meta.push([T.files, String(c.files.length)]);
    meta.push([T.copied, T.count(c.copies || 1)], [T.time, fmtTime(c.time)]);
    return (
      <>
        <div className="pv">
          {held ? <pre className="code cmp">{(held.text === c.text ? [{ t: 'same', s: T.diffSame }] : diff(held.text.slice(0, PREVIEW), c.text.slice(0, PREVIEW))).map((p, i) => p.t === 'in' ? <ins key={i}>{p.s}</ins> : p.t === 'out' ? <del key={i}>{p.s}</del> : p.s)}</pre>
            : c.kind === 'image' ? (img[c.id] ? <img src={img[c.id]} alt="" /> : null)
            : c.kind === 'color' ? <div className="swatch" style={{ background: c.text.trim() }}><span>{c.text.trim()}</span></div>
            : c.kind === 'files' ? <ul className="flist">{c.files.map(f => <li key={f}><Ic n="doc" sw={1.7} size={14} />{f}</li>)}</ul>
            : <pre className={c.kind === 'code' ? 'code' : undefined}>{c.text.length > PREVIEW ? c.text.slice(0, PREVIEW) + ' …' : c.text}</pre>}
        </div>
        <dl className="meta">{meta.map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
      </>
    );
  };

  return (
    <Split chip={T.chip} placeholder={T.ph} query={q} onQuery={setQ} items={its} detail={detail} onBack={onBack} onSelect={onSelect}
      empty={q.trim() ? T.none(q.trim().slice(0, 40)) : kind !== 'all' && items.length ? T.noneKind : T.empty}
      footerLeft={note ? <span className={note === T.reading ? 'gtitle' : 'toast'}>{note}</span> : until ? <button className="gtitle paused" onClick={() => { clip.pause(0).then(setUntil); }}><Ic n="pause" sw={2} size={11} />{T.paused(untilText)}</button> : <span className="gtitle">{T.items(shown.length)}</span>}
      filter={<Dropdown value={kind} onChange={setKind} options={[{ v: 'all', label: T.all }, { v: 'pinned', label: T.pinned }, { v: 'text', label: T.text }, { v: 'link', label: T.link }, { v: 'code', label: T.code }, { v: 'image', label: T.image }, { v: 'files', label: T.files }, { v: 'color', label: T.color }]} />} />
  );
}
