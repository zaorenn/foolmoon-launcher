// What the app in front can do, found by typing: its buttons, tabs, links and menus (src-tauri/src/controls.rs). Enter presses the one picked.
import { useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import { pick, type Control } from '../controls';
import * as i18n from '../../i18n/launcher/views/controls';

const T = i18n.T[lang()];
const ICON: Record<string, string> = { button: 'square', check: 'check', combo: 'chevd', link: 'link', menu: 'list', radio: 'dot', tab: 'win' };

export function ControlsView({ onBack }: { onBack: () => void }) {
  const [got, setGot] = useState<{ app: string; items: Control[] } | null>(null);
  const [err, setErr] = useState('');
  const [q, setQ] = useState('');
  const [sel, setSel] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => { invoke<{ app: string; items: Control[] }>('controls_list').then(setGot, e => setErr(String(e))); }, []);
  const rows = useMemo(() => pick(got?.items ?? [], q), [got, q]);
  useEffect(() => { list.current?.querySelector('.s')?.scrollIntoView({ block: 'nearest' }); }, [sel, rows]);
  const press = (c?: Control) => { if (c) invoke('controls_press', { id: c.id }).catch(() => {}); };
  const key = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    const by = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (by) { e.preventDefault(); setSel(s => (s + by + rows.length) % Math.max(1, rows.length)); }
    else if (e.key === 'Enter') { e.preventDefault(); press(rows[sel]); }
    else if (e.key === 'Escape') { e.preventDefault(); if (q) { setQ(''); setSel(0); } else onBack(); }
  };
  return (
    <div className="lch slab rimmed controls" onKeyDown={key}>
      <div className="sbar">
        <button type="button" className="bk" onClick={onBack} aria-label={T.back} title={T.back}><Ic n="back" sw={2} /></button>
        <span className="chip"><Ic n="win" sw={1.8} />{T.title(got?.app ?? '')}</span>
        <input autoFocus value={q} placeholder={T.ph} spellCheck={false} onChange={e => { setQ(e.target.value); setSel(0); }} role="combobox" aria-controls="ctls" aria-expanded={rows.length > 0} aria-activedescendant={rows.length ? 'ct' + sel : undefined} />
      </div>
      <div className="list tlbody" id="ctls" role="listbox" aria-label={T.title(got?.app ?? '')} ref={list}>
        {rows.map((c, i) => (
          <div key={c.id + i} id={'ct' + i} role="option" aria-selected={i === sel} className={'tlrow' + (i === sel ? ' s' : '')} onMouseMove={() => { if (sel !== i) setSel(i); }} onClick={() => press(c)}>
            <span className="tlic"><Ic n={ICON[c.kind] ?? 'square'} sw={1.8} size={14} /></span>
            <span className="tlt">{c.name}</span>
            <span className="tls">{c.path || T.kind[c.kind]}</span>
            <span className="tlc">{c.keys}</span>
          </div>
        ))}
        {!rows.length && <p className="hnone">{err || (!got ? T.reading : got.items.length ? T.none : T.empty)}</p>}
      </div>
    </div>
  );
}
