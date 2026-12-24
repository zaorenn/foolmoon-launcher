// How a voice and a poll are written into a gift's code (crates/mooncall/src/side.rs), and read again.

/** No longer than this: a minute fits one message, whatever the way to the friend. */
export const LONGEST = 60;
const BARS = 40;


/** A loudness for each bar, from however many were measured, as letters. Pure. */
export function bars(levels: number[], n = BARS): string {
  const most = Math.max(0.02, ...levels);
  return Array.from({ length: n }, (_, i) => {
    const a = Math.floor((i * levels.length) / n), part = levels.slice(a, Math.max(a + 1, Math.floor(((i + 1) * levels.length) / n)));
    return Math.min(35, Math.round((Math.max(0, ...part) / most) * 35)).toString(36);
  }).join('');
}
/** What a voice's code says; null when it is none. Pure. */
export function heard(code: string): { secs: number; bars: number[]; sound: string } | null {
  const m = /^(\d{1,3})\.([0-9a-z]{1,80})\.([A-Za-z0-9+/]+={0,2})$/.exec(code);
  return m && Number(m[1]) <= LONGEST + 5 ? { secs: Number(m[1]), bars: [...m[2]].map(c => parseInt(c, 36) / 35), sound: m[3] } : null;
}

export const MOST = 10;
export const SIGNS = '①②③④⑤⑥⑦⑧⑨⑩';
export const line = (s: string) => s.replace(/\s+/g, ' ').trim().slice(0, 60);

export const packed = (answers: string[]) => encodeURIComponent(answers.map(line).filter(Boolean).slice(0, MOST).join('\n'));
/** The answers in a poll's code; none when it is broken. Pure. */
export function answers(code: string): string[] {
  try { const l = decodeURIComponent(code).split('\n').map(line).filter(Boolean).slice(0, MOST); return l.length > 1 ? l : []; } catch { return []; }
}
/** Who chose each answer. Pure. */
export const votes = (n: number, react: Record<string, string> = {}) => Array.from({ length: n }, (_, i) => Object.keys(react).filter(id => react[id] === SIGNS[i]));
