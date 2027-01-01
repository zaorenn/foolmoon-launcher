import { expect, test } from '@playwright/test';
import { clockAhead } from '../src/notch/face';
import { open } from './tauri';

type Cell = [number, number];
type Slot = { x: number; y: number; w: number; h: number; cells: Cell[] };

test('what the clock will say is known until something other than its digits changes', () => {
  const tr = (d: Date) => d.toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' }), en = (d: Date) => d.toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });
  const at = (h: number, m: number, s = 0) => new Date(2027, 0, 2, h, m, s);
  const a = clockAhead(at(9, 58, 30), tr, 1440);
  expect([a.minutes.slice(0, 3), a.minutes.length, a.secs]).toEqual([['0958', '0959', '1000'], 842, 842 * 60 - 30]);
  // 9:59 AM is shorter than 10:00 AM, and noon brings other words
  expect(clockAhead(at(9, 58), en, 1440).minutes).toEqual(['958', '959']);
  expect(clockAhead(at(11, 59), en, 1440).minutes).toEqual(['1159']);
  expect(clockAhead(at(9, 0), tr, 30).minutes).toHaveLength(30);
});

for (const face of ['', 'serif', 'mono', 'tech', 'soft'] as const)
  test(`a closed notch leaves its picture and the digits for it (${face || 'its own letters'})`, async ({ page }) => {
    await page.addInitScript(f => localStorage.setItem('fm.look', JSON.stringify({ v: 2, notchFace: f })), face);
    const w = await open(page, 'notch', { size: [1160, 660], answers: { notch_face: true, notch_sheet: true } });
    await expect(page.locator('.pill .clock')).toBeVisible();
    await expect.poll(async () => { await w.emit('notch-rest', 0); await page.waitForTimeout(300); return (await w.calls()).some(c => c.cmd === 'notch_sheet'); }).toBe(true);
    const calls = await w.calls(), asked = calls.find(c => c.cmd === 'notch_face')!.args as { clock: { minutes: string[]; shown: string } };
    const slots = (calls.find(c => c.cmd === 'notch_sheet')!.args as { slots: Slot[] }).slots;
    // (1:22 has one digit less than 10:22)
    expect(asked.clock.shown).toMatch(/^\d{3,4}$/);
    expect(slots).toHaveLength(asked.clock.shown.length);
    // each place has room for the widest digit, and every digit stands in the middle of it: the clock does not jump when a minute goes by
    const wide = await page.evaluate(() => { const at = [...document.querySelectorAll('body>div>span')].filter(s => /^\d$/.test(s.textContent ?? '')); return at.map(s => s.getBoundingClientRect().width); });
    expect(wide).toHaveLength(slots.length * 10);
    const off = await page.evaluate(sl => [...document.querySelectorAll('body>div>span')].map((s, i) => { const b = s.getBoundingClientRect(), p = sl[Math.floor(i / 10)]; return Math.abs(b.left + b.width / 2 - p.cells[i % 10][0] - p.w / 2); }), slots);
    expect(Math.max(...off)).toBeLessThan(1);
    expect(Math.min(...slots.map(s => s.w))).toBeGreaterThan(Math.max(...wide));
  });

test('a page that is wanted again meanwhile has its clock back', async ({ page }) => {
  const w = await open(page, 'notch', { size: [1160, 660], answers: { notch_face: true, notch_sheet: false } });
  await expect.poll(async () => { await w.emit('notch-rest', 0); await page.waitForTimeout(300); return (await w.calls()).some(c => c.cmd === 'notch_sheet'); }).toBe(true);
  await expect.poll(() => page.evaluate(() => [document.querySelectorAll('body>div>span').length, (CSS as unknown as { highlights: Map<string, unknown> }).highlights.size])).toEqual([0, 0]);
});

test('with a song, a timer or the pointer on it the page stays', async ({ page }) => {
  const w = await open(page, 'notch', { size: [1160, 660], answers: { notch_face: true, notch_sheet: true } });
  const asked = async () => { await w.emit('notch-rest', 0); await page.waitForTimeout(150); return (await w.calls()).filter(c => c.cmd === 'notch_face').length; };
  await expect(page.locator('.pill .clock')).toBeVisible();
  await w.emit('notch-hover', true);
  await page.waitForTimeout(100);
  expect(await asked()).toBe(0);
  await w.emit('notch-hover', false);
  await w.emit('media', { title: 'A', artist: 'B', playing: true, position: 0, duration: 100 });
  await expect(page.locator('.pill.playing')).toBeVisible();
  expect(await asked()).toBe(0);
});
