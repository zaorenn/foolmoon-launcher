// What a pet does when nothing is asked of it. Its temper weighs the choices.
import type { Temper, Trick } from './made';

export type Doing = 'walk' | 'hop' | 'look' | 'sit' | 'yawn' | 'nap' | 'trick' | 'chat';
const WEIGHTS: Record<Temper, Record<Doing, number>> = {
  calm: { walk: 25, hop: 6, look: 18, sit: 30, yawn: 8, nap: 0, trick: 10, chat: 3 },
  playful: { walk: 30, hop: 18, look: 8, sit: 6, yawn: 2, nap: 0, trick: 30, chat: 6 },
  curious: { walk: 38, hop: 8, look: 26, sit: 6, yawn: 2, nap: 0, trick: 12, chat: 8 },
  sleepy: { walk: 12, hop: 3, look: 8, sit: 28, yawn: 20, nap: 20, trick: 8, chat: 1 },
  cheeky: { walk: 28, hop: 14, look: 10, sit: 6, yawn: 3, nap: 0, trick: 30, chat: 9 },
};
const TRICKS: Record<Temper, Trick[]> = {
  calm: ['read', 'stretch', 'eat', 'love', 'wave'], playful: ['dance', 'spin', 'flip', 'roll', 'cheer', 'wiggle'], curious: ['read', 'peek', 'work', 'wave', 'sneeze', 'eat'],
  sleepy: ['stretch', 'eat', 'sneeze', 'shy', 'love'], cheeky: ['peek', 'flip', 'sneeze', 'wiggle', 'dance', 'sing', 'shy'],
};
export function whatNext(temper: Temper, may: { walk: boolean; music: boolean }, rnd: () => number = Math.random): { doing: Doing; trick?: Trick } {
  const w = Object.entries(WEIGHTS[temper]).filter(([k]) => k !== 'walk' || may.walk) as [Doing, number][];
  let r = rnd() * w.reduce((n, [, v]) => n + v, 0);
  const doing = (w.find(([, v]) => (r -= v) < 0) ?? w[0])[0];
  if (doing !== 'trick') return { doing };
  const all: Trick[] = may.music ? ['dance', 'sing', 'wiggle'] : TRICKS[temper];
  return { doing, trick: all[Math.floor(rnd() * all.length)] };
}
/** The first day of the year, which it says something about. */
export const newYear = (d = new Date()) => d.getMonth() === 0 && d.getDate() === 1;
