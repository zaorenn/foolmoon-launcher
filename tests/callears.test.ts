// The pieces a call's captions are made of: whole phrases, not silence, and never a piece without an end.
import test from 'node:test';
import assert from 'node:assert/strict';
import { Pieces } from '../src/call/ears.worklet.js';

const BLOCK = 512, RATE = 16000;
/** Seconds of a voice (or of a quiet room), in blocks. */
const run = (p: Pieces, secs: number, loud: number, out: Float32Array[]) => {
  for (let i = 0; i < Math.round(secs * RATE / BLOCK); i++) {
    const got = p.take(Float32Array.from({ length: BLOCK }, (_, n) => Math.sin(n * 0.11) * loud));
    if (got) out.push(got);
  }
};

test('a phrase ends at a pause and keeps the breath before it; a room gives nothing', () => {
  const p = new Pieces(), out: Float32Array[] = [];
  run(p, 3, 0.002, out);
  assert.equal(out.length, 0);
  run(p, 1.5, 0.2, out);
  run(p, 1, 0.002, out);
  assert.equal(out.length, 1);
  const secs = out[0].length / RATE;
  assert.ok(secs > 2 && secs < 2.6, `${secs}`);
});

test('somebody who does not stop is written down on the way, and a click is no word', () => {
  const p = new Pieces(), out: Float32Array[] = [];
  run(p, 20, 0.2, out);
  assert.equal(out.length, 2);
  assert.ok(out.every(o => o.length / RATE < 9.2));
  const q = new Pieces(), none: Float32Array[] = [];
  run(q, 0.1, 0.4, none); run(q, 2, 0.001, none);
  assert.equal(none.length, 0);
});
