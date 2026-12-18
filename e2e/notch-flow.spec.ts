import { expect, test } from '@playwright/test';
import { open } from './tauri';

// Ay Akışı: what a family app was last doing, offered in the notch to go on with it.
const page1 = (at = Date.now() - 4 * 60_000) => ({ app: 'moonbrowser', name: 'MoonBrowser', title: 'Learn Rust', sub: 'https://rust-lang.org/learn', at });
const folder = (at = Date.now() - 90 * 60_000) => ({ app: 'moonfiles', name: 'MoonFiles', title: 'Music', sub: 'C:\\Users\\ada\\Music', at });

async function hover(w: { emit: (e: string, p?: unknown) => Promise<void> }, page: import('@playwright/test').Page, sel: string) {
  await expect(async () => {
    await w.emit('notch-hover', true);
    await expect(page.locator(sel)).toBeVisible({ timeout: 500 });
  }).toPass();
}

test('the latest thing an app was doing is offered, and Continue opens it there', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { flow_list: [page1(), folder()], flow_open: null } });
  await hover(w, page, '.flowcard');
  const card = page.locator('.flowcard');
  await expect(card).toContainText('Learn Rust');
  await expect(card).toContainText('MoonBrowser · 4 min');
  await card.getByRole('button', { name: 'Continue' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'flow_open').map(c => c.args)).toEqual([{ app: 'moonbrowser' }]);
  // gone on with: the next one comes forward
  await expect(card).toContainText('Music');
  await expect(card).toContainText('MoonFiles · 2 h');
});

test('hidden stays hidden until the app does something new, which the notch hears of', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { flow_list: [page1()] } });
  await hover(w, page, '.flowcard');
  await page.locator('.flowcard').getByRole('button', { name: 'Hide' }).click();
  await expect(page.locator('.flowcard')).toHaveCount(0);
  await w.emit('flow', [page1(Date.now())]);
  await expect(page.locator('.flowcard')).toContainText('Learn Rust');
  await expect(page.locator('.flowcard')).toContainText('1 min');
});

test('a busy program comes first', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 520], answers: { flow_list: [page1()], notch_hog: { at: Date.now(), hog: { pid: 9, name: 'chrome.exe', cpu: 41 } } } });
  await hover(w, page, '.hogcard');
  await expect(page.locator('.flowcard')).toHaveCount(0);
});
