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

const TIDE = { moonpack: 2, name: 'Tide', author: 'Ece', theme: { base: 'new', colors: { acc: '#3aa6d8' }, look: { notch: 'perch' } } };
/** A QR code's rows, for the picture's sake: the real ones come from the app. */
const QR = Array.from({ length: 105 }, (_, y) => Array.from({ length: 105 }, (_, x) => (x < 4 || y < 4 || x > 100 || y > 100 ? '0' : (x * 7 + y * 13 + x * y) % 5 < 2 ? '1' : '0')).join(''));

test('the desktop becomes a card: a picture to copy or keep, with its code', async ({ page }) => {
  const w = await go(page, { pack_share_encode: 'foolmoon://pack/abc', postcard_qr: QR, postcard_make: 'C:/x.png', wallpaper_thumb: null });
  await page.getByLabel('Name of your look').fill('Midnight sea');
  await page.getByLabel('Your name (optional)').fill('Ada');
  await page.getByRole('button', { name: 'Make a card' }).click();
  const box = page.getByRole('dialog', { name: 'Card' });
  await expect(box.locator('.pc-name')).toContainText('Midnight sea');
  await expect(box.locator('.pc-qr svg')).toBeVisible();
  await page.waitForTimeout(700);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/card.png` });
  await box.getByRole('button', { name: 'Copy the picture' }).click();
  await expect(box).toHaveCount(0);
  const made = (await w.calls()).filter(c => c.cmd === 'postcard_make').map(c => c.args as { at: number[]; scale: number; code: string; name: string; keep: boolean });
  expect(made).toHaveLength(1);
  expect(made[0]).toMatchObject({ name: 'Midnight sea', keep: false });
  // as large a picture from a small window as from a big one
  expect(made[0].at[2] * made[0].scale).toBeCloseTo(1776, 0);
  // from the card to the public shelf: the form is filled in, the user sends it
  await page.getByRole('button', { name: 'Make a card' }).click();
  await box.getByRole('button', { name: 'Put it on the community shelf' }).click();
  await box.getByLabel('Say it in a sentence (optional)').fill('Calm at night');
  await box.getByRole('button', { name: 'Calm', exact: true }).click();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/card-send.png` });
  await box.getByRole('button', { name: 'Send on GitHub' }).click();
  await expect(box).toHaveCount(0);
  const url = new URL(JSON.stringify((await w.calls()).map(c => c.args)).match(/https:\/\/github\.com[^"\\]+/)![0]);
  expect(url.searchParams.get('title')).toBe('[market] Midnight sea');
  expect(url.searchParams.get('body')).toBe('foolmoon://pack/abc\n\nabout: Calm at night\ntags: calm');
  // Esc puts it away, and the button has the focus again
  await page.getByRole('button', { name: 'Make a card' }).click();
  await page.keyboard.press('Escape');
  await expect(box).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Make a card' })).toBeFocused();
});

test('a card let go on Settings or pasted there opens what it carries, on whatever page', async ({ page }) => {
  const w = await open(page, 'settings', { size: [960, 800], answers: { winshell_status: ws, market_peek: TIDE, postcard_read: 'foolmoon://pack/abc' } });
  await w.emit('tauri://drag-enter', { paths: ['C:/kart.png'], position: { x: 10, y: 10 } });
  await expect(page.locator('.pc-drop')).toBeVisible();
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/card-drop.png` });
  await w.emit('tauri://drag-drop', { paths: ['C:/kart.png'], position: { x: 10, y: 10 } });
  await expect(page.locator('.pc-drop')).toHaveCount(0);
  await expect(page.locator('.mk-name b')).toHaveText('Tide');
  // the same page is open already: another one shows there too
  await w.answer('market_peek', { ...TIDE, name: 'Ebb' });
  await page.locator('h1').click();
  await page.evaluate(() => { const d = new DataTransfer(); d.items.add(new File([new Uint8Array([1, 2, 3])], 'x.png', { type: 'image/png' })); window.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, cancelable: true })); });
  await expect(page.locator('.mk-name b')).toHaveText('Ebb');
  expect((await w.calls()).filter(c => c.cmd === 'postcard_read').map(c => c.args)).toEqual([{ path: 'C:/kart.png' }, { data: 'AQID' }]);
});
