// How good the way to the others in the call is: the time a packet takes there and back, measured on the call's own line.
import { useEffect, useState } from 'react';
import { Face, type People, T, wayName } from './parts';
import type { Call } from './rtc';

/** 3 good, 2 noticed when both speak at once, 1 in the way. */
export const grade = (ms: number) => (ms < 90 ? 3 : ms < 200 ? 2 : 1);
const KEEP = 30, EVERY = 2000;
type Seen = Record<string, { ms: number | null; loss: number; was: number[] }>;

export function Ping({ call, people, down = false }: { call: Call; people: People; /** The list opens under it. */ down?: boolean }) {
  const [seen, set] = useState<Seen>({});
  useEffect(() => {
    let on = true;
    const look = async () => {
      if (document.hidden) return;
      const l = await Promise.all([...call.peers.values()].map(async p => [p.id, await p.measure()] as const));
      if (on) set(s => Object.fromEntries(l.map(([id, m]) => [id, { ...m, was: [...(s[id]?.was ?? []), ...(m.ms === null ? [] : [m.ms])].slice(-KEEP) }])));
    };
    look();
    const t = setInterval(look, EVERY);
    return () => { on = false; clearInterval(t); };
  }, [call]);
  // until the line itself was measured, what the engine knows of the way there
  const all = [...call.peers.keys()].map(id => { const w = people.get(id); return { id, w, pic: call.peers.get(id)?.picture, loss: seen[id]?.loss ?? 0, was: seen[id]?.was ?? [], ms: seen[id]?.ms ?? (w?.live?.ms || null) }; });
  const known = all.flatMap(x => (x.ms === null ? [] : [x.ms])), worst = known.length ? Math.max(...known) : null;
  if (!all.length) return null;
  return (
    <span className={'pingw' + (down ? ' dn' : '')}>
      <button type="button" className={'ping g' + (worst === null ? 0 : grade(worst))} aria-label={worst === null ? T.pgLooks : T.pgIs(worst)}><Bars n={worst === null ? 0 : grade(worst)} />{worst === null ? '…' : `${worst} ms`}</button>
      <span className="pingc" role="tooltip">
        {all.map(x => <span key={x.id} className="pgr">
          <Face hue={x.w?.hue ?? 0} on size={28} />
          <span className="wt"><b>{x.w?.name ?? '?'}</b><small>{wayName(x.w?.live ?? null)}{x.loss >= 1 && ' · ' + T.pgLoss(Math.round(x.loss))}{!!x.pic?.fps && ` · ${x.pic.tall}p ${x.pic.fps} FPS`}</small></span>
          <Line was={x.was} />
          <b className={'g' + (x.ms === null ? 0 : grade(x.ms))}>{x.ms === null ? '…' : `${x.ms} ms`}</b>
        </span>)}
        <small>{T.pgSub}</small>
      </span>
    </span>
  );
}
const Bars = ({ n }: { n: number }) => <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">{[4, 8, 12].map((h, i) => <rect key={h} x={i * 4.5} y={12 - h} width="3" height={h} rx="1" fill="currentColor" opacity={i < n ? 1 : 0.28} />)}</svg>;
/** The last minute of it. */
function Line({ was }: { was: number[] }) {
  if (was.length < 3) return <i className="pgl" />;
  const top = Math.max(60, ...was);
  return <svg className="pgl" viewBox={`0 0 ${KEEP - 1} 20`} preserveAspectRatio="none" aria-hidden="true"><polyline points={was.map((v, i) => `${KEEP - was.length + i},${(19 - (v / top) * 18).toFixed(1)}`).join(' ')} fill="none" stroke="currentColor" strokeWidth="1.5" vectorEffect="non-scaling-stroke" /></svg>;
}
