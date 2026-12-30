// Settings ▸ Appearance: the look in three questions, and nothing of one kind left beside another.
import { test, expect, open, toPage } from './tauri';
import type { Page } from '@playwright/test';

const saved = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look') || '{}'));

test('which moon, made of what, and what the light of grain falls on: the notch goes along', async ({ page }) => {
  await open(page, 'settings', { size: [1100, 1000] });
  await toPage(page, 'Appearance');
  const pick = (n: string | RegExp) => page.locator('main').getByRole('radio', { name: n });
  await expect(pick(/^Silk/)).toHaveCount(0);
  await pick('New Moon').click();
  await expect(pick('New Moon')).toHaveAttribute('aria-checked', 'true');
  await pick(/^Film grain/).click();
  await expect.poll(() => saved(page)).toMatchObject({ material: 'grain', notch: 'grain' });
  const wash = () => page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--wash'));
  const seen = new Set<string>();
  for (const [i, n] of ['Silk', 'Dunes', 'Northern lights', 'Nebula', 'Eclipse', 'Rings', 'Reeded glass', 'Plain light'].entries()) {
    await pick(n).click();
    await expect.poll(async () => (await saved(page)).finish.scene).toBe(i);
    await expect(pick(n)).toHaveAttribute('aria-checked', 'true');
    seen.add(await wash());
    if (process.env.SHOTS) await page.screenshot({ path: `test-results/look/grain-${i}.png` });
  }
  expect(seen.size, 'every background is a picture of its own').toBe(8);
  // glass takes the notch over, and grain comes back with the background it had
  await pick(/^Liquid glass/).click();
  await expect.poll(() => saved(page)).toMatchObject({ material: 'glass', notch: 'glass' });
  await pick(/^Film grain/).click();
  await expect.poll(() => saved(page)).toMatchObject({ material: 'grain', notch: 'grain', finish: { scene: 7 } });
  await pick(/^Stone/).click();
  await expect.poll(() => saved(page)).toMatchObject({ material: 'moonstone' });
  expect((await saved(page)).notch).not.toBe('grain');
  if (process.env.SHOTS) await page.screenshot({ path: 'test-results/look/stone.png' });
});

test('the first page asks the same two questions; grain without Luna leads to Luna', async ({ page }) => {
  await open(page, 'settings', { size: [1100, 800], answers: { luna_state: { has: false, maker: false, forever: false, left: 0, tried: false, account: true } } });
  const home = page.locator('.home');
  if (process.env.SHOTS) await page.screenshot({ path: 'test-results/look/home.png' });
  await home.getByRole('radio', { name: 'Liquid glass' }).click();
  await expect.poll(() => saved(page)).toMatchObject({ material: 'glass', notch: 'glass' });
  await home.getByRole('radio', { name: 'Film grain' }).click();
  await expect(page.locator('.lunap')).toBeVisible();
  expect((await saved(page)).material).toBe('glass');
});
