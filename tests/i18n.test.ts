// Every window's words live in src/i18n, Turkish and English side by side. These checks keep the
// two languages in step: the same keys, the same kinds of value, functions that take the same
// arguments and give back real text, and no window that still writes its words inline.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { pathToFileURL } from 'node:url';

const ROOT = new URL('..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const I18N = join(ROOT, 'src', 'i18n');

const walk = (dir: string): string[] =>
  readdirSync(dir).flatMap(n => {
    const p = join(dir, n);
    return statSync(p).isDirectory() ? walk(p) : [p];
  });

// Vite writes the version in at build time.
(globalThis as Record<string, unknown>).__APP_VERSION__ = '1.0.0';

const kind = (v: unknown) => (Array.isArray(v) ? 'array' : v === null ? 'null' : typeof v);

// Letters only Turkish uses; English text with one in it was most likely copied over unchanged.
const TURKISH = /[ğışİŞĞ]/;
// English text that is meant to carry Turkish: the language's own name and the Turkish words the
// launcher understands, shown as examples.
const MAY_HOLD_TURKISH = /Türkçe|yardım|kısayol|zamanlayıcı|düzelt|yapılacak/;

/** Arguments to try a function value with, as many as it takes: numbers first (they read as text
 * too), then words. */
const samples = (n: number): unknown[][] => [
  Array.from({ length: n }, (_, i) => 3 + i * 4),
  Array.from({ length: n }, (_, i) => 'xyz'[i % 3]),
];

function compare(path: string, tr: unknown, en: unknown, problems: string[]) {
  if (kind(tr) !== kind(en)) {
    problems.push(`${path}: Turkish is ${kind(tr)}, English is ${kind(en)}`);
    return;
  }
  if (typeof tr === 'string' && typeof en === 'string') {
    if (!tr.trim() && tr !== en) problems.push(`${path}: empty in Turkish`);
    if (!en.trim() && tr !== en) problems.push(`${path}: empty in English`);
    if (TURKISH.test(en) && !MAY_HOLD_TURKISH.test(en)) problems.push(`${path}: Turkish letters in English: ${en}`);
    return;
  }
  if (typeof tr === 'function' && typeof en === 'function') {
    if (tr.length !== en.length) {
      problems.push(`${path}: takes ${tr.length} argument(s) in Turkish, ${en.length} in English`);
      return;
    }
    for (const args of samples(tr.length)) {
      let a: unknown, b: unknown;
      try {
        a = tr(...args);
        b = en(...args);
      } catch {
        continue;
      }
      if (typeof a === 'string' && typeof b === 'string') {
        for (const [l, s] of [['Turkish', a], ['English', b]] as const)
          if (/undefined|NaN|\[object/.test(s)) problems.push(`${path}(${args.join(', ')}): ${l} gives “${s}”`);
        if (!a.trim() || !b.trim()) problems.push(`${path}(${args.join(', ')}): gives empty text`);
      } else if (kind(a) !== kind(b)) problems.push(`${path}: Turkish gives ${kind(a)}, English gives ${kind(b)}`);
      break;
    }
    return;
  }
  if (Array.isArray(tr) && Array.isArray(en)) {
    if (tr.length !== en.length) problems.push(`${path}: ${tr.length} items in Turkish, ${en.length} in English`);
    tr.forEach((v, i) => i < en.length && compare(`${path}[${i}]`, v, en[i], problems));
    return;
  }
  if (tr && en && typeof tr === 'object' && typeof en === 'object') {
    const a = tr as Record<string, unknown>;
    const b = en as Record<string, unknown>;
    for (const k of Object.keys(a)) if (!(k in b)) problems.push(`${path}.${k}: missing in English`);
    for (const k of Object.keys(b)) if (!(k in a)) problems.push(`${path}.${k}: missing in Turkish`);
    for (const k of Object.keys(a)) if (k in b) compare(`${path}.${k}`, a[k], b[k], problems);
  }
}

test('Turkish and English have the same words', async () => {
  const files = walk(I18N).filter(f => f.endsWith('.ts'));
  assert.ok(files.length > 20, 'the word files are where they should be');
  const problems: string[] = [];
  let pairs = 0;
  for (const f of files) {
    const name = relative(I18N, f).replace(/\\/g, '/');
    const mod = (await import(pathToFileURL(f).href)) as Record<string, unknown>;
    for (const [exp, v] of Object.entries(mod)) {
      if (!v || typeof v !== 'object' || !('tr' in v || 'en' in v)) continue;
      const pair = v as { tr?: unknown; en?: unknown };
      if (!('tr' in pair) || !('en' in pair)) {
        problems.push(`${name} ${exp}: has only one language`);
        continue;
      }
      pairs++;
      compare(`${name} ${exp}`, pair.tr, pair.en, problems);
    }
  }
  assert.ok(pairs > 25, `found ${pairs} word lists`);
  assert.deepEqual(problems, []);
});

// Words a window still writes inline, outside src/i18n: a Turkish string next to an English one.
test('no window writes its words inline', () => {
  const src = join(ROOT, 'src');
  const inline = /L(?:ang)? ?(?:\(\))? === 'tr' \? '[^']*[ğışçöüĞİŞÇÖÜ][^']*' : '/;
  const found = walk(src)
    .filter(f => /\.tsx?$/.test(f) && !f.startsWith(I18N))
    .flatMap(f =>
      readFileSync(f, 'utf8')
        .split('\n')
        .map((line, i) => [line, i] as const)
        .filter(([line]) => inline.test(line) || /\btr: \{ ?\w+: '/.test(line))
        .map(([, i]) => `${relative(src, f).replace(/\\/g, '/')}:${i + 1}`),
    );
  assert.deepEqual(found, []);
});
