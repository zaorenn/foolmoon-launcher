// The calculation page (views/sheet.tsx) and the graph of a function typed into the search bar (graph.tsx): what a line comes to, and
// where a curve runs. No page in here, so all of it is tried by tests/sheet.test.ts.
import { calc } from './calc';
import { convert } from './convert';

type Lang = 'tr' | 'en';
/** What stands beside a line. `pending`: an exchange rate that is still on its way. */
export type Line = { value: number | null; unit: string; text?: string; pending?: boolean };

const MONEY: [RegExp, string][] = [[/₺|(?<![\p{L}])(?:tl|try|lira)(?![\p{L}])/giu, '₺'], [/\$|(?<![\p{L}])usd(?![\p{L}])/giu, '$'], [/€|(?<![\p{L}])eur(?![\p{L}])/giu, '€'], [/£|(?<![\p{L}])gbp(?![\p{L}])/giu, '£']];
const SUM = ['toplam', 'total', 'sum'], MEAN = ['ortalama', 'ort', 'average', 'avg', 'mean'], LAST = ['önceki', 'previous', 'prev'];
/** What a function or a constant is called is no name for a number. */
const TAKEN = new Set(['e', 'pi', 'sin', 'cos', 'tan', 'log', 'ln', 'sqrt', 'karekök', 'karekok', 'abs', 'mutlak', 'round', 'yuvarla', 'floor', 'ceil', 'of', 'yüzde', ...SUM, ...MEAN, ...LAST]);

const plain = (v: number, lang: Lang) => { const s = Math.abs(v) < 1e-9 || Math.abs(v) >= 1e21 ? String(v) : v.toFixed(10).replace(/\.?0+$/, ''); return lang === 'tr' ? s.replace('.', ',') : s; };
const word = (names: string[]) => new RegExp(`(?<![\\p{L}\\p{N}_])(?:${names.map(n => n.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})(?![\\p{L}\\p{N}_])`, 'giu');

/** A page of sums, a line at a time: `rent = 1200` keeps a number under a name, `total` adds up what stands above, up to an empty line. */
export function sheet(text: string, lang: Lang): Line[] {
  const names = new Map<string, Line>();
  const low = (s: string) => s.toLocaleLowerCase(lang === 'tr' ? 'tr-TR' : 'en-US');
  let block: Line[] = [], last: Line | null = null;
  const none: Line = { value: null, unit: '' };
  const one = (l: Line[]) => { const u = new Set(l.map(x => x.unit)); return u.size === 1 ? [...u][0] : ''; };

  const worth = (src: string): Line => {
    const e = src.trim();
    if (!e || /^\d{1,4}([-/.])\d{1,2}\1\d{1,4}$/.test(e)) return none;
    const used: Line[] = [];
    let s = low(e);
    const put = (re: RegExp, l: Line | null) => { s = s.replace(re, t => { if (!l || l.value === null) return t; used.push(l); return `(${plain(l.value, lang)})`; }); };
    // the longest name first: "rent march" before "rent"
    for (const n of [...names.keys()].sort((a, b) => b.length - a.length)) put(word([n]), names.get(n)!);
    const sum = block.reduce((a, l) => a + l.value!, 0);
    put(word(SUM), block.length ? { value: sum, unit: one(block) } : null);
    put(word(MEAN), block.length ? { value: sum / block.length, unit: one(block) } : null);
    put(word(LAST), last);
    const units = new Set(used.map(l => l.unit).filter(Boolean));
    let bare = s, marks = 0;
    for (const [re, u] of MONEY) bare = bare.replace(re, () => { units.add(u); marks++; return ''; });
    const v = calc(bare, lang) ?? calc(`1*(${bare})`, lang);
    if (v !== null) {
      // money times money and money by money are no money
      const many = used.filter(l => l.unit).length + marks > 1 && /[*/^×÷]/.test(bare);
      if (units.size > 1) return none;
      return { value: v, unit: many ? '' : [...units][0] ?? '' };
    }
    const c = convert(used.length ? s.replace(/[()]/g, '') : e, lang);
    return !c ? none : c.kind === 'time' ? { value: null, unit: '', text: c.unit } : { value: c.value, unit: c.unit, pending: c.pending };
  };

  return text.split('\n').map(raw => {
    const line = raw.trim();
    if (!line || line.startsWith('#') || line.startsWith('//')) { block = []; return none; }
    const named = /^([\p{L}_][\p{L}\p{N}_ ]{0,39}?)\s*[=:]\s*(.+)$/u.exec(line);
    const got = worth(named ? named[2] : line);
    if (got.value !== null) {
      // a sum of what stands above is not added to it once more
      const sums = new RegExp(`^(?:${[...SUM, ...MEAN].join('|')})$`, 'iu').test(low((named ? named[2] : line).trim()));
      if (!sums) block.push(got);
      last = got;
      if (named && !TAKEN.has(low(named[1]))) names.set(low(named[1]), got);
    }
    return got;
  });
}

/* ---------- the graph ---------- */

/** "y = x^2", "f(x) = sin x": what stands right of it. */
export const graphOf = (q: string) => /^(?:y|f\s*\(\s*x\s*\))\s*=\s*(.{1,120})$/i.exec(q.trim())?.[1].trim() ?? null;

/** The value of a function of x, null where it has none; null for all of it when it cannot be read. */
export function curve(src: string): ((x: number) => number | null) | null {
  const s = src.toLowerCase().replace(/(\d),(\d)/g, '$1.$2');
  const at = (x: number) => calc(s.replace(/(?<![\p{L}])x(?![\p{L}])/gu, `(${x.toFixed(9)})`).replace(/\s+/g, ''), 'en') ?? calc(`1*(${s.replace(/(?<![\p{L}])x(?![\p{L}])/gu, `(${x.toFixed(9)})`).replace(/\s+/g, '')})`, 'en');
  // (1/x has no value at 0, and ln x none below it)
  return [1.37, -1.37, 0.41, 30.3].some(x => at(x) !== null) ? at : null;
}

/** How much of x is shown at first: a turn to both sides where an angle is asked for, which is in degrees here. */
export const spanOf = (src: string) => (/sin|cos|tan/i.test(src) ? 360 : 10);

export type Plot = { pts: ([number, number] | null)[]; lo: number; hi: number };
/** The curve between two x, and the height that shows it: what shoots off at an edge of 1/x does not flatten the rest. */
export function plot(f: (x: number) => number | null, from: number, to: number, n = 240): Plot {
  const pts: Plot['pts'] = Array.from({ length: n + 1 }, (_, i) => { const x = from + ((to - from) * i) / n, y = f(x); return y === null || !Number.isFinite(y) ? null : [x, y]; });
  const ys = pts.flatMap(p => (p ? [p[1]] : [])).sort((a, b) => a - b);
  if (!ys.length) return { pts, lo: -1, hi: 1 };
  let [lo, hi] = [ys[0], ys[ys.length - 1]];
  const [a, b] = [ys[Math.floor(ys.length * 0.06)], ys[Math.ceil(ys.length * 0.94) - 1]];
  if (hi - lo > (b - a) * 8 && b > a) [lo, hi] = [a - (b - a) * 0.3, b + (b - a) * 0.3];
  const pad = hi > lo ? (hi - lo) * 0.08 : Math.abs(hi) * 0.5 || 1;
  [lo, hi] = [lo - pad, hi + pad];
  // where the curve jumps from the one end to the other there is a gap, not a line
  for (let i = 1; i < pts.length; i++) { const p = pts[i - 1], q = pts[i]; if (p && q && ((p[1] > hi && q[1] < lo) || (p[1] < lo && q[1] > hi))) pts[i - 1] = null; }
  return { pts, lo, hi };
}

/** Round numbers between two ends, about `n` of them. */
export function ticks(from: number, to: number, n = 5): number[] {
  const raw = (to - from) / n, p = 10 ** Math.floor(Math.log10(raw)), step = [1, 2, 5, 10].map(m => m * p).find(s => s >= raw)!;
  return Array.from({ length: Math.floor(to / step) - Math.ceil(from / step) + 1 }, (_, i) => +((Math.ceil(from / step) + i) * step).toPrecision(12));
}
