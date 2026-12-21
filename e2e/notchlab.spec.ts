// The notch workshop in Settings: handling the small notch sets the real one's look, as it happens.
import { test, expect, open } from './tauri';
import type { Page } from '@playwright/test';

const lookOf = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem('fm.look') || '{}'));

async function workshop(page: Page) {
  await open(page, 'settings', { size: [960, 900] });
  await page.locator('nav > button', { hasText: 'Appearance' }).click();
  const lab = page.locator('.nlab');
  await lab.scrollIntoViewIfNeeded();
  return lab;
}

test('dragging the small notch down puts the notch above the taskbar', async ({ page }) => {
  const lab = await workshop(page);
  const pill = lab.locator('.nl-pill');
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
  const pill = lab.locator('.nl-pill');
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

test('a piece of material dropped on the notch is what it is made of', async ({ page }) => {
  const lab = await workshop(page);
  const paper = lab.locator('.nl-mat.m-paper');
  const p = (await paper.boundingBox())!, n = (await lab.locator('.nl-pill').boundingBox())!;
  await page.mouse.move(p.x + p.width / 2, p.y + p.height / 2);
  await page.mouse.down();
  await page.mouse.move(n.x + n.width / 2, n.y + n.height / 2, { steps: 12 });
  await page.mouse.up();
  await expect.poll(async () => (await lookOf(page)).notch).toBe('paper');
  await lab.locator('.nl-mat.m-pill').click();
  await expect.poll(async () => (await lookOf(page)).notch).toBe('pill');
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
  await expect(lab.locator('.nl-mat[aria-pressed="true"]')).toHaveCount(1);
  await lab.locator('.nl-mat.m-glass').click();
  await expect(lab.locator('.nl-mat.m-glass')).toHaveAttribute('aria-pressed', 'true');
  await expect(lab.locator('.nl-opt[aria-pressed="true"]')).toHaveCount(1);
});

test('the grip under the small notch sizes the notch', async ({ page }) => {
  const lab = await workshop(page);
  await lab.locator('.nl-pill').hover();
  const g = (await lab.locator('.nl-size').boundingBox())!;
  await page.mouse.move(g.x + g.width / 2, g.y + 2);
  await page.mouse.down();
  await page.mouse.move(g.x + g.width / 2, g.y + 2 + 20, { steps: 5 });
  await page.mouse.up();
  await expect.poll(async () => (await lookOf(page)).notchScale).toBe(1.1);
});
