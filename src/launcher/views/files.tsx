import { useEffect, useRef, useState } from 'react';
import { api, dec, files, store, lang, type FileHit, type FileStatus } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import { Split, type Item } from './split';
import type { Act } from '../menu';
import * as i18n from '../../i18n/launcher/views/files';

const L = lang();
const T = i18n.T[L];

const fmtSize = (b: number) => (b < 1024 ? `${b} B` : b < 1048576 ? `${dec(b / 1024, 1)} KB` : b < 1073741824 ? `${dec(b / 1048576, 1)} MB` : `${dec(b / 1073741824, 2)} GB`);
const fmtDate = (s: number) => new Date(s * 1000).toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US', { day: 'numeric', month: 'short', year: 'numeric', hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' });
const parent = (p: string) => p.slice(0, p.lastIndexOf('\\')).replace(/^C:\\Users\\[^\\]+/i, '~');

export function FilesView({ onBack, hide, initial = '' }: { onBack: () => void; hide: () => void; initial?: string }) {
  const [q, setQ] = useState(initial);
  const [hits, setHits] = useState<FileHit[]>([]);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [pv, setPv] = useState<Record<string, [string | null, string | null]>>({});
  const [status, setStatus] = useState<FileStatus>({ ready: false, count: 0, everything: false });
  const [installing, setInstalling] = useState(false);
  const [armed, setArmed] = useState('');
  const [note, setNote] = useState('');
  const seq = useRef(0);

  useEffect(() => {
    const t = () => files.status().then(setStatus);
    t();
    const id = setInterval(t, 1000);
    return () => clearInterval(id);
  }, []);
  useEffect(() => {
    const n = ++seq.current;
    const t = setTimeout(() => files.search(q).then(h => { if (n === seq.current) setHits(h); }), 60);
    return () => clearTimeout(t);
  }, [q, status.ready, status.everything]);
  useEffect(() => {
    const want = hits.map(h => h.path).filter(p => !icons[p]).slice(0, 40);
    if (want.length) files.icons(want).then(m => setIcons(o => ({ ...o, ...m })));
  }, [hits]);

  const actsFor = (h: FileHit): Act[] => [
    { id: 'open', title: T.open, icon: 'ext', keys: ['↵'], run: () => { api.open(h.path); hide(); } },
    { id: 'peek', title: 'Peek', icon: 'search', keys: ['Ctrl', 'P'], run: () => { files.peek(h.path).catch(e => say(String(e))); } },
    { id: 'reveal', title: T.reveal, icon: 'doc', keys: ['Ctrl', '↵'], run: () => { files.reveal(h.path); hide(); } },
    { id: 'copyFile', title: T.copyFile, icon: 'copy', keys: ['Ctrl', 'Shift', 'C'], sep: true, run: () => { files.copy([h.path]); hide(); } },
    { id: 'copyPath', title: T.copyPath, icon: 'copy', keys: ['Ctrl', 'Alt', 'C'], run: () => { store.copy(h.path); hide(); } },
    { id: 'copyName', title: T.copyName, icon: 'copy', keys: ['Alt', 'Shift', 'C'], run: () => { store.copy(h.name); hide(); } },
    { id: 'trash', title: armed === h.path ? T.again : T.trash, icon: 'trash', keys: ['Ctrl', 'X'], sep: true, run: () => {
      if (armed === h.path) {
        // the row stays when the file did not go: in use, no rights, or a delete for good said no to
        files.trash(h.path).then(() => setHits(x => x.filter(y => y.path !== h.path)), e => {
          if (String(e) === 'cancelled') return;
          setNote(T.notMoved(h.name));
          setTimeout(() => setNote(''), 3500);
        });
        setArmed('');
      }
      else { setArmed(h.path); setTimeout(() => setArmed(a => (a === h.path ? '' : a)), 2500); }
    } },
    // Everything keeps its own index up to date; FoolMoon's is rebuilt by hand
    status.everything ? { id: 'whole', title: T.whole, icon: 'search', sep: true, run: () => {} } : { id: 'reindex', title: T.reindex, icon: 'refresh', sep: true, run: () => files.reindex() },
  ];
  const say = (t: string) => { setNote(t); setTimeout(() => setNote(n => (n === t ? '' : n)), 4000); };
  const install = () => {
    setInstalling(true);
    files.everything().then(() => { say(T.installed); files.status().then(setStatus); }, e => say(String(e))).finally(() => setInstalling(false));
  };

  const items: Item[] = hits.map(h => ({
    key: h.path,
    icon: icons[h.path] ? <img className="ai" src={icons[h.path]} alt="" /> : <span className="ic glyph"><Ic n={h.dir ? 'folder' : 'doc'} sw={1.7} /></span>,
    title: h.name,
    acts: actsFor(h),
  }));

  const onSelect = (it?: Item) => { if (it && !pv[it.key]) files.preview(it.key).then(r => setPv(m => ({ ...m, [it.key]: r }))); };
  const detail = (it: Item) => {
    const h = hits.find(x => x.path === it.key);
    if (!h) return null;
    const [text, img] = pv[h.path] ?? [null, null];
    return (
      <>
        <div className="pv">{text !== null ? <pre>{text}</pre> : img ? <img src={img} alt="" /> : icons[h.path] ? <img className="big" src={icons[h.path]} alt="" /> : null}</div>
        {/* the whole name: the list cuts a long one short */}
        <div className="pvname">{h.name}</div>
        <dl className="meta">
          <div><dt>{T.kind}</dt><dd>{h.dir ? T.folder : (h.name.split('.').pop() ?? '').toUpperCase() || T.file}</dd></div>
          {!h.dir && <div><dt>{T.size}</dt><dd>{fmtSize(h.size)}</dd></div>}
          <div><dt>{T.modified}</dt><dd>{fmtDate(h.mtime)}</dd></div>
          <div><dt>{T.where}</dt><dd title={h.path}>{parent(h.path)}</dd></div>
        </dl>
      </>
    );
  };

  return (
    <Split chip={T.chip} placeholder={T.ph} query={q} onQuery={setQ} items={items} detail={detail} onBack={onBack} onSelect={onSelect}
      empty={q.trim() ? (status.ready ? T.none : T.notYet)(q.trim().slice(0, 40)) : T.hint}
      footerLeft={note ? <span className="toast">{note}</span>
        : installing ? <span className="gtitle">{T.installing}</span>
        : status.everything ? <span className="gtitle">{T.whole}</span>
        : status.installed ? <span className="gtitle">{T.loading}</span>
        : <><span className="gtitle">{status.ready ? T.ready(status.count) : T.indexing(status.count)}</span><button className="gtitle act" onClick={install} title={T.getAllTip}><Ic n="search" sw={2} size={12} />{T.getAll}</button></>} />
  );
}
