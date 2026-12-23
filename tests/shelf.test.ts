// The shelf's gate: what an issue offers, and the list it goes into.
import test from 'node:test';
import assert from 'node:assert/strict';
import { added, idOf, offered } from '../scripts/shelf.mjs';
import { TAGS } from '../scripts/shelf.mjs';
import { readFileSync } from 'node:fs';
import { encode } from '../src/widgets/spec.ts';

const pack = (p: object) => 'foolmoon://pack/' + Buffer.from(JSON.stringify(p)).toString('base64url');
const TIDE = pack({ moonpack: 2, name: 'Gece Yarısı', author: 'Ece', theme: { base: 'new', colors: {}, look: {} } });
const DIAL = encode({ v: 1, id: 'own-1', name: 'Harbour', size: 's', skin: 'smoke', layers: [{ k: 'dial', x: 30, y: 30, w: 100, h: 100 }] });

test('an issue offers a look or a widget, with a line about it and tags that exist', () => {
  const o = offered(`${TIDE}\r\n\r\nabout: Calm   sea\u0007 at night\r\ntags: glass, calm, <script>\r\n`);
  assert.deepEqual(o, { code: TIDE, about: 'Calm sea at night', tags: ['glass', 'calm'], kind: 'look', name: 'Gece Yarısı', by: 'Ece' });
  assert.deepEqual(offered(`${DIAL}\nby: Ada`), { code: DIAL, about: '', tags: [], kind: 'widget', name: 'Harbour', by: 'Ada' });
  // the same ones Discover knows
  const known = /export const TAGS: Tag\[\] = \[([^\]]+)\]/.exec(readFileSync('src/settings/scenes.ts', 'utf8'))![1];
  assert.deepEqual(TAGS, [...known.matchAll(/'(\w+)'/g)].map(m => m[1]));
});

test('what is no code, no look, or carries a pet is not taken', () => {
  for (const bad of ['', null, 'hello', 'foolmoon://pack/!!!', 'foolmoon://pack/aGk', 'foolmoon://widget/aGk', pack({ moonpack: 2, name: '' , theme: {} }), pack({ moonpack: 2, name: 'x', theme: {}, pet: { name: 'p' } })]) assert.ok('error' in offered(bad as string), String(bad));
});

test('the list grows at the top, a code is on it once and a name that is taken gets a number', () => {
  const o = offered(TIDE) as Exclude<ReturnType<typeof offered>, { error: string }>;
  const one = added({ v: 1, items: [] }, o);
  assert.equal(one.id, 'gece-yarisi');
  assert.equal(added(one.list, o).was, true);
  const two = added(one.list, { ...o, code: pack({ moonpack: 2, name: 'Gece Yarısı', theme: {}, author: 'x' }) });
  assert.equal(two.id, 'gece-yarisi-2');
  assert.deepEqual(two.list.items.map((i: { id: string }) => i.id), ['gece-yarisi-2', 'gece-yarisi']);
  assert.equal(idOf('  Çok $ Güzel!! '), 'cok-guzel');
});
