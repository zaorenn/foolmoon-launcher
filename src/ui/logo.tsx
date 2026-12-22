import { useId, useMemo } from 'react';
import { EYES_OPEN, eyeCut, moonDots } from './halftone';

/**
 * The FoolMoon mark (Tutulma Yoldaşı): a rising eclipsed obsidian moon with a vivid Blood Moon
 * corona, luminous companion eyes, an orbital sweep ending in a crisp four-pointed command spark,
 * and a sleek Notch horizon bar. High-contrast across both dark and light surfaces.
 */
export function Logo({ size = 32 }: { size?: number }) {
  const id = useId().replace(/:/g, '');
  return (
    <svg className="logo" viewBox="0 0 128 128" width={size} height={size} fill="none" aria-hidden="true">
      <defs>
        <linearGradient id={`${id}-cor`} x1="28" y1="18" x2="98" y2="86" gradientUnits="userSpaceOnUse">
          <stop stopColor="#FF8A78" />
          <stop offset="0.52" stopColor="#DB3036" />
          <stop offset="1" stopColor="#870F1C" />
        </linearGradient>
        <linearGradient id={`${id}-orb`} x1="16" y1="74" x2="108" y2="26" gradientUnits="userSpaceOnUse">
          <stop stopColor="#870F1C" />
          <stop offset="0.55" stopColor="#DB3036" />
          <stop offset="1" stopColor="#FF5A52" />
        </linearGradient>
        <clipPath id={`${id}-above`}>
          <rect x="0" y="0" width="128" height="80" />
        </clipPath>
      </defs>
      <path d="M104 34C92 22 52 34 28 54C16 64 12 72 15 77" stroke="#870F1C" strokeWidth="3.8" strokeLinecap="round" opacity="0.62" />
      <g clipPath={`url(#${id}-above)`}>
        <circle cx="64" cy="60" r="35" fill={`url(#${id}-cor)`} />
        <circle cx="60" cy="63" r="30.5" fill="#161114" stroke="#FF7A68" strokeWidth="2" strokeOpacity="0.9" />
        <rect x="46.75" y="52" width="5.5" height="12" rx="2.75" fill="#FFF3F0" />
        <rect x="65.75" y="52" width="5.5" height="12" rx="2.75" fill="#FFF3F0" />
      </g>
      <path d="M15 77C26 86 68 72 95 50C102 44 106 39 104 34" stroke={`url(#${id}-orb)`} strokeWidth="4.4" strokeLinecap="round" />
      <path d="M98 14C99.9 23.2 102.8 26.1 112 28C102.8 29.9 99.9 32.8 98 42C96.1 32.8 93.2 29.9 84 28C93.2 26.1 96.1 23.2 98 14Z" fill="#FF5A52" />
      <rect x="16" y="76" width="96" height="26" rx="13" fill="#1A1417" stroke="#FF5A52" strokeOpacity="0.52" strokeWidth="1.6" />
      <rect x="45.76" y="86.2" width="36.48" height="5.6" rx="2.8" fill="#E5343C" />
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
