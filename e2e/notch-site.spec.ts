import { expect, test } from '@playwright/test';
import { open } from './tauri';

const AT = { hwnd: 5, pid: 7, host: 'youtube.com', lock: true, loading: false, back: false };

// (src-tauri/src/site.rs says "site" while a MoonBrowser that fills the main screen lies under the notch)
test('over a browser that fills the screen the notch says the site and has its buttons', async ({ page }) => {
  const w = await open(page, 'notch', { size: [1160, 660], answers: { site_now: AT, site_do: true, notch_rest: null } });
  const did = async () => (await w.calls()).filter(c => c.cmd === 'site_do').map(c => (c.args as { word: string }).word);
  await expect.poll(async () => (await w.calls()).find(c => c.cmd === 'site_mine')?.args).toEqual({ on: true });
  await w.emit('notch-front', 'app');
  await expect(page.locator('.stage')).toHaveClass(/away/);
  await expect(page.locator('.site')).toHaveCount(0);
  await w.emit('notch-front', 'site');
  await expect(page.locator('.site .host')).toHaveText('youtube.com');
  await expect(page.locator('.stage')).not.toHaveClass(/away/);
  await expect(page.locator('.pill .clock')).toHaveCount(0);
  if (process.env.SHOT) { await page.waitForTimeout(500); await page.screenshot({ path: process.env.SHOT }); }
  await expect(page.locator('.site button').first()).toBeDisabled();
  await page.locator('.site button').nth(1).click();
  await page.locator('.site .host').click();
  expect(await did()).toEqual(['reload', 'address']);
  // a press on them asks Moon nothing
  await expect(page.locator('.pill.agent')).toHaveCount(0);
  await w.emit('site', { ...AT, host: '', back: true });
  await expect(page.locator('.site .host')).toHaveText(/Gizli sayfa|Private page/);
  await expect(page.locator('.site button').first()).toBeEnabled();
  // open, they stand over whatever the notch shows
  await w.emit('notch-hover', true);
  await expect(page.locator('.site.row')).toBeVisible();
  if (process.env.SHOT) { await page.waitForTimeout(600); await page.screenshot({ path: process.env.SHOT.replace('.png', '-2.png') }); }
  await w.emit('notch-hover', false);
  // its page is not let go meanwhile
  await expect(page.locator('.pill.idle')).toBeVisible();
  await w.emit('notch-rest', 0);
  await page.waitForTimeout(150);
  expect((await w.calls()).filter(c => c.cmd === 'notch_rest' || c.cmd === 'notch_face')).toEqual([]);
  await w.emit('site', {});
  await expect(page.locator('.site')).toHaveCount(0);
});

test('a notch that hangs elsewhere leaves the browser its own', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('fm.look', JSON.stringify({ v: 2, place: 'bottom' })));
  const w = await open(page, 'notch', { size: [1160, 660], answers: { site_now: AT } });
  await expect.poll(async () => (await w.calls()).find(c => c.cmd === 'site_mine')?.args).toEqual({ on: false });
  await w.emit('notch-front', 'site');
  await page.waitForTimeout(200);
  await expect(page.locator('.site')).toHaveCount(0);
});
