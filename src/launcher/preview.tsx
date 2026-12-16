import { useEffect, useRef, useState, type PointerEvent } from 'react';
import { files, dec, lang, on, type FilePreview } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/launcher/preview';

const L = lang();
const T = i18n.T[L];

export const fmtSize = (b: number) => (b < 1024 ? `${b} B` : b < 1048576 ? `${dec(b / 1024, 1)} KB` : b < 1073741824 ? `${dec(b / 1048576, 1)} MB` : `${dec(b / 1073741824, 2)} GB`);
const count = (n: number) => n.toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US');

/** Previews kept while the launcher is open: a picture can be megabytes, so only the last few. */
const KEPT = 8;

/** What the file picked looks like, once it stayed picked for a moment; the arrow keys can run past many. */
export function usePreview(path: string | undefined, wait = 40): FilePreview | undefined {
  const [all, setAll] = useState<[string, FilePreview][]>([]);
  useEffect(() => { const un = on('launcher-hide', () => setAll([])); return () => { un.then(f => f()); }; }, []);
  const found = path ? all.find(x => x[0] === path)?.[1] : undefined;
  useEffect(() => {
    if (!path || found) return;
    let live = true;
    const t = setTimeout(() => files.preview(path).then(p => { if (live && p) setAll(a => [...a.slice(1 - KEPT), [path, p]]); }, () => {}), wait);
    return () => { live = false; clearTimeout(t); };
  }, [path, !found]);
  return found;
}

/** What is worth knowing about it beyond its size and date. */
export function facts(p: FilePreview | undefined): [string, string][] {
  if (!p) return [];
  const out: [string, string][] = [];
  if (p.pixels) out.push([T.pixels, `${count(p.pixels[0])} × ${count(p.pixels[1])}`]);
  if (p.pages) out.push([T.pages, count(p.pages)]);
  if (p.faces) out.push([T.faces, count(p.faces)]);
  if (p.span) out.push([T.span, p.span.map(v => dec(v, v < 10 ? 2 : 1)).join(' × ')]);
  if (p.kind === 'list') out.push([T.items, count(p.total ?? 0)]);
  return out;
}

/** Words out of an office document, not lines of code. */
const PROSE = /\.(docx|odt|pptx|odp|rtf)$/i;

export function Preview({ path, name, p, icon }: { path: string; name: string; p: FilePreview | undefined; icon?: string }) {
  if (p?.kind === 'text') return <pre className={PROSE.test(name) ? 'prose' : undefined}>{p.text}</pre>;
  if (p?.kind === 'model') return <Model path={path} name={name} />;
  if (p?.kind === 'image' && p.image) return <img src={p.image} alt={name} />;
  if (p?.kind === 'list') {
    const items = p.items ?? [], more = (p.total ?? 0) - items.length;
    if (!items.length) return <span className="pvno">{T.emptyFolder}</span>;
    return (
      <ul className="pvlist">
        {items.map((x, i) => <li key={i}><Ic n={x.dir ? 'folder' : 'doc'} sw={1.7} size={14} /><span title={x.name}>{x.name}</span>{!x.dir && <em>{fmtSize(x.size)}</em>}</li>)}
        {more > 0 && <li className="more">{T.more(count(more))}</li>}
      </ul>
    );
  }
  return icon ? <img className="pvic" src={icon} alt="" /> : <span className="pvno">{p ? '' : '…'}</span>;
}

/** A model that turns under the pointer. Each picture is asked for once the last one is there, so a quick hand never queues them up. */
function Model({ path, name }: { path: string; name: string }) {
  const box = useRef<HTMLCanvasElement>(null);
  const at = useRef({ yaw: 0.62, pitch: 0.42, zoom: 1 });
  const busy = useRef(false), again = useRef(false);
  const [lost, setLost] = useState(false);
  const draw = () => {
    const c = box.current;
    if (!c) return;
    if (busy.current) { again.current = true; return; }
    const k = Math.min(2, devicePixelRatio || 1), w = Math.round(c.clientWidth * k), h = Math.round(c.clientHeight * k);
    if (!w || !h) return;
    busy.current = true;
    files.model(path, at.current, w, h, getComputedStyle(c).color).then(b => {
      const px = new Uint8ClampedArray(b);
      if (px.length !== w * h * 4) return setLost(true);
      if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
      c.getContext('2d')?.putImageData(new ImageData(px, w, h), 0, 0);
    }, () => setLost(true)).finally(() => { busy.current = false; if (again.current) { again.current = false; draw(); } });
  };
  useEffect(() => { at.current = { yaw: 0.62, pitch: 0.42, zoom: 1 }; setLost(false); draw(); }, [path]);
  const move = (e: PointerEvent) => {
    if (!e.buttons) return;
    const a = at.current;
    a.yaw += e.movementX * 0.01;
    a.pitch = Math.min(1.5, Math.max(-1.5, a.pitch + e.movementY * 0.01));
    draw();
  };
  if (lost) return <span className="pvno">{T.noModel}</span>;
  return (
    <canvas ref={box} className="pvmodel" role="img" aria-label={T.model(name)} title={T.turn}
      onPointerDown={e => e.currentTarget.setPointerCapture(e.pointerId)} onPointerMove={move}
      onWheel={e => { at.current.zoom = Math.min(8, Math.max(0.5, at.current.zoom * (e.deltaY < 0 ? 1.12 : 1 / 1.12))); draw(); }}
      onDoubleClick={() => { at.current = { yaw: 0.62, pitch: 0.42, zoom: 1 }; draw(); }} />
  );
}
