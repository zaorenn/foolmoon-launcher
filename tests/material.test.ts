// Moonstone (src/ui/material.ts): the sheet and the crate say what the engine says, words can be
// read on whatever was picked, and looks from before it arrive as they were meant.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { contrast, MATERIALS, resolve } from '../src/ui/material';
import { blocks } from '../src/ui/tokens';
import { LOOK, notchChoice, upgrade } from '../src/ui/look';
import { looks } from './looks';

const read = (p: string) => readFileSync(new URL('../' + p, import.meta.url), 'utf8').replace(/\r\n/g, '\n');

test('tokens.css and the crate’s looks are what the engine works out (npm run tokens)', () => {
  const css = read('src/ui/tokens.css');
  for (const [name, body] of Object.entries(blocks())) {
    const a = `/* ${name}:start */\n`, i = css.indexOf(a);
    assert.ok(i >= 0, name);
    assert.equal(css.slice(i + a.length, css.indexOf(`\n/* ${name}:end */`)), body, name);
  }
  assert.deepEqual(JSON.parse(read('crates/foolmoon-core/tests/looks.json')), JSON.parse(JSON.stringify(looks())));
});

test('the notch can be read in every style, on every colour offered for it', () => {
  for (const notch of ['pill', 'glass', 'frost', 'paper', 'minimal'] as const) for (const material of MATERIALS) for (const notchColor of ['', '#f4f2ee', '#2e1113', '#808080']) {
    const t = resolve(notchChoice({ ...LOOK, notch, material, notchColor }, { base: 'blood', colors: {} })).tokens;
    for (const [ink, want] of [[t.ink1, 7], [t.ink2, 4.5], [t.ink3, 4.5], [t.accentInk, 4.5]] as const) assert.ok(contrast(ink, t.stone) >= want, `${notch} ${material} ${notchColor}: ${ink} on ${t.stone}`);
  }
});

test('older looks keep what was chosen in them', () => {
  const up = (o: object) => upgrade(o);
  assert.equal(up({ material: 'glass', opacity: 0.72 }).material, 'moonstone', 'what everyone had');
  assert.deepEqual([up({ material: 'glass', opacity: 0.5 }).material, up({ material: 'glass', opacity: 0.5 }).finish?.clear], ['glass', 0.5]);
  assert.equal(up({ material: 'paper', paper: '#efe8da' }).material, 'paper');
  assert.deepEqual([up({ material: 'neumorph', paper: '#e7ebf0' }).material, up({ material: 'neumorph', paper: '#22262c' }).material], ['ceramic', 'moonstone']);
  assert.equal(up({ material: 'crystal' }).material, 'crystal', 'only the new launcher has crystal: named alone it is still crystal');
});
