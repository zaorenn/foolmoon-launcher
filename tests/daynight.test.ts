import { test } from 'node:test';
import assert from 'node:assert/strict';
import { nextLook, parse, phaseAt } from '../src/ui/daynight.ts';

const at = (h: number, m = 0) => new Date(2026, 11, 22, h, m);

test('the day is between sunrise and sunset, or between the hours chosen', () => {
  const sun = { date: '2026-12-22', up: '08:14', down: '17:38' }, d = parse('{"on":true}');
  assert.deepEqual([at(8, 13), at(8, 14), at(17, 37), at(17, 38)].map(t => phaseAt(t, d, sun)), ['night', 'day', 'day', 'night']);
  assert.deepEqual([at(6, 59), at(7), at(18, 59), at(19)].map(t => phaseAt(t, d, null)), ['night', 'day', 'day', 'night'], 'without the sun, the hours');
  const h = parse('{"on":true,"by":"hours","from":"10:00","to":"22:30"}');
  assert.deepEqual([at(9, 59), at(10), at(22, 29), at(22, 30)].map(t => phaseAt(t, h, sun)), ['night', 'day', 'day', 'night']);
});

test('a day may go past midnight, and hours that say nothing count as seven to seven', () => {
  const late = parse('{"by":"hours","from":"11:00","to":"02:00"}');
  assert.deepEqual([at(1, 59), at(2), at(11), at(23)].map(t => phaseAt(t, late, null)), ['day', 'night', 'day', 'day']);
  const none = parse('{"by":"hours","from":"08:00","to":"08:00"}');
  assert.deepEqual([at(3), at(12)].map(t => phaseAt(t, none, null)), ['night', 'day']);
  assert.equal(parse('not json').on, false);
});

test('a notch that rests is back when the other look is due', () => {
  const h = parse('{"on":true,"by":"hours","from":"10:00","to":"22:30"}');
  assert.deepEqual([at(9, 59), at(10), at(22, 30)].map(t => nextLook(t, h, null)), [60, 12.5 * 3600, 11.5 * 3600]);
  assert.equal(nextLook(at(9), parse('{}'), null), null);
  assert.equal(nextLook(at(9), parse('{"on":true,"by":"hours","from":"08:00","to":"08:00"}'), null), null, 'hours that are never due');
});
