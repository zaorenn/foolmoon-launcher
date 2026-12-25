// Where a tour's card goes: beside what it speaks of, never over it when there is room, never out of the window.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { placed } from '../src/ui/tourplace';

const W = 1000, H = 700, w = 300, h = 130;
const over = (b: { x: number; y: number; w: number; h: number }, p: { x: number; y: number }) => p.x < b.x + b.w && p.x + w > b.x && p.y < b.y + b.h && p.y + h > b.y;

test('the card is in the window and beside its thing, wherever that is', () => {
  for (let x = 0; x <= 960; x += 40) for (let y = 0; y <= 660; y += 30) {
    const b = { x, y, w: 40, h: 40 }, p = placed(b, w, h, W, H);
    assert.ok(p.x >= 0 && p.y >= 0 && p.x + w <= W && p.y + h <= H, `${x},${y}`);
    assert.ok(!over(b, p), `over ${x},${y}`);
  }
});

test('beside a thing as tall as the window, and inside one that fills it', () => {
  const rail = { x: 0, y: 0, w: 80, h: H };
  assert.ok(!over(rail, placed(rail, w, h, W, H)));
  const all = placed({ x: 0, y: 0, w: W, h: H }, w, h, W, H);
  assert.ok(all.x + w <= W && all.y + h <= H && all.x >= 0 && all.y >= 0);
});
