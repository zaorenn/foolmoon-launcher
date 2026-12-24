import test from 'node:test';
import assert from 'node:assert/strict';
import { moved } from '../src/widgets/movein';

test('skins become our widgets where they stood, inside the desktop', () => {
  const l = moved([{ name: 'a\\Clock', kind: 'clock', x: 300, y: 150 }, { name: 'Vis', kind: '', x: 1, y: 1 }, { name: 'P', kind: 'music', x: 9000, y: -40 }], 1.5, 1280, 680, { names: {}, on: {} }, 'm');
  assert.deepEqual(l.map(p => [p.spec.id, p.x, p.y]), [['digits', 200, 100], ['player', 1280 - 334, 0]]);
});
