// What the chat and the notch do with an answer's Markdown when there is no room to draw it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { plain } from '../src/chat/plain';

test('a preview drops the marks and keeps the words on one line', () => {
  assert.equal(plain('Saturday in **Istanbul** looks sunny.\n\n- Morning: 9 °C\n- Afternoon: 14 °C'), 'Saturday in Istanbul looks sunny. • Morning: 9 °C • Afternoon: 14 °C');
  assert.equal(plain('## Steps\n1. Open `settings.json`\n2. See [the docs](https://example.com)'), 'Steps • Open settings.json • See the docs');
  assert.equal(plain('- first\n- second'), 'first • second');
  assert.equal(plain('> quoted *softly*'), 'quoted softly');
  // an address with brackets in it goes whole
  assert.equal(plain('See [Mercury](https://en.wikipedia.org/wiki/Mercury_(planet)).'), 'See Mercury.');
  // a sum is not italics
  assert.equal(plain('2 * 3 = 6'), '2 * 3 = 6');
});
