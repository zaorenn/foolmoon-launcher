// The calculation page and the graph in the launcher (src/launcher/sheet.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { curve, graphOf, plot, sheet, ticks } from '../src/launcher/sheet.ts';
import { pick } from '../src/launcher/controls.ts';
import { diff } from '../src/launcher/diff.ts';

const say = (text: string, lang: 'tr' | 'en' = 'tr') => sheet(text, lang).map(l => (l.value === null ? '' : `${+l.value.toFixed(4)}${l.unit}`));

test('a page is worked out line by line, with names and totals', () => {
  assert.deepEqual(say('kira = 12.000 TL\nmarket: 3500 TL\ntoplam\ntoplam + %20\nkira + market'), ['12000₺', '3500₺', '15500₺', '18600₺', '15500₺']);
  assert.deepEqual(say('rent = $1,200\nfood: $350\ntotal\naverage\nprev / 2', 'en'), ['1200$', '350$', '1550$', '775$', '387.5$']);
  // an empty line or a heading begins a new total
  assert.deepEqual(say('5\n7\n\n# sonra\n1,5\n2\ntoplam'), ['5', '7', '', '', '1.5', '2', '3.5']);
  assert.deepEqual(say('yol = 450\nyol büyük = 900\nyol büyük / yol'), ['450', '900', '2']);
});

test('what is no sum stays words, and units are never wrong', () => {
  assert.deepEqual(say('Tatil bütçesi\n2027-01-15\n12/05/2026\nsin = 4\nbilinmeyen + 3'), ['', '', '', '4', '']);
  assert.deepEqual(say('a = 100 TL\nb = 20 TL\na / b\na * 3\na + $5'), ['100₺', '20₺', '5', '300₺', '']);
  assert.deepEqual(say('5 km to m\nprev + 1', 'en')[0], '5000m');
  assert.deepEqual(say('toplam\nönceki'), ['', '']);
});

test('a function is read and drawn', () => {
  assert.equal(graphOf('y = x^2'), 'x^2');
  assert.equal(graphOf('f(x)=2x+1'), '2x+1');
  assert.equal(graphOf('yarın = x'), null);
  const at = (s: string, x: number) => { const v = curve(s)!(x); return v === null ? null : +v.toFixed(6); };
  assert.equal(at('x^2 - 3', -4), 13);
  assert.equal(at('0,5x', 3), 1.5);
  assert.equal(at('x', -2), -2);
  assert.equal(at('2 x + 1', 2), 5);
  assert.equal(at('x sin x', 90), 90);
  assert.equal(at('sqrt(x)', -1), null);
  assert.equal(at('5', 1), 5);
  assert.equal(curve('merhaba x'), null);
  const p = plot(curve('1/x')!, -10, 10);
  assert.ok(p.hi < 20 && p.lo > -20, 'the pole does not flatten it');
  assert.deepEqual(ticks(-10, 10, 4), [-10, -5, 0, 5, 10]);
});

test('a control is found by any of its words', () => {
  const c = (name: string, path = '') => ({ id: name, name, path, keys: '', kind: 'menu' });
  const all = [c('Farklı kaydet', 'Dosya'), c('Kaydet', 'Dosya'), c('İndir')];
  assert.deepEqual(pick(all, 'kaydet').map(x => x.name), ['Kaydet', 'Farklı kaydet']);
  assert.deepEqual(pick(all, 'dosya fark').map(x => x.name), ['Farklı kaydet']);
  assert.deepEqual(pick(all, 'indir').map(x => x.name), ['İndir']);
});

test('two texts are compared word by word', () => {
  const s = (a: string, b: string) => diff(a, b).map(p => (p.t === 'same' ? p.s : p.t === 'in' ? `{+${p.s}}` : `{-${p.s}}`)).join('');
  assert.equal(s('toplantı saat 3te, salonda', 'toplantı saat 4te, büyük salonda'), 'toplantı saat {-3te}{+4te},{+ büyük} salonda');
  assert.equal(s('', 'yeni'), '{+yeni}');
  assert.equal(s('aynı', 'aynı'), 'aynı');
  // long texts: nothing is lost, and it is done at once
  const a = Array.from({ length: 4000 }, (_, i) => `satır ${i * 7} ${i % 13}\n`), b = a.filter((_, i) => i % 50).map((l, i) => (i % 90 ? l : 'x' + l));
  const t = performance.now(), d = diff(a.join(''), b.join(''));
  assert.ok(performance.now() - t < 1500);
  assert.equal(d.filter(p => p.t !== 'in').map(p => p.s).join(''), a.join(''));
  assert.equal(d.filter(p => p.t !== 'out').map(p => p.s).join(''), b.join(''));
});
