// What people point at on a shared screen (src/call/marks.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fitted, GOES, LOST, mark, Marks, STAYS, strength } from '../src/call/marks.ts';

const ADA = { id: 'a', name: 'Ada', hue: 200 }, CAN = { id: 'c', name: 'Can', hue: 20 };

test('a line grows piece by piece, and stays a moment after its end', () => {
  const m = new Marks();
  let woke = 0;
  m.wake = () => woke++;
  m.add(ADA, { i: 1, of: 'x', p: [[0, 0]] }, 0);
  m.add(ADA, { i: 1, of: 'x', p: [[0.5, 0.5]] }, 100);
  m.add(CAN, { i: 1, of: 'x', p: [[1, 1]], ping: true, end: true }, 100);
  m.add(ADA, { i: 9, of: 'x', p: [], end: true }, 100);
  assert.deepEqual(m.all.map(d => [d.who, d.pts.length]), [['a', 2], ['c', 1]]);
  assert.equal(woke, 3);
  assert.equal(m.on('y', 200).length, 0);
  assert.deepEqual(m.on('x', 100 + STAYS + GOES + 1).map(d => d.who), ['a']);
  m.add(ADA, { i: 1, of: 'x', p: [], end: true }, 200);
  assert.equal(strength(m.all[0], 200 + STAYS + GOES / 2), 0.5);
  assert.equal(m.on('x', 200 + STAYS + GOES).length, 0);
  assert.equal(strength({ at: 0, ended: false, ping: false }, LOST), 1);
});

test('what another page sends is made sure of', () => {
  assert.equal(mark(null), null);
  assert.equal(mark({ i: 1.5, of: 'x', p: [] }), null);
  assert.equal(mark({ i: 1, of: 'x', p: 'no' }), null);
  assert.deepEqual(mark({ i: 1, of: 'x', p: [[2, -1], ['a', 0], null, [0.25, NaN], [0.5, 0.5]], extra: 1 }), { i: 1, of: 'x', p: [[1, 0], [0.5, 0.5]], ping: false, end: false });
  assert.equal(mark({ i: 1, of: 'x', p: Array(500).fill([0, 0]) })!.p.length, 64);
});

test('the picture lies in the middle of its box, whole', () => {
  assert.deepEqual(fitted(1920, 1080, 960, 1080), { x: 0, y: 270, w: 960, h: 540 });
  assert.deepEqual(fitted(0, 0, 10, 20), { x: 0, y: 0, w: 10, h: 20 });
});
