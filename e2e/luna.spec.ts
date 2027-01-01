// What belongs to Luna: open with it, shown but shut without it, a code that opens it, and the maker's new codes.
import { test, expect, open, toPage } from './tauri';

const lookOf = (page: import('@playwright/test').Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look') || '{}'));
const NO = { has: false, maker: false, forever: false, left: 0, tried: false, account: true, second: true };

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

test('where Luna is sold it is paid for a year, the browser opens to pay, and whoever bought it finds the receipt', async ({ page }) => {
  const plans = [{ plan: 'tr-year', amount: 149900, currency: 'TRY' }, { plan: 'year', amount: 1000, currency: 'USD', later: 1500 }, { plan: 'month', amount: 100, currency: 'USD', later: 200 }, { plan: 'week', amount: 50, currency: 'USD' }];
  const w = await open(page, 'settings', { size: [1000, 900], answers: { luna_state: NO, luna_plans: plans, luna_pay: null } });
  await toPage(page, 'Luna');
  const buy = page.locator('.luna-buy');
  await expect(buy).toContainText('does not renew by itself');
  // nothing that is paid again and again is ever offered
  await expect(buy.getByRole('button')).toHaveText([/^\$10\.00 a year\$2\.00 less than 12 months/, /^\$1\.00 a month/, /^TRY\s?1,499\.00 a year/]);
  await expect(buy).toContainText('Later it will be $15.00 a year, $2.00 a month');
  if (process.env.SHOTS) { await buy.scrollIntoViewIfNeeded(); await page.waitForTimeout(600); await page.screenshot({ path: 'test-results/look/luna.png' }); }
  await buy.getByRole('button', { name: /\$10\.00/ }).click();
  const paid = async () => (await w.calls()).filter(c => c.cmd === 'luna_pay').map(c => c.args);
  expect(await paid()).toEqual([{ plan: 'year' }]);
  await expect(page.locator('.luna-said')).toContainText('open in your browser');
  await w.emit('luna', { ...NO, has: true, paid: true, left: 365 * 86_400 });
  await expect(page.locator('.luna-is')).toContainText('365 days left');
  await expect(buy.getByRole('button', { name: /\$/ })).toHaveCount(0);
  await buy.getByRole('button', { name: 'Show my receipt' }).click();
  await expect.poll(paid).toEqual([{ plan: 'year' }, { plan: null }]);
  // in its last month it can be paid for again; before that nothing is asked
  await w.emit('luna', { ...NO, has: true, paid: true, left: 31 * 86_400 });
  await expect(page.locator('.luna-is')).toContainText('31 days left');
  await expect(page.getByText('Keep Luna longer')).toHaveCount(0);
  await w.emit('luna', { ...NO, has: true, paid: true, left: 12 * 86_400 });
  const more = page.locator('.luna-buy', { hasText: 'Keep Luna longer' });
  await expect(more.getByRole('button')).toHaveText([/^\$10/, /^TRY/]);
  await more.getByRole('button', { name: /\$10\.00/ }).click();
  expect((await paid()).at(-1)).toEqual({ plan: 'year' });
});

test('in its first month what was bought can be given back here: it is asked once more, and Luna stays until the month is over', async ({ page }) => {
  const mine = { ...NO, has: true, paid: true, left: 355 * 86_400, back: 20 * 86_400 };
  const w = await open(page, 'settings', { size: [1000, 900], answers: { luna_state: mine, luna_plans: [], luna_refund: { ...NO, has: true, left: 20 * 86_400 } } });
  await toPage(page, 'Luna');
  const card = page.locator('.luna-buy'), asked = async () => (await w.calls()).filter(c => c.cmd === 'luna_refund').length;
  await card.getByRole('button', { name: 'Refund', exact: true }).click();
  await expect(card).toContainText('20 more days');
  if (process.env.SHOTS) await page.screenshot({ path: 'test-results/look/luna-refund.png' });
  await card.getByRole('button', { name: 'Keep Luna' }).click();
  expect(await asked()).toBe(0);
  await card.getByRole('button', { name: 'Refund', exact: true }).click();
  await card.getByRole('button', { name: 'Yes, refund it' }).click();
  await expect(page.locator('.luna-is')).toContainText('20 days left');
  expect(await asked()).toBe(1);
  await expect(page.locator('.luna-said')).toContainText('on its way');
  // after the month there is nothing to press
  await w.emit('luna', { ...mine, back: 0 });
  await expect(card.getByRole('button')).toHaveText(['Show my receipt']);
});

test('on one PC too many it says so, and how a place comes free', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, full: true }, luna_plans: [] } });
  await toPage(page, 'Luna');
  await expect(page.locator('.luna-full')).toContainText('5 PCs');
});

test('nothing is offered while nothing is sold, and a price needs an account to be paid', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: NO, luna_plans: [] } });
  await toPage(page, 'Luna');
  await expect(page.locator('.luna-is')).toContainText('not on sale yet');
  await expect(page.locator('.luna-buy')).toHaveCount(0);
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, account: false }, luna_plans: [{ plan: 'year', amount: 3900, currency: 'USD' }] } });
  await toPage(page, 'Luna');
  await expect(page.locator('.luna-buy').getByRole('button', { name: /\$39\.00/ })).toBeDisabled();
});

test('buying needs two-step sign-in, and the way to turn it on is right there', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, second: false }, luna_plans: [{ plan: 'year', amount: 3900, currency: 'USD' }] } });
  await toPage(page, 'Luna');
  const buy = page.locator('.luna-buy');
  await expect(buy).toContainText('two-step sign-in');
  await expect(buy.getByRole('button', { name: /\$39\.00/ })).toBeDisabled();
  await buy.locator('.link').click();
  await expect(page.locator('.luna-buy')).toHaveCount(0);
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
