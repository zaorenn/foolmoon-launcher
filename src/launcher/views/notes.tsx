import { useEffect, useMemo, useRef, useState } from 'react';
import { notes as N, moonnotes as Mn, api, on, lang, type Note, type Todo } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import { Keys } from '../menu';
import { composing } from '../../ui/text';
import { loose } from '../../ui/text';
import './notes.css';
import * as i18n from '../../i18n/launcher/views/notes';

const L = lang();
const T = i18n.T[L];

const loc = L === 'tr' ? 'tr-TR' : 'en-US';
const norm = loose;
function ago(t: number) {
  const s = (Date.now() - t) / 1000;
  const rtf = new Intl.RelativeTimeFormat(loc, { numeric: 'auto', style: 'short' });
  if (s < 60) return rtf.format(0, 'second');
  if (s < 3600) return rtf.format(-Math.round(s / 60), 'minute');
  if (s < 86400) return rtf.format(-Math.round(s / 3600), 'hour');
  // "yesterday", but "2 days ago" rather than the old-fashioned "evvelsi gün"
  const days = Math.round(s / 86400);
  if (s < 7 * 86400) return days <= 1 ? rtf.format(-days, 'day') : new Intl.RelativeTimeFormat(loc, { numeric: 'always', style: 'short' }).format(-days, 'day');
  return new Date(t).toLocaleDateString(loc, { day: 'numeric', month: 'short' });
}
function due(t: number) {
  const d = new Date(t), now = new Date();
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const hm = d.toLocaleTimeString(loc, { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' });
  const diff = Math.round((day(d) - day(now)) / 864e5);
  return { text: diff === 0 ? `${T.today} ${hm}` : diff === 1 ? `${T.tomorrow} ${hm}` : d.toLocaleDateString(loc, { day: 'numeric', month: 'short' }) + ' ' + hm, late: t < Date.now() };
}
const titleOf = (n: Note) => n.text.trim().split('\n')[0].slice(0, 80) || T.untitled;
const restOf = (n: Note) => n.text.trim().split('\n').slice(1).join(' ').trim().slice(0, 90);

export function NotesView({ onBack, initial }: { onBack: () => void; initial?: 'notes' | 'todo' }) {
  const [tab, setTab] = useState<'notes' | 'todo'>(initial ?? 'notes');
  const [q, setQ] = useState('');
  const [list, setList] = useState<Note[]>([]);
  const [todos, setTodos] = useState<Todo[]>([]);
  const [sel, setSel] = useState(0);
  const [draft, setDraft] = useState<{ id: string; text: string } | null>(null);
  const [armed, setArmed] = useState('');
  const [toast, setToast] = useState('');
  const input = useRef<HTMLInputElement>(null);
  const editor = useRef<HTMLTextAreaElement>(null);
  const listEl = useRef<HTMLDivElement>(null);
  const saveT = useRef(0);
  /** MoonNotes is installed: the notes are there, and this tab says so (and moves what is still here). */
  const [mn, setMn] = useState(false);
  const [moving, setMoving] = useState(false);
  useEffect(() => { Mn.here().then(setMn, () => {}); }, []);
  const openMn = () => { Mn.open(); api.hideLauncher(); };
  const moveAll = () => {
    if (moving) return;
    setMoving(true);
    Mn.moveAll().then(n => { setMoving(false); load(); setToast(T.mnMoved(n)); setTimeout(() => setToast(''), 2600); }, () => setMoving(false));
  };

  const load = () => { N.list().then(setList); N.todos().then(setTodos); };
  useEffect(() => { load(); input.current?.focus(); const u = on('notes-changed', load); return () => { u.then(f => f()); }; }, []);
  useEffect(() => { setSel(0); setArmed(''); }, [tab, q]);

  const shownNotes = useMemo(() => { const qq = norm(q.trim()); return qq ? list.filter(n => norm(n.text).includes(qq)) : list; }, [list, q]);
  const openTodos = todos.filter(t => !t.done), doneTodos = todos.filter(t => t.done);
  const rows = tab === 'notes' ? shownNotes.length : todos.length;
  const cur = tab === 'notes' ? shownNotes[sel] : undefined;
  const curTodo = tab === 'todo' ? [...openTodos, ...doneTodos][sel] : undefined;

  // Edits save themselves shortly after typing stops, and at once when another note is picked,
  // the tab changes or the launcher closes: nothing typed is lost to a quick switch.
  const pending = useRef<{ id: string; text: string; pinned: boolean } | null>(null);
  const draftRef = useRef(draft);
  draftRef.current = draft;
  /** A new note left without a word in it is not kept. */
  const dropBlank = () => { const d = draftRef.current; if (!pending.current && d?.id && !d.text.trim()) N.remove(d.id); };
  const flush = () => {
    clearTimeout(saveT.current);
    const p = pending.current;
    pending.current = null;
    return p ? N.save(p) : Promise.resolve(null);
  };
  /** Forgets an unsaved edit of a note that is being deleted, so saving it cannot bring it back. */
  const drop = (id: string) => { if (pending.current?.id === id) { clearTimeout(saveT.current); pending.current = null; } };
  // The editor follows the selected note.
  useEffect(() => {
    if (pending.current && (tab !== 'notes' || pending.current.id !== cur?.id)) flush();
    else if (draftRef.current && draftRef.current.id !== cur?.id) dropBlank();
    if (tab === 'notes') setDraft(cur ? { id: cur.id, text: cur.text } : null);
  }, [cur?.id, tab]);
  // A saved note moves up the list; the selection moves with it instead of landing on another.
  useEffect(() => {
    if (tab !== 'notes' || !draft) return;
    const i = shownNotes.findIndex(n => n.id === draft.id);
    if (i >= 0 && i !== sel) setSel(i);
  }, [shownNotes]);
  const edit = (text: string) => {
    if (!draft) return;
    setDraft({ ...draft, text });
    pending.current = { id: draft.id, text, pinned: cur?.pinned ?? false };
    clearTimeout(saveT.current);
    // An emptied note is deleted when it is saved, so that waits until the note is left: text
    // selected and typed over must not delete it in the pause between.
    if (text.trim()) saveT.current = window.setTimeout(flush, 450);
  };
  useEffect(() => () => { if (pending.current) flush(); else dropBlank(); }, []);
  useEffect(() => { listEl.current?.querySelector<HTMLElement>(`[data-n="${sel}"]`)?.scrollIntoView({ block: 'nearest' }); }, [sel]);

  const say = (t: string) => { setToast(t); setTimeout(() => setToast(x => (x === t ? '' : x)), 1500); };
  const confirm = (key: string, fn: () => void) => { if (armed === key) { setArmed(''); fn(); } else { setArmed(key); say(T.again); setTimeout(() => setArmed(a => (a === key ? '' : a)), 2500); } };

  const newNote = async (text = '') => {
    await flush();
    const n = await N.save({ text });
    setQ('');
    await N.list().then(setList);
    if (n) { setSel(0); requestAnimationFrame(() => { editor.current?.focus(); const l = editor.current?.value.length ?? 0; editor.current?.setSelectionRange(l, l); }); }
  };
  const addTodo = async () => { const t = q.trim(); if (!t) return; await N.saveTodo({ text: t }); setQ(''); load(); };
  const toggle = (t: Todo) => N.saveTodo({ ...t, done: !t.done }).then(load);

  // pinning keeps what is typed in the editor, saved or not yet
  const pin = (n: Note) => {
    const text = pending.current?.id === n.id ? pending.current.text : draft?.id === n.id ? draft.text : n.text;
    drop(n.id);
    return N.save({ ...n, text, pinned: !n.pinned }).then(load);
  };
  const removeNote = (n: Note) => confirm(n.id, () => { drop(n.id); N.remove(n.id).then(load); });
  const clearDone = () => Promise.all(doneTodos.map(t => N.removeTodo(t.id))).then(load);
  const key = (e: React.KeyboardEvent | KeyboardEvent) => {
    if (composing(e)) return;
    const ctrl = e.ctrlKey || e.metaKey;
    // Ctrl+X with text selected in the search field is a plain cut.
    const cut = ctrl && e.key.toLowerCase() === 'x' && !!input.current && input.current.selectionStart !== input.current.selectionEnd && document.activeElement === input.current;
    if (cut) return;
    if (e.key === 'Tab') { e.preventDefault(); setTab(t => (t === 'notes' ? 'todo' : 'notes')); return; }
    // never below the first row: on an empty list the selection would go to -1 and stay off the list once rows come
    if (e.key === 'ArrowDown') { e.preventDefault(); setSel(s => Math.max(0, Math.min(rows - 1, s + 1))); return; }
    if (e.key === 'ArrowUp') { e.preventDefault(); setSel(s => Math.max(0, s - 1)); return; }
    if (e.key === 'Escape' || (e.key === 'Backspace' && !q)) { e.preventDefault(); if (q) setQ(''); else onBack(); return; }
    if (ctrl && e.key.toLowerCase() === 'n') { e.preventDefault(); if (tab === 'notes') newNote(); else input.current?.focus(); return; }
    if (tab === 'notes' && mn) {
      if (e.key === 'Enter') { e.preventDefault(); openMn(); return; }
      if (ctrl && e.key.toLowerCase() === 'm' && list.length) { e.preventDefault(); moveAll(); return; }
      return;
    }
    if (tab === 'notes') {
      if (e.key === 'Enter') { e.preventDefault(); if (q.trim() && !shownNotes.length) newNote(q.trim()); else if (q.trim() && e.shiftKey) newNote(q.trim()); else if (cur) editor.current?.focus(); else if (q.trim()) newNote(q.trim()); return; }
      if (ctrl && e.key.toLowerCase() === 'p' && cur) { e.preventDefault(); pin(cur); return; }
      if (ctrl && e.key.toLowerCase() === 'x' && cur) { e.preventDefault(); removeNote(cur); return; }
    } else {
      if (e.key === 'Enter' && q.trim()) { e.preventDefault(); addTodo(); return; }
      if ((e.key === 'Enter' || (ctrl && e.key === ' ')) && curTodo) { e.preventDefault(); toggle(curTodo); return; }
      if (ctrl && e.key.toLowerCase() === 'x' && curTodo) { e.preventDefault(); confirm(curTodo.id, () => N.removeTodo(curTodo.id).then(load)); return; }
    }
  };
  // The editor keeps its own keys (arrows, Enter, Ctrl+X cuts text) but the view's shortcuts
  // still work from it; before, every key stopped there.
  const editorKey = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    e.stopPropagation();
    const ctrl = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
    if (e.key === 'Escape') { e.preventDefault(); input.current?.focus(); }
    else if (e.key === 'Tab' && !e.shiftKey) { e.preventDefault(); setTab('todo'); requestAnimationFrame(() => input.current?.focus()); }
    else if (ctrl && k === 'n') { e.preventDefault(); newNote(); }
    else if (ctrl && k === 'p' && cur) { e.preventDefault(); pin(cur); }
  };
  // Keys pressed after a click on the list (focus left on the page) reach the view too.
  const keyRef = useRef(key);
  keyRef.current = key;
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      // Fields and buttons sit inside the view, whose own handler already has these keys.
      if (t?.closest?.('input,textarea,select,button,[contenteditable]')) return;
      const printable = e.key.length === 1 && !e.ctrlKey && !e.altKey && !e.metaKey;
      input.current?.focus();
      if (!printable) keyRef.current(e);
    };
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  }, []);

  const words = draft ? draft.text.trim().split(/\s+/).filter(Boolean).length : 0;
  let n = -1;
  const todoRow = (t: Todo) => {
    n++;
    const i = n;
    const d = t.due ? due(t.due) : null;
    return (
      <div key={t.id} data-n={i} className={'trow' + (i === sel ? ' s' : '') + (t.done ? ' done' : '')} onMouseMove={() => sel !== i && setSel(i)} onClick={() => setSel(i)}>
        <button className="tick" onClick={e => { e.stopPropagation(); toggle(t); }} aria-label={t.done ? T.undo : T.done}><Ic n="check" sw={2.6} /></button>
        <span className="ttext">{t.text}</span>
        {d && !t.done && <span className={'due' + (d.late ? ' late' : '')}>{d.late ? T.overdue + ' · ' : ''}{d.text}</span>}
        {t.done && t.done_at && <span className="when">{ago(t.done_at)}</span>}
      </div>
    );
  };

  return (
    <div className="lch notes-view slab rimmed" onKeyDown={key}>
      <div className="sbar">
        <button className="bk" onClick={onBack} aria-label={T.back}><Ic n="back" sw={2} /></button>
        <div className="seg" role="tablist">
          <button role="tab" aria-selected={tab === 'notes'} className={tab === 'notes' ? 'on' : ''} onClick={() => setTab('notes')}><Ic n="pen" sw={1.9} />{T.notes}</button>
          <button role="tab" aria-selected={tab === 'todo'} className={tab === 'todo' ? 'on' : ''} onClick={() => setTab('todo')}><Ic n="check" sw={2.2} />{T.todo}{openTodos.length > 0 && <b>{openTodos.length}</b>}</button>
        </div>
        <input ref={input} value={q} spellCheck={false} placeholder={tab === 'notes' ? T.phNotes : T.phTodo} aria-label={tab === 'notes' ? T.phNotes : T.phTodo} onChange={e => setQ(e.target.value)} />
      </div>

      {tab === 'notes' && mn ? (
        <div className="sbody mn-here">
          <div className="mn-card">
            <span className="mn-mark"><Ic n="pen" sw={1.9} /></span>
            <b>{T.mnTitle}</b>
            <span>{T.mnText}</span>
            <div className="mn-acts">
              <button className="pa" onClick={openMn}>{T.mnOpen} <Keys keys={['↵']} /></button>
              {list.length > 0 && <button className="pa ab" disabled={moving} onClick={moveAll}>{T.mnMove(list.length)} <Keys keys={['Ctrl', 'M']} /></button>}
            </div>
          </div>
        </div>
      ) : tab === 'notes' ? (
        <div className={'sbody' + (shownNotes.length || draft ? ' has-detail' : '')}>
          <div className="list nlist" ref={listEl}>
            {shownNotes.map((x, i) => (
              <div key={x.id} data-n={i} className={'nrow' + (i === sel ? ' s' : '')} onMouseDown={() => setSel(i)} onDoubleClick={() => editor.current?.focus()}>
                <div className="nt">{x.pinned && <i className="pin" />}<b>{titleOf(x)}</b></div>
                <div className="ns"><span>{ago(x.updated)}</span>{restOf(x) && <em>{restOf(x)}</em>}</div>
              </div>
            ))}
            {!shownNotes.length && <div className="empty pad">{q.trim() ? <span>↵ {T.newNote}: “{q.trim().slice(0, 40)}”</span> : <span><Ic n="pen" sw={1.5} size={26} /><br />{T.empty}</span>}</div>}
          </div>
          {draft && (
            <div className="detail neditor">
              <textarea ref={editor} value={draft.text} spellCheck={false} aria-label={titleOf({ text: draft.text } as Note)} onChange={e => edit(e.target.value)} onKeyDown={editorKey} />
              <div className="nmeta"><span>{T.words(words)}</span><span>{T.edited} {cur ? ago(cur.updated) : ''}</span></div>
            </div>
          )}
        </div>
      ) : (
        <div className="list tlist" ref={listEl}>
          {openTodos.map(todoRow)}
          {doneTodos.length > 0 && <div className="sec">{T.finished}</div>}
          {doneTodos.map(todoRow)}
          {!todos.length && <div className="empty pad"><span><Ic n="check" sw={1.5} size={26} /><br />{T.emptyTodo}</span></div>}
        </div>
      )}

      <div className="foot">
        {toast ? <span className="toast">{toast}</span> : <span className="gtitle">{tab === 'notes' ? T.ncount(list.length) : T.count(openTodos.length, doneTodos.length)}</span>}
        <span className="sp" />
        <span className="hint">{tab === 'notes' ? T.todo : T.notes} <Keys keys={['Tab']} /></span>
        <span className="bar" />
        {tab === 'notes' && mn
          ? <button className="pa" onClick={openMn}>{T.mnOpen} <Keys keys={['↵']} /></button>
          : tab === 'notes'
          ? <><button className="pa ab" onClick={() => newNote()}>{T.newNote} <Keys keys={['Ctrl', 'N']} /></button>
            {cur && <><span className="bar" /><button className="pa ab" onClick={() => pin(cur)}>{cur.pinned ? T.unpin : T.pin} <Keys keys={['Ctrl', 'P']} /></button></>}
            {cur && <><span className="bar" /><button className="pa ab" onClick={() => removeNote(cur)}>{T.del} <Keys keys={['Ctrl', 'X']} /></button></>}</>
          : q.trim()
            ? <button className="pa" onClick={addTodo}>{T.add} <Keys keys={['↵']} /></button>
            : <>{curTodo && <><button className="pa" onClick={() => toggle(curTodo)}>{curTodo.done ? T.undo : T.done} <Keys keys={['↵']} /></button><span className="bar" /><button className="pa ab" onClick={() => confirm(curTodo.id, () => N.removeTodo(curTodo.id).then(load))}>{T.del} <Keys keys={['Ctrl', 'X']} /></button></>}
              {doneTodos.length > 0 && <>{curTodo && <span className="bar" />}<button className="pa ab" onClick={() => confirm('done', clearDone)}>{T.clear}</button></>}</>}
      </div>
    </div>
  );
}
