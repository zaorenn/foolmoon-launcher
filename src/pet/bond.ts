// How long the pet and its owner have known each other: the first day, the days met since, and how often it was petted. Kept on this PC.
export type Bond = { since: number; days: number; last: string; pats: number };
const KEY = 'fm.bond';
export function bondOf(): Bond {
  try { return { since: Date.now(), days: 0, last: '', pats: 0, ...JSON.parse(localStorage.getItem(KEY) || '{}') }; } catch { return { since: Date.now(), days: 0, last: '', pats: 0 }; }
}
/** A day is counted once, however often one meets on it. */
export function met(b: Bond, now: Date, pat = false): Bond {
  const day = `${now.getFullYear()}-${now.getMonth() + 1}-${now.getDate()}`;
  return { ...b, pats: b.pats + (pat ? 1 : 0), days: b.days + (b.last === day ? 0 : 1), last: day };
}
export const meet = (pat = false) => { const b = met(bondOf(), new Date(), pat); localStorage.setItem(KEY, JSON.stringify(b)); return b; };
