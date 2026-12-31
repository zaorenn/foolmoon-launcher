// The 3D figure: the shipped files are whole, and every movement keeps its bones in one piece.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { readGltf, roleOf } from '../src/pet/body/gltf.ts';
import { fbxGlb } from '../src/pet/body/fbx.ts';
import { tgaPng } from '../src/pet/body/tga.ts';
import { inflateSync } from 'node:zlib';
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
// tests/doll.fbx: sticks with a game's bone names, z up, turned aside and its arm lifted after binding; made for this test in Blender
test('an FBX stands upright, faces us, and keeps its skin, picture and face', async () => {
  const f = readFileSync(new URL('./doll.fbx', import.meta.url)), raw = f.buffer.slice(f.byteOffset, f.byteOffset + f.byteLength) as ArrayBuffer, m = readGltf(await fbxGlb(raw));
  const at = (r: string) => m.bones.find(b => b.role === r)!.at, near = (a: number[], b: number[]) => a.forEach((v, i) => assert.ok(Math.abs(v - b[i]) < 0.01, `${a} is not ${b}`));
  assert.ok(Math.abs(m.tall - 1.76) < 0.05, String(m.tall)); near(at('armL'), [0.1, 1.38, 0]); near(at('handL'), [0.6, 1.38, 0]); near(at('footR'), [-0.1, 0.1, 0]);
  const hand = m.bones.findIndex(b => b.role === 'handL'); let held = 0; for (let i = 0; i < m.pos.length / 3; i++) if (m.joint[i * 4] === hand) { held++; assert.ok(m.pos[i * 3] > 0.55 && Math.abs(m.pos[i * 3 + 1] - 1.38) < 0.04, 'the hand is where its bone is'); } assert.ok(held > 7);
  assert.equal(m.pictures.filter(Boolean).length, 1); assert.deepEqual(m.morphs.map(x => x.name), ['blink']); assert.ok(m.mats[0].tex !== undefined);
  // the same without its own picture: one picked beside it is found by the material's name, whatever the game put around it
  const bare = Buffer.from(raw.slice(0)); for (let i; (i = bare.indexOf('Content')) >= 0;) bare[i] = 88;
  const name = readGltf(await fbxGlb(raw)).mats[0].name, tga = Uint8Array.from([0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 8, 0, 200]).buffer, lone = bare.buffer.slice(bare.byteOffset, bare.byteOffset + bare.length) as ArrayBuffer;
  assert.equal(readGltf(await fbxGlb(lone)).pictures.filter(Boolean).length, 0); assert.equal(readGltf(await fbxGlb(lone, [{ name: `T_${name}_D.tga`, data: tga }])).pictures.filter(Boolean).length, 1);
  await assert.rejects(fbxGlb(new ArrayBuffer(40))); await assert.rejects(fbxGlb(raw.slice(0, 9000)));
  for (let i = 30; i < f.length; i += 997) { const b = new Uint8Array(raw.slice(0)); b[i] ^= 255; await fbxGlb(b.buffer).then(g => { readGltf(g); }).catch((e: Error) => assert.ok(e instanceof Error)); }
});

test('a TGA, plain or packed, becomes the same PNG; a broken one is refused', async () => {
  const head = (type: number, bits: number, how = 0) => [0, 0, type, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 2, 0, bits, how], rows = (b: Uint8Array) => { const n = new DataView(b.buffer, b.byteOffset).getUint32(33); return [...inflateSync(b.subarray(41, 41 + n))]; };
  // blue, green, red: the lower row comes first
  const plain = await tgaPng(Uint8Array.from([...head(2, 24), 1, 2, 3, 1, 2, 3, 7, 8, 9, 4, 5, 6])), packed = await tgaPng(Uint8Array.from([...head(10, 24), 0x81, 1, 2, 3, 0x01, 7, 8, 9, 4, 5, 6]));
  assert.deepEqual(rows(plain!), [0, 9, 8, 7, 6, 5, 4, 0, 3, 2, 1, 3, 2, 1]); assert.deepEqual(packed, plain);
  assert.deepEqual(rows((await tgaPng(Uint8Array.from([...head(2, 32, 32), ...Array(16).keys()])))!).slice(0, 9), [0, 2, 1, 0, 3, 6, 5, 4, 7]);
  for (const bad of [[], head(2, 24), head(1, 8), [...head(10, 24), 0xff, 1, 2, 3], [...head(2, 16), ...Array(40).fill(1)]]) assert.equal(await tgaPng(Uint8Array.from(bad)), null);
});
