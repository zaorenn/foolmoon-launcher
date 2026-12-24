// What is kept above a conversation for everybody in it: the newest in one line, all of them under it.
import { useEffect, useState } from 'react';
import { Ic } from '../ui/icons';
import { ask, brief, type Msg, T } from './parts';
import './pins.css';

export function Pins({ list, conv, name, onGo }: { list: Msg[]; conv: string; name: (m: Msg) => string; onGo: (id: string) => void }) {
  const [open, setOpen] = useState(false);
  useEffect(() => setOpen(false), [conv]);
  if (!list.length) return null;
  const go = (id: string) => { setOpen(false); onGo(id); };
  return (
    <div className={'pins' + (open ? ' open' : '')} onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false); }} onKeyDown={e => { if (e.key === 'Escape' && open) { e.stopPropagation(); setOpen(false); } }}>
      <span className="pl">
        {(open ? list : list.slice(0, 1)).map(m => (
          <span key={m.id} className="pi">
            <button type="button" onClick={() => go(m.id)}><Ic n="pin" size={15} /><b>{name(m)}</b><span>{brief(m)}</span></button>
            {open && <button type="button" className="px" title={T.unpin} aria-label={`${T.unpin}: ${brief(m)}`} onClick={() => ask({ do: 'pin', conv, id: m.id, on: false }).catch(() => {})}><Ic n="x" sw={2} size={13} /></button>}
          </span>
        ))}
      </span>
      {(list.length > 1 || open) && <button type="button" className="pcnt" aria-expanded={open} title={T.pinned} aria-label={`${T.pinned}: ${list.length}`} onClick={() => setOpen(o => !o)}>{list.length}<Ic n="chevd" sw={2} size={12} /></button>}
      {list.length === 1 && !open && <button type="button" className="pcnt" title={T.unpin} aria-label={T.unpin} onClick={() => ask({ do: 'pin', conv, id: list[0].id, on: false }).catch(() => {})}><Ic n="x" sw={2} size={13} /></button>}
    </div>
  );
}
