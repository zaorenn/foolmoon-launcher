import { expect, test } from '@playwright/test';
import { open } from './tauri';

test('one that fills the memory is told of as that', async ({ page }) => {
  await open(page, 'notch', { size: [680, 520], answers: { notch_hog: { at: Date.now(), hog: { pid: 9, name: 'render.exe', cpu: 2, mem: 38 } } } });
  await expect(page.locator('.stage .tmr.hogc').first()).toHaveAttribute('title', 'Memory is nearly full; render has 38% of it');
});

const hog = (at = Date.now()) => ({ at, hog: { pid: 4242, name: 'chrome.exe', cpu: 41 } });

async function openTray(w: { emit: (e: string, p?: unknown) => Promise<void> }, page: import('@playwright/test').Page) {
  await expect(async () => {
    await w.emit('notch-hover', true);
    await expect(page.locator('.hogcard')).toBeVisible({ timeout: 500 });
  }).toPass();
}

test('a busy program is named in the idle notch and closed from its card', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { notch_hog: hog(), hog_close: 'closed' } });
  const chip = page.locator('.stage .tmr.hogc').first();
  await expect(chip).toContainText('chrome');
  await expect(chip).toContainText('41%');
  await openTray(w, page);
  await page.locator('.hogcard').getByRole('button', { name: 'Close' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'hog_close').map(c => c.args)).toEqual([{ pid: 4242, name: 'chrome.exe', force: false }]);
  await expect(page.locator('.hogcard')).toHaveCount(0);
});

test('one that will not close can be forced, and one can be left alone for good', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { notch_hog: hog(), hog_close: 'still' } });
  await openTray(w, page);
  const card = page.locator('.hogcard');
  await card.getByRole('button', { name: 'Close' }).click();
  await expect(card).toContainText('it may be asking to save');
  await w.answer('hog_close', 'closed');
  await card.getByRole('button', { name: 'Force Close' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'hog_close').map(c => (c.args as { force: boolean }).force)).toEqual([false, true]);
  await expect(card).toHaveCount(0);
  // another one: left alone
  await w.emit('hog', { at: Date.now(), hog: { pid: 77, name: 'render.exe', cpu: 63 } });
  await expect(card).toContainText('render');
  await card.getByRole('button', { name: 'Leave It' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'hog_quiet').map(c => c.args)).toEqual([{ name: 'render.exe' }]);
  await expect(card).toHaveCount(0);
});

test('what a MoonTask that is gone left is not shown', async ({ page }) => {
  await open(page, 'notch', { size: [680, 520], answers: { notch_hog: hog(Date.now() - 5 * 60_000) } });
  await expect(page.locator('.stage .pill')).toBeVisible();
  await page.waitForTimeout(400);
  await expect(page.locator('.stage .tmr.hogc')).toHaveCount(0);
});
