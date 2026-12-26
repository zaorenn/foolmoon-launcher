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

const MODEL = { there: true, version: 3, before: 2, notes: { tr: 'Daha iyi.', en: 'Better with everyday jobs.' }, size: 154_000_000, off: false, busy: false, done: 0, of: 0, checked: 1, err: '', maker: false };

test('Luna’s own model: which one is in use, a newer one coming in, and the way back', async ({ page }) => {
  const w = await open(page, 'settings', { size: [1000, 900], answers: { mind_state: MODEL, mind_look: false, mind_back: null, mind_delete: null } });
  await toPage(page, 'Luna');
  const box = page.getByRole('region', { name: 'Luna’s own model' });
  await expect(box).toContainText('Version 3 · 154 MB');
  await expect(box).toContainText('Better with everyday jobs.');
  await expect(box.getByRole('button', { name: 'Bring a new model' })).toHaveCount(0);
  await box.getByRole('button', { name: 'Look now' }).click();
  await expect(box.getByRole('status')).toHaveText('You have the newest one.');
  await w.emit('luna-model', { ...MODEL, busy: true, done: 77_000_000, of: 154_000_000 });
  await expect(box.getByRole('status').first()).toHaveText('Downloading: 77 MB of 154 MB');
  await expect(box.getByRole('button', { name: 'Look now' })).toBeDisabled();
  // what stood in the way is said, and the one before goes on
  await w.emit('luna-model', { ...MODEL, err: 'The new model did not pass its check.' });
  await expect(box.getByRole('alert')).toHaveText('The new model did not pass its check.');
  await w.emit('luna-model', MODEL);
  await box.getByRole('button', { name: 'Go back to version 2' }).click();
  await box.getByRole('button', { name: 'Delete the model' }).click();
  expect((await w.calls()).map(c => c.cmd).filter(c => c.startsWith('mind_'))).toEqual(expect.arrayContaining(['mind_look', 'mind_back', 'mind_delete']));
  await w.emit('luna-model', { ...MODEL, version: 0, before: 0, size: 0, off: true });
  await expect(box.getByRole('button', { name: 'Download again' })).toBeVisible();
});

test('without Luna or a store nothing is said of a model', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: NO, mind_state: MODEL } });
  await toPage(page, 'Luna');
  await expect(page.getByLabel('Your Luna code')).toBeVisible();
  await expect(page.locator('.luna-model')).toHaveCount(0);
});

test('the maker brings a model, and gives it to everybody only when asked twice', async ({ page }) => {
  const w = await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, has: true, maker: true, forever: true }, mind_state: { ...MODEL, maker: true }, mind_bring: 4, mind_share: 3 } });
  await toPage(page, 'Luna');
  const box = page.getByRole('region', { name: 'Luna’s own model' });
  await box.getByRole('button', { name: 'Bring a new model' }).click();
  await expect(box.getByRole('status')).toContainText('Version 4 is in the store, for you alone.');
  await box.getByRole('button', { name: 'Open to everybody' }).click();
  expect((await w.calls()).some(c => c.cmd === 'mind_share')).toBe(false);
  await box.getByRole('button', { name: 'Give version 3 to everybody? Press again' }).click();
  await expect(box.getByRole('status')).toHaveText('Version 3 is open to everybody with Luna.');
});
