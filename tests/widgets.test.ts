// Widgets are data anyone can send: what comes in is cut to what the drawing knows, and the
// ready-made ones pass the same gate unchanged.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SIZES, SKINS, clean, cleanDesk, decode, encode, isControl, needsOf, rest, settle, sized, spot, type Placed, type Spec } from '../src/widgets/spec.ts';
import { PRESETS, SETS, layout, named } from '../src/widgets/presets.ts';
import { SKIN } from '../src/widgets/skins.ts';
import { TEXT } from '../src/i18n/widgets/main.ts';
import { TEXT as PAGE } from '../src/i18n/settings/widgets.ts';

test('every ready-made widget passes the gate as it is, has a name in both languages and fits its card', () => {
  for (const { spec } of PRESETS) {
    assert.deepEqual(clean(spec), JSON.parse(JSON.stringify(spec)), spec.id);
    for (const L of ['tr', 'en'] as const) {
      const n = named(spec, TEXT[L]);
      assert.ok(TEXT[L].names[spec.id], `${spec.id} has no name in ${L}`);
      assert.ok(n.layers.every(l => !l.t?.startsWith('@') && l.t !== ''), `${spec.id} has words missing in ${L}`);
    }
    const [w, h] = SIZES[spec.size];
    for (const l of spec.layers) assert.ok(l.x >= 0 && l.y >= 0 && l.x + l.w <= w && l.y + l.h <= h, `${spec.id}: ${l.k} "${l.t ?? ''}" hangs over its card`);
  }
  for (const k of SKINS) assert.ok(SKIN[k] && PAGE.tr.skins[k] && PAGE.en.skins[k], k);
});

test('a code comes back as the widget it was made from; junk is no widget', () => {
  const s: Spec = { ...PRESETS[0].spec, id: 'own-1', name: 'Şirin ağaç', by: 'Ece' };
  assert.deepEqual(decode(encode(s)), s);
  for (const c of ['', 'foolmoon://widget/', 'foolmoon://widget/!!', 'foolmoon://pack/abc', 'foolmoon://widget/' + 'a'.repeat(50_000)]) assert.equal(decode(c), null);
});

test('what a widget from outside may hold is only what the drawing knows', () => {
  const s = clean({ id: '../x', name: 'a\u202eb', size: 'xl', skin: 'evil', accent: 'url(http://x)', to: 'soon', layers: [
    { k: 'script', x: 0, y: 0, w: 1, h: 1 }, null,
    { k: 'text', x: 1e9, y: NaN, w: -5, h: 9999, t: 'x'.repeat(999), tone: 'url(x)', font: 'Evil', zone: 'Mars/Base', size: 1e6, src: 'http://x', o: 0 },
    ...Array.from({ length: 60 }, () => ({ k: 'box', x: 0, y: 0, w: 9, h: 9 })),
  ] })!;
  assert.equal(s.id, 'x'); assert.equal(s.name, 'ab'); assert.equal(s.size, 's'); assert.equal(s.skin, 'smoke');
  assert.ok(!('accent' in s) && !('to' in s));
  assert.ok(s.layers.length <= 24);
  const t = s.layers[0];
  assert.equal(t.t!.length, 200); assert.equal(t.x, 160); assert.equal(t.y, 0); assert.equal(t.size, 160); assert.equal(t.o, 0.05);
  assert.ok(!('tone' in t) && !('zone' in t) && !('src' in t));
  assert.equal(clean({ layers: [] }), null);
  assert.deepEqual(cleanDesk('x').items, []);
  assert.equal(new Set(cleanDesk({ items: [1, 2].map(() => ({ key: 'a', spec: PRESETS[0].spec })) }).items.map(i => i.key)).size, 2);
});

test('a widget asks only for the news it shows', () => {
  const of = (id: string) => needsOf(PRESETS.find(p => p.spec.id === id)!.spec).sort();
  assert.deepEqual(of('dial'), ['min']);
  assert.deepEqual(of('rings'), ['sys']);
  assert.deepEqual(of('today'), ['min']);
  assert.ok(of('seconds').includes('sec'));
  assert.deepEqual(of('player'), ['media', 'song']);
});

test('ready-made layouts stay on the screen with nothing on top of anything, also on a small laptop', () => {
  for (const [W, H] of [[1366, 720], [1920, 1032], [2560, 1400]]) for (const s of SETS) {
    const at = layout(s, W, H, TEXT.tr).map(p => ({ ...p, w: SIZES[p.spec.size][0], h: SIZES[p.spec.size][1] }));
    at.forEach((a, i) => {
      assert.ok(a.x >= 0 && a.y >= 0 && a.x + a.w <= W && a.y + a.h <= H, `${s.id} at ${W}: ${a.spec.id}`);
      for (const b of at.slice(i + 1)) assert.ok(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, `${s.id} at ${W}×${H}: ${a.spec.id} and ${b.spec.id} overlap`);
    });
  }
});

test('new widgets go to a free place, and one put past the edge comes back', () => {
  const items: Placed[] = [];
  for (let i = 0; i < 12; i++) items.push({ key: 'k' + i, spec: PRESETS[0].spec, z: 1, ...spot(items, 's', 1920, 1032) });
  assert.equal(new Set(items.map(p => `${p.x},${p.y}`)).size, 12);
  const p = settle({ ...items[0], x: 5000, y: -40 }, 1366, 720);
  assert.ok(p.x + 160 <= 1366 && p.y === 0);
});

test('a widget let go of near another lines up with it', () => {
  const a: Placed = { key: 'a', spec: PRESETS[0].spec, x: 401, y: 101, z: 1 }, b: Placed = { ...a, key: 'b' };
  const near = rest({ ...b, x: 579, y: 95 }, [a, b], 1920, 1032);
  assert.deepEqual([near.x, near.y], [401 + 160 + 14, 101]);
  const far = rest({ ...b, x: 903, y: 700 }, [a, b], 1920, 1032);
  assert.deepEqual([far.x, far.y], [904, 704]);
});

test('a control is one of ours or none, takes any of the control centre’s sizes, and goes in a slot', () => {
  const of = (c: string) => ({ id: 'x', name: 'x', size: 'c', skin: 'liquid', layers: [{ k: 'ctl', c, x: 0, y: 0, w: 73, h: 73 }] });
  assert.equal(clean(of('format-disk')), null);
  const v = clean(of('volume'))!;
  assert.ok(isControl(v) && !isControl(PRESETS.find(p => p.spec.id === 'dial')!.spec));
  assert.deepEqual(needsOf(v), ['quick']);
  assert.deepEqual(needsOf(clean(of('lock'))!), []);
  const big = sized(v, 's');
  assert.deepEqual([big.size, big.layers[0].w, big.layers[0].h], ['s', 160, 160]);
  // four round ones fill the place of one small widget
  const items: Placed[] = [];
  for (let i = 0; i < 5; i++) items.push({ key: 'k' + i, spec: v, z: 1, ...spot(items, 'c', 1920, 1032) });
  assert.deepEqual(items.map(p => [p.x, p.y]), [[1823, 24], [1736, 24], [1823, 111], [1736, 111], [1823, 198]]);
  const put = rest({ ...items[0], key: 'n', x: 1240, y: 400 }, [], 1920, 1032);
  assert.deepEqual([put.x, put.y], [1823 - 87 * 7 + 0, 24 + 87 * 4]);
});
