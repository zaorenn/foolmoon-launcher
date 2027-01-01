// İndirilenleri düzenle: what lies loose in Downloads goes into a folder of its kind (src-tauri/src/tidy.rs). Shown first, done with one press, undone with another.
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { lang } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import * as i18n from '../../i18n/launcher/views/tidy';

const L = lang();
const T = i18n.T[L];
type Group = { id: string; name: string; files: string[]; size: number };
const ICON: Record<string, string> = { pictures: 'image', documents: 'doc', videos: 'play', music: 'note', archives: 'box', programs: 'app' };
const size = (b: number) => { const i = Math.min(3, Math.floor(Math.log(Math.max(1, b)) / Math.log(1024))); return `${new Intl.NumberFormat(L === 'tr' ? 'tr-TR' : 'en-US', { maximumFractionDigits: i > 1 ? 1 : 0 }).format(b / 1024 ** i)} ${['B', 'KB', 'MB', 'GB'][i]}`; };

export function TidyView({ onBack }: { onBack: () => void }) {
  const [groups, setGroups] = useState<Group[] | null>(null);
  const [off, setOff] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [did, setDid] = useState<{ said: string; task?: number } | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const look = () => invoke<Group[] | null>('tidy_look').then(g => setGroups(g ?? []), () => setGroups([]));
  useEffect(() => { look(); box.current?.focus(); }, []);
  const on = (groups ?? []).filter(g => !off.includes(g.id)), n = on.reduce((a, g) => a + g.files.length, 0);
  const run = (job: () => Promise<{ said: string; task?: number }>) => { if (busy) return; setBusy(true); job().catch(e => ({ said: String(e) })).then(d => { setDid(d); return look(); }).finally(() => setBusy(false)); };
  const go = () => { if (n) run(async () => { const [moved, left, task] = await invoke<[number, number, number]>('tidy_do', { only: on.map(g => g.id) }); return { said: T.done(moved, left), task: moved ? task : undefined }; }); };
  const undo = () => run(async () => ({ said: await invoke<string>('tidy_back', { task: did!.task }) }));
  return (
    <div className="lch slab rimmed tidy" ref={box} tabIndex={-1} onKeyDown={e => { if (e.key === 'Escape') { e.preventDefault(); onBack(); } else if (e.key === 'Enter' && e.target === e.currentTarget) { e.preventDefault(); go(); } }}>
      <div className="sbar">
        <button type="button" className="bk" onClick={onBack} aria-label={T.back} title={T.back}><Ic n="back" sw={2} /></button>
        <span className="chip"><Ic n="down" sw={1.8} />{T.title}</span>
      </div>
      <div className="list tlbody">
        {groups?.map(g => (
          <button type="button" key={g.id} className="tdrow" role="checkbox" aria-checked={!off.includes(g.id)} aria-label={`${g.name}, ${T.files(g.files.length)}`} disabled={busy} onClick={() => setOff(o => (o.includes(g.id) ? o.filter(x => x !== g.id) : [...o, g.id]))}>
            <i><Ic n="check" sw={2.6} size={11} /></i><Ic n={ICON[g.id] ?? 'folder'} sw={1.8} size={17} />
            <b>{g.name}</b><span>{T.files(g.files.length)} · {size(g.size)}</span>
            <em>{g.files.slice(0, 3).join(', ')}{g.files.length > 3 && ` ${T.more(g.files.length - 3)}`}</em>
          </button>
        ))}
        {!groups?.length && !did && <p className="hnone">{groups ? T.none : T.looking}</p>}
        {did && <p className="tddid" role="status">{did.said}{did.task !== undefined && <button type="button" className="mtgo" disabled={busy} onClick={undo}>{T.undo}</button>}</p>}
      </div>
      {!!groups?.length && <div className="foot tdfoot"><span>{T.note}</span><span className="sp" /><button type="button" className="mtgo" disabled={busy || !n} onClick={go}>{busy ? T.working : T.go(n)}</button></div>}
    </div>
  );
}
