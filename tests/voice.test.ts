// What a spoken conversation reads from the words it hears. Run with `npm test`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { isGoodbye } from '../src/notch/bye';
import { speakable } from '../src/notch/speech';

test('a goodbye ends conversation mode', () => {
  for (const said of [
    'Tamam, bu kadar.', 'tamam bu kadar teşekkürler', 'Teşekkürler!', 'Sağol', 'sağ ol', 'Görüşürüz.',
    'İyi geceler', 'Şimdilik bu kadar.', 'Peki, teşekkür ederim.', 'kapat', 'Sus.',
    "That's all.", 'That’s it, thanks', 'Thank you very much!', 'OK, bye.', 'Never mind', 'Good night.',
  ]) assert.ok(isGoodbye(said), said);
});

test('anything more than a goodbye carries the conversation on', () => {
  for (const said of [
    'Teşekkürler, yarın hava nasıl?', 'Thanks, and what is on my calendar?', 'tamam', 'OK', 'evet',
    'kapat şu müziği', 'Stop the timer', 'stopwatch', 'bu kadarı yeter mi', 'Thanksgiving ne zaman?', '',
  ]) assert.ok(!isGoodbye(said), said);
});

test('a link is read by its words, its whole address left out, brackets and all', () => {
  assert.equal(speakable('See [Mercury](https://en.wikipedia.org/wiki/Mercury_(planet)) now.'), 'See Mercury now.');
  assert.equal(speakable('![map](https://a.com/b_(c).png) Here **it** is.'), 'Here it is.');
});
