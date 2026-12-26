// What belongs to Luna: open with it, shown but shut without it, a code that opens it, and the maker's new codes.
import { test, expect, open, toPage } from './tauri';

const lookOf = (page: import('@playwright/test').Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look') || '{}'));
const NO = { has: false, maker: false, forever: false, left: 0, tried: false, account: true };

test('without Luna grain and the animations can be watched, not worn, and lead to the Luna page', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'grain', notch: 'grain', fx: { music: 'tide' } })));
  const w = await open(page, 'settings', { size: [1000, 900], answers: { luna_state: NO } });
  // chosen before, it waits: moonstone meanwhile
  await expect(page.locator('html')).toHaveAttribute('data-mat', 'moonstone');
  expect((await lookOf(page)).material).toBe('grain');
  await toPage(page, 'Notch');
  await expect(page.locator('.fxlock')).toBeVisible();
  await page.locator('.fxt', { hasText: 'Crown' }).first().click();
  await expect(page.locator('.lunap')).toBeVisible();
  expect((await lookOf(page)).fx.music).toBe('tide');
  // a code opens it, and what was chosen is back at once
  await page.getByLabel('Your Luna code').fill('LUNA-xyz');
  await page.locator('.lunap form').getByRole('button').click();
  expect((await w.calls()).filter(c => c.cmd === 'luna_use').at(-1)?.args).toMatchObject({ code: 'LUNA-xyz' });
  await w.emit('luna', { ...NO, has: true, left: 7 * 86_400, tried: true });
  await expect(page.locator('html')).toHaveAttribute('data-mat', 'grain');
  await expect(page.locator('.luna-is')).toContainText('7 days left');
  await expect(page.locator('.luna-made')).toHaveCount(0);
});

test('a code needs an account to be tied to', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, account: false } } });
  await toPage(page, 'Luna');
  await page.getByLabel('Your Luna code').fill('LUNA-xyz');
  await expect(page.locator('.lunap form [type=submit]')).toBeDisabled();
  await page.getByRole('button', { name: 'Go to Account' }).click();
  await expect(page.locator('.lunap')).toHaveCount(0);
});

test('the maker makes codes to give away', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, has: true, maker: true, forever: true }, luna_code: 'LUNA-0123-4567-89AB-CDEF-GHJK' } });
  await toPage(page, 'Luna');
  await expect(page.getByLabel('Your Luna code')).toHaveCount(0);
  await page.getByRole('button', { name: 'Make a new code' }).click();
  await expect(page.locator('.luna-made')).toContainText('LUNA-0123-4567-89AB-CDEF-GHJK');
});

test('with Luna an animation is picked by its picture, and the notch draws it only while something sounds', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900] });
  await toPage(page, 'Notch');
  const box = page.getByRole('group', { name: 'While music plays' }).getByRole('button', { name: 'Tide' });
  await box.click();
  await expect(box).toHaveAttribute('aria-pressed', 'true');
  const look = await lookOf(page);
  expect(look.fx.music).toBe('tide');

  await page.addInitScript(l => localStorage.setItem('fm.look', l), JSON.stringify({ ...look, notch: 'pill', music: true }));
  const track = { title: 'Song', artist: 'Band', playing: true, pos: 10, dur: 200, at: Date.now(), app: 'x' };
  const w = await open(page, 'notch', { size: [680, 300], answers: { media_now: { track, cover: null } } });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'sound_watch').at(-1)?.args).toMatchObject({ on: true });
  const inked = () => page.locator('.fxl').first().evaluate((c: HTMLCanvasElement) => c.width > 1 && c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data.some(v => v > 0));
  expect(await inked()).toBe(false);
  await w.emit('sound-level', 0.9);
  await expect.poll(inked).toBe(true);
  await w.emit('sound-level', 0);
  await expect.poll(inked, { timeout: 8000 }).toBe(false);
  await w.emit('media', { ...track, playing: false });
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'sound_watch').at(-1)?.args).toMatchObject({ on: false });
});
