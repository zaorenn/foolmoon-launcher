// A long text goes as several messages, and nothing of it is lost (src/call/split.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ONE, split } from '../src/call/split.ts';

test('what fits goes as it is', () => {
  assert.deepEqual(split(' hello\nyou '), ['hello\nyou']);
  assert.deepEqual(split('  \n '), []);
  assert.deepEqual(split('x'.repeat(ONE)).map(p => p.length), [ONE]);
});

test('it is cut at a line, then between words, then where it is full', () => {
  assert.deepEqual(split('aaaaaa\nbbb cc', 10), ['aaaaaa', 'bbb cc']);
  assert.deepEqual(split('aaaa bbbb cccc', 10), ['aaaa bbbb', 'cccc']);
  assert.deepEqual(split('aaaaaaaaaa bb', 10), ['aaaaaaaaaa', 'bb'], 'the break may be the very next character');
  assert.deepEqual(split('a\n' + 'b'.repeat(18), 10), ['a\nbbbbbbbb', 'b'.repeat(10)], 'a break too near the start is none');
  assert.deepEqual(split('a'.repeat(9) + '🌙🌙', 10), ['a'.repeat(9), '🌙🌙'], 'an emoji stays whole');
});

test('no word is lost and no message is too long', () => {
  const words = Array.from({ length: 3000 }, (_, i) => 'w' + i + (i % 17 ? ' ' : '\n')).join('');
  const parts = split(words);
  assert.ok(parts.length > 3 && parts.every(p => p.length <= ONE));
  assert.deepEqual(parts.join(' ').split(/\s+/), words.trim().split(/\s+/));
});
