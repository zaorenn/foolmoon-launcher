// What the README and the pages under docs point to is there, and is not an empty file.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const ROOT = new URL('../', import.meta.url);

test('every picture and page the docs point to is there', () => {
  const pages = ['README.md', ...readdirSync(new URL('docs/', ROOT)).filter(f => f.endsWith('.md')).map(f => 'docs/' + f)];
  const lost: string[] = [];
  for (const p of pages) for (const [, to] of readFileSync(new URL(p, ROOT), 'utf8').matchAll(/(?:src="|href="|\]\()([^")#\s]+)/g)) {
    if (/^\w+:/.test(to)) continue;
    const size = statSync(fileURLToPath(new URL(to, new URL(p, ROOT))), { throwIfNoEntry: false })?.size;
    if (!size) lost.push(`${p} → ${to}`);
  }
  assert.deepEqual(lost, []);
});
