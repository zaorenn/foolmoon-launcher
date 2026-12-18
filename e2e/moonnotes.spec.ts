import { expect, test } from '@playwright/test';
import { open } from './tauri';

const SIZE: [number, number] = [750, 474];

test('with MoonNotes installed, "note …" goes to its Inbox', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE, answers: { moonnotes_here: true, moonnotes_capture: true } });
  await page.locator('.sbar input').fill('note buy milk');
  const row = page.locator('.row', { hasText: 'New Note in MoonNotes: “buy milk”' });
  await expect(row).toBeVisible();
  await page.locator('.sbar input').press('Enter');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'moonnotes_capture').map(c => c.args)).toEqual([{ text: 'buy milk' }]);
  // nothing went to the launcher's own notes
  expect((await w.calls()).some(c => c.cmd === 'note_save')).toBe(false);
});

test('without MoonNotes, "note …" stays a note of the launcher', async ({ page }) => {
  const w = await open(page, 'launcher', { size: SIZE });
  await page.locator('.sbar input').fill('note buy milk');
  await expect(page.locator('.row', { hasText: 'New Note: “buy milk”' })).toBeVisible();
  await page.locator('.sbar input').press('Enter');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'note_save').length).toBe(1);
  expect((await w.calls()).some(c => c.cmd === 'moonnotes_capture')).toBe(false);
});

test('the search finds what MoonNotes documents say and opens one at that line', async ({ page }) => {
  const hit = { doc: 'Notes/Trip.xml', title: 'Trip', at: '#4~ab', text: 'book the night train to Kaş' };
  const w = await open(page, 'launcher', { size: SIZE, answers: { moonnotes_here: true, moonnotes_find: [hit] } });
  await page.locator('.sbar input').fill('night train');
  const row = page.locator('.row', { hasText: 'book the night train to Kaş' });
  await expect(row).toBeVisible();
  await expect(row).toContainText('Trip');
  // a click opens it, as Enter on it does
  await row.click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'moonnotes_open').map(c => c.args)).toEqual([{ doc: 'Notes/Trip.xml', at: '#4~ab' }]);
  // asked once the typing paused, not for every letter
  expect((await w.calls()).filter(c => c.cmd === 'moonnotes_find').length).toBeLessThanOrEqual(2);
});

test('the Notes tab points to MoonNotes and moves the notes still kept here', async ({ page }) => {
  const now = Date.now();
  const notes = [
    { id: 'n1', text: 'Shopping', pinned: false, created: now - 60_000, updated: now - 60_000 },
    { id: 'n2', text: 'Ideas', pinned: false, created: now - 120_000, updated: now - 120_000 },
  ];
  const w = await open(page, 'launcher', { size: SIZE, answers: { moonnotes_here: true, notes_list: notes, moonnotes_move_all: 2 } });
  await expect(async () => { await w.emit('launcher-open', 'notes'); await expect(page.locator('.mn-card'), { timeout: 300 }).toBeVisible(); }).toPass();
  await expect(page.locator('.mn-card')).toContainText('Your notes are in MoonNotes');
  await expect(page.locator('.nrow')).toHaveCount(0);
  await page.getByRole('button', { name: /Move the 2 Notes Here/ }).click();
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'moonnotes_move_all').length).toBe(1);
  await expect(page.locator('.foot .toast')).toContainText('2 notes moved to MoonNotes');
  // the to-do list is still the launcher's
  await page.locator('.sbar input').press('Tab');
  await expect(page.locator('.tlist')).toBeVisible();
  await page.locator('.sbar input').press('Tab');
  await page.locator('.sbar input').press('Enter');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'moonnotes_open').length).toBe(1);
});
