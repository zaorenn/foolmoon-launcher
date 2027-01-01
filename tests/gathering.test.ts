// What the companions of a call do: nobody stands in another, nobody walks off the bar, and two who greet look at each other.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { NEAR, type Spots, gathered, met, next } from '../src/call/gathering.ts';

test('companions walk, meet and keep their places', () => {
  let seed = 7; const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  let s: Spots = gathered({}, ['a', 'b', 'c']), hellos = 0;
  const was = s.a.x; assert.equal(gathered(s, ['a', 'd']).a.x, was, 'who was there stays');
  for (let i = 0; i < 400; i++) {
    s = next(s, rnd);
    assert.ok(Object.values(s).filter(o => o.walks).length <= 1);
    const xs = Object.values(s).map(o => o.x).sort((a, b) => a - b);
    assert.ok(xs[0] >= 0.05 && xs[2] <= 0.95 && xs[1] - xs[0] > NEAR - 0.01 && xs[2] - xs[1] > NEAR - 0.01, xs.join());
    const m = met(s, rnd), two = Object.entries(s).find(([, o]) => o.to);
    if (two) { const [id, o] = two, t = m[o.to!]; hellos++; assert.equal(m[id].trick, t.trick); assert.equal(m[id].dir, -t.dir); assert.equal(m[id].dir, t.x >= o.x ? 1 : -1); }
    s = m;
  }
  assert.ok(hellos > 50);
  assert.deepEqual(next({}, rnd), {});
});
