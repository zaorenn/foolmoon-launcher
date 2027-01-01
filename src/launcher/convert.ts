/**
 * Conversions for the launcher's calculator row: units ("12 km to mi", "72f in c", "5 gb mb"),
 * currencies ("100 usd to try", "50€ tl") and time zones ("time in tokyo", "15:00 istanbul to
 * new york"). Units and time zones are worked out locally; currency rates come from a free,
 * keyless source and are cached for a day.
 */

import { invoke } from '@tauri-apps/api/core';
import { fold, uncap } from '../ui/text';
import tables from './convert.json' with { type: 'json' };

/** `fromUnit`: the unit converted from, for a unit conversion. */
export type Conv = { from: string; to: string; value: number | null; unit: string; kind: 'unit' | 'currency' | 'time'; pending?: boolean; src?: string; fromUnit?: string; at?: number };

type U = { d: string; f: number; n: string };
// the tables are shared with the voice commands' quick path (src-tauri/src/convert.rs)
const UNITS: Record<string, U> = {};
for (const [d, f, n, ...names] of tables.units as [string, number, string, ...string[]][]) for (const k of names) UNITS[k] = { d, f, n };
// temperature (special)
const TEMP: Record<string, string> = tables.temp;
/** Every unit a conversion can answer in, as it is written on the card. */
export const unitSymbols = () => [...new Set([...Object.values(UNITS).map(u => u.n), ...Object.values(TEMP)])];
const toK = (v: number, u: string) => (u === '°C' ? v + 273.15 : u === '°F' ? (v - 32) * (5 / 9) + 273.15 : v);
const fromK = (v: number, u: string) => (u === '°C' ? v - 273.15 : u === '°F' ? (v - 273.15) * (9 / 5) + 32 : v);

const CUR: Record<string, string> = tables.currencies;

const ZONES: Record<string, string> = tables.zones;

const CONNECT = /\s+(?:to|in|into|=|->|→|kaç|kac|olarak|için)\s+|\s*(?:->|→|=)\s*/i;
let LANG: 'tr' | 'en' = 'en';

/**
 * A typed amount: "1.234,5" and "1,234.5" both work (the last mark is the decimal one), "1,5" is
 * one and a half, and a lone mark before three digits ("1.000" in Turkish, "1,000" in English)
 * groups thousands.
 */
export function num(s: string, lang: 'tr' | 'en' = LANG) {
  const t = s.replace(/\s/g, '');
  const dot = t.lastIndexOf('.'), comma = t.lastIndexOf(',');
  if (dot >= 0 && comma >= 0) {
    const dec = dot > comma ? '.' : ',';
    return Number(t.split(dec === '.' ? ',' : '.').join('').replace(',', '.'));
  }
  const mark = dot >= 0 ? '.' : comma >= 0 ? ',' : '';
  if (!mark) return Number(t);
  const parts = t.split(mark);
  // nobody groups a thousand after a lone 0: 0.125 is an eighth in either language
  const grouped = parts.length > 2 || (/^[1-9]\d{0,2}$/.test(parts[0]) && parts[1].length === 3 && (lang === 'tr') === (mark === '.'));
  return Number(grouped ? parts.join('') : parts.join('.'));
}

function units(q: string): Conv | null {
  // 5'11", 6ft 2in: a height as it is said, in centimetres unless metres are asked for
  const ft = /^(\d)\s*(?:['’]|ft|feet|foot)\s*(\d{1,2})\s*(?:["”]|''|in(?:ch(?:es)?)?)?(?:\s+(?:to|in|kaç)\s+(cm|m))?$/i.exec(q);
  if (ft && +ft[2] < 12) {
    const to = UNITS[ft[3]?.toLowerCase() ?? 'cm'];
    return { from: `${ft[1]}′${ft[2]}″`, to: to.n, value: ((+ft[1] * 12 + +ft[2]) * UNITS.inch.f) / to.f, unit: to.n, kind: 'unit', fromUnit: 'ft' };
  }
  // 2 saat 30 dakika kaç dakika, 2h 30m in minutes: both are counted, the bigger one first
  const two = /^([\d.,]+)\s*([^\d\s]+)\s+([\d.,]+)\s*([^\d\s]+)\s+(?:to\s+|in\s+|kaç\s+|kac\s+)(\S+?)\s*\??$/i.exec(q);
  if (two) {
    const x = UNITS[fold(two[2])], y = x?.d === 'time' && two[4] === 'm' ? UNITS.min : UNITS[fold(two[4])], to = UNITS[fold(two[5])], a = num(two[1]), b = num(two[3]);
    if (x && y && to && x.d === y.d && y.d === to.d && x.f > y.f && Number.isFinite(a + b)) return { from: `${two[1]} ${x.n} ${two[3]} ${y.n}`, to: to.n, value: (a * x.f + b * y.f) / to.f, unit: to.n, kind: 'unit', fromUnit: y.n };
  }
  const m = /^(-?[\d.,]+)\s*([^\d\s][^\s]*)\s*(?:to|in|into|=|->|→|kaç|kac|olarak)?\s+([^\d\s].*?)\s*\??$/i.exec(q);
  if (!m) return null;
  const v = num(m[1]);
  if (!Number.isFinite(v)) return null;
  const a = fold(m[2]).trim(), b = fold(m[3]).replace(/\s*(eder|yapar)$/, '').trim();
  if (TEMP[a] && TEMP[b]) {
    const out = fromK(toK(v, TEMP[a]), TEMP[b]);
    return { from: `${m[1]} ${TEMP[a]}`, to: TEMP[b], value: Math.round(out * 100) / 100, unit: TEMP[b], kind: 'unit', fromUnit: TEMP[a] };
  }
  const ua = UNITS[a], ub = UNITS[b];
  if (!ua || !ub || ua.d !== ub.d || ua === ub) return null;
  return { from: `${m[1]} ${ua.n}`, to: ub.n, value: (v * ua.f) / ub.f, unit: ub.n, kind: 'unit', fromUnit: ua.n };
}

/* ---------- currency ---------- */

/** \`more\`: the currencies the first source lacked, filled in from the next one. */
type Rates = { base: string; at: number; rates: Record<string, number>; src?: string; more?: string[] };
const RKEY = 'fm.rates';
let loading: Promise<Rates | null> | null = null;
let down = false;

/** Every rate source failed on the last try and nothing is cached: say so instead of "loading". */
export const ratesDown = () => down && !cached();
/** The last try failed: rates older than a day are all there is, so they say how old they are. */
export const ratesStale = () => down;

// The ECB's reference rates first; when that service is unreachable (frankfurter.app, used
// before, was shut down), a second free source that also needs no key.
const SOURCES: { src: string; url: string; pick: (j: { rates?: Record<string, number>; result?: string }) => Record<string, number> | undefined }[] = [
  { src: 'ECB', url: 'https://api.frankfurter.dev/v1/latest?base=EUR', pick: j => j?.rates },
  { src: 'ExchangeRate-API', url: 'https://open.er-api.com/v6/latest/EUR', pick: j => (j?.result === 'success' ? j.rates : undefined) },
];

// The ECB lists about thirty currencies; the dirham, the riyal, the hryvnia and a few others
// come from the second source.
async function fetchRates(): Promise<Rates | null> {
  // (nothing leaves this PC at the new moon: src-tauri/src/veil.rs; the page asks the shops of money itself)
  if (await invoke<string>('veil_get').catch(() => 'new') === 'new') return null;
  let out: Rates | null = null;
  const want = new Set(Object.values(CUR));
  for (const s of SOURCES) {
    try {
      const r = await fetch(s.url, { signal: AbortSignal.timeout(6000) });
      const rates = r.ok ? s.pick(await r.json()) : undefined;
      if (!rates || Object.keys(rates).length <= 5) continue;
      if (!out) out = { base: 'EUR', at: Date.now(), rates: { ...rates, EUR: 1 }, src: s.src, more: [] };
      else for (const [k, v] of Object.entries(rates)) if (!(k in out.rates) && v > 0) { out.rates[k] = v; out.more!.push(k); }
      if ([...want].every(c => c in out!.rates)) break;
    } catch { /* try the next source */ }
  }
  return out;
}

function cached(): Rates | null {
  try { return JSON.parse(localStorage.getItem(RKEY) || 'null'); } catch { return null; }
}

/** Rates against EUR, refreshed at most once a day; an old copy is used while offline. */
export function loadRates(): Promise<Rates | null> {
  const c = cached();
  // a copy saved before the second source filled gaps is asked for again
  if (c && c.more && Date.now() - c.at < 864e5) return Promise.resolve(c);
  loading ??= fetchRates()
    .then(r => {
      down = !r;
      if (!r) return c;
      localStorage.setItem(RKEY, JSON.stringify(r));
      return r;
    })
    .finally(() => { loading = null; });
  return loading;
}

function currency(q: string): Conv | null {
  const m = /^([$€£¥₺])?\s*([\d.,]+)\s*([a-zçğışöü$€£¥₺]+)?\s*(?:to|in|into|=|->|→|kaç|kac|olarak)?\s+([a-zçğışöü$€£¥₺]+)\s*\??$/i.exec(q);
  if (!m) return null;
  const a = CUR[fold(m[1] || m[3] || '')], b = CUR[fold(m[4])];
  if (!a || !b || a === b) return null;
  const v = num(m[2]);
  if (!Number.isFinite(v)) return null;
  const r = cached();
  if (!r || !r.rates[a] || !r.rates[b]) {
    // fresh rates that still lack it: no source has this currency, so no row
    if (r?.more && Date.now() - r.at < 864e5) return null;
    return { from: `${m[2]} ${a}`, to: b, value: null, unit: b, kind: 'currency', pending: true, fromUnit: a };
  }
  const src = r.more?.includes(a) || r.more?.includes(b) ? 'ExchangeRate-API' : r.src ?? 'ECB';
  return { from: `${m[2]} ${a}`, to: b, value: (v / r.rates[a]) * r.rates[b], unit: b, kind: 'currency', pending: Date.now() - r.at > 864e5, src, fromUnit: a, at: r.at };
}

/* ---------- time zones ---------- */

/** Whether the browser knows the IANA zone ("Foo/Bar" looks like one but throws). */
function known(tz: string) {
  try {
    new Intl.DateTimeFormat('en-US', { timeZone: tz });
    return true;
  } catch {
    return false;
  }
}

const named = (s: string) => ZONES[fold(s).trim()] ?? (/^[A-Za-z]+\/[A-Za-z_]+$/.test(s.trim()) && known(s.trim()) ? s.trim() : undefined);
/** A city, also as Turkish bends it without an apostrophe: tokyoda, londradan. */
const bare = (s: string) => (named(s) ? s : s.trim().replace(/(?:[dt][ae]n?|y?[ae])$/i, ''));
const zone = (s: string) => named(bare(s));

function fmt(d: Date, tz: string, lang: string) {
  return new Intl.DateTimeFormat(lang, { timeZone: tz, hour: lang.startsWith('tr') ? '2-digit' : 'numeric', minute: '2-digit', weekday: 'short' }).format(d);
}

/** The wall clock in `tz` at `d`: year, month, day, hour, minute. */
function wall(d: Date, tz: string) {
  const p = Object.fromEntries(new Intl.DateTimeFormat('en-US', { timeZone: tz, hourCycle: 'h23', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit' }).formatToParts(d).map(x => [x.type, x.value]));
  return { y: +p.year, mo: +p.month, d: +p.day, h: +p.hour, mi: +p.minute };
}

/** Offset of `tz` from UTC at `d`, in minutes. */
function offset(d: Date, tz: string) {
  const w = wall(d, tz);
  return (Date.UTC(w.y, w.mo - 1, w.d, w.h, w.mi) - d.getTime() + d.getSeconds() * 1000 + d.getMilliseconds()) / 6e4;
}

function times(q: string, lang: string): Conv | null {
  const raw = fold(q).trim().replace(/\?$/, '').trim();
  // Turkish asks "tokyo'da saat kaç" or "15:00 londra tokyo'da kaç": the question and the case
  // endings on the city names are left out
  const asked = /(?:^|\s)(?:saat|ka[çc])(?:\s|$)/.test(raw);
  const s = raw.replace(/\s*(?:saat\s+)?ka[çc]$/, '').replace(/['’](?:da|de|ta|te|dan|den|tan|ten|ya|ye|a|e)(?=\s|$)/g, '').trim();
  // "time in tokyo", "tokyo time", "tokyo saat", "saat tokyo"
  let m: string[] | null = /^(?:time\s+in|time|saat)\s+(.+)$/.exec(s) || /^(.+?)\s+(?:time|saati?)$/.exec(s) || (asked && zone(s) ? [s, s] : null);
  if (m && zone(m[1])) {
    const tz = zone(m[1])!;
    return { from: bare(m[1]).replace(/\b\w/g, c => c.toUpperCase()), to: tz, value: null, unit: fmt(new Date(), tz, lang), kind: 'time' };
  }
  // "15:00 istanbul to new york", "3pm london in tokyo"
  m = /^(\d{1,2})(?::(\d{2}))?\s*(am|pm)?\s+(.+?)$/.exec(s);
  if (!m) return null;
  let parts = m[4].replace(/^in\s+/, '').replace(/\s+(?:time|saati?)$/, '').split(CONNECT);
  // "15:00 londra tokyo": two cities with nothing between them
  if (parts.length === 1) {
    const w = m[4].split(/\s+/);
    for (let i = 1; i < w.length && parts.length === 1; i++) {
      const a = w.slice(0, i).join(' '), b = w.slice(i).join(' ');
      if (zone(a) && zone(b)) parts = [a, b];
    }
  }
  // "3pm in new york", "15:00 londra": one city, told in the time here
  const here = parts.length === 1 && (m[2] || m[3]) ? Intl.DateTimeFormat().resolvedOptions().timeZone : '';
  if (parts.length !== 2 && !here) return null;
  const za = zone(parts[0]), zb = here || zone(parts[1]);
  if (!za || !zb) return null;
  // "99:99" is no time of day (it used to wrap round to 04:39)
  let h = +m[1];
  const min = +(m[2] ?? 0);
  if (min > 59 || (m[3] ? h < 1 || h > 12 : h > 23)) return null;
  if (m[3] === 'pm' && h < 12) h += 12;
  if (m[3] === 'am' && h === 12) h = 0;
  // that time today where it is asked about; the offset is taken again at the found moment, so
  // a day when the clocks change is not an hour out
  const today = wall(new Date(), za);
  const guess = Date.UTC(today.y, today.mo - 1, today.d, h, min);
  let at = new Date(guess - offset(new Date(guess), za) * 6e4);
  at = new Date(guess - offset(at, za) * 6e4);
  return { from: `${m[1]}${m[2] ? ':' + m[2] : ''}${m[3] ?? ''} ${bare(parts[0]).replace(/\b\w/g, c => c.toUpperCase())}`, to: zb, value: null, unit: fmt(at, zb, lang), kind: 'time' };
}

export function convert(q: string, lang: 'tr' | 'en'): Conv | null {
  const s = uncap(q.trim());
  if (s.length < 3 || s.length > 400) return null;
  LANG = lang;
  // whatever is typed, the launcher must not fall over on a conversion
  try {
    return units(s) ?? currency(s) ?? times(s, lang === 'tr' ? 'tr-TR' : 'en-US');
  } catch {
    return null;
  }
}
