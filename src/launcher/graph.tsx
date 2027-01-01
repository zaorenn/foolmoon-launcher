// The graph beside "y = x^2" in the search bar. The wheel zooms at the pointer, a drag moves along x, and the pointer reads values off the curve.
import { useEffect, useMemo, useRef, useState } from 'react';
import { curve, plot, spanOf, ticks } from './sheet';
import { lang } from '../ui/bridge';

const W = 300, H = 260;
const nf = (v: number) => new Intl.NumberFormat(lang() === 'tr' ? 'tr-TR' : 'en-US', { maximumSignificantDigits: 5 }).format(v);

export function Graph({ src, label, none }: { src: string; label: string; none: string }) {
  const f = useMemo(() => curve(src), [src]);
  const [view, setView] = useState<[number, number]>([-10, 10]);
  const [at, setAt] = useState<number | null>(null);
  const svg = useRef<SVGSVGElement>(null), drag = useRef<{ x: number; v: [number, number] } | null>(null);
  const span = spanOf(src);
  useEffect(() => { setView([-span, span]); setAt(null); }, [span, src]);
  const p = useMemo(() => f && plot(f, view[0], view[1]), [f, view]);
  // (React's own wheel listener may not hold the page still)
  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    const turn = (e: WheelEvent) => {
      e.preventDefault();
      const r = el.getBoundingClientRect(), k = e.deltaY > 0 ? 1.2 : 1 / 1.2, t = (e.clientX - r.left) / r.width;
      setView(([a, b]) => { const w = (b - a) * k, m = a + (b - a) * t; return w < 1e-3 || w > 1e6 ? [a, b] : [m - w * t, m + w * (1 - t)]; });
    };
    el.addEventListener('wheel', turn, { passive: false });
    return () => el.removeEventListener('wheel', turn);
  }, [!f]);
  if (!f || !p) return <span className="pvno">{none}</span>;
  const [a, b] = view, { lo, hi } = p;
  const X = (x: number) => ((x - a) / (b - a)) * W, Y = (y: number) => H - ((y - lo) / (hi - lo)) * H;
  // (far outside the picture a number only makes the path heavier)
  const far = (y: number) => Math.max(-H, Math.min(2 * H, Y(y)));
  const d = p.pts.map((q, i) => (q ? `${i && p.pts[i - 1] ? 'L' : 'M'}${X(q[0]).toFixed(1)} ${far(q[1]).toFixed(1)}` : '')).join('');
  const y = at === null ? null : f(at);
  return (
    <svg ref={svg} className="fm-graph" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" role="img" aria-label={label}
      onPointerDown={e => { drag.current = { x: e.clientX, v: view }; e.currentTarget.setPointerCapture(e.pointerId); }}
      onPointerMove={e => {
        const r = e.currentTarget.getBoundingClientRect(), g = drag.current;
        if (g) { const by = ((e.clientX - g.x) / r.width) * (g.v[1] - g.v[0]); setView([g.v[0] - by, g.v[1] - by]); }
        setAt(a + ((e.clientX - r.left) / r.width) * (b - a));
      }}
      onPointerUp={() => { drag.current = null; }} onPointerCancel={() => { drag.current = null; }} onPointerLeave={() => setAt(null)}>
      {ticks(a, b).map(t => <g key={'x' + t}><line className={t === 0 ? 'ax' : 'gr'} x1={X(t)} x2={X(t)} y1={0} y2={H} /><text x={X(t) + 3} y={H - 5}>{nf(t)}</text></g>)}
      {ticks(lo, hi).map(t => <g key={'y' + t}><line className={t === 0 ? 'ax' : 'gr'} x1={0} x2={W} y1={Y(t)} y2={Y(t)} /><text x={4} y={Y(t) - 4}>{nf(t)}</text></g>)}
      <path d={d} />
      {at !== null && y !== null && y >= lo && y <= hi && <><circle cx={X(at)} cy={Y(y)} r={4} /><text className="at" x={X(at) > W * 0.6 ? X(at) - 8 : X(at) + 8} y={Math.max(14, Y(y) - 9)} textAnchor={X(at) > W * 0.6 ? 'end' : 'start'}>{nf(at)} ; {nf(y)}</text></>}
    </svg>
  );
}
