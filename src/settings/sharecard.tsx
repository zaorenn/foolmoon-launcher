// A look or a widget as a picture to send: the desktop in small, its name, and a QR code with the whole of it. The
// picture is drawn by the page itself and carries the share code in its file too (src-tauri/src/postcard.rs), so
// letting it go on Settings, or pasting it there, opens what it shows.

import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { lang, settings, store } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { Moon } from '../ui/moon';
import { GiveTo } from '../call/give';
import { TEXT } from '../i18n/settings/sharecard';
import { TEXT as MARKET } from '../i18n/settings/market';
import { offer, type Try } from './try';
import { S } from './store';
import { TAGS, type Tag } from './scenes';
import './sharecard.css';

const T = TEXT[lang()];
const WIDTH = 888;
/** The picture is this wide, however small the window is. */
const PIXELS = 1776;

export type Card = { kind: Try['kind']; name: string; author: string; code: string; acc?: string };

type Flash = (t: string, bad?: boolean) => void;
/** The box a picture is shown, copied and kept in. `code` is what the picture carries; without one it is only a picture. */
export function CardBox({ title, sub, code, name, acc, pic, more, under, busy: held, onClose, flash }: { title: string; sub: string; code: string; name: string; acc?: string; pic: ReactNode; more?: ReactNode; under?: ReactNode; busy?: boolean; onClose: () => void; flash: Flash }) {
  const [making, setMaking] = useState(false), busy = making || held;
  const [fit, setFit] = useState(1);
  const box = useRef<HTMLDivElement>(null), at = useRef<HTMLDivElement>(null), before = useRef<Element | null>(null);
  useEffect(() => {
    before.current = document.activeElement;
    box.current?.querySelector<HTMLElement>('footer .btn')?.focus();
    const size = () => setFit(Math.min(1, (window.innerWidth - 88) / WIDTH, (window.innerHeight - 220) / 432));
    size();
    window.addEventListener('resize', size);
    return () => { window.removeEventListener('resize', size); (before.current as HTMLElement | null)?.focus?.(); };
  }, []);
  const make = async (keep: boolean) => {
    const el = at.current;
    if (!el || busy) return;
    setMaking(true);
    // its corners are the picture's own, not the window's behind it
    el.classList.add('flat');
    await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    try {
      const r = el.getBoundingClientRect();
      await invoke('postcard_make', { at: [r.x + window.scrollX, r.y + window.scrollY, r.width, r.height], scale: PIXELS / (r.width * window.devicePixelRatio), code, name, keep });
      flash(keep ? T.saved : T.copied);
      if (!keep) onClose();
    } catch (e) { flash(String(e), true); } finally { el.classList.remove('flat'); setMaking(false); }
  };
  const key = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') { e.stopPropagation(); onClose(); }
    if (e.key !== 'Tab') return;
    const all = [...box.current!.querySelectorAll<HTMLElement>('button:not(:disabled),input')], at = all.indexOf(document.activeElement as HTMLElement);
    if (e.shiftKey ? at <= 0 : at === all.length - 1) { e.preventDefault(); all[e.shiftKey ? all.length - 1 : 0]?.focus(); }
  };
  // (not inside the page: it moves while it comes in, and takes what is fixed with it)
  return createPortal(
    <div className="pc-veil" onPointerDown={e => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="pc-box" ref={box} role="dialog" aria-modal="true" aria-label={title} onKeyDown={key}>
        <header><b>{title}</b><small>{sub}</small><button type="button" className="ib" onClick={onClose} aria-label={T.close} title={T.close}><Ic n="x" sw={2} size={14} /></button></header>
        <div className="pc-room" style={{ width: WIDTH * fit, height: 432 * fit }}>
          <div className="pc" ref={at} style={{ transform: `scale(${fit})`, ['--pc' as string]: acc || 'var(--acc)' } as CSSProperties}>{pic}</div>
        </div>
        <footer>
          <button type="button" className="btn sm" disabled={busy} onClick={() => make(false)}><Ic n="image" sw={1.8} size={14} />{T.copy}</button>
          <button type="button" className="btn ghost sm" disabled={busy} onClick={() => make(true)}><Ic n="down" sw={1.8} size={14} />{T.save}</button>
          {more}
        </footer>
        {under}
      </div>
    </div>,
    document.body,
  );
}

export function ShareCard({ card, art, wall, onClose, flash }: { card: Card; art: (wall: string) => ReactNode; wall: string; onClose: () => void; flash: Flash }) {
  const [qr, setQr] = useState<string[] | null | undefined>(undefined);
  const [own, setOwn] = useState(false);
  const [busy, setBusy] = useState(false);
  const [no, setNo] = useState('');
  const [send, setSend] = useState(false), [about, setAbout] = useState(''), [tags, setTags] = useState<Tag[]>([]);
  useEffect(() => { invoke<string[] | null>('postcard_qr', { code: card.code }).then(r => setQr(r ?? null), () => setQr(null)); }, [card.code]);
  /** Into the store, under one's username, for everybody. */
  const shelve = () => {
    setBusy(true); setNo('');
    invoke<string>('store_put', { kind: card.kind, name: card.name, about: about.trim(), tags, code: card.code }).then(r => { if (r === 'ok') { flash(S.put.ok); onClose(); } else setNo(S.put[r] ? r : 'form'); }, e => flash(String(e), true)).finally(() => setBusy(false));
  };
  return <CardBox title={T.title} sub={T.sub} code={card.code} name={card.name} acc={card.acc} busy={busy} onClose={onClose} flash={flash}
    pic={<>
      <div className="pc-art">{art(own ? wall : '')}</div>
      <div className="pc-name"><b>{card.name}</b><small>{card.author ? T.by(card.author) : card.kind === 'look' ? T.look : T.widget}</small></div>
      <div className="pc-qr">{qr ? <Qr rows={qr} /> : <span>{qr === null ? T.long : ''}</span>}</div>
      <div className="pc-foot"><Moon p={0.3} size={30} light="var(--pc)" dark="rgb(255 255 255 / .14)" /><span><b>FoolMoon</b><small>{T.how}</small></span></div>
    </>}
    more={<>
      <button type="button" className="btn ghost sm" onClick={() => store.copy(card.code).then(() => flash(T.codeCopied), e => flash(String(e), true))}><Ic n="copy" sw={1.8} size={13} />{T.code}</button>
      <button type="button" className="btn ghost sm" aria-expanded={send} onClick={() => setSend(o => !o)}><Ic n="shop" sw={1.8} size={14} />{T.shelf}</button>
      <GiveTo kind={card.kind} make={async () => ({ name: card.name, code: card.code })} flash={flash} />
      {wall && <button type="button" className={'mk-part' + (own ? ' on' : '')} aria-pressed={own} onClick={() => setOwn(o => !o)}><Ic n={own ? 'check' : 'plus'} sw={2.2} size={12} />{T.wall}</button>}
    </>}
    under={send && <div className="pc-send">
      <input className="inp" value={about} maxLength={140} placeholder={T.about} aria-label={T.about} autoFocus onChange={e => setAbout(e.target.value)} />
      {card.kind === 'look' && <span className="mk-tags">{TAGS.map(t => <button key={t} type="button" className={'mk-tag' + (tags.includes(t) ? ' on' : '')} aria-pressed={tags.includes(t)} onClick={() => setTags(l => (l.includes(t) ? l.filter(x => x !== t) : [...l, t].slice(0, 4)))}>{MARKET[lang()].tags[t]}</button>)}</span>}
      <button type="button" className="btn sm" disabled={busy} onClick={shelve}><Ic n="shop" sw={1.8} size={13} />{T.go}</button>
      <small role="status">{no ? S.put[no] : T.shelfSub}</small>
      {(no === 'account' || no === 'profile') && <button type="button" className="btn ghost sm" onClick={() => { onClose(); settings.open('account').catch(() => {}); }}>{S.toAccount}</button>}
    </div>} />;
}

function Qr({ rows }: { rows: string[] }) {
  const d = rows.flatMap((r, y) => [...r.matchAll(/1+/g)].map(m => `M${m.index} ${y}h${m[0].length}v1h-${m[0].length}z`)).join('');
  return <svg viewBox={`0 0 ${rows.length} ${rows.length}`} role="img" aria-label={T.qr} shapeRendering="crispEdges"><path d={d} /></svg>;
}

const PICTURE = /\.(png|jpe?g|webp|bmp)$/i;
/** A card let go on the window, or pasted into it, wherever in Settings the user is. */
export function useCards(go: (page: 'market' | 'widgets') => void, flash: (t: string, bad?: boolean) => void) {
  const [over, setOver] = useState(false);
  const now = useRef({ go, flash });
  now.current = { go, flash };
  useEffect(() => {
    const got = (code: string) => {
      const kind = code.startsWith('foolmoon://widget/') ? 'widget' as const : 'look' as const;
      now.current.go(kind === 'look' ? 'market' : 'widgets');
      offer({ kind, code });
    };
    const read = (from: { path: string } | { data: string }) => invoke<string>('postcard_read', from).then(got, e => now.current.flash(String(e), true));
    const un = getCurrentWebview().onDragDropEvent(ev => {
      const p = ev.payload;
      if (p.type === 'enter') setOver(p.paths.length === 1 && PICTURE.test(p.paths[0]));
      else if (p.type === 'leave') setOver(false);
      else if (p.type === 'drop') { setOver(false); if (p.paths.length === 1 && PICTURE.test(p.paths[0])) read({ path: p.paths[0] }); }
    });
    const paste = (e: ClipboardEvent) => {
      const pic = [...(e.clipboardData?.items ?? [])].find(i => i.type.startsWith('image/'))?.getAsFile();
      if (pic) {
        e.preventDefault();
        const r = new FileReader();
        r.onload = () => read({ data: String(r.result).split(',', 2)[1] ?? '' });
        r.readAsDataURL(pic);
        return;
      }
      const text = e.clipboardData?.getData('text').trim() ?? '';
      // (in a field it is written there, as always)
      if (/^foolmoon:\/\/(pack|widget)\//.test(text) && !(e.target as HTMLElement | null)?.closest?.('input,textarea,[contenteditable]')) { e.preventDefault(); got(text); }
    };
    window.addEventListener('paste', paste);
    return () => { window.removeEventListener('paste', paste); un.then(f => f()); };
  }, []);
  return over ? <div className="pc-drop" role="status"><span><Moon p={0.3} size={40} /><b>{T.drop}</b><small>{T.dropSub}</small></span></div> : null;
}
