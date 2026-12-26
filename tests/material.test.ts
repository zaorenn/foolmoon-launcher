// Moonstone (src/ui/material.ts): the sheet and the crate say what the engine says, words can be
// read on whatever was picked, and looks from before it arrive as they were meant.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { contrast, MATERIALS, resolve } from '../src/ui/material';
import { blocks } from '../src/ui/tokens';
import { LOOK, notchChoice, upgrade } from '../src/ui/look';
import { looks } from './looks';
import { coatOf, wearMark } from '../src/ui/logowear';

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
  for (const notch of ['pill', 'glass', 'frost', 'paper', 'minimal', 'grain'] as const) for (const material of MATERIALS) for (const notchColor of ['', '#f4f2ee', '#2e1113', '#808080']) {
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

test('words can be read on grain whatever the accent, white and black among them', () => {
  const hues = Array.from({ length: 24 }, (_, i) => `hsl${i * 15}`), accents = ['#ffffff', '#000000', '#808080', '#ffe14d', '#00ff66', '#2233ff'];
  for (const h of hues) for (const l of [0.3, 0.5, 0.75]) { const k = (n: number) => { const a = Math.min(l, 1 - l), t = (n + (+h.slice(3)) / 30) % 12; return Math.round(255 * (l - 0.9 * a * Math.max(-1, Math.min(t - 3, 9 - t, 1)))).toString(16).padStart(2, '0'); }; accents.push('#' + k(0) + k(8) + k(4)); }
  for (const accent of accents) for (const tint of [0.5, 1]) {
    const x = resolve({ base: 'blood', material: 'grain', accent, stone: '', finish: { tint }, ink: {} });
    for (const [ink, want] of [[x.tokens.ink1, 7], [x.tokens.ink2, 6], [x.tokens.ink3, 4.5], [x.tokens.accentInk, 4.5]] as const) for (const ground of [x.wash!.stops[0][1], x.tokens.raise, x.tokens.stone]) assert.ok(contrast(ink, ground) >= want, `${accent} ${tint}: ${ink} on ${ground} is ${contrast(ink, ground).toFixed(2)}`);
    assert.ok(contrast(x.tokens.ink1, '#000000') > 10, `${accent}: light words on dark grain`);
  }
});

test('the logo is dressed in every material, and is left as drawn in moonstone and FoolMoon’s red', () => {
  const at = (material: (typeof MATERIALS)[number], accent = '') => coatOf(resolve({ base: 'blood', material, accent, stone: '', finish: {}, ink: {} }));
  assert.equal(at('moonstone'), null);
  for (const file of ['launcher', 'launcher-small']) {
    const svg = read(`crates/foolmoon-core/kit/icons/${file}.svg`), seen = new Set([svg]);
    for (const m of MATERIALS) for (const accent of ['#3E8E9C', '#ffffff']) {
      const out = wearMark(svg, at(m, accent), 42);
      assert.ok(!/NaN|undefined/.test(out), `${file} ${m}`);
      assert.equal((out.match(/<g[ >]/g) ?? []).length, (out.match(/<\/g>/g) ?? []).length, `${file} ${m}`);
      seen.add(out);
    }
    assert.equal(seen.size, 1 + MATERIALS.length * 2, 'no two are the same');
  }
});
