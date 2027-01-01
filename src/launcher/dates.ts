// Days worked out in the launcher, the way people ask for them: "29 ekime kaç gün", "days until christmas", "100 gün sonra",
// "today + 6 weeks", "days between 1 march and 5 june", "3 hours from now", "15.03.1995 yaş". The answer stands in the card the
// calculator uses. Days are counted in UTC, so a day on which the clocks change is a day like any other.
import { loose } from '../ui/text';
import { S } from '../i18n/launcher/dates';
import type { Dev } from './devtools';

type Lang = 'tr' | 'en';
const DAY = 864e5;
const utc = (y: number, m: number, d: number) => Date.UTC(y, m, d);

// what each month is called, as `loose` writes it; "ocaga" and "araliga" are how Turkish bends two of them
const MONTHS = ['oca[kg]|january|jan', 'subat|february|feb', 'mart|march|mar', 'nisan|april|apr', 'mayis|may', 'haziran|june|jun', 'temmuz|july|jul', 'agustos|august|aug', 'eylul|september|sept|sep', 'ekim|october|oct', 'kasim|november|nov', 'arali[kg]|december|dec'];
const WEEK = ['pazar|sunday', 'pazartesi|monday', 'sali|tuesday', 'carsamba|wednesday', 'persembe|thursday', 'cuma|friday', 'cumartesi|saturday'];
/** Days with a name of their own: month, day. */
const NAMED: [string, number, number][] = [['yilbasi|yeni yil|new year(?:s|\'s)?(?: day)?', 0, 1], ['sevgililer gunu|valentine(?:s|\'s)?(?: day)?', 1, 14], ['halloween|cadilar bayrami', 9, 31], ['cumhuriyet bayrami', 9, 29], ['christmas(?: day)?|xmas|noel', 11, 25]];
/** The endings Turkish puts on what one counts to or from: marta, 29 ekim'e, yilbasina, cumadan. */
const END = "(?:'?(?:y?[ae]|n[ae]|n?[dt][ae]n|s[iu]n[ae]))?";
const which = (l: string[], w: string) => l.findIndex(x => new RegExp(`^(?:${x})${END}$`).test(w));

/** The day somebody means, and whether its year was said. Without one it is the next such day, or with `back` the last one. */
function day(raw: string, lang: Lang, today: number, back = false): { at: number; year: boolean } | null {
  const s = raw.trim().replace(/^(?:the|on)\s+/, '').replace(/,/g, ' ').replace(/\s+/g, ' ');
  const t = new Date(today), y = t.getUTCFullYear();
  if (new RegExp(`^(?:bugun|today|now|simdi)${END}$`).test(s)) return { at: today, year: true };
  if (new RegExp(`^(?:yarin|tomorrow)${END}$`).test(s)) return { at: today + DAY, year: true };
  if (new RegExp(`^(?:dun|yesterday)${END}$`).test(s)) return { at: today - DAY, year: true };
  /** A month and a day that are on the calendar. */
  const made = (yy: number | null, m: number, d: number) => {
    if (m < 0 || m > 11 || d < 1) return null;
    const real = (yy: number) => { const at = utc(yy, m, d); return new Date(at).getUTCMonth() === m ? at : null; };
    if (yy !== null) { const at = real(yy); return at === null ? null : { at, year: true }; }
    // (29 February waits for its year)
    for (let i = 0; i <= 8; i++) { const at = real(back ? y - i : y + i); if (at !== null && (back ? at <= today : at >= today)) return { at, year: false }; }
    return null;
  };
  const named = NAMED.find(([w]) => new RegExp(`^(?:${w})${END}$`).test(s));
  if (named) return made(null, named[1], named[2]);
  const w = which(WEEK, s);
  if (w >= 0) { const by = back ? -(((t.getUTCDay() - w + 6) % 7) + 1) : ((w - t.getUTCDay() + 6) % 7) + 1; return { at: today + by * DAY, year: false }; }
  let m = new RegExp(`^(\\d{4})-(\\d{1,2})-(\\d{1,2})${END}$`).exec(s);
  if (m) return made(+m[1], +m[2] - 1, +m[3]);
  // 5.6.2027 and 5/6/2027 are the 5th of June, but 5/6/2027 in English is May 6th
  m = new RegExp(`^(\\d{1,2})([./])(\\d{1,2})\\2(\\d{4})${END}$`).exec(s);
  if (m) return lang === 'en' && m[2] === '/' ? made(+m[4], +m[1] - 1, +m[3]) : made(+m[4], +m[3] - 1, +m[1]);
  m = /^(\d{1,2})(?:st|nd|rd|th)?(?: of)? ([a-z']+)(?: (\d{4})(?:'?[a-z]{1,4})?)?$/.exec(s);
  if (m) return made(m[3] ? +m[3] : null, which(MONTHS, m[2]), +m[1]);
  m = /^([a-z]+) (\d{1,2})(?:st|nd|rd|th)?(?: (\d{4}))?$/.exec(s);
  return m ? made(m[3] ? +m[3] : null, which(MONTHS, m[1]), +m[2]) : null;
}

const UNIT = '(gun|hafta|ay|yil|days?|weeks?|months?|years?)';
function moved(at: number, n: number, unit: string) {
  if (/^(?:gun|d)/.test(unit)) return at + n * DAY;
  if (/^(?:h|w)/.test(unit)) return at + n * 7 * DAY;
  // a month after 31 January is the last day of February
  const d = new Date(at), months = /^(?:ay|m)/.test(unit) ? n : n * 12, to = utc(d.getUTCFullYear(), d.getUTCMonth() + months, 1), t = new Date(to);
  return utc(t.getUTCFullYear(), t.getUTCMonth(), Math.min(d.getUTCDate(), new Date(utc(t.getUTCFullYear(), t.getUTCMonth() + 1, 0)).getUTCDate()));
}

export function dateSum(q: string, lang: Lang, now = Date.now()): Dev | null {
  const s = loose(q).trim().replace(/[’`]/g, "'").replace(/\s*\?$/, '').replace(/\s+/g, ' ');
  if (s.length < 4 || s.length > 80) return null;
  const T = S[lang], loc = lang === 'tr' ? 'tr-TR' : 'en-US', n = new Date(now), today = utc(n.getFullYear(), n.getMonth(), n.getDate());
  const long = (at: number) => new Date(at).toLocaleDateString(loc, { timeZone: 'UTC', day: 'numeric', month: 'long', year: 'numeric' });
  const weekday = (at: number) => new Date(at).toLocaleDateString(loc, { timeZone: 'UTC', weekday: 'long' });
  const far = (at: number) => Math.round((at - today) / DAY);
  const count = (a: number, b: number, left: string, l2: string): Dev => { const k = Math.round(Math.abs(b - a) / DAY); return { left, right: k ? T.days(k) : T.away(0), copy: String(k), l1: l2, l2: T.parts(Math.floor(k / 7), k % 7) }; };
  const date = (at: number, left = q.trim()): Dev | null => (Number.isFinite(at) && Math.abs(at) < 8e15 ? { left, right: long(at), copy: long(at), l1: T.day, l2: `${weekday(at)} · ${T.away(far(at))}` } : null);
  let m: RegExpExecArray | null, a: ReturnType<typeof day>, b: ReturnType<typeof day>;

  // from now: "3 saat sonra", "90 minutes ago"
  m = /^(\d{1,5}) ?(saat|sa|dakika|dk|hours?|h|minutes?|mins?) (sonra|once|from now|later|ago)$/.exec(s);
  if (m) {
    const at = new Date(now + (/^(?:sa|h)/.test(m[2]) ? 36e5 : 6e4) * +m[1] * (/once|ago/.test(m[3]) ? -1 : 1));
    const clock = at.toLocaleTimeString(loc, { hour: lang === 'tr' ? '2-digit' : 'numeric', minute: '2-digit' }), on = utc(at.getFullYear(), at.getMonth(), at.getDate());
    return { left: q.trim(), right: clock, copy: clock, l1: T.day, l2: `${weekday(on)} · ${T.away(far(on))}` };
  }
  m = new RegExp(`^(\\d{1,5}) ?${UNIT} (sonra|once|from now|from today|later|ago)(?: (?:ne|hangi) gun)?$`).exec(s);
  if (m) return date(moved(today, +m[1] * (/once|ago/.test(m[3]) ? -1 : 1), m[2]));
  m = new RegExp(`^(.+?) ?([+-]) ?(\\d{1,5}) ?${UNIT}$`).exec(s);
  if (m && (a = day(m[1], lang, today))) return date(moved(a.at, +m[3] * (m[2] === '-' ? -1 : 1), m[4]));

  // between two days
  m = /^days between (.+) and (.+)$/.exec(s) ?? /^(?:days )?from (.+) (?:to|until|till) (.+)$/.exec(s) ?? /^(.+?) (?:ile|ve) (.+?) arasi(?:nda)?(?: (?:kac )?gun)?$/.exec(s) ?? /^(.+?[dt][ae]n) (.+?) ?(?:kac gun|kac gun var)$/.exec(s);
  if (m && (a = day(m[1], lang, today)) && (b = day(m[2], lang, today))) {
    // (a day without a year comes after the one before it)
    if (!b.year && b.at < a.at) b = { at: moved(b.at, 1, 'yil'), year: false };
    return count(a.at, b.at, `${long(a.at)} – ${long(b.at)}`, T.between);
  }

  // since a day, and until one
  m = /^(?:how many )?days since (.+)$/.exec(s) ?? /^(.+?) (?:beri )?kac gun (?:oldu|gecti)$/.exec(s) ?? /^(.+?) beri(?: kac gun)?$/.exec(s);
  if (m && (a = day(m[1], lang, today, true)) && a.at <= today) return count(a.at, today, long(a.at), T.since(weekday(a.at)));
  m = /^(?:how many )?days? (?:until|till|to|left until|left to) (.+)$/.exec(s) ?? /^(.+?) kac gun(?: (?:kaldi|var))?$/.exec(s) ?? /^kac gun (?:kaldi|var) (.+)$/.exec(s) ?? /^(?:kalan gun) (.+)$/.exec(s) ?? /^(.+?) (?:icin )?kalan gun$/.exec(s);
  if (m && (a = day(m[1], lang, today))) return count(today, a.at, long(a.at), a.at < today ? T.since(weekday(a.at)) : T.until(weekday(a.at)));

  // how old, and on which day of the week
  m = /^(?:age|born) (.+)$/.exec(s) ?? /^(.+?) (?:yas|yasi|kac yasinda|dogumlu)$/.exec(s);
  if (m && (a = day(m[1], lang, today)) && a.year && a.at < today) {
    const d = new Date(a.at), had = utc(n.getFullYear(), d.getUTCMonth(), d.getUTCDate()) <= today, years = n.getFullYear() - d.getUTCFullYear() - (had ? 0 : 1), next = moved(a.at, years + 1, 'yil');
    return { left: long(a.at), right: T.years(years), copy: String(years), l1: weekday(a.at), l2: T.birthday(far(next)) };
  }
  m = /^(?:what day is|which day is) (.+)$/.exec(s) ?? /^(.+?) (?:hangi gun|ne gun|gunlerden ne|what day)$/.exec(s);
  a = day(m ? m[1] : s, lang, today);
  return a && (m || (a.year && /\d{4}/.test(s) && /[a-z]/.test(s))) ? date(a.at) : null;
}
