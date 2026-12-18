// Ay Saati and Ay Sesleri: today in the Focus tab, and the family's short sounds (with Sounds on).
import { test, expect, open } from './tauri';

const DAY = { date: '2026-12-18', focusMin: 75, downloads: ['ubuntu.iso', 'film.mkv'], notes: 3, busy: [['chrome', 4]] };

async function opened(page: import('@playwright/test').Page, answers: Record<string, unknown> = {}, sounds = true) {
  await page.addInitScript(l => localStorage.setItem('fm.look', l), JSON.stringify({ v: 2, sounds }));
  const w = await open(page, 'notch', { size: [680, 460], answers });
  await expect(async () => {
    await w.emit('notch-keys');
    await expect(page.locator('.pager')).toBeVisible({ timeout: 500 });
  }).toPass();
  return w;
}
const cues = async (w: Awaited<ReturnType<typeof open>>) => (await w.calls()).filter(c => c.cmd === 'play_cue').map(c => (c.args as { cue: string }).cue);

test('the Focus tab says what today held, and follows the day as it changes', async ({ page }) => {
  const w = await opened(page, { day_today: DAY });
  await page.getByRole('button', { name: 'Focus', exact: true }).click();
  const today = page.locator('.focus .today');
  await expect(today).toContainText('1:15');
  await expect(today).toContainText('2');
  await expect(today).toContainText('3');
  await expect(today).toContainText('chrome');
  await w.emit('day', { ...DAY, notes: 4 });
  await expect(today).toContainText('4');
});

test('an empty day shows nothing, and a session running hides it', async ({ page }) => {
  const w = await opened(page, { day_today: { date: 'x', focusMin: 0, downloads: [], notes: 0, busy: [] } });
  await page.getByRole('button', { name: 'Focus', exact: true }).click();
  await expect(page.locator('.focus .ruler')).toBeVisible();
  await expect(page.locator('.focus .today')).toHaveCount(0);
  await w.emit('day', DAY);
  await expect(page.locator('.focus .today')).toBeVisible();
  await w.emit('timers', [{ id: 1, label: 'Focus', ends: Date.now() + 600000, secs: 1500 }]);
  await expect(page.locator('.focus .today')).toHaveCount(0);
});

test('a finished download, a focus session ending and the messages that waited each have their sound', async ({ page }) => {
  const w = await opened(page, { notch_downloads: { at: Date.now(), active: 1, done: 0, total: 1, speed: 0 } });
  await w.emit('downloads', { at: Date.now(), active: 0, done: 1, total: 1, speed: 0, finished: { name: 'a.iso', at: Date.now() } });
  await expect.poll(() => cues(w)).toContain('got');
  await w.emit('timers', [{ id: 9, label: 'Focus', ends: Date.now() + 600000, secs: 1500 }]);
  await w.emit('message', { id: 1, app: 'WhatsApp', from: 'Ada', text: 'Lunch?', time: Date.now() });
  await w.emit('timer-done', { id: 9, label: 'Focus', ends: Date.now(), secs: 1500, alarm: false });
  await w.emit('timers', []);
  await expect.poll(() => cues(w)).toEqual(expect.arrayContaining(['got', 'focus', 'held']));
});

test('with Sounds off nothing sounds', async ({ page }) => {
  const w = await opened(page, { notch_downloads: { at: Date.now(), active: 1, done: 0, total: 1, speed: 0 } }, false);
  await w.emit('downloads', { at: Date.now(), active: 0, done: 1, total: 1, speed: 0, finished: { name: 'a.iso', at: Date.now() } });
  await page.waitForTimeout(400);
  expect(await cues(w)).toEqual([]);
});

// Akıllı Odak: the kind of session is chosen in the Focus tab and told to the launcher; presenting keeps the notch quiet.
test('the kind of focus is chosen in the Focus tab and kept by the launcher', async ({ page }) => {
  const w = await opened(page, { day_today: DAY, focus_kind_get: 'game', focus_kind_set: null });
  await page.getByRole('button', { name: 'Focus', exact: true }).click();
  await expect(page.getByRole('radio', { name: 'Game' })).toHaveAttribute('aria-checked', 'true');
  await page.getByRole('radio', { name: 'Present' }).click();
  await expect(page.getByRole('radio', { name: 'Present' })).toHaveAttribute('aria-checked', 'true');
  await expect.poll(async () => (await w.calls()).filter(c => c.cmd === 'focus_kind_set').map(c => c.args)).toEqual([{ kind: 'present' }]);
  await expect(page.locator('.focus .ruler')).toBeVisible();
});

test('while presenting, a busy program waits and a finished download makes no sound', async ({ page }) => {
  const now = Date.now();
  const w = await opened(page, {
    focus_kind_get: 'present',
    timers_list: [{ id: 1, label: 'Focus', ends: now + 20 * 60_000, secs: 1500, alarm: false }],
    notch_hog: { at: now, hog: { pid: 7, name: 'chrome.exe', cpu: 50 } },
  });
  await page.waitForTimeout(300);
  await expect(page.locator('.tmr.hogc')).toHaveCount(0);
  await w.emit('downloads', { at: Date.now(), active: 0, done: 0, total: 0, speed: 0, finished: { name: 'film.mkv', at: Date.now() } });
  await page.waitForTimeout(300);
  expect(await cues(w)).not.toContain('got');
});
