// The notch workshop in Settings: handling the small notch sets the real one's look, as it happens.
import { test, expect, open, toPage } from './tauri';
import type { Page } from '@playwright/test';

const lookOf = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look') || '{}'));

async function workshop(page: Page) {
  await open(page, 'settings', { size: [960, 900] });
  await toPage(page, 'Notch');
  const lab = page.locator('.nlab');
  await lab.scrollIntoViewIfNeeded();
  return lab;
}

test('dragging the small notch down puts the notch above the taskbar', async ({ page }) => {
  const lab = await workshop(page);
  const pill = lab.locator('.nl-desk .nl-pill');
  // (hover waits until the page has come to rest; measured before that, the pill was elsewhere when the button went down)
  await pill.hover();
  const b = (await pill.boundingBox())!;
  await page.mouse.move(b.x + 20, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + 20, b.y + 150, { steps: 10 });
  await expect(lab.locator('.nl-slot.near')).toHaveText('Above the taskbar');
  await page.mouse.up();
  await expect.poll(async () => (await lookOf(page)).place).toBe('bottom');
});

test('the corner rounds it, and the wheel over it picks what it shows at rest', async ({ page }) => {
  const lab = await workshop(page);
  const pill = lab.locator('.nl-desk .nl-pill');
  await pill.hover();
  const c = (await lab.locator('.nl-corner').boundingBox())!;
  await page.mouse.move(c.x + 6, c.y + 6);
  await page.mouse.down();
  await page.mouse.move(c.x + 6 + 30, c.y + 6, { steps: 5 });
  await page.mouse.up();
  await expect.poll(async () => (await lookOf(page)).notchRadius).toBe(28);
  await pill.hover();
  await page.waitForTimeout(300);
  await page.mouse.wheel(0, 100);
  await expect.poll(async () => (await lookOf(page)).idleShow).toBe('date');
});

const mid = (b: { x: number; y: number; width: number; height: number } | null) => ({ x: b!.x + b!.width / 2, y: b!.y + b!.height / 2 });
/** Carries a piece from the box to a point, and lets go there. */
async function carry(page: import('@playwright/test').Page, from: import('@playwright/test').Locator, to: { x: number; y: number }, steps = 12) {
  await from.scrollIntoViewIfNeeded();
  const a = mid(await from.boundingBox());
  await page.mouse.move(a.x, a.y - 8);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps });
  await page.mouse.up();
}

test('a piece from the box dropped on the notch takes hold; clicked, it flies there by itself', async ({ page }) => {
  const lab = await workshop(page);
  const toy = (id: string) => lab.locator(`[data-toy="${id}"]`), pill = lab.locator('.nl-desk .nl-pill');
  await carry(page, toy('paper'), mid(await pill.boundingBox()));
  await expect.poll(async () => (await lookOf(page)).notch).toBe('paper');
  await toy('pill').click();
  await expect.poll(async () => (await lookOf(page)).notch).toBe('pill');
  // one let go away from it falls, and changes nothing
  const b = (await lab.locator('.nl-desk').boundingBox())!;
  await carry(page, toy("frost"), { x: b.x + 60, y: b.y + 60 }, 30);
  await expect(page.locator('.tb-fly')).toHaveCount(0, { timeout: 5000 });
  expect((await lookOf(page)).notch).toBe('pill');
  // and one thrown up at it from below meets it on its way; on a busy PC a throw can come out too weak
  await expect(async () => {
    await expect(page.locator('.tb-fly')).toHaveCount(0);
    const n = mid(await pill.boundingBox());
    const a = mid(await toy('frost').boundingBox());
    await page.mouse.move(a.x, a.y - 8); await page.mouse.down();
    await page.mouse.move(n.x, n.y + 130, { steps: 8 });
    for (let k = 1; k <= 4; k++) await page.mouse.move(n.x, n.y + 130 - k * 17);
    await page.mouse.up();
    await expect.poll(async () => (await lookOf(page)).notch, { timeout: 2500 }).toBe('frost');
  }).toPass({ timeout: 20_000 });
});

test('a paint dropped on another mixes a new one, which paints the notch', async ({ page }) => {
  const lab = await workshop(page);
  await lab.getByRole('tab', { name: 'Paint' }).click();
  const paints = lab.locator('.tb-toy');
  const n = await paints.count();
  await carry(page, paints.nth(1), mid(await paints.nth(3).boundingBox()));
  await expect(paints).toHaveCount(n + 1);
  const mixed = await paints.first().getAttribute('data-toy');
  await paints.first().click();
  await expect.poll(async () => { const l = await lookOf(page); return [l.notch, l.notchColor]; }).toEqual(['pill', mixed]);
});

test('its side widens it, the light carried nearer makes it glow, and a shake takes it all off', async ({ page }) => {
  const lab = await workshop(page);
  await lab.locator('[data-toy="pill"]').click();
  const pill = lab.locator('.nl-desk .nl-pill');
  await expect.poll(async () => (await lookOf(page)).notch).toBe('pill');
  await pill.hover();
  const side = mid(await lab.locator('.nl-side.r').boundingBox());
  await page.mouse.move(side.x, side.y); await page.mouse.down(); await page.mouse.move(side.x + 50, side.y, { steps: 6 }); await page.mouse.up();
  await expect.poll(async () => (await lookOf(page)).notchWidth).toBe(250);
  const lamp = lab.getByRole('slider', { name: 'Glow' }).first(), l = mid(await lamp.boundingBox()), b = (await pill.boundingBox())!;
  await page.mouse.move(l.x, l.y); await page.mouse.down(); await page.mouse.move(b.x + b.width + 40, b.y + b.height / 2, { steps: 8 }); await page.mouse.up();
  await expect.poll(async () => (await lookOf(page)).notchGlow).toBe(1);
  const c = mid(await pill.boundingBox());
  await page.mouse.move(c.x, c.y); await page.mouse.down();
  for (let k = 0; k < 10; k++) await page.mouse.move(c.x + (k % 2 ? -45 : 45), c.y, { steps: 3 });
  await page.mouse.up();
  await expect.poll(async () => { const v = await lookOf(page); return [v.notchGlow, v.notchWidth]; }).toEqual([0, 0]);
});

test('a look made here is kept, worn again and deleted', async ({ page }) => {
  const lab = await workshop(page);
  await lab.locator('.nl-look', { hasText: 'Phosphor' }).click();
  await lab.getByRole('button', { name: 'Keep this look' }).click();
  await lab.locator('.nl-look', { hasText: 'Onyx' }).click();
  await lab.locator('.nl-look', { hasText: 'My look 1' }).click();
  await expect.poll(async () => (await lookOf(page)).notchPattern).toBe('scan');
  await lab.locator('.nl-mine').hover();
  await lab.getByRole('button', { name: 'Delete: My look 1' }).click();
  await expect(lab.locator('.nl-mine')).toHaveCount(0);
});

test('tabs turn off and on with a tap, and the opening rule is chosen', async ({ page }) => {
  const lab = await workshop(page);
  await lab.locator('.nl-tabs .nl-tab', { hasText: 'Weather' }).click();
  await expect.poll(async () => { const l = await lookOf(page); return [l.weather, l.tabs?.includes('weather')]; }).toEqual([false, false]);
  await expect(lab.locator('.nl-off .nl-tab', { hasText: 'Weather' })).toBeVisible();
  // MoonAgent cannot be turned off
  await lab.locator('.nl-tabs .nl-tab', { hasText: 'Moon' }).click();
  await expect(lab.locator('.nl-tabs .nl-tab', { hasText: 'Moon' })).toBeVisible();
  await lab.locator('.nl-off .nl-tab', { hasText: 'Weather' }).click();
  await expect.poll(async () => (await lookOf(page)).tabs.at(-1)).toBe('weather');
  await lab.getByRole('button', { name: /Where I left it/ }).click();
  await expect.poll(async () => (await lookOf(page)).tabOpen).toBe('last');
  if (process.env.SHOTS) await lab.screenshot({ path: 'test-results/shots/notchlab.png' });
});

test('a screen reader hears which material and which opening rule are chosen', async ({ page }) => {
  const lab = await workshop(page);
  await expect(lab.locator('button.nl-mat[aria-pressed="true"]')).toHaveCount(1);
  await lab.locator('button.nl-mat.m-frost').click();
  await expect(lab.locator('button.nl-mat.m-frost')).toHaveAttribute('aria-pressed', 'true');
  await expect(lab.locator('.nl-opt[aria-pressed="true"]')).toHaveCount(1);
});

test('the grip under the small notch sizes the notch', async ({ page }) => {
  const lab = await workshop(page);
  await lab.locator('.nl-desk .nl-pill').hover();
  const g = (await lab.locator('.nl-size').boundingBox())!;
  await page.mouse.move(g.x + g.width / 2, g.y + 2);
  await page.mouse.down();
  await page.mouse.move(g.x + g.width / 2, g.y + 2 + 20, { steps: 5 });
  await page.mouse.up();
  await expect.poll(async () => (await lookOf(page)).notchScale).toBe(1.1);
});
