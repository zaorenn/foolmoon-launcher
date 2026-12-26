// Who answers and what a message carries, in the conversations window.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { partsOf, shortModel, some, withFiles } from '../src/chat/parts';
import { slideOf } from '../src/notch/slide';

test('a model is named without its maker', () => {
  assert.equal(shortModel('deepseek/deepseek-v4:free'), 'deepseek-v4');
  assert.equal(shortModel('C:\\models\\qwen3-8b.GGUF'), 'qwen3-8b');
  assert.equal(shortModel('qwen3:8b'), 'qwen3:8b');
  assert.equal(shortModel(''), '');
  assert.ok(shortModel('x'.repeat(80)).length <= 30);
});

test('files go under the words and are drawn apart from them', () => {
  const f = ['C:\\a\\plan.txt', 'C:\\b\\moon.png'];
  assert.equal(withFiles('look', [], 'Files', false), 'look');
  assert.equal(withFiles('look', f, 'Files', true), 'look\nFiles: plan.txt · moon.png');
  assert.deepEqual(partsOf(withFiles('look', f, 'Dosyalar', false)), { words: 'look', files: f });
  assert.deepEqual(partsOf('Files: a list I made'), { words: 'Files: a list I made', files: [] });
});

test('the list of models holds the one in use and says how many it left out', () => {
  const l = ['a/one', 'a/two', 'b/one-mini'];
  assert.deepEqual(some(l, '', 'b/one-mini', 2), { list: ['b/one-mini', 'a/one'], more: 1 });
  assert.deepEqual(some(l, 'one B', '', 9), { list: ['b/one-mini'], more: 0 });
});

test('a long line slides so that the word being said is near the middle, and never past its ends', () => {
  assert.equal(slideOf(300, 400, 250, 300), 0);
  assert.equal(slideOf(1000, 400, 0, 40), 0);
  assert.equal(slideOf(1000, 400, 480, 520), 300);
  assert.equal(slideOf(1000, 400, 960, 1000), 600);
});
