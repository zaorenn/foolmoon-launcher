import { test, expect, open, SETTINGS } from './tauri';

const first = { size: [1000, 680] as [number, number], answers: { settings_get: { ...SETTINGS, onboarded: false } } };

test('the first run opens like the website: asleep without colour, the hit, then the colour', async ({ page }) => {
  // (written down as it happens: on a busy PC the opening is over before the first look at it)
  await page.addInitScript(() => {
    const seen: string[] = ((window as unknown as { tones: string[] }).tones = []);
    new MutationObserver(() => {
      const t = document.querySelector('.marklayer')?.getAttribute('data-tone');
      if (t != null && seen.at(-1) !== t) seen.push(t);
    }).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ['data-tone'] });
  });
  await open(page, 'onboarding', first);
  await expect(page.locator('.marklayer')).toHaveAttribute('data-tone', '', { timeout: 8000 });
  const tones = await page.evaluate(() => (window as unknown as { tones: string[] }).tones);
  // without colour, the hit's flashes, in colour
  expect(tones).toEqual(['mono', 'ink', 'inv', 'ink', '']);
  await expect(page.locator('.hero .btn.cta')).toBeVisible();
  await expect(page.locator('.hero .ctawrap')).toHaveCSS('opacity', '1', { timeout: 6000 });
});

test('a key ends the opening at once and does not press anything', async ({ page }) => {
  await open(page, 'onboarding', first);
  await page.locator('.marklayer').waitFor();
  await page.keyboard.press('Enter');
  await expect(page.locator('.marklayer')).toHaveAttribute('data-tone', '', { timeout: 400 });
  await expect(page.locator('.hero')).toBeVisible();
});

test('the sleeping moon at the end is held to open FoolMoon; a short press does nothing', async ({ page }) => {
  const w = await open(page, 'onboarding', first);
  await page.locator('.hero .btn.cta').click();
  for (let n = 0; n < 5; n++) { await page.locator('.obf .btn:not(.ghost)').last().click(); await page.waitForTimeout(450); }
  const moon = page.locator('.wake');
  await expect(page.locator('.marklayer')).toHaveAttribute('data-tone', 'mono');
  await page.waitForTimeout(1100);
  const done = async () => (await w.calls()).filter(c => c.cmd === 'onboarding_done').length;
  const b = (await moon.boundingBox())!;
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  // (neither waits for the other's answer: on a slow PC that alone took longer than the hold)
  await Promise.all([page.mouse.down(), page.mouse.up()]);
  await page.waitForTimeout(900);
  expect(await done()).toBe(0);
  await page.mouse.down();
  await expect(page.locator('.marklayer')).toHaveAttribute('data-tone', '', { timeout: 3000 });
  await page.mouse.up();
  await expect.poll(done).toBe(1);
});
