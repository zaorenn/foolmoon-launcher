import { useId, useMemo } from 'react';
import { phasePath } from './drop';
import { BANDS, EYES_OPEN, eyeCut, moonDots } from './halftone';

/** Matte red: black at the rim, deep red in the middle, no highlight. */
export const MATTE: [number, string][] = [[0, '#B8262D'], [0.55, '#82161B'], [1, '#1A0406']];

/**
 * The FoolMoon mark: the blood moon over dark water, in matte red. Its lower half breaks into thin shimmering
 * slices, each nudged sideways like moonlight on waves. It reads at 14 px.
 * With `phase` (0 new, 1 full) only that part of the moon is lit, the rest stays a faint shadow.
 */
export function Logo({ size = 32, split = 1, phase }: { size?: number; split?: number; phase?: number }) {
  const id = useId().replace(/:/g, '');
  return (
    <svg className="logo" viewBox="0 0 32 32" width={size} height={size} aria-hidden="true">
      <defs>
        <radialGradient id={id + 'g'} cx="16" cy="16" r="13.5" gradientUnits="userSpaceOnUse">
          {MATTE.map(([o, c]) => <stop key={o} offset={o} stopColor={c} />)}
        </radialGradient>
        {BANDS.map(([a, b], n) => {
          // with split < 1 the cuts close and the slices line up again, back into one disc
          const top = n ? a - (a - BANDS[n - 1][1]) * (1 - split) : a;
          return <clipPath key={n} id={id + 'c' + n}><rect x="-4" y={top} width="40" height={b - top} /></clipPath>;
        })}
      </defs>
      {BANDS.map(([, , dx], n) => (
        <g key={n} clipPath={`url(#${id}c${n})`}>
          {phase === undefined ? <circle cx={16 + dx * split} cy="16" r="13.5" fill={`url(#${id}g)`} /> : <>
            <circle cx={16 + dx * split} cy="16" r="13.5" fill={`url(#${id}g)`} opacity=".14" />
            <path d={phasePath(phase, 13.5)} transform={`translate(${16 + dx * split} 16)`} fill={`url(#${id}g)`} />
          </>}
        </g>
      ))}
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
