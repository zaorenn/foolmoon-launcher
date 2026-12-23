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

test('a card on the shelf is recognised, and tried with one press', async ({ page }) => {
  const at = Date.now(), file = (name: string, added: number) => ({ kind: 'file', path: 'C:\\Users\\ada\\' + name, name, dir: false, size: 90_000, exists: true, added, from: '', thumb: null });
  const code = 'foolmoon://pack/' + 'x'.repeat(40);
  const w = await open(page, 'notch', { answers: {
    shelf_list: [file('kart.png', at - 5000), file('notlar.pdf', at)],
    postcard_read: code,
    market_peek: { moonpack: 2, name: 'Bakır Gece', author: 'Elif', theme: { base: 'new', colors: { acc: '#D98A3A', ink: '#f4e8dc' }, look: { accent: '#D98A3A', stone: '#2a1d12' } } },
  } });
  await expect(async () => { await w.emit('notch-hover', true); await expect(page.locator('.tabs, .pager').first()).toBeVisible({ timeout: 500 }); }).toPass();
  await page.locator('[data-tab=shelf], [title=Shelf], [aria-label=Shelf]').first().click();
  await expect(page.locator('.found')).toContainText('Bakır Gece · Look · Elif');
  await page.waitForTimeout(400);
  await page.screenshot({ path: test.info().outputPath('found.png'), clip: { x: 340, y: 0, width: 600, height: 300 } });
  await page.locator('.found').getByRole('button', { name: 'Try It' }).click();
  expect((await w.calls()).find(c => c.cmd === 'settings_open')?.args).toEqual({ page: 'market' });
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem('fm.try') ?? 'null'))).toEqual({ kind: 'look', code });
  // the PDF was never read for one
  expect((await w.calls()).filter(c => c.cmd === 'postcard_read').map(c => (c.args as { path: string }).path)).toEqual(['C:\\Users\\ada\\kart.png']);
});
