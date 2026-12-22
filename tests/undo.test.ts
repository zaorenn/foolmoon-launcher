import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Past } from '../src/settings/undo.ts';

const world = () => {
  const w: Record<string, unknown> = { a: 1, b: 'x' };
  const p = new Past();
  const set = (k: string, v: unknown, now: number) => { const was = w[k]; w[k] = v; p.record(k, was, v, x => { w[k] = x; }, now); };
  return { w, p, set };
};

test('a step goes back and forth, and a new change ends what could be done again', async () => {
  const { w, p, set } = world();
  set('a', 2, 1000); set('a', 3, 5000);
  await p.go(true);
  assert.equal(w.a, 2);
  await p.go(true);
  assert.equal(w.a, 1);
  assert.equal(p.canUndo, false);
  assert.equal(await p.go(true), null);
  await p.go(false);
  assert.equal(w.a, 2);
  set('b', 'y', 9000);
  assert.equal(p.canRedo, false);
});

test('a slider pulled along is one step, and so is all that one press changes', async () => {
  const { w, p, set } = world();
  for (let i = 2; i < 40; i++) set('a', i, 1000 + i * 100);
  set('a', 90, 20000); set('b', 'y', 20010);
  await p.go(true);
  assert.deepEqual(w, { a: 39, b: 'x' });
  await p.go(true);
  assert.deepEqual(w, { a: 1, b: 'x' });
  await p.go(false);
  assert.equal(w.a, 39);
});

test('two things changed one after the other are two steps, also right after an undo', async () => {
  const { w, p, set } = world();
  set('a', 2, 1000); set('b', 'y', 1500);
  await p.go(true);
  assert.deepEqual(w, { a: 2, b: 'x' });
  await p.go(false);
  set('b', 'z', 1600);
  await p.go(true);
  assert.equal(w.b, 'y');
});

test('put back by hand at once there is nothing to undo, and what undoing writes is not a new step', async () => {
  const { w, p, set } = world();
  set('a', 2, 1000); set('a', 1, 1300);
  assert.equal(p.canUndo, false);
  p.record('a', 1, 5, v => { p.record('a', 5, v, () => {}); w.a = v; }, 2000);
  await p.go(true);
  assert.equal(p.canUndo, false);
  assert.equal(p.canRedo, true);
});
