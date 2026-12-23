// Notifications in the notch: the card of one that came, the tab that keeps them, and the paired phone's row.
import { expect, test } from '@playwright/test';
import { open } from './tauri';

const PNG = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
const NOW = () => Date.now();
const chat = (o: object = {}) => ({ id: 1, app: 'WhatsApp', from: 'Ada', text: 'Are you coming?', time: NOW(), reply: true, buttons: [], open: true, phone: null, icon: null, kind: '', ...o });
const PHONE = { installed: true, on: true, problem: null, name: 'Masa', link: 'foolmoon://pair?x=1', remote: true, nearby: [], devices: [{ id: 'p1', name: 'Pixel 9', os: 'android', here: true, battery: { percent: 82, charging: true } }, { id: 'pc2', name: 'Laptop', os: 'windows', here: true, battery: null }], media: { peer: 'p1', title: 'Yıldızların Altında', artist: 'Barış', playing: true } };
const said = async (w: { calls: () => Promise<{ cmd: string; args: unknown }[]> }, cmd: string) => (await w.calls()).filter(c => c.cmd === cmd).map(c => c.args);

test('a message is answered on its card, with one of the short answers or in words', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460] });
  await w.emit('message', chat());
  await expect(page.locator('.mtext')).toHaveText('Are you coming?');
  await expect(page.locator('.ichip')).toHaveText(['Yes', 'No', 'I’ll write in a bit']);
  await page.waitForTimeout(400);
  await page.screenshot({ path: test.info().outputPath('card.png') });
  await page.getByPlaceholder('Reply to Ada…').fill('Ten minutes');
  await page.keyboard.press('Enter');
  await expect.poll(() => said(w, 'inbox_reply')).toEqual([{ id: 1, text: 'Ten minutes' }]);
  await expect(page.locator('.mreply .ok')).toContainText('Sent');
  // it goes away by itself
  await expect(page.locator('.pill.msg')).toHaveCount(0, { timeout: 4000 });
});

test('an answer that did not go says why, and the words stay', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { inbox_reply: { __err: 'The phone is not on this network' } } });
  await w.emit('message', chat());
  await page.locator('.ichip', { hasText: 'Yes' }).click();
  await expect(page.getByRole('alert')).toHaveText('The phone is not on this network');
  await expect(page.locator('.mreply input')).toHaveValue('Yes');
  await expect(page.locator('.mreply input')).toBeEnabled();
});

test('a one-time code is a click away, and nobody is asked to answer it', async ({ page }) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  const w = await open(page, 'notch', { size: [680, 460] });
  await w.emit('message', chat({ from: 'BANKA', app: 'Messages', text: 'Your verification code is 482 913. Do not share it.', reply: false }));
  await page.getByRole('button', { name: 'Copy the code 482913' }).click();
  await expect(page.locator('.ichip.go')).toHaveText('Copied');
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('482913');
  await expect(page.locator('.mreply')).toHaveCount(0);
});

test('a ringing phone keeps its card until it stops, with a green and a red button', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460] });
  await w.emit('message', chat({ id: 7, app: 'Phone', from: 'Mom', text: '', kind: 'call', reply: false, buttons: ['Decline', 'Answer'], phone: 'Pixel 9' }));
  await expect(page.locator('.ichips.call .no')).toHaveText('Decline');
  await page.waitForTimeout(400);
  await page.screenshot({ path: test.info().outputPath('ring.png') });
  // another message meanwhile does not take its place
  await w.emit('message', chat({ id: 8 }));
  await expect(page.locator('.who b')).toHaveText('Mom');
  await page.locator('.ichips.call .no').click();
  await expect.poll(() => said(w, 'inbox_press')).toEqual([{ id: 7, index: 0 }]);
  await w.emit('message', chat({ id: 9, from: 'Dad', kind: 'call', reply: false, buttons: ['Decline', 'Answer'], text: '' }));
  await w.emit('message-gone', 9);
  await expect(page.locator('.pill.msg')).toHaveCount(0);
});

const LIST = [
  chat({ id: 14, text: 'I’m at the door', time: NOW() - 60_000 }),
  chat({ id: 13, text: 'Where are you?', time: NOW() - 180_000 }),
  chat({ id: 12, app: 'Gmail', from: 'Order #4471', text: 'Your package is on its way', time: NOW() - 900_000, reply: false, buttons: ['Archive', 'Reply'], phone: 'Pixel 9', icon: 'phone:com.google.android.gm' }),
  chat({ id: 11, app: 'Discord', from: 'Can', text: 'gg', time: NOW() - 3_900_000, answered: 'gg wp' }),
];
async function tab(page: import('@playwright/test').Page, answers: Record<string, unknown> = {}) {
  const w = await open(page, 'notch', { size: [680, 520], answers: { inbox_list: LIST, phone_state: PHONE, phone_icons: { 'com.google.android.gm': PNG }, ...answers } });
  await expect(async () => {
    await w.emit('notch-keys');
    await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
  }).toPass();
  await page.getByRole('button', { name: 'Notifications', exact: true }).click();
  await expect(page.locator('.pill')).toHaveClass(/\binbox\b/);
  return w;
}

test('the tab keeps what came: one line for a person, answered in place', async ({ page }) => {
  const w = await tab(page);
  await expect(page.locator('.ilist li')).toHaveCount(3);
  await expect(page.locator('.ilist li').first().locator('.itop em')).toHaveText('2');
  await expect(page.locator('.ilist li').nth(2)).toContainText('You answered: gg wp');
  await expect(page.locator('.ilist li').nth(1).locator('.imark')).toHaveAttribute('src', PNG);
  await page.waitForTimeout(500);
  await page.screenshot({ path: test.info().outputPath('list.png') });
  await page.locator('.ilist .imain').first().click();
  await expect(page.locator('.iline')).toHaveText(['Where are you?', 'I’m at the door']);
  await page.waitForTimeout(500);
  await page.screenshot({ path: test.info().outputPath('open.png') });
  await page.locator('.iopen input').fill('Coming down');
  await page.keyboard.press('Enter');
  await expect.poll(() => said(w, 'inbox_reply')).toEqual([{ id: 14, text: 'Coming down' }]);
  // the notch is still on its tab, and what is put away goes for the whole person
  await expect(page.locator('.pill')).toHaveClass(/\binbox\b/);
  await page.locator('.ilist li').nth(1).hover();
  await page.getByRole('button', { name: 'Close: Order #4471' }).click();
  await expect.poll(() => said(w, 'inbox_dismiss')).toEqual([{ id: 12 }]);
});

test('the phone’s row rings it, sends the clipboard and works its player', async ({ page }) => {
  const w = await tab(page, { clip_list: [{ id: 'a', kind: 'text', text: 'Hello', files: [], w: 0, h: 0, app: '', time: 1, pinned: false, copies: 1 }] });
  await expect(page.locator('.iphone')).toHaveCount(1);
  await expect(page.locator('.ibat em')).toHaveText('82');
  await page.getByRole('button', { name: 'Ring the phone' }).click();
  await page.getByRole('button', { name: 'Stop ringing' }).click();
  await page.getByRole('button', { name: 'Send the clipboard to the phone' }).click();
  await expect.poll(() => said(w, 'phone_ask')).toEqual([
    { peer: 'p1', what: { msg: { type: 'ring', on: true } } }, { peer: 'p1', what: { msg: { type: 'ring', on: false } } }, { peer: 'p1', what: { msg: { type: 'clip', text: 'Hello' } } },
  ]);
});

test('with nothing read yet the tab says what it is for and turns it on', async ({ page }) => {
  const w = await tab(page, { inbox_list: [], phone_state: { ...PHONE, devices: [], on: false, media: null } });
  await page.waitForTimeout(400);
  await page.screenshot({ path: test.info().outputPath('off.png') });
  await page.getByRole('button', { name: 'This PC’s notifications' }).click();
  await expect.poll(async () => (await said(w, 'settings_set'))[0]).toMatchObject({ value: { msg_watch: true, msg_all: true } });
  await expect(page.locator('.izero b')).toHaveText('Nothing new');
});

test('files on the shelf go to a paired device', async ({ page }) => {
  const w = await tab(page, { shelf_list: [{ kind: 'file', path: 'C:\\a.pdf', name: 'a.pdf', added: 1, exists: true, size: 10, dir: false, image: false }] });
  await page.getByRole('button', { name: 'Shelf', exact: true }).click();
  await page.getByRole('button', { name: 'Laptop' }).click();
  await expect.poll(() => said(w, 'phone_ask')).toEqual([{ peer: 'pc2', what: { files: ['C:\\a.pdf'] } }]);
  await expect(page.locator('.isendto.ok')).toContainText('Laptop has them');
});

test('at rest it says how many came', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { inbox_list: [] } });
  await w.answer('inbox_list', [chat({ id: 5, time: NOW() + 1000 }), chat({ id: 6, from: 'Can', time: NOW() + 1000 })]);
  await w.emit('inbox', 2);
  await expect(page.locator('.newn')).toHaveText('2');
});

test('from its card a message is put off, silenced, or its sender let through a focus session', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { notices: { quiet: [], close: [], later: [] } } });
  await w.emit('message', chat());
  await page.getByRole('button', { name: 'Later, quiet…' }).click();
  await expect(page.locator('.iput')).toBeVisible();
  // the short answers make room for it
  await expect(page.locator('.ichips')).toHaveCount(0);
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/notch-putoff.png` });
  await page.getByRole('group', { name: 'Quiet' }).getByRole('button', { name: 'Always' }).click();
  await page.getByTitle('The person, or the whole app').click();
  await page.getByRole('group', { name: 'Quiet' }).getByRole('button', { name: '1 hour' }).click();
  await page.getByRole('button', { name: 'Let through while I focus' }).click();
  const quiet = (await said(w, 'notices_quiet')) as { name: string; from: string; until: number }[];
  expect(quiet.map(q => [q.name, q.from, q.until > 0])).toEqual([['WhatsApp', 'Ada', false], ['WhatsApp', '', true]]);
  expect(await said(w, 'notices_close')).toEqual([{ name: 'WhatsApp', from: 'Ada', on: true }]);
  // the rule shows on the card, and one press takes it back
  await w.answer('notices', { quiet: [{ app: 'whatsapp', from: '', until: 0 }], close: [{ app: 'WhatsApp', from: 'Ada', until: 0 }], later: [] });
  await w.emit('notices');
  await page.getByRole('group', { name: 'Quiet' }).getByRole('button', { name: 'Always' }).click();
  expect(((await said(w, 'notices_quiet')) as { until: null }[]).at(-1)).toEqual({ name: 'WhatsApp', from: '', until: null });
  await expect(page.getByRole('button', { name: 'Ada gets through while you focus' })).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('group', { name: 'Later' }).getByRole('button', { name: '10 minutes' }).click();
  await expect(page.locator('.pill.msg')).toHaveCount(0);
  const off = (await said(w, 'inbox_later')) as { id: number; at: number }[];
  expect(off).toHaveLength(1);
  expect(Math.abs(off[0].at - NOW() - 600_000)).toBeLessThan(10_000);
  expect(await said(w, 'inbox_dismiss')).toEqual([]);
});

test('during a focus session only somebody close comes through', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { focus_state: { on: true, until: NOW() + 600_000 } } });
  await w.emit('timers', [{ id: 1, label: 'Focus', end: NOW() + 600_000 }]);
  await w.emit('message', chat({ id: 5, from: 'Ada', close: true }));
  await expect(page.locator('.pill.msg .who b')).toHaveText('Ada');
});

test('in the list a line is pushed aside: right it is put away, left it comes back in an hour', async ({ page }) => {
  const list = [chat({ id: 1, from: 'Ada' }), chat({ id: 2, from: 'Can', close: true }), chat({ id: 3, from: 'News', app: 'Mail', quiet: true, reply: false })];
  const w = await tab(page, { inbox_list: list, phone_state: null, notices: { quiet: [], close: [], later: [{ at: NOW() + 3_600_000, m: chat({ id: 9, from: 'Ece', text: 'Did you read it?' }) }] } });
  const line = (name: string) => page.locator('.ilist li', { hasText: name });
  await expect(line('Ada')).toBeVisible();
  await page.waitForTimeout(500);
  const push = async (name: string, by: number, shot = '') => {
    const b = (await line(name).boundingBox())!;
    await page.mouse.move(b.x + 200, b.y + b.height / 2);
    await page.mouse.down();
    for (let i = 1; i <= 8; i++) await page.mouse.move(b.x + 200 + (by * i) / 8, b.y + b.height / 2);
    if (shot) { await page.waitForTimeout(120); await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/${shot}.png` }); }
    await page.mouse.up();
  };
  // a little is a change of mind, and no click either
  await push('Ada', 40);
  await page.waitForTimeout(300);
  await expect(page.locator('.iopen')).toHaveCount(0);
  await push('Ada', 150, 'notch-push-away');
  await expect.poll(() => said(w, 'inbox_dismiss')).toEqual([{ id: 1 }]);
  await push('Can', -150, 'notch-push-later');
  await expect.poll(async () => ((await said(w, 'inbox_later')) as { id: number }[]).map(x => x.id)).toEqual([2]);
  // what waits is under the list
  await page.getByRole('button', { name: /comes back later/ }).click();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${process.env.SHOTS ?? 'test-results'}/notch-waiting.png` });
  await page.getByRole('button', { name: 'Bring it back now: Ece' }).click();
  expect(await said(w, 'notices_later')).toEqual([{ id: 9, backNow: true }]);
});
