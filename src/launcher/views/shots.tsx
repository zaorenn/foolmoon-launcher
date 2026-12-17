import { useEffect, useMemo, useRef, useState } from 'react';
import { api, lang, on, shots, snap, type ShotFile } from '../../ui/bridge';
import { Ic } from '../../ui/icons';
import { loose } from '../../ui/text';
import { daysAgo } from '../../ui/time';
import { Split, Dropdown, type Item } from './split';
import type { Act } from '../menu';
import * as i18n from '../../i18n/launcher/views/shots';

const L = lang();
const T = i18n.T[L];

const locale = L === 'tr' ? 'tr-TR' : 'en-US';
const clock = (t: number) => new Date(t).toLocaleTimeString(locale, { hour: L === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' });
const day = (t: number) => {
  const ago = daysAgo(t, Date.now());
  return ago <= 0 ? T.today : ago === 1 ? T.yesterday : new Date(t).toLocaleDateString(locale, { day: 'numeric', month: 'long', year: ago > 300 ? 'numeric' : undefined });
};
const kb = (n: number) => (n < 1_000_000 ? `${Math.max(1, Math.round(n / 1000))} KB` : `${(n / 1e6).toLocaleString(locale, { maximumFractionDigits: 1 })} MB`);

/** The words around what was searched for, on one line. */
export function around(text: string, q: string): string {
  const flat = text.replace(/\s+/g, ' ').trim();
  if (!q) return '';
  const at = loose(flat).indexOf(q);
  if (at < 0) return '';
  const from = Math.max(0, at - 18);
  return (from ? '…' : '') + flat.slice(from, at + q.length + 60);
}

/** Small pictures already fetched; the oldest go first. */
const thumbs = new Map<string, string>();
function Thumb({ s }: { s: ShotFile }) {
  const key = s.path + s.time;
  const [url, setUrl] = useState(thumbs.get(key));
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (url || !box.current) return;
    // only for what is in view: a folder may hold thousands
    const eye = new IntersectionObserver(e => {
      if (!e.some(x => x.isIntersecting)) return;
      eye.disconnect();
      shots.thumb(s.path).then(u => {
        if (!u) return;
        thumbs.set(key, u);
        if (thumbs.size > 240) thumbs.delete(thumbs.keys().next().value!);
        setUrl(u);
      }, () => {});
    }, { rootMargin: '120px' });
    eye.observe(box.current);
    return () => eye.disconnect();
  }, [key]);
  return <span className="shth" ref={box}>{url ? <img src={url} alt="" draggable={false} /> : <Ic n="image" sw={1.8} />}</span>;
}

/** The picture itself, made just as large as it is shown: a decoded 4K screen is 33 MB. */
function Big({ s }: { s: ShotFile }) {
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [gone, setGone] = useState(false);
  useEffect(() => {
    let live = true;
    setGone(false);
    // walking down the list does not load every picture on the way
    const id = window.setTimeout(async () => {
      try {
        const bytes = await shots.image(s.path);
        const b = box.current, c = canvas.current;
        if (!live || !b || !c) return;
        const k = Math.min(1, b.clientWidth * devicePixelRatio / s.w, b.clientHeight * devicePixelRatio / s.h) || 1;
        const pic = await createImageBitmap(new Blob([bytes]), { resizeWidth: Math.max(1, Math.round(s.w * k)), resizeHeight: Math.max(1, Math.round(s.h * k)), resizeQuality: 'high' });
        if (live) {
          c.width = pic.width;
          c.height = pic.height;
          c.style.width = pic.width / devicePixelRatio + 'px';
          c.getContext('2d')!.drawImage(pic, 0, 0);
        }
        pic.close();
      } catch {
        if (live) setGone(true);
      }
    }, 70);
    return () => { live = false; clearTimeout(id); };
  }, [s.path, s.time]);
  return <div className="shbig" ref={box} onDoubleClick={() => { shots.mark(s.path).catch(() => {}); }}>{gone ? <p>{T.unreadable}</p> : <canvas ref={canvas} width={1} height={1} role="img" aria-label={s.name} />}</div>;
}

export function ShotsView({ onBack, hide }: { onBack: () => void; hide: () => void }) {
  const [items, setItems] = useState<ShotFile[] | null>(null);
  const [q, setQ] = useState('');
  const [from, setFrom] = useState('');
  const [grid, setGrid] = useState(localStorage.getItem('fm.shots') === 'grid');
  const [note, setNote] = useState('');
  useEffect(() => {
    const load = () => { shots.list().then(setItems, () => setItems(i => i ?? [])); };
    load();
    // the words on the pictures nobody has read yet are read while the list is open
    shots.watch(true).catch(() => {});
    const u = on('shots-changed', load);
    return () => { shots.watch(false).catch(() => {}); u.then(f => f()); };
  }, []);
  // from the card that came up after a picture was taken: that one first
  const [first, setFirst] = useState('');
  useEffect(() => {
    const ask = () => { shots.wish().then(w => { if (w) { setFirst(w); setQ(''); setFrom(''); } }, () => {}); };
    ask();
    const u = on('shots-wish', ask);
    return () => { u.then(f => f()); };
  }, []);
  useEffect(() => { if (!note || note === T.reading) return; const id = window.setTimeout(() => setNote(''), 3500); return () => clearTimeout(id); }, [note]);
  const failed = (e: unknown) => setNote(String(e));

  const all = items ?? [];
  const apps = useMemo(() => [...new Set(all.map(s => s.app).filter(Boolean))].sort((a, b) => a.localeCompare(b)), [items]);
  const hay = useMemo(() => new Map(all.map(s => [s.path, loose(`${s.name} ${s.app} ${day(s.time)} ${s.text}`)])), [items]);
  const words = loose(q.trim()).split(/\s+/).filter(Boolean);
  const shown = useMemo(() => all
    .filter(s => !from || s.app === from)
    .filter(s => words.every(w => hay.get(s.path)!.includes(w)))
    .sort((a, b) => Number(b.path === first) - Number(a.path === first)), [items, q, from, first]);

  const actsFor = (s: ShotFile): Act[] => [
    { id: 'paste', title: T.paste, icon: 'enter', keys: ['↵'], run: () => { shots.paste(s.path).catch(failed); } },
    { id: 'copy', title: T.copy, icon: 'copy', keys: ['Ctrl', '↵'], run: () => { shots.copy(s.path).then(hide, failed); } },
    { id: 'edit', title: T.edit, icon: 'pen', keys: ['Ctrl', 'E'], run: () => { shots.mark(s.path).then(hide, failed); } },
    { id: 'words', title: T.words, icon: 'type', keys: ['Ctrl', 'T'], run: () => { setNote(T.reading); shots.words(s.path).then(n => setNote(n ? T.read(n) : T.noWords), failed); } },
    { id: 'pin', title: T.pin, icon: 'pin', keys: ['Ctrl', 'Shift', 'P'], run: () => { shots.pin(s.path).then(hide, failed); } },
    { id: 'open', title: T.open, icon: 'ext', keys: ['Ctrl', 'O'], sep: true, run: () => { api.open(s.path); hide(); } },
    { id: 'reveal', title: T.reveal, icon: 'folder', keys: ['Ctrl', 'Shift', 'O'], run: () => { api.reveal(s.path); hide(); } },
    { id: 'look', title: grid ? T.asList : T.asGrid, icon: grid ? 'list' : 'app', keys: ['Ctrl', 'G'], sep: true, run: () => { localStorage.setItem('fm.shots', grid ? '' : 'grid'); setGrid(!grid); } },
    { id: 'new', title: T.take, icon: 'crop', keys: ['Ctrl', 'N'], run: () => { snap.start('snap'); } },
    { id: 'del', title: T.del, icon: 'trash', keys: ['Ctrl', 'X'], sep: true, run: () => { shots.remove(s.path).then(() => setNote(T.deleted), failed); } },
  ];

  const its: Item[] = shown.map(s => ({
    key: s.path,
    section: s.path === first ? T.latest : day(s.time),
    icon: <Thumb s={s} />,
    title: s.app || s.name,
    accessory: clock(s.time),
    acts: actsFor(s),
  }));

  const detail = (it: Item) => {
    const s = all.find(x => x.path === it.key);
    if (!s) return null;
    const found = words.length ? around(s.text, words[0]) : '';
    return (
      <>
        <Big s={s} />
        {found && <p className="shfound"><Ic n="type" sw={1.8} size={13} />{found}</p>}
        <dl className="meta two">
          <div><dt>{T.size}</dt><dd>{s.w} × {s.h}</dd></div>
          <div><dt>{T.weight}</dt><dd>{kb(s.size)}</dd></div>
          <div className="wide"><dt>{T.name}</dt><dd title={s.path}>{s.name}</dd></div>
        </dl>
      </>
    );
  };

  return (
    <Split key={grid ? 'g' : 'l'} chip={T.chip} placeholder={T.ph} query={q} onQuery={setQ} items={its} detail={grid ? undefined : detail} grid={grid ? 4 : undefined} onBack={onBack}
      empty={items === null ? T.loading : q.trim() ? T.none(q.trim().slice(0, 40)) : T.empty}
      footerLeft={note ? <span className={note === T.reading ? 'gtitle' : 'toast'}>{note}</span> : <span className="gtitle">{T.items(shown.length)}</span>}
      filter={apps.length > 1 ? <Dropdown value={from} onChange={setFrom} options={[{ v: '', label: T.all }, ...apps.map(a => ({ v: a, label: a }))]} /> : undefined} />
  );
}
