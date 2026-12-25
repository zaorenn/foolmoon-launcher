// How MoonCall's window lies, and where its small call stands: kept, read back, and made sure of.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { CARDS, FRESH, lift, readArrange } from '../src/call/arrange.ts';
import { FIRST_AT, readAt, TALL, within } from '../src/call/float.ts';

test('a layout is read back; what cannot be is as it was at first', () => {
  assert.deepEqual(readArrange(null), FRESH);
  assert.deepEqual(readArrange('{'), FRESH);
  assert.deepEqual(readArrange('null'), FRESH);
  assert.deepEqual(readArrange(JSON.stringify({ talk: 'line', call: 'moon', cards: ['tools', 'tools', 'x'], off: ['photos', 7] })), { ...FRESH, talk: 'line', cards: ['tools', 'who', 'music', 'photos'], off: ['photos'] });
});
test('a card goes up by one, and the first stays', () => {
  assert.deepEqual(lift([...CARDS], 'photos'), ['who', 'photos', 'music', 'tools']);
  assert.deepEqual(lift([...CARDS], 'who'), [...CARDS]);
});
test('the small call is in sight in every window, under its head', () => {
  for (const [w, h] of [[500, 420], [1180, 700], [3000, 1600]]) for (const a of [FIRST_AT, { r: -90, b: -90, w: 9999 }, { r: 5000, b: 5000, w: 10 }]) {
    const p = within(a, w, h);
    assert.ok(p.r >= 8 && p.b >= 8 && w - p.r - p.w >= 8 && h - p.b - p.w * TALL >= 59, JSON.stringify([w, h, p]));
  }
  assert.deepEqual(readAt('{"r":1}'), FIRST_AT);
});
