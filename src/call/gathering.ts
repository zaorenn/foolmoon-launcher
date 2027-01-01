// What the companions of a call do together: one of them walks somewhere, or goes over to another and the two greet each other.
// Everybody sees their own course of it; only who is there comes from the others.
import type { Trick } from '../pet/made';

/** `x`: where it stands on the bar, 0 to 1. `to`: whom it went to. */
export type Spot = { x: number; dir: 1 | -1; walks: boolean; trick: Trick | ''; to?: string };
export type Spots = Record<string, Spot>;
/** How near two stand when they greet, of the bar's width; nobody stands nearer than this to another. */
export const NEAR = 0.17;
const HELLO: Trick[] = ['love', 'wave', 'cheer', 'dance', 'spin', 'shy'], ALONE: Trick[] = ['stretch', 'peek', 'sneeze', 'read', 'eat', 'sing'];

/** Everybody who is there, spread over the bar; who was there stays where they stood. */
export function gathered(was: Spots, ids: string[]): Spots {
  return Object.fromEntries(ids.map((id, i) => [id, was[id] ?? { x: (i + 1) / (ids.length + 1), dir: 1, walks: false, trick: '' }]));
}
const free = (s: Spots, me: string, x: number) => x >= 0.05 && x <= 0.95 && Object.entries(s).every(([id, o]) => id === me || Math.abs(o.x - x) >= NEAR - 1e-6);

/** The next thing that happens: one sets off. `met` is what follows when it has arrived. */
export function next(s: Spots, rnd: () => number = Math.random): Spots {
  const ids = Object.keys(s), one = <T,>(l: T[]) => l[Math.floor(rnd() * l.length)];
  const still = Object.fromEntries(ids.map(id => [id, { ...s[id], walks: false, trick: '' as const, to: undefined }])) as Spots;
  if (!ids.length) return still;
  const me = one(ids), others = ids.filter(id => id !== me);
  const go = (x: number, to?: string): Spots => ({ ...still, [me]: { x, dir: x >= s[me].x ? 1 : -1, walks: Math.abs(x - s[me].x) > 0.01, trick: '', to } });
  if (others.length && rnd() < 0.5) {
    const to = one(others), side = s[me].x < s[to].x ? -1 : 1;
    for (const d of [side, -side]) if (free(s, me, s[to].x + d * NEAR)) return go(s[to].x + d * NEAR, to);
  }
  if (rnd() < 0.4) return { ...still, [me]: { ...still[me], trick: one(ALONE) } };
  for (let i = 0; i < 8; i++) { const x = 0.05 + rnd() * 0.9; if (free(s, me, x)) return go(x); }
  return still;
}
/** It has arrived: with whom it went to, it turns to them and both are glad. */
export function met(s: Spots, rnd: () => number = Math.random): Spots {
  const out = Object.fromEntries(Object.entries(s).map(([id, o]) => [id, { ...o, walks: false }])) as Spots;
  for (const [id, o] of Object.entries(s)) if (o.to && s[o.to]) {
    const trick = HELLO[Math.floor(rnd() * HELLO.length)], dir = s[o.to].x >= o.x ? 1 : -1;
    out[id] = { ...out[id], dir, trick }; out[o.to] = { ...out[o.to], dir: -dir as 1 | -1, trick };
  }
  return out;
}
