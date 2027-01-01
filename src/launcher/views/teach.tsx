// Göster, öğrensin: the jobs FoolMoon watched once and does again (src-tauri/src/teach.rs).
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, lang, on } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import { lessons, type Lesson } from '../../ui/lessons';
import * as i18n from '../../i18n/launcher/views/teach';

const T = i18n.T[lang()];

export function TeachView({ onBack }: { onBack: () => void }) {
  const [list, setList] = useState<Lesson[] | null>(null);
  const [open, setOpen] = useState('');
  const [sure, setSure] = useState('');
  const [say, setSay] = useState('');
  const load = () => lessons().then(l => { setList(l); setOpen(o => o || l[0]?.id || ''); });
  useEffect(() => { load(); const un = on('teach', load); return () => { un.then(f => f()); }; }, []);
  useEffect(() => { if (!sure) return; const t = setTimeout(() => setSure(''), 2500); return () => clearTimeout(t); }, [sure]);
  const fail = (e: unknown) => setSay(String(e));
  const go = (cmd: string, args = {}) => { api.hideLauncher(); invoke(cmd, args).catch(fail); };
  const change = (id: string, p: { name?: string; without?: number }) => invoke('teach_change', { id, name: p.name ?? null, without: p.without ?? null }).then(load, fail);
  return (
    <div className="lch slab rimmed teach" onKeyDown={e => { if (e.key === 'Escape') { e.preventDefault(); onBack(); } }}>
      <div className="sbar">
        <button type="button" className="bk" onClick={onBack} aria-label={T.back} title={T.back}><Ic n="back" sw={2} /></button>
        <span className="chip"><Ic n="bulb" sw={1.8} />{T.title}</span>
        <span className="sp" />
        <button type="button" className="mtgo" autoFocus onClick={() => go('teach_watch')}><i />{T.show}</button>
      </div>
      <div className="list tlbody">
        {list?.map(l => (
          <section key={l.id} className={'lesson' + (open === l.id ? ' on' : '')}>
            <div className="lsh">
              <button type="button" className="lsn" aria-expanded={open === l.id} onClick={() => setOpen(open === l.id ? '' : l.id)}><Ic n="bulb" sw={1.8} size={15} /><b>{l.name}</b><span>{T.steps(l.steps.length)}</span></button>
              <button type="button" className="mtgo" onClick={() => go('teach_run', { id: l.id })}><Ic n="play" sw={2} size={12} />{T.run}</button>
            </div>
            {open === l.id && <div className="lsb">
              <label>{T.name}<input defaultValue={l.name} maxLength={60} spellCheck={false} onBlur={e => { const v = e.target.value.trim(); if (v && v !== l.name) change(l.id, { name: v }); }} onKeyDown={e => { if (e.key === 'Enter') e.currentTarget.blur(); }} /></label>
              <ol>{l.steps.map((s, i) => <li key={i + s}><span>{s}</span>{l.steps.length > 1 && <button type="button" className="stx" aria-label={T.without(i + 1)} title={T.without(i + 1)} onClick={() => change(l.id, { without: i })}><Ic n="x" sw={2} size={11} /></button>}</li>)}</ol>
              <div className="lsf"><span>{T.say(l.name)}</span><button type="button" className={'tlday' + (sure === l.id ? ' on' : '')} onClick={() => { if (sure === l.id) invoke('teach_delete', { id: l.id }).then(load, fail); else setSure(l.id); }}>{sure === l.id ? T.sure : T.del}</button></div>
            </div>}
          </section>
        ))}
        {list && !list.length && <p className="hnone">{T.none}</p>}
      </div>
      <div className="foot tdfoot"><span>{say || T.note}</span></div>
    </div>
  );
}
