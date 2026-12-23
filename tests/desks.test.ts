// The picture of a desk in Settings ▸ Windows: where a window goes when it is let go.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { framed, lines, moved, sized, zone, type Seat } from '../src/settings/desksnap.ts';

const seat = (at: Seat['at'], screen = 0, stands: Seat['stands'] = 'free'): Seat => ({ name: 'a', icon: null, screen, at, stands, from: 0 });

test('an edge gives half the screen, a corner a quarter, the top all of it', () => {
  assert.deepEqual(zone(5, 400), { at: [0, 0, 500, 1000], full: false });
  assert.deepEqual(zone(990, 990), { at: [500, 500, 500, 500], full: false });
  assert.deepEqual(zone(400, 3), { at: [0, 0, 1000, 1000], full: true });
  assert.equal(zone(400, 990), null);
  assert.equal(zone(400, 400), null);
});

test('a window catches on the half of the screen and on its neighbours, by whichever edge is nearer', () => {
  const net = lines([seat([0, 0, 0, 0]), seat([620, 100, 300, 300]), seat([111, 0, 50, 50], 1), seat([222, 0, 50, 50], 0, 'full')], 0, 0);
  assert.deepEqual(net.x, [0, 500, 1000, 620, 920]);
  assert.deepEqual(moved([0, 0, 300, 300], 492, 40, net), [500, 40, 300, 300]);
  // its right edge meets the neighbour's left
  assert.deepEqual(moved([0, 0, 300, 300], 325, 40, net), [320, 40, 300, 300]);
  // it stays where it can be reached
  assert.deepEqual(moved([0, 0, 300, 300], 3000, -50, net), [940, 0, 300, 300]);
});

test('its corner sizes it, and never to nothing', () => {
  assert.deepEqual(sized([100, 100, 300, 300], 505, 800, { x: [500], y: [] }), [100, 100, 400, 700]);
  assert.deepEqual(sized([100, 100, 300, 300], 0, 0, { x: [], y: [] }), [100, 100, 120, 120]);
});

test('two screens stand beside each other as they do on the desk', () => {
  const f = framed([[0, 0, 1920, 1080], [1920, -200, 3840, 880]]);
  assert.equal(f.ratio, 3840 / 1280);
  assert.deepEqual(f.screens[1], { left: 50, top: 0, width: 50, height: 1080 / 1280 * 100 });
});
