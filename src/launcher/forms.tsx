import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { store, lang, type Snippet, type Quicklink } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/launcher/forms';

const L = lang();
const T = i18n.T[L];

type Props<X> = { item?: X; onDone: () => void };

function Shell({ title, err, onSave, onDelete, onBack, children }: { title: string; err: string; onSave: () => void; onDelete?: () => void; onBack: () => void; children: React.ReactNode }) {
  const ref = useRef<HTMLFormElement>(null);
  useEffect(() => { ref.current?.querySelector<HTMLElement>('input,textarea')?.focus(); }, []);
  // Delete asks once more, as Ctrl+X in the list does: one click took the snippet with all its text
  const [sure, setSure] = useState(false);
  useEffect(() => { if (!sure) return; const t = setTimeout(() => setSure(false), 2500); return () => clearTimeout(t); }, [sure]);
  const key = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') { e.preventDefault(); onBack(); }
    else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); onSave(); }
  };
  return (
    <form className="form" ref={ref} onKeyDown={key} onSubmit={e => { e.preventDefault(); onSave(); }}>
      <div className="sbar"><button type="button" className="bk" onClick={onBack} aria-label={T.back} title={T.back}><Ic n="back" sw={2} /></button><b className="ft">{title}</b></div>
      <div className="fbody">{children}{err && <p className="ferr">{err}</p>}</div>
      <div className="foot">
        {onDelete && <button type="button" className={'fdel' + (sure ? ' sure' : '')} onClick={() => { if (sure) { setSure(false); onDelete(); } else setSure(true); }}>{sure ? T.sure : T.del}</button>}
        <button type="submit" className="pa">{T.save} <span className="kb">Ctrl</span><span className="kb">↵</span></button>
      </div>
    </form>
  );
}

export function SnippetForm({ item, onDone }: Props<Snippet>) {
  const [name, setName] = useState(item?.name ?? '');
  const [text, setText] = useState(item?.text ?? '');
  const [keyword, setKeyword] = useState(item?.keyword ?? '');
  const [pv, setPv] = useState('');
  const [err, setErr] = useState('');
  useEffect(() => { const t = setTimeout(() => { if (/\{\w+\}/.test(text)) store.preview(text).then(setPv); else setPv(''); }, 150); return () => clearTimeout(t); }, [text]);
  const save = async () => {
    if (!name.trim() || !text) return setErr(T.need);
    try { await store.saveSnippet({ id: item?.id ?? '', name: name.trim(), keyword, text, uses: item?.uses ?? 0 }); onDone(); }
    catch (e) { setErr(String(e).includes('keyword-taken') ? T.taken : String(e)); }
  };
  return (
    <Shell title={item ? T.editSnippet : T.newSnippet} err={err} onSave={save} onBack={onDone} onDelete={item ? () => store.deleteSnippet(item.id).then(onDone, e => setErr(String(e))) : undefined}>
      <label>{T.name}<input value={name} onChange={e => setName(e.target.value)} /></label>
      <label>{T.text}<textarea rows={5} value={text} onChange={e => setText(e.target.value)} /><small>{T.textHint}</small></label>
      {pv && <div className="fpv"><small>{T.preview}</small><pre>{pv}</pre></div>}
      <label>{T.keyword}<input value={keyword} onChange={e => setKeyword(e.target.value.replace(/\s/g, ''))} /><small>{T.kwHint}</small></label>
    </Shell>
  );
}

/** The open windows and their places kept under a name (Settings ▸ Windows shows and changes them). */
export function DeskForm({ onDone }: { onDone: () => void }) {
  const [name, setName] = useState('');
  const [err, setErr] = useState('');
  const [note, setNote] = useState('');
  const save = () => { if (!name.trim()) return setErr(T.deskNeed); invoke('desk_save', { name: name.trim(), note: note.trim() || null }).then(onDone, e => setErr(String(e))); };
  return (
    <Shell title={T.newDesk} err={err} onSave={save} onBack={onDone}>
      <label>{T.name}<input value={name} maxLength={40} placeholder={T.deskPh} onChange={e => setName(e.target.value)} /><small>{T.deskHint}</small></label>
      <label>{T.deskNote}<input value={note} maxLength={1200} placeholder={T.deskNotePh} onChange={e => setNote(e.target.value)} /></label>
    </Shell>
  );
}

export function LinkForm({ item, onDone }: Props<Quicklink>) {
  const [name, setName] = useState(item?.name ?? '');
  const [url, setUrl] = useState(item?.url ?? '');
  const [keyword, setKeyword] = useState(item?.keyword ?? '');
  const [err, setErr] = useState('');
  const save = async () => {
    if (!name.trim() || !url.trim()) return setErr(T.need);
    try { await store.saveLink({ id: item?.id ?? '', name: name.trim(), keyword: keyword.trim(), url: url.trim(), uses: item?.uses ?? 0 }); onDone(); }
    catch (e) { setErr(String(e).includes('keyword-taken') ? T.takenLink : String(e)); }
  };
  return (
    <Shell title={item ? T.editLink : T.newLink} err={err} onSave={save} onBack={onDone} onDelete={item ? () => store.deleteLink(item.id).then(onDone, e => setErr(String(e))) : undefined}>
      <label>{T.name}<input value={name} onChange={e => setName(e.target.value)} /></label>
      <label>{T.url}<input value={url} spellCheck={false} onChange={e => setUrl(e.target.value)} placeholder="https://www.google.com/search?q={query}" /><small>{T.urlHint}</small></label>
      <label>{T.keyword}<input value={keyword} onChange={e => setKeyword(e.target.value.replace(/\s/g, ''))} /><small>{T.linkKwHint}</small></label>
    </Shell>
  );
}
