import { useId, useMemo } from 'react';
import { EYES_OPEN, eyeCut, moonDots } from './halftone';

/**
 * The FoolMoon mark: a lens with the full moon in it, the sign of the app icon (scripts/icons.mjs) without
 * its tile. The lens is ink, so it stands on light and on dark; the moon is the one red thing. Reads at 14 px.
 */
export function Logo({ size = 32 }: { size?: number }) {
  const id = useId().replace(/:/g, '');
  return (
    <svg className="logo" viewBox="0 0 32 32" width={size} height={size} aria-hidden="true">
      <defs><linearGradient id={id} x1=".15" y1="0" x2=".85" y2="1"><stop stopColor="#FF5149" /><stop offset="1" stopColor="#B80F1B" /></linearGradient></defs>
      <g fill="none" stroke="currentColor" strokeLinecap="round"><circle cx="14" cy="14" r="10.4" strokeWidth="2.8" /><path d="M22 22l6 6" strokeWidth="4.2" /></g>
      <circle cx="14" cy="14" r="5.9" fill={`url(#${id})`} />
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
