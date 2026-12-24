// A voice and a poll as they travel in a conversation: what comes from another PC may be anything.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { answers, bars, heard, packed, votes } from '../src/call/given.ts';


test('a voice is drawn by its loudness, and a broken one is none', () => {
  assert.equal(bars([0, 0.5, 1], 3), '0iz');
  assert.equal(bars([], 4), '0000');
  assert.equal(bars(Array.from({ length: 700 }, () => 0.2)).length, 40);
  assert.deepEqual(heard('12.0iz.AAAA'), { secs: 12, bars: [0, 18 / 35, 1], sound: 'AAAA' });
  for (const bad of ['', '12..AAAA', '999.00.AAAA', '1.0.<b>', '1.0.', 'AAAA']) assert.equal(heard(bad), null, bad);
});

test('a poll keeps its answers, and one with fewer than two is none', () => {
  assert.deepEqual(answers(packed(['Pizza ', '', 'Kebap\nve ayran', 'Şiş 🍢'])), ['Pizza', 'Kebap ve ayran', 'Şiş 🍢']);
  assert.match(packed(['Şiş 🍢 ı', 'b']), /^[\x21-\x7e]+$/);
  for (const bad of ['', '%', 'a', '%0A%0A']) assert.deepEqual(answers(bad), []);
  assert.deepEqual(votes(2, { ada: '①', bora: '②', can: '①', eda: '👍' }), [['ada', 'can'], ['bora']]);
});
