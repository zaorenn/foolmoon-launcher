// The slingshot: the notch pulled away from its edge and let go is gone until it is pulled back, and nothing of it takes a click meanwhile.
import { test, expect, open } from './tauri';
import type { Page } from '@playwright/test';

const start = async (page: Page, look: object = {}) => {
  await page.addInitScript(l => { if (!localStorage.getItem('fm.look')) localStorage.setItem('fm.look', l); }, JSON.stringify({ v: 2, notch: 'pill', hideApps: false, ...look }));
  const w = await open(page, 'notch', { size: [820, 560] });
  await expect(page.locator('.pill')).toBeVisible();
  await page.waitForTimeout(350);
  const hit = async () => (await w.calls()).filter(c => c.cmd === 'notch_hit').at(-1)!.args as { x: number; w: number; h: number };
  return { w, hit };
};
/** Presses on the resting notch, pulls it `by` px and lets go. */
const pull = async (page: Page, by: number, sel = '.pill') => {
  const b = (await page.locator(sel).boundingBox())!, x = b.x + b.width * 0.3, y = b.y + b.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y + by, { steps: 8 });
};
const top = async (page: Page) => (await page.locator('.pill').boundingBox())!.y;

for (const [place, scale] of [['island', 1], ['top', 1.2], ['bottom', 0.9]] as const) {
  const way = place === 'bottom' ? -1 : 1;
  test(`pulled and let go it flies away, and a pull at the edge brings it back (${place})`, async ({ page }) => {
    const { w, hit } = await start(page, { place, notchScale: scale });
    const home = await top(page);
    await pull(page, 170 * way);
    await expect(page.locator('.cords path')).toHaveAttribute('data-armed', '1');
    expect((await hit()).w).toBe(820);
    if (process.env.SHOTS) await page.screenshot({ path: `test-results/shots/fling-${place}.png` });
    await page.mouse.up();
    await expect(page.locator('.stage')).toHaveClass(/\bflung\b/);
    await expect(page.locator('.pill')).toBeHidden();
    await expect.poll(async () => (await hit()).x).toBe(-1000);
    // a message meanwhile does not bring it back
    await w.emit('message', { id: 5, app: 'WhatsApp', from: 'Ada', text: 'Selam' });
    await page.waitForTimeout(200);
    await expect(page.locator('.pill')).toBeHidden();
    // the pointer rests at the edge: the grip comes out and is all that takes a click
    await w.emit('notch-grip');
    await expect(page.locator('.fgrip')).toBeVisible();
    expect(await hit()).toMatchObject({ w: 112, h: 20 });
    if (process.env.SHOTS) await page.screenshot({ path: `test-results/shots/grip-${place}.png` });
    await page.waitForTimeout(250);
    await pull(page, 90 * way, '.fgrip');
    await expect(page.locator('.pill')).toBeVisible();
    await page.mouse.up();
    await expect(page.locator('.stage')).not.toHaveClass(/\bflung\b/);
    await page.waitForTimeout(900);
    if (place !== 'bottom') expect(Math.abs((await top(page)) - home)).toBeLessThan(1.5);
    await expect(page.locator('.notch-row')).toHaveJSProperty('style.translate', '');
  });
}

test('a short pull springs back, and does not open the message box as a click would', async ({ page }) => {
  await start(page);
  const home = await top(page);
  await pull(page, 40);
  expect(await top(page)).toBeGreaterThan(home + 12);
  await page.mouse.up();
  await page.waitForTimeout(900);
  expect(Math.abs((await top(page)) - home)).toBeLessThan(1);
  await expect(page.locator('.stage')).not.toHaveClass(/\bflung\b/);
  await expect(page.locator('.pill')).toHaveClass(/\bidle\b/);
});

test('it is still away after a restart, and its shortcut calls it back', async ({ page }) => {
  const { w } = await start(page);
  await pull(page, 170);
  await page.mouse.up();
  await expect(page.locator('.stage')).toHaveClass(/\bflung\b/);
  await page.reload();
  await expect(page.locator('.stage')).toHaveClass(/\bflung\b/);
  await expect(page.locator('.pill')).toBeHidden();
  await page.waitForTimeout(400);
  await w.emit('notch-keys');
  await expect(page.locator('.pill')).toBeVisible();
  await expect(page.locator('.stage')).not.toHaveClass(/\bflung\b/);
});

test('a grip nobody takes goes back in, and a click on it is enough too', async ({ page }) => {
  const { w } = await start(page);
  await pull(page, 170);
  await page.mouse.up();
  await expect(page.locator('.stage')).toHaveClass(/\bflung\b/);
  await w.emit('notch-grip');
  await expect(page.locator('.fgrip')).toBeVisible();
  await expect(page.locator('.fgrip')).toBeHidden({ timeout: 2500 });
  await w.emit('notch-grip');
  await page.locator('.fgrip').click();
  await expect(page.locator('.pill')).toBeVisible();
});

test('turned off in Settings the notch cannot be pulled', async ({ page }) => {
  await start(page, { fling: false });
  const home = await top(page);
  await pull(page, 170);
  expect(Math.abs((await top(page)) - home)).toBeLessThan(1);
  await page.mouse.up();
});
