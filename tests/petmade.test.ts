// A pet made in the studio: whatever a file says becomes a pet that can be drawn, and what is drawn by hand finds its joints.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { PARTS, PLAIN, STARTS, TEMPERS, TRICKS, drawPet, sound, started, surprise, type Recipe } from '../src/pet/made';
import { BOX, placeOf, split } from '../src/pet/sketch';
import { whatNext } from '../src/pet/life';
import { met } from '../src/pet/bond';

test('any recipe is made sound, and nothing of it gets into the picture as it is', () => {
  for (const bad of [null, 7, [], {}, { body: '"><script>', fur: 'red;}', wide: 1e9, eye: '#12', temper: {} }]) {
    const r = sound(bad);
    assert.ok((PARTS.body as readonly string[]).includes(r.body) && /^#[0-9a-f]{6}$/i.test(r.fur) && r.wide < 3);
    assert.doesNotMatch(drawPet(r), /script|NaN|undefined/);
  }
});
test('every part, trick and start can be drawn', () => {
  for (const [k, l] of Object.entries(PARTS)) for (const v of l) for (const body of ['egg', 'chibi']) assert.doesNotMatch(drawPet(sound({ ...PLAIN, body, [k]: v })), /NaN|undefined|null/, `${k} ${v}`);
  for (const trick of TRICKS) assert.match(drawPet(PLAIN, { trick }), /<svg/);
  for (const k of Object.keys(STARTS)) assert.deepEqual(sound(started(k)), started(k), k);
  for (let i = 0; i < 300; i++) { const r = surprise(); assert.deepEqual(sound(r), r as Recipe); }
});
test('only pictures get into a drawn pet', () => {
  const svg = drawPet(PLAIN, { layers: { body: 'data:image/png;base64,AAAA', al: 'https://x.y/z.png', tail: 'data:image/png;base64,AA"onload="x' } });
  assert.match(svg, /base64,AAAA"/);
  assert.doesNotMatch(svg, /x\.y|onload/);
});
test('what is drawn where an arm goes becomes the arm; a stray dot does not', () => {
  const n = 140, px = new Uint8ClampedArray(n * n * 4), dot = (x: number, y: number, r: number) => { for (let j = -r; j <= r; j++) for (let i = -r; i <= r; i++) px[((Math.round(y - BOX.y) + j) * n + Math.round(x - BOX.x) + i) * 4 + 3] = 255; };
  dot(64, 70, 12); dot(12, 80, 6); dot(115, 100, 1);
  const got = split(px, n);
  assert.deepEqual([...got.keys()].sort(), ['al', 'body']);
  assert.equal(placeOf(12, 80), 'al');
  const at = ((100 - BOX.y) * n + 115 - BOX.x) * 4 + 3;
  assert.equal(got.get('body')![at], 255, 'the dot stays with the body');
});
test('a temper chooses, and a day together is counted once', () => {
  for (const t of TEMPERS) for (let i = 0; i < 200; i++) { const d = whatNext(t, { walk: false, music: i % 2 === 0 }); assert.notEqual(d.doing, 'walk'); if (d.doing === 'trick') assert.ok(TRICKS.includes(d.trick!)); }
  let b = met({ since: 0, days: 0, last: '', pats: 0 }, new Date(2026, 0, 1));
  b = met(b, new Date(2026, 0, 1, 23), true); b = met(b, new Date(2026, 0, 2));
  assert.deepEqual([b.days, b.pats], [2, 1]);
});

test('every part and trick has a name in both languages', async () => {
  const { T } = await import('../src/i18n/pet/studio');
  for (const l of ['tr', 'en'] as const) for (const v of [...Object.values(PARTS).flat(), ...TRICKS]) assert.ok(T[l].words[v], `${l}: ${v}`);
});
