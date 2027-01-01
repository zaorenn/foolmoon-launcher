import { loose } from '../ui/text';

/**
 * How well a name answers what was typed, and which of its letters did.
 *
 * A name is made ready once (`keyed`) and kept, so a keystroke only compares: no folding, no
 * regular expressions and no splitting per app per letter. What counts, best first: the whole
 * name, its start, a word of it, its words in any order, its initials, letters inside it, and,
 * only when none of those found anything, a slip of the fingers ("dsicord", "spotfy", "chorme").
 * Turkish and English letters compare the same way throughout (see ui/text.ts).
 */

type Word = { w: string; at: number; /** starts after a space or the like, not at a capital inside a word */ full: boolean };
export type Key = {
  /** The name folded for comparing. */
  n: string;
  /** Where each letter of `n` stands in the name itself; one more at the end for the name's length. */
  from: number[];
  ws: Word[];
  /** Initials of the words alone, and with the capitals inside them ("PowerPoint" is p and pp). */
  ini: string;
  caps: string;
};
export type Range = [number, number];
/** `at`: the letters matched, as ranges in `Key.n`. */
export type Match = { s: number; at: Range[] };

const GAP = /[\s\-_.,:;()[\]{}&+/\\|'’"“”]/;
const UPPER = /\p{Lu}/u;
const LOWER = /[\p{Ll}\p{N}]/u;

const kept = new Map<string, Key>();

/** A name made ready for searching, kept for the next keystroke. */
export function keyed(name: string): Key {
  const had = kept.get(name);
  if (had) return had;
  let n = '';
  const from: number[] = [];
  const starts: { at: number; full: boolean }[] = [];
  const chars = [...name];
  let pos = 0;
  let gap = true;
  chars.forEach((c, i) => {
    const isGap = GAP.test(c);
    if (!isGap) {
      const prev = chars[i - 1] ?? '', next = chars[i + 1] ?? '';
      // "PowerPoint" at the P, "MSEdge" at the E
      const hump = !gap && UPPER.test(c) && (LOWER.test(prev) || (UPPER.test(prev) && /\p{Ll}/u.test(next)));
      if (gap || hump) starts.push({ at: n.length, full: gap });
    }
    gap = isGap;
    // counted in UTF-16 units, as string indexes are: an emoji is two of them
    const f = loose(c);
    n += f;
    for (let u = 0; u < f.length; u++) from.push(pos);
    pos += c.length;
  });
  from.push(name.length);
  const ws = starts.flatMap(({ at, full }) => {
    let end = at;
    while (end < n.length && !GAP.test(n[end])) end++;
    return end > at ? [{ w: n.slice(at, end), at, full }] : [];
  });
  const key = { n, from, ws, ini: ws.filter(x => x.full).map(x => x.w[0]).join(''), caps: ws.map(x => x.w[0]).join('') };
  // names change when an app is renamed or a note is edited; the old ones are not kept for good
  if (kept.size > 8000) kept.clear();
  kept.set(name, key);
  return key;
}

/**
 * "vs code", "studio code": each word typed starts a word of the name, or is the initials of
 * words next to each other, in order.
 */
function inOrder(ws: Word[], parts: string[]): Range[] | null {
  const out: Range[] = [];
  let i = 0;
  for (const p of parts) {
    let j = i;
    for (; j < ws.length; j++) {
      if (ws[j].w.startsWith(p)) { out.push([ws[j].at, ws[j].at + p.length]); i = j + 1; break; }
      if (p.length >= 2 && j + p.length <= ws.length && ws.slice(j, j + p.length).every((x, k) => x.w[0] === p[k])) {
        ws.slice(j, j + p.length).forEach(x => out.push([x.at, x.at + 1]));
        i = j + p.length;
        break;
      }
    }
    if (j >= ws.length) return null;
  }
  return out;
}

/** "code studio": every word typed starts a word of its own, whatever the order. */
function anyOrder(ws: Word[], parts: string[]): Range[] | null {
  const left = ws.filter(x => x.full);
  const out: Range[] = [];
  // the longest first, so "s studio" does not spend "Studio" on the "s"
  for (const p of [...parts].sort((a, b) => b.length - a.length)) {
    const i = left.findIndex(x => x.w.startsWith(p));
    if (i < 0) return null;
    out.push([left[i].at, left[i].at + p.length]);
    left.splice(i, 1);
  }
  return out.sort((a, b) => a[0] - b[0]);
}

/** What the name says as it was typed. `q` is folded already (`loose`) and trimmed. */
export function match(k: Key, q: string): Match | null {
  const { n, ws } = k;
  if (!q || !n) return null;
  // how much of the name was typed: "word" is Word before WordPad. One letter says nothing yet, so
  // the list keeps its own order until the second
  const cover = q.length < 2 ? 0 : Math.min(1, q.length / n.length) * 0.5;
  if (n === q) return { s: 5, at: [[0, n.length]] };
  if (n.startsWith(q)) return { s: 4 + cover, at: [[0, q.length]] };
  // the start of a word, with the rest typed after it: "studio code", "point" in PowerPoint
  let cap: Word | null = null;
  for (const x of ws) {
    if (!n.startsWith(q, x.at)) continue;
    if (x.full) return { s: 3 + cover, at: [[x.at, x.at + q.length]] };
    cap ??= x;
  }
  if (q.length < 2) return null;
  if (cap) return { s: 2.8 + cover * 0.4, at: [[cap.at, cap.at + q.length]] };
  if (/\s/.test(q)) {
    const parts = q.split(/\s+/).filter(Boolean);
    const line = inOrder(ws, parts);
    if (line) return { s: 2.6 + cover * 0.4, at: line };
    const any = anyOrder(ws, parts);
    return any ? { s: 2.2 + cover * 0.4, at: any } : null;
  }
  const initials = (full: boolean): Range[] => {
    const heads = full ? ws.filter(x => x.full) : ws;
    return heads.slice(0, q.length).map(x => [x.at, x.at + 1]);
  };
  if (k.ini === q) return { s: 2.7, at: initials(true) };
  if (k.caps === q) return { s: 2.65, at: initials(false) };
  const i = n.indexOf(q);
  if (i >= 0) return { s: 2 + cover * 0.6, at: [[i, i + q.length]] };
  if (k.ini.startsWith(q)) return { s: 1.8, at: initials(true) };
  if (k.caps.startsWith(q)) return { s: 1.7, at: initials(false) };
  return null;
}

/**
 * The word typed against the start of `w`: letters wrong, left out, put in or swapped with the
 * next one each count as one slip, up to `max`. The letters that do agree come back as places
 * in `w`.
 */
function slips(w: string, q: string, max: number): { d: number; at: number[] } | null {
  const m = q.length, lim = Math.min(w.length, m + max);
  if (lim < m - max) return null;
  const D = Array.from({ length: m + 1 }, (_, i) => { const r = new Array<number>(lim + 1).fill(0); r[0] = i; return r; });
  for (let j = 0; j <= lim; j++) D[0][j] = j;
  for (let i = 1; i <= m; i++) {
    let low = D[i][0];
    for (let j = 1; j <= lim; j++) {
      let v = Math.min(D[i - 1][j] + 1, D[i][j - 1] + 1, D[i - 1][j - 1] + (q[i - 1] === w[j - 1] ? 0 : 1));
      if (i > 1 && j > 1 && q[i - 1] === w[j - 2] && q[i - 2] === w[j - 1]) v = Math.min(v, D[i - 2][j - 2] + 1);
      D[i][j] = v;
      if (v < low) low = v;
    }
    // a swap reaches back two rows, so one row past the limit is not the end yet
    if (low > max + 1) return null;
  }
  // the closest start of the word, the longest of equals: "spotfy" reaches the end of "spotify"
  let j = 0;
  for (let x = 1; x <= lim; x++) if (D[m][x] <= D[m][j]) j = x;
  const d = D[m][j];
  if (d > max) return null;
  const at: number[] = [];
  let i = m;
  while (i > 0 && j > 0) {
    if (q[i - 1] === w[j - 1] && D[i][j] === D[i - 1][j - 1]) { at.push(j - 1); i--; j--; }
    else if (i > 1 && j > 1 && q[i - 1] === w[j - 2] && q[i - 2] === w[j - 1] && D[i][j] === D[i - 2][j - 2] + 1) { at.push(j - 1, j - 2); i -= 2; j -= 2; }
    else if (D[i][j] === D[i - 1][j - 1] + 1) { i--; j--; }
    else if (D[i][j] === D[i][j - 1] + 1) j--;
    else i--;
  }
  return { d, at: at.reverse() };
}

/** Letters left out of a longer word: "phtoshp". In order, and most of the word is there. */
function missing(w: string, q: string): number[] | null {
  if (w[0] !== q[0] || q.length < w.length * 0.7) return null;
  const at: number[] = [];
  for (let i = 0; i < w.length && at.length < q.length; i++) if (w[i] === q[at.length]) at.push(i);
  return at.length === q.length ? at : null;
}

const joined = (at: number[], off: number): Range[] => {
  const out: Range[] = [];
  for (const i of at) {
    const last = out[out.length - 1];
    if (last && last[1] === off + i) last[1]++;
    else out.push([off + i, off + i + 1]);
  }
  return out;
};

/** One word typed, against the words of the name; four letters are the fewest to guess from. */
function guessWord(ws: Word[], q: string): { d: number; w: Word; at: Range[] } | null {
  if (q.length < 4) return null;
  const max = q.length >= 7 ? 2 : 1;
  let best: { d: number; w: Word; at: Range[] } | null = null;
  for (const x of ws) {
    // the first letter is the one people get right, or swap with the second
    if (x.w[0] !== q[0] && !(x.w[0] === q[1] && x.w[1] === q[0])) continue;
    const r = slips(x.w, q, max);
    if (r && (!best || r.d < best.d)) best = { d: r.d, w: x, at: joined(r.at, x.at) };
    if (!r && !best) {
      const m = missing(x.w, q);
      if (m) best = { d: max + 1, w: x, at: joined(m, x.at) };
    }
  }
  return best;
}

/** What the name may have meant: for when nothing says it as typed. Always under 1.5. */
export function guess(k: Key, q: string): Match | null {
  const parts = q.split(/\s+/).filter(Boolean);
  let left = k.ws;
  let d = 0;
  const at: Range[] = [];
  for (const p of parts) {
    const word = left.find(x => x.w.startsWith(p));
    const g = word ? { d: 0, w: word, at: [[word.at, word.at + p.length] as Range] } : guessWord(left, p);
    if (!g) return null;
    d += g.d;
    at.push(...g.at);
    left = left.filter(x => x !== g.w);
  }
  if (!at.length) return null;
  return { s: Math.max(0.3, 1.2 - d * 0.2) + Math.min(1, q.length / k.n.length) * 0.25, at: at.sort((a, b) => a[0] - b[0]) };
}

/** The score alone: literal matches first, a guess when `slack` allows one. */
export const score = (name: string, q: string, slack = false): number => {
  const k = keyed(name);
  return (match(k, q) ?? (slack ? guess(k, q) : null))?.s ?? 0;
};

/**
 * Another name the thing goes by, such as an app's English or file name (calc, notepad): counts
 * only from three letters on, and only when every word typed starts one of its words.
 */
export function aka(other: Key, q: string): number {
  if (q.replace(/\s/g, '').length < 3) return 0;
  return q.split(/\s+/).filter(Boolean).every(p => other.ws.some(x => x.w.startsWith(p))) ? 3.5 : 0;
}

/** Which letters of `name` the search matched, as [start, end) ranges in `name` itself. */
export function hits(name: string, q: string): Range[] {
  if (!q) return [];
  const k = keyed(name);
  const m = match(k, q) ?? guess(k, q);
  return (m?.at ?? []).map(([s, e]) => [k.from[s], e >= k.n.length ? name.length : k.from[e]]);
}

/** Literal matches as they are; guesses only when nothing was found as typed. */
export function settle<T extends { s: number; sure: boolean }>(list: T[]): T[] {
  const sure = list.some(x => x.sure);
  return (sure ? list.filter(x => x.sure) : list).sort((a, b) => b.s - a.s);
}

/**
 * What the launcher learns from being picked: things that come back under the same key. One-off
 * rows (a sum, a timer, a web search for the words typed) and anything that ends the session or
 * empties the Recycle Bin are left out, so those are never suggested by themselves.
 */
export const learnable = (key: string) =>
  /^(?:a.|l.|w-.|c-.|pg[wp]?-.|s.|f(?:[a-z]:[\\/]|\\\\))/i.test(key) && !/^sys-(?:restart|shutdown|sign-out|empty-trash)$/.test(key);

/** The actions that count as using a row; renaming, deleting or marking one does not. */
export const USES = new Set(['open', 'admin', 'paste', 'copy', 'run', 'peek', 'reveal']);
