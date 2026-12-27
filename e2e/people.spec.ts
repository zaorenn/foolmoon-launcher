// The @name others can find, asking to be friends, and answering: in MoonCall and on the account's page.
import { expect, test } from '@playwright/test';
import { ELIF, SNAP, friend } from './callers';
import { open, toPage } from './tauri';

const DENIZ = { handle: 'deniz', name: 'Deniz', hue: 140, look: { hue2: 200, cover: 'peaks', edge: 'crown', effect: 'snow', about: 'Gece kuşu' }, pic: '', back: '', me: false, asks: true, asked: false, blocked: false };
const HERE = { account: true, call: true, handle: 'serra', asks: true };
const calls = (l: { cmd: string; args: unknown }[], cmd: string) => l.filter(c => c.cmd === cmd).map(c => c.args);

test('somebody is found by the whole name, seen the way they look, and asked once', async ({ page }) => {
  const app = await open(page, 'call', { answers: { call_state: { ...SNAP, friends: [friend(ELIF, 'Elif', 350)] }, people_me: HERE, people_find: DENIZ, people_ask: 'ok', people_asks: [], people_blocked: [] }, size: [1180, 900] });
  await page.getByRole('tab', { name: 'Add a friend' }).click();
  await page.getByLabel('Add by username').fill('@Deniz');
  await page.getByRole('button', { name: 'Find', exact: true }).click();
  const card = page.locator('.pp-card');
  await expect(card).toContainText('Gece kuşu');
  await expect(card.locator('.banner')).toHaveClass(/peaks/);
  await expect(card.locator('.edge')).toHaveClass(/crown/);
  if (process.env.OUT) await page.screenshot({ path: process.env.OUT + '/find.png' });
  await card.getByRole('button', { name: 'Send a friend request' }).click();
  await expect(card).toContainText('Request sent');
  await expect(card.getByRole('button', { name: 'Send a friend request' })).toHaveCount(0);
  expect(calls(await app.calls(), 'people_find')).toEqual([{ handle: 'deniz' }]);
  expect(calls(await app.calls(), 'people_ask')).toEqual([{ handle: 'deniz' }]);
  // blocking takes two presses
  await card.getByRole('button', { name: 'Block' }).click();
  expect(calls(await app.calls(), 'people_block')).toEqual([]);
  await card.getByRole('button', { name: 'Block them?' }).click();
  await expect(card.getByRole('button', { name: 'Unblock' })).toBeVisible();
  expect(calls(await app.calls(), 'people_block')).toEqual([{ handle: 'deniz', on: true }]);
});

for (const [what, answers, words] of [
  ['nobody has the name', { people_find: null }, 'Nobody has this name. Check the spelling.'],
  ['too many tries', { people_find: { often: true } }, 'Too many tries. Wait a little.'],
] as const) test(`not found: ${what}`, async ({ page }) => {
  await open(page, 'call', { answers: { call_state: SNAP, people_me: HERE, ...answers }, size: [1180, 800] });
  await page.getByRole('tab', { name: 'Add a friend' }).click();
  await page.getByLabel('Add by username').fill('den');
  await page.keyboard.press('Enter');
  await expect(page.locator('.pp-find')).toContainText(words);
  await expect(page.locator('.pp-card')).toHaveCount(0);
});

test('without a name of one\'s own nobody is asked, and it says why', async ({ page }) => {
  await open(page, 'call', { answers: { call_state: SNAP, people_me: { ...HERE, handle: '' }, people_find: DENIZ, people_ask: 'profile' }, size: [1180, 900] });
  await page.getByRole('tab', { name: 'Add a friend' }).click();
  await page.getByLabel('Add by username').fill('deniz');
  await page.keyboard.press('Enter');
  await page.getByRole('button', { name: 'Send a friend request' }).click();
  await expect(page.locator('.pp-find').getByRole('alert')).toContainText('Choose a username of your own first');
});

for (const [has, to] of [[{ account: false }, 'account'], [{ call: false }, 'call'], [{ quiet: true }, 'privacy']] as const) test(`what is missing to be found has a button that leads to its page in Settings: ${to}`, async ({ page }) => {
  const st = { configured: true, signedIn: true, step: false, email: 'ay@example.com', name: 'Ay', second: false, locked: false, again: false, hasCode: true, backup: '', newer: false, call: true, callHere: true, callKnown: true, lastSyncMs: 1 };
  const app = await open(page, 'settings', { size: [1100, 900], answers: { cloud_status: st, call_state: SNAP, people_me: { ...HERE, ...has } } });
  await toPage(page, 'Account');
  await page.locator('.pp-row .pp-btn').first().click();
  await expect.poll(async () => (await app.calls()).filter(c => c.cmd === 'settings_open').map(c => c.args)).toEqual([{ page: to }]);
});

test('who asked waits in the list and is answered', async ({ page }) => {
  const app = await open(page, 'call', { answers: { call_state: SNAP, people_me: HERE, people_asks: [{ ...DENIZ, id: 'q1' }], people_answer: true }, size: [1180, 800] });
  await page.getByRole('tab', { name: 'Waiting' }).click();
  await expect(page.locator('.flist')).toContainText('@deniz · wants to be your friend');
  if (process.env.OUT) await page.screenshot({ path: process.env.OUT + '/asks.png' });
  await page.getByRole('button', { name: 'Accept' }).click();
  await expect(page.locator('.flist')).toContainText('They show in your list once you are both online');
  expect(calls(await app.calls(), 'people_answer')).toEqual([{ id: 'q1', answer: 'yes' }]);
});

test('the account\'s page: a name is chosen there, with MoonCall\'s own profile beside it', async ({ page }) => {
  const st = { configured: true, signedIn: true, step: false, email: 'ay@example.com', name: 'Ay', second: false, locked: false, again: false, hasCode: true, backup: '', newer: false, call: true, callHere: true, callKnown: true, lastSyncMs: 1 };
  const app = await open(page, 'settings', { size: [1100, 900], answers: { cloud_status: st, call_state: SNAP, people_me: { ...HERE, handle: '' }, people_save: 'taken' } });
  await page.evaluate(() => { location.hash = 'account'; });
  await page.locator('nav, .side').getByText('Account', { exact: true }).first().click();
  await expect(page.locator('.acct-pinfo')).toContainText('Serra');
  await expect(page.locator('.pp')).toContainText('Nobody can find you by searching');
  await page.getByLabel('Username', { exact: true }).fill('@Serra');
  await page.getByRole('button', { name: 'Turn on', exact: true }).first().click();
  await expect(page.locator('.pp').getByRole('alert')).toHaveText('This name is taken.');
  expect(calls(await app.calls(), 'people_save')).toEqual([{ handle: 'serra', asks: true }]);
  if (process.env.OUT) await page.screenshot({ path: process.env.OUT + '/acct.png' });
});
