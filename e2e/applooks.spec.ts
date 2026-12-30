import { expect, test } from '@playwright/test';
import { open, toPage } from './tauri';

test('one app can wear a look of its own, then go back to the shared one', async ({ page }) => {
  const w = await open(page, 'settings', { lang: 'en', answers: { theme_app_list: [{ id: 'moonfiles', name: 'MoonFiles', own: null }, { id: 'moonterm', name: 'MoonTerm', own: '#3b74d8' }] } });
  await toPage(page, 'Appearance');
  await page.getByRole('button', { name: 'Advanced' }).click();
  const files = page.locator('.al-row[data-app="moonfiles"]'), term = page.locator('.al-row[data-app="moonterm"]');
  await expect(files).toContainText('Shared look');
  await expect(term).toContainText('Its own look');
  await files.getByRole('button', { name: 'Copy launcher look' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'theme_app_write').map(c => (c.args as { app: string }).app)).toEqual(['moonfiles']);
  const sent = (await w.calls()).find(c => c.cmd === 'theme_app_write')!.args as { theme: { choice: unknown } };
  expect(sent.theme.choice).toBeTruthy();
  await term.getByRole('button', { name: 'Back to shared' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'theme_app_write').map(c => (c.args as { theme: unknown }).theme).at(-1)).toBeNull();
  await expect(files.getByRole('button', { name: 'Back to shared' })).toHaveCount(0);
});
