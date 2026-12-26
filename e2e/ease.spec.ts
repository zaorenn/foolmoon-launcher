// What makes the everyday easier: nothing hidden runs from an empty bar, a card for what happened while
// one was away, moving the sound, a look for the day and one for the night, and undo in Settings.
import { test, expect, open, SETTINGS, toPage } from './tauri';
import type { Page } from '@playwright/test';

const APPS = [{ name: 'Spotify', id: 'spotify', uses: 31 }, { name: 'Notepad', id: 'notepad', uses: 4 }];
const OUTS = [{ id: 'a', name: 'Realtek(R) Audio', kind: 'speakers', on: true }, { id: 'b', name: 'WH-1000XM4', kind: 'headphones', on: false }];
const CLIPS = [1, 2, 3].map(i => ({ id: 'c' + i, kind: 'text', text: 'Copied ' + i, files: [], w: 0, h: 0, app: 'Notepad', time: i, pinned: false, copies: 1 }));
const T0 = new Date(2026, 11, 22, 13, 20).getTime();
const RECAP = {
  since: T0, until: T0 + 45 * 60_000, more: 0,
  things: [
    { kind: 'call', at: T0 + 60_000, n: 2, who: 'Can', app: 'MoonCall', text: '', conv: 'c1' },
    { kind: 'message', at: T0 + 120_000, n: 3, who: 'Deniz', app: 'WhatsApp', text: 'Are you coming?', conv: null },
    { kind: 'agent', at: T0 + 180_000, n: 1, who: 'sort my downloads', app: 'MoonAgent', text: '', conv: null },
    { kind: 'timer', at: T0 + 240_000, n: 1, who: 'tea', app: '', text: '', conv: null },
    { kind: 'download', at: T0 + 300_000, n: 2, who: 'a.zip', app: 'MoonGet', text: 'b.pdf, a.zip', conv: null },
  ],
};
const called = async (w: Awaited<ReturnType<typeof open>>, cmd: string) => (await w.calls()).filter(c => c.cmd === cmd).map(c => c.args as Record<string, unknown>);
const look = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look') || '{}'));

test('Enter on the empty bar runs nothing out of sight: it shows the list, and the second one runs what is seen', async ({ page }) => {
  const w = await open(page, 'launcher', { size: [750, 474], answers: { apps_list: APPS } });
  const lch = page.locator('.lch');
  await expect(page.locator('.qa.show')).toContainText('Suggestions');
  await page.keyboard.press('Enter');
  await expect(lch).not.toHaveClass(/\bbare\b/);
  expect(await called(w, 'app_launch')).toEqual([]);
  await expect(page.locator('.row.s')).toContainText('Spotify');
  // Esc folds the list, and only the next one closes the launcher
  await page.keyboard.press('Escape');
  await expect(lch).toHaveClass(/\bbare\b/);
  expect(await called(w, 'launcher_hide')).toEqual([]);
  await page.keyboard.press('ArrowDown');
  await expect(lch).not.toHaveClass(/\bbare\b/);
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await w.calls()).some(c => /launch/.test(c.cmd) && JSON.stringify(c.args).includes('spotify'))).toBe(true);
});

test('the sound is moved from the launcher, by the device’s name or by what it is', async ({ page }) => {
  const w = await open(page, 'launcher', { size: [750, 474], answers: { apps_list: APPS, outputs_list: OUTS, output_choose: OUTS.map(o => ({ ...o, on: o.id === 'b' })) } });
  await page.locator('.sbar input').fill('headphones');
  await expect(page.locator('.row', { hasText: 'Play Sound Through WH-1000XM4' })).toBeVisible();
  await page.locator('.sbar input').fill('wh-10');
  await expect(page.locator('.row.s')).toContainText('WH-1000XM4');
  await page.keyboard.press('Enter');
  await expect.poll(() => called(w, 'output_choose')).toEqual([{ id: 'b' }]);
  await expect(page.locator('.toast')).toContainText('WH-1000XM4');
});

test('no snippets, no row that searches them', async ({ page }) => {
  await open(page, 'launcher', { size: [750, 474], answers: { apps_list: APPS, snippets_list: [], links_list: [{ id: 'google', name: 'Google', keyword: 'g', url: 'https://www.google.com/search?q={query}', uses: 0 }] } });
  await page.locator('.sbar input').fill('something');
  await expect(page.locator('.row', { hasText: 'Google' })).toBeVisible();
  await expect(page.locator('.row', { hasText: 'Search Snippets' })).toHaveCount(0);
});

test('back at the PC, one card says what happened meanwhile and goes when it was read', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460] });
  await w.emit('away', RECAP);
  const card = page.locator('.recap .rcl');
  await expect(page.locator('.pill.recap')).toContainText('While you were away');
  await expect(card.locator('li')).toHaveCount(5);
  await expect(card.locator('li').nth(0)).toContainText('Called 2 times');
  await expect(card.locator('li').nth(1)).toContainText('3 messages · Are you coming?');
  await expect(card.locator('li').nth(4)).toContainText('2 files downloaded');
  await card.locator('li').nth(0).getByRole('button').click();
  await expect.poll(() => called(w, 'call_open')).toEqual([{ conv: 'c1' }]);
  await expect(page.locator('.pill.recap')).toHaveCount(0);
});

test('the card can be switched off, and waits for the end of a focus session', async ({ page }) => {
  const timer = { id: 1, label: 'Focus', ends: Date.now() + 600_000, secs: 600 };
  const w = await open(page, 'notch', { size: [680, 460], answers: { timers_list: [timer] } });
  await expect(page.locator('.tmr').first()).toBeVisible();
  await w.emit('away', RECAP);
  await page.waitForTimeout(300);
  await expect(page.locator('.pill.recap')).toHaveCount(0);
  await w.emit('timers', []);
  await expect(page.locator('.pill.recap')).toBeVisible();
  await page.evaluate(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, recap: false })));
  await page.reload();
  await page.locator('.pill').waitFor();
  await w.emit('away', RECAP);
  await page.waitForTimeout(300);
  await expect(page.locator('.pill.recap')).toHaveCount(0);
});

test('the system panel moves the sound to the headphones', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, sys: true })));
  const w = await open(page, 'notch', { size: [680, 560], answers: { outputs_list: OUTS, output_choose: OUTS.map(o => ({ ...o, on: o.id === 'b' })) } });
  await expect(async () => { await w.emit('notch-keys'); await expect(page.locator('.pager')).toBeVisible({ timeout: 500 }); }).toPass();
  await page.getByRole('button', { name: 'System', exact: true }).click();
  const now = page.locator('.qout.now');
  await expect(now).toContainText('Realtek(R) Audio');
  await now.click();
  const outs = page.getByRole('radiogroup', { name: 'Play sound through' });
  await expect(outs.getByRole('radio', { checked: true })).toHaveText('Realtek(R) Audio');
  await outs.getByRole('radio', { name: 'WH-1000XM4' }).click();
  await expect(outs).toHaveCount(0);
  await expect(now).toContainText('WH-1000XM4');
  expect(await called(w, 'output_choose')).toEqual([{ id: 'b' }]);
});

test('an answer can be read while the voice still gets ready', async ({ page }) => {
  const w = await open(page, 'notch', { size: [680, 460], answers: { settings_get: { ...SETTINGS, pet_off: true }, agent_prompt: { __wait: 'turn-end' }, tts_speak: { __wait: 'voice' } } });
  await w.emit('agent-ask', { agent: 'moon', text: 'hello', voice: true });
  await w.emit('acp-update', { agent: 'moon', update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'The meeting is on Friday. ' } } });
  await expect(page.locator('.pill.say')).toContainText('The meeting is on Friday.');
  await page.locator('.sayb').click();
  await expect(page.locator('.pill.agent')).toContainText('The meeting is on Friday.');
});

test('Settings: a colour, a switch and a slider are taken back with Ctrl+Z and done again with Ctrl+Y', async ({ page }) => {
  const w = await open(page, 'settings', { size: [1000, 680], answers: { settings_get: { ...SETTINGS, autostart: false }, settings_set: [] } });
  const undo = page.getByRole('button', { name: 'Undo', exact: true });
  await expect(undo).toBeDisabled();
  await page.getByRole('switch', { name: 'Start with Windows' }).click();
  await expect(undo).toBeEnabled();
  await toPage(page, 'Appearance');
  await page.locator('main button.swc[title="#4F9D69"]').click();
  expect((await look(page)).accent).toBe('#4F9D69');
  await page.waitForTimeout(950);
  const size = page.locator('main .field', { hasText: 'Text size' }).locator('input[type=range]');
  await size.focus();
  for (let i = 0; i < 3; i++) await page.keyboard.press('ArrowRight');
  const big = (await look(page)).font;
  expect(big).toBeGreaterThan(100);
  await toPage(page, 'Notch');
  // back to the page it was changed on, the slider in one step
  await page.keyboard.press('Control+z');
  await expect(page.locator('main h1')).toHaveText('Appearance');
  expect(await look(page)).toMatchObject({ font: 100, accent: '#4F9D69' });
  await page.keyboard.press('Control+z');
  await expect.poll(async () => (await look(page)).accent).toBe('');
  await page.keyboard.press('Control+z');
  await expect.poll(async () => (await called(w, 'settings_set')).map(a => (a.s ?? a.settings ?? Object.values(a)[0]) as { autostart: boolean }).map(s => s.autostart)).toEqual([true, false]);
  await expect(undo).toBeDisabled();
  for (let i = 0; i < 3; i++) { await page.keyboard.press('Control+y'); await page.waitForTimeout(60); }
  expect(await look(page)).toMatchObject({ font: big, accent: '#4F9D69' });
});

test('Settings: a look for the day and one for the night, each keeping what was changed while it was on', async ({ page }) => {
  await page.clock.setFixedTime(new Date(2026, 11, 22, 12, 0));
  await page.addInitScript(() => { if (!localStorage.getItem('fm.look')) { localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'ceramic', accent: '#B65C86' })); localStorage.setItem('fm.theme', 'new'); } });
  await open(page, 'settings', { size: [1000, 680] });
  await toPage(page, 'Appearance');
  await page.getByRole('switch', { name: 'Day and night' }).click();
  await expect(page.locator('.dn-slot')).toHaveCount(2);
  await expect(page.locator('.dn-slot.on')).toContainText('Day');
  await expect(page.locator('html')).toHaveAttribute('data-mat', 'ceramic');
  await page.locator('.dn-slot', { hasText: 'Night' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-mat', 'moonstone');
  expect((await look(page)).accent).toBe('#B65C86');
  // changed by night, it is the night's
  await page.locator('main button.swc[title="#4F7FC2"]').first().click();
  await page.locator('.dn-slot', { hasText: 'Day' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-mat', 'ceramic');
  expect((await look(page)).accent).toBe('#B65C86');
  await page.locator('.dn-slot', { hasText: 'Night' }).click();
  expect(await look(page)).toMatchObject({ accent: '#4F7FC2', material: 'moonstone' });
});

test('the notch changes the look over when the sun goes down', async ({ page }) => {
  await page.clock.install({ time: new Date(2026, 11, 22, 17, 30) });
  await page.addInitScript(() => {
    if (localStorage.getItem('fm.daynight')) return;
    localStorage.setItem('fm.theme', 'new');
    localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'ceramic' }));
    const slot = (material: string) => ({ theme: 'new', pack: null, look: { material, accent: '', stone: '', finish: {} } });
    localStorage.setItem('fm.daynight', JSON.stringify({ on: true, by: 'sun', worn: 'day', seen: 'day', windows: true, day: slot('ceramic'), night: slot('moonstone') }));
  });
  const w = await open(page, 'notch', { size: [680, 420], answers: { weather_now: { place: 'Istanbul', temp: 9, feels: 7, humidity: 60, wind: 8, code: 0, text: 'Clear', day: true, days: [], sun: ['2026-12-22T08:24', '2026-12-22T17:38'] } } });
  await expect.poll(() => page.evaluate(() => localStorage.getItem('fm.sun'))).toContain('17:38');
  expect((await look(page)).material).toBe('ceramic');
  await page.clock.runFor(10 * 60_000);
  await expect.poll(async () => (await look(page)).material).toBe('moonstone');
  await expect.poll(() => called(w, 'system_dark')).toEqual([{ dark: true }]);
});

test('the bar stands free in its window: its own corners and shadow, and a click beside it closes it', async ({ page }) => {
  // what the app answers for stone that is not clear: the room to leave around it
  await page.addInitScript(() => { localStorage.setItem('fm.theme', 'new'); localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'ceramic', finish: { radius: 12 } })); });
  const w = await open(page, 'launcher', { size: [810, 534], answers: { apps_list: APPS, frame_look: { room: 30, liquid: false }, clip_list: CLIPS } });
  const lch = page.locator('.lch');
  await expect.poll(() => lch.evaluate(e => { const r = e.getBoundingClientRect(); return [r.left, r.top, innerWidth - r.right, innerHeight - r.bottom]; })).toEqual([30, 30, 30, 30]);
  expect(await lch.evaluate(e => getComputedStyle(e).borderTopLeftRadius)).toBe('18px');
  // nothing but its shadow outside that curve: the corner of its box is as good as clear
  await page.evaluate(() => { document.documentElement.style.background = 'none'; });
  const shot = await page.screenshot({ omitBackground: true, animations: 'disabled' });
  const alpha = await page.evaluate(async b64 => {
    const img = new Image(); img.src = 'data:image/png;base64,' + b64; await img.decode();
    const c = document.createElement('canvas'); c.width = img.width; c.height = img.height;
    const g = c.getContext('2d')!; g.drawImage(img, 0, 0);
    const at = (x: number, y: number) => g.getImageData(x, y, 1, 1).data[3];
    return { corner: at(31, 31), edge: at(300, 31), inside: at(300, 60), far: at(1, 1), below: at(400, innerHeight - 24) };
  }, shot.toString('base64'));
  expect(alpha.inside).toBe(255);
  expect(alpha.edge).toBe(255);
  expect(alpha.corner).toBeLessThan(90);
  expect(alpha.far).toBeLessThan(3);
  expect(alpha.below).toBeGreaterThan(20);
  // a right-click menu stays inside the launcher, not only inside the window
  await w.emit('launcher-open', 'clip');
  const last = page.locator('.row').last();
  await last.waitFor();
  const box = (await last.boundingBox())!;
  await page.mouse.click(box.x + box.width - 6, box.y + box.height / 2, { button: 'right' });
  const menu = page.locator('.menu.at');
  await expect(menu).toBeVisible();
  const [m, l] = await page.evaluate(() => ['.menu.at', '.lch'].map(q => { const r = document.querySelector(q)!.getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom]; }));
  expect(m[0] >= l[0] && m[1] >= l[1] && m[2] <= l[2] && m[3] <= l[3], JSON.stringify([m, l])).toBe(true);
  await page.screenshot({ path: 'test-results/bar-menu.png' });
  await page.keyboard.press('Escape');
  expect(await called(w, 'launcher_hide')).toEqual([]);
  await page.mouse.click(8, 300);
  expect((await called(w, 'launcher_hide')).length).toBe(1);
});

test('clear stone fills its window, with the corners Windows gives it', async ({ page }) => {
  await page.addInitScript(() => { localStorage.setItem('fm.look', JSON.stringify({ v: 2, material: 'glass' })); });
  await open(page, 'launcher', { size: [750, 72], answers: { apps_list: APPS, frame_look: { room: 0, liquid: false } } });
  const lch = page.locator('.lch');
  await expect.poll(() => lch.evaluate(e => [e.getBoundingClientRect().left, getComputedStyle(e).borderTopLeftRadius])).toEqual([0, '8px']);
});
