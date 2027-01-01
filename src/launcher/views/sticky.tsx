// Yapışık not: a note is left on a page, a site, a program or a file, and comes up when that is opened (src-tauri/src/sticky.rs).
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang, on } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import * as i18n from '../../i18n/launcher/views/sticky';

const T = i18n.T[lang()];
type Spot = { kind: 'page' | 'site' | 'app' | 'file'; key: string; name: string };
type Note = { id: string; on: Spot; text: string; made: number };
const ICON = { page: 'doc', site: 'globe', app: 'app', file: 'folder' };
const same = (a?: Spot, b?: Spot) => a?.kind === b?.kind && a?.key === b?.key;

export function StickyView({ onBack, file }: { onBack: () => void; file?: string }) {
  const [spots, setSpots] = useState<Spot[]>([]);
  const [notes, setNotes] = useState<Note[]>([]);
  const [at, setAt] = useState<Spot>();
  const [text, setText] = useState('');
  const [say, setSay] = useState('');
  const box = useRef<HTMLTextAreaElement>(null);
  const load = () => invoke<[Spot[], Note[]] | null>('sticky_look').then(r => { setNotes(r?.[1] ?? []); return r?.[0] ?? []; }, () => []);
  // a place that has a note already shows it, to be changed
  const pick = (s: Spot, all = notes) => { setAt(s); setText(all.find(n => same(n.on, s))?.text ?? ''); box.current?.focus(); };
  const add = (path?: string) => invoke<Spot | null>('sticky_file', { path: path ?? null }).then(s => { if (s) { setSpots(l => [s, ...l.filter(x => !same(x, s))]); pick(s); } }, e => setSay(String(e)));
  useEffect(() => {
    load().then(s => { setSpots(s); if (file) add(file); else if (s[0]) setAt(s[0]); });
    const un = on('sticky', () => { load(); });
    return () => { un.then(f => f()); };
  }, []);
  useEffect(() => { if (at) setText(notes.find(n => same(n.on, at))?.text ?? ''); }, [at]);
  const old = notes.find(n => same(n.on, at));
  const save = () => {
    if (!at || (!text.trim() && !old)) return;
    invoke('sticky_save', { note: { id: old?.id ?? '', on: at, text: text.trim(), made: old?.made ?? 0 } }).then(() => { setSay(text.trim() ? T.stuck : T.gone); setTimeout(() => setSay(''), 1800); return load(); }, e => setSay(String(e)));
  };
  const drop = (n: Note) => invoke('sticky_save', { note: { ...n, text: '' } }).then(() => { if (same(n.on, at)) setText(''); return load(); }, e => setSay(String(e)));
  return (
    <div className="lch slab rimmed sticky" onKeyDown={e => { if (e.key === 'Escape') { e.preventDefault(); onBack(); } else if (e.key === 'Enter' && e.ctrlKey) { e.preventDefault(); save(); } }}>
      <div className="sbar">
        <button type="button" className="bk" onClick={onBack} aria-label={T.back} title={T.back}><Ic n="back" sw={2} /></button>
        <span className="chip"><Ic n="pin" sw={1.8} />{T.title}</span>
      </div>
      <div className="stwhere" role="radiogroup" aria-label={T.where}>
        {spots.map(s => <button type="button" key={s.kind + s.key} role="radio" aria-checked={same(s, at)} title={s.key} onClick={() => pick(s)}><Ic n={ICON[s.kind]} sw={1.8} size={13} /><small>{T.kind[s.kind]}</small><b>{s.name}</b></button>)}
        <button type="button" onClick={() => add()}><Ic n="plus" sw={2} size={13} />{T.file}</button>
      </div>
      <div className="stpaper">
        <textarea ref={box} autoFocus value={text} maxLength={1200} readOnly={!at} placeholder={at ? T.ph : T.choose} aria-label={T.note} onChange={e => setText(e.target.value)} />
        <button type="button" className="mtgo" disabled={!at || (!text.trim() && !old)} onClick={save}>{old && !text.trim() ? T.del : old ? T.change : T.stick}</button>
      </div>
      <div className="list tlbody">
        {notes.map(n => (
          <div className="strow" key={n.id}>
            <button type="button" className="stmain" onClick={() => { setSpots(l => (l.some(x => same(x, n.on)) ? l : [n.on, ...l])); pick(n.on); }}><Ic n={ICON[n.on.kind]} sw={1.8} size={14} /><b>{n.on.name}</b><span>{n.text}</span></button>
            <button type="button" className="stx" aria-label={`${T.del}: ${n.on.name}`} title={T.del} onClick={() => drop(n)}><Ic n="trash" sw={1.8} size={13} /></button>
          </div>
        ))}
        {!notes.length && <p className="hnone">{T.none}</p>}
      </div>
      {say && <div className="tlsay" role="status">{say}</div>}
    </div>
  );
}
