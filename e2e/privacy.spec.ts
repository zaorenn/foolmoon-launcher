// Settings ▸ Privacy: the four levels; the last one asks first. And what MoonCall says while it is on.
import { expect, test } from '@playwright/test';
import { SNAP } from './callers';
import { open } from './tauri';

const set = (l: { cmd: string; args: unknown }[]) => l.filter(c => c.cmd === 'veil_set').map(c => c.args);

test('a level is chosen, and the new moon asks first', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1100, 1000], answers: { veil_get: 'half', veil_set: { level: 'new', left: true } } });
  await page.locator('nav').getByText('Privacy', { exact: true }).click();
  await expect(page.getByRole('radio')).toHaveCount(4);
  await expect(page.getByRole('radio', { name: 'Half Moon' })).toHaveAttribute('aria-checked', 'true');
  if (process.env.OUT) { await page.waitForTimeout(500); await page.screenshot({ path: process.env.OUT + '/veil.png', fullPage: true }); }
  await page.getByRole('radio', { name: 'New Moon' }).click();
  expect(set(await app.calls())).toEqual([]);
  await page.getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByRole('button', { name: 'Go to New Moon' })).toHaveCount(0);
  await page.getByRole('radio', { name: 'New Moon' }).click();
  await page.getByRole('button', { name: 'Go to New Moon' }).click();
  await expect(page.getByRole('radio', { name: 'New Moon' })).toHaveAttribute('aria-checked', 'true');
  // the profile that could not be taken away is not kept quiet about
  await expect(page.getByRole('alert')).toContainText('could not be deleted from the server');
  expect(set(await app.calls())).toEqual([{ level: 'new' }]);
});

test('the others are chosen at once', async ({ page }) => {
  const app = await open(page, 'settings', { size: [1100, 1000], answers: { veil_get: 'new', veil_set: { level: '', left: false } } });
  await page.locator('nav').getByText('Privacy', { exact: true }).click();
  await page.getByRole('radio', { name: 'Full Moon' }).click();
  await expect(page.getByRole('radio', { name: 'Full Moon' })).toHaveAttribute('aria-checked', 'true');
  expect(set(await app.calls())).toEqual([{ level: 'full' }]);
});

test('MoonCall says why it is off at the new moon', async ({ page }) => {
  const call = await open(page, 'call', { size: [1000, 700], answers: { call_state: { ...SNAP, runs: false, veil: 'new' } } });
  await page.locator('.asked .act.main').click();
  await expect.poll(async () => (await call.calls()).filter(c => c.cmd === 'settings_open').map(c => c.args)).toEqual([{ page: 'privacy' }]);
  await expect(page.locator('.cw')).toContainText('New Moon is on');
  await expect(page.getByRole('button', { name: 'Privacy settings' })).toBeVisible();
  if (process.env.OUT) await page.screenshot({ path: process.env.OUT + '/veilcall.png' });
});
