// Tek tıkla temizlik: one card in the System tab frees what the family knows is waste (src-tauri/src/clean.rs).
import { test, expect, open } from './tauri';

const GB = 1 << 30, MB = 1 << 20;

async function sys(page: import('@playwright/test').Page, answers: Record<string, unknown>) {
  // the System tab is the user's choice (off at first)
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, sys: true, tabs: ['now', 'agent', 'shelf', 'weather', 'clip', 'focus', 'sys'] })));
  const w = await open(page, 'notch', { size: [680, 460], answers });
  await expect(async () => {
    await w.emit('notch-keys');
    await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
  }).toPass();
  await page.getByRole('button', { name: 'System', exact: true }).click();
  return w;
}

test('the card says what can be freed and frees only what is chosen', async ({ page }) => {
  const scan = { temp: { bytes: 2 * GB, count: 900 }, leftovers: { bytes: 300 * MB, count: 2 }, bin: { bytes: 0, count: 0 } };
  const w = await sys(page, { clean_scan: scan, clean_run: 300 * MB });
  const card = page.locator('.clean');
  await expect(card).toContainText('2.3 GB can be freed');
  // the empty Recycle Bin is not offered
  await expect(card.locator('.clpart')).toHaveCount(2);
  await card.getByRole('button', { name: /Temporary/ }).click();
  await expect(card).toContainText('300 MB can be freed');
  await card.getByRole('button', { name: 'Clean', exact: true }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'clean_run').map(c => c.args)).toEqual([{ what: ['leftovers'] }]);
});

test('a busy program is in the same card, closed with one press; nothing to free and nothing busy shows no card', async ({ page }) => {
  const none = { temp: { bytes: 0, count: 0 }, leftovers: { bytes: 0, count: 0 }, bin: { bytes: 0, count: 0 } };
  const w = await sys(page, { clean_scan: none, notch_hog: { at: Date.now(), hog: { pid: 42, name: 'render.exe', cpu: 63 } }, hog_close: 'closed' });
  const card = page.locator('.clean');
  await expect(card).toContainText('render is using 63% of the processor');
  await card.getByRole('button', { name: 'Close', exact: true }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'hog_close').map(c => c.args)).toEqual([{ pid: 42, name: 'render.exe', force: false }]);
});

test('with nothing to free and nothing busy there is no card', async ({ page }) => {
  const none = { temp: { bytes: 0, count: 0 }, leftovers: { bytes: 0, count: 0 }, bin: { bytes: 0, count: 0 } };
  await sys(page, { clean_scan: none });
  await page.waitForTimeout(300);
  await expect(page.locator('.clean')).toHaveCount(0);
});
