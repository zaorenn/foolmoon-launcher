import { test } from 'node:test';
import assert from 'node:assert/strict';
import { springAt } from '../src/notch/grow.ts';

// (the notch's own springs, src/ui/ndress.ts: that file brings its style sheet along, which is not for here)
const SPRING = { normal: { stiffness: 520, damping: 42, mass: 0.9 }, calm: { stiffness: 230, damping: 32, mass: 1 }, springy: { stiffness: 480, damping: 24, mass: 0.9 }, snap: { stiffness: 1100, damping: 66, mass: 0.8 } };

test('a spring starts where it was let go, as fast as it was going, and comes to rest', () => {
  for (const [name, s] of Object.entries(SPRING)) {
    const [x, v] = springAt(s, 200, -900, 0);
    assert.ok(Math.abs(x - 200) < 1e-6 && Math.abs(v + 900) < 1e-6, name);
    assert.ok(Math.abs(springAt(s, 200, -900, 1.5)[0]) < 0.4, name);
    // the speed it tells is the speed it moves at
    for (const t of [0.02, 0.08, 0.2]) {
      const by = (springAt(s, 200, -900, t + 1e-5)[0] - springAt(s, 200, -900, t - 1e-5)[0]) / 2e-5;
      assert.ok(Math.abs(by - springAt(s, 200, -900, t)[1]) < 1, name + ' ' + t);
    }
  }
});

test('the usual spring has opened the notch most of the way in an eighth of a second', () => {
  assert.ok(springAt(SPRING.normal, 1, -9, 0.125)[0] < 0.2);
  assert.ok(springAt(SPRING.normal, 1, -9, 0.016)[0] < 0.9); // and moves at the first frame
});
