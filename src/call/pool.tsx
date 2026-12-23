// The pool of a conversation: what its people put there for each other. It is kept on everyone's PC,
// and a file comes from anybody who has it, so it is still there when who brought it is away.
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { api, files, on } from '../ui/bridge';
import { Ic } from '../ui/icons';
import { loose } from '../ui/text';
import { tryOut } from '../settings/entry';
import { LookView, WidgetPic } from './gift';
import { ask, type Conv, Face, Hold, say, size, T } from './parts';
import './pool.css';

type Kind = 'file' | 'look' | 'widget' | 'link' | 'note';
export type Thing = { id: string; by: string; who: string; hue: number; at: number; kind: Kind; name: string; about?: string; size: number; code: string; danger: boolean; mine: boolean; canRemove: boolean; new: boolean; path: string | null; has: string[]; wanted: boolean; got: number | null };
const KINDS: Kind[] = ['file', 'look', 'widget', 'link', 'note'];
const PIC = /\.(png|jpe?g|webp|gif|bmp|avif)$/i;
const icon = (n: string) => (PIC.test(n) ? 'image' : /\.(mp4|mkv|mov|webm|avi)$/i.test(n) ? 'play' : /\.(mp3|flac|wav|ogg|m4a|opus)$/i.test(n) ? 'note' : /\.(zip|7z|rar|tar|gz)$/i.test(n) ? 'box' : /\.(tsx?|jsx?|rs|py|json|css|html|c|cpp|cs|sh|ps1)$/i.test(n) ? 'term' : 'doc');
const host = (u: string) => { try { return new URL(u).host.replace(/^www\./, ''); } catch { return u; } };

/** A picture that is on this PC already shows itself. */
function Pic({ path }: { path: string }) {
  const [src, setSrc] = useState('');
  useEffect(() => { let live = true; files.preview(path).then(p => { if (live && p?.kind === 'image' && p.image) setSrc(p.image); }, () => {}); return () => { live = false; }; }, [path]);
  return src ? <img src={src} alt="" draggable={false} /> : null;
}

function Card({ x, conv, at, ago, onBad }: { x: Thing; conv: string; at?: number; ago: string; onBad: (t: string) => void }) {
  const [did, setDid] = useState(false);
  const act = (what: { do: string } & Record<string, unknown>) => ask(what).catch(e => onBad(say(e)));
  const got = at ?? x.got, moving = got !== null && got !== undefined, copy = (t: string) => navigator.clipboard.writeText(t).then(() => { setDid(true); setTimeout(() => setDid(false), 1600); }, () => {});
  const from = x.kind !== 'file' ? '' : x.path ? T.pHere : x.has.length ? T.pHas(x.has.length) : T.pNobody;
  return (
    <article className={'pc k-' + x.kind + (x.new ? ' new' : '') + (x.danger ? ' danger' : '')} aria-label={x.name}>
      <div className="pv">
        {x.kind === 'look' ? <LookView code={x.code} /> : x.kind === 'widget' ? <WidgetPic code={x.code} width={250} height={132} /> : x.kind === 'note' ? <p>{x.code}</p> : x.kind === 'link' ? <span className="ph"><Ic n="globe" sw={1.4} size={34} /><em>{host(x.code)}</em></span>
          : <span className="ph"><Ic n={x.danger ? 'alert' : icon(x.name)} sw={1.4} size={34} /><em>{x.name.includes('.') ? x.name.split('.').pop() : ''}</em>{x.path && PIC.test(x.name) && <Pic path={x.path} />}</span>}
        {x.new && <i className="nw">{T.pNew}</i>}
        {x.canRemove && <button className="rm" title={T.pRemove} aria-label={`${x.name}: ${T.pRemove}`} onClick={() => act({ do: 'pool-remove', conv, id: x.id })}><Ic n="trash" size={14} /></button>}
      </div>
      <b className="pn" title={x.name}>{x.kind === 'note' ? x.name : x.name}</b>
      {x.about && <span className="pa">{x.about}</span>}
      <small className="pw"><Face hue={x.hue} on size={14} />{x.mine ? T.you : x.who || T.pGone} · {ago}{x.size > 0 && ` · ${size(x.size)}`}</small>
      {x.danger && !x.path && <small className="pd">{T.fDanger}</small>}
      <footer>
        {x.kind === 'file' && (x.path ? <button className="act" onClick={() => api.reveal(x.path!).catch(() => {})}><Ic n="folder" size={15} />{T.fShow}</button>
          : moving || x.wanted ? <button className="act" onClick={() => act({ do: 'pool-stop', conv, id: x.id })}>{moving ? `${Math.floor((100 * got!) / x.size)}%` : T.pWaits}<Ic n="x" sw={2} size={12} /></button>
          : x.danger ? <Hold label={T.fHold} holding={T.fHolding} onDone={() => act({ do: 'pool-take', conv, id: x.id })} />
          : <button className="act main" onClick={() => act({ do: 'pool-take', conv, id: x.id })}><Ic n="down" sw={2} size={14} />{T.pTake}</button>)}
        {(x.kind === 'look' || x.kind === 'widget') && <button className="act main" onClick={() => tryOut({ kind: x.kind as 'look' | 'widget', code: x.code })}>{T.gTry}</button>}
        {x.kind === 'link' && <button className="act main" onClick={() => invoke('open_link', { target: x.code }).catch(() => {})}><Ic n="ext" size={14} />{T.pOpen}</button>}
        {(x.kind === 'link' || x.kind === 'note') && <button className="act" onClick={() => copy(x.code)}>{did ? T.copied : T.copy}</button>}
        {from && !moving && <small title={x.has.join(', ')}>{from}</small>}
      </footer>
      {moving && <span className="pbar"><i style={{ transform: `scaleX(${Math.min(1, got! / x.size)})` }} /></span>}
    </article>
  );
}

export function PoolPage({ x, ago, moving, onBad, bad }: { x: Conv; ago: (ms: number) => string; moving: Record<string, { at: number }>; onBad: (t: string) => void; bad: string }) {
  const [list, setList] = useState<Thing[] | null>(null);
  const [kind, setKind] = useState<Kind | ''>('');
  const [q, setQ] = useState('');
  const [more, setMore] = useState(false);
  const [text, setText] = useState('');
  const [name, setName] = useState('');
  const box = useRef<HTMLSpanElement>(null);
  const load = useCallback(() => ask<Thing[]>({ do: 'pool', conv: x.id }).then(l => setList(l ?? []), () => setList([])), [x.id]);
  useEffect(() => {
    setList(null); setKind(''); setQ(''); load();
    let t = 0;
    const un = on<{ t: string; conv?: string }>('call', e => { if ((e.t === 'pool' && e.conv === x.id) || e.t === 'state') { clearTimeout(t); t = window.setTimeout(load, 90); } });
    // what is new stays marked while it is looked at, and no longer counts from the moment one leaves
    return () => { clearTimeout(t); un.then(f => f()); ask({ do: 'pool-seen', conv: x.id }).catch(() => {}); };
  }, [x.id, load]);
  const add = (kind: Kind, what: string, name = '') => ask({ do: 'pool-add', conv: x.id, kind, name, about: '', what }).then(() => { onBad(''); return true; }, e => { onBad(say(e)); return false; });
  const file = () => { setMore(false); invoke<string | null>('call_pick').then(p => { if (p) add('file', p); }, () => {}); };
  const words = (e: React.FormEvent) => {
    e.preventDefault();
    const t = text.trim(), link = /^https?:\/\/\S+$/i.test(t);
    if (t) add(link ? 'link' : 'note', t, name.trim() || (link ? host(t) : '')).then(ok => { if (ok) { setText(''); setName(''); setMore(false); } });
  };
  const f = loose(q.trim());
  const shown = useMemo(() => (list ?? []).filter(i => (!kind || i.kind === kind) && (!f || loose([i.name, i.about, i.who, i.kind === 'note' || i.kind === 'link' ? i.code : ''].join(' ')).includes(f))), [list, kind, f]);
  const has = (k: Kind) => (list ?? []).filter(i => i.kind === k).length;
  return (
    <div className="pool">
      <div className="ptop">
        <label className="find wide"><Ic n="search" size={16} /><input value={q} onChange={e => setQ(e.target.value)} placeholder={T.pFind} aria-label={T.pFind} spellCheck={false} /></label>
        <span className="addp" ref={box} onKeyDown={e => { if (e.key === 'Escape' && more) { e.stopPropagation(); setMore(false); } }}>
          <button className="act main" onClick={file}><Ic n="plus" sw={2.2} size={15} />{T.pAdd}</button>
          <button className={'act' + (more ? ' on' : '')} aria-expanded={more} onClick={() => setMore(m => !m)}><Ic n="pen" size={15} />{T.pWrite}</button>
        </span>
      </div>
      {more && <form className="pform" onSubmit={words}>
        <input autoFocus value={text} maxLength={4000} placeholder={T.pWords} aria-label={T.pWords} onChange={e => setText(e.target.value)} />
        <input value={name} maxLength={80} placeholder={T.pName} aria-label={T.pName} onChange={e => setName(e.target.value)} />
        <button className="act main" disabled={!text.trim()}>{T.pPut}</button>
      </form>}
      {bad && <p className="bad" role="alert">{bad}</p>}
      {!!list?.length && <div className="pkinds" role="group" aria-label={T.pKinds}>
        <button className={kind ? '' : 'on'} aria-pressed={!kind} onClick={() => setKind('')}>{T.tabAll}<em>{list.length}</em></button>
        {KINDS.filter(has).map(k => <button key={k} className={kind === k ? 'on' : ''} aria-pressed={kind === k} onClick={() => setKind(kind === k ? '' : k)}>{T.pKind[k]}<em>{has(k)}</em></button>)}
      </div>}
      {list && !list.length ? (
        <div className="pnone"><span className="well"><i /><i /><i /><Ic n="box" sw={1.2} size={44} /></span><b>{T.pNone}</b><p>{T.pNoneSub}</p></div>
      ) : (
        <div className="pgrid">{shown.map(i => <Card key={i.id} x={i} conv={x.id} at={moving[i.id]?.at} ago={ago(i.at)} onBad={onBad} />)}</div>
      )}
      {!!list?.length && !shown.length && <p className="nobody">{T.pNoMatch}</p>}
    </div>
  );
}
