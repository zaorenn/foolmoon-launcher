import { test, expect, open } from './tauri';

const SIZE: [number, number] = [750, 474];

// Ortak zaman çizelgesi: what every FoolMoon app did, by the hour, a day at a time (src-tauri/src/seen.rs).
test('the timeline lays the day out by the hour and opens what can be opened', async ({ page }) => {
  const at = (back: number, h: number, m: number) => { const d = new Date(); d.setHours(h, m, 0, 0); d.setDate(d.getDate() - back); return d.getTime(); };
  const list = [
    { app: 'moonbrowser', kind: 'page', title: 'Rust release notes', sub: 'https://blog.rust-lang.org/', at: at(1, 14, 20), opens: true },
    { app: 'moonterm', kind: 'command', title: 'cargo build --release', sub: 'C:\\src', at: at(1, 14, 5), opens: false },
    { app: 'moonfiles', kind: 'folder', title: 'Invoices', sub: 'C:\\Docs\\Invoices', at: at(1, 9, 40), opens: true },
    { app: 'moonnotes', kind: 'note', title: 'Trip', sub: 'MoonNotes', at: at(0, 0, 1), opens: true },
  ];
  const w = await open(page, 'launcher', { size: SIZE, answers: { seen_since: list, seen_keep: true, seen_open: null } });
  await expect(async () => { await w.emit('launcher-open', 'time'); await expect(page.locator('.timeline'), { timeout: 300 }).toBeVisible(); }).toPass();
  // today: only the note
  await expect(page.locator('.tlrow')).toHaveCount(1);
  await page.getByRole('tab', { name: 'Yesterday' }).click();
  await expect(page.locator('.timeline .sec')).toHaveText(['14:00', '09:00']);
  await expect(page.locator('.tlrow').first()).toContainText('Rust release notes');
  // a filter keeps only what says the words
  await page.locator('.timeline .sbar input').fill('cargo');
  await expect(page.locator('.tlrow')).toHaveCount(1);
  await page.locator('.timeline .sbar input').fill('');
  await page.locator('.tlrow', { hasText: 'Invoices' }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'seen_open').map(c => c.args)).toEqual([{ app: 'moonfiles', at: list[2].at }]);
});

test('turning the timeline off says so and keeps nothing', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { seen_since: [], seen_keep: true } });
  await expect(async () => { await w.emit('launcher-open', 'time'); await expect(page.locator('.timeline'), { timeout: 300 }).toBeVisible(); }).toPass();
  await w.answer('seen_keep', false);
  await page.getByRole('button', { name: 'Keeping' }).click();
  await expect(page.getByRole('button', { name: 'Not keeping' })).toBeVisible();
  await expect(page.locator('.timeline')).toContainText('The timeline is off');
  expect((await w.calls()).filter(c => c.cmd === 'seen_keep').map(c => c.args)).toContainEqual({ on: false });
});
