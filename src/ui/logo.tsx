import { useId, useMemo } from 'react';
import { EYES_OPEN, eyeCut, moonDots } from './halftone';

/**
 * The FoolMoon mark, the app icon (scripts/icons.mjs) small: a red tile with one bold crescent and the spark of whatever is asked
 * for. The tile carries it on light and on dark alike. Reads at 14 px.
 */
export function Logo({ size = 32 }: { size?: number }) {
  const id = useId().replace(/:/g, '');
  return (
    <svg className="logo" viewBox="0 0 32 32" width={size} height={size} aria-hidden="true">
      <defs><linearGradient id={id} x1=".15" y1="0" x2=".85" y2="1"><stop stopColor="#FF4A42" /><stop offset="1" stopColor="#A30B18" /></linearGradient></defs>
      <rect width="32" height="32" rx="8.5" fill={`url(#${id})`} />
      <path d="M25.44 20.28A11.6 11.6 0 1 1 12.51 5.92A9.8 9.8 0 0 0 25.44 20.28Z" fill="#fff" />
      <path d="M23.4 4.39C23.99 8.01 23.99 8.01 27.59 8.6C23.99 9.19 23.99 9.19 23.4 12.8C22.81 9.19 22.81 9.19 19.2 8.6C22.81 8.01 22.81 8.01 23.4 4.39Z" fill="#fff" />
    </svg>
  );
}

/**
 * The mark as a halftone with eyes (see halftone.ts), drawn once as still SVG. Fine screens are
 * for large sizes; a small mark takes a coarser `step` so its dots stay apart.
 */
export function HalftoneMark({ size = 32, step = 0.85, eyes = true }: { size?: number; step?: number; eyes?: boolean }) {
  const id = useId().replace(/:/g, '');
  // a small mark gets only a tight glow: a wide one would blur it into a red blot
  const wide = size >= 48;
  const dots = useMemo(() => moonDots(step).filter(d => !d.gap).map(d => {
    const x = d.x + d.shift;
    return { x: +x.toFixed(2), y: +d.y.toFixed(2), r: d.r * (eyes ? eyeCut(x, d.y, EYES_OPEN) : 1), c: d.colour, k: d.core };
  }).filter(d => d.r > 0.04), [step, eyes]);
  return (
    <svg className="logo ht" viewBox="0 0 32 32" width={size} height={size} aria-hidden="true">
      <defs>
        <filter id={id} x="-30%" y="-30%" width="160%" height="160%">
          <feGaussianBlur in="SourceGraphic" stdDeviation={step * (wide ? 0.5 : 0.3)} result="b" />
          {wide && <feGaussianBlur in="SourceGraphic" stdDeviation="2" result="w" />}
          <feMerge>{wide && <feMergeNode in="w" />}<feMergeNode in="b" /><feMergeNode in="SourceGraphic" /></feMerge>
        </filter>
      </defs>
      <g filter={`url(#${id})`}>{dots.map((d, n) => <circle key={n} cx={d.x} cy={d.y} r={+d.r.toFixed(2)} fill={d.c} />)}</g>
      <g fill="#FFD0C4">{dots.map((d, n) => <circle key={n} cx={d.x} cy={d.y} r={+(d.r * 0.42).toFixed(2)} opacity={+(Math.max(0.06, d.k) * 0.5).toFixed(2)} />)}</g>
    </svg>
  );
}
