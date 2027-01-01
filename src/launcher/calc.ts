import { num as amount } from './convert';
import { uncap } from '../ui/text';

const rad = (deg: number) => (deg * Math.PI) / 180;
/** sin 180 is 0, not 1.2e-16 */
const snap = (v: number) => (Math.abs(v) < 1e-12 ? 0 : v);

/**
 * Functions by the names people type, in both languages. Angles are in degrees, as Windows'
 * own calculator starts out. A function takes the number or the bracket right after it:
 * sqrt16+9 is 13.
 */
const FUNCS: [string[], (x: number) => number][] = [
  [['sqrt', 'karekök', 'karekok'], Math.sqrt],
  [['sin'], x => snap(Math.sin(rad(x)))],
  [['cos'], x => snap(Math.cos(rad(x)))],
  [['tan'], x => (Math.abs(Math.cos(rad(x))) < 1e-12 ? NaN : snap(Math.tan(rad(x))))],
  [['log'], Math.log10],
  [['ln'], Math.log],
  [['abs', 'mutlak'], Math.abs],
  [['round', 'yuvarla'], Math.round],
  [['floor'], Math.floor],
  [['ceil'], Math.ceil],
];
// Each function and constant stands as one character while the sum is read.
const FN = new Map<string, (x: number) => number>(FUNCS.map(([, f], n) => [String.fromCharCode(0xe000 + n), f]));
const CODE = new Map<string, string>(FUNCS.flatMap(([names], n) => names.map(w => [w, String.fromCharCode(0xe000 + n)] as [string, string])));
const PI = '';
const E = '';

const BIG: Record<'tr' | 'en', Record<string, number>> = { tr: { bin: 1e3, milyon: 1e6, milyar: 1e9 }, en: { thousand: 1e3, million: 1e6, billion: 1e9 } };
const fact = (n: number) => { let v = 1; for (let k = 2; k <= n; k++) v *= k; return v; };

/**
 * Small, safe expression evaluator for the launcher: + - * / ^ %, parentheses, ×, ÷, 0x hex, 1e3,
 * n!, π and e, and the functions above. Numbers are read as the conversions read them, in the
 * language's own way: 1,5 is one and a half, and 1,000 in English or 1.000 in Turkish is a
 * thousand, and so is 1 000. A percentage is written either side of its number: 18% or %18, as
 * Turkish writes it. "20% of 150" and "150'nin %20'si" are 30.
 */
export function calc(src: string, lang: 'tr' | 'en' = 'tr'): number | null {
  // a date, a phone number or a code is looked for, not worked out: 2024-01-01 is not 2022,
  // 555-123-4567 no sum and 12/05/2026 a day
  src = uncap(src);
  const s = src.trim();
  // a page of numbers that was pasted is no sum; reading it held the window for seconds
  if (s.length > 400) return null;
  if (/^\d+(?:-\d+)+$/.test(s) && (s.split('-').length > 2 || /-0\d/.test(s))) return null;
  if (/^\d{1,2}\/\d{1,2}\/(?:\d{2}|\d{4})$/.test(s)) return null;
  const of = /^\s*(.+?)\s*%\s*of\s+(.+?)\s*$/i.exec(src) ?? /^\s*%\s*(.+?)\s+of\s+(.+?)\s*$/i.exec(src)
    ?? (([, b, a]) => (a ? [src, a, b] : null))(/^\s*(.+?)\s*['’]?\s*n?[iıuü]n\s+(?:%|yüzde\s+)\s*(.+?)\s*(?:['’]\s*)?(?:s?[iıuü])?\s*$/i.exec(src) ?? [])
  // "%18 250", "18% 250": the two next to each other; the space is no mark for thousands here
    ?? /^\s*(?:%|yüzde\s)\s*(\d[\d.,]*)\s+(\d[\d.,]*)\s*$/i.exec(src) ?? /^\s*(\d[\d.,]*)\s*%\s+(\d[\d.,]*)\s*$/.exec(src);
  if (of) {
    const part = evaluate(of[1], lang, true), whole = evaluate(of[2], lang, true);
    return part === null || whole === null ? null : tidy((part / 100) * whole);
  }
  return evaluate(src, lang, false);
}

/** 15 significant digits drop binary noise: 0.1+0.2 is 0.3, not 0.30000000000000004 */
const tidy = (v: number) => (Number.isFinite(v) ? parseFloat(v.toPrecision(15)) : null);

/** `bare`: a number on its own counts, for the parts of "20% of 150". */
function evaluate(src: string, lang: 'tr' | 'en', bare: boolean): number | null {
  // hex first, or the x in 0x10 would read as "times"
  const hex = src.replace(/\b0x([0-9a-f]+)\b/gi, (_, h: string) => String(parseInt(h, 16)));
  // 1e3, 2.5e-3: before the numbers are read, which would take the 1 and the 3 apart
  const sci = hex.replace(/(?<![\w.,])(\d+(?:[.,]\d+)?)e([+-]?\d{1,3})(?![\w.,])/gi, (_, m: string, x: string) => String(parseFloat(m.replace(',', '.')) * 10 ** Number(x)));
  // thousands grouped with spaces, as Turkish and French write them: 1 000 000
  const grouped = sci.replace(/(?<![\d.,])\d{1,3}(?:[   ]\d{3})+(?![\d])/g, t => t.replace(/\s/g, ''));
  const read = grouped.replace(/\d[\d.,]*\d|[.,]?\d/g, t => { const n = amount(t, lang); return Number.isFinite(n) ? String(n) : t; });
  // 2 milyon / 12, 3 bin: a big number said in words
  const big = read.replace(/(\d+(?:\.\d+)?)\s*([a-z]+)(?![a-zçğıöşü])/gi, (t, v: string, w: string) => (BIG[lang][w.toLowerCase()] ? `(${v}*${BIG[lang][w.toLowerCase()]})` : t));
  // Two numbers with only a space between them are not one: "4 4+1" read as 44+1 before, and
  // "1 000" (the 000 read as 0) as 10
  if (/[\d.%)]\s+[\d.(]/.test(big)) return null;
  // the words: functions, π and e, "x" for times and "yüzde" for %; any other word is no sum
  let unknown = false;
  const worded = big.toLowerCase().replace(/[a-zçğıöşü]+/g, w => {
    if (w === 'x') return '*';
    if (w === 'yüzde') return '%';
    if (w === 'pi') return PI;
    if (w === 'e') return E;
    const c = CODE.get(w);
    if (!c) unknown = true;
    return c ?? w;
  });
  if (unknown) return null;
  const s = worded.replace(/×/g, '*').replace(/÷/g, '/').replace(/[−–]/g, '-').replace(/√/g, CODE.get('sqrt')!).replace(/π/g, PI).replace(/°/g, '').replace(/,/g, '.').replace(/\s+/g, '');
  const fnChar = (c: string | undefined) => c !== undefined && FN.has(c);
  if (!/^[\d.+\-*/^%()!-]+$/.test(s) || !/[\d]/.test(s)) return null;
  // a sum asks for something: an operator, a function, or a number next to π or a bracket (2π);
  // "e" or "pi" alone is a search, not a sum
  const asks = /[+\-*/^%!]/.test(s) || /[-]/.test(s) || /[\d)][(]|\)\d/.test(s) || (/[()]/.test(s) && /\d/.test(s));
  if (!bare && !asks) return null;
  let i = 0;
  const peek = () => s[i];
  const num = (): number => {
    const c = peek();
    if (c === '(') { i++; const v = add(); if (s[i++] !== ')') throw 0; return post(v); }
    // %18, the way Turkish writes 18%
    if (c === '%') { i++; return post(num() / 100); }
    if (c === PI) { i++; return post(Math.PI); }
    if (c === E) { i++; return post(Math.E); }
    if (fnChar(c)) { i++; const v = FN.get(c!)!(num()); if (!Number.isFinite(v)) throw 0; return post(v); }
    const m = /^\d*\.?\d+/.exec(s.slice(i)) || /^\d+\.?/.exec(s.slice(i));
    if (!m) throw 0;
    i += m[0].length;
    return post(parseFloat(m[0]));
  };
  const post = (v: number) => {
    for (;;) {
      if (peek() === '%') { i++; v /= 100; }
      else if (peek() === '!') { i++; if (!Number.isInteger(v) || v < 0 || v > 170) throw 0; v = fact(v); }
      else return v;
    }
  };
  // a sign binds looser than ^, as on paper: -2^2 is -4, 2^-1 is 0.5
  const unary = (): number => { if (peek() === '-') { i++; return -unary(); } if (peek() === '+') { i++; return unary(); } return pow(); };
  const pow = (): number => { const b = num(); if (peek() === '^') { i++; return b ** unary(); } return b; };
  const mul = (): number => {
    let v = unary();
    for (;;) {
      const c = peek();
      if (c === '*' || c === '/') { i++; const r = unary(); v = c === '*' ? v * r : v / r; }
      // written next to each other: 2(3+1), 2π, 3√9; not e, or "5e" would be a sum
      else if (c === '(' || c === PI || fnChar(c)) v *= unary();
      else return v;
    }
  };
  // a bare percentage added or taken off is a share of what came before, as on a till:
  // 150+20% is 180, 80-25% is 60, 150+%18 is 177 (and 150+20%*2 is plain arithmetic again)
  const add = (): number => {
    let v = mul();
    while (peek() === '+' || peek() === '-') {
      const op = s[i++], at = i, r = mul();
      const share = /^\(?(?:[\d.]+%|%[\d.]+)\)?$/.test(s.slice(at, i));
      v = share ? v * (op === '+' ? 1 + r : 1 - r) : op === '+' ? v + r : v - r;
    }
    return v;
  };
  try {
    const v = add();
    return i === s.length ? tidy(v) : null;
  } catch {
    return null;
  }
}
