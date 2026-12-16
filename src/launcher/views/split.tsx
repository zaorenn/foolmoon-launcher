import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { Ic } from '../../ui/icons';
import { Menu, Keys, comboOf, matches, altDigit, firstInView, type Act } from '../menu';
import { lang } from '../../ui/bridge';
import { LiquidSelect } from '../../ui/liquid';
import { composing } from '../../ui/text';
import { getLook, watchLook } from '../../ui/look';
import * as i18n from '../../i18n/launcher/views/split';

const L = lang();
const T = i18n.T[L];

export type Item = { key: string; section?: string; icon: ReactNode; title: string; sub?: string; accessory?: ReactNode; acts: Act[] };

/**
 * A command view: search bar with a back chip, a list on the left, a live preview on the right
 * (or full-width list / grid when there is no preview), and the shared footer with the primary
 * action and the Ctrl+K action panel. Keyboard, mouse and right-click behave the same as the
 * root search.
 */
/** How many items are drawn at first, and added each time the end comes into view. */
const PAGE = 150;

export function Split({ chip, placeholder, query, onQuery, items, detail, onBack, filter, grid, empty, footerLeft, onSelect }: {
  chip: string;
  placeholder: string;
  query: string;
  onQuery: (q: string) => void;
  items: Item[];
  detail?: (it: Item) => ReactNode;
  onBack: () => void;
  filter?: ReactNode;
  grid?: number;
  empty?: ReactNode;
  footerLeft?: ReactNode;
  onSelect?: (it: Item | undefined) => void;
}) {
  const [sel, setSel] = useState(0);
  const [menu, setMenu] = useState(false);
  const [at, setAt] = useState<{ x: number; y: number } | undefined>();
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [keysOn, setKeysOn] = useState(getLook().keys);
  useEffect(() => { const un = watchLook(l => setKeysOn(l.keys)); return () => { un.then(f => f()); }; }, []);
  const [top, setTop] = useState(0);
  // Drawn a page at a time, more as the list is scrolled or walked down: a clipboard history of a
  // few thousand entries (or every emoji) drawn whole was slow to open, and every arrow key redrew
  // all of it.
  const [limit, setLimit] = useState(PAGE);
  useEffect(() => { setLimit(PAGE); }, [query]);
  const findTop = () => {
    setTop(firstInView(list.current));
    const l = list.current;
    if (l && l.scrollTop + l.clientHeight > l.scrollHeight - 600) setLimit(n => (n < items.length ? n + PAGE : n));
  };
  useLayoutEffect(findTop, [items.length, query, limit]);
  /** In keyboard mode, the Alt+number of each of the first nine items in view. */
  const numChip = (i: number) => (keysOn && i >= top && i < top + 9 ? <span className="kb kn">{grid ? i - top + 1 : `Alt+${i - top + 1}`}</span> : null);
  useEffect(() => { input.current?.focus(); }, []);
  useEffect(() => { setSel(0); }, [query]);
  useEffect(() => { if (sel >= items.length && items.length) setSel(items.length - 1); }, [items.length]);
  useEffect(() => { list.current?.querySelector<HTMLElement>(`[data-n="${sel}"]`)?.scrollIntoView({ block: 'nearest' }); onSelect?.(items[sel]); }, [sel, items[sel]?.key]);
  const cur = items[sel];
  const acts = cur?.acts ?? [];
  const cols = grid ?? 1;
  const key = (e: React.KeyboardEvent | KeyboardEvent) => {
    if (menu || composing(e)) return;
    const c = comboOf(e);
    const n = items.length;
    // Alt+1…9 runs one of the first nine items in view; Ctrl+P opens the filter, if there is one.
    const d = altDigit(e);
    if (d) { e.preventDefault(); const i = top + d - 1; if (i < n) { setSel(i); items[i].acts[0]?.run(); } return; }
    if (c === 'Ctrl+P' && filter) { e.preventDefault(); const dd = input.current?.parentElement?.querySelector<HTMLSelectElement>('select'); dd?.focus(); try { dd?.showPicker(); } catch { /* opened by a key, not a click: the arrows still change it */ } return; }
    if (c === 'Ctrl+K') { e.preventDefault(); if (acts.length) { setAt(undefined); setMenu(true); } return; }
    // never below the first item: pressed before results come, the selection would go to -1 and
    // the results would show with none picked and Enter doing nothing
    if (e.key === 'ArrowDown') { e.preventDefault(); setSel(s => Math.max(0, Math.min(n - 1, s + cols))); return; }
    if (e.key === 'ArrowUp') { e.preventDefault(); setSel(s => Math.max(0, s - cols)); return; }
    if (grid && e.key === 'ArrowRight' && input.current?.selectionStart === query.length) { e.preventDefault(); setSel(s => Math.max(0, Math.min(n - 1, s + 1))); return; }
    if (grid && e.key === 'ArrowLeft' && input.current?.selectionStart === query.length && sel > 0) { e.preventDefault(); setSel(s => Math.max(0, s - 1)); return; }
    if (e.key === 'Escape' || (e.key === 'Backspace' && !query)) { e.preventDefault(); if (query) onQuery(''); else onBack(); return; }
    const hit = acts.find(a => matches(a, c));
    if (hit) { e.preventDefault(); hit.run(); }
  };
  // A click on the list or the preview takes the focus off the search box; keys pressed after it
  // still reach the view, and typing goes back into the box.
  const keyRef = useRef(key);
  keyRef.current = key;
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t?.closest?.('input,textarea,select,button,[contenteditable],.menu')) return;
      const printable = e.key.length === 1 && !e.ctrlKey && !e.altKey && !e.metaKey;
      input.current?.focus();
      if (!printable) keyRef.current(e);
    };
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  }, []);
  const ctx = (i: number) => (e: React.MouseEvent) => { e.preventDefault(); setSel(i); setAt({ x: e.clientX, y: e.clientY }); setMenu(true); };
  let last = '';
  return (
    <div className="lch split-view slab rimmed">
      <div className="sbar">
        <button className="bk" onClick={onBack} aria-label={T.back}><Ic n="back" sw={2} /></button>
        <span className="chip">{chip}</span>
        <input ref={input} value={query} placeholder={placeholder} spellCheck={false} onChange={e => onQuery(e.target.value)} onKeyDown={key} />
        {filter}
      </div>
      <div className={'sbody' + (detail && items.length ? ' has-detail' : '')}>
        {/* an empty grid would squeeze its message into the first cell */}
        <div className={'list' + (grid && items.length ? ' grid' : '')} ref={list} onScroll={findTop} style={grid && items.length ? { gridTemplateColumns: `repeat(${grid}, 1fr)` } : undefined}>
          <LiquidSelect host={list} dep={`${sel}|${query}|${items.length}|${items[sel]?.key}`} find={() => list.current?.querySelector<HTMLElement>(`[data-n="${sel}"]`) ?? null} still={getLook().anim !== 'full'} />
          {items.slice(0, Math.max(limit, sel + PAGE / 3)).map((it, i) => {
            const head = !grid && it.section && it.section !== last ? <div className="sec" key={'h' + it.section + i}>{it.section}</div> : grid && it.section && it.section !== last ? <div className="sec gsec" key={'h' + it.section + i}>{it.section}</div> : null;
            last = it.section ?? last;
            return [head, grid ? (
              <div key={it.key} data-n={i} className={'cell' + (i === sel ? ' s' : '')} title={it.title} onMouseMove={() => sel !== i && setSel(i)} onClick={() => { setSel(i); it.acts[0]?.run(); }} onContextMenu={ctx(i)}>{it.icon}{numChip(i)}</div>
            ) : (
              <div key={it.key} data-n={i} className={'row' + (i === sel ? ' s' : '')} onMouseMove={() => sel !== i && setSel(i)} onClick={() => { setSel(i); if (!detail) it.acts[0]?.run(); }} onDoubleClick={() => it.acts[0]?.run()} onContextMenu={ctx(i)}>
                {it.icon}<b title={it.title.length <= 300 ? it.title : undefined}>{it.title}</b>{it.sub && <i>{it.sub}</i>}{it.accessory && <em>{it.accessory}</em>}{numChip(i)}
              </div>
            )];
          })}
          {!items.length && <div className="empty">{empty ?? T.none}</div>}
        </div>
        {detail && cur && <div className="detail">{detail(cur)}</div>}
      </div>
      <div className="foot">
        {footerLeft ?? <span className="gtitle">{grid && cur ? cur.title : ''}</span>}
        <span className="sp" />
        {acts[0] && <button className="pa" onClick={() => acts[0].run()}>{acts[0].title} <Keys keys={acts[0].keys ?? ['↵']} /></button>}
        {acts.length > 1 && <><span className="bar" /><button aria-expanded={menu} className={'pa ab' + (menu ? ' on' : '')} onClick={() => { setAt(undefined); setMenu(m => !m); }}>{T.actions} <Keys keys={['Ctrl', 'K']} /></button></>}
      </div>
      {menu && cur && <Menu title={cur.title} acts={acts} side="right" at={at} search={T.search} onClose={() => { setMenu(false); setAt(undefined); input.current?.focus(); }} />}
    </div>
  );
}

/** Small native-looking dropdown for view filters (Raycast's top-right selector). */
export function Dropdown({ value, options, onChange }: { value: string; options: { v: string; label: string }[]; onChange: (v: string) => void }) {
  return (
    <select className="dd" value={value} onChange={e => onChange(e.target.value)} onKeyDown={e => e.stopPropagation()}>
      {options.map(o => <option key={o.v} value={o.v}>{o.label}</option>)}
    </select>
  );
}
