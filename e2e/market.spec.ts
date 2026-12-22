// Settings ▸ Discover: a whole desktop is looked at first, taken in parts, and can be taken back.
import { test, expect, open, ANSWERS } from './tauri';
import type { Page } from '@playwright/test';

const ws = structuredClone(ANSWERS.winshell_status) as { moonfilesInstalled: boolean; dock: Record<string, unknown> };
ws.moonfilesInstalled = true;
const lookOf = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look') || '{}'));
const go = async (page: Page, answers: Record<string, unknown> = {}) => {
  const w = await open(page, 'settings', { size: [960, 800], answers: { winshell_status: ws, winshell_set_dock: ws, ...answers } });
  await page.locator('nav > button', { hasText: 'Discover' }).click();
  return w;
};

test('choosing a desktop only shows it; applying sets it, and undo brings the old one back', async ({ page }) => {
  const w = await go(page);
  const was = await lookOf(page);
  await page.locator('.mk-card', { hasText: 'Aurora' }).click();
  await expect(page.locator('.mk-name b')).toHaveText('Aurora');
  await expect(page.locator('.mk-top .ds-notch')).toHaveClass(/n-perch/);
  expect((await lookOf(page)).notch).toBe(was.notch);
  await page.getByRole('button', { name: 'Apply', exact: true }).click();
  await expect.poll(async () => (await lookOf(page)).notch).toBe('perch');
  expect((await w.calls()).filter(c => c.cmd === 'winshell_set_dock')).toHaveLength(1);
  // the page's own button, not the step back at the top of the window
  await page.locator('main').getByRole('button', { name: 'Undo', exact: true }).click();
  await expect.poll(async () => (await lookOf(page)).notch).not.toBe('perch');
  expect((await w.calls()).filter(c => c.cmd === 'winshell_set_dock')).toHaveLength(2);
});

test('a part switched off stays as it is', async ({ page }) => {
  const w = await go(page);
  await page.locator('.mk-card', { hasText: 'Aurora' }).click();
  await page.locator('.mk-part', { hasText: 'Notch' }).click();
  await page.locator('.mk-part', { hasText: /dock|taskbar/i }).click();
  await page.getByRole('button', { name: 'Apply', exact: true }).click();
  await expect.poll(async () => (await lookOf(page)).material).toBe('glass');
  expect((await lookOf(page)).notch).not.toBe('perch');
  expect((await w.calls()).some(c => c.cmd === 'winshell_set_dock')).toBe(false);
});

test('what others shared is listed, and a shelf not open yet says so', async ({ page }) => {
  const pack = { moonpack: 2, name: 'Tide', author: 'Ece', theme: { base: 'new', colors: {}, look: { notch: 'perch' } } };
  const w = await go(page);
  const people = page.locator('.mk-pick .seg button').nth(1);
  await people.click();
  await expect(page.locator('.mk-note')).toBeVisible();
  await w.answer('market_list', { items: [{ id: 'tide', name: 'Tide', author: 'Ece', about: 'Calm sea', tags: ['glass'], pack }], state: '' });
  await page.locator('.mk-note button').click();
  await page.locator('.mk-card', { hasText: 'Tide' }).click();
  await expect(page.locator('.mk-name')).toContainText('Ece');
});
