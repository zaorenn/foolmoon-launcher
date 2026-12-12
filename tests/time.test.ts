// Calendar days around a change of the clocks. Run with `npm test`.
process.env.TZ = 'Europe/Berlin';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { daysAgo } from '../src/ui/time';

test('yesterday stays yesterday the day after the clocks change', () => {
  const at = (mo: number, d: number, h: number) => new Date(2026, mo - 1, d, h).getTime();
  // summer time began on Sunday 29 March 2026 in Berlin, a day of 23 hours
  assert.equal(daysAgo(at(3, 29, 1), at(3, 30, 9)), 1);
  assert.equal(daysAgo(at(3, 29, 23), at(3, 30, 0)), 1);
  // and winter time on Sunday 25 October, a day of 25 hours
  assert.equal(daysAgo(at(10, 25, 12), at(10, 26, 9)), 1);
  assert.equal(daysAgo(at(10, 25, 0), at(10, 25, 23)), 0);
  // a week back across the change
  assert.equal(daysAgo(at(3, 23, 12), at(3, 30, 12)), 7);
});
