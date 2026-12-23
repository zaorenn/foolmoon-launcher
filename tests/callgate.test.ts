import assert from 'node:assert/strict';
import { test } from 'node:test';
import { voicing } from '../src/call/voicing.ts';
import { Gate } from '../src/call/gate.worklet.js';
import { FIRST, readSizes } from '../src/call/sizes.ts';
import { moved } from '../src/call/move.ts';

const RATE = 48_000, N = 128;
/** Lets `s` seconds of one loudness (dB) in; the share of the time it was open. */
const run = (g: Gate, db: number, s: number, at: number | null = null) => { let on = 0, n = 0; for (let t = 0; t < s; t += N / RATE) { n++; if (g.hear(10 ** (db / 20), N, at)) on++; } return on / n; };

test('by itself, a voice goes through and the room does not', () => {
  const g = new Gate(RATE);
  run(g, -62, 4);
  assert.deepEqual(run(g, -62, 3), 0);
  assert.ok(run(g, -28, 1) > 0.98);
  // the end of a word is not cut, the silence after it is
  assert.deepEqual(g.open, true);
  run(g, -62, 1.2);
  assert.deepEqual(g.open, false);
});
test('a loud fan is learned, and a voice over it still comes through', () => {
  const g = new Gate(RATE);
  run(g, -50, 25);
  assert.deepEqual(run(g, -50, 2), 0);
  assert.ok(run(g, -26, 1) > 0.98);
});
test('somebody who speaks on and on is not taken for the room', () => {
  const g = new Gate(RATE);
  run(g, -70, 2);
  for (let i = 0; i < 40; i++) { run(g, -30, 1.3); run(g, -68, 0.25); }
  assert.ok(run(g, -30, 1) > 0.98);
  // not even without a breath
  run(g, -30, 20);
  assert.deepEqual(run(g, -30, 1), 1);
});
test('a chosen threshold is the one that counts', () => {
  const g = new Gate(RATE);
  assert.deepEqual(run(g, -40, 1, -30), 0);
  assert.ok(run(g, -28, 1, -30) > 0.98);
});
test('what is kept of it is read back within its ends', () => {
  const of = (m: Record<string, string>) => voicing(k => m[k] ?? null);
  assert.deepEqual(of({}), { on: true, at: null, gain: 1 });
  assert.deepEqual(of({ 'call.gate': '0', 'call.gateat': '-200', 'call.gain': '9' }), { on: false, at: -70, gain: 2 });
  assert.equal(of({ 'call.gateat': '' }).at, null);
  assert.deepEqual(of({ 'call.gain': '0' }).gain, 0);
});
test('sizes that cannot be are not taken over', () => {
  assert.deepEqual(readSizes(null), FIRST);
  assert.deepEqual(readSizes('{"list":9000,"chat":"x","people":-4}'), { ...FIRST, list: 440 });
  assert.deepEqual(readSizes('nonsense'), FIRST);
});
test('how fast a file goes is evened out, and starts anew when it starts over', () => {
  let m = moved(undefined, 0, 1000, 1000);
  m = moved(m, 100, 1000, 2000);
  assert.deepEqual(m.v, 100);
  m = moved(m, 500, 1000, 3000);
  assert.deepEqual(m.v, 175);
  assert.equal(moved(m, 10, 1000, 4000).v, undefined);
});
