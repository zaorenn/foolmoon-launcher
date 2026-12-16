/** The generated parts of tokens.css (see scripts/tokens.mjs). */
import { cssVars, resolve } from './material';

const n3 = (v: number) => String(+v.toFixed(3));

/** A weight on a spring let go at 0 and drawn to 1: it passes the mark once, a little, and settles. */
export function spring(damping = 0.62, turns = 1.25, points = 28): string {
  const w = 2 * Math.PI * turns, wd = w * Math.sqrt(1 - damping * damping);
  const at = (t: number) => 1 - Math.exp(-damping * w * t) * (Math.cos(wd * t) + (damping * w / wd) * Math.sin(wd * t));
  return `linear(${Array.from({ length: points + 1 }, (_, i) => n3(i === points ? 1 : at(i / points))).join(',')})`;
}

/**
 * There and back, for things that move as long as something goes on. Drawn at `n` held steps rather
 * than at every refresh of the screen: on a 180 Hz screen the same pulse drawn smoothly took six
 * times the processor time, and nobody sees the difference on a dot of 8 px.
 */
export function beat(n: number): string {
  const at = (k: number) => (1 - Math.cos(2 * Math.PI * k)) / 2;
  return `linear(${Array.from({ length: n }, (_, i) => `${n3(at((i + 0.5) / n))} ${+(i / n * 100).toFixed(1)}% ${+((i + 1) / n * 100).toFixed(1)}%`).join(',')})`;
}

export function blocks(): Record<string, string> {
  const vars = cssVars(resolve({ base: 'blood', material: 'moonstone' }));
  return {
    moonstone: Object.entries(vars).map(([k, v]) => `  ${k}:${v};`).join('\n'),
    curves: `  --spring:${spring()};\n  --beat:${beat(22)};--beat-slow:${beat(40)};`,
  };
}
