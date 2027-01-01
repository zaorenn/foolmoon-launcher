// The Luna card: nothing but a choice of ours gets onto one, and what is worn is what one may wear.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CARD, METALS, number, soundCard, strokes, wornCard } from '../src/ui/lunacard';

test('a card from a file or from elsewhere keeps our choices and drops the rest', () => {
  for (const x of [null, 7, 'x', [], {}, { metal: 'gold', ink: 'red', marking: 1, depth: 9, gloss: '1', hand: 'x', figure: {}, scene: 'x', glow: '#12', sign: '<svg>' }]) assert.deepEqual(soundCard(x), CARD);
  const c = soundCard({ metal: 'eclipse', ink: '#00ff00', depth: 0, name: 'a\u0000\u202eb' + 'x'.repeat(99), line: 'y'.repeat(99), sign: '1,2 3,4', extra: 1 });
  assert.deepEqual([c.metal, c.ink, c.depth, c.name, c.line.length, c.sign, 'extra' in c], ['eclipse', '#00ff00', 0, 'ab' + 'x'.repeat(16), 34, '1,2 3,4', false]);
  assert.equal(soundCard({ sign: '1,1 '.repeat(900) }).sign, '');
});

test('a metal is worn once its days are full, a plain card without Luna, and a card whose Luna ended stays as it was', () => {
  const c = soundCard({ metal: 'eclipse', marking: 'rings', name: 'Ada', ink: '#123456' });
  assert.deepEqual([0, 364, 365].map(d => wornCard(c, true, d).metal), ['blood', 'blood', 'eclipse']);
  assert.equal(wornCard(c, true, 0).marking, 'rings');
  const free = wornCard(c, false, 0);
  assert.deepEqual([free.metal, free.marking, free.name, free.ink], ['ceramic', 'none', 'Ada', '#123456']);
  assert.deepEqual(wornCard(c, false, 400), c);
  assert.equal(METALS[CARD.metal], 0, 'what one falls back to is open to all');
});

test('a signature is its strokes, a number comes in fours', () => {
  assert.deepEqual(strokes('1,2 3,4|5,5|,, 7,8 9,9'), [[[1, 2], [3, 4]], [[7, 8], [9, 9]]]);
  assert.equal(number('7f3a22c1'), '7F3A 22C1');
});
