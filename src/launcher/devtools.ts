import * as i18n from '../i18n/launcher/devtools';
import { num as amount } from './convert';
import { dateSum } from './dates';
import { uncap } from '../ui/text';
// Small tools typed straight into the launcher: a UUID, a password, colour conversions, Unix
// times, Base64 / URL / JSON, and percentages put the way people say them. Each answer shows in
// the same card as the calculator, ready to copy.

export type Dev = { left: string; right: string; copy: string; l1: string; l2: string };
type Lang = 'tr' | 'en';

const S = i18n.S;
type T = (typeof S)['tr'];

// A random answer stays the same while its query does: the list draws again every second.
const kept = new Map<string, string>();
function keep(key: string, make: () => string) {
  let v = kept.get(key);
  if (v === undefined) {
    if (kept.size > 20) kept.clear();
    v = make();
    kept.set(key, v);
  }
  return v;
}
/** Forget the random answers, so opening the launcher again gives a new UUID or password. */
/** "qr google.com", "qr kod …", "karekod …": what is to become a QR code; an address gets its https, so that a phone opens it. "qr kodunu oku" reads the one on the screen. */
export function qrText(raw: string): string | null {
  const m = /^(?:qr(?:\s+(?:kodu?|code))?|karekod)\s+(\S[\s\S]*)$/i.exec(uncap(raw));
  if (!m || /^(?:kodu?n[uı]|code|aç|ac|oku|okut|tara|open|read|scan|nedir|ne|yap|oluştur|olustur|make|create|generator)$/i.test(m[1].split(/\s/)[0])) return null;
  const s = raw.slice(raw.length - m[1].length).trim();
  return /^[\w-]+(\.[\w-]+)+(\/\S*)?$/.test(s) ? 'https://' + s : s;
}
export function freshDev() { kept.clear(); }

const num = (s: string) => parseFloat(s.replace(',', '.'));
const fmt = (v: number, lang: Lang) => parseFloat(v.toPrecision(12)).toLocaleString(lang === 'tr' ? 'tr-TR' : 'en-US', { maximumFractionDigits: 10 });

export function devTool(q: string, lang: Lang, now = Date.now()): Dev | null {
  const s = q.trim(), u = uncap(s);
  if (s.length < 2) return null;
  const t = S[lang];
  try {
    return uuid(u, t) ?? luck(u, t) ?? vat(u, t, lang) ?? pass(u, t) ?? color(u, t) ?? base(u, t) ?? epoch(u, t, lang, now) ?? codec(s, t) ?? percent(u, t, lang) ?? dateSum(u, lang, now);
  } catch {
    return null;
  }
}

function uuid(s: string, t: T): Dev | null {
  if (!/^(uuid|guid)$/i.test(s)) return null;
  const v = keep('uuid', () => crypto.randomUUID());
  return { left: s.toLowerCase(), right: v, copy: v, l1: t.uuid, l2: t.fresh };
}

const CHARS = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_=+?';
export function password(n: number) {
  // rejection sampling: every character as likely as the next
  const out: string[] = [];
  const lim = 256 - (256 % CHARS.length);
  while (out.length < n) {
    for (const b of crypto.getRandomValues(new Uint8Array(n * 2))) if (b < lim && out.length < n) out.push(CHARS[b % CHARS.length]);
  }
  return out.join('');
}
function pass(s: string, t: T): Dev | null {
  const m = /^(?:(?:new|make|generate|yeni) (?:a )?)?(pass|password|pw|şifre|sifre|parola)(?:\s+(?:oluştur|olustur|üret|uret|yap))?(?:\s+(\d{1,3}))?$/i.exec(s);
  if (!m) return null;
  const n = Math.min(128, Math.max(8, m[2] ? parseInt(m[2], 10) : 20));
  const v = keep('pass' + n, () => password(n));
  return { left: s, right: v, copy: v, l1: t.pass(n), l2: t.fresh };
}

/** One of `n`, each as likely as the next. */
function chance(n: number) {
  const lim = 2 ** 32 - (2 ** 32 % n);
  for (;;) { const v = crypto.getRandomValues(new Uint32Array(1))[0]; if (v < lim) return v % n; }
}
/** "yazı tura", "zar at", "2d6", "random 1-100", "seç pizza, döner": what one would leave to luck. */
function luck(s: string, t: T): Dev | null {
  const said = (l1: string, make: () => string): Dev => { const v = keep('luck ' + s, make); return { left: s, right: v, copy: v, l1, l2: t.fresh }; };
  if (/^(?:yaz[ıi] m[ıi] tura m[ıi]|yaz[ıi][\s-]*tura(?: at)?|(?:flip|toss) a coin|coin (?:flip|toss)|heads or tails)$/i.test(s)) return said(t.coin, () => (chance(2) ? t.heads : t.tails));
  const d = /^(?:(?:(\d) )?zar(?: at)?|(?:roll )?(?:an? |(\d) )?(?:dice|die)|(\d)d6)$/i.exec(s), dice = d && +(d[1] ?? d[2] ?? d[3] ?? 1);
  if (dice) return said(t.dice, () => { const v = Array.from({ length: dice }, () => 1 + chance(6)); return v.length > 1 ? `${v.join(' + ')} = ${v.reduce((a, b) => a + b)}` : String(v[0]); });
  const r = /^(?:rastgele|random)(?: (?:say[ıi]|number))?(?: (\d{1,9})(?:\s*(?:-|ile|to|\s)\s*(\d{1,9}))?)?$/i.exec(s) ?? /^(\d{1,9}) ile (\d{1,9}) aras[ıi](?:nda)?(?: rastgele)?(?: (?:bir )?say[ıi])?$/i.exec(s);
  if (r && (r[1] || / /.test(s))) {
    const a = r[2] ? +r[1] : 1, b = +(r[2] ?? r[1] ?? 100), low = Math.min(a, b), high = Math.max(a, b);
    return said(t.between(low, high), () => String(low + chance(high - low + 1)));
  }
  const of = /^(?:seç|sec|pick|choose) (.+)$/i.exec(s)?.[1].split(',').map(x => x.trim()).filter(Boolean);
  return of && of.length > 1 ? said(t.oneOf(of.length), () => of[chance(of.length)]) : null;
}

/** "1000 kdv", "1000 kdv 10", "1200 kdv dahil" (what it is without), "100 vat 21". Only the Turkish word has a rate of its own. */
function vat(s: string, t: T, lang: Lang): Dev | null {
  const A = String.raw`(\d[\d.,]*)(?:\s*(?:tl|₺|lira))?`, R = String.raw`(?:%\s*)?(\d{1,2}(?:[.,]\d)?)(?:\s*%)?`;
  const m = new RegExp(`^${A}\\s*\\+?\\s*(?:%(\\d{1,2})\\s+)?(kdv|vat)(?:\\s+(dahil|included))?(?:\\s+${R})?(?:\\s+(dahil|included))?$`, 'i').exec(s);
  if (!m) return null;
  const sum = amount(m[1], lang), rate = m[2] ?? m[5], in_ = !!(m[4] ?? m[6]), r = rate ? num(rate) : /kdv/i.test(m[3]) ? 20 : NaN;
  if (!Number.isFinite(sum) || !(r >= 0)) return null;
  const cents = (v: number) => Math.round((v + Number.EPSILON) * 100) / 100, out = cents(in_ ? sum / (1 + r / 100) : sum * (1 + r / 100)), tax = cents(Math.abs(out - sum));
  return { left: s, right: fmt(out, lang), copy: String(out), l1: in_ ? t.vatOut : t.vatIn, l2: t.vat(fmt(r, lang), fmt(tax, lang)) };
}

const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));
const hex2 = (v: number) => Math.round(clamp(v, 0, 255)).toString(16).padStart(2, '0');
function toHsl(r: number, g: number, b: number): [number, number, number] {
  r /= 255; g /= 255; b /= 255;
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), l = (mx + mn) / 2, d = mx - mn;
  if (!d) return [0, 0, Math.round(l * 100)];
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [Math.round((h * 60 + 360) % 360), Math.round(s * 100), Math.round(l * 100)];
}
function fromHsl(h: number, s: number, l: number): [number, number, number] {
  s /= 100; l /= 100;
  const k = (n: number) => (n + h / 30) % 12, a = s * Math.min(l, 1 - l);
  const f = (n: number) => l - a * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1));
  return [f(0) * 255, f(8) * 255, f(4) * 255].map(Math.round) as [number, number, number];
}
function color(s: string, t: T): Dev | null {
  let rgb: [number, number, number] | null = null, from = '';
  let m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(s);
  if (m) {
    const h = m[1].length === 3 ? m[1].replace(/./g, c => c + c) : m[1];
    rgb = [0, 2, 4].map(i => parseInt(h.slice(i, i + 2), 16)) as [number, number, number];
    from = 'hex';
  }
  m = m ? null : /^rgba?\s*\(?\s*(\d{1,3})[\s,]+(\d{1,3})[\s,]+(\d{1,3})(?:[\s,/]+[\d.]+%?)?\s*\)?$/i.exec(s);
  if (m) { rgb = [num(m[1]), num(m[2]), num(m[3])].map(v => clamp(v, 0, 255)) as [number, number, number]; from = 'rgb'; }
  const h = rgb ? null : /^hsla?\s*\(?\s*(\d{1,3}(?:\.\d+)?)(?:deg)?[\s,]+(\d{1,3}(?:\.\d+)?)%?[\s,]+(\d{1,3}(?:\.\d+)?)%?(?:[\s,/]+[\d.]+%?)?\s*\)?$/i.exec(s);
  if (h) { rgb = fromHsl(num(h[1]) % 360, clamp(num(h[2]), 0, 100), clamp(num(h[3]), 0, 100)); from = 'hsl'; }
  if (!rgb) return null;
  const hex = '#' + rgb.map(hex2).join('');
  const [hh, ss, ll] = toHsl(...rgb);
  const rgbS = `rgb(${rgb.join(', ')})`, hslS = `hsl(${hh}, ${ss}%, ${ll}%)`;
  const right = from === 'hex' ? rgbS : hex;
  const rest = [hex, rgbS, hslS].filter(x => x !== right && x.toLowerCase() !== s.toLowerCase());
  return { left: s, right, copy: right, l1: t.color, l2: rest.join(' · ') };
}

/** A number in another base: "0xff", "255 in hex", "1010 binary", "0b1010". */
function base(s: string, t: T): Dev | null {
  const m = /^0x([0-9a-f]{1,13})$/i.exec(s), b = /^(?:0b([01]{1,53})|([01]{1,53}) (?:binary|ikilik))$/i.exec(s), d = /^(\d{1,15}) (?:in |to )?(hex|binary|bin|onaltılık|ikilik)$/i.exec(s);
  const v = m ? parseInt(m[1], 16) : b ? parseInt(b[1] ?? b[2], 2) : d ? parseInt(d[1], 10) : NaN;
  if (!Number.isSafeInteger(v)) return null;
  const hex = '0x' + v.toString(16).toUpperCase(), bin = '0b' + v.toString(2), dec = String(v);
  const right = m || b ? dec : /^(?:hex|onalt)/i.test(d![2]) ? hex : bin;
  return { left: s, right, copy: right, l1: t.base, l2: [dec, hex, bin].filter(x => x !== right && x.toLowerCase() !== s.toLowerCase()).join(' · ') };
}

function epoch(s: string, t: T, lang: Lang, now: number): Dev | null {
  const loc = lang === 'tr' ? 'tr-TR' : 'en-US';
  const when = (ms: number) => new Date(ms).toLocaleString(loc, { dateStyle: 'medium', timeStyle: 'medium' });
  if (/^(epoch|unix|timestamp|ts)$/i.test(s)) {
    const v = String(Math.floor(now / 1000));
    return { left: t.now, right: v, copy: v, l1: t.unix, l2: when(now) };
  }
  // ten digits are seconds, thirteen are milliseconds, from 2001 on
  const m = /^(\d{10}|\d{13})$/.exec(s);
  if (m) {
    const ms = m[1].length === 10 ? parseInt(m[1], 10) * 1000 : parseInt(m[1], 10);
    const v = when(ms);
    return { left: s, right: v, copy: new Date(ms).toISOString(), l1: t.unix, l2: new Date(ms).toISOString() };
  }
  const d = /^(?:epoch|unix|ts)\s+(.+)$/i.exec(s);
  if (d) {
    const ms = Date.parse(d[1]);
    if (Number.isNaN(ms)) return null;
    const v = String(Math.floor(ms / 1000));
    return { left: d[1], right: v, copy: v, l1: t.unix, l2: when(ms) };
  }
  return null;
}

// a piece at a time: spreading a long pasted text's bytes into one call ran out of stack, and the
// card stayed empty
const utf8 = (s: string) => {
  const b = new TextEncoder().encode(s);
  let bin = '';
  for (let i = 0; i < b.length; i += 0x8000) bin += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(bin);
};
const unutf8 = (b: string) => new TextDecoder('utf-8', { fatal: true }).decode(Uint8Array.from(atob(b.replace(/-/g, '+').replace(/_/g, '/').replace(/\s+/g, '')), c => c.charCodeAt(0)));
function codec(s: string, t: T): Dev | null {
  let m = /^(?:b64|base64)\s+(.+)$/is.exec(s);
  if (m) { const v = utf8(m[1]); return { left: m[1], right: v, copy: v, l1: t.b64, l2: t.enc }; }
  m = /^(?:b64d|unb64|base64d|unbase64)\s+(.+)$/is.exec(s);
  if (m) {
    try { const v = unutf8(m[1]); return { left: m[1], right: v, copy: v, l1: t.b64, l2: t.dec }; }
    catch { return { left: m[1], right: t.bad, copy: '', l1: t.b64, l2: t.invalid }; }
  }
  m = /^(?:url|urlenc|urlencode)\s+(.+)$/is.exec(s);
  if (m) { const v = encodeURIComponent(m[1]); return { left: m[1], right: v, copy: v, l1: t.url, l2: t.enc }; }
  m = /^(?:urld|urldec|urldecode)\s+(.+)$/is.exec(s);
  if (m) {
    try { const v = decodeURIComponent(m[1].replace(/\+/g, ' ')); return { left: m[1], right: v, copy: v, l1: t.url, l2: t.dec }; }
    catch { return { left: m[1], right: t.bad, copy: '', l1: t.url, l2: t.invalid }; }
  }
  // "json …", or anything pasted that starts like an object or a list
  m = /^json\s+(.+)$/is.exec(s) ?? (/^[[{]/.test(s) && s.length > 2 ? [s, s] as unknown as RegExpExecArray : null);
  if (m) {
    try {
      const v = JSON.parse(m[1]);
      const n = v && typeof v === 'object' ? Object.keys(v).length : 1;
      const min = JSON.stringify(v);
      return { left: m[1].length > 40 ? m[1].slice(0, 38) + '…' : m[1], right: min, copy: JSON.stringify(v, null, 2), l1: t.json, l2: t.valid(n) };
    } catch (e) {
      return { left: m[1].length > 40 ? m[1].slice(0, 38) + '…' : m[1], right: t.invalid, copy: '', l1: t.json, l2: String((e as Error).message ?? '').slice(0, 60) };
    }
  }
  return null;
}

const N = String.raw`(\d+(?:[.,]\d+)?)`;
function percent(s: string, t: T, lang: Lang): Dev | null {
  const x = s.toLocaleLowerCase(lang === 'tr' ? 'tr-TR' : 'en-US');
  let a = '', b = '';
  // "20% of 150", "%20 of 150"
  let m = new RegExp(String.raw`^%?\s*${N}\s*%?\s+of\s+${N}$`).exec(x);
  if (m && /%/.test(x)) { a = m[1]; b = m[2]; }
  // "150'nin %20'si", "150 nin yüzde 20 si"
  m = a ? null : new RegExp(String.raw`^${N}\s*['’]?\s*(?:n?[ıiuü]n)\s*(?:%|yüzde|yuzde)\s*${N}\s*['’]?\s*(?:[sş]?[ıiuüe])?$`).exec(x);
  if (m) { a = m[2]; b = m[1]; }
  if (a) {
    const v = (num(a) / 100) * num(b);
    return { left: t.of(a, b), right: fmt(v, lang), copy: String(parseFloat(v.toPrecision(12))), l1: t.pct, l2: `${b} × ${a} / 100` };
  }
  // "30 is what percent of 120", "30, 120'nin yüzde kaçı"
  m = new RegExp(String.raw`^${N}\s+is\s+what\s+(?:%|percent)\s+of\s+${N}$`).exec(x)
    ?? new RegExp(String.raw`^${N}\s*,?\s+${N}\s*['’]?\s*(?:n?[ıiuü]n)\s*(?:yüzde|yuzde)\s*kaç[ıi]?$`).exec(x);
  if (m && num(m[2])) {
    const v = (num(m[1]) / num(m[2])) * 100;
    return { left: t.share(m[1], m[2]), right: lang === 'tr' ? '%' + fmt(v, lang) : fmt(v, lang) + '%', copy: String(parseFloat(v.toPrecision(12))), l1: t.pct, l2: `${m[1]} / ${m[2]} × 100` };
  }
  return null;
}
