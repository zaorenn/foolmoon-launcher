// The 3D figure: the shipped files are whole, and every movement keeps its bones in one piece.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { readGltf, roleOf } from '../src/pet/body/gltf.ts';
import { HER, HIM, dress, soundHero } from '../src/pet/body/hero.ts';
import { Body, MOVES } from '../src/pet/body/moves.ts';
import { TRICKS } from '../src/pet/made.ts';

for (const [who, look] of [['him', HIM], ['her', HER]] as const) test(`${who} is whole and moves`, () => {
  const f = readFileSync(new URL(`../public/hero/${who}.glb`, import.meta.url)), m = readGltf(f.buffer.slice(f.byteOffset, f.byteOffset + f.byteLength));
  assert.ok(f.length < 7e6, 'small enough to ship');
  const roles = new Set(m.bones.map(b => b.role)); for (const r of ['hips', 'chest', 'head', 'armL', 'armR', 'foreL', 'handR', 'thighL', 'shinR', 'footL'] as const) assert.ok(roles.has(r), r);
  assert.ok(m.bones.some(b => b.soft !== undefined), 'hair and cloth hang'); assert.ok(m.bones.some(b => b.finger === 1) && m.bones.some(b => b.finger === -1), 'fingers');
  const d = dress({ ...m, tex: [] }, look); for (const face of ['open', 'happy', 'shut']) assert.ok(d.mats.some(x => x.face === face), face);
  assert.ok(d.mats.every(x => x.count > 0));
  for (const move of MOVES) { const b = new Body(d); for (let i = 0; i < 90; i++) b.step(1 / 30, { mood: 'idle', trick: '', look: [0, 0], blink: false, dir: 0, [(TRICKS as readonly string[]).includes(move) ? 'trick' : 'mood']: move } as never); assert.ok(b.bones.every(v => Number.isFinite(v) && Math.abs(v) < 20), move); }
});
test('a figure read from a file or a pack is never trusted', () => {
  assert.throws(() => readGltf(new ArrayBuffer(8))); assert.throws(() => readGltf(new TextEncoder().encode('glTF' + 'x'.repeat(60)).buffer as ArrayBuffer));
  assert.deepEqual(soundHero({ build: 'x', main: 'url(1)', ears: 'cat' }), { ...HIM, ears: 'cat' });
  assert.equal(roleOf('mixamorig:LeftForeArm'), 'foreL'); assert.equal(roleOf('J_Bip_R_UpperLeg'), 'thighR');
});
