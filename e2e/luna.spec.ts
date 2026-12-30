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

test('the maker brings a model, and gives it to the members of Luna only when asked twice', async ({ page }) => {
  const w = await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, has: true, maker: true, forever: true }, mind_state: { ...MODEL, maker: true }, mind_bring: 4, mind_share: 3 } });
  await toPage(page, 'Luna');
  const box = page.getByRole('region', { name: 'Luna’s own model' });
  await box.getByRole('button', { name: 'Bring a new model' }).click();
  await expect(box.getByRole('status')).toContainText('Version 4 is in the store, for you alone.');
  await box.getByRole('button', { name: 'Open to Luna members' }).click();
  expect((await w.calls()).some(c => c.cmd === 'mind_share')).toBe(false);
  await box.getByRole('button', { name: 'Give version 3 to every member of Luna? Press again' }).click();
  await expect(box.getByRole('status')).toContainText('Version 3 is open to the members of Luna.');
});

test('a model that was given out is told in the notch: one press brings it, Later keeps it away', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 420], answers: { mind_look: { __wait: 'brought' } } });
  const card = page.locator('.msg.upd'), said = { version: 4, notes: { tr: 'Daha iyi.', en: 'Understands more.' } };
  await w.emit('luna-model-new', said);
  await expect(card).toContainText('Luna’s new model is ready: version 4');
  await expect(card).toContainText('Understands more.');
  await card.getByRole('button', { name: 'Update' }).click();
  await w.emit('luna-model', { ...MODEL, busy: true, done: 77_000_000, of: 154_000_000 });
  await expect(card).toContainText('Downloading… 50%');
  // FoolMoon looking for its own new version has no say in it
  await w.emit('update-status', { progress: null, error: 'no internet' });
  await expect(card).toContainText('Downloading… 50%');
  await w.emit('luna-model', { ...MODEL, busy: true, done: 154_000_000, of: 154_000_000 });
  await expect(card).toContainText('Trying it out…');
  await w.emit('luna-model', { ...MODEL, version: 4 });
  await w.emit('brought', true);
  await expect(card).toContainText('The new model is in use');
  await expect(card).toHaveCount(0, { timeout: 6000 });
  expect((await w.calls()).filter(c => c.cmd === 'update_install')).toEqual([]);
  // put off: not told again; one that came by itself meanwhile takes its card along
  await w.emit('luna-model-new', { version: 5 });
  await card.locator('.ubtn', { hasText: 'Later' }).click();
  await w.emit('luna-model-new', { version: 5 });
  await page.waitForTimeout(300);
  await expect(card).toHaveCount(0);
  await w.emit('luna-model-new', { version: 6 });
  await expect(card).toContainText('version 6');
  await w.emit('luna-model', { ...MODEL, version: 6 });
  await expect(card).toHaveCount(0);
});

test('a model that could not be brought says why in the notch, and can be asked for again', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 420], answers: { mind_look: { __err: 'The disk is full: 90 MB more are needed.' } } });
  await w.emit('luna-model-new', { version: 4 });
  const card = page.locator('.msg.upd');
  await card.getByRole('button', { name: 'Update' }).click();
  await expect(card.getByRole('alert')).toHaveText('The disk is full: 90 MB more are needed.');
  await expect(card.getByRole('button', { name: 'Update' })).toBeVisible();
});

test('where Luna is sold its prices are shown, the browser opens to pay, and a member finds the way out', async ({ page }) => {
  const plans = [{ plan: 'month', amount: 499, currency: 'USD' }, { plan: 'year', amount: 3999, currency: 'USD' }];
  const w = await open(page, 'settings', { size: [1000, 900], answers: { luna_state: NO, luna_plans: plans, luna_pay: null } });
  await toPage(page, 'Luna');
  const buy = page.locator('.luna-buy');
  await expect(buy.getByRole('button', { name: '$4.99 a month', exact: true })).toBeVisible();
  if (process.env.SHOTS) await page.screenshot({ path: 'test-results/look/luna.png' });
  await buy.getByRole('button', { name: /\$39\.99 a year/ }).click();
  const paid = async () => (await w.calls()).filter(c => c.cmd === 'luna_pay').map(c => c.args);
  expect(await paid()).toEqual([{ plan: 'year' }]);
  await expect(page.locator('.luna-said')).toContainText('open in your browser');
  await w.emit('luna', { ...NO, has: true, paid: true, left: 368 * 86_400 });
  await expect(buy.getByRole('button', { name: /a year/ })).toHaveCount(0);
  await buy.getByRole('button', { name: 'Manage my membership' }).click();
  await expect.poll(paid).toEqual([{ plan: 'year' }, { plan: null }]);
});

test('nothing is offered while nothing is sold, and a price needs an account to be paid', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: NO, luna_plans: [] } });
  await toPage(page, 'Luna');
  await expect(page.locator('.luna-is')).toContainText('not on sale yet');
  await expect(page.locator('.luna-buy')).toHaveCount(0);
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, account: false }, luna_plans: [{ plan: 'month', amount: 499, currency: 'USD' }] } });
  await toPage(page, 'Luna');
  await expect(page.locator('.luna-buy').getByRole('button', { name: '$4.99 a month' })).toBeDisabled();
});

test('from Turkey it is paid in lira, once', async ({ page }) => {
  const plans = [{ plan: 'tr-month', amount: 14900, currency: 'TRY' }, { plan: 'tr-year', amount: 119900, currency: 'TRY' }, { plan: 'month', amount: 499, currency: 'USD' }];
  const w = await open(page, 'settings', { size: [1000, 1000], answers: { luna_state: NO, luna_plans: plans, luna_pay: null } });
  await toPage(page, 'Luna');
  const lira = page.getByRole('region', { name: 'From Turkey, in lira' });
  await expect(lira).toContainText('does not renew by itself');
  await expect(page.getByRole('region', { name: 'From anywhere, by card' }).getByRole('button')).toHaveCount(1);
  await lira.getByRole('button', { name: /^1 month/ }).click();
  await expect(page.locator('.luna-said')).toContainText('open in your browser');
  expect((await w.calls()).filter(c => c.cmd === 'luna_pay').map(c => c.args)).toEqual([{ plan: 'tr-month' }]);
  if (process.env.SHOTS) await page.screenshot({ path: 'test-results/look/luna-tr.png' });
});

test('the free week is offered once, says what is sent, and opens without a card', async ({ page }) => {
  const w = await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, trial: true }, luna_try: { ...NO, has: true, tried: true, trial: false, left: 7 * 86_400 } } });
  await toPage(page, 'Luna');
  await expect(page.locator('.lunap')).toContainText('a hash made from your PC');
  if (process.env.SHOTS) await page.screenshot({ path: 'test-results/look/luna-try.png' });
  await page.getByRole('button', { name: 'Try it free for 7 days' }).click();
  await expect(page.locator('.luna-is')).toContainText('7 days left');
  await expect(page.getByRole('button', { name: 'Try it free for 7 days' })).toHaveCount(0);
  expect((await w.calls()).filter(c => c.cmd === 'luna_try')).toHaveLength(1);
});
