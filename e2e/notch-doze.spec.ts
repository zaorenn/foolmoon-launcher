import { expect, test } from '@playwright/test';
import { open } from './tauri';

// (src-tauri/src/doze.rs lets the page go when it says that it can)
test('the notch lets its page go while it has stepped aside, and only then', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: {} });
  const rests = async () => { await w.emit('notch-rest', 0); await page.waitForTimeout(80); return (await w.calls()).filter(c => c.cmd === 'notch_rest'); };
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'notch_ready')).toBe(true);
  expect(await rests(), 'it shows').toEqual([]);
  await w.emit('notch-front', 'app');
  await expect(page.locator('.stage')).toHaveClass(/away/);
  await expect.poll(async () => (await rests()).at(-1)?.args).toMatchObject({ back: ['desk', 'site'], until: null, kept: { panel: 'now' } });
  const n = (await rests()).length;
  await w.emit('notch-rest', 60);
  // somebody's download is on its way: its end is told here
  await w.emit('downloads', { at: Date.now(), active: 1, done: 1, total: 9, speed: 1, finished: null });
  await page.waitForTimeout(80);
  expect((await rests()).length).toBe(n);
});

test('what was put off stays put off when the page is made again', async ({ page }) => {
  await page.addInitScript(() => { (window as unknown as { __kept: unknown }).__kept = { later: '9.9.9' }; });
  const w = await open(page, 'notch', { size: [680, 520], answers: {} });
  await w.emit('update-available', { version: '9.9.9' });
  await page.waitForTimeout(200);
  await expect(page.locator('.msg.upd')).toHaveCount(0);
  await w.emit('update-available', { version: '9.9.10' });
  await expect(page.locator('.msg.upd')).toBeVisible();
});
