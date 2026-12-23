import assert from 'node:assert/strict';
import test from 'node:test';
import { toPal } from '../src/launcher/topal.ts';

const P = [{ id: '1', name: 'Elif' }, { id: '2', name: 'Ada' }, { id: '3', name: 'Ada Su' }, { id: '4', name: 'Çağrı İnce' }];
const got = (s: string) => { const r = toPal(s, P); return r && [r.pal?.name ?? '', r.text, r.part]; };

test('an @ and a name say who, and the rest is what is written', () => {
  assert.deepEqual(got('@elif geliyorum, 10 dakikaya'), ['Elif', 'geliyorum, 10 dakikaya', '']);
  assert.deepEqual(got('@Elif:  Selam!'), ['Elif', 'Selam!', '']);
  assert.deepEqual(got('@ada su yarın mı'), ['Ada Su', 'yarın mı', '']);
  assert.deepEqual(got('@ada suyu kapat'), ['Ada', 'suyu kapat', '']);
  assert.deepEqual(got('@cagri ince tamam'), ['Çağrı İnce', 'tamam', '']);
});

test('while the name is being typed, those it may be are looked for', () => {
  assert.deepEqual(got('@'), ['', '', '']);
  assert.deepEqual(got('@el'), ['', '', 'el']);
  assert.deepEqual(got('@ada'), ['', '', 'ada']);
  assert.deepEqual(got('@ada '), ['Ada', '', '']);
  assert.deepEqual(got('@veli selam'), ['', '', 'veli selam']);
});

test('without the @ only a colon after the name counts', () => {
  assert.deepEqual(got('elif: geliyorum'), ['Elif', 'geliyorum', '']);
  assert.equal(got('elif geliyorum'), null);
  assert.equal(got('https://elif.com'), null);
  assert.equal(got('note: elif'), null);
  assert.equal(toPal('@elif x', []), null);
});
