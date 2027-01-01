// The Luna card: nothing but a choice of ours gets onto one, and what is worn is what one may wear.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CARD, METALS, THINGS_MOST, number, soundCard, strokes, wornCard } from '../src/ui/lunacard';

test('a card from a file or from elsewhere keeps our choices and drops the rest', () => {
  for (const x of [null, 7, 'x', [], {}, { metal: 'tin', ink: 'red', marking: 1, depth: 9, gloss: '1', hand: 'x', things: 3, drops: 'x', spot: [2, 0], edge: 1, scene: 'x', glow: '#12', sign: '<svg>' }]) assert.deepEqual(soundCard(x), CARD);
  const c = soundCard({ metal: 'eclipse', ink: '#00ff00', depth: 0, name: 'a\u0000\u202eb' + 'x'.repeat(99), line: 'y'.repeat(99), sign: '1,2 3,4', extra: 1 });
  assert.deepEqual([c.metal, c.ink, c.depth, c.name, c.line.length, c.sign, 'extra' in c], ['eclipse', '#00ff00', 0, 'ab' + 'x'.repeat(16), 34, '1,2 3,4', false]);
  // of what is put on it the good ones stay, and no more than it holds
  const t = soundCard({ things: [{ kind: 'gem', x: 0.5, y: 0.5, size: 20, turn: 1, ink: '#112233' }, { kind: 'gem', x: 9, y: 0 }, { kind: 'skull', x: 0, y: 0 }, null, { kind: 'star', x: 0, y: 1, size: 9999, ink: 'url(x)' }], drops: [[0.1, 0.2, '#aabbcc'], [0.1, 0.2, 'red'], ['a', 0, '#aabbcc']], spot: [0.25, 1] });
  assert.deepEqual(t.things, [{ kind: 'gem', x: 0.5, y: 0.5, size: 20, turn: 1, ink: '#112233' }, { kind: 'star', x: 0, y: 1, size: 24, turn: 0, ink: '' }]);
  assert.deepEqual([t.drops, t.spot], [[[0.1, 0.2, '#aabbcc']], [0.25, 1]]);
  assert.equal(soundCard({ things: Array(40).fill(t.things[0]) }).things.length, THINGS_MOST);
  assert.equal(soundCard({ sign: '1,1 '.repeat(1900) }).sign, '');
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
