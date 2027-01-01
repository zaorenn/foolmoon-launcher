import { useEffect, useRef, useState } from 'react';
import { api, files, store, lang, type FileHit, type FileStatus, type InsideHit } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import { isFilm } from '../../ui/film';
import { Split, type Item } from './split';
import type { Act } from '../menu';
import { Preview, facts, fmtSize, usePreview } from '../preview';
import { T as PVT } from '../../i18n/launcher/preview';
import * as i18n from '../../i18n/launcher/views/files';

const L = lang();
const T = i18n.T[L];
const PV = PVT[L];
/** Icons kept while one searches on; enough for several lists of results. */
const ICONS = 240;

const fmtDate = (s: number) => new Date(s * 1000).toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US', { day: 'numeric', month: 'short', year: 'numeric', hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' });
const parent = (p: string) => p.slice(0, p.lastIndexOf('\\')).replace(/^C:\\Users\\[^\\]+/i, '~');

export function FilesView({ onBack, hide, onSticky, onInside, initial = '' }: { onBack: () => void; hide: () => void; initial?: string; onSticky: (path: string) => void; onInside: (path: string) => void }) {
  const [q, setQ] = useState(initial);
  const [hits, setHits] = useState<FileHit[]>([]);
  // files that say the words, beside those named so (MoonFind; empty without it)
  const [inside, setInside] = useState<InsideHit[]>([]);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [picked, setPicked] = useState<string>();
  const pv = usePreview(picked);
  const [status, setStatus] = useState<FileStatus>({ ready: false, count: 0, everything: false });
  const [installing, setInstalling] = useState(false);
  const [armed, setArmed] = useState('');
  const [note, setNote] = useState('');
  const seq = useRef(0);

  // asked again only while something is still on its way: the index, or Everything loading its own
  const settled = status.ready && (status.everything || status.installed === false) && !installing;
  useEffect(() => {
    let live = true, id = 0;
    const t = () => files.status().then(s => { if (live) { setStatus(s); id = window.setTimeout(t, 1000); } }, () => {});
    if (!settled) t();
    return () => { live = false; clearTimeout(id); };
  }, [settled]);
  useEffect(() => {
    const n = ++seq.current;
    const t = setTimeout(() => files.search(q).then(h => { if (n === seq.current) setHits(h); }), 60);
    return () => clearTimeout(t);
  }, [q, status.ready, status.everything]);
  useEffect(() => {
    let live = true;
    if (q.trim().length < 3) { setInside([]); return; }
    const t = setTimeout(() => files.inside(q).then(h => { if (live) setInside(h); }, () => {}), 140);
    return () => { live = false; clearTimeout(t); };
  }, [q]);
  const named = new Set(hits.map(h => h.path));
  const said = inside.filter(h => !named.has(h.path));
  useEffect(() => {
    const want = [...hits.map(h => h.path), ...said.map(h => h.path)].filter(p => !icons[p]).slice(0, 40);
    if (want.length) files.icons(want).then(m => setIcons(o => Object.fromEntries(Object.entries({ ...o, ...m }).slice(-ICONS))));
  }, [hits, inside]);

  const actsFor = (h: FileHit): Act[] => [
    { id: 'open', title: T.open, icon: 'ext', keys: ['↵'], run: () => { api.open(h.path); hide(); } },
    { id: 'peek', title: 'Peek', icon: 'search', keys: ['Ctrl', 'P'], run: () => { files.peek(h.path).catch(e => say(String(e) === 'missing' ? PV.noPeek : String(e))); } },
    { id: 'reveal', title: T.reveal, icon: 'doc', keys: ['Ctrl', '↵'], run: () => { files.reveal(h.path); hide(); } },
    { id: 'copyFile', title: T.copyFile, icon: 'copy', keys: ['Ctrl', 'Shift', 'C'], sep: true, run: () => { files.copy([h.path]); hide(); } },
    { id: 'copyPath', title: T.copyPath, icon: 'copy', keys: ['Ctrl', 'Alt', 'C'], run: () => { store.copy(h.path); hide(); } },
    { id: 'copyName', title: T.copyName, icon: 'copy', keys: ['Alt', 'Shift', 'C'], run: () => { store.copy(h.name); hide(); } },
    ...(h.dir ? [] : [{ id: 'sticky', title: T.sticky, icon: 'pin', run: () => onSticky(h.path) }]),
    ...(!h.dir && isFilm(h.name) ? [{ id: 'inside', title: T.inVideo, icon: 'play', run: () => onInside(h.path) }] : []),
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

  const icon = (h: { path: string; dir?: boolean }) => icons[h.path] ? <img className="ai" src={icons[h.path]} alt="" /> : <span className="ic glyph"><Ic n={h.dir ? 'folder' : 'doc'} sw={1.7} /></span>;
  const items: Item[] = [
    ...hits.map(h => ({ key: h.path, section: said.length ? T.byName : undefined, icon: icon(h), title: h.name, acts: actsFor(h) })),
    ...said.map(h => ({ key: h.path, section: T.inside, icon: icon(h), title: h.name, sub: (h.match + h.after.split(/\s+/).slice(0, 4).join(' ')).trim(), acts: actsFor({ ...h, dir: false }) })),
  ];

  const detail = (it: Item) => {
    const s = said.find(x => x.path === it.key);
    const h = hits.find(x => x.path === it.key) ?? (s && { ...s, dir: false });
    if (!h) return null;
    const p = h.path === picked ? pv : undefined;
    return (
      <>
        <div className="pv"><Preview path={h.path} name={h.name} p={p} icon={icons[h.path]} /></div>
        {/* the whole name: the list cuts a long one short */}
        <div className="pvname">{h.name}</div>
        {s && <p className="said">{s.before}<mark>{s.match}</mark>{s.after}</p>}
        <dl className="meta two">
          <div><dt>{T.kind}</dt><dd>{h.dir ? T.folder : (h.name.split('.').pop() ?? '').toUpperCase() || T.file}</dd></div>
          {!h.dir && <div><dt>{T.size}</dt><dd>{fmtSize(h.size)}</dd></div>}
          {facts(p).map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}
          <div><dt>{T.modified}</dt><dd>{fmtDate(h.mtime)}</dd></div>
          <div className="wide"><dt>{T.where}</dt><dd title={h.path}>{parent(h.path)}</dd></div>
        </dl>
      </>
    );
  };

  return (
    <Split chip={T.chip} placeholder={T.ph} query={q} onQuery={setQ} items={items} detail={detail} onBack={onBack} onSelect={it => setPicked(it?.key)}
      empty={q.trim() ? (status.ready ? T.none : T.notYet)(q.trim().slice(0, 40)) : T.hint}
      footerLeft={note ? <span className="toast">{note}</span>
        : installing ? <span className="gtitle">{T.installing}</span>
        : status.everything ? <span className="gtitle">{T.whole}</span>
        : status.installed ? <span className="gtitle">{T.loading}</span>
        : <><span className="gtitle">{status.ready ? T.ready(status.count) : T.indexing(status.count)}</span><button className="gtitle act" onClick={install} title={T.getAllTip}><Ic n="search" sw={2} size={12} />{T.getAll}</button></>} />
  );
}
