// What the notch reads out of a message by itself (src/notch/smart.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { codeIn, linkIn, quick, refuses, laters } from '../src/notch/smart.ts';

test('a one-time code is found, and what only looks like one is not', () => {
  assert.equal(codeIn('Doğrulama kodunuz: 482913. Kimseyle paylaşmayın.'), '482913');
  assert.equal(codeIn('G-120784 is your Google verification code.'), '120784');
  assert.equal(codeIn('Onay kodu 482 913, 3 dakika geçerli'), '482913');
  assert.equal(codeIn('1250 TL tutarındaki işleminiz için şifreniz 7741'), '7741');
  assert.equal(codeIn('Your code expires at 10:45. Code: 55102'), '55102');
  assert.equal(codeIn('Akşam 1930 gibi gelirim'), null, 'no word for a code');
  assert.equal(codeIn('Kod yazdım 2026 yılında'), null, 'a year');
  assert.equal(codeIn('Şifre değişti, 1.250,00 TL çekildi'), null, 'money');
  assert.equal(codeIn(''), null);
});

test('a link is taken without the full stop after it', () => {
  assert.equal(linkIn('Bak: https://example.com/a?b=1.'), 'https://example.com/a?b=1');
  assert.equal(linkIn('(http://x.org/y)'), 'http://x.org/y');
  assert.equal(linkIn('link yok'), null);
});

test('the short answers fit the message and its language', () => {
  assert.deepEqual(quick('geliyor musun?', 'tr'), ['Evet', 'Hayır', 'Birazdan yazarım']);
  assert.equal(quick('Neredesin', 'tr')[0], 'Yoldayım');
  assert.equal(quick('çok teşekkürler!', 'tr')[0], 'Rica ederim');
  assert.equal(quick('Are you coming?', 'en')[0], 'Yes');
  assert.equal(quick('Are you coming?', 'tr')[0], 'Yes', 'answered in the language it was asked in');
  assert.equal(quick('geliyor musun?', 'en')[0], 'Evet');
  assert.equal(quick('I’m at the door', 'en')[0], 'OK', 'an English I is no Turkish letter');
  assert.equal(quick('Is it ready?', 'en')[0], 'Yes');
  assert.deepEqual(quick('Doğrulama kodunuz 482913', 'tr'), [], 'nobody answers a code');
  assert.ok(quick('toplantı saat kaçta?', 'tr').length <= 3);
  assert.deepEqual(quick('', 'tr'), []);
});

test('a call’s refusing button is known in both languages', () => {
  assert.ok(refuses('Reddet') && refuses('Decline') && refuses('Hang up'));
  assert.ok(!refuses('Cevapla') && !refuses('Answer'));
});

test('a notification can come back at times that are still ahead', () => {
  const ids = (h: number, m = 0) => laters(new Date(2026, 11, 23, h, m)).map(l => l.id).join(' ');
  assert.equal(ids(10), 'ten hour evening morning');
  // an hour and a half before eight "this evening" is as good as "in an hour"
  assert.equal(ids(18, 45), 'ten hour morning');
  assert.equal(new Date(laters(new Date(2026, 11, 23, 23)).at(-1)!.at).getDate(), 24);
  // at two in the night the morning is today's, and the evening is far away
  const night = laters(new Date(2026, 11, 23, 2));
  assert.deepEqual([night.map(l => l.id).join(' '), new Date(night.at(-1)!.at).getDate(), new Date(night.at(-1)!.at).getHours()], ['ten hour morning', 23, 9]);
});
