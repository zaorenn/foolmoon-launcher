// Settings ▸ Discover: a whole desktop is looked at first, taken in parts, and can be taken back.
import { test, expect, open, ANSWERS, toPage } from './tauri';
import type { Page } from '@playwright/test';

const ws = structuredClone(ANSWERS.winshell_status) as { moonfilesInstalled: boolean; dock: Record<string, unknown> };
ws.moonfilesInstalled = true;
const lookOf = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look') || '{}'));
const go = async (page: Page, answers: Record<string, unknown> = {}) => {
  const w = await open(page, 'settings', { size: [960, 800], answers: { winshell_status: ws, winshell_set_dock: ws, ...answers } });
  await toPage(page, 'Discover');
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

const GOOD = { id: '1'.repeat(36), kind: 'look', name: 'Tide', about: 'Calm sea', by: 'ece', code: 'foolmoon://pack/x', tags: ['glass'], likes: 4, uses: 9, liked: false, mine: false, hidden: false };
test('the store: what others made is listed, liked, used, reported, and one’s own taken out', async ({ page }) => {
  const pack = { moonpack: 2, name: 'Tide', author: 'Ece', theme: { base: 'new', colors: { acc: '#3aa6d8' }, look: { notch: 'perch' } } };
  const w = await go(page, { store_list: [], pack_save_local: { id: 'tide' } });
  await page.locator('.mk-pick .seg button').nth(1).click();
  await expect(page.locator('.mk-note')).toContainText('Nothing here yet');
  await w.answer('store_list', [{ ...GOOD, pack }]);
  await page.getByRole('button', { name: 'Newest' }).click();
  await page.locator('.mk-card', { hasText: 'Tide' }).click();
  expect((await w.calls()).filter(c => c.cmd === 'store_list').at(-1)!.args).toEqual({ kind: 'look', order: 'new', words: '', skip: 0 });
  await expect(page.locator('.mk-name')).toContainText('ece');
  await w.answer('store_mark', true);
  await page.getByRole('button', { name: 'Tide: Like (4)' }).click();
  await expect(page.getByRole('button', { name: 'Tide: You like this (5)' })).toBeVisible();
  await page.getByRole('button', { name: 'Tide: Report' }).click();
  await page.getByRole('radio', { name: 'Somebody else’s work' }).click();
  await w.answer('store_report', 'ok');
  await page.getByRole('button', { name: 'Send', exact: true }).click();
  expect((await w.calls()).find(c => c.cmd === 'store_report')!.args).toMatchObject({ kind: 'item', about: GOOD.id, why: 'stolen', proof: [] });
  await expect(page.locator('.st-rep')).toHaveCount(0);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/store.png` });
  await w.answer('store_list', [{ ...GOOD, pack, mine: true }]);
  await page.getByRole('button', { name: 'Put in by me' }).click();
  await page.locator('.mk-card', { hasText: 'Tide' }).click();
  await page.getByRole('button', { name: 'Tide: Take out of the store' }).click();
  await page.getByRole('button', { name: 'Tide: Take it out?' }).click();
  expect((await w.calls()).find(c => c.cmd === 'store_drop')!.args).toEqual({ id: GOOD.id });
  await expect(page.locator('.mk-card')).toHaveCount(0);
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
  // from the card into the store, under one's username
  await page.getByRole('button', { name: 'Make a card' }).click();
  await box.getByRole('button', { name: 'Put in the store' }).click();
  await box.getByLabel('Say it in a sentence (optional)').fill('Calm at night');
  await box.getByRole('button', { name: 'Calm', exact: true }).click();
  await w.answer('store_put', 'account');
  const put = box.locator('.pc-send').getByRole('button', { name: 'Put in the store' });
  await put.click();
  await expect(box.locator('.pc-send')).toContainText('Sign in to your FoolMoon account');
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/card-send.png` });
  await w.answer('store_put', 'ok');
  await put.click();
  await expect(box).toHaveCount(0);
  expect((await w.calls()).filter(c => c.cmd === 'store_put').at(-1)!.args).toEqual({ kind: 'look', name: 'Midnight sea', about: 'Calm at night', tags: ['calm'], code: 'foolmoon://pack/abc' });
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

test('one’s own item that was hidden after reports is asked back once', async ({ page }) => {
  const mine = { ...GOOD, pack: TIDE, mine: true, hidden: true };
  const w = await go(page, { store_list: [mine], store_again: 'wait' });
  await page.locator('.mk-pick .seg button').nth(1).click();
  await page.locator('.mk-card', { hasText: 'Tide' }).click();
  await expect(page.locator('.mk-card', { hasText: 'Tide' })).toContainText('Hidden because of reports');
  const ask = page.getByRole('button', { name: 'Tide: Ask us to look again' }).first();
  await ask.click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'store_again').map(c => c.args)).toEqual([{ id: GOOD.id }]);
  // asked once: the button is gone, the item still says that it is hidden
  await expect(page.getByRole('button', { name: 'Tide: Ask us to look again' })).toHaveCount(0);
  await expect(page.locator('.mk-card', { hasText: 'Tide' })).toContainText('Hidden because of reports');
});
