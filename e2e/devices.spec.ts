// Settings ▸ Devices: the bridge to the phone and other PCs, turned on, paired and used; and the pairing's question in the notch.
import { expect, test } from '@playwright/test';
import { open } from './tauri';

// a made-up pattern of the size a link's code has
const QR = Array.from({ length: 41 }, (_, y) => Array.from({ length: 41 }, (_, x) => (x < 2 || y < 2 || x > 38 || y > 38 ? '0' : (x * 7 + y * 13 + x * y) % 3 === 0 ? '1' : '0')).join(''));
const OFF = { installed: true, on: false, problem: null, name: null, link: null, qr: null, asks: null, remote: false, devices: [], nearby: [], media: null };
const ON = { ...OFF, on: true, name: 'Masaüstü', link: 'foolmoon://pair?a=192.168.1.4&id=x&n=PC', qr: QR, asks: [] };
const PIXEL = { id: 'p1', name: 'Pixel 9', os: 'android', here: true, battery: { percent: 64, charging: true } };
const said = async (w: { calls: () => Promise<{ cmd: string; args: unknown }[]> }) => (await w.calls()).filter(c => c.cmd === 'phone_ask').map(c => c.args);
const page_ = async (page: import('@playwright/test').Page, st: object, lang: 'tr' | 'en' = 'en') => {
  const w = await open(page, 'settings', { size: [1000, 780], lang, answers: { phone_state: st, phone_send: 2 } });
  await page.getByRole('button', { name: lang === 'tr' ? 'Yan yana' : 'Together', exact: true }).click();
  await page.locator('nav').getByRole('button', { name: lang === 'tr' ? 'Cihazlar' : 'Devices', exact: true }).click();
  return w;
};

test('off, the page says what the bridge does and turns it on', async ({ page }) => {
  const w = await page_(page, OFF);
  await expect(page.locator('.dv-hero h2')).toBeVisible();
  await page.waitForTimeout(400);
  await page.screenshot({ path: test.info().outputPath('hero.png') });
  await w.answer('phone_state', ON);
  await page.getByRole('button', { name: 'Turn the bridge on' }).click();
  await expect(page.getByRole('img', { name: 'Pairing QR code' })).toBeVisible();
  expect((await said(w))[0]).toEqual({ peer: null, what: { do: 'on' } });
  await expect(page.locator('.dv-none').first()).toHaveText('No device is paired yet.');
});

test('without MoonFiles it is installed from here', async ({ page }) => {
  const w = await page_(page, { ...OFF, installed: false });
  await page.getByRole('button', { name: 'Install MoonFiles' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'family_install').map(c => c.args)).toEqual([{ id: 'moonfiles' }]);
});

test('a paired phone gets files, rings, and is unpaired only when asked twice', async ({ page }) => {
  const w = await page_(page, { ...ON, devices: [{ ...PIXEL, here: false, id: 'p2', name: 'Old phone', battery: null }, PIXEL], nearby: [{ id: 'n1', name: 'Tablet', os: 'android' }] });
  const row = page.locator('.dv-dev', { hasText: 'Pixel 9' });
  await expect(page.locator('.dv-dev').first()).toContainText('Pixel 9');
  await expect(row).toContainText('64% · charging');
  await page.waitForTimeout(400);
  await page.screenshot({ path: test.info().outputPath('devices.png'), fullPage: true });
  await row.getByRole('button', { name: 'Send files' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'phone_send').map(c => c.args)).toEqual([{ peer: 'p1' }]);
  await row.getByRole('button', { name: 'Ring it' }).click();
  await row.getByRole('button', { name: 'Unpair: Pixel 9' }).click();
  await row.getByRole('button', { name: 'Keep it' }).click();
  await row.getByRole('button', { name: 'Unpair: Pixel 9' }).click();
  await row.getByRole('button', { name: 'Unpair', exact: true }).click();
  await page.locator('.dv-dev', { hasText: 'Tablet' }).getByRole('button', { name: 'Pair' }).click();
  await expect.poll(() => said(w)).toEqual([
    { peer: null, what: { do: 'refresh' } }, { peer: 'p1', what: { msg: { type: 'ring', on: true } } }, { peer: 'p1', what: { do: 'forget' } }, { peer: 'n1', what: { do: 'pair' } },
  ]);
});

const ASK = { key: 'pair-p1', kind: 'pair', title: 'Pair: Pixel 9', lines: ['Make sure both devices show the same code.'], code: '012 345', no: 'Cancel', yes: 'Pair' };
test('the pairing’s code is shown on the page and in the notch, and answered in either', async ({ page }) => {
  const w = await page_(page, { ...ON, asks: [ASK] });
  await expect(page.locator('.dv-code')).toHaveText('012 345');
  await page.waitForTimeout(300);
  await page.screenshot({ path: test.info().outputPath('ask.png') });
  await page.locator('.dv-ask').getByRole('button', { name: 'Pair' }).click();
  await expect.poll(() => said(w)).toContainEqual({ peer: null, what: { do: 'yes:pair-p1' } });
});

test('in the notch the question waits through a focus session and goes when it is over', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { timers_list: [{ id: 1, label: 'Focus', ends: Date.now() + 1_500_000, secs: 1500 }] } });
  await w.emit('message', { id: 3, app: 'MoonFiles', from: 'Pair: Pixel 9', text: 'Make sure both devices show the same code.', time: Date.now(), buttons: ['Cancel', 'Pair'], kind: 'pair', code: '012 345' });
  await expect(page.locator('.mcode')).toHaveText('012 345');
  await page.waitForTimeout(400);
  await page.screenshot({ path: test.info().outputPath('notch.png') });
  await page.locator('.ichips.asks .go').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'inbox_press').map(c => c.args)).toEqual([{ id: 3, index: 1 }]);
});

test('another PC: how it is added, the open page goes there, and one clipboard', async ({ page }) => {
  const LAP = { id: 'l1', name: 'Dizüstü', os: 'windows', here: true, battery: null };
  const w = await page_(page, { ...ON, clips: false, devices: [LAP] });
  await w.answer('device_do', 'Opened on Dizüstü: Learn Rust');
  const row = page.locator('.dv-dev', { hasText: 'Dizüstü' });
  await expect(row.getByRole('button', { name: 'Ring it' })).toHaveCount(0);
  await row.getByRole('button', { name: 'Open the browser’s page there' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'device_do').map(c => c.args)).toEqual([{ what: 'page', id: 'l1', name: 'Dizüstü' }]);
  await page.getByRole('group', { name: 'Add a device' }).getByRole('button', { name: 'PC' }).click();
  await expect(page.locator('.dv-add ol li')).toHaveCount(3);
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/devices-pc.png` });
  await page.locator('.dv-add').getByRole('button', { name: 'Show' }).click();
  await page.getByRole('switch', { name: 'One clipboard for my PCs' }).click();
  await expect.poll(() => said(w)).toEqual([{ peer: null, what: { do: 'refresh' } }, { peer: null, what: { do: 'everyone' } }, { peer: null, what: { do: 'clips_on' } }]);
});

test('a PC is dragged to where it stands, moved with the keys, and one that stood there steps back', async ({ page }) => {
  const LAP = { id: 'l1', name: 'Laptop', os: 'windows', here: true, side: '', battery: null }, TV = { id: 't1', name: 'Living room', os: 'windows', here: false, side: 'left', battery: null };
  const state = { ...ON, devices: [LAP, TV, PIXEL] };
  const w = await page_(page, state);
  const desk = page.getByRole('group', { name: 'One mouse, one keyboard' });
  await expect(desk.locator('.bs-pc')).toHaveCount(2);
  const lap = desk.locator('.bs-pc', { hasText: 'Laptop' });
  await lap.scrollIntoViewIfNeeded();
  await page.waitForTimeout(500);
  const [me, at] = [(await desk.locator('.bs-me').boundingBox())!, (await lap.boundingBox())!];
  await page.mouse.move(at.x + at.width / 2, at.y + at.height / 2);
  await page.mouse.down();
  await page.mouse.move(me.x + me.width / 2 + 90, me.y + 30, { steps: 8 });
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/beside-drag.png` });
  await page.mouse.move(me.x + me.width / 2 + 150, me.y + 44, { steps: 5 });
  await page.mouse.up();
  await expect.poll(async () => (await said(w)).at(-1)).toEqual({ peer: 'l1', what: { do: 'beside:right' } });
  await w.emit('phone', { ...state, devices: [{ ...LAP, side: 'right' }, TV, PIXEL] });
  await expect(page.locator('.bs-say')).toContainText('right edge');
  await page.waitForTimeout(700);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/beside.png` });
  // the arrow keys do it too; the PC that stood on the left steps back
  await lap.focus();
  await page.keyboard.press('ArrowLeft');
  await expect.poll(async () => (await said(w)).at(-1)).toEqual({ peer: 'l1', what: { do: 'beside:left' } });
  await expect(desk.getByRole('button', { name: /^Living room: not beside/ })).toBeVisible();
  // a click alone moves nothing
  const n = (await said(w)).length;
  await lap.click();
  expect((await said(w)).length).toBe(n);
  // it said no over there: the page says what to do
  await w.emit('phone', { ...state, devices: [{ ...LAP, side: 'left' }, { ...TV, side: '' }, PIXEL], beside: { id: 'l1', name: 'Laptop', side: 'left', state: 'off', at: Date.now() } });
  await expect(page.locator('.bs-say')).toContainText('doesn’t allow it');
});

test('the notch shows that the mouse is on the other PC, and a recording that a click ends', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: {} });
  const there = { id: 'l1', name: 'Laptop', side: 'right', state: 'there' };
  await w.emit('phone', { ...ON, beside: there });
  await expect(page.locator('.bsc')).toHaveText('Laptop');
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/notch-beside.png` });
  await w.emit('phone', { ...ON, beside: null });
  await expect(page.locator('.bsc')).toHaveCount(0);
  // why it did not get in stays a few seconds; an old reason is not shown at all
  await w.emit('phone', { ...ON, beside: { ...there, state: 'off', at: Date.now() - 4500 } });
  await expect(page.locator('.bsc')).toHaveText('Laptop doesn’t allow it');
  await expect(page.locator('.bsc')).toHaveCount(0, { timeout: 4000 });
  await w.emit('film', true);
  await expect(page.locator('.filmc')).toHaveText('0:01', { timeout: 4000 });
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/notch-film.png` });
  await page.locator('.filmc').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'snap_start').map(c => c.args)).toEqual([{ cmd: 'snap:film' }]);
  await w.emit('film', false);
  await expect(page.locator('.filmc')).toHaveCount(0);
});

test('the notch shows that the last minutes are held, and a click on that saves the last of them', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { replay_on: true } });
  const chip = page.locator('.rpl');
  await expect(chip).toHaveAttribute('title', /last 5 minutes/);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/notch-replay.png` });
  await chip.click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'snap_start').map(c => c.args)).toEqual([{ cmd: 'snap:last' }]);
  await w.emit('replay', false);
  await expect(chip).toHaveCount(0);
});

test('an older MoonFiles shows no switch for what it cannot do', async ({ page }) => {
  await page_(page, { ...ON, devices: [PIXEL] });
  await expect(page.getByRole('switch', { name: 'Let my devices use this PC' })).toBeVisible();
  await expect(page.getByRole('switch', { name: 'One clipboard for my PCs' })).toHaveCount(0);
});

test('the launcher offers what a device that is here can do', async ({ page }) => {
  const w = await open(page, 'launcher', { size: [820, 560], answers: { phone_state: { ...ON, devices: [PIXEL, { id: 'off', name: 'Eski', os: 'android', here: false }] }, device_do: 'Opened on Pixel 9: Learn Rust' } });
  await page.locator('input').first().fill('this page');
  await expect(page.locator('.row', { hasText: 'Open This Page There: Pixel 9' })).toBeVisible();
  await expect(page.locator('.row', { hasText: 'Eski' })).toHaveCount(0);
  await page.locator('.row', { hasText: 'Open This Page There: Pixel 9' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'device_do').map(c => c.args)).toEqual([{ what: 'page', id: 'p1', name: 'Pixel 9' }]);
});
