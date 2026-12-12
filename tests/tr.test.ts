// Turkish endings on names and numbers follow how they are said. Run with `npm test`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { dative, possessive } from '../src/i18n/tr';

test('to a name: the ending follows how it is said', () => {
  assert.equal(dative('MoonAgent'), 'MoonAgent’e');
  assert.equal(dative('Claude Code'), 'Claude Code’a');
  assert.equal(dative('Gemini CLI'), 'Gemini CLI’a');
  assert.equal(dative('Codex'), 'Codex’e');
  assert.equal(dative('Gemini'), 'Gemini’ye');
  assert.equal(dative('Ay'), 'Ay’a');
  assert.equal(dative('Moon'), 'Moon’a');
  assert.equal(dative('Işık'), 'Işık’a');
});

test('a share of a number: the ending follows its last spoken word', () => {
  assert.equal(possessive('0,6'), '0,6’sı');
  assert.equal(possessive('1'), '1’i');
  assert.equal(possessive('3'), '3’ü');
  assert.equal(possessive('9'), '9’u');
  assert.equal(possessive('40'), '40’ı');
  assert.equal(possessive('12,5'), '12,5’i');
  assert.equal(possessive('100'), '100’ü');
  assert.equal(possessive('2000'), '2000’i');
  assert.equal(possessive('0'), '0’ı');
});
