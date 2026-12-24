// MoonCall's backup: the personal key is written down, who keeps the backup, a second step with a passkey, and coming back on a new PC.
import { expect, open, test } from './tauri';
import { clear } from './clear';
import { CAN, DO, ELIF, SNAP, t0 } from './callers';

const KEY = 'MOONKEY-ABCD-EFGH-JKLM-NPQR-STVW-XYZ0-1234-5678-9ABC', CODE = 'AAAA-BBBB-CCCC-DDDD-EEEE';
const KEEP = { saved: false, friends: true, hold: true, second: null as null | { id: string; name: string }[], with: [] as unknown[], server: null as unknown, held: [] as unknown[], other: '', left: 0 };
const snap = (more = {}) => ({ ...SNAP, keep: { ...KEEP, ...more } });
const DOES = { ...DO, map: { ...DO.map, 'keep-key': KEY, 'keep-second-new': CODE } };
const SAFE = { saved: true, with: [{ id: ELIF, name: 'Elif', at: t0 }, { id: CAN, name: 'Can', at: t0 - 3_600_000 }], held: [{ id: ELIF, name: 'Elif', size: 2_400_000, at: t0 }] };
type O = Awaited<ReturnType<typeof open>>;
const did = async (o: O, what: string) => (await o.calls()).filter(c => c.cmd === 'call_do' && (c.args as { what: { do: string } }).what.do === what).map(c => (c.args as { what: Record<string, unknown> }).what);

test('the key is shown when MoonCall is turned on, and has to be typed back', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: { on: false, runs: false, folder: '' }, call_do: DOES }, size: [1040, 700] });
  await expect(page.getByRole('button', { name: 'Turn MoonCall on' })).toBeVisible();
  await page.getByLabel('The name your friends see').fill('Serra');
  await o.answer('call_state', snap());
  await page.getByRole('button', { name: 'Turn MoonCall on' }).click();
  await expect(page.getByRole('heading', { name: 'Save your personal key' })).toBeVisible();
  await expect(page.locator('.code')).toHaveText(KEY);
  await expect(page.getByText('nobody can open your backup, and neither can we')).toBeVisible();
  const saved = page.getByRole('button', { name: 'I saved it' });
  await expect(saved).toBeDisabled();
  await page.getByLabel(/last four/).fill('9abd');
  await expect(saved).toBeDisabled();
  expect(await clear(page)).toEqual([]);
  await page.screenshot({ path: test.info().outputPath('key.png') });
  await page.getByLabel(/last four/).fill('9abc');
  await saved.click();
  expect(await did(o, 'keep-saved')).toHaveLength(1);
  await expect(page.getByRole('tab', { name: 'Online' })).toBeVisible();
});

test('until the key is saved the window asks for it, and the bar leads to the page', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: snap(), call_do: DOES }, size: [1040, 700] });
  await page.locator('.bkbar').getByRole('button', { name: 'Backup settings' }).click();
  await expect(page.getByRole('tab', { name: 'Backup' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.locator('.bkst')).toContainText('The backup has not started yet');
  await o.answer('call_state', snap(SAFE));
  await page.getByLabel(/last four/).fill('9ABC');
  await page.getByRole('button', { name: 'I saved it' }).click();
  await expect(page.locator('.bkst')).toContainText('Your backup is in 2 places');
  await expect(page.locator('.bkbar')).toHaveCount(0);
  await page.screenshot({ path: test.info().outputPath('page.png') });
  await page.getByRole('switch', { name: 'Keep my friends’ backups' }).scrollIntoViewIfNeeded();
  await page.screenshot({ path: test.info().outputPath('low.png') });
  expect(await clear(page)).toEqual([]);
  await page.getByRole('switch', { name: 'With my friends' }).click();
  expect((await did(o, 'keep-friends'))[0].on).toBe(false);
  await page.getByLabel('The server’s code').fill('MOON-SRV');
  await page.getByRole('button', { name: 'Apply' }).click();
  expect((await did(o, 'keep-server'))[0].code).toBe('MOON-SRV');
  await o.answer('call_state', snap({ ...SAFE, other: 'Elif', server: { at: 0, bad: 'room' } }));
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

test('on a new PC: the key, a friend who keeps it, the code of the second step, and everything is back', async ({ page }) => {
  const o = await open(page, 'call', { answers: { call_state: { on: false, runs: false, folder: '' }, call_back_start: { found: [], second: null, codes: 0 }, call_do: DOES }, size: [1040, 700] });
  await page.getByRole('button', { name: 'I have a personal key' }).click();
  await page.getByLabel('Personal key').fill(KEY);
  await page.getByRole('button', { name: 'Look for my backup' }).click();
  await expect(page.getByRole('heading', { name: 'Looking for your backup' })).toBeVisible();
  await page.screenshot({ path: test.info().outputPath('waits.png') });
  await o.answer('call_back_code', { found: [], second: null, codes: 1 });
  await page.getByPlaceholder('MOON-…').fill('MOON-ELIF');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.getByText('Looking in 1 place.')).toBeVisible();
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
