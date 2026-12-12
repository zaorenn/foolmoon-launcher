// The Rust side says most things in place, Turkish first: `if tr { "…" } else { "…" }` or
// `t("…", "…")`. This reads every such pair and checks the two halves fill in the same values and
// that the English half is English.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';

const ROOT = new URL('..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const SRC = join(ROOT, 'src-tauri', 'src');

const walk = (dir: string): string[] =>
  readdirSync(dir).flatMap(n => {
    const p = join(dir, n);
    return statSync(p).isDirectory() ? walk(p) : [p];
  });

const STR = String.raw`"((?:[^"\\]|\\.)*)"`;
const PAIRS = [
  // if tr { "…" } else { "…" }, either half maybe inside format!(…)
  new RegExp(String.raw`if tr \{\s*(?:format!\(\s*)?${STR}[^{}]*?\}\s*else\s*\{\s*(?:format!\(\s*)?${STR}`, 'g'),
  // t("…", "…")
  new RegExp(String.raw`\bt\(\s*${STR}\s*,\s*${STR}\s*\)`, 'g'),
];

/** What a string fills in: how many `{}` and which named `{x}`. */
function holes(s: string) {
  const named: string[] = [];
  let bare = 0;
  for (const m of s.replace(/\{\{|\}\}/g, '').matchAll(/\{(\w*)(?::[^}]*)?\}/g)) {
    if (m[1] === '' || /^\d+$/.test(m[1])) bare++;
    else named.push(m[1]);
  }
  return { bare, named: [...new Set(named)].sort().join(',') };
}

const TURKISH = /[ğışİŞĞ]/;
// English that names Turkish on purpose: the language itself and words the user may type.
const MAY_HOLD_TURKISH = /Türkçe/;

test('the Turkish and English halves of each Rust message fill in the same values', () => {
  const problems: string[] = [];
  let pairs = 0;
  for (const f of walk(SRC).filter(f => f.endsWith('.rs'))) {
    const text = readFileSync(f, 'utf8');
    const name = relative(SRC, f).replace(/\\/g, '/');
    for (const re of PAIRS)
      for (const m of text.matchAll(re)) {
        pairs++;
        const [, tr, en] = m;
        const line = text.slice(0, m.index).split('\n').length;
        const a = holes(tr);
        const b = holes(en);
        if (a.bare !== b.bare || a.named !== b.named)
          problems.push(`${name}:${line}: Turkish fills in {${a.named}}+${a.bare}, English {${b.named}}+${b.bare}`);
        if (!tr.trim() !== !en.trim()) problems.push(`${name}:${line}: one half is empty`);
        if (TURKISH.test(en) && !MAY_HOLD_TURKISH.test(en)) problems.push(`${name}:${line}: Turkish letters in English: ${en}`);
      }
  }
  assert.ok(pairs > 150, `found ${pairs} pairs`);
  assert.deepEqual(problems, []);
});
