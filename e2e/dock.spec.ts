import type { Page } from '@playwright/test';
import { test, expect, open } from './tauri';

const shot = (page: Page, name: string) => (process.env.FM_SHOTS ? page.locator('.ws-stage').screenshot({ path: `${process.env.FM_SHOTS}/${name}.png` }) : undefined);
const page0 = async (page: Page) => {
  await page.addInitScript(() => { location.hash = '#dock'; });
  const w = await open(page, 'settings', { lang: 'en', size: [1180, 900] });
  await page.locator('.ws-stage').waitFor();
  return w;
};
const pull = async (page: Page, sel: string, dx: number, dy: number) => {
  const b = (await page.locator(sel).first().boundingBox())!;
  const x = b.x + b.width / 2, y = b.y + b.height / 2;
  await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x + dx / 2, y + dy / 2, { steps: 4 }); await page.mouse.move(x + dx, y + dy, { steps: 4 }); await page.mouse.up();
};

test('the FoolMoon look stands as three capsules in the middle and is sent whole', async ({ page }) => {
  const w = await page0(page);
  await page.locator('.ws-stcard', { hasText: 'FoolMoon' }).first().click();
  const isl = page.locator('.ws-st-isl');
  await expect(isl).toHaveCount(3);
  const stage = (await page.locator('.ws-stage').boundingBox())!;
  await expect.poll(async () => { const a = (await isl.nth(0).boundingBox())!, b = (await isl.nth(1).boundingBox())!; return Math.round(b.x - a.x - a.width); }).toBeLessThan(12);
  const a = (await isl.nth(0).boundingBox())!, c = (await isl.nth(2).boundingBox())!;
  expect(Math.abs((a.x + c.x + c.width) / 2 - (stage.x + stage.width / 2))).toBeLessThan(3);
  await expect(page.locator('.ws-st-handle')).toBeVisible();
  await expect(page.locator('.ws-st-dot.bar')).toHaveCount(1);
  await shot(page, 'dock-foolmoon');
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  const sent = (await w.calls()).filter(x => x.cmd === 'winshell_set_dock').at(-1)!.args as { patch: Record<string, unknown> };
  expect(sent.patch).toMatchObject({ leftCentre: true, rightCentre: true, gap: 12, float: 12, rim: 40, iconStyle: 'line', runningMark: 'bar', handle: true });
});

test('the islands are carried together, apart and spaced by hand', async ({ page }) => {
  await page0(page);
  await page.locator('.ws-stcard', { hasText: 'Liquid Capsules' }).click();
  await shot(page, 'dock-liquid');
  await expect(page.locator('.ws-stage')).toHaveClass(/lc rc/);
  await pull(page, '.ws-st-isl:last-child', 90, 0);
  await expect(page.locator('.ws-stage')).not.toHaveClass(/ rc/);
  await pull(page, '.ws-st-isl:last-child', -90, 0);
  await expect(page.locator('.ws-stage')).toHaveClass(/lc rc/);
  const width = async () => (await page.locator('.ws-st-isl').nth(1).boundingBox())!.x - (await page.locator('.ws-st-isl').nth(0).boundingBox())!.x;
  const before = await width();
  await page.locator('.ws-st-isl.apps').hover({ position: { x: 18, y: 8 } });
  await pull(page, '.ws-st-gap', -24, 0);
  await expect.poll(width).toBeGreaterThan(before + 8);
  await page.locator('.ws-st-isl.apps').hover({ position: { x: 18, y: 8 } });
  await pull(page, '.ws-st-float', 0, -20);
  await expect(page.getByLabel('Distance from the edge')).toHaveValue('22');
});

test('a button beside the clock can be put away, and only what changed is sent', async ({ page }) => {
  const w = await page0(page);
  await page.locator('.ws-chip', { hasText: 'Sound' }).click();
  await expect(page.locator('.ws-st-tray svg')).toHaveCount(2);
  await page.locator('.ws-applybar .btn:not(.ghost)').click();
  const sent = (await w.calls()).filter(x => x.cmd === 'winshell_set_dock').at(-1)!.args as { patch: Record<string, unknown> };
  expect(sent.patch).toEqual({ statusHidden: ['volume'] });
});
