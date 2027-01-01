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
  await expect(buy).toContainText('Does not renew by itself');
  // nothing that is paid again and again is ever offered
  await expect(buy.getByRole('radio')).toHaveText(['A year', 'A month', 'A year, from Turkey']);
  const sum = buy.locator('.lpn-luna');
  await expect(sum).toContainText(/\$10a year\$2 less than 12 months\. \$15 after the launch\./);
  await expect(buy.locator('.lpn-free')).toContainText('always free');
  await buy.getByRole('radio', { name: 'A month' }).click();
  await expect(sum).toContainText(/\$1a month.*\$2 after the launch/);
  await page.keyboard.press('ArrowRight');
  await expect(sum).toContainText(/TRY\s?1,499a year/);
  await page.keyboard.press('ArrowRight');
  await expect(buy.getByRole('radio', { name: 'A year', exact: true })).toBeFocused();
  // the card in it says until when it would be
  if (process.env.SHOTS) { await buy.scrollIntoViewIfNeeded(); await page.waitForTimeout(600); await page.screenshot({ path: 'test-results/look/luna.png' }); }
  await expect(buy.getByRole('img', { name: `Until ${new Date(Date.now() + 365 * 864e5).toLocaleDateString('en-US', { day: 'numeric', month: 'long', year: 'numeric' })}` })).toBeVisible();
  await buy.getByRole('button', { name: 'Open Luna' }).click();
  const paid = async () => (await w.calls()).filter(c => c.cmd === 'luna_pay').map(c => c.args);
  expect(await paid()).toEqual([{ plan: 'year' }]);
  await expect(page.locator('.luna-said')).toContainText('open in your browser');
  await w.emit('luna', { ...NO, has: true, paid: true, left: 365 * 86_400 });
  await expect(page.locator('.luna-is')).toContainText('365 days left');
  await expect(buy.getByRole('button', { name: 'Open Luna' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Show my receipt' }).click();
  await expect.poll(paid).toEqual([{ plan: 'year' }, { plan: null }]);
  // in its last month it can be paid for again; before that nothing is asked
  await w.emit('luna', { ...NO, has: true, paid: true, left: 31 * 86_400 });
  await expect(page.locator('.luna-is')).toContainText('31 days left');
  await expect(page.getByText('Keep Luna longer')).toHaveCount(0);
  await w.emit('luna', { ...NO, has: true, paid: true, left: 12 * 86_400 });
  const more = page.locator('.luna-buy', { hasText: 'Keep Luna longer' });
  await expect(more.getByRole('radio')).toHaveText(['A year', 'A year, from Turkey']);
  await more.getByRole('button', { name: 'Keep it longer' }).click();
  expect((await paid()).at(-1)).toEqual({ plan: 'year' });
});

test('in its first month what was bought can be given back here: it is asked once more, and Luna stays until the month is over', async ({ page }) => {
  const mine = { ...NO, has: true, paid: true, left: 355 * 86_400, back: 20 * 86_400 };
  const w = await open(page, 'settings', { size: [1000, 900], answers: { luna_state: mine, luna_plans: [], luna_refund: { ...NO, has: true, left: 20 * 86_400 } } });
  await toPage(page, 'Luna');
  const card = page.locator('.luna-mine'), asked = async () => (await w.calls()).filter(c => c.cmd === 'luna_refund').length;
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

test('everything in Luna can be watched on its page before it is paid for, one after the other or with the arrow keys', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: NO } });
  await toPage(page, 'Luna');
  const tabs = page.locator('.luna-parts').getByRole('tab'), seen = page.locator('#ls-view');
  await expect(tabs).toHaveCount(7);
  await tabs.first().click();
  for (const shows of ['.ls-kin svg', '.ls-over .dstage', '.ls-notch canvas', '.ls-voice canvas', '.ls-film', '.ls-track', '.ls-ask']) { await expect(seen.locator(shows)).toBeVisible(); await expect(seen).toHaveAttribute('aria-labelledby', (await page.locator('.luna-parts [aria-selected=true]').getAttribute('id'))!); await page.keyboard.press('ArrowRight'); }
  await expect(tabs.first()).toBeFocused();
  // what is only an example says so; grain is compared with the look one has now
  await tabs.nth(4).click();
  await expect(seen).toContainText('An example');
  await tabs.nth(1).click();
  await seen.getByRole('slider').fill('20');
  await expect(seen.locator('.ls-two')).toHaveAttribute('style', /--x: 20%/);
});

const ST = { configured: true, signedIn: true, step: false, email: 'ada@example.com', name: 'Ada Moon', second: true, locked: false, again: false, hasCode: true, backup: '2026-12-01T10:00:00Z', newer: false, call: false, callHere: false, callKnown: false, lastSyncMs: 0 };
const cardOf = (page: import('@playwright/test').Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.lunacard') ?? 'null'));

test('Luna that was given with a code makes a card like any other, for as long as it lasts', async ({ page }) => {
  // (nothing was paid; `days` and `card` are the first day's)
  await open(page, 'settings', { size: [1000, 1060], answers: { luna_state: { ...NO, has: true, tried: true, left: 2 * 86_400, days: 0, card: '7f3a22c1' }, luna_plans: [], cloud_status: ST } });
  await toPage(page, 'Luna');
  await page.getByRole('button', { name: 'Design your card' }).first().click();
  const shop = page.getByRole('region', { name: 'Design your card' });
  await shop.getByRole('tab', { name: 'Dye' }).click();
  const c = (await shop.locator('.lc-tray').getByRole('button', { name: 'Blue', exact: true }).boundingBox())!, b = (await shop.getByRole('group', { name: /^On the card/ }).boundingBox())!;
  await page.mouse.move(c.x + c.width / 2, c.y + 18); await page.mouse.down(); await page.mouse.move(b.x + b.width * 0.2, b.y + b.height * 0.5, { steps: 6 }); await page.mouse.up();
  expect(await cardOf(page)).toMatchObject({ ink: '#4F7FC2' });
});

test('a card is designed before it is paid for; what opens later can be tried, and only what one may wear is on the profile', async ({ page }) => {
  test.slow(!!process.env.CI, 'a build machine draws without a graphics card');
  await open(page, 'settings', { size: [1000, 1060], answers: { luna_state: { ...NO, has: true, paid: true, left: 9e6, days: 95, card: '7f3a22c1', first: true }, luna_plans: [], cloud_status: ST } });
  await toPage(page, 'Luna');
  const buy = page.locator('.luna-buy'), shop = page.getByRole('region', { name: 'Design your card' });
  await expect(buy.getByRole('img', { name: 'Luna card, Ada, First supporter, Luna for 3 months' })).toBeVisible();
  await buy.getByRole('button', { name: 'Design your card' }).click();
  const field = shop.getByRole('group', { name: /^On the card/ }), tray = shop.locator('.lc-tray'), tool = async (name: string) => { await shop.getByRole('tab', { name }).click(); b = (await field.boundingBox())!; };
  // its middle is drawn, also where there is no graphics card
  await expect.poll(() => field.locator('canvas').evaluate((c: HTMLCanvasElement) => { const g = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d')!; g.drawImage(c, c.width * 0.3, c.height * 0.2, c.width * 0.4, c.height * 0.5, 0, 0, 1, 1); return Math.max(...g.getImageData(0, 0, 1, 1).data.slice(0, 3)); })).toBeGreaterThan(8);
  // (this brings the tray, which may lie below the window's edge, into view)
  await tray.getByRole('button', { name: 'Liquid metal', exact: true }).hover();
  let b = (await field.boundingBox())!; const pull = async (from: [number, number], ...to: [number, number][]) => { await page.mouse.move(...from); await page.mouse.down(); for (const p of to) await page.mouse.move(...p, { steps: 5 }); await page.mouse.up(); };
  const on = (x: number, y: number): [number, number] => [b.x + b.width * x, b.y + b.height * y];
  const drop = async (name: string, x: number, y: number) => { const c = (await tray.getByRole('button', { name, exact: true }).boundingBox())!; await pull([c.x + c.width / 2, c.y + 18], on(x, y)); };
  // (three months are full: liquid metal is open, the eclipse is not)
  await expect(tray.getByRole('button', { name: 'Liquid metal', exact: true })).toBeVisible();
  await drop('Eclipse, after 1 year', 0.4, 0.5);
  await expect(shop).toContainText('until then your profile shows Dark metal');
  // a colour: on the card the card's, beside it the light's, on a stone the stone's
  await tool('Dye'); await drop('Blue', 0.2, 0.5); await drop('Green', 0.8, 0.7); await drop('Purple', 1.08, 0.3);
  expect(await cardOf(page)).toMatchObject({ metal: 'eclipse', ink: '#4F7FC2', drops: [[expect.closeTo(0.8, 1), expect.closeTo(0.7, 1), '#4F9D69']], glow: '#7E6BB8' });
  await tool('Engrave'); await drop('Craters', 0.5, 0.5);
  await pull(on(0.3, 0.4), on(0.7, 0.4));
  const cut = await cardOf(page);
  expect(cut.marking).toBe('craters'); expect(cut.spot[0]).toBeCloseTo(0.3, 1); expect(cut.scale).toBeGreaterThan(0.6);
  await tool('Rub'); await pull(on(0.2, 0.9), on(0.8, 0.9), on(0.2, 0.9));
  expect((await cardOf(page)).gloss).toBeGreaterThan(cut.gloss);
  // things are put where one likes, made larger, coloured, and thrown off again
  await tool('Adorn'); await drop('Round stone', 0.5, 0.3); await drop('Comet', 0.3, 0.7); await drop('Beaded edge', 0.5, 0.5);
  expect((await cardOf(page)).things.map((t: { kind: string }) => t.kind)).toEqual(['moon', 'gem', 'comet']);
  await pull(on(0.3, 0.7), on(0.3, 1.25));
  expect((await cardOf(page)).things.map((t: { kind: string }) => t.kind)).toEqual(['moon', 'gem']);
  await page.mouse.click(...on(0.5, 0.3)); await field.focus(); await page.keyboard.press('+'); await page.keyboard.press('ArrowRight');
  await tool('Dye'); await drop('Yellow', 0.52, 0.3);
  expect((await cardOf(page)).things[1]).toMatchObject({ kind: 'gem', size: 23, ink: '#C99A3C' });
  await tool('Letter'); await drop('Book', 0.5, 0.5);
  await shop.getByRole('textbox', { name: 'Name' }).fill('Moonwalker');
  await shop.getByRole('textbox', { name: 'A few words' }).fill('Works best at night');
  await pull(on(0.2, 0.25), on(0.3, 0.45));
  expect(await cardOf(page)).toMatchObject({ marking: 'craters', edge: 'beads', hand: 'serif', name: 'Moonwalker', line: 'Works best at night', nameAt: [expect.closeTo(0.165, 1), expect.closeTo(0.48, 1)] });
  await tool('Sign'); await pull(on(0.5, 0.8), on(0.6, 0.7), on(0.7, 0.9));
  expect((await cardOf(page)).sign).toMatch(/^\d+,\d+( \d+,\d+)+$/);
  await tray.getByRole('button', { name: 'Undo the last stroke' }).click();
  expect((await cardOf(page)).sign).toBe('');
  await shop.getByRole('button', { name: 'Undo', exact: true }).click();
  expect((await cardOf(page)).sign).not.toBe('');
  // every tool was in hand but the lantern
  await expect(shop.getByRole('img', { name: '7 of 8 tried' })).toBeVisible();
  await tool('Light'); await drop('Nebula', 0.5, 0.5);
  await expect(shop).toContainText('the card is yours');
  // (what was typed has an undoing of its own, in its field)
  for (let i = 0; i < 4; i++) await shop.getByRole('button', { name: 'Undo', exact: true }).click();
  expect(await cardOf(page)).toMatchObject({ hand: 'round', name: 'Moonwalker', line: 'Works best at night' });
  await toPage(page, 'Account');
  const mine = page.getByRole('region', { name: 'Your card' });
  await expect(mine.getByRole('img', { name: 'Luna card, Moonwalker, First supporter, Luna for 3 months, Works best at night' })).toBeVisible();
  await mine.getByRole('button', { name: 'Turn it over' }).click();
  await expect(mine.getByRole('button', { name: 'Turn it back' })).toBeVisible();
});

test('without Luna the profile has a plain card, and one whose Luna ended keeps its time but not its workshop', async ({ page }) => {
  const at = async (s: object) => { await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, card: '7f3a22c1', ...s }, luna_plans: [], cloud_status: ST } }); await toPage(page, 'Account'); return page.getByRole('region', { name: 'Your card' }); };
  let mine = await at({ days: 0 });
  await expect(mine.getByRole('img', { name: 'Luna card, Ada, Not Luna yet' })).toBeVisible();
  await expect(mine).toContainText('Your free card');
  await expect(mine.getByRole('button', { name: 'Design your card' })).toHaveCount(0);
  mine = await at({ days: 400 });
  await expect(mine.getByRole('img', { name: 'Luna card, Ada, Luna for 1 year 1 month' })).toBeVisible();
  await expect(mine).toContainText('the light has gone out');
  await mine.getByRole('button', { name: 'See Luna' }).click();
  await expect(page.locator('.lunap')).toBeVisible();
});

test('who buys in the first month is told what it brings, and only then', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: NO, luna_plans: [{ plan: 'year', amount: 1000, currency: 'USD', first: true }], cloud_status: ST } });
  await toPage(page, 'Luna');
  await expect(page.locator('.luna-buy')).toContainText('cannot be had later');
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: NO, luna_plans: [{ plan: 'year', amount: 1000, currency: 'USD' }], cloud_status: ST } });
  await toPage(page, 'Luna');
  await expect(page.locator('.lpn-pair')).toBeVisible();
  await expect(page.locator('.luna-buy')).not.toContainText('First supporter');
});

test('on one PC too many it says so, and how a place comes free', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, full: true }, luna_plans: [] } });
  await toPage(page, 'Luna');
  await expect(page.locator('.luna-full')).toContainText('5 PCs');
});

test('before it is sold one sees what it will cost, and cannot pay', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: NO, luna_plans: [{ plan: 'year', amount: 1000, currency: 'USD', later: 1500, soon: true }, { plan: 'month', amount: 100, currency: 'USD', later: 200, soon: true }] } });
  await toPage(page, 'Luna');
  await expect(page.locator('.luna-is')).toContainText('not on sale yet');
  await expect(page.locator('.lpn-sum')).toContainText('$10');
  await expect(page.locator('.lpn-go')).toHaveText('Coming soon');
  await expect(page.locator('.lpn-go')).toBeDisabled();
});

test('nothing is offered while nothing is sold, and a price needs an account to be paid', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: NO, luna_plans: [] } });
  await toPage(page, 'Luna');
  await expect(page.locator('.luna-is')).toContainText('not on sale yet');
  await expect(page.locator('.lpn-pair')).toHaveCount(0);
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, account: false }, luna_plans: [{ plan: 'year', amount: 3900, currency: 'USD' }] } });
  await toPage(page, 'Luna');
  await expect(page.locator('.luna-buy')).toContainText('$39');
  await expect(page.locator('.lpn-pair').getByRole('button')).toHaveText(['Go to Account']);
});

test('buying needs two-step sign-in, and the way to turn it on is right there', async ({ page }) => {
  await open(page, 'settings', { size: [1000, 900], answers: { luna_state: { ...NO, second: false }, luna_plans: [{ plan: 'year', amount: 3900, currency: 'USD' }] } });
  await toPage(page, 'Luna');
  const buy = page.locator('.luna-buy');
  await expect(buy).toContainText('two-step sign-in');
  await buy.getByRole('button', { name: 'Turn on two-step sign-in' }).click();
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
