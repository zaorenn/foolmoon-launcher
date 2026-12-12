import { PHASES } from '../i18n/ui/moon';

const SYN = 29.530588853;
const REF = Date.UTC(2000, 0, 6, 18, 14);
export const phase = () => ((((Date.now() - REF) / 864e5 / SYN) % 1) + 1) % 1;
export const lit = (p: number) => (1 - Math.cos(2 * Math.PI * p)) / 2;
export function litPath(p: number, cx: number, cy: number, r: number) {
  const k = Math.cos(2 * Math.PI * p), rx = Math.abs(k) * r, wax = p < 0.5;
  const ls = wax ? 1 : 0, ts = wax ? (k > 0 ? 0 : 1) : (k > 0 ? 1 : 0);
  return `M${cx} ${cy - r}A${r} ${r} 0 0 ${ls} ${cx} ${cy + r}A${rx} ${r} 0 0 ${ts} ${cx} ${cy - r}Z`;
}
export function Moon({ p = phase(), size = 18, dark = 'rgba(255,255,255,.13)', light = 'var(--acc2)' }: { p?: number; size?: number; dark?: string; light?: string }) {
  const pp = p < 0.03 || p > 0.97 ? 0.06 : p;
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
      <circle cx="12" cy="12" r="8.5" fill={dark} />
      <path d={litPath(pp, 12, 12, 8.5)} fill={light} />
    </svg>
  );
}
export const phaseName = (lang: 'tr' | 'en', p = phase()) => PHASES[lang][Math.round(p * 8) % 8];
