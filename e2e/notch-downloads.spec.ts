import { expect, test } from '@playwright/test';
import { open } from './tauri';

const running = (done: number, total: number, active = 1, at = Date.now()) => ({ at, active, done, total, speed: 2_621_440, finished: null });

test('the notch rings MoonGet\'s downloads and names the one that finishes', async ({ page }) => {
  await page.clock.install();
  const w = await open(page, 'notch', { size: [680, 320], answers: { notch_downloads: running(25, 100) } });
  const chip = page.locator('.stage .tmr.dl').first();
  await expect(chip).toContainText('25%');
  await expect(chip).toHaveAttribute('title', '2.5 MB/s');
  // two together: one ring, and how many
  await w.emit('downloads', running(150, 200, 2));
  await expect(chip).toContainText('75%');
  await expect(chip).toContainText('×2');
  // the last one ends: its name, for a few seconds, then the clock again
  const now = Date.now();
  await w.emit('downloads', { at: now, active: 0, done: 0, total: 0, speed: 0, finished: { name: 'ubuntu.iso', at: now, path: 'C:\\D\\ubuntu.iso' } });
  await expect(page.locator('.stage .tmr.dl.got').first()).toContainText('ubuntu.iso');
  // taken by the mouse it goes wherever it is let go, and the list does not open for it
  const got = page.locator('.stage .tmr.dl.got').first(), at = (await got.boundingBox())!;
  await page.mouse.move(at.x + 8, at.y + 6); await page.mouse.down(); await page.mouse.move(at.x + 30, at.y + 30, { steps: 4 }); await page.mouse.up();
  expect((await w.calls()).filter(c => c.cmd === 'shelf_drag').map(c => c.args)).toEqual([{ paths: ['C:\\D\\ubuntu.iso'] }]);
  await page.clock.runFor(10500);
  await expect(page.locator('.stage .tmr.dl')).toHaveCount(0);
});

test('a finish from before the notch looked is not said again', async ({ page }) => {
  const at = Date.now() - 2000;
  await open(page, 'notch', { size: [680, 320], answers: { notch_downloads: { at, active: 0, done: 0, total: 0, speed: 0, finished: { name: 'old.zip', at } } } });
  await expect(page.locator('.stage .pill')).toBeVisible();
  await page.waitForTimeout(400);
  await expect(page.locator('.stage .tmr.dl')).toHaveCount(0);
});

test('a download left by a MoonGet that is gone shows no ring', async ({ page }) => {
  await open(page, 'notch', { size: [680, 320], answers: { notch_downloads: running(40, 100, 1, Date.now() - 60_000) } });
  await expect(page.locator('.stage .pill')).toBeVisible();
  await page.waitForTimeout(400);
  await expect(page.locator('.stage .tmr.dl')).toHaveCount(0);
});

test('with no size known yet the ring turns and says it is downloading', async ({ page }) => {
  await open(page, 'notch', { size: [680, 320], answers: { notch_downloads: running(0, 0) } });
  const chip = page.locator('.stage .tmr.dl').first();
  await expect(chip).toContainText('Downloading');
  await expect(chip.locator('.tring.spin')).toHaveCount(1);
});
