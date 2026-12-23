// Every file that is on its way, in and out, at the foot of the list: whichever conversation is open, they are in sight and can
// be stopped.
import { Ic } from '../ui/icons';
import { ask, type Move, pace, type People, type Snap, T } from './parts';

export function Moves({ list, live, people, onOpen }: { list: NonNullable<Snap['moving']>; live: Record<string, Move>; people: People; onOpen: (conv: string) => void }) {
  if (!list.length) return null;
  const at = (m: (typeof list)[number]): Move => live[m.id] ?? m;
  return (
    <div className="moves" role="group" aria-label={T.moves}>
      {list.slice(0, 3).map(m => { const w = at(m), who = people.get(m.peer)?.name ?? ''; return (
        <div key={m.id + m.peer} className="mv">
          <Ic n={m.out ? 'upload' : 'down'} size={15} />
          <button className="mvn" onClick={() => m.conv && onOpen(m.conv)} title={m.name || T.pool}><b>{m.name || T.pool}</b><small>{who && who + ' · '}{pace(w)}</small></button>
          {m.conv && <button className="sb" title={T.fCancel} aria-label={`${T.fCancel}: ${m.name || T.pool}`} onClick={() => ask({ do: m.pool ? 'pool-stop' : 'cancel', conv: m.conv, id: m.id }).catch(() => {})}><Ic n="x" sw={2} size={13} /></button>}
          <i style={{ transform: `scaleX(${w.size ? Math.min(1, w.at / w.size) : 0})` }} />
        </div>
      ); })}
      {list.length > 3 && <small className="mvm">{T.movesMore(list.length - 3)}</small>}
    </div>
  );
}
