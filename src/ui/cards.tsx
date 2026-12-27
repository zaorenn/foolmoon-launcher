// Cards in MoonAgent's answers, like a phone assistant's (see src-tauri/src/cards.rs): products
// with their photos and prices, a picture gallery that opens big, a topic's card, the video it put
// on, a file it made, the pages the answer came from and one-tap follow-ups. The notch draws them
// compact; the conversations window gives them room.
//
// Pictures come through `media_thumb`: the windows load nothing from the web themselves, so no site
// an answer mentions learns who looked.
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, lang } from './bridge';
import { Ic } from './icons';
import * as i18n from '../i18n/ui/cards';
import './cards.css';

const L = lang();
const T = i18n.T[L];

export type Product = { name: string; url: string; image: string; price?: number | null; old?: number | null; currency?: string; rating?: number | null; reviews?: number | null; brand?: string; store: string; specs?: string[] };
export type Picture = { title: string; image: string; thumb: string; page: string; host: string };
export type Block =
  | { type: 'products'; key: string; query: string; items: Product[] }
  | { type: 'gallery'; key: string; query: string; items: Picture[] }
  | { type: 'entity'; key: string; title: string; description?: string; summary: string; image?: string; url: string; host: string }
  | { type: 'video'; key: string; id: string; title: string; url: string; thumb: string }
  | { type: 'file'; key: string; path: string; name: string; folder: string; size: number; thumb?: string | null }
  | { type: 'sources'; key: string; items: { url: string; title: string; host: string }[] }
  | { type: 'follow'; key: string; items: string[] };

/** A card that came during a turn takes the place of the same kind for the same thing. */
export const addBlock = (list: Block[], b: Block) => [...list.filter(x => !(x.type === b.type && x.key === b.key)), b];

const thumbs = new Map<string, Promise<string>>();
/** A web picture as a data: URL, fetched once per address and size. */
const fetchThumb = (url: string, px: number) => {
  const k = px + ' ' + url;
  let p = thumbs.get(k);
  if (!p) {
    p = invoke<string>('media_thumb', { url, px });
    p.catch(() => thumbs.delete(k));
    thumbs.set(k, p);
  }
  return p;
};

/** A picture from the web: a soft shimmer until it has come, nothing broken if it never does. */
export function Thumb({ src, px = 240, alt = '', className = '', icon }: { src?: string | null; px?: number; alt?: string; className?: string; icon?: string }) {
  const [url, setUrl] = useState(() => (src?.startsWith('data:') ? src : ''));
  const [failed, setFailed] = useState(!src);
  useEffect(() => {
    if (!src) { setFailed(true); return; }
    if (src.startsWith('data:')) { setUrl(src); return; }
    let live = true;
    setUrl(''); setFailed(false);
    fetchThumb(src, px).then(u => { if (live) setUrl(u); }, () => { if (live) setFailed(true); });
    return () => { live = false; };
  }, [src, px]);
  if (url) return <img className={'rc-img ' + className} src={url} alt={alt} draggable={false} />;
  return <span className={'rc-img rc-ph ' + (failed ? 'rc-none ' : '') + className} role="img" aria-label={alt}>{failed && icon && <Ic n={icon} sw={1.6} />}</span>;
}

const money = (v: number, cur?: string) => {
  try {
    if (cur && /^[A-Z]{3}$/.test(cur)) return new Intl.NumberFormat(L === 'tr' ? 'tr-TR' : 'en-US', { style: 'currency', currency: cur, currencyDisplay: 'narrowSymbol', maximumFractionDigits: v % 1 ? 2 : 0 }).format(v);
  } catch { /* an unknown currency code shows as a number */ }
  return v.toLocaleString(L === 'tr' ? 'tr-TR' : 'en-US', { maximumFractionDigits: 2 }) + (cur ? ' ' + cur : '');
};

const size = (b: number) => (b < 1024 ? `${b} B` : b < 1 << 20 ? `${(b / 1024).toFixed(0)} KB` : b < 1 << 30 ? `${(b / (1 << 20)).toFixed(1)} MB` : `${(b / (1 << 30)).toFixed(2)} GB`);

/**
 * A horizontal row the wheel scrolls sideways. A turn over it never moves the notch to another
 * panel, and the list around it scrolls only once the row has reached its end.
 */
function Row({ children, label }: { children: React.ReactNode; label: string }) {
  const el = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const r = el.current;
    if (!r) return;
    const wheel = (e: WheelEvent) => {
      if (r.scrollWidth <= r.clientWidth + 1) return;
      e.stopPropagation();
      const dy = e.deltaY;
      if (!dy || Math.abs(e.deltaX) > Math.abs(dy)) return;
      const room = dy > 0 ? r.scrollLeft + r.clientWidth < r.scrollWidth - 1 : r.scrollLeft > 0;
      if (!room) return;
      e.preventDefault();
      r.scrollLeft += dy;
    };
    r.addEventListener('wheel', wheel, { passive: false });
    return () => r.removeEventListener('wheel', wheel);
  }, []);
  return <div className="rc-row" ref={el} role="list" aria-label={label}>{children}</div>;
}

function Products({ b, onAsk, wide }: { b: Extract<Block, { type: 'products' }>; onAsk?: (text: string) => void; wide: boolean }) {
  const [picked, setPicked] = useState<number[]>([]);
  const toggle = (i: number) => setPicked(p => (p.includes(i) ? p.filter(x => x !== i) : p.length >= 4 ? p : [...p, i]));
  const compare = () => {
    const list = picked.map((i, n) => { const p = b.items[i]; return `${n + 1}) ${p.name} — ${p.price ? money(p.price, p.currency) + ', ' : ''}${p.store} (${p.url})`; }).join('\n');
    onAsk?.(T.compareAsk(list));
    setPicked([]);
  };
  return (
    <div className={'rc rc-products' + (wide ? ' wide' : '')}>
      <Row label={T.products(b.items.length)}>
        {b.items.map((p, i) => {
          const off = p.price && p.old && p.old > p.price ? Math.round((1 - p.price / p.old) * 100) : 0;
          const on = picked.includes(i);
          return (
            <div key={p.url + i} className={'rc-prod' + (on ? ' on' : '')} role="listitem">
              <button className="rc-hit" onClick={() => api.open(p.url).catch(() => {})} title={`${p.name}\n${T.shop}: ${p.store}`}>
                <span className="rc-pic"><Thumb src={p.image} px={wide ? 320 : 200} alt={p.name} />{off >= 3 && <em className="rc-off">{T.off(off)}</em>}</span>
                <span className="rc-name">{p.name}</span>
                <span className="rc-price">{p.price ? <b>{money(p.price, p.currency)}</b> : null}{off >= 3 && p.old ? <s>{money(p.old, p.currency)}</s> : null}</span>
                {p.rating ? <span className="rc-rate" title={p.reviews ? T.reviews(p.reviews) : undefined}><Ic n="star" sw={2} size={11} />{p.rating.toFixed(1)}{p.reviews ? <i>({p.reviews > 999 ? Math.round(p.reviews / 100) / 10 + 'K' : p.reviews})</i> : null}</span> : null}
                {wide && p.specs && p.specs.length > 0 && <span className="rc-specs">{p.specs.slice(0, 3).map(s => <i key={s}>{s}</i>)}</span>}
                <span className="rc-store">{p.store}</span>
              </button>
              {onAsk && <button className={'rc-pick' + (on ? ' on' : '')} onClick={() => toggle(i)} aria-pressed={on} title={on ? T.unpick : T.pick}><Ic n={on ? 'check' : 'plus'} sw={2.2} size={11} /></button>}
            </div>
          );
        })}
      </Row>
      {picked.length >= 2 && <button className="rc-go" onClick={compare}><Ic n="list" sw={2} size={13} />{T.compare(picked.length)}</button>}
    </div>
  );
}

function Gallery({ b, wide }: { b: Extract<Block, { type: 'gallery' }>; wide: boolean }) {
  const [big, setBig] = useState(-1);
  const at = big >= 0 ? b.items[big] : null;
  useEffect(() => {
    if (big < 0) return;
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') { e.stopImmediatePropagation(); e.preventDefault(); setBig(-1); }
      if (e.key === 'ArrowRight') { e.stopImmediatePropagation(); setBig(i => Math.min(b.items.length - 1, i + 1)); }
      if (e.key === 'ArrowLeft') { e.stopImmediatePropagation(); setBig(i => Math.max(0, i - 1)); }
    };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  }, [big, b.items.length]);
  return (
    <div className={'rc rc-gallery' + (wide ? ' wide' : '')}>
      <Row label={T.pictures(b.items.length)}>
        {b.items.map((g, i) => (
          <button key={g.image + i} className="rc-shot" role="listitem" onClick={() => setBig(i)} title={`${g.title}\n${g.host}`} aria-label={`${T.enlarge}: ${g.title}`}>
            <Thumb src={g.thumb} px={wide ? 300 : 180} alt={g.title} />
          </button>
        ))}
      </Row>
      {at && (
        <div className="rc-box" role="dialog" aria-modal="true" aria-label={at.title} onClick={() => setBig(-1)}>
          <div className="rc-boxin">
            <Thumb src={at.image} px={720} alt={at.title} className="big" />
            <div className="rc-cap" onClick={e => e.stopPropagation()}>
              <span><b>{at.title}</b><i>{at.host}</i></span>
              <button onClick={() => setBig(i => Math.max(0, i - 1))} disabled={big === 0} title={T.prev} aria-label={T.prev}><Ic n="prev" sw={2} size={13} /></button>
              <button onClick={() => setBig(i => Math.min(b.items.length - 1, i + 1))} disabled={big === b.items.length - 1} title={T.next} aria-label={T.next}><Ic n="next" sw={2} size={13} /></button>
              {at.page && <button onClick={() => api.open(at.page).catch(() => {})}><Ic n="ext" sw={2} size={13} />{T.source}</button>}
              <button onClick={() => setBig(-1)} title={T.close + ' · Esc'} aria-label={T.close}><Ic n="x" sw={2} size={13} /></button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function Entity({ b, wide }: { b: Extract<Block, { type: 'entity' }>; wide: boolean }) {
  return (
    <div className={'rc rc-entity' + (wide ? ' wide' : '')}>
      {b.image && <Thumb src={b.image} px={wide ? 260 : 160} alt={b.title} />}
      <div>
        <b>{b.title}</b>
        {b.description && <i>{b.description}</i>}
        <p>{b.summary}</p>
        <button className="rc-link" onClick={() => api.open(b.url).catch(() => {})}><Ic n="ext" sw={2} size={11} />{b.host}</button>
      </div>
    </div>
  );
}

function Video({ b }: { b: Extract<Block, { type: 'video' }> }) {
  return (
    <button className="rc rc-video" onClick={() => api.open(b.url).catch(() => {})} title={T.watch}>
      <span className="rc-pic"><Thumb src={b.thumb} px={320} alt={b.title} /><i className="rc-play"><Ic n="play" sw={2} size={14} /></i></span>
      <span><b>{b.title}</b><i>YouTube</i></span>
    </button>
  );
}

function File({ b }: { b: Extract<Block, { type: 'file' }> }) {
  const [shelved, setShelved] = useState(false);
  return (
    <div className="rc rc-file">
      <Thumb src={b.thumb} alt="" icon="doc" />
      <span className="rc-fn"><b title={b.path}>{b.name}</b><i>{size(b.size)} · {b.folder}</i></span>
      <button onClick={() => api.open(b.path).catch(() => {})}>{T.open}</button>
      <button onClick={() => api.reveal(b.path).catch(() => {})} title={T.reveal} aria-label={T.reveal}><Ic n="folder" sw={2} size={13} /></button>
      <button onClick={() => invoke('shelf_add', { paths: [b.path] }).then(() => setShelved(true), () => {})} disabled={shelved} title={shelved ? T.shelved : T.shelf} aria-label={shelved ? T.shelved : T.shelf}><Ic n={shelved ? 'check' : 'box'} sw={2} size={13} /></button>
    </div>
  );
}

function Sources({ b }: { b: Extract<Block, { type: 'sources' }> }) {
  return (
    <div className="rc rc-sources" role="list" aria-label={T.sources}>
      {b.items.map(s => (
        <button key={s.url} role="listitem" className="rc-src" onClick={() => api.open(s.url).catch(() => {})} title={s.title ? `${s.title}\n${s.url}` : s.url}>
          <Thumb src={`https://icons.duckduckgo.com/ip3/${s.host}.ico`} px={32} alt="" className="fav" />
          {s.host}
        </button>
      ))}
    </div>
  );
}

/** One block, drawn for the notch (compact) or the conversations window (wide). */
export function Card({ b, onAsk, wide = false }: { b: Block; onAsk?: (text: string) => void; wide?: boolean }) {
  switch (b.type) {
    case 'products': return b.items.length ? <Products b={b} onAsk={onAsk} wide={wide} /> : null;
    case 'gallery': return b.items.length ? <Gallery b={b} wide={wide} /> : null;
    case 'entity': return <Entity b={b} wide={wide} />;
    case 'video': return <Video b={b} />;
    case 'file': return <File b={b} />;
    case 'sources': return b.items.length ? <Sources b={b} /> : null;
    case 'follow': return onAsk && b.items.length ? <div className="rc rc-follow">{b.items.map(t => <button key={t} onClick={() => onAsk(t)}>{t}</button>)}</div> : null;
    default: return null;
  }
}

/** A turn's cards in order: what it found first, then its sources, then what to ask next. */
export function Cards({ blocks, onAsk, wide = false }: { blocks?: Block[] | null; onAsk?: (text: string) => void; wide?: boolean }) {
  if (!blocks?.length) return null;
  return <div className={'rcs' + (wide ? ' wide' : '')}>{blocks.map(b => <Card key={b.type + ':' + b.key} b={b} onAsk={onAsk} wide={wide} />)}</div>;
}
