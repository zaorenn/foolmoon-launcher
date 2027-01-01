import { useMemo } from 'react';

/** A QR code from its rows of 0s and 1s: dark squares on white, whatever the theme (cameras read that best). */
export function Qr({ rows, label, className }: { rows: string[]; label: string; className?: string }) {
  const d = useMemo(() => rows.flatMap((r, y) => [...r.matchAll(/1+/g)].map(m => `M${m.index} ${y}h${m[0].length}v1h-${m[0].length}z`)).join(''), [rows]);
  return <svg className={className} viewBox={`0 0 ${rows.length} ${rows.length}`} role="img" aria-label={label} shapeRendering="crispEdges"><path d={d} /></svg>;
}
