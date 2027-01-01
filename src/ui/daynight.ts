// One look for the day and another for the night. The notch, which is always there, changes them over at
// sunrise and sunset or at the hours chosen (notch/daynight.ts); a look
// changed by day belongs to the day, one changed by night to the night.
import { invoke } from '@tauri-apps/api/core';
import { applyTheme, choice, getLook, keepPack, pref, readTheme, setLook, themePack, type Look, type PackColors } from './look';
import { resolve } from './material';

export type Phase = 'day' | 'night';
const KEYS = ['accent', 'material', 'stone', 'finish', 'notch', 'notchColor', 'notchEdge', 'notchGlow', 'notchPattern'] as const;
export type Slot = { theme: string; pack: PackColors | null; look: Partial<Look> };
export type DayNight = {
  on: boolean;
  by: 'sun' | 'hours';
  /** When the day begins and ends, for `hours` and while the sun's times are not known. */
  from: string;
  to: string;
  /** Windows' own light and dark go along. */
  windows: boolean;
  day: Slot | null;
  night: Slot | null;
  /** Which one is on, and what it was outside when that was last looked at: one tried by hand stays until it changes. */
  worn: Phase;
  seen: Phase;
};
export type Sun = { date: string; up: string; down: string };

const OFF: DayNight = { on: false, by: 'sun', from: '07:00', to: '19:00', windows: false, day: null, night: null, worn: 'day', seen: 'day' };
export const parse = (raw: string): DayNight => { try { return { ...OFF, ...JSON.parse(raw || '{}') }; } catch { return OFF; } };
export const read = () => parse(pref.get('daynight', ''));
export const write = (d: DayNight) => pref.set('daynight', JSON.stringify(d));

export const dateOf = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
const mins = (s: string) => { const m = /^(\d{1,2}):(\d{2})$/.exec(s); return m ? +m[1] * 60 + +m[2] : NaN; };

/** Sunrise and sunset as last heard with the weather. A few days old they are still right to minutes. */
export const sun = (): Sun | null => { try { const s = JSON.parse(localStorage.getItem('fm.sun') || 'null'); return s && mins(s.up) < mins(s.down) ? s : null; } catch { return null; } };
/** "2026-12-22T08:14" twice, from the forecast. */
export function keepSun(times: unknown, now = new Date()) {
  const [up, down] = Array.isArray(times) ? times.map(t => String(t ?? '').slice(11, 16)) : [];
  if (up && down && mins(up) < mins(down)) localStorage.setItem('fm.sun', JSON.stringify({ date: dateOf(now), up, down } satisfies Sun));
}

/** When the day begins and ends now, as "07:00". */
export const hours = (d: DayNight, s: Sun | null): [string, string] => (d.by === 'sun' && s ? [s.up, s.down] : [d.from, d.to]);

export function phaseAt(now: Date, d: DayNight, s: Sun | null): Phase {
  const [a, b] = hours(d, s).map(mins), t = now.getHours() * 60 + now.getMinutes();
  if (Number.isNaN(a) || Number.isNaN(b) || a === b) return t >= 420 && t < 1140 ? 'day' : 'night';
  // somebody's day may go past midnight: 10:00 to 02:00
  return (a < b ? t >= a && t < b : t >= a || t < b) ? 'day' : 'night';
}

/** Seconds until the day's other look is due. */
export function nextLook(now: Date, d = read(), s = sun()): number | null {
  if (!d.on) return null;
  const was = phaseAt(now, d, s), t = now.getHours() * 60 + now.getMinutes();
  const at = hours(d, s).map(h => { const [a, b] = h.split(':').map(Number); return ((a * 60 + b - t + 1439) % 1440) + 1; }).filter(m => phaseAt(new Date(now.getTime() + m * 60_000), d, s) !== was);
  return at.length ? Math.min(...at) * 60 - now.getSeconds() : null;
}

export const slotNow = (): Slot => {
  const l = getLook(), theme = pref.get('theme', 'blood');
  return { theme, pack: theme.startsWith('pack:') ? themePack() : null, look: Object.fromEntries(KEYS.map(k => [k, l[k]])) as Partial<Look> };
};
/** What a slot looks like, for drawing it small. */
export const slotLook = (s: Slot) => resolve(choice({ ...getLook(), ...s.look }, readTheme(s.theme, s.pack)));
export const isLight = (s: Slot) => slotLook(s).tokens.light;

/** The other half of the day for somebody who has chosen only one look: the same colour, on pale or on dark stone. */
export const other = (s: Slot, to: Phase): Slot => ({
  ...s,
  look: to === 'night'
    ? { ...s.look, material: 'moonstone', stone: '', finish: {}, notchColor: '', notch: s.look.notch === 'card' || s.look.notch === 'paper' ? 'pill' : s.look.notch }
    : { ...s.look, material: 'ceramic', stone: '', finish: {}, notchColor: '', notch: s.look.notch === 'pill' ? 'card' : s.look.notch },
});

function wear(s: Slot) {
  if (s.pack) keepPack(s.pack);
  applyTheme(s.theme);
  pref.set('theme', s.theme);
  setLook({ ...getLook(), ...s.look });
}

/** The look that belongs to a desk that was set up (src-tauri/src/desks.rs); null puts back the one from before it. */
export function dress(s: Slot | null) {
  const kept = pref.get('scene.before', '');
  if (s) { if (!kept) pref.set('scene.before', JSON.stringify(slotNow())); wear(s); return; }
  if (!kept) return;
  pref.set('scene.before', '');
  try { wear(JSON.parse(kept)); } catch { /* the look stays as it is */ }
}

/** Changes over to `p`; what is on now is kept as the other's. */
export function change(d: DayNight, p: Phase): DayNight {
  const n: DayNight = d.worn === p ? d : { ...d, [d.worn]: slotNow(), worn: p };
  write(n);
  const s = n[p];
  if (s && d.worn !== p) wear(s);
  if (n.windows) invoke('system_dark', { dark: p === 'night' }).catch(() => {});
  return n;
}

/** Switched on: the look on now is the day's if it is a light one, else the night's, and the one for this hour is put on. */
export function begin(d: DayNight, now = new Date()): DayNight {
  const cur = slotNow(), light = isLight(cur), mine: Phase = light ? 'day' : 'night', p = phaseAt(now, d, sun());
  const n: DayNight = { ...d, on: true, seen: p, worn: mine, day: light ? cur : d.day ?? other(cur, 'day'), night: light ? d.night ?? other(cur, 'night') : cur };
  return change(n, p);
}

/** Looked at once a minute: changes over when the day turned to night outside, or back. */
export function look(now = new Date()) {
  const d = read();
  if (!d.on) return;
  const p = phaseAt(now, d, sun());
  if (p === d.seen) return;
  change({ ...d, seen: p }, p);
}
