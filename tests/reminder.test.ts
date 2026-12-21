import test from 'node:test';
import assert from 'node:assert/strict';
import { parseReminder } from '../src/notch/reminder.ts';

test('parses Turkish and English relative reminders', () => {
  assert.deepEqual(parseReminder('20 dk mola'), { duration: '1200s', label: 'mola' });
  assert.deepEqual(parseReminder('1.5 saat kitap oku'), { duration: '5400s', label: 'kitap oku' });
  assert.deepEqual(parseReminder('90 sn çay'), { duration: '90s', label: 'çay' });
  assert.deepEqual(parseReminder('15m break'), { duration: '900s', label: 'break' });
  assert.deepEqual(parseReminder('call mum 2h'), { duration: '7200s', label: 'call mum' });
});

test('parses clock-time reminders rolling to tomorrow when passed', () => {
  const now = new Date('2026-12-21T16:00:00');
  assert.deepEqual(parseReminder('18:30 toplantı', now), { duration: '9000s', label: 'toplantı' });
  const past = parseReminder('15:00 ilaç', now);
  assert.equal(past?.label, 'ilaç');
  assert.equal(past?.duration, `${23 * 3600}s`);
  assert.equal(parseReminder('just text'), null);
});
