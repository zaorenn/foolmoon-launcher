// The waiting pocket: a render that ends, a download that is done, a friend who comes online; and what is done then.
import { test, expect, open } from './tauri';
import type { Page } from '@playwright/test';

const SIZE: [number, number] = [680, 460];
const CHOICES = {
  downloads: true, song: 'Uzun İnce Bir Yoldayım', battery: 62, plugged: false, net: false, phone: true,
  programs: [{ exe: 'blender.exe', name: 'Blender' }, { exe: 'resolve.exe', name: 'DaVinci Resolve' }, { exe: 'code.exe', name: 'Visual Studio Code' }],
  friends: [{ id: 'f1', name: 'Elif' }],
};
const WAITS = [
  { id: 7, when: 'When Blender is done working', then: 'I shut the PC down', kind: 'quiet', since: Date.now() - 60_000 },
  { id: 8, when: 'When Elif comes online', then: 'I tell you', kind: 'friend', since: Date.now() - 60_000 },
];
const did = async (w: Awaited<ReturnType<typeof open>>, cmd: string) => (await w.calls()).filter(c => c.cmd === cmd).map(c => c.args as Record<string, unknown>);
const focusTab = async (page: Page, w: Awaited<ReturnType<typeof open>>) => {
  await expect(async () => { await w.emit('notch-hover', true); await expect(page.locator('.tabs, .pager').first()).toBeVisible({ timeout: 600 }); }).toPass();
  await page.locator('.pager').getByRole('tab', { name: 'Focus' }).or(page.locator('.pager').getByRole('button', { name: 'Focus' })).first().click();
  await expect(page.locator('.pill.focus')).toBeVisible();
};

test('something is put in the pocket by hand, and taken out again', async ({ page }) => {
  const w = await open(page, 'notch', { size: SIZE, answers: { waits_list: WAITS, wait_choices: CHOICES } });
  // while something waits a small hourglass stands on the resting notch
  await expect(page.getByLabel('Waiting for 2 things')).toBeVisible();
  await focusTab(page, w);
  const list = page.getByRole('list', { name: 'Waiting' });
  await expect(list.locator('li')).toHaveCount(2);
  await expect(list.locator('li').first()).toContainText('When Blender is done workingI shut the PC down');
  await page.waitForTimeout(400);
  await page.screenshot({ path: test.info().outputPath('list.png') });
  await list.getByRole('button', { name: 'Stop waiting: When Elif comes online' }).click();
  await expect.poll(() => did(w, 'wait_drop')).toEqual([{ id: 8 }]);
  await w.emit('waits', WAITS.slice(0, 1));
  await expect(list.locator('li')).toHaveCount(1);

  await page.getByRole('button', { name: 'Wait for something' }).click();
  const make = page.locator('.wt-make');
  await expect(make.locator('.wt-kinds button').first()).toContainText('Downloads are done');
  await expect(make.getByTitle('Uzun İnce Bir Yoldayım')).toContainText('What plays is over');
  await page.waitForTimeout(300);
  await page.screenshot({ path: test.info().outputPath('kinds.png') });
  await make.getByRole('button', { name: 'A program is done' }).click();
  const go = make.getByRole('button', { name: 'Wait', exact: true });
  await expect(go).toBeDisabled();
  await make.getByRole('button', { name: 'DaVinci Resolve' }).click();
  await make.getByRole('radio', { name: 'Shut down' }).click();
  await expect(make.locator('.wt-end')).toContainText('When DaVinci Resolve is done workingShut down');
  await page.waitForTimeout(300);
  await page.screenshot({ path: test.info().outputPath('then.png') });
  await go.click();
  await expect.poll(() => did(w, 'wait_add')).toEqual([{ when: { on: 'quiet', exe: 'resolve.exe', name: 'DaVinci Resolve' }, then: 'shutdown' }]);
  await expect(make).toHaveCount(0);

  // or in one's own words, in the box where reminders are written
  await page.locator('.qrem input').fill('when the download is done open Blender');
  await page.keyboard.press('Enter');
  await expect.poll(() => did(w, 'wait_make')).toEqual([{ text: 'when the download is done open Blender' }]);
});

test('the PC goes off only after a minute in which it can be stopped', async ({ page }) => {
  const w = await open(page, 'notch', { size: SIZE });
  await w.emit('wait-due', { id: 7, kind: 'quiet', title: 'Blender is done working', text: 'The PC will shut down', secs: 60, act: 'shutdown' });
  const card = page.getByRole('alertdialog', { name: 'Blender is done working' });
  await expect(card).toContainText('The PC will shut down');
  await expect(card).toContainText(/5\d s/);
  await page.waitForTimeout(500);
  await page.screenshot({ path: test.info().outputPath('off.png') });
  await card.getByRole('button', { name: 'Stop' }).click();
  await expect.poll(() => did(w, 'wait_off')).toEqual([{ id: 7, act: 'shutdown', now: false }]);
  await expect(page.locator('.pill.due')).toHaveCount(0);

  // one that only tells is read and gone, and nothing is stopped by that
  await w.emit('wait-due', { id: 9, kind: 'friend', title: 'Elif is online', text: 'It took 12 min', secs: 0, act: '' });
  await expect(page.locator('.pill.due')).toContainText('It took 12 min');
  await page.waitForTimeout(500);
  await page.screenshot({ path: test.info().outputPath('told.png') });
  await page.getByRole('button', { name: 'OK' }).click();
  await expect(page.locator('.pill.due')).toHaveCount(0);
  expect(await did(w, 'wait_off')).toHaveLength(1);
});

test('the launcher says what a sentence does before it is done', async ({ page }) => {
  const w = await open(page, 'launcher', { size: [750, 474], answers: { voice_explain: { what: 'When the downloads are done: I shut the PC down' } } });
  await page.locator('.sbar input').fill('shut down the pc when the downloads are done');
  await expect(page.locator('.row.s')).toContainText('When the downloads are done: I shut the PC down');
  await page.waitForTimeout(400);
  await page.screenshot({ path: test.info().outputPath('deed.png') });
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await w.calls()).filter(c => /emit/.test(c.cmd)).map(c => JSON.stringify(c.args)).join()).toContain('shut down the pc when the downloads are done');
});

test('a sentence that has something done later is no timer, in the launcher and in the notch', async ({ page }) => {
  const text = 'in 30 minutes shut down the computer', what = 'At 11:20: shut the PC down', later = { voice_explain: { what, wait: true } };
  let w = await open(page, 'launcher', { size: [750, 474], answers: later });
  const count = async (c: string) => (await w.calls()).filter(x => x.cmd === c).length;
  await page.locator('.sbar input').fill(text);
  await page.keyboard.press('Enter'); // before it was explained
  await expect.poll(async () => (await w.calls()).filter(c => /emit/.test(c.cmd)).map(c => JSON.stringify(c.args)).join()).toContain(text);
  await page.locator('.sbar input').fill(text + ' ');
  await expect(page.locator('.row.s')).toContainText(what);
  expect(await count('timer_start')).toBe(0);
  // a timer stays one
  w = await open(page, 'launcher', { size: [750, 474], answers: { voice_explain: { what: 'x' } } });
  await page.locator('.sbar input').fill('10 minutes tea');
  await page.keyboard.press('Enter');
  await expect.poll(() => count('timer_start')).toBe(1);
  w = await open(page, 'notch', { size: SIZE, answers: { ...later, waits_list: [], wait_choices: CHOICES } });
  await focusTab(page, w);
  await page.locator('.qrem input').fill(text);
  await page.keyboard.press('Enter');
  await expect.poll(() => count('wait_make')).toBe(1);
  expect(await count('timer_start')).toBe(0);
});

test('with the language left to Windows the focus tab opens too', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.lang', 'system'));
  const w = await open(page, 'notch', { size: SIZE, answers: { waits_list: WAITS, wait_choices: CHOICES } });
  await page.evaluate(() => localStorage.setItem('fm.lang', 'system'));
  await page.reload();
  await focusTab(page, w);
  await expect(page.getByRole('list', { name: 'Waiting' }).locator('li')).toHaveCount(2);
  await expect(page.locator('.crash, .oops')).toHaveCount(0);
});

test('a part of the screen is waited for, with a word or without', async ({ page }) => {
  const w = await open(page, 'notch', { size: SIZE, answers: { waits_list: WAITS, wait_choices: { ...CHOICES, net: true }, wait_add: null } });
  await focusTab(page, w);
  await page.getByRole('button', { name: 'Wait for something' }).click();
  const make = page.locator('.wt-make');
  await expect(make.locator('.wt-kinds button')).toHaveCount(10);
  // every way in is on the notch, none under its edge
  const box = (await make.boundingBox())!, last = (await make.locator('.wt-kinds button').last().boundingBox())!;
  expect(last.y + last.height).toBeLessThanOrEqual(box.y + box.height + 1);
  await page.waitForTimeout(300);
  await page.screenshot({ path: test.info().outputPath('kinds.png') });
  await make.getByRole('button', { name: 'The screen changes' }).click();
  await expect(make.locator('.wt-end')).toContainText('When the place you choose changes');
  await make.getByLabel(/Which word/).fill('Done');
  await expect(make.locator('.wt-end')).toContainText('When the place you choose says “Done”');
  await make.getByRole('button', { name: 'Wait', exact: true }).click();
  await expect.poll(() => did(w, 'wait_add')).toEqual([{ when: { on: 'spot', hwnd: 0, at: [0, 0, 0, 0], word: 'Done' }, then: '' }]);
});
