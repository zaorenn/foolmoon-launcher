// MoonCall's backup: the personal key is written down, the account and one's own server keep it, a second step with a passkey, and coming back on a new PC.
import { expect, open, test } from './tauri';
import { clear } from './clear';
import { CAN, DO, ELIF, SNAP, t0 } from './callers';

const KEY = 'MOONKEY-ABCD-EFGH-JKLM-NPQR-STVW-XYZ0-1234-5678-9ABC', CODE = 'AAAA-BBBB-CCCC-DDDD-EEEE';
const KEEP = { saved: false, second: null as null | { id: string; name: string }[], server: null as unknown, other: '', left: 0 };
const snap = (more = {}) => ({ ...SNAP, keep: { ...KEEP, ...more } });
const DOES = { ...DO, map: { ...DO.map, 'keep-key': KEY, 'keep-second-new': CODE } };
const SERVER = { server: { at: t0, bad: '' } }, SAFE = { saved: true, ...SERVER };
const CHATS = { account: true, here: true, on: true, quiet: false, size: 6_291_456, room: 26_214_400, at: t0, left: 0, each: { [ELIF]: 4_000_000, [CAN]: 1_200_000 }, out: [CAN] };
type O = Awaited<ReturnType<typeof open>>;
const did = async (o: O, what: string) => (await o.calls()).filter(c => c.cmd === 'call_do' && (c.args as { what: { do: string } }).what.do === what).map(c => (c.args as { what: Record<string, unknown> }).what);

test('a new profile is asked for no key: no friend holds anything', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: { on: false, runs: false, folder: '' }, call_do: DOES }, size: [1040, 700] });
  await expect(page.getByText('Nobody else’s PC holds a backup of them')).toBeVisible();
  await page.getByLabel('The name your friends see').fill('Serra');
  await o.answer('call_state', snap());
  await page.getByRole('button', { name: 'Turn MoonCall on' }).click();
  await expect(page.getByRole('tab', { name: 'Online' })).toBeVisible();
  await expect(page.locator('.bkbar')).toHaveCount(0);
});

test('the conversations in the account: on and off, how full it is, and what is left out', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: snap(), call_do: DOES, cloud_chats: { ...CHATS, account: false, on: false } }, size: [1040, 700] });
  await page.getByRole('button', { name: 'MoonCall settings' }).first().click();
  await page.getByRole('tab', { name: 'Backup' }).click();
  await page.getByRole('button', { name: 'Open account' }).click();
  expect((await o.calls()).find(c => c.cmd === 'settings_open')!.args).toEqual({ page: 'account' });
  await o.answer('cloud_chats', { ...CHATS, on: false });
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await o.answer('cloud_chats_set', CHATS);
  await page.getByRole('switch', { name: 'In my FoolMoon account' }).click();
  expect((await o.calls()).find(c => c.cmd === 'cloud_chats_set')!.args).toEqual({ on: true });
  await expect(page.getByText(/6 MB of 25 MB used/)).toBeVisible();
  await page.getByRole('button', { name: '1 / 2' }).click();
  await expect(page.getByRole('switch', { name: 'Can', exact: true })).toHaveAttribute('aria-checked', 'false');
  expect(await clear(page)).toEqual([]);
  await page.screenshot({ path: test.info().outputPath('account.png') });
  await o.answer('cloud_chats_leave', { ...CHATS, out: [CAN, ELIF] });
  await page.getByRole('switch', { name: 'Elif', exact: true }).click();
  expect((await o.calls()).find(c => c.cmd === 'cloud_chats_leave')!.args).toEqual({ conv: ELIF, out: true });
  // turning it off deletes what is there, so it asks once more
  await page.getByRole('switch', { name: 'In my FoolMoon account' }).click();
  await expect(page.locator('.really')).toContainText('is deleted');
  await o.answer('cloud_chats_set', { ...CHATS, on: false, size: 0, each: {} });
  await page.getByRole('button', { name: 'Turn off and delete' }).click();
  await expect(page.getByRole('progressbar')).toHaveCount(0);
});

test('a server of one’s own: its code, then the key that opens it is saved, and the bar reminds of it', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: snap(), call_do: DOES }, size: [1040, 700] });
  await expect(page.locator('.bkbar')).toHaveCount(0);
  await page.getByRole('button', { name: 'MoonCall settings' }).first().click();
  await page.getByRole('tab', { name: 'Backup' }).click();
  await o.answer('call_state', snap(SERVER));
  await page.getByLabel('The server’s code').fill('MOON-SRV');
  await page.getByRole('button', { name: 'Apply' }).click();
  expect((await did(o, 'keep-server'))[0].code).toBe('MOON-SRV');
  await expect(page.locator('.code')).toHaveText(KEY);
  const saved = page.getByRole('button', { name: 'I saved it' });
  await page.getByLabel(/last four/).fill('9abd');
  await expect(saved).toBeDisabled();
  await o.answer('call_state', snap(SAFE));
  await page.getByLabel(/last four/).fill('9ABC');
  expect(await clear(page)).toEqual([]);
  await saved.click();
  expect(await did(o, 'keep-saved')).toHaveLength(1);
  await expect(page.getByText(/^Last backup/)).toBeVisible();
  await page.screenshot({ path: test.info().outputPath('page.png') });
  await o.answer('call_state', snap({ saved: true, other: 'Elif', server: { at: 0, bad: 'room' } }));
  await o.emit('call', { t: 'state' });
  await expect(page.locator('.bkwarn')).toContainText('Elif says so');
  await expect(page.getByText('Your room on the server is not enough.')).toBeVisible();
  await page.locator('.bkwarn').getByRole('button', { name: 'Use this PC' }).click();
  expect(await did(o, 'keep-here')).toHaveLength(1);
});

test('a second step: a code that is typed back, and a passkey that gives the same answer when asked again', async ({ page, browserName }) => {
  test.skip(browserName !== 'chromium');
  const c = await page.context().newCDPSession(page);
  await c.send('WebAuthn.enable');
  await c.send('WebAuthn.addVirtualAuthenticator', { options: { protocol: 'ctap2', ctap2Version: 'ctap2_1', transport: 'usb', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true, hasPrf: true } });
  const o = await open(page, 'call', { answers: { call_state: snap(SAFE), call_do: DOES }, size: [1040, 700] });
  await page.getByRole('button', { name: 'MoonCall settings' }).first().click();
  await page.getByRole('tab', { name: 'Backup' }).click();
  await page.getByRole('button', { name: 'Turn on' }).click();
  await expect(page.locator('.code')).toHaveText(CODE);
  expect(await did(o, 'keep-second-on')).toHaveLength(0);
  await o.answer('call_state', snap({ ...SAFE, second: [] }));
  await page.getByLabel(/last four/).fill('EEEE');
  await page.getByRole('button', { name: 'I saved it' }).click();
  await expect(page.getByText('The second step is on')).toBeVisible();
  expect(await did(o, 'keep-second-on')).toHaveLength(1);
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect.poll(async () => (await did(o, 'keep-passkey')).length).toBe(1);
  const made = (await did(o, 'keep-passkey'))[0] as { id: string; answer: string };
  expect(atob(made.answer)).toHaveLength(32);

  // on the way back the same passkey gives the same answer
  await page.getByRole('button', { name: 'Bring it back' }).click();
  await page.getByLabel('Personal key').fill(KEY);
  const look = page.getByRole('button', { name: 'Look for my backup' });
  await expect(look).toBeDisabled();
  await page.getByRole('checkbox').check();
  await o.answer('call_back_start', { found: [{ name: 'Elif', at: t0 }], second: [{ id: made.id, name: 'Phone' }], codes: 0 });
  await o.answer('call_back_take', 12);
  await look.click();
  await page.getByRole('button', { name: 'Use a passkey' }).click();
  await expect(page.getByRole('heading', { name: 'Everything is back' })).toBeVisible();
  expect((await o.calls()).find(x => x.cmd === 'call_back_take')!.args).toEqual({ code: '', passkey: made.id, answer: made.answer });
});

test('on a new PC: the key, the server that keeps it, the code of the second step, and everything is back', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: { on: false, runs: false, folder: '' }, call_back_start: { found: [], second: null, codes: 0 }, call_do: DOES }, size: [1040, 700] });
  await page.getByRole('button', { name: 'I have a personal key' }).click();
  await page.getByLabel('Personal key').fill(KEY);
  await page.getByRole('button', { name: 'Look for my backup' }).click();
  await expect(page.getByRole('heading', { name: 'Looking for your backup' })).toBeVisible();
  await page.screenshot({ path: test.info().outputPath('waits.png') });
  await o.answer('call_back_code', { found: [], second: null, codes: 1 });
  await page.getByPlaceholder('MOON-…').fill('MOON-SRV');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.getByText('Looking on 1 server.')).toBeVisible();
  await o.answer('call_back_state', { found: [{ name: 'Elif', at: t0 }, { name: 'Can', at: t0 - 86_400_000 }], second: [], codes: 1 });
  await o.emit('call', { t: 'back' });
  await expect(page.getByRole('heading', { name: 'Your backup is here' })).toBeVisible();
  const go = page.getByRole('button', { name: 'Bring it back' });
  await expect(go).toBeDisabled();
  await page.getByLabel('Your backup code').fill(CODE);
  expect(await clear(page)).toEqual([]);
  await page.screenshot({ path: test.info().outputPath('found.png') });
  await o.answer('call_back_take', 1204);
  await go.click();
  await expect(page.getByText('Your profile, friends and 1204 messages came back.')).toBeVisible();
  // it stays until it was read, though MoonCall is on by now
  await o.answer('call_state', snap(SAFE));
  await o.emit('call', { t: 'state' });
  await expect(page.getByText('turn MoonCall off there')).toBeVisible();
  await page.getByRole('button', { name: 'Go on' }).click();
  await expect(page.getByRole('tab', { name: 'Online' })).toBeVisible();
});
