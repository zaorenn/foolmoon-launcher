// Yapışık not, göster-öğrensin, tarif ederek bul, nereye basacağım, videonun içinde ara, and Strata among the model servers.
import { test, expect, open, toPage } from './tauri';

const SIZE: [number, number] = [750, 474];
const shot = (n: string) => ({ path: test.info().outputPath(n + '.png') });
// (after it has come up)
const snap = async (page: import('@playwright/test').Page, n: string) => { await page.evaluate(() => Promise.all(document.getAnimations().filter(a => a.effect?.getComputedTiming().iterations !== Infinity).map(a => a.finished.catch(() => {})))); await page.screenshot(shot(n)); };
type W = Awaited<ReturnType<typeof open>>;
const view = (w: W, page: import('@playwright/test').Page, v: string, cls: string) => expect(async () => { await w.emit('launcher-open', v); await expect(page.locator(cls), { timeout: 300 }).toBeVisible(); }).toPass();
const args = async (w: W, cmd: string) => (await w.calls()).filter(c => c.cmd === cmd).map(c => c.args);

test('a note is stuck where one was', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { sticky_look: [[{ kind: 'page', key: 'a.test/x', name: 'a.test/x' }, { kind: 'site', key: 'a.test', name: 'a.test' }], [{ id: 'n1', on: { kind: 'app', key: 'code.exe', name: 'Code' }, text: 'push the branch', made: 1 }]], sticky_save: null } });
  await view(w, page, 'sticky', '.sticky');
  await page.getByRole('radio').nth(1).click();
  await page.locator('.stpaper textarea').fill('pay before the 20th');
  await page.locator('.stpaper .mtgo').click();
  await expect.poll(() => args(w, 'sticky_save')).toMatchObject([{ note: { on: { kind: 'site', key: 'a.test' }, text: 'pay before the 20th' } }]);
  await snap(page, 'sticky');
  await page.keyboard.press('Escape');
  await expect(page.locator('.sticky')).toHaveCount(0);
  // its name is not taken for a note that says it
  await page.locator('.sbar input').fill('not yapıştır');
  await expect(page.locator('[role=option]', { hasText: 'New Note' })).toHaveCount(0);
  await page.locator('.sbar input').fill('sticky note');
  await expect(page.locator('[role=option]').first()).toContainText('Sticky Note');
});

test('a job that was shown is run, renamed and loses a step', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { teach_list: [false, [{ id: 'a1', name: 'Weekly report', steps: ['go to Notepad', 'press “Export”', 'type “plan”'] }]], teach_run: null, teach_change: null, teach_watch: null } });
  await view(w, page, 'teach', '.teach');
  await snap(page, 'teach');
  await page.locator('.lsb li').nth(1).getByRole('button').click();
  await expect.poll(() => args(w, 'teach_change')).toEqual([{ id: 'a1', name: null, without: 1 }]);
  await page.locator('.lsb input').fill('Report');
  await page.locator('.lsb input').press('Enter');
  await expect.poll(async () => (await args(w, 'teach_change')).at(-1)).toEqual({ id: 'a1', name: 'Report', without: null });
  await page.locator('.lsh .mtgo').click();
  await expect.poll(() => args(w, 'teach_run')).toEqual([{ id: 'a1' }]);
});

test('something is found by how it is described', async ({ page }) => {
  const at = new Date(2026, 11, 23, 14).getTime();
  const found = [{ kind: 'page', title: 'Rent table 2026', sub: 'https://a.test/rent', at, app: 'Zen', own: false, score: 3 }, { kind: 'file', title: 'rent.xlsx', sub: 'C:\\Users\\me\\Documents\\rent.xlsx', at, app: '', own: false, score: 2 }];
  const w = await open(page, 'launcher', { size: SIZE, answers: { describe_find: { found, from: at - 3e8, to: at + 2e8, kind: 'page', color: 'green', words: ['table'] }, describe_think: [found[1]], describe_open: null } });
  await view(w, page, 'describe:the green table I looked at last week', '.describe');
  await expect(page.locator('.describe .tlrow')).toHaveCount(2);
  await expect(page.locator('.dsgot')).toContainText('Green');
  await snap(page, 'describe');
  await page.getByRole('button', { name: 'Ask the Model Too' }).click();
  await expect(page.locator('.describe .tlrow')).toHaveCount(1);
  await page.locator('.describe .tlrow').click();
  await expect.poll(() => args(w, 'describe_open')).toEqual([{ kind: 'file', target: 'C:\\Users\\me\\Documents\\rent.xlsx' }]);
});

test('where to press is shown, by name or by a description', async ({ page }) => {
  const items = [{ id: 'm:10', name: 'Save', path: 'File', keys: 'Ctrl+S', kind: 'menu' }, { id: 'u:tab:0:Insert', name: 'Insert', path: '', keys: '', kind: 'tab' }];
  const w = await open(page, 'launcher', { size: SIZE, answers: { controls_list: { app: 'Notepad', items }, controls_press: null, point_show: null } });
  await view(w, page, 'point', '.controls');
  const box = page.getByRole('combobox');
  await box.fill('ins');
  await snap(page, 'point');
  await box.press('Enter');
  await box.press('Shift+Enter');
  expect(await args(w, 'point_show')).toEqual([{ goal: '=u:tab:0:Insert' }]);
  expect(await args(w, 'controls_press')).toEqual([{ id: 'u:tab:0:Insert' }]);
  await box.fill('turn on dark mode');
  await expect(page.locator('.hnone')).toContainText('marked on the screen');
  await box.press('Enter');
  expect((await args(w, 'point_show')).at(-1)).toEqual({ goal: 'turn on dark mode' });
});

test('a video is listened to once, and opens where it is talked about', async ({ page }) => {
  const V = 'C:\\Users\\me\\Videos\\lesson.mp4';
  const rows = [{ path: V, name: 'lesson.mp4', secs: 2400, done: true, some: true, far: null }, { path: 'C:\\v\\talk.mkv', name: 'talk.mkv', secs: 0, done: false, some: false, far: null }];
  const w = await open(page, 'launcher', { size: SIZE, answers: { inside_list: rows, inside_start: null, inside_stop: null, inside_find: [{ path: V, name: 'lesson.mp4', at: 754_000, text: 'Adults need about eight hours of sleep every night, and a dark quiet bedroom helps a lot.' }], inside_think: [], inside_open: null } });
  await view(w, page, 'inside', '.inside');
  await expect(page.locator('.inside .tlrow')).toHaveCount(2);
  await snap(page, 'inside-list');
  await page.locator('.inside .tlrow').nth(1).click();
  await expect.poll(() => args(w, 'inside_start')).toEqual([{ path: 'C:\\v\\talk.mkv' }]);
  await w.emit('inside', { path: 'C:\\v\\talk.mkv', far: 0.42 });
  await expect(page.locator('.invid')).toContainText('Listening · 42%');
  await snap(page, 'inside-far');
  await page.getByRole('button', { name: 'All videos listened to' }).click();
  await page.locator('.inside .tlrow').first().click();
  await page.getByRole('textbox').fill('sleep');
  await expect(page.locator('.inat')).toHaveText('12:34');
  await snap(page, 'inside-found');
  await page.getByRole('textbox').press('Enter');
  await expect.poll(() => args(w, 'inside_open')).toEqual([{ path: V, at: 754_000 }]);
  expect((await args(w, 'inside_find')).at(-1)).toEqual({ text: 'sleep', path: V });
});

test('Strata is a choice with its steps told, and never picked by itself', async ({ page }) => {
  const w = await open(page, 'settings', { size: [1100, 900], answers: { servers_list: [], server_probe: { ok: true, models: ['qwen4-a3b'], error: '' }, server_save: { id: 's1', name: 'Strata', base: 'http://127.0.0.1:8080/v1', model: 'qwen4-a3b' } } });
  await toPage(page, 'MoonAgent');
  await page.getByRole('button', { name: 'Add a server' }).click();
  const form = page.locator('.srvform');
  await expect(form.locator('select').first()).toHaveValue('lms');
  await form.locator('select').first().selectOption('strata');
  await expect(form.locator('li')).toHaveCount(3);
  await form.getByRole('button', { name: 'Test connection' }).click();
  await expect(form.locator('select').last()).toHaveValue('qwen4-a3b');
  await form.screenshot(shot('strata'));
  await form.getByRole('button', { name: 'Save' }).click();
  await expect.poll(async () => (await args(w, 'server_save'))[0]).toMatchObject({ server: { name: 'Strata', base: 'http://127.0.0.1:8080/v1', model: 'qwen4-a3b' } });
  expect((await args(w, 'server_probe'))[0]).toMatchObject({ base: 'http://127.0.0.1:8080/v1' });
});

test('a desk keeps a note and lets go of a file; due dates and explained errors can be turned off', async ({ page }) => {
  const seat = { name: 'Editor', icon: null, screen: 0, at: [0, 0, 500, 1000], stands: 'free', open: ['https://a.test/rent', 'C:\\Users\\me\\plan.docx'] };
  const desk = { id: 'w1', name: 'Work', screens: 1, areas: [[0, 0, 1920, 1040]], start: false, others: true, note: 'finish page 4', seats: [seat] };
  const w = await open(page, 'settings', { size: [1120, 820], answers: { desks_list: [desk], desk_now: { ...desk, id: '', name: '', note: '' }, desk_change: null, desk_forget: null } });
  await toPage(page, 'Windows');
  const card = page.locator('.dk-card', { hasText: 'Work' });
  await expect(card.locator('.dk-note')).toHaveText('finish page 4');
  await card.getByRole('button', { name: 'Edit' }).click();
  const on = page.locator('.dk-card.open');
  await on.locator('.dk-memo textarea').fill('call the bank');
  await on.locator('.dk-memo textarea').blur();
  await expect.poll(async () => (await args(w, 'desk_change')).at(-1)).toMatchObject({ id: 'w1', note: 'call the bank' });
  await expect(on.locator('.dk-open em')).toHaveCount(2);
  await on.locator('.dk-open').scrollIntoViewIfNeeded();
  await snap(page, 'desk');
  await on.locator('.dk-open em').first().getByRole('button').click();
  await expect.poll(async () => (await args(w, 'desk_forget')).length).toBe(1);
  await toPage(page, 'Home');
  for (const m of await page.locator('.more:not(.open) > button').all()) await m.click();
  for (const [name, k] of [['Catch deadlines', 'no_dues'], ['Explain errors', 'no_errors']] as const) {
    const t = page.getByRole('switch', { name: new RegExp(name, 'i') }).first();
    await t.click();
    await expect.poll(async () => (await args(w, 'settings_set')).at(-1)).toMatchObject({ value: { [k]: true } });
  }
});
