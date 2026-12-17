// Drawing on a screenshot: where shapes end up, and that what is covered cannot be worked out.
// Run with `npm test`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { boxOf, cover, cropOf, inside, nothing, straight } from '../src/mark/draw';

test('a part is in whole pixels and stays inside the picture, whichever way it was drawn', () => {
  assert.deepEqual(boxOf([90, 10], [20, 60]), { x: 20, y: 10, w: 70, h: 50 });
  assert.deepEqual(inside({ x: -5.5, y: 3.4, w: 20, h: 500 }, 100, 50), { x: 0, y: 3, w: 15, h: 47 });
  assert.deepEqual(cropOf([], 100, 50), { x: 0, y: 0, w: 100, h: 50 });
  assert.deepEqual(cropOf([{ t: 'crop', r: { x: 1, y: 1, w: 9, h: 9 } }, { t: 'crop', r: { x: 2, y: 2, w: 5, h: 5 } }], 100, 50), { x: 2, y: 2, w: 5, h: 5 });
  assert.ok(nothing({ t: 'arrow', a: [1, 1], b: [3, 3], ink: 'red', w: 4 }, 1));
});

test('with Shift an arrow keeps to eighths of a turn and a box is a square', () => {
  const [x, y] = straight([0, 0], [100, 8], 'arrow');
  assert.ok(Math.abs(y) < 1e-9 && x > 100);
  assert.deepEqual(straight([10, 10], [0, 40], 'box'), [-20, 40]);
});

test('two different texts are the same once they are covered, apart from chance', () => {
  // the same letters in another order: what a mosaic with small blocks would still give away
  const w = 120, h = 30;
  const text = (shift: number) => { const px = new Uint8ClampedArray(w * h * 4).fill(255); for (let y = 6; y < 24; y++) for (let x = 0; x < w; x++) if ((x + shift) % 8 < 3) px.fill(0, (y * w + x) * 4, (y * w + x) * 4 + 3); return px; };
  const a = text(0), b = text(4);
  const size = cover(a, w, h, () => 0.5);
  cover(b, w, h, () => 0.5);
  assert.ok(size >= 16);
  for (let i = 0; i < a.length; i++) assert.ok(Math.abs(a[i] - b[i]) <= 18, `${a[i]} ${b[i]}`);
  // every block is one colour
  for (let x = 0; x < size; x++) assert.equal(a[x * 4], a[0]);
});
