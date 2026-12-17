// Settings ▸ Dictation: the word book and the history of what was dictated.
import { test, expect, open } from './tauri';

const saved = async (w: { calls: () => Promise<{ cmd: string; args: unknown }[]> }) =>
  (await w.calls()).filter(c => c.cmd === 'settings_set').map(c => (c.args as { value: Record<string, unknown> }).value).at(-1);

test('words are added with Enter and taken out by their ×, and thinking sounds can be kept', async ({ page }) => {
  const w = await open(page, 'settings', { size: [960, 900] });
  await page.locator('nav > button', { hasText: 'Dictation' }).click();
  const add = page.getByLabel('Add a word');
  await add.fill('FoolMoon'); await add.press('Enter');
  await add.fill('zaorenn'); await add.press('Enter');
  await add.fill('foolmoon'); await add.press('Enter'); // the same word again is not added twice
  await expect.poll(async () => (await saved(w))?.dict_words).toEqual(['FoolMoon', 'zaorenn']);
  await page.getByRole('button', { name: 'Remove FoolMoon' }).click();
  await expect.poll(async () => (await saved(w))?.dict_words).toEqual(['zaorenn']);
  await page.locator('.field', { hasText: 'Leave out thinking sounds' }).locator('.sw').click();
  await expect.poll(async () => (await saved(w))?.dict_fillers_keep).toBe(true);
});

test('the history copies a dictation, forgets one or all, and can be turned off', async ({ page }) => {
  const list = [{ at: 1_765_000_000, text: 'Toplantı cuma saat onda', to: 'type', engine: 'whisper' }, { at: 1_764_990_000, text: 'yarın hava nasıl', to: 'agent', engine: 'windows' }];
  const w = await open(page, 'settings', { size: [960, 900], answers: { dictated: list } });
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.locator('nav > button', { hasText: 'Dictation' }).click();
  const items = page.locator('.dhist li');
  await expect(items).toHaveCount(2);
  await expect(items.nth(1)).toContainText('To MoonAgent');
  await items.nth(0).locator('.dh-text').click();
  await expect(items.nth(0)).toContainText('Copied');
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('Toplantı cuma saat onda');
  await items.nth(1).getByRole('button', { name: 'Delete' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'dictated_forget').map(c => c.args)).toEqual([{ at: 1_764_990_000, text: 'yarın hava nasıl' }]);
  await page.getByRole('button', { name: 'Delete all' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'dictated_forget').length).toBe(2);
  await page.getByLabel('Keep history').uncheck();
  await expect.poll(async () => (await saved(w))?.dict_history_off).toBe(true);
});
