import { test, expect, open } from './tauri';

const SIZE: [number, number] = [750, 474];
const one = {
  id: '1767190000000', at: 1767190000000, secs: 1830, title: 'Release', names: ['', '', ''], sum: '', no_words: false,
  turns: [{ who: 0, from: 0, to: 4000, text: 'Shall we begin?' }, { who: 1, from: 5000, to: 9000, text: 'Two tests still fail.' }, { who: 2, from: 10000, to: 12000, text: 'I will look at them.' }],
};
const brief = { id: one.id, at: one.at, secs: one.secs, title: one.title, people: 3, first: 'Shall we begin?' };

// Kayıtlar: who said what in a recording (src-tauri/src/meet.rs).
test('a recording is read person by person, and two voices given one name are one', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { meet_list: [brief], meet_state: { since: null, work: null }, meet_get: one, meet_name: { ...one, names: ['', 'Ada', 'Ada'] } } });
  await expect(async () => { await w.emit('launcher-open', 'meets'); await expect(page.locator('.meets'), { timeout: 300 }).toBeVisible(); }).toPass();
  await expect(page.locator('.tlrow')).toContainText('3 people');
  await page.locator('.meets .sbar input').fill('nothing like it');
  await expect(page.locator('.meets')).toContainText('Press Enter to look inside');
  await w.answer('meet_find', { near: false, hits: [{ id: one.id, turn: 1, at: one.at + 5000, title: 'Release', call: false, who: 'Ada', text: 'Two tests still fail.' }] });
  await page.keyboard.press('Enter');
  await expect(page.locator('.tlrow')).toContainText('Two tests still fail.');
  await w.answer('meet_ask', 'Ada said that two tests fail.');
  await page.getByRole('button', { name: 'Tell me briefly' }).click();
  await expect(page.locator('.mtsum')).toHaveText('Ada said that two tests fail.');
  await page.locator('.meets .sbar input').fill('');
  await page.locator('.tlrow').click();
  await expect(page.locator('.mtturn b')).toHaveText(['Speaker 1', 'Speaker 2', 'Speaker 3']);
  await page.getByRole('button', { name: 'Speaker 2' }).click();
  await page.keyboard.type('Ada');
  await page.keyboard.press('Enter');
  await expect(page.locator('.mtturn b')).toHaveText(['Speaker 1', 'Ada']);
  await expect(page.locator('.mtturn').last()).toContainText('Two tests still fail. I will look at them.');
  expect((await w.calls()).filter(c => c.cmd === 'meet_name').map(c => c.args)).toEqual([{ id: one.id, who: 1, name: 'Ada' }]);
  // Esc goes to the list, not out of the launcher
  await page.locator('.mtbody').focus();
  await page.keyboard.press('Escape');
  await expect(page.locator('.tlrow')).toHaveCount(1);
});

test('the button and the notch say that it records, how far the writing is and what went wrong', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { meet_list: [], meet_state: { since: null, work: null }, meet_toggle: null } });
  await expect(async () => { await w.emit('launcher-open', 'meets'); await expect(page.locator('.meets'), { timeout: 300 }).toBeVisible(); }).toPass();
  await page.getByRole('button', { name: 'Start Recording' }).click();
  await expect.poll(async () => (await w.calls()).some(c => c.cmd === 'meet_toggle')).toBe(true);
  await w.emit('meet', { since: Date.now() - 65_000, work: null });
  await expect(page.locator('.mtgo')).toContainText('End Recording · 1:0');
  await expect(page.locator('.meets')).toContainText('tell the others');
  await w.emit('meet', { since: null, work: ['1', 0.42] });
  await expect(page.locator('.mtgo')).toHaveText('Writing it down 42%');
  await w.emit('meet-failed', 'The disk is full');
  await expect(page.locator('.tlsay')).toHaveText('The disk is full');
});

test('a recording is started with Luna; without it the button leads there, and what was recorded stays to be read', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { luna_state: { has: false, maker: false, forever: false, left: 0, tried: false, account: true }, meet_list: [brief], meet_state: { since: null, work: null }, meet_get: one, settings_open: null } });
  await expect(async () => { await w.emit('launcher-open', 'meets'); await expect(page.locator('.meets'), { timeout: 300 }).toBeVisible(); }).toPass();
  await expect(page.locator('.mtgo')).toContainText('Luna');
  await page.locator('.mtgo').click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'settings_open').map(c => c.args)).toEqual([{ page: 'luna' }]);
  expect((await w.calls()).some(c => c.cmd === 'meet_toggle')).toBe(false);
  await page.locator('.tlrow').click();
  await expect(page.locator('.mtturn')).toHaveCount(3);
});
